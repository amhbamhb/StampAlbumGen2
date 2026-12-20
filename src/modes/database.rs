use super::colnect_inbox::{parse_colnect_csv_filename, run_colnect_inbox_mode};
use super::{canonical_album_dir_name, has_downloaded_images, resolve_runtime_albums_root};
use crate::progress::ProgressIndicator;

/// Run the database-only mode (generate album from existing database)
pub async fn run_database_mode(
    cli: &crate::cli::Cli,
    show_progress: bool,
) -> Result<(), Box<dyn std::error::Error>> {
    use log::{error, info, warn};

    if cli.source == "colnectexport" && cli.colnect_inbox.is_some() {
        return run_colnect_inbox_mode(cli, show_progress).await;
    }

    // Output-only mode: use the provided db_path and album_name
    let progress = ProgressIndicator::new_with_config(show_progress);
    progress.set_message("🔍 Initializing database mode...");

    // Infer db_path from CSV filename if not provided
    let inferred_db_path;
    let db_path = if let Some(path) = cli.db_path.as_ref() {
        path
    } else if let Some(csv_path) = cli.colnect_csv.as_ref() {
        // Parse CSV filename to extract country and year
        // Format: en_stamps_csv_list_country_13-Australia_year_1975.csv
        progress.set_message("🔍 Inferring database path from CSV filename...");
        let inferred_country = cli
            .site_name
            .clone()
            .or_else(|| parse_colnect_csv_filename(csv_path).map(|(country, _year)| country))
            .or_else(|| cli.album_name.clone());

        if let Some(country) = inferred_country {
            let canonical = canonical_album_dir_name(&country);
            inferred_db_path = resolve_runtime_albums_root()
                .join(&canonical)
                .join(format!("{}.db", canonical))
                .to_string_lossy()
                .to_string();
            info!("Inferred database path: {}", inferred_db_path);
            &inferred_db_path
        } else {
            progress.finish_with_error("Could not infer database path from CSV filename");
            return Err("No --db-path provided and could not infer from CSV filename. Please provide --db-path or use a standard Colnect CSV filename format.".into());
        }
    } else {
        progress.finish_with_error("No database path provided");
        return Err("No --db-path provided. Please specify --db-path for database mode.".into());
    };

    progress.set_message(&format!("📁 Checking database path: {}", db_path));

    // Ensure parent directory exists and attempt to create the DB file if missing
    if let Some(parent) = std::path::Path::new(&db_path).parent()
        && !parent.exists()
    {
        progress.set_message(&format!(
            "📁 Creating parent directory: {}",
            parent.display()
        ));
        if let Err(e) = std::fs::create_dir_all(parent) {
            progress.finish_with_error(&format!("Failed to create parent directory: {}", e));
            eprintln!(
                "Failed to create parent directory for DB '{}': {}",
                parent.display(),
                e
            );
            return Err(e.into());
        }
    }
    if !std::path::Path::new(&db_path).exists() {
        progress.set_message("📝 Creating new database file...");
        match std::fs::File::create(db_path) {
            Ok(_) => (),
            Err(e) => {
                progress.finish_with_error(&format!("Failed to create DB file: {}", e));
                eprintln!("Failed to create DB file '{}': {}", db_path, e);
                return Err(e.into());
            }
        }
    }

    // Try opening the DB now to detect corrupt/non-sqlite files early and
    // provide a friendly message with suggestions rather than panicking later.
    // Open the database once and hand a reference to the generator.
    progress.set_message("🔗 Opening database connection...");
    let conn = match crate::db_utils::init_db(db_path) {
        Ok(c) => c,
        Err(e) => {
            progress.finish_with_error(&format!("Database connection failed: {}", e));
            eprintln!("Failed to open database '{}': {}", db_path, e);
            eprintln!("Possible causes:");
            eprintln!("  - The file is not a SQLite database or is corrupted");
            eprintln!("  - File permissions prevent opening the file");
            eprintln!("  - Path points to a directory rather than a file");
            eprintln!("Possible fixes:");
            eprintln!(
                "  - Check the file: 'file {}' or try 'sqlite3 {} .dump' to inspect",
                db_path, db_path
            );
            eprintln!(
                "  - Remove or move the corrupt file so the program can create a new DB: rm {}",
                db_path
            );
            eprintln!("  - Ensure the path is correct and you have read/write permissions");
            return Err(e.into());
        }
    };
    // Determine album output/storage base from DB path so generated TXT and
    // image folder remain aligned across StampWorld and Colnect runs.
    let db_stem = std::path::Path::new(db_path)
        .file_stem()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| "Album".to_string());
    if let Some(name) = &cli.album_name
        && canonical_album_dir_name(name).to_lowercase() != db_stem.to_lowercase()
    {
        warn!(
            "album-name '{}' differs from DB base '{}'; using '{}' so output and images stay in one folder",
            name, db_stem, db_stem
        );
        eprintln!(
            "Warning: --album-name '{}' differs from DB base '{}'. Using '{}' to keep output and images together.",
            name, db_stem, db_stem
        );
    }
    let album_name = db_stem;

    // If Colnect is being ingested before StampWorld images exist, continue
    // but warn clearly so users understand why album pages may have placeholders.
    if cli.colnect_csv.is_some() {
        let images_dir = std::path::Path::new(db_path)
            .parent()
            .map(|p| p.join("images"))
            .unwrap_or_else(|| std::path::PathBuf::from("images"));
        if !has_downloaded_images(&images_dir) {
            let msg = format!(
                "⚠️ Colnect import is running before StampWorld images were found in '{}'. Recommended flow: run StampWorld first, then Colnect to enrich metadata.",
                images_dir.display()
            );
            warn!("{}", msg);
            progress.set_message(&msg);
            eprintln!("{}", msg);
        }
    }

    // Ingest Colnect CSV if provided (for colnectexport source)
    if let Some(csv_path) = &cli.colnect_csv {
        progress.set_message(&format!("📥 Ingesting Colnect CSV: {}", csv_path));
        match crate::colnect::parser::parse_csv(csv_path) {
            Ok(stamps) => {
                let default_catalog_code =
                    crate::config::load_config("config.toml").effective_default_catalog_code();
                match crate::colnect::ingest::ingest_colnect_data_with_default_catalog(
                    &conn,
                    &stamps,
                    &default_catalog_code,
                ) {
                    Ok(_) => info!("✅ Successfully ingested Colnect data"),
                    Err(e) => error!("❌ Failed to ingest Colnect data: {}", e),
                }
            }
            Err(e) => error!("❌ Failed to parse Colnect CSV: {}", e),
        }

        progress.set_message(
            "🧾 Colnect import complete (review-first mode: no automatic writes into stamps)",
        );
        info!(
            "Review-first mode enabled: skipped Colnect variant sync and fallback image updates to stamps"
        );
    }

    progress.set_message(&format!("📖 Generating album output for: {}", album_name));

    log::debug!(
        "FORCE_WIKI_PAGE_METRICS_RUN album={} WIKI_PAGE_DEBUG={} FORCE_WIKI_PAGE_METRICS={}",
        album_name,
        std::env::var("WIKI_PAGE_DEBUG").unwrap_or_else(|_| "".to_string()),
        std::env::var("FORCE_WIKI_PAGE_METRICS").unwrap_or_else(|_| "".to_string())
    );

    let album_dir = std::path::Path::new(db_path)
        .parent()
        .map(std::path::Path::to_path_buf)
        .unwrap_or_else(|| std::path::PathBuf::from("."));
    let artifacts = crate::config::with_album_config_override_async(&album_dir, || {
        crate::album_globals::generate_album_output_conn_with_pdf_override(
            &conn,
            &album_name,
            None::<fn(usize)>,
            Some(cli.start_year),
            Some(cli.end_year),
            None,
        )
    })
    .await;

    if let Some(reason) = artifacts.pdf_failure_reason {
        progress.finish_with_error(&format!(
            "Album text generated: {}. PDF generation failed: {}",
            artifacts.output_txt_path.display(),
            reason,
        ));
        return Err(reason.into());
    }
    progress.finish_with_message(&format!(
        "Album '{}' generated successfully! 📄 File: {}",
        album_name,
        artifacts.output_txt_path.display()
    ));

    Ok(())
}

/// Run the scraping mode (scrape StampWorld and generate album)
pub fn run_stampworld_file_import(cli: &crate::cli::Cli) -> Result<(), Box<dyn std::error::Error>> {
    let source_file = cli
        .source_file
        .as_deref()
        .filter(|value| !value.trim().is_empty())
        .ok_or("StampWorld file import requires --source-file <PDF-or-HTML>")?;
    let country = cli
        .site_name
        .as_deref()
        .or(cli.album_name.as_deref())
        .filter(|value| !value.trim().is_empty())
        .ok_or("StampWorld file import requires --site-name or --album-name")?;
    let directory = canonical_album_dir_name(country);
    let db_path = cli
        .db_path
        .as_ref()
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| {
            resolve_runtime_albums_root()
                .join(&directory)
                .join(format!("{}.db", directory))
        });
    let conn = crate::db_utils::init_db(&db_path.to_string_lossy())?;
    let summary = crate::data_sources::pdf::import_stampworld_file(
        &conn,
        std::path::Path::new(source_file),
        country,
        &cli.start_year.to_string(),
        &cli.end_year.to_string(),
    )
    .map_err(std::io::Error::other)?;
    println!(
        "StampWorld import complete: database={}, found={}, imported={}, skipped={} (duplicates or year filter), images_extracted={}, images_linked={}, images_backfilled={}, series_exact={}, series_first_row={}, series_unmatched={}",
        db_path.display(),
        summary.total_found,
        summary.imported,
        summary.skipped,
        summary.images_extracted,
        summary.images_matched,
        summary.images_backfilled,
        summary.series_matched_exact,
        summary.series_matched_first_only,
        summary.series_unmatched,
    );
    Ok(())
}
