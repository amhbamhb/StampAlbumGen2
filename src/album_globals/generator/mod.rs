pub mod commemorative_layout;
mod dedupe;
pub mod emit;
pub mod helpers;
pub mod layout;
mod page_gen;
pub(crate) mod postprocess;
mod preview;
mod sorting;
mod stamp_text;

pub use dedupe::is_real_image_path;
pub(crate) use page_gen::{
    AlbumOutputFormat, generate_album_output_conn_prepared,
    generate_album_output_conn_prepared_with_format,
};
pub use preview::{
    StampDraftPreviewRequest, StampLivePreviewResponse, StampPreviewText,
    preview_stamp_draft_for_edit, preview_stamp_draft_with_config, preview_stamp_draft_with_policy,
    preview_stamp_text_for_rowid, preview_stamp_text_for_rowid_with_config,
    preview_stamp_text_for_rowid_with_policy,
};

#[cfg(test)]
#[allow(unused_imports)]
use super::structs::Stamp;
#[cfg(test)]
#[allow(unused_imports)]
use dedupe::{
    is_effectively_duplicate_text, json_escape, normalize_denom, normalize_digits,
    normalize_for_text_dedupe, parse_sort_day, stamp_date_key, stamp_dedupe_fingerprints,
    strip_bracket_tags,
};
#[cfg(test)]
#[allow(unused_imports)]
use page_gen::should_force_new_page_before_header;
#[cfg(test)]
#[allow(unused_imports)]
use preview::{
    build_series_header_commands, extract_albumeasy_quoted_text,
    format_series_header_preview_lines, unescape_preview_newlines,
};
#[cfg(test)]
#[allow(unused_imports)]
use sorting::{cmp_catalog_code, parse_catalog_sort_key, sort_stamps_by_mode};
#[cfg(test)]
#[allow(unused_imports)]
use stamp_text::{
    StampText, build_stamp_text, build_stamp_text_with_policy, count_albumeasy_text_lines,
    count_nonempty_albumeasy_text_lines, effective_policy_wrap_width_mm,
    field_visibility_for_stamp, format_number_with_commas, format_preview_text_with_policy,
    load_effective_stamp_text_policy, measure_wrapped_text, normalize_unwrapped_lines,
    pad_centre_body_for_side_columns, resolve_vis, series_field_visibility, stamp_content_height,
    stamp_content_height_with_policy, stamp_content_width, stamp_content_width_with_policy,
    usable_page_content_width_mm, wrap_words_measured_to_mm,
};

use crate::db_utils::init_db;
use rusqlite::Connection;
use std::path::PathBuf;

/// Main entry point for AlbumEasy output generation.
/// Queries the database, formats output, and writes to a .txt file for AlbumEasy import.
/// Returns the path to the generated output file.
pub async fn generate_album_output_conn<F>(
    conn: &Connection,
    album_name: &str,
    page_callback: Option<F>,
    start_year: Option<i32>,
    end_year: Option<i32>,
) -> PathBuf
where
    F: FnMut(usize),
{
    generate_album_output_conn_prepared(conn, album_name, page_callback, start_year, end_year, None)
        .await
}

/// Backwards-compatible wrapper: accept a DB path, open the DB and call the
/// connection-based implementation. This keeps existing callers (tests and
/// other modules) working while allowing callers that already hold a
/// Connection to use the more efficient conn-based variant.
/// Returns the path to the generated output file.
pub async fn generate_album_output<F>(
    db_path: &str,
    album_name: &str,
    page_callback: Option<F>,
    start_year: Option<i32>,
    end_year: Option<i32>,
) -> PathBuf
where
    F: FnMut(usize),
{
    let conn = init_db(db_path).expect("Failed to open database");
    generate_album_output_conn(&conn, album_name, page_callback, start_year, end_year).await
}

/// Helper: return list of series from the database using existing wrapper.
pub fn list_series(conn: &Connection, _order: Option<&str>) -> rusqlite::Result<Vec<String>> {
    stamp_album_db::get_all_series(conn)
}

/// Iterate series and invoke a callback for each series.
///
/// The callback receives the series index and the series name.
pub fn for_each_series<F>(conn: &Connection, order: Option<&str>, mut cb: F) -> rusqlite::Result<()>
where
    F: FnMut(usize, &str),
{
    let series = crate::db_utils::get_all_series(conn, order)?;
    for (i, s) in series.iter().enumerate() {
        cb(i, s);
    }
    Ok(())
}

#[cfg(test)]
#[path = "generator_tests.rs"]
mod layout_tests;
