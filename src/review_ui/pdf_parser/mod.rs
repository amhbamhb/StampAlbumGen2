pub mod extraction;
pub mod image_matcher;
pub mod types;

use image_matcher::ImageMatchStats;
use rusqlite::Connection;
use std::path::{Path, PathBuf};
use types::ImportSummary;

fn resolve_images_dir_for_connection(conn: &Connection) -> Option<PathBuf> {
    let db_path = conn.path()?;
    let trimmed = db_path.trim();
    if trimmed.is_empty() || trimmed == ":memory:" {
        return None;
    }
    Path::new(trimmed)
        .parent()
        .map(|parent| parent.join("images"))
}

pub fn import_stampworld_file(
    conn: &Connection,
    path: &Path,
    country: &str,
    start_year: &str,
    end_year: &str,
) -> Result<ImportSummary, String> {
    let images_dir = resolve_images_dir_for_connection(conn);
    import_stampworld_file_with_images_dir(
        conn,
        path,
        country,
        start_year,
        end_year,
        images_dir.as_deref(),
    )
}

pub fn import_stampworld_file_with_images_dir(
    conn: &Connection,
    path: &Path,
    country: &str,
    start_year: &str,
    end_year: &str,
    images_dir: Option<&Path>,
) -> Result<ImportSummary, String> {
    let start = start_year.to_string();
    let end = end_year.to_string();
    if country.trim().is_empty() {
        return Err("A destination country is required".to_string());
    }
    if start_year > end_year {
        return Err("Start year must not exceed end year".to_string());
    }
    let extension = path
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or_default();
    let (records, match_stats) = match extension.to_ascii_lowercase().as_str() {
        "pdf" => extraction::parse_stampworld_pdf_with_stats(path, country, &start, &end)?,
        "html" | "htm" => (
            extraction::parse_stampworld_html(path)?,
            ImageMatchStats::default(),
        ),
        _ => return Err("Select a StampWorld PDF or HTML file".to_string()),
    };
    let total_found = records.len();
    let start_val = start_year
        .parse::<i32>()
        .map_err(|e| format!("Invalid start year: {e}"))?;
    let end_val = end_year
        .parse::<i32>()
        .map_err(|e| format!("Invalid end year: {e}"))?;
    let mut filtered = Vec::new();
    for record in records {
        let year = record
            .year
            .parse::<i32>()
            .map_err(|_| format!("Invalid year for stamp {}", record.catalog_number))?;
        if (start_val..=end_val).contains(&year) {
            filtered.push(record);
        }
    }
    let excluded = total_found - filtered.len();
    let mut summary = crate::review_ui::db_query::process_pdf_records_with_images(
        conn, filtered, country, images_dir,
    )?;
    summary.total_found = total_found;
    summary.skipped += excluded;
    summary.images_extracted = match_stats.images_extracted;
    summary.series_matched_exact = match_stats.series_matched_exact;
    summary.series_matched_first_only = match_stats.series_matched_first_only;
    summary.series_unmatched = match_stats.series_unmatched;
    Ok(summary)
}
