pub mod commemorative_generator;
pub mod constants;
pub mod generator;
pub mod globals;
pub mod helpers;
pub mod page_functions;
mod pdf_runner;
pub mod selection;
pub mod structs;

// Re-export main types and functions for convenience
pub use constants::MONTH_NAMES;
pub use globals::{compute_usable_height, write_globals};
pub use helpers::{build_page_text_template, emit_row_start};
pub use page_functions::{add_stamp, new_page, new_row, new_series, new_year};
pub(crate) use pdf_runner::generated_artifacts_from_path;
pub use pdf_runner::{GeneratedAlbumArtifacts, pdf_dx_logging_enabled, set_pdf_dx_logging_enabled};
pub use structs::{GenericAttrs, Stamp};

#[cfg(test)]
use pdf_runner::{
    albumeasy_diagnostics, albumeasy_reported_error, maybe_generate_album_pdf_with_settings,
    wait_for_generated_pdf_with_timing,
};

use rusqlite::Connection;
use std::path::PathBuf;

fn imported_artifacts(
    conn: &Connection,
    generate_pdf_override: Option<bool>,
    stampalbum_only: bool,
) -> Option<GeneratedAlbumArtifacts> {
    let result = match crate::external_album::is_imported(conn) {
        Ok(false) => return None,
        Ok(true) => crate::external_album::generate_artifacts_with_format(
            conn,
            generate_pdf_override,
            stampalbum_only,
        ),
        Err(error) => Err(error),
    };
    Some(result.unwrap_or_else(|error| {
        log::error!("Saved AlbumEasy layout generation failed: {error}");
        GeneratedAlbumArtifacts {
            output_txt_path: PathBuf::new(),
            generated_pdf_path: None,
            pdf_failure_reason: Some(error),
        }
    }))
}

pub async fn generate_album_output_conn<F>(
    conn: &Connection,
    album_name: &str,
    page_callback: Option<F>,
    start_year: Option<i32>,
    end_year: Option<i32>,
) -> std::path::PathBuf
where
    F: FnMut(usize),
{
    generate_album_output_conn_with_pdf_override(
        conn,
        album_name,
        page_callback,
        start_year,
        end_year,
        None,
    )
    .await
    .output_txt_path
}

pub async fn generate_album_output_conn_with_pdf_override<F>(
    conn: &Connection,
    album_name: &str,
    page_callback: Option<F>,
    start_year: Option<i32>,
    end_year: Option<i32>,
    generate_pdf_override: Option<bool>,
) -> GeneratedAlbumArtifacts
where
    F: FnMut(usize),
{
    generate_album_output_conn_with_pdf_override_and_format(
        conn,
        album_name,
        page_callback,
        start_year,
        end_year,
        generate_pdf_override,
        false,
    )
    .await
}

pub async fn generate_album_output_conn_with_pdf_override_and_format<F>(
    conn: &Connection,
    album_name: &str,
    page_callback: Option<F>,
    start_year: Option<i32>,
    end_year: Option<i32>,
    generate_pdf_override: Option<bool>,
    stampalbum_only: bool,
) -> GeneratedAlbumArtifacts
where
    F: FnMut(usize),
{
    if let Some(artifacts) = imported_artifacts(conn, generate_pdf_override, stampalbum_only) {
        return artifacts;
    }
    let output_format = if stampalbum_only {
        generator::AlbumOutputFormat::StampAlbumOnly
    } else {
        generator::AlbumOutputFormat::LegacyTxt
    };
    match generator::generate_album_output_conn_prepared_with_format(
        conn,
        album_name,
        page_callback,
        start_year,
        end_year,
        None,
        output_format,
    )
    .await
    {
        Ok(path) => pdf_runner::generated_artifacts_from_path(path, generate_pdf_override),
        Err(error) => GeneratedAlbumArtifacts {
            output_txt_path: PathBuf::new(),
            generated_pdf_path: None,
            pdf_failure_reason: Some(error),
        },
    }
}

/// Generate a Review PDF selection, rejecting empty results before any output writes.
/// Unfiltered callers retain the existing generator forwarding behavior.
pub async fn generate_album_output_conn_with_filters(
    conn: &Connection,
    album_name: &str,
    start_year: Option<i32>,
    end_year: Option<i32>,
    generate_pdf_override: Option<bool>,
    filters: &selection::ColnectPdfFilters,
) -> Result<GeneratedAlbumArtifacts, String> {
    filters.validate()?;
    if crate::external_album::is_imported(conn)? {
        if !filters.is_all() {
            return Err("Catalogue filters cannot be applied to saved AlbumEasy layouts".into());
        }
        return crate::external_album::generate_artifacts(conn, generate_pdf_override);
    }
    if filters.is_all() {
        return Ok(generate_album_output_conn_with_pdf_override(
            conn,
            album_name,
            None::<fn(usize)>,
            start_year,
            end_year,
            generate_pdf_override,
        )
        .await);
    }
    let prepared = selection::prepare_pdf_stamps(conn, filters, start_year, end_year)?;
    Ok(generate_album_output_conn_with_prepared_pdf(
        conn,
        album_name,
        start_year,
        end_year,
        generate_pdf_override,
        prepared,
    )
    .await)
}

pub(crate) async fn generate_album_output_conn_with_prepared_pdf(
    conn: &Connection,
    album_name: &str,
    start_year: Option<i32>,
    end_year: Option<i32>,
    generate_pdf_override: Option<bool>,
    prepared: selection::PreparedPdfStamps,
) -> GeneratedAlbumArtifacts {
    generate_album_output_conn_with_prepared_pdf_and_format(
        conn,
        album_name,
        start_year,
        end_year,
        generate_pdf_override,
        prepared,
        false,
    )
    .await
}

pub(crate) async fn generate_album_output_conn_with_prepared_pdf_and_format(
    conn: &Connection,
    album_name: &str,
    start_year: Option<i32>,
    end_year: Option<i32>,
    generate_pdf_override: Option<bool>,
    prepared: selection::PreparedPdfStamps,
    stampalbum_only: bool,
) -> GeneratedAlbumArtifacts {
    if let Some(artifacts) = imported_artifacts(conn, generate_pdf_override, stampalbum_only) {
        return artifacts;
    }
    let output_format = if stampalbum_only {
        generator::AlbumOutputFormat::StampAlbumOnly
    } else {
        generator::AlbumOutputFormat::LegacyTxt
    };
    match generator::generate_album_output_conn_prepared_with_format(
        conn,
        album_name,
        None::<fn(usize)>,
        start_year,
        end_year,
        Some(prepared),
        output_format,
    )
    .await
    {
        Ok(path) => pdf_runner::generated_artifacts_from_path(path, generate_pdf_override),
        Err(error) => GeneratedAlbumArtifacts {
            output_txt_path: PathBuf::new(),
            generated_pdf_path: None,
            pdf_failure_reason: Some(error),
        },
    }
}

pub async fn generate_album_output<F>(
    db_path: &str,
    album_name: &str,
    page_callback: Option<F>,
    start_year: Option<i32>,
    end_year: Option<i32>,
) -> std::path::PathBuf
where
    F: FnMut(usize),
{
    if let Ok(conn) =
        Connection::open_with_flags(db_path, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)
        && let Some(artifacts) = imported_artifacts(&conn, None, false)
    {
        return artifacts.output_txt_path;
    }
    let path =
        generator::generate_album_output(db_path, album_name, page_callback, start_year, end_year)
            .await;
    pdf_runner::generated_artifacts_from_path(path, None).output_txt_path
}

#[cfg(test)]
mod tests;
