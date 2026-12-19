use super::super::*;
use super::ReviewHandlersStateRequests;
use super::shared::respond_secure;
use crate::review_ui::db_query::best_effort_prepare_images_for_pdf;
use crate::review_ui::pdf_generation::review_pdf_error;

fn is_backup_filename(path: &Path) -> bool {
    path.file_name()
        .and_then(|n| n.to_str())
        .is_some_and(|n| n.contains(".created-"))
}

pub(super) fn find_latest_album_txt_for_conversion(
    album_dir: &Path,
    album_name: &str,
) -> Option<PathBuf> {
    let primary_names = [
        format!("{album_name}.txt").to_ascii_lowercase(),
        format!("{}.txt", album_name.replace(' ', "_")).to_ascii_lowercase(),
        format!("{}.txt", album_name.replace(' ', "-")).to_ascii_lowercase(),
    ];
    if let Ok(entries) = std::fs::read_dir(album_dir) {
        let mut txt_files: Vec<(std::time::SystemTime, bool, PathBuf)> = entries
            .filter_map(|e| e.ok())
            .map(|e| e.path())
            .filter(|p| {
                p.is_file()
                    && !is_backup_filename(p)
                    && p.extension()
                        .and_then(|ext| ext.to_str())
                        .is_some_and(|ext| ext.eq_ignore_ascii_case("txt"))
                    && !crate::native_pdf::albumeasy::is_exported_legacy_txt_file(p)
            })
            .map(|p| {
                let mtime = std::fs::metadata(&p)
                    .and_then(|m| m.modified())
                    .unwrap_or(std::time::SystemTime::UNIX_EPOCH);
                let is_primary = p
                    .file_name()
                    .and_then(|n| n.to_str())
                    .is_some_and(|n| primary_names.contains(&n.to_ascii_lowercase()));
                (mtime, is_primary, p)
            })
            .collect();
        // Prefer the most recently generated .txt (e.g. Canada-1967-1967.txt over stale Canada.txt),
        // breaking equal timestamps in favor of the primary <AlbumName>.txt file.
        txt_files.sort_by(|a, b| {
            b.0.cmp(&a.0)
                .then_with(|| b.1.cmp(&a.1))
                .then_with(|| a.2.cmp(&b.2))
        });
        if let Some((_, _, newest)) = txt_files.into_iter().next() {
            return Some(newest);
        }
    }
    [
        album_dir.join(format!("{album_name}.txt")),
        album_dir.join(format!("{}.txt", album_name.replace(' ', "_"))),
        album_dir.join(format!("{}.txt", album_name.replace(' ', "-"))),
    ]
    .into_iter()
    .find(|p| p.is_file() && !crate::native_pdf::albumeasy::is_exported_legacy_txt_file(p))
}

pub(super) fn find_latest_album_stampalbum(album_dir: &Path, album_name: &str) -> Option<PathBuf> {
    let primary_names = [
        format!("{album_name}.stampalbum").to_ascii_lowercase(),
        format!("{}.stampalbum", album_name.replace(' ', "_")).to_ascii_lowercase(),
        format!("{}.stampalbum", album_name.replace(' ', "-")).to_ascii_lowercase(),
    ];
    if let Ok(entries) = std::fs::read_dir(album_dir) {
        let mut files: Vec<(std::time::SystemTime, bool, PathBuf)> = entries
            .filter_map(|e| e.ok())
            .map(|e| e.path())
            .filter(|p| {
                p.is_file()
                    && !is_backup_filename(p)
                    && p.extension()
                        .and_then(|ext| ext.to_str())
                        .is_some_and(|ext| ext.eq_ignore_ascii_case("stampalbum"))
            })
            .map(|p| {
                let mtime = std::fs::metadata(&p)
                    .and_then(|m| m.modified())
                    .unwrap_or(std::time::SystemTime::UNIX_EPOCH);
                let is_primary = p
                    .file_name()
                    .and_then(|n| n.to_str())
                    .is_some_and(|n| primary_names.contains(&n.to_ascii_lowercase()));
                (mtime, is_primary, p)
            })
            .collect();
        files.sort_by(|a, b| {
            b.0.cmp(&a.0)
                .then_with(|| b.1.cmp(&a.1))
                .then_with(|| a.2.cmp(&b.2))
        });
        if let Some((_, _, newest)) = files.into_iter().next() {
            return Some(newest);
        }
    }
    [
        album_dir.join(format!("{album_name}.stampalbum")),
        album_dir.join(format!("{}.stampalbum", album_name.replace(' ', "_"))),
        album_dir.join(format!("{}.stampalbum", album_name.replace(' ', "-"))),
    ]
    .into_iter()
    .find(|p| p.is_file())
}

fn inspect_native_todo_markers(path: &Path, check_recoverable: bool) -> (usize, usize) {
    use std::io::BufRead;
    let Ok(file) = std::fs::File::open(path) else {
        return (0, 0);
    };
    let mut total = 0usize;
    let mut recoverable = 0usize;
    for line in std::io::BufReader::new(file).lines().map_while(Result::ok) {
        let trimmed = line.trim_start();
        let rest_opt = trimmed
            .strip_prefix("# NATIVE-TODO:")
            .or_else(|| trimmed.strip_prefix("#NATIVE-TODO:"))
            .or_else(|| {
                let after_hash = trimmed.trim_start_matches('#').trim_start();
                if after_hash.len() >= 12 && after_hash[..12].eq_ignore_ascii_case("NATIVE-TODO:") {
                    Some(&after_hash[12..])
                } else {
                    None
                }
            });
        let Some(rest) = rest_opt else {
            continue;
        };
        total += 1;
        if check_recoverable {
            let code = rest.trim();
            let head = code
                .split(|c: char| c.is_whitespace() || c == '(')
                .next()
                .unwrap_or("");
            if !head.is_empty() && crate::native_pdf::albumeasy::is_supported_command(head) {
                recoverable += 1;
            }
        }
    }
    (total, recoverable)
}

fn is_valid_stampalbum_file(album_dir: &Path, sa_path: &Path) -> bool {
    let native_cfg = crate::config::with_album_config_override(album_dir, || {
        crate::config::load_effective_native_pdf_config("config.toml")
    })
    .ok();
    crate::native_pdf::albumeasy::validate_file_with_config(sa_path, native_cfg.as_ref()).is_ok()
}

fn is_converted_legacy_stampalbum(sa_path: &Path) -> bool {
    use std::io::BufRead;
    let Ok(file) = std::fs::File::open(sa_path) else {
        return false;
    };
    std::io::BufReader::new(file)
        .lines()
        .take(8)
        .map_while(Result::ok)
        .any(|line| {
            let trimmed = line.trim_start_matches('\u{feff}').trim();
            trimmed.starts_with("# Converted from ") && trimmed.ends_with(" for native_pdf")
        })
}

fn db_is_not_newer_than(db_path: &str, sa_path: &Path) -> bool {
    let Ok(sa_mtime) = std::fs::metadata(sa_path).and_then(|m| m.modified()) else {
        return false;
    };
    let db = Path::new(db_path);
    let mut latest_db = std::fs::metadata(db).and_then(|m| m.modified()).ok();
    let wal = PathBuf::from(format!("{db_path}-wal"));
    if let Ok(wal_mtime) = std::fs::metadata(&wal).and_then(|m| m.modified()) {
        latest_db = Some(match latest_db {
            Some(prev) => prev.max(wal_mtime),
            None => wal_mtime,
        });
    }
    match latest_db {
        Some(db_mtime) => db_mtime <= sa_mtime,
        None => true,
    }
}

fn filename_year_span(path: &Path) -> Option<(i32, i32)> {
    let stem = path.file_stem()?.to_str()?;
    let parts: Vec<&str> = stem.rsplitn(3, '-').collect();
    if parts.len() < 3 {
        return None;
    }
    let end = parts[0].parse::<i32>().ok()?;
    let start = parts[1].parse::<i32>().ok()?;
    if (1840..=2100).contains(&start) && (1840..=2100).contains(&end) && start <= end {
        Some((start, end))
    } else {
        None
    }
}

fn saved_sort_order_in_stampalbum(sa_path: &Path) -> Option<String> {
    use std::io::BufRead;
    let file = std::fs::File::open(sa_path).ok()?;
    for line in std::io::BufReader::new(file)
        .lines()
        .take(60)
        .map_while(Result::ok)
    {
        let trimmed = line.trim();
        if let Some(rest) = trimmed.strip_prefix("# Config:") {
            for token in rest.split_whitespace() {
                if let Some(val) = token
                    .strip_prefix("stamp_sort_order=")
                    .or_else(|| token.strip_prefix("sort_order="))
                {
                    let clean = val.trim().trim_matches('"');
                    if !clean.is_empty() {
                        return Some(clean.to_string());
                    }
                }
            }
        }
    }
    None
}

pub(super) fn active_converted_stampalbum_for_direct_render(
    album_dir: &Path,
    db_path: &str,
    album_name: &str,
    default_sort_mode: &str,
    req: &ReviewGeneratePdfRequest,
) -> Option<PathBuf> {
    let sa_path = find_latest_album_stampalbum(album_dir, album_name)?;
    if req.render_existing_stampalbum {
        return is_valid_stampalbum_file(album_dir, &sa_path).then_some(sa_path);
    }
    // Check all cheap metadata preconditions BEFORE running full Native PDF validation
    // so non-legacy .stampalbum files, edited DBs, filtered requests, or changed
    // sort/year selections never pay for a redundant parse+layout pass.
    if !req.filters.is_all() {
        return None;
    }
    if !is_converted_legacy_stampalbum(&sa_path) {
        return None;
    }
    if !db_is_not_newer_than(db_path, &sa_path) {
        return None;
    }
    // If the user explicitly requested a different sort mode than the baseline/saved
    // layout's sort order, regenerate so the newly chosen stamp order takes effect.
    if let Some(req_sort) = req
        .sort_mode
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        let baseline_sort = saved_sort_order_in_stampalbum(&sa_path)
            .unwrap_or_else(|| default_sort_mode.trim().to_string());
        if !baseline_sort.is_empty() && !req_sort.eq_ignore_ascii_case(&baseline_sort) {
            return None;
        }
    }
    // If ANY year bound was requested (start-only, end-only, or both), reuse the
    // converted source ONLY when its filename encodes an exact matching year span.
    if req.start_year.is_some() || req.end_year.is_some() {
        let (file_s, file_e) = filename_year_span(&sa_path)?;
        if req.start_year != Some(file_s) || req.end_year != Some(file_e) {
            return None;
        }
    }
    if !is_valid_stampalbum_file(album_dir, &sa_path) {
        return None;
    }
    Some(sa_path)
}

pub(in crate::review_ui) fn inspect_album_format_status(
    album_dir: &Path,
    album_name: &str,
) -> AlbumFormatStatus {
    inspect_album_format_status_with_known_valid(album_dir, album_name, None)
}

pub(super) fn inspect_album_format_status_with_known_valid(
    album_dir: &Path,
    album_name: &str,
    known_valid_stampalbum: Option<&Path>,
) -> AlbumFormatStatus {
    let latest_stampalbum = find_latest_album_stampalbum(album_dir, album_name);
    let latest_legacy_txt = find_latest_album_txt_for_conversion(album_dir, album_name);

    let stampalbum_file = latest_stampalbum
        .as_ref()
        .and_then(|p| p.file_name().map(|n| n.to_string_lossy().into_owned()));
    let legacy_txt_file = latest_legacy_txt
        .as_ref()
        .and_then(|p| p.file_name().map(|n| n.to_string_lossy().into_owned()));

    if let Some(ref sa_path) = latest_stampalbum {
        let has_legacy_txt = legacy_txt_file.is_some();
        let (native_todo_count, recoverable_todos) =
            inspect_native_todo_markers(sa_path, has_legacy_txt);
        let sa_name = stampalbum_file.as_deref().unwrap_or("album.stampalbum");
        let already_validated = known_valid_stampalbum.is_some_and(|known| known == sa_path);
        // Short-circuit: only run full Native PDF validation when a legacy .txt sibling
        // exists for repair AND this exact .stampalbum was not just validated/rendered.
        if let Some(ref txt_name) = legacy_txt_file
            && !already_validated
            && !is_valid_stampalbum_file(album_dir, sa_path)
        {
            let detail = format!(
                "Existing {sa_name} failed Native PDF validation. Click Convert to .stampalbum to repair or re-convert it from {txt_name}."
            );
            return AlbumFormatStatus {
                using_stampalbum: false,
                can_convert_to_stampalbum: true,
                can_export_txt: false,
                is_new_stampalbum_only: false,
                stampalbum_file,
                legacy_txt_file: Some(txt_name.clone()),
                native_todo_count,
                status_label: "Legacy .txt (repair needed)".to_string(),
                status_detail: detail,
            };
        }
        let status_detail = if recoverable_todos > 0 {
            let txt_name = legacy_txt_file.as_deref().unwrap_or("album.txt");
            format!(
                "Using {sa_name} ({recoverable_todos} previously unsupported command(s) are now supported in Native PDF — click Convert to .stampalbum to upgrade from {txt_name})."
            )
        } else if native_todo_count == 0 {
            format!(
                "Using {sa_name} going forward. You can export a legacy .txt copy anytime, while continuing with .stampalbum."
            )
        } else {
            format!(
                "Using {sa_name} going forward ({native_todo_count} # NATIVE-TODO note(s) commented). You can export a legacy .txt copy anytime."
            )
        };
        AlbumFormatStatus {
            using_stampalbum: true,
            can_convert_to_stampalbum: recoverable_todos > 0,
            can_export_txt: true,
            is_new_stampalbum_only: false,
            stampalbum_file,
            legacy_txt_file,
            native_todo_count,
            status_label: "Using .stampalbum".to_string(),
            status_detail,
        }
    } else if let Some(ref txt_name) = legacy_txt_file {
        AlbumFormatStatus {
            using_stampalbum: false,
            can_convert_to_stampalbum: true,
            can_export_txt: false,
            is_new_stampalbum_only: false,
            stampalbum_file: None,
            legacy_txt_file: Some(txt_name.clone()),
            native_todo_count: 0,
            status_label: "Legacy .txt".to_string(),
            status_detail: format!(
                "Legacy AlbumEasy source ({txt_name}) detected. Click Convert to .stampalbum to upgrade this country to .stampalbum going forward."
            ),
        }
    } else {
        AlbumFormatStatus {
            using_stampalbum: true,
            can_convert_to_stampalbum: false,
            can_export_txt: false,
            is_new_stampalbum_only: true,
            stampalbum_file: None,
            legacy_txt_file: None,
            native_todo_count: 0,
            status_label: "Using .stampalbum".to_string(),
            status_detail: "New country/theme starts in .stampalbum-only format. Click Generate PDF Now to create the .stampalbum file; you can export a legacy .txt copy anytime after generation."
                .to_string(),
        }
    }
}

pub(super) fn handle_pdf_convert_request(
    mut request: tiny_http::Request,
    input: &mut ReviewHandlersStateRequests,
) -> Option<tiny_http::Request> {
    let method = request.method().clone();
    let req_url = request.url().to_string();

    if method == Method::Get
        && (req_url == "/api/album-format-status"
            || req_url.starts_with("/api/album-format-status?"))
    {
        let album_dir = album_dir_for_ui(&input.db_path, &input.album_name);
        let status = inspect_album_format_status(&album_dir, &input.album_name);
        let resp_json = serde_json::to_string(&status).unwrap_or_else(|_| {
            "{\"using_stampalbum\":true,\"can_convert_to_stampalbum\":false,\"can_export_txt\":false,\"is_new_stampalbum_only\":true,\"stampalbum_file\":null,\"legacy_txt_file\":null,\"native_todo_count\":0,\"status_label\":\"Using .stampalbum\",\"status_detail\":\"\"}"
                .to_string()
        });
        let mut resp = Response::from_string(resp_json);
        if let Ok(h) = Header::from_bytes(&b"Content-Type"[..], &b"application/json"[..]) {
            resp = resp.with_header(h);
        }
        let _ = respond_secure(request, resp);
        return None;
    }

    if method == Method::Post && req_url == "/generate-pdf-now" {
        let mut body = String::new();
        if request.as_reader().read_to_string(&mut body).is_err() {
            let _ = respond_secure(
                request,
                review_pdf_error("Failed to read PDF generation request.", 400),
            );
            return None;
        }

        let Some(_pdf_generation_guard) = PdfGenerationGuard::try_acquire() else {
            let resp_json = serde_json::to_string(&BootstrapGeneratePdfResponse {
                ok: false,
                message:
                    "PDF generation already in progress. Please wait for it to complete."
                        .to_string(),
                generated_output_path: None,
                generated_pdf_path: None,
                action_log: Vec::new(),
                album_format_status: None,
            })
            .unwrap_or_else(|_| {
                "{\"ok\":false,\"message\":\"PDF generation already in progress\",\"generated_output_path\":null,\"generated_pdf_path\":null}"
                    .to_string()
            });

            let mut resp = Response::from_string(resp_json).with_status_code(StatusCode(409));
            if let Ok(h) = Header::from_bytes(&b"Content-Type"[..], &b"application/json"[..]) {
                resp = resp.with_header(h);
            }
            let _ = respond_secure(request, resp);
            return None;
        };

        let req = match serde_json::from_str::<ReviewGeneratePdfRequest>(&body) {
            Ok(req) => req,
            Err(error) => {
                let _ = respond_secure(
                    request,
                    review_pdf_error(&format!("Invalid PDF request: {error}"), 400),
                );
                return None;
            }
        };
        if let Err(error) = req.validate() {
            let _ = respond_secure(request, review_pdf_error(&error, 400));
            return None;
        }
        let t_total = std::time::Instant::now();
        let log_start = runtime_log_seq();
        let req_start_year = req.start_year;
        let req_end_year = req.end_year;
        let req_open_pdf = req.open_pdf;
        log_runtime_event(&format!(
            "[PDF] Starting PDF generation for '{}' (years: {:?}..={:?}, sort: {})",
            input.album_name,
            req_start_year,
            req_end_year,
            req.sort_mode.as_deref().unwrap_or("default")
        ));
        let t_filters_start = std::time::Instant::now();
        let prepared = if req.filters.is_all() {
            None
        } else {
            log_runtime_event("[PDF] Applying emission/format metadata filters...");
            match crate::album_globals::selection::prepare_pdf_stamps(
                &input.conn,
                &req.filters,
                req_start_year,
                req_end_year,
            ) {
                Ok(stamps) => {
                    log_runtime_event(&format!(
                        "[PDF] Selected {} filtered stamp(s)",
                        stamps.len()
                    ));
                    Some(stamps)
                }
                Err(error) => {
                    let _ = respond_secure(request, review_pdf_error(&error, 422));
                    return None;
                }
            }
        };
        let filters_ms = t_filters_start.elapsed().as_millis();

        log_runtime_event("[PDF] Checking local stamp images...");
        let (real_image_rows, local_real_files) = tokio::task::block_in_place(|| {
            tokio::runtime::Handle::current().block_on(best_effort_prepare_images_for_pdf(
                &input.conn,
                &input.album_name,
            ))
        });
        log_runtime_event(&format!(
            "[PDF] Image check complete: {} local image file(s) found for {} DB image row(s)",
            local_real_files, real_image_rows
        ));
        log_runtime_event("[PDF] Generating album layout (.txt / .stampalbum)...");
        let t_preflight_start = std::time::Instant::now();
        let album_dir = album_dir_for_ui(&input.db_path, &input.album_name);
        let direct_converted_source = active_converted_stampalbum_for_direct_render(
            &album_dir,
            &input.db_path,
            &input.album_name,
            &input.default_sort_mode,
            &req,
        );
        let stampalbum_only = if direct_converted_source.is_some() {
            true
        } else {
            inspect_album_format_status(&album_dir, &input.album_name).using_stampalbum
        };
        let preflight_status_ms = t_preflight_start.elapsed().as_millis();
        let t_gen_start = std::time::Instant::now();
        let mut generated_output_path = None;
        let mut generated_pdf_path = None;
        let mut rendered_valid_stampalbum: Option<PathBuf> = None;
        let message = match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            if let Some(ref sa_path) = direct_converted_source {
                log_runtime_event(&format!(
                    "[PDF] Rendering active converted .stampalbum directly: {}",
                    sa_path.display()
                ));
                return crate::config::with_album_config_override(&album_dir, || {
                    crate::album_globals::generated_artifacts_from_path(sa_path.clone(), Some(true))
                });
            }
            tokio::task::block_in_place(|| {
                tokio::runtime::Handle::current().block_on(
                    crate::config::with_sort_order_override_async(req.sort_mode.clone(), || {
                        crate::config::with_album_config_override_async(&album_dir, || async {
                            if let Some(stamps) = prepared {
                                crate::album_globals::generate_album_output_conn_with_prepared_pdf_and_format(
                                    &input.conn,
                                    &input.album_name,
                                    req_start_year,
                                    req_end_year,
                                    Some(true),
                                    stamps,
                                    stampalbum_only,
                                )
                                .await
                            } else {
                                crate::album_globals::generate_album_output_conn_with_pdf_override_and_format(
                                    &input.conn,
                                    &input.album_name,
                                    None::<fn(usize)>,
                                    req_start_year,
                                    req_end_year,
                                    Some(true),
                                    stampalbum_only,
                                )
                                .await
                            }
                        })
                    }),
                )
            })
        })) {
            Ok(artifacts) => {
                let has_output = !artifacts.output_txt_path.as_os_str().is_empty()
                    && artifacts.output_txt_path.exists();
                if has_output {
                    generated_output_path = Some(artifacts.output_txt_path.display().to_string());
                }
                if let Some(pdf_path) = artifacts.generated_pdf_path {
                    if artifacts
                        .output_txt_path
                        .extension()
                        .and_then(|e| e.to_str())
                        .is_some_and(|e| e.eq_ignore_ascii_case("stampalbum"))
                    {
                        rendered_valid_stampalbum = Some(artifacts.output_txt_path.clone());
                    }
                    let opened_pdf = if req_open_pdf {
                        open_local_path(&pdf_path)
                    } else {
                        false
                    };
                    generated_pdf_path = Some(pdf_path.display().to_string());
                    if direct_converted_source.is_some() {
                        if req_open_pdf && opened_pdf {
                            "Rendered PDF from active converted .stampalbum; opened PDF preview."
                                .to_string()
                        } else if req_open_pdf {
                            "Rendered PDF from active converted .stampalbum, but opening PDF preview failed."
                                .to_string()
                        } else {
                            "Rendered PDF from active converted .stampalbum.".to_string()
                        }
                    } else if real_image_rows > 0 && local_real_files == 0 {
                        "Album text and PDF generation completed. Warning: no local real stamp images were found, so placeholders may dominate output.".to_string()
                    } else if req_open_pdf && opened_pdf {
                        "Album text and PDF generation completed; opened PDF preview.".to_string()
                    } else if req_open_pdf {
                        "Album text and PDF generation completed, but opening PDF preview failed."
                            .to_string()
                    } else {
                        "Album text and PDF generation completed.".to_string()
                    }
                } else if !has_output {
                    match artifacts.pdf_failure_reason {
                        Some(reason) => format!("Album generation failed: {reason}"),
                        None => {
                            "Album generation failed before producing an output file.".to_string()
                        }
                    }
                } else {
                    let base = "Album text generated, but no PDF was produced.";
                    if let Some(reason) = artifacts.pdf_failure_reason {
                        format!("{} Reason: {}", base, reason)
                    } else {
                        format!("{} Check PDF renderer configuration/logs.", base)
                    }
                }
            }
            Err(_) => "Album/PDF generation failed unexpectedly (panic).".to_string(),
        };
        let generate_and_render_ms = t_gen_start.elapsed().as_millis();

        let t_post_status_start = std::time::Instant::now();
        let format_status = inspect_album_format_status_with_known_valid(
            &album_dir,
            &input.album_name,
            rendered_valid_stampalbum.as_deref(),
        );
        let post_status_ms = t_post_status_start.elapsed().as_millis();
        let total_ms = t_total.elapsed().as_millis();
        let timing_line = format!(
            "[PDF][Timing] total={total_ms}ms (filters={filters_ms}ms, preflight_status={preflight_status_ms}ms, generate_and_render={generate_and_render_ms}ms, post_status={post_status_ms}ms)"
        );
        log::info!("{timing_line}");
        log_runtime_event(&timing_line);
        let resp_json = serde_json::to_string(&BootstrapGeneratePdfResponse {
            ok: generated_output_path.is_some(),
            message,
            generated_output_path,
            generated_pdf_path,
            action_log: get_runtime_log_since(log_start),
            album_format_status: Some(format_status),
        })
        .unwrap_or_else(|_| {
            "{\"ok\":false,\"message\":\"serialization failed\",\"generated_output_path\":null,\"generated_pdf_path\":null}"
                .to_string()
        });

        let mut resp = Response::from_string(resp_json);
        if let Ok(h) = Header::from_bytes(&b"Content-Type"[..], &b"application/json"[..]) {
            resp = resp.with_header(h);
        }
        let _ = respond_secure(request, resp);
        return None;
    }

    if method == Method::Post && req_url == "/convert-to-stampalbum" {
        let log_start = runtime_log_seq();
        let album_dir = album_dir_for_ui(&input.db_path, &input.album_name);
        let current_status = inspect_album_format_status(&album_dir, &input.album_name);
        if current_status.using_stampalbum && !current_status.can_convert_to_stampalbum {
            let msg = if current_status.is_new_stampalbum_only {
                "This country/theme already starts in .stampalbum-only format. Click Generate PDF Now to create its .stampalbum file.".to_string()
            } else {
                format!(
                    "This country is already using {} going forward. Use Export .txt if you need a legacy AlbumEasy compatibility copy.",
                    current_status
                        .stampalbum_file
                        .as_deref()
                        .unwrap_or(".stampalbum")
                )
            };
            log_runtime_event(&format!("[Convert] {msg}"));
            let response = ReviewConvertStampalbumResponse {
                ok: false,
                message: msg,
                source_path: None,
                output_path: current_status
                    .stampalbum_file
                    .as_ref()
                    .map(|f| album_dir.join(f).display().to_string()),
                total_lines: 0,
                supported_commands: 0,
                unsupported_commands: Vec::new(),
                validated_pages: None,
                changes: Vec::new(),
                issues: Vec::new(),
                action_log: get_runtime_log_since(log_start),
                album_format_status: Some(current_status),
            };
            let resp_json = serde_json::to_string(&response).unwrap_or_else(|_| {
                "{\"ok\":false,\"message\":\"already using .stampalbum\"}".to_string()
            });
            let mut resp = Response::from_string(resp_json).with_status_code(StatusCode(409));
            if let Ok(h) = Header::from_bytes(&b"Content-Type"[..], &b"application/json"[..]) {
                resp = resp.with_header(h);
            }
            let _ = respond_secure(request, resp);
            return None;
        }
        log_runtime_event(&format!(
            "[Convert] Looking for album .txt file in '{}'",
            album_dir.display()
        ));
        let source_path = find_latest_album_txt_for_conversion(&album_dir, &input.album_name);

        let response = match source_path {
            Some(src) => {
                let output_path = src.with_extension("stampalbum");
                let existed_before = output_path.exists();
                match crate::native_pdf::albumeasy::convert_txt_to_stampalbum(&src, &output_path) {
                    Ok(report) => {
                        let mut issues = report.issues;
                        let mut validated_pages = None;
                        log_runtime_event("[Convert] Running dry-run Native PDF validation...");
                        let native_cfg_res =
                            crate::config::with_album_config_override(&album_dir, || {
                                crate::config::load_effective_native_pdf_config("config.toml")
                            });
                        match native_cfg_res {
                            Ok(native_cfg) => {
                                match crate::native_pdf::albumeasy::validate_file_with_config(
                                    &output_path,
                                    Some(&native_cfg),
                                ) {
                                    Ok(pages) => {
                                        validated_pages = Some(pages);
                                        log_runtime_event(&format!(
                                            "[Convert] Dry-run Native PDF check passed: {} page(s) ready.",
                                            pages
                                        ));
                                    }
                                    Err(val_err) => {
                                        log_runtime_event(&format!(
                                            "[Convert] Dry-run Native PDF check found an issue: {}",
                                            val_err
                                        ));
                                        let mut issue =
                                            crate::native_pdf::albumeasy::suggest_for_validation_error(
                                                &val_err,
                                            );
                                        let exact_source_line = issue.line.and_then(|conv_line| {
                                            conv_line.checked_sub(1).and_then(|idx| {
                                                report
                                                    .emitted_to_source_line
                                                    .get(idx)
                                                    .copied()
                                                    .flatten()
                                            })
                                        });
                                        let resolved_orig_line = exact_source_line.or_else(|| {
                                            if let (Ok(src_txt), Ok(conv_sa)) = (
                                                std::fs::read_to_string(&src),
                                                std::fs::read_to_string(&output_path),
                                            ) {
                                                crate::native_pdf::albumeasy::resolve_source_line_for_converted_error(
                                                    &src_txt,
                                                    &conv_sa,
                                                    issue.line,
                                                    issue.command.as_deref(),
                                                )
                                            } else {
                                                None
                                            }
                                        });
                                        if let Some(orig_line) = resolved_orig_line {
                                            if let Some(conv_line) = issue.line
                                                && orig_line != conv_line
                                            {
                                                issue.message = issue.message.replace(
                                                    &format!("Line {conv_line}"),
                                                    &format!("Line {orig_line}"),
                                                );
                                            }
                                            issue.line = Some(orig_line);
                                        }
                                        issues.push(issue);
                                    }
                                }
                            }
                            Err(cfg_err) => {
                                log_runtime_event(&format!(
                                    "[Convert] Config validation issue: {}",
                                    cfg_err
                                ));
                                issues.push(
                                    crate::native_pdf::albumeasy::suggest_for_validation_error(
                                        &cfg_err,
                                    ),
                                );
                            }
                        }

                        let src_name = src
                            .file_name()
                            .map(|n| n.to_string_lossy().into_owned())
                            .unwrap_or_else(|| src.display().to_string());
                        let out_name = output_path
                            .file_name()
                            .map(|n| n.to_string_lossy().into_owned())
                            .unwrap_or_else(|| output_path.display().to_string());
                        let error_count = issues
                            .iter()
                            .filter(|i| i.severity.eq_ignore_ascii_case("error"))
                            .count();
                        let converted_cleanly = error_count == 0;
                        if converted_cleanly {
                            // Pin this country to native_pdf / .stampalbum going forward.
                            if let Err(pin_err) = pin_album_pdf_renderer_native(
                                &album_dir,
                                &input.album_name,
                                "config.toml",
                                "StampAlbumGenerator2HelpManual.pdf",
                                "config_template.toml",
                            ) {
                                log_runtime_event(&format!(
                                    "[Convert] Note: could not update local config.toml renderer preference: {pin_err}"
                                ));
                            }
                            input.pdf_renderer = "native_pdf".to_string();
                        } else if !existed_before {
                            // Do not leave a broken newly-created .stampalbum activating .stampalbum mode.
                            let _ = std::fs::remove_file(&output_path);
                        }
                        let msg = if !converted_cleanly {
                            format!(
                                "Conversion check for {src_name} found {} validation issue(s) — see suggestions. Original .txt preserved.",
                                error_count
                            )
                        } else if let Some(pages) = validated_pages {
                            if report.unsupported_commands.is_empty() {
                                format!(
                                    "Converted {src_name} -> {out_name} ({} commands ready; {} page(s) validated; 0 issues). Now using .stampalbum going forward; original .txt preserved.",
                                    report.supported_commands, pages
                                )
                            } else {
                                format!(
                                    "Converted {src_name} -> {out_name} ({} commands ready; {} page(s) validated; {} unsupported commented with # NATIVE-TODO). Now using .stampalbum going forward; original .txt preserved.",
                                    report.supported_commands,
                                    pages,
                                    report.unsupported_commands.len()
                                )
                            }
                        } else {
                            format!(
                                "Converted {src_name} -> {out_name} ({} commands ready; {} unsupported). Now using .stampalbum going forward; original .txt preserved.",
                                report.supported_commands,
                                report.unsupported_commands.len()
                            )
                        };
                        log_runtime_event(&format!("Review UI: {}", msg));
                        let updated_status =
                            inspect_album_format_status(&album_dir, &input.album_name);
                        ReviewConvertStampalbumResponse {
                            ok: converted_cleanly,
                            message: msg,
                            source_path: Some(src.display().to_string()),
                            output_path: if converted_cleanly {
                                Some(output_path.display().to_string())
                            } else {
                                None
                            },
                            total_lines: report.total_lines,
                            supported_commands: report.supported_commands,
                            unsupported_commands: report.unsupported_commands,
                            validated_pages,
                            changes: report.changes,
                            issues,
                            action_log: get_runtime_log_since(log_start),
                            album_format_status: Some(updated_status),
                        }
                    }
                    Err(err) => {
                        log_runtime_event(&format!(
                            "[Convert] Failed to convert '{}': {}",
                            src.display(),
                            err
                        ));
                        let updated_status =
                            inspect_album_format_status(&album_dir, &input.album_name);
                        ReviewConvertStampalbumResponse {
                            ok: false,
                            message: format!("Conversion to .stampalbum failed: {err}"),
                            source_path: Some(src.display().to_string()),
                            output_path: Some(output_path.display().to_string()),
                            total_lines: 0,
                            supported_commands: 0,
                            unsupported_commands: Vec::new(),
                            validated_pages: None,
                            changes: Vec::new(),
                            issues: vec![
                                crate::native_pdf::albumeasy::suggest_for_validation_error(&err),
                            ],
                            action_log: get_runtime_log_since(log_start),
                            album_format_status: Some(updated_status),
                        }
                    }
                }
            }
            None => {
                log_runtime_event(&format!(
                    "[Convert] No .txt file found in '{}'",
                    album_dir.display()
                ));
                let updated_status = inspect_album_format_status(&album_dir, &input.album_name);
                ReviewConvertStampalbumResponse {
                    ok: false,
                    message: format!(
                        "No album .txt file found in '{}'.",
                        album_dir.display()
                    ),
                    source_path: None,
                    output_path: None,
                    total_lines: 0,
                    supported_commands: 0,
                    unsupported_commands: Vec::new(),
                    validated_pages: None,
                    changes: Vec::new(),
                    issues: vec![crate::native_pdf::albumeasy::ConversionIssue {
                        severity: "error".to_string(),
                        line: None,
                        command: None,
                        message: format!(
                            "No album .txt file was found in '{}'.",
                            album_dir.display()
                        ),
                        suggestion: "Click 'Generate PDF Now' first to generate the album file for this country, or place an existing AlbumEasy .txt file in the album folder and try again."
                            .to_string(),
                    }],
                    action_log: get_runtime_log_since(log_start),
                    album_format_status: Some(updated_status),
                }
            }
        };

        let resp_json = serde_json::to_string(&response).unwrap_or_else(|_| {
            "{\"ok\":false,\"message\":\"serialization failed\",\"source_path\":null,\"output_path\":null,\"total_lines\":0,\"supported_commands\":0,\"unsupported_commands\":[],\"validated_pages\":null,\"changes\":[],\"issues\":[],\"action_log\":[]}"
                .to_string()
        });
        let mut resp = Response::from_string(resp_json);
        if let Ok(h) = Header::from_bytes(&b"Content-Type"[..], &b"application/json"[..]) {
            resp = resp.with_header(h);
        }
        let _ = respond_secure(request, resp);
        return None;
    }

    if method == Method::Get
        && (req_url == "/api/album-convert-source"
            || req_url.starts_with("/api/album-convert-source?"))
    {
        let album_dir = album_dir_for_ui(&input.db_path, &input.album_name);
        let (status_code, response) =
            match find_latest_album_txt_for_conversion(&album_dir, &input.album_name) {
                Some(src) => match std::fs::read_to_string(&src) {
                    Ok(content) => {
                        let line_count = content.lines().count();
                        let file_name = src
                            .file_name()
                            .map(|n| n.to_string_lossy().into_owned())
                            .unwrap_or_else(|| src.display().to_string());
                        (
                            StatusCode(200),
                            ReviewConvertSourceResponse {
                                ok: true,
                                message: format!("Loaded {file_name} ({line_count} lines)."),
                                path: Some(src.display().to_string()),
                                file_name: Some(file_name),
                                content,
                                line_count,
                            },
                        )
                    }
                    Err(err) => (
                        StatusCode(500),
                        ReviewConvertSourceResponse {
                            ok: false,
                            message: format!("Could not read source .txt file: {err}"),
                            path: Some(src.display().to_string()),
                            file_name: None,
                            content: String::new(),
                            line_count: 0,
                        },
                    ),
                },
                None => (
                    StatusCode(404),
                    ReviewConvertSourceResponse {
                        ok: false,
                        message: format!(
                            "No editable legacy .txt file found in '{}'.",
                            album_dir.display()
                        ),
                        path: None,
                        file_name: None,
                        content: String::new(),
                        line_count: 0,
                    },
                ),
            };
        let resp_json = serde_json::to_string(&response).unwrap_or_else(|_| {
            "{\"ok\":false,\"message\":\"serialization failed\",\"path\":null,\"file_name\":null,\"content\":\"\",\"line_count\":0}"
                .to_string()
        });
        let mut resp = Response::from_string(resp_json).with_status_code(status_code);
        if let Ok(h) = Header::from_bytes(&b"Content-Type"[..], &b"application/json"[..]) {
            resp = resp.with_header(h);
        }
        let _ = respond_secure(request, resp);
        return None;
    }

    if method == Method::Post && req_url == "/api/album-convert-source" {
        let album_dir = album_dir_for_ui(&input.db_path, &input.album_name);
        let mut body = String::new();
        if request.as_reader().read_to_string(&mut body).is_err() {
            let _ = respond_secure(request, Response::empty(StatusCode(400)));
            return None;
        }
        let parsed: Result<ReviewSaveConvertSourceRequest, _> = serde_json::from_str(&body);
        let (status_code, response) = match parsed {
            Ok(req) => {
                if req.content.trim().is_empty() {
                    (
                        StatusCode(400),
                        ReviewSaveConvertSourceResponse {
                            ok: false,
                            message: "Source .txt content cannot be empty.".to_string(),
                            path: None,
                            backup_path: None,
                            line_count: 0,
                        },
                    )
                } else {
                    match find_latest_album_txt_for_conversion(&album_dir, &input.album_name) {
                        Some(src) => {
                            match crate::file_utils::backup_existing_file_timestamped(&src) {
                                Err(err) => {
                                    let msg = format!(
                                        "Could not create automatic backup before saving ({err}); original source .txt was left untouched."
                                    );
                                    log_runtime_event(&format!("[Convert Edit] Error: {msg}"));
                                    (
                                        StatusCode(500),
                                        ReviewSaveConvertSourceResponse {
                                            ok: false,
                                            message: msg,
                                            path: Some(src.display().to_string()),
                                            backup_path: None,
                                            line_count: 0,
                                        },
                                    )
                                }
                                Ok(backup_opt) => {
                                    let backup_path = backup_opt.map(|b| b.display().to_string());
                                    let normalized = if req.content.ends_with('\n') {
                                        req.content
                                    } else {
                                        format!("{}\n", req.content)
                                    };
                                    let line_count = normalized.lines().count();
                                    match std::fs::write(&src, &normalized) {
                                        Ok(()) => {
                                            let file_name = src
                                                .file_name()
                                                .map(|n| n.to_string_lossy().into_owned())
                                                .unwrap_or_else(|| src.display().to_string());
                                            let msg = match backup_path.as_deref() {
                                                Some(bp) => format!(
                                                    "Saved {file_name} ({line_count} lines). Previous copy backed up to {bp}."
                                                ),
                                                None => {
                                                    format!(
                                                        "Saved {file_name} ({line_count} lines)."
                                                    )
                                                }
                                            };
                                            log_runtime_event(&format!("[Convert Edit] {msg}"));
                                            (
                                                StatusCode(200),
                                                ReviewSaveConvertSourceResponse {
                                                    ok: true,
                                                    message: msg,
                                                    path: Some(src.display().to_string()),
                                                    backup_path,
                                                    line_count,
                                                },
                                            )
                                        }
                                        Err(err) => (
                                            StatusCode(500),
                                            ReviewSaveConvertSourceResponse {
                                                ok: false,
                                                message: format!(
                                                    "Failed to save source .txt: {err}"
                                                ),
                                                path: Some(src.display().to_string()),
                                                backup_path,
                                                line_count: 0,
                                            },
                                        ),
                                    }
                                }
                            }
                        }
                        None => (
                            StatusCode(404),
                            ReviewSaveConvertSourceResponse {
                                ok: false,
                                message: format!(
                                    "No editable legacy .txt file found in '{}'.",
                                    album_dir.display()
                                ),
                                path: None,
                                backup_path: None,
                                line_count: 0,
                            },
                        ),
                    }
                }
            }
            Err(err) => (
                StatusCode(400),
                ReviewSaveConvertSourceResponse {
                    ok: false,
                    message: format!("Invalid save request: {err}"),
                    path: None,
                    backup_path: None,
                    line_count: 0,
                },
            ),
        };
        let resp_json = serde_json::to_string(&response).unwrap_or_else(|_| {
            "{\"ok\":false,\"message\":\"serialization failed\",\"path\":null,\"backup_path\":null,\"line_count\":0}"
                .to_string()
        });
        let mut resp = Response::from_string(resp_json).with_status_code(status_code);
        if let Ok(h) = Header::from_bytes(&b"Content-Type"[..], &b"application/json"[..]) {
            resp = resp.with_header(h);
        }
        let _ = respond_secure(request, resp);
        return None;
    }

    if method == Method::Post && req_url == "/export-stampalbum-to-txt" {
        let log_start = runtime_log_seq();
        let album_dir = album_dir_for_ui(&input.db_path, &input.album_name);
        let mut body = String::new();
        if request.as_reader().read_to_string(&mut body).is_err() {
            let _ = respond_secure(request, Response::empty(StatusCode(400)));
            return None;
        }
        let parsed: Result<ReviewExportTxtRequest, _> = if body.trim().is_empty() {
            Ok(ReviewExportTxtRequest {
                acknowledged: false,
            })
        } else {
            serde_json::from_str(&body)
        };
        let acknowledged = match parsed {
            Ok(req) => req.acknowledged,
            Err(err) => {
                let status = inspect_album_format_status(&album_dir, &input.album_name);
                let resp_json = serde_json::to_string(&ReviewExportTxtResponse {
                    ok: false,
                    message: format!("Invalid export request: {err}"),
                    source_path: None,
                    output_path: None,
                    backup_path: None,
                    total_lines: 0,
                    preserved_commands: 0,
                    mapped_commands: 0,
                    omitted_native_commands: 0,
                    omitted_command_names: Vec::new(),
                    changes: Vec::new(),
                    action_log: get_runtime_log_since(log_start),
                    album_format_status: Some(status),
                })
                .unwrap_or_else(|_| "{\"ok\":false,\"message\":\"invalid request\"}".to_string());
                let mut resp = Response::from_string(resp_json).with_status_code(StatusCode(400));
                if let Ok(h) = Header::from_bytes(&b"Content-Type"[..], &b"application/json"[..]) {
                    resp = resp.with_header(h);
                }
                let _ = respond_secure(request, resp);
                return None;
            }
        };

        if !acknowledged {
            let status = inspect_album_format_status(&album_dir, &input.album_name);
            let resp_json = serde_json::to_string(&ReviewExportTxtResponse {
                ok: false,
                message: "Please check the confirmation box acknowledging that native .stampalbum values will be omitted and the exported .txt will not look the same.".to_string(),
                source_path: None,
                output_path: None,
                backup_path: None,
                total_lines: 0,
                preserved_commands: 0,
                mapped_commands: 0,
                omitted_native_commands: 0,
                omitted_command_names: Vec::new(),
                changes: Vec::new(),
                action_log: get_runtime_log_since(log_start),
                album_format_status: Some(status),
            })
            .unwrap_or_else(|_| "{\"ok\":false,\"message\":\"confirmation required\"}".to_string());
            let mut resp = Response::from_string(resp_json).with_status_code(StatusCode(400));
            if let Ok(h) = Header::from_bytes(&b"Content-Type"[..], &b"application/json"[..]) {
                resp = resp.with_header(h);
            }
            let _ = respond_secure(request, resp);
            return None;
        }

        log_runtime_event(&format!(
            "[Export TXT] Looking for active .stampalbum file in '{}'",
            album_dir.display()
        ));
        let source_path = find_latest_album_stampalbum(&album_dir, &input.album_name);
        let (status_code, response) = match source_path {
            Some(src) => {
                let output_path = src.with_extension("txt");
                match crate::native_pdf::albumeasy::export_stampalbum_to_txt(&src, &output_path) {
                    Ok(report) => {
                        let src_name = src
                            .file_name()
                            .map(|n| n.to_string_lossy().into_owned())
                            .unwrap_or_else(|| src.display().to_string());
                        let out_name = output_path
                            .file_name()
                            .map(|n| n.to_string_lossy().into_owned())
                            .unwrap_or_else(|| output_path.display().to_string());
                        let msg = format!(
                            "Exported legacy AlbumEasy copy {src_name} -> {out_name} ({} commands preserved, {} mapped, {} native-only omitted). This country continues using .stampalbum.",
                            report.preserved_commands,
                            report.mapped_commands,
                            report.omitted_native_commands
                        );
                        log_runtime_event(&format!("[Export TXT] {msg}"));
                        let status = inspect_album_format_status(&album_dir, &input.album_name);
                        (
                            StatusCode(200),
                            ReviewExportTxtResponse {
                                ok: true,
                                message: msg,
                                source_path: Some(report.source_path),
                                output_path: Some(report.output_path),
                                backup_path: report.backup_path,
                                total_lines: report.total_lines,
                                preserved_commands: report.preserved_commands,
                                mapped_commands: report.mapped_commands,
                                omitted_native_commands: report.omitted_native_commands,
                                omitted_command_names: report.omitted_command_names,
                                changes: report.changes,
                                action_log: get_runtime_log_since(log_start),
                                album_format_status: Some(status),
                            },
                        )
                    }
                    Err(err) => {
                        log_runtime_event(&format!(
                            "[Export TXT] Failed to export '{}': {}",
                            src.display(),
                            err
                        ));
                        let status = inspect_album_format_status(&album_dir, &input.album_name);
                        (
                            StatusCode(500),
                            ReviewExportTxtResponse {
                                ok: false,
                                message: format!("Export to legacy .txt failed: {err}"),
                                source_path: Some(src.display().to_string()),
                                output_path: Some(output_path.display().to_string()),
                                backup_path: None,
                                total_lines: 0,
                                preserved_commands: 0,
                                mapped_commands: 0,
                                omitted_native_commands: 0,
                                omitted_command_names: Vec::new(),
                                changes: Vec::new(),
                                action_log: get_runtime_log_since(log_start),
                                album_format_status: Some(status),
                            },
                        )
                    }
                }
            }
            None => {
                let msg = format!(
                    "No .stampalbum file found in '{}'. Click Generate PDF Now first to create a .stampalbum file before exporting a legacy .txt copy.",
                    album_dir.display()
                );
                log_runtime_event(&format!("[Export TXT] {msg}"));
                let status = inspect_album_format_status(&album_dir, &input.album_name);
                (
                    StatusCode(404),
                    ReviewExportTxtResponse {
                        ok: false,
                        message: msg,
                        source_path: None,
                        output_path: None,
                        backup_path: None,
                        total_lines: 0,
                        preserved_commands: 0,
                        mapped_commands: 0,
                        omitted_native_commands: 0,
                        omitted_command_names: Vec::new(),
                        changes: Vec::new(),
                        action_log: get_runtime_log_since(log_start),
                        album_format_status: Some(status),
                    },
                )
            }
        };

        let resp_json = serde_json::to_string(&response)
            .unwrap_or_else(|_| "{\"ok\":false,\"message\":\"serialization failed\"}".to_string());
        let mut resp = Response::from_string(resp_json).with_status_code(status_code);
        if let Ok(h) = Header::from_bytes(&b"Content-Type"[..], &b"application/json"[..]) {
            resp = resp.with_header(h);
        }
        let _ = respond_secure(request, resp);
        return None;
    }

    if method == Method::Post && req_url == "/open-local-path" {
        let mut body = String::new();
        if request.as_reader().read_to_string(&mut body).is_err() {
            let _ = respond_secure(request, Response::empty(StatusCode(400)));
            return None;
        }

        let parsed_body: Result<serde_json::Value, _> = serde_json::from_str(&body);
        let path_str = parsed_body
            .as_ref()
            .ok()
            .and_then(|v| v.get("path"))
            .and_then(|v| v.as_str())
            .map(|s| s.trim().to_string())
            .unwrap_or_default();

        let (status_code, response_json) = if path_str.is_empty() {
            (
                StatusCode(400),
                serde_json::json!({ "ok": false, "message": "Missing PDF path." }).to_string(),
            )
        } else {
            let path = std::path::Path::new(&path_str);
            let is_pdf = path
                .extension()
                .and_then(|ext| ext.to_str())
                .map(|ext| ext.eq_ignore_ascii_case("pdf"))
                .unwrap_or(false);

            if !is_pdf {
                (
                    StatusCode(400),
                    serde_json::json!({ "ok": false, "message": "Preview only supports PDF files." }).to_string(),
                )
            } else if !path.exists() || !path.is_file() {
                (
                    StatusCode(404),
                    serde_json::json!({ "ok": false, "message": "PDF file not found." })
                        .to_string(),
                )
            } else {
                if open_local_path(path) {
                    (
                        StatusCode(200),
                        serde_json::json!({ "ok": true, "message": "Opened PDF preview." })
                            .to_string(),
                    )
                } else {
                    (
                        StatusCode(500),
                        serde_json::json!({ "ok": false, "message": "Failed to open PDF in the default viewer/browser." })
                            .to_string(),
                    )
                }
            }
        };

        let mut resp = Response::from_string(response_json).with_status_code(status_code);
        if let Ok(h) = Header::from_bytes(&b"Content-Type"[..], &b"application/json"[..]) {
            resp = resp.with_header(h);
        }
        let _ = respond_secure(request, resp);
        return None;
    }

    if method == Method::Post && req_url == "/api/open-country-folder" {
        let folder = album_dir_for_ui(&input.db_path, &input.album_name);
        let folder_str = folder.to_string_lossy().to_string();
        let opened = open_folder_in_file_manager(&folder_str);
        let resp_json = if opened {
            serde_json::json!({ "ok": true, "path": folder_str }).to_string()
        } else {
            serde_json::json!({
                "ok": false,
                "message": "could not open folder",
                "path": folder_str
            })
            .to_string()
        };
        let mut resp = Response::from_string(resp_json);
        if let Ok(h) = Header::from_bytes(&b"Content-Type"[..], &b"application/json"[..]) {
            resp = resp.with_header(h);
        }
        let _ = respond_secure(request, resp);
        return None;
    }

    Some(request)
}
