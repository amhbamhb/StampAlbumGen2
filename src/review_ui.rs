use base64::Engine;
use http_handlers::{ReviewHandlersStateRequests, serve_bootstrap_requests, serve_review_requests};
use log::debug;
use rusqlite::{Connection, params};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock};
use std::thread;
use std::time::Duration;
use tiny_http::{Header, Method, Response, Server, StatusCode};

mod bootstrap;
mod colnect_import;
mod config_editor;
mod credentials;
pub mod db_query;
mod external_album_api;
mod file_dialogs;
mod http_handlers;
mod http_utils;
mod image_uploads;
mod matcher_service;
mod models;
mod pdf_generation;
pub mod pdf_parser;
mod runtime_log;
mod server_bind;
mod stampworld_job;
mod text_blocks_api;
mod ui_state;
mod views;

#[cfg(any(windows, test))]
mod windows_picker;

use bootstrap::*;
use colnect_import::*;
use config_editor::{
    build_config_editor_data, build_config_editor_data_for_album, pin_album_pdf_renderer_native,
    render_config_editor_assets, save_album_config_diff, save_full_config_values,
    update_default_catalog_code_for_album,
};
pub(crate) use credentials::lock_config_file;
#[allow(unused_imports)]
use credentials::*;
pub use credentials::{
    AccountAuthStatusResponse, SaveSiteCredentialsRequest, SaveSiteCredentialsResponse,
    SiteAccountDetail, get_account_auth_status, save_site_credentials,
};
#[allow(unused_imports)]
use file_dialogs::*;
pub(crate) use file_dialogs::{open_folder_in_file_manager, pick_folder_via_dialog};
pub use http_handlers::is_allowed_image_file;
use image_uploads::*;
use matcher_service::{
    add_colnect_stamp_to_stamps, add_left_stamp, apply_matches, clear_left_colnect_link,
    delete_colnect_candidate, delete_left_stamp, load_left_stamps, load_right_candidates,
    save_left_stamp, sync_processed_colnect_candidates, undo_colnect_delete,
};
#[allow(unused_imports)]
use models::*;
pub use models::{
    MatcherPayloadOptions, ReviewUiBootstrapOutcome, ReviewUiRunOutcome, ReviewUiSelected,
};
#[allow(unused_imports)]
use runtime_log::*;
pub use runtime_log::{
    get_runtime_log_lines, get_runtime_log_since, log_runtime_event, runtime_log_seq,
    sanitize_credentials_in_text, tail_current_log,
};
use server_bind::*;
use stampworld_job::*;
use views::{render_bootstrap_html, render_html};

static PDF_GENERATION_IN_PROGRESS: AtomicBool = AtomicBool::new(false);

struct PdfGenerationGuard;

impl PdfGenerationGuard {
    fn try_acquire() -> Option<Self> {
        if PDF_GENERATION_IN_PROGRESS
            .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
            .is_ok()
        {
            Some(Self)
        } else {
            None
        }
    }
}

impl Drop for PdfGenerationGuard {
    fn drop(&mut self) {
        PDF_GENERATION_IN_PROGRESS.store(false, Ordering::Release);
    }
}

fn value_ref_to_string(v: rusqlite::types::ValueRef<'_>) -> String {
    match v {
        rusqlite::types::ValueRef::Null => String::new(),
        rusqlite::types::ValueRef::Integer(n) => n.to_string(),
        rusqlite::types::ValueRef::Real(f) => f.to_string(),
        rusqlite::types::ValueRef::Text(t) => String::from_utf8_lossy(t).to_string(),
        rusqlite::types::ValueRef::Blob(b) => format!("<{} bytes>", b.len()),
    }
}

fn load_stamp_all_fields(
    conn: &Connection,
    rowid: i64,
) -> Result<Vec<DbField>, Box<dyn std::error::Error>> {
    let mut stmt = conn.prepare("SELECT * FROM stamps WHERE rowid = ?1 LIMIT 1")?;
    let column_names: Vec<String> = stmt.column_names().map(|n| (*n).to_string()).collect();

    let mut rows = stmt.query(params![rowid])?;
    let Some(row) = rows.next()? else {
        return Ok(Vec::new());
    };

    let mut fields = Vec::with_capacity(column_names.len() + 1);
    fields.push(DbField {
        key: "rowid".to_string(),
        value: rowid.to_string(),
    });

    for (idx, key) in column_names.iter().enumerate() {
        let value = value_ref_to_string(row.get_ref(idx)?);
        fields.push(DbField {
            key: key.clone(),
            value,
        });
    }

    Ok(fields)
}

fn parse_query_param(url: &str, key: &str) -> Option<String> {
    let (_, query) = url.split_once('?')?;
    for pair in query.split('&') {
        let (k, v) = pair.split_once('=').unwrap_or((pair, ""));
        if k == key {
            return urlencoding::decode(v).ok().map(|s| s.to_string());
        }
    }
    None
}

fn parse_query_flag_with_default(url: &str, key: &str, default: bool) -> bool {
    match parse_query_param(url, key) {
        Some(value) => {
            let normalized = value.trim().to_ascii_lowercase();
            if normalized.is_empty()
                || normalized == "1"
                || normalized == "true"
                || normalized == "yes"
                || normalized == "on"
            {
                true
            } else if normalized == "0"
                || normalized == "false"
                || normalized == "no"
                || normalized == "off"
            {
                false
            } else {
                default
            }
        }
        None => default,
    }
}

fn build_matcher_payload(
    conn: &Connection,
    db_path: &str,
    album_name: &str,
    opts: &MatcherPayloadOptions<'_>,
    show_imageless_left_rows: bool,
) -> Result<MatcherPayload, Box<dyn std::error::Error>> {
    let left = load_left_stamps(conn, db_path, album_name, show_imageless_left_rows)?;
    let right = load_right_candidates(conn, db_path, album_name)?;

    let MatcherPayloadOptions {
        default_catalog_code,
        default_sort_mode,
        odd_row_color,
        even_row_color,
        first_column_color,
        second_column_color,
        series_default_checked,
        description_default_checked,
        watermark_default_checked,
        design_default_checked,
        engraving_default_checked,
        perforation_default_checked,
        context_default_checked,
        colnect_links_default_checked,
        colnect_image_url_default_checked,
        colnect_metadata_default_checked,
        replace_sg_number_default_checked,
        right_unmatched_only_default_checked,
        show_imageless_left_rows_default: _,
        albumeasy_auto_generate_pdf_default,
        albumeasy_cli_configured,
        pdf_renderer,
        catalog_family_options,
    } = *opts;

    let catalog_family_registry =
        crate::catalog::build_catalog_family_registry(catalog_family_options);
    let inferred_initial_catalog_code = crate::catalog::infer_initial_catalog_code(
        left.iter()
            .map(|s| (s.catalog_code.as_str(), s.stampworld_image_url.as_str())),
    );

    let album_dir = album_dir_for_ui(db_path, album_name);
    let album_format_status = http_handlers::inspect_album_format_status(&album_dir, album_name);

    Ok(MatcherPayload {
        left,
        right,
        album_name: album_name.to_string(),
        colnect_dir: album_dir.join("colnect").to_string_lossy().to_string(),
        colnect_file_count: count_colnect_csv_files_rec(&album_dir.join("colnect")),
        show_imageless_left_rows,
        default_catalog_code: default_catalog_code.to_string(),
        default_sort_mode: default_sort_mode.to_string(),
        odd_row_color: odd_row_color.to_string(),
        even_row_color: even_row_color.to_string(),
        first_column_color: first_column_color.to_string(),
        second_column_color: second_column_color.to_string(),
        series_default_checked,
        description_default_checked,
        watermark_default_checked,
        design_default_checked,
        engraving_default_checked,
        perforation_default_checked,
        context_default_checked,
        colnect_links_default_checked,
        colnect_image_url_default_checked,
        colnect_metadata_default_checked,
        replace_sg_number_default_checked,
        right_unmatched_only_default_checked,
        albumeasy_auto_generate_pdf_default,
        albumeasy_cli_configured,
        pdf_renderer: pdf_renderer.to_string(),
        catalog_family_options: catalog_family_options.to_vec(),
        catalog_family_registry,
        inferred_initial_catalog_code,
        album_format_status,
    })
}

fn album_dir_for_ui(db_path: &str, _album_name: &str) -> PathBuf {
    // Always derive the album directory from the db file's parent.
    // An earlier version checked for a local relative `Albums/<name>/` path
    // first, but that caused writes to go to the workspace test directory
    // instead of the actual album directory when an external db is used.
    Path::new(db_path)
        .parent()
        .map(|p| p.to_path_buf())
        .unwrap_or_else(|| PathBuf::from("."))
}

/// Load config, merging any album-local `config.toml` override on top of the
/// global one.  This is the preferred way to obtain a `Config` inside any
/// handler that already knows `db_path` and `album_name`.
fn load_album_config(db_path: &str, album_name: &str) -> crate::config::Config {
    let album_dir = album_dir_for_ui(db_path, album_name);
    crate::config::load_config_with_override("config.toml", &album_dir)
}

pub fn run_review_ui_bootstrap(
    bind_addr_opt: Option<&str>,
    default_inbox_path: Option<&str>,
    open_browser: bool,
) -> Result<ReviewUiBootstrapOutcome, Box<dyn std::error::Error>> {
    log_runtime_event("Review UI: starting startup selector...");

    let (server, bind) = match bind_review_server(bind_addr_opt) {
        Ok(pair) => pair,
        Err(e) => {
            if let Some(url) = already_running_url(e.as_ref()) {
                log_runtime_event(&format!(
                    "Review UI: instance already running at {} — opening browser",
                    url
                ));
                if open_browser {
                    open_review_ui_url(&url);
                }
                // Nothing more to do; caller treats this as a clean handoff.
                return Ok(ReviewUiBootstrapOutcome::AlreadyRunning);
            }
            return Err(e);
        }
    };

    let html = render_bootstrap_html(default_inbox_path);
    let url = format!("http://{}/", bind);
    log_runtime_event(&format!("Review UI Setup: {}", url));
    if open_browser {
        open_review_ui_url(&url);
    }

    let bootstrap_state = serve_bootstrap_requests(&server, &html);
    let selected = bootstrap_state.selected;
    let logout_requested = bootstrap_state.logout_requested;
    let reload_requested = bootstrap_state.reload_requested;

    if logout_requested {
        return Ok(ReviewUiBootstrapOutcome::Exit);
    }

    if reload_requested {
        return Ok(ReviewUiBootstrapOutcome::ReloadRequested);
    }

    Ok(match selected {
        Some((db_path, country)) => {
            ReviewUiBootstrapOutcome::Selected(Box::new(ReviewUiSelected {
                db_path,
                country,
                server,
                bind,
            }))
        }
        None => ReviewUiBootstrapOutcome::Exit,
    })
}

pub fn run_review_ui(
    db_path: &str,
    album_name_opt: Option<&str>,
    prebound_server: Option<(Server, String)>,
    bind_addr_opt: Option<&str>,
    open_browser: bool,
    opts: &MatcherPayloadOptions<'_>,
) -> Result<ReviewUiRunOutcome, Box<dyn std::error::Error>> {
    let MatcherPayloadOptions {
        default_catalog_code,
        default_sort_mode,
        odd_row_color,
        even_row_color,
        first_column_color,
        second_column_color,
        series_default_checked,
        description_default_checked,
        watermark_default_checked,
        design_default_checked,
        engraving_default_checked,
        perforation_default_checked,
        context_default_checked,
        colnect_links_default_checked,
        colnect_image_url_default_checked,
        colnect_metadata_default_checked,
        replace_sg_number_default_checked,
        right_unmatched_only_default_checked,
        show_imageless_left_rows_default,
        albumeasy_auto_generate_pdf_default,
        albumeasy_cli_configured,
        pdf_renderer,
        catalog_family_options,
    } = *opts;

    if let Some(albums_root) = Path::new(db_path)
        .parent()
        .and_then(|album_dir| album_dir.parent())
    {
        unsafe {
            std::env::set_var("STAMP_ALBUMS_ROOT", albums_root);
            log_runtime_event(&format!(
                "Review UI: using albums root {}",
                albums_root.display()
            ));
        }
    }

    log_runtime_event(&format!("Review UI: preparing data from {}", db_path));
    log_runtime_event("Review UI: opening database...");
    let conn = crate::db_utils::init_db(db_path).map_err(|e| {
        log_runtime_event(&format!(
            "Review UI: failed to open database {}: {}",
            db_path, e
        ));
        std::io::Error::other(format!("failed to open review database {}: {}", db_path, e))
    })?;
    if crate::external_album::is_imported(&conn).map_err(std::io::Error::other)? {
        let message = "This is an imported AlbumEasy layout. Launch --review-ui without an album selection and open it in the Import & edit external AlbumEasy albums section; the StampWorld/Colnect matcher cannot edit saved layouts.";
        log_runtime_event(message);
        return Err(std::io::Error::other(message).into());
    }
    let _ = conn.execute(
        "CREATE INDEX IF NOT EXISTS idx_stamps_review_sg_year ON stamps (sg_number, year)",
        [],
    );
    let _ = conn.execute(
        "CREATE INDEX IF NOT EXISTS idx_colnect_review_queue ON colnect_stamps (is_deleted, is_processed, issued_on, sg_number)",
        [],
    );
    log_runtime_event("Review UI: syncing processed Colnect candidates...");
    sync_processed_colnect_candidates(&conn).map_err(|e| {
        log_runtime_event(&format!(
            "Review UI: failed while syncing processed Colnect candidates: {}",
            e
        ));
        std::io::Error::other(format!(
            "failed to sync processed Colnect candidates: {}",
            e
        ))
    })?;

    let album_name = album_name_opt
        .map(|s| s.to_string())
        .or_else(|| {
            Path::new(db_path)
                .file_stem()
                .map(|s| s.to_string_lossy().to_string())
        })
        .unwrap_or_else(|| "Album".to_string());

    let initial_show_imageless_left_rows = show_imageless_left_rows_default;
    log_runtime_event(&format!(
        "Review UI: loading left StampWorld rows (show image-less: {})...",
        initial_show_imageless_left_rows
    ));
    let payload = build_matcher_payload(
        &conn,
        db_path,
        &album_name,
        opts,
        initial_show_imageless_left_rows,
    )
    .map_err(|e| {
        log_runtime_event(&format!(
            "Review UI: failed to build compare payload for {}: {}",
            db_path, e
        ));
        std::io::Error::other(format!(
            "failed to prepare review compare payload for {}: {}",
            db_path, e
        ))
    })?;
    log_runtime_event(&format!(
        "Review UI: loaded {} left rows and {} right candidates",
        payload.left.len(),
        payload.right.len()
    ));

    let right_map: HashMap<String, RightCandidate> = payload
        .right
        .iter()
        .cloned()
        .map(|c| (c.colnect_id.clone(), c))
        .collect();

    let html = render_html(&payload);

    log_runtime_event("Review UI: starting local web server...");
    let (server, bind) = if let Some(pb) = prebound_server {
        pb
    } else {
        match bind_review_server(bind_addr_opt) {
            Ok(pair) => pair,
            Err(e) => {
                if let Some(url) = already_running_url(e.as_ref()) {
                    log_runtime_event(&format!(
                        "Review UI: instance already running at {} — opening browser",
                        url
                    ));
                    if open_browser {
                        open_review_ui_url(&url);
                    }
                    return Err(std::io::Error::other(format!(
                        "Review UI already running at {}",
                        url
                    ))
                    .into());
                }
                log_runtime_event(&format!(
                    "Review UI: failed to bind local web server: {}",
                    e
                ));
                return Err(std::io::Error::other(format!(
                    "failed to bind review UI server: {}",
                    e
                ))
                .into());
            }
        }
    };

    let url = format!("http://{}/", bind);
    log_runtime_event(&format!("Review UI: {}", url));
    if open_browser {
        log_runtime_event("Review UI: opening browser...");
        open_review_ui_url(&url);
    } else {
        log_runtime_event("Review UI: waiting for bootstrap tab to load compare view...");
    }

    let review_state = serve_review_requests(
        &server,
        ReviewHandlersStateRequests {
            conn,
            db_path: db_path.to_string(),
            album_name: album_name.to_string(),
            html,
            right_map,
            default_catalog_code: default_catalog_code.to_string(),
            default_sort_mode: default_sort_mode.to_string(),
            odd_row_color: odd_row_color.to_string(),
            even_row_color: even_row_color.to_string(),
            first_column_color: first_column_color.to_string(),
            second_column_color: second_column_color.to_string(),
            series_default_checked,
            description_default_checked,
            watermark_default_checked,
            design_default_checked,
            engraving_default_checked,
            perforation_default_checked,
            context_default_checked,
            colnect_links_default_checked,
            colnect_image_url_default_checked,
            colnect_metadata_default_checked,
            replace_sg_number_default_checked,
            right_unmatched_only_default_checked,
            show_imageless_left_rows_default,
            albumeasy_auto_generate_pdf_default,
            albumeasy_cli_configured,
            pdf_renderer: pdf_renderer.to_string(),
            catalog_family_options: catalog_family_options.to_vec(),
        },
    );

    let reload_requested = review_state.reload_requested;
    let return_to_start_requested = review_state.return_to_start_requested;

    if reload_requested {
        return Ok(ReviewUiRunOutcome::ReloadRequested);
    }

    if return_to_start_requested {
        return Ok(ReviewUiRunOutcome::ReturnToStartRequested);
    }

    Ok(ReviewUiRunOutcome::Exit)
}

#[cfg(test)]
mod tests;
