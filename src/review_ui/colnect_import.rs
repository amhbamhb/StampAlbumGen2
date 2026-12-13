use super::*;

pub(super) fn colnect_import_data(
    conn: &Connection,
    _req: ColnectImportRequest,
    db_path: &str,
    album_name: &str,
) -> ColnectImportResponse {
    // Load config and resolve candidate inbox paths.
    // Priority:
    // 1) configured colnect_inbox_path (if present)
    // 2) active album folder (<album>/colnect)
    let config = load_album_config(db_path, album_name);

    let mut inbox_candidates: Vec<PathBuf> = Vec::new();
    if let Some(configured_path) = config.effective_colnect_inbox_path() {
        inbox_candidates.push(PathBuf::from(configured_path));
    }

    let album_colnect_dir = album_dir_for_ui(db_path, album_name).join("colnect");
    if !inbox_candidates.iter().any(|p| p == &album_colnect_dir) {
        inbox_candidates.push(album_colnect_dir);
    }

    if inbox_candidates.is_empty() {
        return ColnectImportResponse {
            ok: false,
            message: "No colnect inbox path candidates could be resolved".to_string(),
            files_processed: 0,
            stamps_imported: 0,
            stamps_skipped: 0,
            errors: vec!["No configured path and no album path available".to_string()],
        };
    }

    // Find CSV files in the first candidate folder that actually contains CSV files.
    let mut csv_files = Vec::new();
    let mut errors = Vec::new();
    let mut candidate_scan_errors = Vec::new();
    let mut checked_dirs: Vec<String> = Vec::new();
    let mut used_inbox_dir: Option<PathBuf> = None;

    for inbox_dir in inbox_candidates {
        checked_dirs.push(inbox_dir.display().to_string());

        if !inbox_dir.exists() {
            candidate_scan_errors.push(format!("Directory not found: {}", inbox_dir.display()));
            continue;
        }

        let mut local_csvs = Vec::new();
        match std::fs::read_dir(&inbox_dir) {
            Ok(entries) => {
                for entry_result in entries {
                    match entry_result {
                        Ok(entry) => {
                            let path = entry.path();
                            if path.is_file()
                                && let Some(ext) = path.extension()
                                && ext.eq_ignore_ascii_case("csv")
                            {
                                local_csvs.push(path);
                            }
                        }
                        Err(e) => {
                            candidate_scan_errors.push(format!(
                                "Failed to read directory entry in {}: {}",
                                inbox_dir.display(),
                                e
                            ));
                        }
                    }
                }
            }
            Err(e) => {
                candidate_scan_errors.push(format!(
                    "Failed to read colnect inbox directory {}: {}",
                    inbox_dir.display(),
                    e
                ));
                continue;
            }
        }

        if !local_csvs.is_empty() {
            used_inbox_dir = Some(inbox_dir);
            csv_files = local_csvs;
            break;
        }
    }

    if csv_files.is_empty() {
        errors.extend(candidate_scan_errors);
        errors.push(format!("Checked folders: {}", checked_dirs.join(" | ")));
        return ColnectImportResponse {
            ok: true,
            message: "No CSV files found in colnect inbox".to_string(),
            files_processed: 0,
            stamps_imported: 0,
            stamps_skipped: 0,
            errors,
        };
    }

    if let Some(dir) = used_inbox_dir {
        log::info!("Colnect import using inbox folder: {}", dir.display());
    }

    // Parse and ingest CSV files
    let mut total_stamps_imported = 0usize;
    let mut total_stamps_skipped = 0usize;
    let mut files_processed = 0usize;

    for csv_file in &csv_files {
        match crate::colnect::parser::parse_csv(csv_file) {
            Ok(stamps) => {
                let count = stamps.len();
                let filename = csv_file
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_else(|| csv_file.display().to_string());
                log_runtime_event(&format!("Parsing {}: {} stamps found", filename, count));
                let before: usize = conn
                    .query_row("SELECT COUNT(*) FROM colnect_stamps", [], |r| {
                        r.get::<_, i64>(0)
                    })
                    .unwrap_or(0) as usize;
                match crate::colnect::ingest::ingest_colnect_data_with_mode(
                    conn, &stamps, "sg",
                    false, // Don't clear existing - we're adding to what's already there
                ) {
                    Ok(_) => {
                        let after: usize = conn
                            .query_row("SELECT COUNT(*) FROM colnect_stamps", [], |r| {
                                r.get::<_, i64>(0)
                            })
                            .unwrap_or(0) as usize;
                        let new_count = after.saturating_sub(before);
                        let dup_count = count.saturating_sub(new_count);
                        files_processed += 1;
                        total_stamps_imported += new_count;
                        total_stamps_skipped += dup_count;
                        let status_msg = if dup_count == 0 {
                            format!("{}: {} new stamps imported", filename, new_count)
                        } else if new_count == 0 {
                            format!("{}: {} assessed — all already in database", filename, count)
                        } else {
                            format!(
                                "{}: {} new imported, {} already in database",
                                filename, new_count, dup_count
                            )
                        };
                        log_runtime_event(&status_msg);
                        log::info!("{}", status_msg);
                    }
                    Err(e) => {
                        errors.push(format!("Failed to ingest {}: {}", csv_file.display(), e));
                        log_runtime_event(&format!(
                            "Failed to ingest {}: {}",
                            csv_file.display(),
                            e
                        ));
                    }
                }
            }
            Err(e) => {
                errors.push(format!("Failed to parse {}: {}", csv_file.display(), e));
                log_runtime_event(&format!("Failed to parse {}: {}", csv_file.display(), e));
            }
        }
    }

    let summary_message = if total_stamps_skipped > 0 && total_stamps_imported == 0 {
        format!(
            "{} assessed across {} file(s) — all already in database",
            total_stamps_skipped, files_processed
        )
    } else if total_stamps_skipped > 0 {
        format!(
            "Imported {} new stamps from {} file(s); {} already in database",
            total_stamps_imported, files_processed, total_stamps_skipped
        )
    } else {
        format!(
            "Imported {} stamps from {} CSV file(s)",
            total_stamps_imported, files_processed
        )
    };

    ColnectImportResponse {
        ok: errors.is_empty(),
        message: summary_message,
        files_processed,
        stamps_imported: total_stamps_imported,
        stamps_skipped: total_stamps_skipped,
        errors,
    }
}
