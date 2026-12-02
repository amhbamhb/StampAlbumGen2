use base64::Engine;
use http_handlers::{ReviewHandlersStateRequests, serve_bootstrap_requests, serve_review_requests};
use log::debug;
use rusqlite::{Connection, params};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, VecDeque};
use std::fs;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock};
use std::thread;
use std::time::Duration;
use tiny_http::{Header, Method, Response, Server, StatusCode};

mod views;
use views::{render_bootstrap_html, render_html};

mod config_editor;
use config_editor::{
    build_config_editor_data, build_config_editor_data_for_album, render_config_editor_assets,
    save_album_config_diff, save_full_config_values, update_default_catalog_code_for_album,
};

mod matcher_service;
use matcher_service::{
    add_colnect_stamp_to_stamps, add_left_stamp, apply_matches, clear_left_colnect_link,
    delete_colnect_candidate, delete_left_stamp, load_left_stamps, load_right_candidates,
    save_left_stamp, sync_processed_colnect_candidates, undo_colnect_delete,
};
pub mod db_query;
mod external_album_api;
mod http_handlers;
pub use http_handlers::is_allowed_image_file;
mod http_utils;
mod pdf_generation;
// mod report_generation;
mod ui_state;

#[cfg(any(windows, test))]
mod windows_picker;

static PDF_GENERATION_IN_PROGRESS: AtomicBool = AtomicBool::new(false);
const RUNTIME_LOG_CAP: usize = 800;
static RUNTIME_LOG_SEQ: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
static REVIEW_UI_RUNTIME_LOG: OnceLock<Mutex<VecDeque<(usize, String)>>> = OnceLock::new();
static STAMPWORLD_JOB_STATE: OnceLock<Mutex<StampWorldJobState>> = OnceLock::new();
static BOOTSTRAP_ALBUMS_ROOT_OVERRIDE: OnceLock<Mutex<Option<PathBuf>>> = OnceLock::new();

fn runtime_log_buffer() -> &'static Mutex<VecDeque<(usize, String)>> {
    REVIEW_UI_RUNTIME_LOG.get_or_init(|| Mutex::new(VecDeque::with_capacity(RUNTIME_LOG_CAP)))
}

fn stampworld_job_state() -> &'static Mutex<StampWorldJobState> {
    STAMPWORLD_JOB_STATE.get_or_init(|| Mutex::new(StampWorldJobState::Idle))
}

fn bootstrap_albums_root_override() -> &'static Mutex<Option<PathBuf>> {
    BOOTSTRAP_ALBUMS_ROOT_OVERRIDE.get_or_init(|| Mutex::new(None))
}

pub fn sanitize_credentials_in_text(raw: &str) -> String {
    let mut clean = raw.to_string();
    for key in &["password", "pass", "secret", "token"] {
        let json_pattern = format!(r#"(?i)("{}":\s*")[^"]+(")"#, key);
        if let Ok(re) = regex::Regex::new(&json_pattern) {
            clean = re.replace_all(&clean, "${1}********$2").to_string();
        }
        let kv_pattern = format!(r#"(?i)({}\s*=\s*)(?:"[^"]*"|'[^']*'|[^\s,;&]+)"#, key);
        if let Ok(re) = regex::Regex::new(&kv_pattern) {
            clean = re.replace_all(&clean, "${1}\"********\"").to_string();
        }
    }
    clean
}

pub fn log_runtime_event(message: &str) {
    let sanitized = sanitize_credentials_in_text(message);
    let stamped = format!(
        "[{}] {}",
        chrono::Local::now().format("%H:%M:%S"),
        sanitized
    );
    eprintln!("{}", stamped);
    let seq = RUNTIME_LOG_SEQ.fetch_add(1, Ordering::SeqCst) + 1;
    if let Ok(mut q) = runtime_log_buffer().lock() {
        q.push_back((seq, stamped));
        while q.len() > RUNTIME_LOG_CAP {
            let _ = q.pop_front();
        }
    }
}

pub fn runtime_log_seq() -> usize {
    RUNTIME_LOG_SEQ.load(Ordering::SeqCst)
}

pub fn get_runtime_log_since(start_seq: usize) -> Vec<String> {
    runtime_log_buffer()
        .lock()
        .map(|q| {
            q.iter()
                .filter(|(seq, _)| *seq > start_seq)
                .map(|(_, line)| line.clone())
                .collect()
        })
        .unwrap_or_default()
}

pub fn get_runtime_log_lines() -> Vec<String> {
    runtime_log_buffer()
        .lock()
        .map(|q| q.iter().map(|(_, line)| line.clone()).collect())
        .unwrap_or_default()
}

/// Tail the most recent log file in the Logs/ directory, returning the last N lines.
/// Used during StampWorld pulls to display real-time feedback of DB inserts and progress.
pub fn tail_current_log(lines_count: usize) -> Vec<String> {
    // Prefer in-memory runtime events first. These are emitted immediately by the
    // Review UI process and include child stdout/stderr forwarding for StampWorld runs.
    let runtime_lines = get_runtime_log_lines();
    if !runtime_lines.is_empty() {
        let stampworld_lines: Vec<String> = runtime_lines
            .into_iter()
            .filter(|line| line.to_ascii_lowercase().contains("stampworld"))
            .collect();
        if !stampworld_lines.is_empty() {
            return stampworld_lines
                .iter()
                .rev()
                .take(lines_count)
                .rev()
                .cloned()
                .collect();
        }
    }

    // Find the most recent log file in Logs/
    let logs_dir = std::path::Path::new("Logs");
    if !logs_dir.exists() {
        return vec![];
    }

    let mut log_files: Vec<_> = fs::read_dir(logs_dir)
        .ok()
        .and_then(|entries| {
            entries
                .filter_map(|e| e.ok())
                .filter(|e| e.file_name().to_string_lossy().ends_with(".log"))
                .collect::<Vec<_>>()
                .into_iter()
                .filter_map(|e| {
                    e.metadata()
                        .ok()
                        .map(|m| (e.path(), m.modified().unwrap_or(std::time::UNIX_EPOCH)))
                })
                .collect::<Vec<_>>()
                .into()
        })
        .unwrap_or_default();

    if log_files.is_empty() {
        return vec![];
    }

    // Sort by modification time, most recent first
    log_files.sort_by_key(|b| std::cmp::Reverse(b.1));
    let log_path = &log_files[0].0;

    // Read the last N lines efficiently
    match fs::File::open(log_path) {
        Ok(file) => {
            let reader = BufReader::new(file);
            let mut lines_iter = reader.lines().map_while(Result::ok);
            let _first_line: Option<String> = lines_iter.next();
            let lines: Vec<String> = lines_iter.collect();
            lines
                .iter()
                .rev()
                .take(lines_count)
                .rev()
                .cloned()
                .collect()
        }
        Err(_) => vec![],
    }
}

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

#[derive(Debug, Clone, serde::Deserialize, serde::Serialize)]
struct DbField {
    key: String,
    value: String,
}

#[derive(Debug, Clone, serde::Deserialize, serde::Serialize)]
struct LeftStamp {
    rowid: i64,
    sg_number: String,
    catalog_code: String,
    year: i32,
    month_num: i32,
    day: String,
    series: String,
    image_path: String,
    image_abs: String,
    stampworld_image_url: String,
    description: String,
    watermark: String,
    design: String,
    engraving: String,
    perforation: String,
    context: String,
    colnect_page_url: String,
    colnect_image_url: String,
    colnect_id: String,
    colnect_name: String,
    colnect_catalog_codes: String,
    colnect_country: String,
    colnect_width: String,
    colnect_height: String,
    colnect_format: String,
    colnect_emission: String,
    colnect_printing: String,
    colnect_paper: String,
    colnect_gum: String,
    colnect_ord_mi: String,
    colnect_ord_sn: String,
    colnect_ord_yt: String,
    colnect_face_value: String,
    colnect_currency: String,
    colnect_ord_sg: String,
    colnect_expiry_date: String,
    colnect_print_run: String,
    colnect_colors: String,
    colnect_parent_item: String,
    colnect_variant: String,
    colnect_overprint_variant: String,
    colnect_score: String,
    colnect_accuracy: String,
    colnect_list: String,
    colnect_quantity: String,
    colnect_condition: String,
    colnect_public_note: String,
    colnect_private_note: String,
    #[serde(default)]
    country: String,
    #[serde(default)]
    issued_on: String,
    #[serde(default)]
    themes: String,
    #[serde(default)]
    stamp_type: String,
    #[serde(default)]
    denomination: String,
    #[serde(default)]
    stamp_color: String,
    #[serde(default)]
    stamps_issued: String,
    #[serde(default)]
    currency: String,
    #[serde(default)]
    native_style_json: String,
    all_db_fields: Vec<DbField>,
}

#[derive(Debug, Clone, serde::Deserialize)]
struct SaveStampStyleRequest {
    rowid: i64,
    #[serde(default)]
    style: crate::native_pdf::stamp_style::StampNativeStyle,
    #[serde(default)]
    apply_to_series: bool,
}

#[derive(Debug, Clone, serde::Serialize)]
struct SaveStampStyleResponse {
    ok: bool,
    message: String,
    updated_count: usize,
    native_style_json: String,
    affected_rowids: Vec<i64>,
    #[serde(default)]
    upgrade_required: bool,
}

#[derive(Debug, Clone, serde::Deserialize, serde::Serialize)]
struct RightCandidate {
    colnect_id: String,
    sg_number: String,
    year: i32,
    series: String,
    page_url: String,
    image_url: String,
    image_path: String,
    image_abs: String,
    description: String,
    watermark: String,
    design: String,
    engraving: String,
    perforation: String,
    context: String,
    name: String,
    catalog_codes_text: String,
    country: String,
    width: String,
    height: String,
    format: String,
    emission: String,
    printing: String,
    paper: String,
    gum: String,
    ord_mi: String,
    ord_sn: String,
    ord_yt: String,
    ord_sg: String,
    expiry_date: String,
    print_run: String,
    face_value: String,
    currency: String,
    colors: String,
    parent_item: String,
    variant: String,
    overprint_variant: String,
    score: String,
    accuracy: String,
    list: String,
    quantity: String,
    condition: String,
    public_note: String,
    private_note: String,
    #[serde(default)]
    issued_on: String,
    #[serde(default)]
    themes: String,
    catalog_code_pairs: Vec<CatalogCodePair>,
}

#[derive(Debug, Clone, serde::Deserialize, serde::Serialize)]
struct CatalogCodePair {
    catalog_type: String,
    code: String,
}

#[derive(Debug, serde::Serialize, serde::Deserialize)]
struct MatcherPayload {
    left: Vec<LeftStamp>,
    right: Vec<RightCandidate>,
    album_name: String,
    colnect_dir: String,
    colnect_file_count: usize,
    show_imageless_left_rows: bool,
    default_catalog_code: String,
    default_sort_mode: String,
    odd_row_color: String,
    even_row_color: String,
    first_column_color: String,
    second_column_color: String,
    series_default_checked: bool,
    description_default_checked: bool,
    watermark_default_checked: bool,
    design_default_checked: bool,
    engraving_default_checked: bool,
    perforation_default_checked: bool,
    context_default_checked: bool,
    colnect_links_default_checked: bool,
    colnect_image_url_default_checked: bool,
    colnect_metadata_default_checked: bool,
    replace_sg_number_default_checked: bool,
    right_unmatched_only_default_checked: bool,
    albumeasy_auto_generate_pdf_default: bool,
    albumeasy_cli_configured: bool,
    pdf_renderer: String,
    catalog_family_options: Vec<String>,
}

#[derive(Debug, Clone, serde::Serialize)]
struct BootstrapCountryInfo {
    country: String,
    db_path: String,
    colnect_file_count: usize,
    colnect_candidate_count: usize,
    colnect_dir: String,
    stampworld_file_count: usize,
    stampworld_dir: String,
}

#[derive(Debug, serde::Serialize)]
struct BootstrapStateResponse {
    countries: Vec<BootstrapCountryInfo>,
    albums_root: Option<String>,
}

#[derive(Debug, serde::Deserialize)]
struct BootstrapStartRequest {
    country: String,
}

#[derive(Debug, serde::Deserialize, serde::Serialize)]
struct BootstrapStartResponse {
    ok: bool,
    message: String,
    country: Option<String>,
    db_path: Option<String>,
}

#[derive(Debug, serde::Deserialize)]
struct BootstrapCreateCountryRequest {
    name: String,
}

#[derive(Debug, serde::Serialize)]
struct BootstrapCreateCountryResponse {
    ok: bool,
    message: String,
    country: Option<String>,
    db_path: Option<String>,
}

#[derive(Debug, serde::Deserialize)]
struct BootstrapGeneratePdfRequest {
    country: String,
    #[serde(default)]
    start_year: Option<i32>,
    #[serde(default)]
    end_year: Option<i32>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct ReviewGeneratePdfRequest {
    #[serde(default)]
    start_year: Option<i32>,
    #[serde(default)]
    end_year: Option<i32>,
    #[serde(default)]
    open_pdf: bool,
    #[serde(default)]
    sort_mode: Option<String>,
    #[serde(default)]
    filters: crate::album_globals::selection::ColnectPdfFilters,
}

impl ReviewGeneratePdfRequest {
    fn validate(&self) -> Result<(), String> {
        self.filters.validate()?;
        if self
            .start_year
            .is_some_and(|year| !(1840..=2100).contains(&year))
            || self
                .end_year
                .is_some_and(|year| !(1840..=2100).contains(&year))
        {
            return Err("PDF years must be between 1840 and 2100, or blank.".into());
        }
        if matches!((self.start_year, self.end_year), (Some(start), Some(end)) if start > end) {
            return Err("PDF start year must not be after the end year.".into());
        }
        Ok(())
    }
}

#[derive(Debug, Serialize)]
struct BootstrapGeneratePdfResponse {
    ok: bool,
    message: String,
    generated_output_path: Option<String>,
    generated_pdf_path: Option<String>,
    action_log: Vec<String>,
}

#[derive(Debug, Deserialize)]
struct BootstrapStampWorldRunRequest {
    country: String,
    start_year: i32,
    end_year: i32,
    #[serde(default)]
    preset: Option<String>,
    #[serde(default)]
    extra_flags: Option<String>,
}

#[derive(Debug, Serialize)]
struct BootstrapStampWorldRunResponse {
    ok: bool,
    message: String,
    started: bool,
}

#[derive(Debug, Serialize)]
struct BootstrapStampWorldStatusResponse {
    ok: bool,
    running: bool,
    finished: bool,
    success: Option<bool>,
    message: String,
    country: Option<String>,
    db_path: Option<String>,
}

#[derive(Debug, Serialize)]
struct BootstrapAlbumEasyStatusResponse {
    ok: bool,
    configured: bool,
    cli_path: Option<String>,
    path_exists: bool,
    message: String,
    download_url: String,
    pdf_renderer: String,
}

#[derive(Debug, Serialize)]
struct ReviewConvertStampalbumResponse {
    ok: bool,
    message: String,
    source_path: Option<String>,
    output_path: Option<String>,
    total_lines: usize,
    supported_commands: usize,
    unsupported_commands: Vec<String>,
    validated_pages: Option<usize>,
    changes: Vec<crate::native_pdf::albumeasy::ConversionChange>,
    issues: Vec<crate::native_pdf::albumeasy::ConversionIssue>,
    action_log: Vec<String>,
}

#[derive(Debug, Serialize)]
struct StampWorldLogTailResponse {
    ok: bool,
    lines: Vec<String>,
}

#[derive(Debug, Deserialize)]
struct BootstrapAlbumEasySetPathRequest {
    cli_path: String,
}

#[derive(Debug, Deserialize)]
struct BootstrapAlbumEasyPickPathRequest {
    current_path: Option<String>,
}

#[derive(Debug, Deserialize)]
struct BootstrapSetAlbumsRootRequest {
    path: String,
}

#[derive(Debug, Serialize)]
struct BootstrapSetAlbumsRootResponse {
    ok: bool,
    message: String,
    albums_root: Option<String>,
    countries_count: usize,
}

#[derive(Debug, Serialize)]
struct BootstrapPickAlbumsRootResponse {
    ok: bool,
    picked: bool,
    message: String,
    albums_root: Option<String>,
    countries_count: usize,
}

#[derive(Debug, Deserialize)]
struct BootstrapPickColnectFileRequest {
    country: String,
}

#[derive(Debug, Serialize)]
struct BootstrapPickColnectFileResponse {
    ok: bool,
    picked: bool,
    message: String,
    file_name: Option<String>,
    dest_path: Option<String>,
    colnect_dir: Option<String>,
}

#[derive(Debug, Serialize)]
struct BootstrapAlbumEasySetPathResponse {
    ok: bool,
    message: String,
}

#[derive(Debug, Serialize)]
struct BootstrapAlbumEasyPickPathResponse {
    ok: bool,
    picked: bool,
    message: String,
    cli_path: Option<String>,
}

#[derive(Debug, Clone)]
enum StampWorldJobState {
    Idle,
    Running {
        country: String,
        db_path: String,
    },
    Finished {
        success: bool,
        country: String,
        db_path: String,
        message: String,
    },
}

fn parse_extra_flags(extra_flags: &Option<String>) -> Vec<String> {
    extra_flags
        .as_deref()
        .unwrap_or("")
        .split_whitespace()
        .filter(|s| !s.trim().is_empty())
        .map(|s| s.to_string())
        .collect()
}

fn preset_flags(preset: &Option<String>) -> Vec<String> {
    match preset.as_deref().unwrap_or("basic") {
        "overwrite_album" => vec!["--overwrite-album".to_string()],
        "overwrite_all" => vec![
            "--overwrite-album".to_string(),
            "--overwrite-images".to_string(),
        ],
        "bounded_pages" => vec![
            "--max-pages".to_string(),
            "25".to_string(),
            "--stop-after-no-hits".to_string(),
            "3".to_string(),
        ],
        "accept_typo" => vec!["--yes".to_string()],
        _ => Vec::new(),
    }
}

fn build_stampworld_args(req: &BootstrapStampWorldRunRequest, country_url: &str) -> Vec<String> {
    let country = req.country.trim().to_string();
    let mut args = vec![
        "--source".to_string(),
        "stampworld".to_string(),
        "--site-name".to_string(),
        country.clone(),
        "--album-name".to_string(),
        country,
        "--start-year".to_string(),
        req.start_year.to_string(),
        "--end-year".to_string(),
        req.end_year.to_string(),
        "--stampworld-country-url".to_string(),
        country_url.to_string(),
    ];
    args.extend(preset_flags(&req.preset));
    args.extend(parse_extra_flags(&req.extra_flags));
    args
}

fn quote_for_log(arg: &str) -> String {
    if arg.contains(' ') || arg.contains('"') {
        format!("\"{}\"", arg.replace('"', "\\\""))
    } else {
        arg.to_string()
    }
}

fn set_stampworld_state(new_state: StampWorldJobState) {
    if let Ok(mut state) = stampworld_job_state().lock() {
        *state = new_state;
    }
}

fn stampworld_db_snapshot(db_path: &str) -> String {
    let db = Path::new(db_path);
    if !db.exists() {
        return format!("db_exists=false path={}", db.display());
    }

    let size = fs::metadata(db).map(|m| m.len()).unwrap_or(0);
    let conn = match Connection::open(db) {
        Ok(c) => c,
        Err(e) => {
            return format!(
                "db_exists=true open_ok=false size_bytes={} path={} open_error={}",
                size,
                db.display(),
                e
            );
        }
    };

    let stamps = conn
        .query_row("SELECT COUNT(*) FROM stamps", [], |r| r.get::<_, i64>(0))
        .ok();
    let colnect = conn
        .query_row("SELECT COUNT(*) FROM colnect_stamps", [], |r| {
            r.get::<_, i64>(0)
        })
        .ok();

    format!(
        "db_exists=true open_ok=true size_bytes={} stamps_count={} colnect_stamps_count={} path={}",
        size,
        stamps
            .map(|v| v.to_string())
            .unwrap_or_else(|| "n/a".to_string()),
        colnect
            .map(|v| v.to_string())
            .unwrap_or_else(|| "n/a".to_string()),
        db.display()
    )
}

fn find_global_config_path() -> Option<std::path::PathBuf> {
    // Search up from cwd, then from exe location — mirrors load_config() logic.
    let mut search_dirs: Vec<std::path::PathBuf> = Vec::new();
    if let Ok(mut dir) = std::env::current_dir() {
        for _ in 0..8 {
            search_dirs.push(dir.join("config.toml"));
            if !dir.pop() {
                break;
            }
        }
    }
    if let Ok(exe) = std::env::current_exe()
        && let Some(mut dir) = exe.parent()
    {
        for _ in 0..8 {
            search_dirs.push(dir.join("config.toml"));
            match dir.parent() {
                Some(p) => dir = p,
                None => break,
            }
        }
    }
    search_dirs.into_iter().find(|p| p.exists())
}

fn save_runtime_string_setting(key: &str, value: Option<&str>) -> Result<(), String> {
    ensure_runtime_startup_files()?;
    let config_path =
        find_global_config_path().ok_or_else(|| "could not locate config.toml".to_string())?;
    let content = fs::read_to_string(&config_path)
        .map_err(|e| format!("failed to read {}: {}", config_path.display(), e))?;
    let mut root_table = toml::from_str::<toml::Table>(&content)
        .map_err(|e| format!("invalid TOML in {}: {}", config_path.display(), e))?;

    let runtime_entry = root_table
        .entry("runtime")
        .or_insert_with(|| toml::Value::Table(toml::map::Map::new()));
    if !runtime_entry.is_table() {
        return Err("config runtime section is not a table".to_string());
    }

    let runtime_tbl = runtime_entry
        .as_table_mut()
        .ok_or_else(|| "failed to access runtime table".to_string())?;
    match value.map(str::trim).filter(|v| !v.is_empty()) {
        Some(v) => {
            runtime_tbl.insert(key.to_string(), toml::Value::String(v.to_string()));
        }
        None => {
            runtime_tbl.remove(key);
        }
    }

    let rendered = toml::to_string_pretty(&root_table)
        .map_err(|e| format!("failed to render updated config TOML: {}", e))?;
    fs::write(&config_path, rendered)
        .map_err(|e| format!("failed to write {}: {}", config_path.display(), e))?;
    Ok(())
}

fn ensure_runtime_startup_files() -> Result<(), String> {
    crate::config::ensure_config_and_template_files(
        "config.toml",
        "config_template.toml",
        "StampAlbumGenerator2HelpManual.pdf",
    )
    .map_err(|e| format!("failed to initialize startup config files: {}", e))
}

fn is_directory_empty(path: &Path) -> Result<bool, String> {
    let mut entries =
        fs::read_dir(path).map_err(|e| format!("failed to read {}: {}", path.display(), e))?;
    Ok(entries.next().is_none())
}

#[derive(Debug, Serialize)]
pub struct SiteAccountDetail {
    pub configured: bool,
    pub username: String,
    pub has_password: bool,
    pub register_url: String,
}

#[derive(Debug, Serialize)]
pub struct AccountAuthStatusResponse {
    pub ok: bool,
    pub stampworld: SiteAccountDetail,
    pub colnect: SiteAccountDetail,
}

#[derive(Debug, Deserialize)]
pub struct SaveSiteCredentialsRequest {
    #[serde(default)]
    pub stampworld_username: Option<String>,
    #[serde(default)]
    pub stampworld_password: Option<String>,
    #[serde(default)]
    pub colnect_username: Option<String>,
    #[serde(default)]
    pub colnect_password: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct SaveSiteCredentialsResponse {
    pub ok: bool,
    pub message: String,
}

pub fn get_account_auth_status() -> AccountAuthStatusResponse {
    let cfg = crate::config::load_config("config.toml");
    account_auth_status_from_config(&cfg)
}

fn account_auth_status_from_config(cfg: &crate::config::Config) -> AccountAuthStatusResponse {
    let sw_user = cfg.effective_stampworld_username().unwrap_or_default();
    let sw_pass = cfg.effective_stampworld_password().unwrap_or_default();
    let col_user = cfg.effective_colnect_username().unwrap_or_default();
    let col_pass = cfg.effective_colnect_password().unwrap_or_default();

    AccountAuthStatusResponse {
        ok: true,
        stampworld: SiteAccountDetail {
            configured: !sw_user.trim().is_empty() && !sw_pass.trim().is_empty(),
            username: sw_user,
            has_password: !sw_pass.trim().is_empty(),
            register_url: "https://www.stampworld.com/en/profiles/register/".to_string(),
        },
        colnect: SiteAccountDetail {
            configured: !col_user.trim().is_empty() && !col_pass.trim().is_empty(),
            username: col_user,
            has_password: !col_pass.trim().is_empty(),
            register_url: "https://colnect.com/en/account/create".to_string(),
        },
    }
}

pub fn save_site_credentials(
    stampworld_user: Option<&str>,
    stampworld_pass: Option<&str>,
    colnect_user: Option<&str>,
    colnect_pass: Option<&str>,
) -> Result<(), String> {
    ensure_runtime_startup_files()?;
    let config_path =
        find_global_config_path().ok_or_else(|| "could not locate config.toml".to_string())?;
    save_site_credentials_to_path(
        &config_path,
        stampworld_user,
        stampworld_pass,
        colnect_user,
        colnect_pass,
    )
}

fn save_site_credentials_to_path(
    config_path: &Path,
    stampworld_user: Option<&str>,
    stampworld_pass: Option<&str>,
    colnect_user: Option<&str>,
    colnect_pass: Option<&str>,
) -> Result<(), String> {
    let content = fs::read_to_string(config_path)
        .map_err(|e| format!("failed to read {}: {}", config_path.display(), e))?;
    let mut root_table = toml::from_str::<toml::Table>(&content)
        .map_err(|e| format!("invalid TOML in {}: {}", config_path.display(), e))?;

    if let Some(user) = stampworld_user {
        let sw_tbl = root_table
            .entry("stampworld")
            .or_insert_with(|| toml::Value::Table(toml::map::Map::new()))
            .as_table_mut()
            .ok_or_else(|| "stampworld config section is not a table".to_string())?;
        sw_tbl.insert(
            "username".to_string(),
            toml::Value::String(user.trim().to_string()),
        );
    }
    if let Some(pass) = stampworld_pass.filter(|pass| !pass.is_empty()) {
        let sw_tbl = root_table
            .entry("stampworld")
            .or_insert_with(|| toml::Value::Table(toml::map::Map::new()))
            .as_table_mut()
            .ok_or_else(|| "stampworld config section is not a table".to_string())?;
        sw_tbl.insert(
            "password".to_string(),
            toml::Value::String(pass.to_string()),
        );
    }

    if let Some(user) = colnect_user {
        let col_tbl = root_table
            .entry("colnect")
            .or_insert_with(|| toml::Value::Table(toml::map::Map::new()))
            .as_table_mut()
            .ok_or_else(|| "colnect config section is not a table".to_string())?;
        col_tbl.insert(
            "username".to_string(),
            toml::Value::String(user.trim().to_string()),
        );
    }
    if let Some(pass) = colnect_pass.filter(|pass| !pass.is_empty()) {
        let col_tbl = root_table
            .entry("colnect")
            .or_insert_with(|| toml::Value::Table(toml::map::Map::new()))
            .as_table_mut()
            .ok_or_else(|| "colnect config section is not a table".to_string())?;
        col_tbl.insert(
            "password".to_string(),
            toml::Value::String(pass.to_string()),
        );
    }

    let rendered = toml::to_string_pretty(&root_table)
        .map_err(|e| format!("failed to render updated config TOML: {}", e))?;
    fs::write(config_path, rendered)
        .map_err(|e| format!("failed to write {}: {}", config_path.display(), e))?;
    Ok(())
}

fn save_runtime_albumeasy_cli_path(cli_path: &str) -> Result<(), String> {
    let path = cli_path.trim();
    if path.is_empty() {
        return Err("AlbumEasy CLI path cannot be empty".to_string());
    }

    save_runtime_string_setting("albumeasy_cli_path", Some(path))
}

fn save_runtime_bootstrap_albums_root_path(path: Option<&str>) -> Result<(), String> {
    save_runtime_string_setting("bootstrap_albums_root_path", path)
}

fn start_bootstrap_stampworld_job(req: BootstrapStampWorldRunRequest) -> Result<String, String> {
    let country = req.country.trim().to_string();
    if country.is_empty() {
        return Err("Country is required".to_string());
    }
    if req.start_year > req.end_year {
        return Err("Start year must be less than or equal to end year".to_string());
    }
    let (country_url, _) = crate::stampworld::country_url::load_country_url(&country)?;

    let cfg = crate::config::load_config("config.toml");
    let sw_user = cfg.effective_stampworld_username().unwrap_or_default();
    let sw_pass = cfg.effective_stampworld_password().unwrap_or_default();
    if sw_user.trim().is_empty() || sw_pass.trim().is_empty() {
        return Err(
            "StampWorld account login credentials are missing. Please register at https://www.stampworld.com/en/profiles/register/ and save your username and password in Site Accounts before pulling StampWorld data.".to_string(),
        );
    }

    let slug = country.replace(' ', "-");
    let albums_root = resolve_bootstrap_albums_root().unwrap_or_else(|| PathBuf::from("Albums"));
    let db_path = albums_root
        .join(&slug)
        .join(format!("{}.db", slug))
        .to_string_lossy()
        .to_string();
    let command_cwd = albums_root
        .parent()
        .map(|p| p.to_path_buf())
        .or_else(|| std::env::current_dir().ok())
        .unwrap_or_else(|| PathBuf::from("."));

    {
        let mut state = stampworld_job_state()
            .lock()
            .map_err(|_| "Failed to lock StampWorld state".to_string())?;
        if matches!(&*state, StampWorldJobState::Running { .. }) {
            return Err("A StampWorld pull is already running".to_string());
        }
        *state = StampWorldJobState::Running {
            country: country.clone(),
            db_path: db_path.clone(),
        };
    }

    let exe =
        std::env::current_exe().map_err(|e| format!("failed to resolve executable: {}", e))?;
    let args = build_stampworld_args(&req, &country_url);
    let display_cmd = format!(
        "{} {}",
        exe.display(),
        args.iter()
            .map(|a| quote_for_log(a))
            .collect::<Vec<_>>()
            .join(" ")
    );
    let country_for_thread = country.clone();
    let db_path_for_thread = db_path.clone();
    let command_cwd_for_thread = command_cwd.clone();

    log_runtime_event(&format!("StampWorld: starting command {}", display_cmd));
    log_runtime_event(&format!(
        "StampWorld: request context country={} start_year={} end_year={} preset={} extra_flags={}",
        req.country.trim(),
        req.start_year,
        req.end_year,
        req.preset.as_deref().unwrap_or("basic"),
        req.extra_flags.as_deref().unwrap_or("")
    ));
    log_runtime_event(&format!(
        "StampWorld: resolved paths albums_root={} command_cwd={} db_path={}",
        albums_root.display(),
        command_cwd.display(),
        db_path
    ));
    log_runtime_event(&format!(
        "StampWorld: pre-run db snapshot => {}",
        stampworld_db_snapshot(&db_path)
    ));
    log_runtime_event("StampWorld: running. You can watch progress in Runtime Log.");

    thread::spawn(move || {
        let albums_root_env = albums_root.to_string_lossy().to_string();
        let launch_with_cwd = |use_cwd: bool| -> std::io::Result<std::process::Child> {
            let mut cmd = Command::new(&exe);
            if use_cwd {
                cmd.current_dir(&command_cwd_for_thread);
            }
            cmd.env("STAMP_ALBUMS_ROOT", &albums_root_env)
                .args(&args)
                // Force non-interactive execution; if confirmation is needed,
                // the run must provide explicit flags (for example --yes).
                .stdin(Stdio::null())
                .stdout(Stdio::piped())
                .stderr(Stdio::piped());
            cmd.spawn()
        };

        let use_preferred_cwd = command_cwd_for_thread.exists() && command_cwd_for_thread.is_dir();
        if !use_preferred_cwd {
            log_runtime_event(&format!(
                "StampWorld: command cwd is not usable, falling back to process default cwd: {}",
                command_cwd_for_thread.display()
            ));
        }

        let mut child = match launch_with_cwd(use_preferred_cwd) {
            Ok(c) => c,
            Err(first_err) => {
                let should_retry_without_cwd =
                    use_preferred_cwd && cfg!(windows) && first_err.raw_os_error() == Some(123);
                if should_retry_without_cwd {
                    log_runtime_event(&format!(
                        "StampWorld: launch failed with invalid path syntax (os error 123). Retrying without custom cwd (cwd was {}).",
                        command_cwd_for_thread.display()
                    ));
                    match launch_with_cwd(false) {
                        Ok(c) => c,
                        Err(retry_err) => {
                            let msg = format!(
                                "StampWorld: failed to launch command after retry: {} (exe={}, cwd={}, args={})",
                                retry_err,
                                exe.display(),
                                command_cwd_for_thread.display(),
                                args.iter()
                                    .map(|a| quote_for_log(a))
                                    .collect::<Vec<_>>()
                                    .join(" ")
                            );
                            log_runtime_event(&msg);
                            set_stampworld_state(StampWorldJobState::Finished {
                                success: false,
                                country: country_for_thread.clone(),
                                db_path: db_path_for_thread.clone(),
                                message: msg,
                            });
                            return;
                        }
                    }
                } else {
                    let msg = format!(
                        "StampWorld: failed to launch command: {} (exe={}, cwd={}, args={})",
                        first_err,
                        exe.display(),
                        command_cwd_for_thread.display(),
                        args.iter()
                            .map(|a| quote_for_log(a))
                            .collect::<Vec<_>>()
                            .join(" ")
                    );
                    log_runtime_event(&msg);
                    set_stampworld_state(StampWorldJobState::Finished {
                        success: false,
                        country: country_for_thread.clone(),
                        db_path: db_path_for_thread.clone(),
                        message: msg,
                    });
                    return;
                }
            }
        };

        let out_handle = child.stdout.take().map(|stdout| {
            thread::spawn(move || {
                let reader = BufReader::new(stdout);
                for line in reader.lines().map_while(Result::ok) {
                    if !line.trim().is_empty() {
                        log_runtime_event(&format!("StampWorld: {}", line));
                    }
                }
            })
        });

        let err_handle = child.stderr.take().map(|stderr| {
            thread::spawn(move || {
                let reader = BufReader::new(stderr);
                for line in reader.lines().map_while(Result::ok) {
                    if !line.trim().is_empty() {
                        log_runtime_event(&format!("StampWorld [stderr]: {}", line));
                    }
                }
            })
        });

        let wait_result = child.wait();
        if let Some(h) = out_handle {
            let _ = h.join();
        }
        if let Some(h) = err_handle {
            let _ = h.join();
        }

        match wait_result {
            Ok(status) if status.success() => {
                let msg = format!(
                    "StampWorld pull completed for {}. Open Review to continue.",
                    country_for_thread
                );
                log_runtime_event(&msg);
                log_runtime_event(&format!(
                    "StampWorld: post-run db snapshot => {}",
                    stampworld_db_snapshot(&db_path_for_thread)
                ));
                set_stampworld_state(StampWorldJobState::Finished {
                    success: true,
                    country: country_for_thread.clone(),
                    db_path: db_path_for_thread.clone(),
                    message: msg,
                });
            }
            Ok(status) => {
                let msg = format!(
                    "StampWorld pull failed for {} (exit status {}).",
                    country_for_thread, status
                );
                log_runtime_event(&msg);
                log_runtime_event(&format!(
                    "StampWorld: failed-run db snapshot => {}",
                    stampworld_db_snapshot(&db_path_for_thread)
                ));
                set_stampworld_state(StampWorldJobState::Finished {
                    success: false,
                    country: country_for_thread.clone(),
                    db_path: db_path_for_thread.clone(),
                    message: msg,
                });
            }
            Err(e) => {
                let msg = format!(
                    "StampWorld command wait failed for {}: {}",
                    country_for_thread, e
                );
                log_runtime_event(&msg);
                log_runtime_event(&format!(
                    "StampWorld: wait-error db snapshot => {}",
                    stampworld_db_snapshot(&db_path_for_thread)
                ));
                set_stampworld_state(StampWorldJobState::Finished {
                    success: false,
                    country: country_for_thread.clone(),
                    db_path: db_path_for_thread.clone(),
                    message: msg,
                });
            }
        }
    });

    Ok(format!(
        "StampWorld pull started for {}. Command: {}",
        country, display_cmd
    ))
}

#[derive(Debug, Deserialize)]
struct SelectedMatch {
    left_rowid: i64,
    colnect_id: String,
    selected_catalog_code: Option<String>,
    selected_catalog_type: Option<String>,
    width: Option<String>,
    height: Option<String>,
}

#[derive(Debug, Deserialize, Default, Clone)]
struct FieldSelection {
    update_series: bool,
    update_description: bool,
    update_watermark: bool,
    update_design: bool,
    update_engraving: bool,
    update_perforation: bool,
    update_context: bool,
    update_colnect_links: bool,
    update_colnect_image_url: bool,
    update_colnect_metadata: bool,
    replace_sg_number: bool,
}

#[derive(Debug, Deserialize)]
struct ApplyMatchesEnvelope {
    matches: Vec<SelectedMatch>,
    fields: FieldSelection,
}

#[derive(Debug, Serialize)]
struct ApplyMatchesResponse {
    updated_rows: usize,
    skipped_rows: usize,
    skipped_details: Vec<String>,
    processed_colnect_ids: Vec<String>,
    errors: Vec<String>,
}

#[derive(Debug, Deserialize)]
struct AddColnectStampRequest {
    colnect_id: String,
    source_left_rowid: Option<i64>,
    target_sg_number: Option<String>,
    target_year: Option<i32>,
    target_series: Option<String>,
    associate_image: bool,
    image_mode: Option<String>,
    upload_data_url: Option<String>,
    upload_filename: Option<String>,
}

#[derive(Debug, Serialize)]
struct AddColnectStampResponse {
    ok: bool,
    message: String,
    added_left: Option<LeftStamp>,
    processed_colnect_id: Option<String>,
}

#[derive(Debug, Deserialize, Default)]
#[serde(default)]
struct SaveLeftStampRequest {
    rowid: i64,
    sg_number: String,
    catalog_code: String,
    year: i32,
    series: String,
    description: String,
    watermark: String,
    design: String,
    engraving: String,
    perforation: String,
    context: String,
    width: String,
    height: String,
    colnect_page_url: String,
    colnect_image_url: String,
    colnect_id: String,
    colnect_name: String,
    colnect_catalog_codes: String,
    colnect_country: String,
    colnect_width: String,
    colnect_height: String,
    colnect_format: String,
    colnect_emission: String,
    colnect_printing: String,
    colnect_paper: String,
    colnect_gum: String,
    colnect_ord_mi: String,
    colnect_ord_sn: String,
    colnect_ord_yt: String,
    colnect_face_value: String,
    colnect_currency: String,
    colnect_ord_sg: String,
    colnect_expiry_date: String,
    colnect_print_run: String,
    colnect_colors: String,
    colnect_parent_item: String,
    colnect_variant: String,
    colnect_overprint_variant: String,
    colnect_score: String,
    colnect_accuracy: String,
    colnect_list: String,
    colnect_quantity: String,
    colnect_condition: String,
    colnect_public_note: String,
    colnect_private_note: String,
    image_mode: Option<String>,
    upload_data_url: Option<String>,
    upload_filename: Option<String>,
}

#[derive(Debug, Serialize)]
struct SaveLeftStampResponse {
    ok: bool,
    message: String,
    updated_left: Option<LeftStamp>,
}

#[derive(Debug, Deserialize, Default)]
#[serde(default)]
struct AddLeftStampRequest {
    source_rowid: Option<i64>,
    sg_number: String,
    catalog_code: String,
    year: i32,
    series: String,
    description: String,
    watermark: String,
    design: String,
    engraving: String,
    perforation: String,
    context: String,
    width: String,
    height: String,
    colnect_page_url: String,
    colnect_image_url: String,
    colnect_id: String,
    colnect_name: String,
    colnect_catalog_codes: String,
    colnect_country: String,
    colnect_width: String,
    colnect_height: String,
    colnect_format: String,
    colnect_emission: String,
    colnect_printing: String,
    colnect_paper: String,
    colnect_gum: String,
    colnect_ord_mi: String,
    colnect_ord_sn: String,
    colnect_ord_yt: String,
    colnect_face_value: String,
    colnect_currency: String,
    colnect_ord_sg: String,
    colnect_expiry_date: String,
    colnect_print_run: String,
    colnect_colors: String,
    colnect_parent_item: String,
    colnect_variant: String,
    colnect_overprint_variant: String,
    colnect_score: String,
    colnect_accuracy: String,
    colnect_list: String,
    colnect_quantity: String,
    colnect_condition: String,
    colnect_public_note: String,
    colnect_private_note: String,
    image_mode: Option<String>,
    upload_data_url: Option<String>,
    upload_filename: Option<String>,
}

#[derive(Debug, Serialize)]
struct AddLeftStampResponse {
    ok: bool,
    message: String,
    added_left: Option<LeftStamp>,
}

#[derive(Debug, Deserialize)]
struct DeleteLeftStampRequest {
    rowid: i64,
}

#[derive(Debug, Serialize)]
struct DeleteLeftStampResponse {
    ok: bool,
    message: String,
    deleted_rowid: Option<i64>,
    restored_colnect_id: Option<String>,
}

#[derive(Debug, Deserialize)]
struct ClearLeftColnectLinkRequest {
    rowid: i64,
}

#[derive(Debug, Serialize)]
struct ClearLeftColnectLinkResponse {
    ok: bool,
    message: String,
    updated_left: Option<LeftStamp>,
    restored_colnect_id: Option<String>,
}

#[derive(Debug, Deserialize)]
struct DeleteColnectCandidateRequest {
    colnect_id: String,
}

#[derive(Debug, Serialize)]
struct DeleteColnectCandidateResponse {
    ok: bool,
    message: String,
    deleted_stamp_rows: usize,
    deleted_code_rows: usize,
}

#[derive(Debug, Deserialize)]
struct UndoColnectDeleteRequest {
    colnect_id: String,
}

#[derive(Debug, Serialize)]
struct UndoColnectDeleteResponse {
    ok: bool,
    message: String,
    restored_rows: usize,
}

#[derive(Debug, Deserialize)]
struct ShutdownRequest {
    generate_album: bool,
    #[serde(default)]
    generate_pdf: bool,
    #[serde(default)]
    start_year: Option<i32>,
    #[serde(default)]
    end_year: Option<i32>,
}

#[derive(Debug, Serialize)]
struct ShutdownResponse {
    ok: bool,
    message: String,
    generated_output_path: Option<String>,
    generated_pdf_path: Option<String>,
}

#[derive(Debug, Deserialize)]
struct ColnectImportRequest {
    country: Option<String>,
}

#[derive(Debug, Serialize)]
struct ColnectImportResponse {
    ok: bool,
    message: String,
    files_processed: usize,
    stamps_imported: usize,
    stamps_skipped: usize,
    errors: Vec<String>,
}

#[derive(Debug, Deserialize)]
struct UpdateDefaultCatalogRequest {
    default_catalog_code: String,
}

#[derive(Debug, Serialize)]
struct UpdateDefaultCatalogResponse {
    ok: bool,
    message: String,
}

#[derive(Debug, Clone, Serialize)]
struct ConfigEditorField {
    id: String,
    section_id: String,
    section_title: String,
    key: String,
    template_value: String,
    current_value: String,
    /// Value from the global config.toml before any album override is applied.
    /// Equals `current_value` when there is no album override for this field.
    global_value: String,
    /// True when this field is explicitly set in the album-local config.toml.
    is_album_override: bool,
    comments: Vec<String>,
    from_template: bool,
}

#[derive(Debug, Clone, Serialize)]
struct ConfigEditorSection {
    id: String,
    title: String,
    comments: Vec<String>,
    fields: Vec<ConfigEditorField>,
}

#[derive(Debug, Serialize)]
struct ConfigEditorDataResponse {
    ok: bool,
    message: String,
    sections: Vec<ConfigEditorSection>,
    /// Empty string when there is no active album (bootstrap UI).
    album_name: String,
    /// True when Albums/<album_name>/config.toml already exists.
    has_album_override: bool,
}

#[derive(Debug, Deserialize)]
struct SaveConfigEditorRequest {
    values: HashMap<String, String>,
}

#[derive(Debug, Serialize)]
struct SaveConfigEditorResponse {
    ok: bool,
    message: String,
    reload_required: bool,
}

/// Boxed payload for the `Selected` bootstrap outcome to avoid large enum size.
pub struct ReviewUiSelected {
    pub db_path: String,
    pub country: String,
    pub server: Server,
    pub bind: String,
}

pub enum ReviewUiBootstrapOutcome {
    Exit,
    AlreadyRunning,
    ReloadRequested,
    Selected(Box<ReviewUiSelected>),
}

pub enum ReviewUiRunOutcome {
    Exit,
    ReloadRequested,
    ReturnToStartRequested,
}

fn path_to_file_url(path: &Path) -> Option<String> {
    let canonical = path.canonicalize().ok()?;

    #[cfg(windows)]
    {
        let raw = canonical.to_string_lossy().replace('\\', "/");
        let normalized = raw.strip_prefix("//?/").unwrap_or(&raw);
        let encoded = normalized
            .split('/')
            .enumerate()
            .map(|(idx, segment)| {
                // Keep Windows drive prefix (for example C:) readable in file:/// URLs.
                if idx == 0 && segment.ends_with(':') {
                    segment.to_string()
                } else {
                    urlencoding::encode(segment).into_owned()
                }
            })
            .collect::<Vec<_>>()
            .join("/");
        return Some(format!("file:///{}", encoded));
    }

    #[cfg(not(windows))]
    {
        let encoded = canonical
            .to_string_lossy()
            .split('/')
            .map(|segment| urlencoding::encode(segment).into_owned())
            .collect::<Vec<_>>()
            .join("/");
        Some(format!("file://{}", encoded))
    }
}

fn open_local_path(path: &Path) -> bool {
    let Some(url) = path_to_file_url(path) else {
        log::warn!("Failed to build file URL for {}", path.display());
        return false;
    };

    if let Err(error) = webbrowser::open(&url) {
        log::warn!(
            "Failed to open {} in default viewer: {}",
            path.display(),
            error
        );
        return false;
    }

    true
}

fn try_spawn_browser_command(program: &str, args: &[&str]) -> bool {
    Command::new(program)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .is_ok()
}

fn try_spawn_browser_command_any(programs: &[&str], args: &[&str]) -> bool {
    for program in programs {
        if try_spawn_browser_command(program, args) {
            return true;
        }
    }
    false
}

fn try_open_url_once(url: &str) -> bool {
    if webbrowser::open(url).is_ok() {
        return true;
    }

    if try_spawn_browser_command_any(&["xdg-open", "/usr/bin/xdg-open", "/bin/xdg-open"], &[url]) {
        return true;
    }
    if try_spawn_browser_command_any(&["gio", "/usr/bin/gio", "/bin/gio"], &["open", url]) {
        return true;
    }
    if try_spawn_browser_command_any(&["kde-open5", "/usr/bin/kde-open5"], &[url]) {
        return true;
    }
    if try_spawn_browser_command_any(&["kde-open6", "/usr/bin/kde-open6"], &[url]) {
        return true;
    }
    if try_spawn_browser_command_any(&["kde-open", "/usr/bin/kde-open"], &[url]) {
        return true;
    }
    if try_spawn_browser_command_any(&["sensible-browser", "/usr/bin/sensible-browser"], &[url]) {
        return true;
    }

    false
}

fn open_review_ui_url(url: &str) {
    log_startup(&format!("Review UI: opening browser → {}", url));
    for attempt in 1..=4 {
        if try_open_url_once(url) {
            if attempt > 1 {
                log_runtime_event(&format!(
                    "Review UI: browser auto-open succeeded on retry {}.",
                    attempt
                ));
            }
            return;
        }
        thread::sleep(Duration::from_millis(350));
    }

    log_runtime_event(&format!(
        "Review UI: automatic browser launch failed. Open this URL manually: {}",
        url
    ));
}

fn mime_from_path(path: &Path) -> &'static str {
    match path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase()
        .as_str()
    {
        "jpg" | "jpeg" => "image/jpeg",
        "png" => "image/png",
        "webp" => "image/webp",
        _ => "application/octet-stream",
    }
}

fn bind_review_server(
    bind_addr_opt: Option<&str>,
) -> Result<(Server, String), Box<dyn std::error::Error>> {
    if let Some(explicit) = bind_addr_opt {
        let address = if let Some(port) = explicit.strip_prefix("localhost:") {
            std::net::SocketAddr::from(([127, 0, 0, 1], port.parse::<u16>()?))
        } else {
            explicit.parse::<std::net::SocketAddr>().map_err(|_| {
                std::io::Error::other(
                    "Review UI bind must be a loopback IP or localhost with a port",
                )
            })?
        };
        if !address.ip().is_loopback() {
            return Err(std::io::Error::other(
                "Review UI only supports loopback binding; remote access is not authenticated",
            )
            .into());
        }
        let srv = Server::http(address).map_err(|e| {
            std::io::Error::other(format!(
                "failed to start review UI server on {}: {}",
                explicit, e
            ))
        })?;
        let bound = srv
            .server_addr()
            .to_ip()
            .ok_or_else(|| std::io::Error::other("Review UI did not bind a TCP address"))?;
        return Ok((srv, bound.to_string()));
    }

    // Debug builds use a different base port so a dev instance and a release
    // instance can run side-by-side without fighting over ports.
    const RELEASE_BASE: u16 = 7878;
    const DEBUG_BASE: u16 = 7879;
    let base_port: u16 = if cfg!(debug_assertions) {
        DEBUG_BASE
    } else {
        RELEASE_BASE
    };
    let build_label = if cfg!(debug_assertions) {
        "debug"
    } else {
        "release"
    };
    log_startup(&format!(
        "Review UI startup: build={}, port range {}-{}",
        build_label,
        base_port,
        base_port + 9,
    ));

    const MAX_TRIES: u16 = 10;
    let mut last_err = String::new();
    for offset in 0..MAX_TRIES {
        let candidate = format!("127.0.0.1:{}", base_port + offset);

        match probe_port(&candidate) {
            PortProbeResult::OurApp(url) if offset == 0 => {
                // Base port is already serving our app — reuse it.
                log_startup(&format!(
                    "Review UI: {} instance already running at {} — reusing",
                    build_label, url
                ));
                return Err(std::io::Error::other(format!("__already_running__{}", url)).into());
            }
            PortProbeResult::OurApp(_) | PortProbeResult::OtherApp => {
                // Another session (ours or foreign) owns this port — skip it.
                log_startup(&format!(
                    "Review UI: port {} in use, trying next",
                    base_port + offset
                ));
                last_err = format!("port {} in use", base_port + offset);
                continue;
            }
            PortProbeResult::Free => {}
        }

        match Server::http(&candidate) {
            Ok(srv) => {
                log_startup(&format!("Review UI: bound to {}", candidate));
                return Ok((srv, candidate));
            }
            Err(e) => {
                last_err = format!("{}", e);
            }
        }
    }

    Err(std::io::Error::other(format!(
        "failed to start review UI server: all ports {}-{} are in use (last error: {}). \
                 Kill the existing process with `fuser -k {}/tcp` or specify a free port with \
                 `--review-ui-bind 127.0.0.1:<PORT>`.",
        base_port,
        base_port + MAX_TRIES - 1,
        last_err,
        base_port,
    ))
    .into())
}

/// If `err` is the sentinel error from `bind_review_server` indicating that
/// our own app is already listening, extract and return the URL.
fn already_running_url(err: &dyn std::error::Error) -> Option<String> {
    err.to_string()
        .strip_prefix("__already_running__")
        .map(|url| url.to_string())
}

enum PortProbeResult {
    /// Nothing is listening on this port.
    Free,
    /// Our app (same build type: debug or release) is listening.
    OurApp(String),
    /// Something else is listening (foreign app, other build type, old binary).
    OtherApp,
}

/// Probe `addr` with a quick HTTP GET `/api/ping`.
/// Classifies the result as Free / OurApp / OtherApp.
/// Append `msg` to a startup log file in the system temp directory.
/// Useful for diagnosing port selection when the app is launched from a
/// desktop shortcut with no terminal (Terminal=false).
fn log_startup(msg: &str) {
    use std::io::Write;
    let ts = crate::time_utils::formatted_now("%Y-%m-%d %H:%M:%S");

    // Write to every candidate location — Wayland desktop sessions may use a
    // different TMPDIR than the interactive shell, so we cover both.
    let home = std::env::var("HOME")
        .ok()
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| std::path::PathBuf::from("/tmp"));
    let candidates: &[std::path::PathBuf] = &[
        std::env::temp_dir().join("stamp_album_gen2_startup.log"),
        // Home-dir fallback: reachable regardless of TMPDIR.
        home.join(".local")
            .join("share")
            .join("stamp_album_gen2_startup.log"),
    ];
    for path in candidates {
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        if let Ok(mut f) = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(path)
        {
            let _ = writeln!(f, "[{}] {}", ts, msg);
        }
    }
    log_runtime_event(msg);
}

fn probe_port(addr: &str) -> PortProbeResult {
    use std::io::{Read, Write};
    use std::net::TcpStream;

    let sock_addr: std::net::SocketAddr = match addr.parse() {
        Ok(a) => a,
        Err(_) => return PortProbeResult::Free,
    };

    let mut stream = match TcpStream::connect_timeout(&sock_addr, Duration::from_millis(150)) {
        Ok(s) => s,
        Err(_) => return PortProbeResult::Free, // nothing listening
    };

    let _ = stream.set_read_timeout(Some(Duration::from_millis(500)));

    let req = format!(
        "GET /api/ping HTTP/1.0\r\nHost: {}\r\nConnection: close\r\n\r\n",
        addr
    );
    if stream.write_all(req.as_bytes()).is_err() {
        return PortProbeResult::OtherApp;
    }

    // Read in a loop: HTTP/1.0 + Connection:close means the server closes
    // after the response, but TCP may deliver headers and body in separate
    // reads, so we accumulate until EOF or timeout.
    let mut buf = vec![0u8; 4096];
    let mut total = 0usize;
    loop {
        match stream.read(&mut buf[total..]) {
            Ok(0) => break,
            Ok(n) => {
                total += n;
                if total >= buf.len() {
                    break;
                }
            }
            Err(_) => break, // read timeout or error — use whatever we got
        }
    }
    let response = std::str::from_utf8(&buf[..total]).unwrap_or("");

    // Grab the body after the HTTP header blank line.
    let body = response.split("\r\n\r\n").nth(1).unwrap_or("").trim();

    let expected_build = if cfg!(debug_assertions) {
        "debug"
    } else {
        "release"
    };

    let result = if body.contains("\"stamp_album_gen2\"") && body.contains(expected_build) {
        PortProbeResult::OurApp(format!("http://{}/", addr))
    } else if body.contains("\"stamp_album_gen2\"") {
        // Our app but wrong build type (e.g. debug is here, we're release).
        PortProbeResult::OtherApp
    } else {
        // Either no response body, 404, or a completely foreign service.
        PortProbeResult::OtherApp
    };

    let label = match &result {
        PortProbeResult::Free => "Free".to_string(),
        PortProbeResult::OurApp(u) => format!("OurApp({})", u),
        PortProbeResult::OtherApp => format!("OtherApp (body={:?})", body),
    };
    log_startup(&format!("probe_port({}) => {}", addr, label));

    result
}

fn is_colnect_csv_file(path: &Path) -> bool {
    let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
        return false;
    };
    let lower = name.to_ascii_lowercase();
    lower.ends_with(".csv")
        && (lower.contains("colnect") || lower.starts_with("en_stamps_csv_list_countr"))
}

fn count_colnect_csv_files_rec(root: &Path) -> usize {
    count_import_files_rec(root, is_colnect_csv_file)
}

fn is_stampworld_import_file(path: &Path) -> bool {
    path.extension()
        .and_then(|value| value.to_str())
        .is_some_and(|value| matches!(value.to_ascii_lowercase().as_str(), "pdf" | "html" | "htm"))
}

fn count_import_files_rec(root: &Path, accepts: fn(&Path) -> bool) -> usize {
    if !root.exists() {
        return 0;
    }
    let Ok(entries) = fs::read_dir(root) else {
        return 0;
    };

    let mut count = 0usize;
    for entry in entries.flatten() {
        let p = entry.path();
        if p.is_dir() {
            count += count_import_files_rec(&p, accepts);
        } else if accepts(&p) {
            count += 1;
        }
    }
    count
}

fn count_colnect_candidates_in_db(db_path: &Path) -> usize {
    let Ok(conn) = Connection::open(db_path) else {
        return 0;
    };
    let has_table: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name='colnect_stamps'",
            [],
            |r| r.get(0),
        )
        .unwrap_or(0);
    if has_table <= 0 {
        return 0;
    }
    conn.query_row(
        "SELECT COUNT(*) FROM colnect_stamps WHERE COALESCE(is_deleted, 0) = 0",
        [],
        |r| r.get::<_, i64>(0),
    )
    .unwrap_or(0)
    .max(0) as usize
}

fn scan_bootstrap_countries() -> Vec<BootstrapCountryInfo> {
    let Some(albums_root) = resolve_bootstrap_albums_root() else {
        return Vec::new();
    };
    let Ok(entries) = fs::read_dir(&albums_root) else {
        return Vec::new();
    };

    let mut out = Vec::new();
    for entry in entries.flatten() {
        let dir = entry.path();
        if !dir.is_dir() {
            continue;
        }
        let Some(slug) = dir.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        let db_path = dir.join(format!("{}.db", slug));
        if !db_path.exists() {
            continue;
        }
        match Connection::open_with_flags(&db_path, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)
            .map_err(|e| e.to_string())
            .and_then(|conn| crate::external_album::is_imported(&conn))
        {
            Ok(true) => continue,
            Ok(false) => {}
            Err(error) => {
                log_runtime_event(&format!("Album discovery: {}: {error}", db_path.display()));
                continue;
            }
        }

        let country = slug.replace('-', " ");
        let colnect_dir = dir.join("colnect");
        let stampworld_dir = dir.join("stampworld");
        let colnect_file_count = count_colnect_csv_files_rec(&colnect_dir);
        let stampworld_file_count =
            count_import_files_rec(&stampworld_dir, is_stampworld_import_file);
        let colnect_candidate_count = count_colnect_candidates_in_db(&db_path);
        out.push(BootstrapCountryInfo {
            country,
            db_path: db_path.to_string_lossy().to_string(),
            colnect_file_count,
            colnect_candidate_count,
            colnect_dir: colnect_dir.to_string_lossy().to_string(),
            stampworld_file_count,
            stampworld_dir: stampworld_dir.to_string_lossy().to_string(),
        });
    }

    out.sort_by_key(|a| a.country.to_lowercase());
    out
}

fn bundled_placeholder_jpg() -> &'static [u8] {
    include_bytes!("../assets/new/stampplaceholder.jpg")
}

fn create_bootstrap_country_or_theme(
    req: &BootstrapCreateCountryRequest,
) -> Result<BootstrapCreateCountryResponse, String> {
    let raw_name = req.name.trim();
    if raw_name.is_empty() {
        return Err("Country or theme name cannot be empty.".to_string());
    }

    if raw_name.chars().any(|c| {
        matches!(
            c,
            '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|' | '\0'..='\x1f'
        )
    }) || raw_name.contains("..")
    {
        return Err(
            "Name contains invalid characters (/ \\ : * ? \" < > | or control characters)"
                .to_string(),
        );
    }

    let upper_name = raw_name.to_ascii_uppercase();
    if matches!(
        upper_name.as_str(),
        "CON"
            | "PRN"
            | "AUX"
            | "NUL"
            | "COM1"
            | "COM2"
            | "COM3"
            | "COM4"
            | "COM5"
            | "COM6"
            | "COM7"
            | "COM8"
            | "COM9"
            | "LPT1"
            | "LPT2"
            | "LPT3"
            | "LPT4"
            | "LPT5"
            | "LPT6"
            | "LPT7"
            | "LPT8"
            | "LPT9"
    ) {
        return Err("Name is a reserved system device name.".to_string());
    }

    let albums_root = resolve_bootstrap_albums_root()
        .ok_or_else(|| "Albums root directory could not be resolved.".to_string())?;

    let slug = raw_name.replace(' ', "-");
    let country_dir = albums_root.join(&slug);
    let colnect_dir = country_dir.join("colnect");
    let images_dir = country_dir.join("images");
    let db_path = country_dir.join(format!("{}.db", slug));

    fs::create_dir_all(&country_dir).map_err(|e| {
        format!(
            "Failed to create country directory {}: {}",
            country_dir.display(),
            e
        )
    })?;
    fs::create_dir_all(&colnect_dir).map_err(|e| {
        format!(
            "Failed to create colnect directory {}: {}",
            colnect_dir.display(),
            e
        )
    })?;
    fs::create_dir_all(&images_dir).map_err(|e| {
        format!(
            "Failed to create images directory {}: {}",
            images_dir.display(),
            e
        )
    })?;

    let db_path_str = db_path.to_string_lossy().to_string();
    let was_new = !db_path.exists();
    let conn = crate::db_utils::init_db(&db_path_str)
        .map_err(|e| format!("Failed to initialize database {}: {}", db_path.display(), e))?;

    if was_new {
        log_runtime_event(&format!(
            "Bootstrap: created new country/theme '{}' at {} with initialized database",
            raw_name,
            country_dir.display()
        ));
    } else {
        log_runtime_event(&format!(
            "Bootstrap: country/theme '{}' already exists at {}",
            raw_name,
            country_dir.display()
        ));
    }

    let count: i64 = conn
        .query_row("SELECT COUNT(*) FROM stamps", [], |row| row.get(0))
        .unwrap_or(0);
    if count == 0 {
        let placeholder_path = images_dir.join("placeholder.jpg");
        if !placeholder_path.exists() {
            match fs::write(&placeholder_path, bundled_placeholder_jpg()) {
                Ok(()) => {}
                Err(e) => {
                    log_runtime_event(&format!(
                        "Bootstrap: warning: failed to write starter placeholder image {}: {}",
                        placeholder_path.display(),
                        e
                    ));
                }
            }
        }
        if let Err(e) = conn.execute(
            "INSERT INTO stamps (
                country, sg_number, catalog_code, year, series, description, image_path
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            rusqlite::params![
                raw_name,
                "1",
                "sg",
                2026,
                "Starter Placeholder",
                "Starter placeholder stamp — delete or edit after adding/matching records.",
                "images/placeholder.jpg",
            ],
        ) {
            log_runtime_event(&format!(
                "Bootstrap: warning: failed to insert starter placeholder stamp: {}",
                e
            ));
        } else {
            log_runtime_event(&format!(
                "Bootstrap: seeded starter placeholder stamp and image for '{}'",
                raw_name
            ));
        }
    }

    let display_country = slug.replace('-', " ");
    Ok(BootstrapCreateCountryResponse {
        ok: true,
        message: format!("Country/Theme '{}' is ready.", display_country),
        country: Some(display_country),
        db_path: Some(db_path_str),
    })
}

fn current_bootstrap_albums_root() -> Option<String> {
    resolve_bootstrap_albums_root().map(|p| p.to_string_lossy().to_string())
}

fn pick_bootstrap_albums_root_via_dialog() -> Result<Option<String>, String> {
    let current = current_bootstrap_albums_root().unwrap_or_else(|| ".".to_string());
    pick_folder_via_dialog("Select Albums Root (Albums folder or its parent)", &current)
}

#[cfg(windows)]
fn pick_folder_via_dialog(title: &str, current: &str) -> Result<Option<String>, String> {
    windows_picker::pick(windows_picker::PickerKind::Folder, title, current)
}

#[cfg(not(windows))]
pub(crate) fn pick_folder_via_dialog(title: &str, current: &str) -> Result<Option<String>, String> {
    if which::which("zenity").is_ok() {
        let output = Command::new("zenity")
            .arg("--file-selection")
            .arg("--directory")
            .arg("--title")
            .arg(title)
            .arg("--filename")
            .arg(format!("{}/", current.trim_end_matches('/')))
            .output()
            .map_err(|e| format!("failed to launch zenity: {}", e))?;

        return folder_picker_result("zenity", output);
    }

    if which::which("kdialog").is_ok() {
        let output = Command::new("kdialog")
            .arg("--getexistingdirectory")
            .arg(current)
            .arg("--title")
            .arg(title)
            .output()
            .map_err(|e| format!("failed to launch kdialog: {}", e))?;

        return folder_picker_result("kdialog", output);
    }

    Err("No supported folder picker found (install zenity or kdialog)".to_string())
}

#[cfg(not(windows))]
fn folder_picker_result(
    name: &str,
    output: std::process::Output,
) -> Result<Option<String>, String> {
    if output.status.success() {
        let selected = String::from_utf8(output.stdout)
            .map_err(|e| format!("{} returned an invalid UTF-8 folder path: {}", name, e))?;
        let selected = selected.trim().to_string();
        return if selected.is_empty() {
            Ok(None)
        } else {
            Ok(Some(selected))
        };
    }
    if output.status.code() == Some(1) {
        return Ok(None);
    }
    Err(format!(
        "{} failed ({}): {}",
        name,
        output.status,
        String::from_utf8_lossy(&output.stderr).trim()
    ))
}

fn pick_and_copy_stampworld_file_via_dialog(country: &str) -> BootstrapPickColnectFileResponse {
    let fail = |msg: String| BootstrapPickColnectFileResponse {
        ok: false,
        picked: false,
        message: msg,
        file_name: None,
        dest_path: None,
        colnect_dir: None,
    };

    let countries = scan_bootstrap_countries();
    let info = match countries.iter().find(|c| c.country == country) {
        Some(i) => i.clone(),
        None => return fail(format!("Country '{}' not found", country)),
    };

    let sw_dir = PathBuf::from(&info.stampworld_dir);
    let sw_dir_str = sw_dir.to_string_lossy().to_string();
    let title = format!("Select StampWorld PDF/HTML for {}", country);
    pick_and_copy_colnect_file_to_dir(&sw_dir, &title, &sw_dir_str, true, fail)
}

fn pick_and_copy_colnect_file_via_dialog(country: &str) -> BootstrapPickColnectFileResponse {
    let fail = |msg: String| BootstrapPickColnectFileResponse {
        ok: false,
        picked: false,
        message: msg,
        file_name: None,
        dest_path: None,
        colnect_dir: None,
    };

    let countries = scan_bootstrap_countries();
    let info = match countries.iter().find(|c| c.country == country) {
        Some(i) => i.clone(),
        None => return fail(format!("Country '{}' not found", country)),
    };

    let colnect_dir = PathBuf::from(&info.colnect_dir);
    let colnect_dir_str = colnect_dir.to_string_lossy().to_string();
    let title = format!("Select Colnect CSV for {}", country);
    pick_and_copy_colnect_file_to_dir(&colnect_dir, &title, &colnect_dir_str, false, fail)
}

#[cfg(windows)]
fn pick_albumeasy_cli_path_via_dialog(
    current_path: Option<&str>,
) -> Result<Option<String>, String> {
    let start = current_path
        .map(str::trim)
        .filter(|v| !v.is_empty())
        .unwrap_or(".");
    windows_picker::pick(
        windows_picker::PickerKind::Executable,
        "Select AlbumEasy CLI executable",
        start,
    )
}

#[cfg(not(windows))]
fn pick_albumeasy_cli_path_via_dialog(
    current_path: Option<&str>,
) -> Result<Option<String>, String> {
    let title = "Select AlbumEasy CLI executable";
    let start = current_path
        .map(str::trim)
        .filter(|v| !v.is_empty())
        .unwrap_or("/");

    if which::which("zenity").is_ok() {
        let output = Command::new("zenity")
            .arg("--file-selection")
            .arg("--title")
            .arg(title)
            .arg("--filename")
            .arg(start)
            .output()
            .map_err(|e| format!("failed to launch zenity: {}", e))?;

        if output.status.success() {
            let selected = String::from_utf8_lossy(&output.stdout).trim().to_string();
            return Ok(if selected.is_empty() {
                None
            } else {
                Some(selected)
            });
        }

        if output.status.code() == Some(1) {
            return Ok(None);
        }

        return Err(format!(
            "zenity failed: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }

    if which::which("kdialog").is_ok() {
        let output = Command::new("kdialog")
            .arg("--getopenfilename")
            .arg(start)
            .arg("*")
            .arg("--title")
            .arg(title)
            .output()
            .map_err(|e| format!("failed to launch kdialog: {}", e))?;

        if output.status.success() {
            let selected = String::from_utf8_lossy(&output.stdout).trim().to_string();
            return Ok(if selected.is_empty() {
                None
            } else {
                Some(selected)
            });
        }

        if output.status.code() == Some(1) {
            return Ok(None);
        }

        return Err(format!(
            "kdialog failed: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }

    Err("No supported file picker found (install zenity or kdialog)".to_string())
}

fn pick_and_copy_colnect_file_for_db(db_path: &str) -> BootstrapPickColnectFileResponse {
    let fail = |msg: String| BootstrapPickColnectFileResponse {
        ok: false,
        picked: false,
        message: msg,
        file_name: None,
        dest_path: None,
        colnect_dir: None,
    };

    let colnect_dir = Path::new(db_path)
        .parent()
        .map(|p| p.join("colnect"))
        .unwrap_or_else(|| PathBuf::from("colnect"));
    let colnect_dir_str = colnect_dir.to_string_lossy().to_string();
    let title = "Select Colnect CSV for current country".to_string();
    pick_and_copy_colnect_file_to_dir(&colnect_dir, &title, &colnect_dir_str, false, fail)
}

fn pick_and_copy_colnect_file_to_dir<F>(
    colnect_dir: &Path,
    title: &str,
    colnect_dir_str: &str,
    stampworld: bool,
    fail: F,
) -> BootstrapPickColnectFileResponse
where
    F: Fn(String) -> BootstrapPickColnectFileResponse,
{
    if !colnect_dir.exists()
        && let Err(e) = fs::create_dir_all(colnect_dir)
    {
        return fail(format!("Could not create colnect dir: {}", e));
    }
    #[cfg(windows)]
    let pick_result = windows_picker::pick(
        if stampworld {
            windows_picker::PickerKind::Stampworld
        } else {
            windows_picker::PickerKind::Csv
        },
        title,
        colnect_dir_str,
    );

    #[cfg(not(windows))]
    let pick_result: Result<Option<String>, String> = (|| {
        let starting = format!("{}/", colnect_dir_str.trim_end_matches('/'));
        let filter = if stampworld {
            "StampWorld PDF/HTML | *.pdf *.html *.htm *.PDF *.HTML *.HTM"
        } else {
            "Colnect CSV | *.csv *.CSV"
        };
        if which::which("zenity").is_ok() {
            let output = Command::new("zenity")
                .arg("--file-selection")
                .arg("--title")
                .arg(title)
                .arg("--filename")
                .arg(&starting)
                .arg("--file-filter")
                .arg(filter)
                .output()
                .map_err(|e| format!("failed to launch zenity: {}", e))?;

            if output.status.success() {
                let selected = String::from_utf8_lossy(&output.stdout).trim().to_string();
                return Ok(if selected.is_empty() {
                    None
                } else {
                    Some(selected)
                });
            }
            if output.status.code() == Some(1) {
                return Ok(None);
            }
            return Err(format!(
                "zenity failed: {}",
                String::from_utf8_lossy(&output.stderr).trim()
            ));
        }

        if which::which("kdialog").is_ok() {
            let output = Command::new("kdialog")
                .arg("--getopenfilename")
                .arg(&starting)
                .arg(filter)
                .arg("--title")
                .arg(title)
                .output()
                .map_err(|e| format!("failed to launch kdialog: {}", e))?;

            if output.status.success() {
                let selected = String::from_utf8_lossy(&output.stdout).trim().to_string();
                return Ok(if selected.is_empty() {
                    None
                } else {
                    Some(selected)
                });
            }
            if output.status.code() == Some(1) {
                return Ok(None);
            }
            return Err(format!(
                "kdialog failed: {}",
                String::from_utf8_lossy(&output.stderr).trim()
            ));
        }

        Err("No supported file picker found (install zenity or kdialog)".to_string())
    })();

    match pick_result {
        Err(e) => fail(e),
        Ok(None) => BootstrapPickColnectFileResponse {
            ok: true,
            picked: false,
            message: "Cancelled".to_string(),
            file_name: None,
            dest_path: None,
            colnect_dir: Some(colnect_dir_str.to_string()),
        },
        Ok(Some(src_path)) => {
            let src = PathBuf::from(&src_path);
            if stampworld && !is_stampworld_import_file(&src) {
                return fail("Select a StampWorld PDF or HTML file".to_string());
            }
            let file_name = src
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_else(|| "file.csv".to_string());
            let dest = colnect_dir.join(&file_name);
            let copy = if stampworld && dest.exists() {
                let source = match fs::canonicalize(&src) {
                    Ok(path) => path,
                    Err(error) => return fail(format!("Cannot resolve selected file: {}", error)),
                };
                let destination = match fs::canonicalize(&dest) {
                    Ok(path) => path,
                    Err(error) => {
                        return fail(format!("Cannot resolve destination file: {}", error));
                    }
                };
                if source != destination {
                    return fail(format!(
                        "Destination already exists: {}. Select the existing file or rename the new file to avoid overwriting it.",
                        dest.display()
                    ));
                }
                Ok(0)
            } else {
                fs::copy(&src, &dest)
            };
            match copy {
                Ok(_) => BootstrapPickColnectFileResponse {
                    ok: true,
                    picked: true,
                    message: format!("Copied '{}' to user folder(s) dir.", file_name),
                    file_name: Some(file_name),
                    dest_path: Some(dest.to_string_lossy().to_string()),
                    colnect_dir: Some(colnect_dir_str.to_string()),
                },
                Err(e) => fail(format!("Copy failed: {}", e)),
            }
        }
    }
}

fn set_bootstrap_albums_root_override(path: &str) -> Result<Option<String>, String> {
    let trimmed = path.trim();
    if trimmed.is_empty() {
        ensure_runtime_startup_files()?;
        save_runtime_bootstrap_albums_root_path(None)?;
        {
            let mut guard = bootstrap_albums_root_override()
                .lock()
                .map_err(|_| "failed to lock albums root override state".to_string())?;
            *guard = None;
        }
        return Ok(current_bootstrap_albums_root());
    }

    let candidate = PathBuf::from(trimmed);
    let resolved = if let Some(path) = normalize_albums_root_candidate(&candidate) {
        path
    } else if candidate.exists() && candidate.is_dir() && is_directory_empty(&candidate)? {
        // For a brand-new empty folder, create an Albums root inside it so
        // startup behavior matches first-run expectations.
        candidate.join("Albums")
    } else {
        return Err(
            "Path must point to an Albums directory, a folder containing Albums, or an empty folder"
                .to_string(),
        );
    };

    if !resolved.exists() {
        fs::create_dir_all(&resolved)
            .map_err(|e| format!("failed to create Albums root {}: {}", resolved.display(), e))?;
    }

    if !resolved.exists() || !resolved.is_dir() {
        return Err(format!(
            "Albums path does not exist or is not a directory: {}",
            resolved.display()
        ));
    }

    ensure_runtime_startup_files()?;
    save_runtime_bootstrap_albums_root_path(Some(&resolved.to_string_lossy()))?;

    let mut guard = bootstrap_albums_root_override()
        .lock()
        .map_err(|_| "failed to lock albums root override state".to_string())?;
    *guard = Some(resolved.clone());
    Ok(Some(resolved.to_string_lossy().to_string()))
}

fn resolve_bootstrap_albums_root() -> Option<PathBuf> {
    if let Ok(guard) = bootstrap_albums_root_override().lock()
        && let Some(path) = guard.as_ref()
        && path.exists()
        && path.is_dir()
    {
        return Some(path.clone());
    }

    if let Some(persisted) = crate::config::load_config("config.toml")
        .effective_bootstrap_albums_root_path()
        .map(PathBuf::from)
        && let Some(albums_dir) = normalize_albums_root_candidate(&persisted)
    {
        if let Ok(mut guard) = bootstrap_albums_root_override().lock() {
            *guard = Some(albums_dir.clone());
        }
        return Some(albums_dir);
    }

    if let Ok(mut dir) = std::env::current_dir() {
        for _ in 0..8 {
            if let Some(albums_dir) = normalize_albums_root_candidate(&dir) {
                return Some(albums_dir);
            }
            if !dir.pop() {
                break;
            }
        }
    }

    if let Ok(exe_path) = std::env::current_exe()
        && let Some(mut dir) = exe_path.parent().map(|p| p.to_path_buf())
    {
        for _ in 0..8 {
            if let Some(albums_dir) = normalize_albums_root_candidate(&dir) {
                return Some(albums_dir);
            }
            if !dir.pop() {
                break;
            }
        }
    }

    None
}

fn normalize_albums_root_candidate(path: &Path) -> Option<PathBuf> {
    if !path.exists() || !path.is_dir() {
        return None;
    }

    let direct = path.join("Albums");
    if direct.exists() && direct.is_dir() {
        return Some(direct);
    }

    if path
        .file_name()
        .and_then(|n| n.to_str())
        .map(|name| name.eq_ignore_ascii_case("albums"))
        .unwrap_or(false)
    {
        return Some(path.to_path_buf());
    }

    None
}

fn resolve_image_abs(db_path: &str, album_name: &str, rel_image_path: &str) -> String {
    let rel = rel_image_path.trim();
    if rel.is_empty() {
        return String::new();
    }

    let p1 = crate::file_utils::resolve_album_image_path(album_name, rel);
    debug!(
        "resolve_image_abs: db_path='{}' album='{}' rel='{}' -> p1='{}' (exists={})",
        db_path,
        album_name,
        rel,
        p1.display(),
        p1.exists()
    );
    if p1.exists() {
        return p1.to_string_lossy().to_string();
    }

    if let Some(parent) = Path::new(db_path).parent() {
        let p2 = parent.join(rel);
        debug!(
            "resolve_image_abs: checking parent path p2='{}' (exists={})",
            p2.display(),
            p2.exists()
        );
        if p2.exists() {
            return p2.to_string_lossy().to_string();
        }
    }

    debug!(
        "resolve_image_abs: no local image resolved for rel='{}'",
        rel
    );
    String::new()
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

/// Review UI display defaults (sort, colours, checkbox defaults, AlbumEasy flags).
pub struct MatcherPayloadOptions<'a> {
    pub default_catalog_code: &'a str,
    pub default_sort_mode: &'a str,
    pub odd_row_color: &'a str,
    pub even_row_color: &'a str,
    pub first_column_color: &'a str,
    pub second_column_color: &'a str,
    pub series_default_checked: bool,
    pub description_default_checked: bool,
    pub watermark_default_checked: bool,
    pub design_default_checked: bool,
    pub engraving_default_checked: bool,
    pub perforation_default_checked: bool,
    pub context_default_checked: bool,
    pub colnect_links_default_checked: bool,
    pub colnect_image_url_default_checked: bool,
    pub colnect_metadata_default_checked: bool,
    pub replace_sg_number_default_checked: bool,
    pub right_unmatched_only_default_checked: bool,
    pub show_imageless_left_rows_default: bool,
    pub albumeasy_auto_generate_pdf_default: bool,
    pub albumeasy_cli_configured: bool,
    pub pdf_renderer: &'a str,
    pub catalog_family_options: &'a [String],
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

    Ok(MatcherPayload {
        left,
        right,
        album_name: album_name.to_string(),
        colnect_dir: album_dir_for_ui(db_path, album_name)
            .join("colnect")
            .to_string_lossy()
            .to_string(),
        colnect_file_count: count_colnect_csv_files_rec(
            &album_dir_for_ui(db_path, album_name).join("colnect"),
        ),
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

/// Open `path` in the OS file manager. Returns `true` if a command was
/// successfully spawned. Works on Linux (xdg-open / gio / nautilus) and
/// Windows (explorer.exe).
pub(super) fn open_folder_in_file_manager(path: &str) -> bool {
    #[cfg(target_os = "windows")]
    {
        Command::new("explorer")
            .arg(path)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .is_ok()
    }
    #[cfg(not(target_os = "windows"))]
    {
        for prog in &[
            "xdg-open",
            "/usr/bin/xdg-open",
            "/bin/xdg-open",
            "gio",
            "/usr/bin/gio",
        ] {
            let args: &[&str] = if prog.ends_with("gio") {
                &["open", path]
            } else {
                &[path]
            };
            let ok = Command::new(prog)
                .args(args)
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()
                .is_ok();
            if ok {
                return true;
            }
        }
        false
    }
}

/// Load config, merging any album-local `config.toml` override on top of the
/// global one.  This is the preferred way to obtain a `Config` inside any
/// handler that already knows `db_path` and `album_name`.
fn load_album_config(db_path: &str, album_name: &str) -> crate::config::Config {
    let album_dir = album_dir_for_ui(db_path, album_name);
    crate::config::load_config_with_override("config.toml", &album_dir)
}

fn safe_filename_token(raw: &str) -> String {
    let mut out = String::new();
    for ch in raw.chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch.to_ascii_lowercase());
        } else if ch == '-' || ch == '_' {
            out.push(ch);
        } else if ch.is_whitespace() {
            out.push('_');
        }
    }
    if out.is_empty() {
        "stamp".to_string()
    } else {
        out
    }
}

fn ext_from_data_url(data_url: &str, fallback_name: &str) -> &'static str {
    if data_url.starts_with("data:image/png") {
        return "png";
    }
    if data_url.starts_with("data:image/webp") {
        return "webp";
    }
    if data_url.starts_with("data:image/jpeg") || data_url.starts_with("data:image/jpg") {
        return "jpg";
    }

    let lower = fallback_name.to_ascii_lowercase();
    if lower.ends_with(".png") {
        "png"
    } else if lower.ends_with(".webp") {
        "webp"
    } else {
        "jpg"
    }
}

fn store_uploaded_image_from_data_url(
    db_path: &str,
    album_name: &str,
    colnect_id: &str,
    upload_data_url: &str,
    upload_filename: Option<&str>,
) -> Result<String, String> {
    let (header, payload) = upload_data_url
        .split_once(',')
        .ok_or_else(|| "upload data URL missing comma separator".to_string())?;

    if !header.contains(";base64") {
        return Err("upload data URL must be base64-encoded".to_string());
    }

    let bytes = base64::engine::general_purpose::STANDARD
        .decode(payload.trim())
        .map_err(|e| format!("failed to decode upload bytes: {}", e))?;

    if bytes.is_empty() {
        return Err("upload bytes are empty".to_string());
    }

    if image::load_from_memory(&bytes).is_err() {
        return Err("uploaded bytes are not a valid image".to_string());
    }

    let fallback_name = upload_filename.unwrap_or("upload.jpg");
    let ext = ext_from_data_url(upload_data_url, fallback_name);

    let ts = chrono::Utc::now().format("%Y%m%d%H%M%S");
    let cid = safe_filename_token(colnect_id);
    let file_name = format!("colnect_{}_{}.{}", cid, ts, ext);

    let album_dir = album_dir_for_ui(db_path, album_name);
    let images_dir = album_dir.join("images");
    fs::create_dir_all(&images_dir).map_err(|e| {
        format!(
            "failed to create images directory {}: {}",
            images_dir.display(),
            e
        )
    })?;

    let abs_path = images_dir.join(&file_name);
    fs::write(&abs_path, &bytes).map_err(|e| {
        format!(
            "failed to write uploaded image {}: {}",
            abs_path.display(),
            e
        )
    })?;

    Ok(format!("images/{}", file_name))
}

fn colnect_import_data(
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

/// Write `default_catalog_code` into the album-local config override
/// (`Albums/<name>/config.toml`), preserving any other per-album overrides
/// already present and only storing values that differ from the global config.
/// Build config editor data for a country review UI session.
/// Returns `(sections, has_album_override)` where sections have `current_value`
/// set to the merged (effective) value and `global_value` / `is_album_override`
/// populated correctly.
///
/// Write a minimal album-local config.toml that stores only the fields that
/// differ from the global config.  The file is written into `album_dir`.
/// Returns the number of fields written (0 = nothing changed vs global).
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

    // struct ReviewState {
    //     reload_requested: bool,
    //     return_to_start_requested: bool,
    //     conn: Connection,
    //     db_path: String,
    //     album_name: String,
    //     html: String,
    //     right_map: HashMap<String, RightCandidate>,
    //     default_catalog_code: String,
    //     default_sort_mode: String,
    //     odd_row_color: String,
    //     even_row_color: String,
    //     first_column_color: String,
    //     second_column_color: String,
    //     series_default_checked: bool,
    //     description_default_checked: bool,
    //     watermark_default_checked: bool,
    //     design_default_checked: bool,
    //     engraving_default_checked: bool,
    //     perforation_default_checked: bool,
    //     context_default_checked: bool,
    //     colnect_links_default_checked: bool,
    //     colnect_image_url_default_checked: bool,
    //     colnect_metadata_default_checked: bool,
    //     replace_sg_number_default_checked: bool,
    //     right_unmatched_only_default_checked: bool,
    //     albumeasy_auto_generate_pdf_default: bool,
    //     albumeasy_cli_configured: bool,
    //     catalog_family_options: Vec<String>,
    // }
    // When calling serve_review_requests:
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
mod tests {
    #[test]
    fn test_parse_query_flag_with_default() {
        use super::parse_query_flag_with_default;

        assert!(parse_query_flag_with_default("/", "show_no_image", true));
        assert!(!parse_query_flag_with_default("/", "show_no_image", false));

        assert!(parse_query_flag_with_default(
            "/?show_no_image=1",
            "show_no_image",
            false
        ));
        assert!(parse_query_flag_with_default(
            "/?show_no_image=true",
            "show_no_image",
            false
        ));
        assert!(parse_query_flag_with_default(
            "/?show_no_image=yes",
            "show_no_image",
            false
        ));
        assert!(parse_query_flag_with_default(
            "/?show_no_image=on",
            "show_no_image",
            false
        ));
        assert!(parse_query_flag_with_default(
            "/?show_no_image",
            "show_no_image",
            false
        ));

        assert!(!parse_query_flag_with_default(
            "/?show_no_image=0",
            "show_no_image",
            true
        ));
        assert!(!parse_query_flag_with_default(
            "/?show_no_image=false",
            "show_no_image",
            true
        ));
        assert!(!parse_query_flag_with_default(
            "/?show_no_image=no",
            "show_no_image",
            true
        ));
        assert!(!parse_query_flag_with_default(
            "/?show_no_image=off",
            "show_no_image",
            true
        ));
    }

    #[cfg(unix)]
    #[test]
    fn linux_folder_picker_distinguishes_selection_cancel_and_failure() {
        use std::os::unix::process::ExitStatusExt;
        let output = |code, stdout: &[u8], stderr: &[u8]| std::process::Output {
            status: std::process::ExitStatus::from_raw(code << 8),
            stdout: stdout.to_vec(),
            stderr: stderr.to_vec(),
        };
        for name in ["zenity", "kdialog"] {
            assert_eq!(
                super::folder_picker_result(name, output(0, b"/tmp/Documents with spaces\n", b""))
                    .expect("selected"),
                Some("/tmp/Documents with spaces".to_string())
            );
            assert_eq!(
                super::folder_picker_result(name, output(1, b"", b"")).expect("cancelled"),
                None
            );
            let error = super::folder_picker_result(name, output(2, b"", b"cannot open display"))
                .expect_err("picker failure");
            assert!(error.contains(name));
            assert!(error.contains("cannot open display"));
            assert!(
                super::folder_picker_result(name, output(0, &[0xff], b"")).is_err(),
                "Invalid paths must not be silently changed"
            );
        }
    }

    #[test]
    fn explicit_review_bind_is_loopback_only() {
        for invalid in ["0.0.0.0:0", "[::]:0", "192.0.2.1:7878", "example.com:7878"] {
            assert!(
                super::bind_review_server(Some(invalid)).is_err(),
                "{invalid}"
            );
        }
        for valid in ["127.0.0.1:0", "localhost:0"] {
            let (server, address) = super::bind_review_server(Some(valid)).expect("loopback bind");
            let address: std::net::SocketAddr = address.parse().expect("socket address");
            assert!(address.ip().is_loopback());
            assert_ne!(address.port(), 0);
            drop(server);
        }
        let ipv6: std::net::SocketAddr = "[::1]:0".parse().expect("IPv6");
        if let Ok(probe) = std::net::TcpListener::bind(ipv6) {
            drop(probe);
            assert!(super::bind_review_server(Some("[::1]:0")).is_ok());
        }
    }

    use super::matcher_service::{
        mark_colnect_candidate_processed, sync_processed_colnect_candidates,
    };
    use rusqlite::Connection;

    #[test]
    fn stampworld_pull_arguments_preserve_multiword_identity_and_snapshot_the_url() {
        use clap::Parser;
        for (country, slug) in [
            ("South Korea", "South-Korea"),
            (
                "North Korean Occ. South Korea",
                "North-Korean-Occ.-South-Korea",
            ),
            ("British Canada", "British-Canada"),
        ] {
            let url = format!("https://www.stampworld.com/en/stamps/{slug}/");
            let req = super::BootstrapStampWorldRunRequest {
                country: country.into(),
                start_year: 1970,
                end_year: 1980,
                preset: None,
                extra_flags: None,
            };
            let args = super::build_stampworld_args(&req, &url);
            let cli = crate::cli::Cli::try_parse_from(
                std::iter::once("stamp_album_gen2".to_string()).chain(args),
            )
            .expect("valid pull arguments");
            assert_eq!(cli.site_name.as_deref(), Some(country));
            assert_eq!(cli.album_name.as_deref(), Some(country));
            assert_eq!(cli.stampworld_country_url.as_deref(), Some(url.as_str()));
            assert_eq!(
                crate::stampworld::country_url::listing_url_from_country_url(
                    cli.stampworld_country_url.as_deref().expect("snapshot URL"),
                    cli.start_year,
                    cli.end_year,
                )
                .expect("listing"),
                format!("{url}Postage%20stamps/1970-1980?page="),
            );
        }
    }

    #[test]
    fn site_accounts_preserve_saved_passwords_and_unrelated_config() {
        let dir = tempfile::tempdir().expect("temp config directory");
        let path = dir.path().join("config.toml");
        std::fs::write(
            &path,
            "[stampworld]\nusername = 'sw-test'\npassword = 'sw-test-secret'\n\
             [colnect]\nusername = 'col-test'\npassword = 'col-test-secret'\n\
             [runtime]\nbootstrap_albums_root_path = 'Albums'\n",
        )
        .expect("write test config");
        super::save_site_credentials_to_path(&path, Some(" updated "), Some(""), None, None)
            .expect("save without replacing passwords");
        let content = std::fs::read_to_string(&path).expect("read config");
        let table: toml::Table = toml::from_str(&content).expect("parse saved config");
        assert_eq!(table["stampworld"]["username"].as_str(), Some("updated"));
        assert_eq!(
            table["stampworld"]["password"].as_str(),
            Some("sw-test-secret")
        );
        assert_eq!(
            table["colnect"]["password"].as_str(),
            Some("col-test-secret")
        );
        assert_eq!(
            table["runtime"]["bootstrap_albums_root_path"].as_str(),
            Some("Albums")
        );
        super::save_site_credentials_to_path(&path, None, Some("new-secret"), None, Some(""))
            .expect("replace StampWorld password only");
        let cfg: crate::config::Config =
            toml::from_str(&std::fs::read_to_string(&path).expect("read updated config"))
                .expect("parse config");
        assert_eq!(
            cfg.stampworld
                .as_ref()
                .expect("stampworld section")
                .password
                .as_deref(),
            Some("new-secret")
        );
        let status = super::account_auth_status_from_config(&cfg);
        assert!(status.stampworld.configured);
        assert!(status.colnect.configured);
        assert_eq!(
            status.stampworld.username,
            cfg.effective_stampworld_username()
                .expect("effective username")
        );
        let json = serde_json::to_string(&status).expect("serialize account status");
        assert!(!json.contains("new-secret"));
        assert!(!json.contains("col-test-secret"));
    }

    #[test]
    fn site_accounts_reject_invalid_config_without_overwriting_it() {
        let dir = tempfile::tempdir().expect("temp config directory");
        let path = dir.path().join("config.toml");
        for content in ["[stampworld", "stampworld = 'not a table'"] {
            std::fs::write(&path, content).expect("write invalid config");
            assert!(
                super::save_site_credentials_to_path(&path, Some("test"), None, None, None)
                    .is_err()
            );
            assert_eq!(
                std::fs::read_to_string(&path).expect("read config"),
                content
            );
        }
    }

    #[test]
    fn sync_processed_colnect_candidates_marks_existing_stamp_links() {
        let conn = Connection::open_in_memory().expect("in-memory db");
        conn.execute("CREATE TABLE stamps (colnect_id TEXT)", [])
            .expect("create stamps");
        conn.execute(
            "CREATE TABLE colnect_stamps (colnect_id TEXT, is_processed INTEGER DEFAULT 0)",
            [],
        )
        .expect("create colnect_stamps");

        conn.execute("INSERT INTO stamps (colnect_id) VALUES ('CID-1')", [])
            .expect("insert stamp");
        conn.execute(
            "INSERT INTO colnect_stamps (colnect_id, is_processed) VALUES ('CID-1', 0), ('CID-2', 1)",
            [],
        )
        .expect("insert candidates");

        sync_processed_colnect_candidates(&conn).expect("sync processed flags");

        let cid1: i64 = conn
            .query_row(
                "SELECT is_processed FROM colnect_stamps WHERE colnect_id = 'CID-1'",
                [],
                |row| row.get(0),
            )
            .expect("cid1 processed state");
        let cid2: i64 = conn
            .query_row(
                "SELECT is_processed FROM colnect_stamps WHERE colnect_id = 'CID-2'",
                [],
                |row| row.get(0),
            )
            .expect("cid2 processed state");

        assert_eq!(cid1, 1);
        assert_eq!(cid2, 0);
    }

    #[test]
    fn mark_colnect_candidate_processed_sets_flag_for_matching_candidate() {
        let conn = Connection::open_in_memory().expect("in-memory db");
        conn.execute(
            "CREATE TABLE colnect_stamps (colnect_id TEXT, is_processed INTEGER DEFAULT 0)",
            [],
        )
        .expect("create colnect_stamps");
        conn.execute(
            "INSERT INTO colnect_stamps (colnect_id, is_processed) VALUES ('CID-9', 0)",
            [],
        )
        .expect("insert candidate");

        let updated = mark_colnect_candidate_processed(&conn, "CID-9").expect("mark processed");
        let processed: i64 = conn
            .query_row(
                "SELECT is_processed FROM colnect_stamps WHERE colnect_id = 'CID-9'",
                [],
                |row| row.get(0),
            )
            .expect("processed state");

        assert_eq!(updated, 1);
        assert_eq!(processed, 1);
    }

    #[test]
    fn test_is_allowed_image_file_security() {
        use super::is_allowed_image_file;
        use std::path::Path;

        // Valid image extensions should pass
        assert!(is_allowed_image_file(Path::new("stamp.png")));
        assert!(is_allowed_image_file(Path::new("images/photo.jpg")));
        assert!(is_allowed_image_file(Path::new(
            "Albums/Switzerland/images/s1.JPEG"
        )));
        assert!(is_allowed_image_file(Path::new("flag.webp")));
        assert!(is_allowed_image_file(Path::new("coa.svg")));
        assert!(is_allowed_image_file(Path::new("icon.ico")));
        assert!(is_allowed_image_file(Path::new("bitmap.bmp")));
        assert!(is_allowed_image_file(Path::new("animation.gif")));

        // Sensitive, executable, or non-image files must be rejected
        assert!(!is_allowed_image_file(Path::new("config.toml")));
        assert!(!is_allowed_image_file(Path::new(
            "Albums/Switzerland/config.toml"
        )));
        assert!(!is_allowed_image_file(Path::new("stamps.db")));
        assert!(!is_allowed_image_file(Path::new(
            "Albums/Switzerland/Switzerland.db"
        )));
        assert!(!is_allowed_image_file(Path::new("/etc/passwd")));
        assert!(!is_allowed_image_file(Path::new("C:/Windows/win.ini")));
        assert!(!is_allowed_image_file(Path::new("secret.env")));
        assert!(!is_allowed_image_file(Path::new(".env")));
        assert!(!is_allowed_image_file(Path::new("id_rsa")));
        assert!(!is_allowed_image_file(Path::new("script.sh")));
        assert!(!is_allowed_image_file(Path::new("app.exe")));

        // Hidden files/directories must be rejected even with image extensions
        assert!(!is_allowed_image_file(Path::new(".git/HEAD.png")));
        assert!(!is_allowed_image_file(Path::new(".ssh/id_rsa.jpg")));
        assert!(!is_allowed_image_file(Path::new(".secret/stamp.png")));
    }

    #[test]
    fn test_create_bootstrap_country_or_theme_security_validation() {
        use super::{BootstrapCreateCountryRequest, create_bootstrap_country_or_theme};

        // Path traversal attempts must be rejected
        let r1 = create_bootstrap_country_or_theme(&BootstrapCreateCountryRequest {
            name: "../bad".to_string(),
        });
        assert!(r1.is_err(), "Must reject ../ traversal");

        let r2 = create_bootstrap_country_or_theme(&BootstrapCreateCountryRequest {
            name: "sub/folder".to_string(),
        });
        assert!(r2.is_err(), "Must reject / separator");

        let r3 = create_bootstrap_country_or_theme(&BootstrapCreateCountryRequest {
            name: "sub\\folder".to_string(),
        });
        assert!(r3.is_err(), "Must reject \\ separator");

        // Invalid Windows filename characters must be rejected
        for bad_char in [':', '*', '?', '"', '<', '>', '|'] {
            let r = create_bootstrap_country_or_theme(&BootstrapCreateCountryRequest {
                name: format!("bad{}name", bad_char),
            });
            assert!(r.is_err(), "Must reject character: {}", bad_char);
        }

        // Windows reserved device names must be rejected
        for reserved in ["CON", "PRN", "AUX", "NUL", "COM1", "LPT1"] {
            let r = create_bootstrap_country_or_theme(&BootstrapCreateCountryRequest {
                name: reserved.to_string(),
            });
            assert!(r.is_err(), "Must reject reserved device name: {}", reserved);
        }
    }

    #[test]
    fn test_resolve_album_image_path_prevents_traversal() {
        let p = crate::file_utils::resolve_album_image_path("Malta", "../../secret.png");
        // Must sanitize traversal components and resolve strictly inside images
        assert!(
            !p.to_string_lossy().contains(".."),
            "Path must not contain '..'"
        );
        assert!(p.ends_with("secret.png"), "Must preserve image filename");
        assert!(
            p.to_string_lossy().contains("images"),
            "Must be placed inside images directory"
        );
    }

    #[test]
    fn test_create_bootstrap_country_seeds_starter_placeholder() {
        use super::{
            BootstrapCreateCountryRequest, create_bootstrap_country_or_theme,
            set_bootstrap_albums_root_override,
        };
        let temp_dir = tempfile::tempdir().expect("tempdir");
        let albums_dir = temp_dir.path().join("Albums");
        std::fs::create_dir_all(&albums_dir).expect("create Albums dir");
        struct CleanupOverride;
        impl Drop for CleanupOverride {
            fn drop(&mut self) {
                let _ = set_bootstrap_albums_root_override("");
            }
        }
        let _cleanup = CleanupOverride;
        set_bootstrap_albums_root_override(&albums_dir.to_string_lossy())
            .expect("set bootstrap override");

        let res = create_bootstrap_country_or_theme(&BootstrapCreateCountryRequest {
            name: "Test Country".to_string(),
        })
        .expect("bootstrap new country");

        assert!(res.ok);
        assert_eq!(res.country.as_deref(), Some("Test Country"));

        let country_dir = albums_dir.join("Test-Country");
        let placeholder_img = country_dir.join("images").join("placeholder.jpg");
        assert!(
            placeholder_img.exists(),
            "Starter placeholder image must exist"
        );
        assert!(
            placeholder_img.metadata().unwrap().len() > 0,
            "Starter placeholder image must not be empty"
        );

        let db_path = country_dir.join("Test-Country.db");
        assert!(db_path.exists(), "Country database must exist");

        let conn = rusqlite::Connection::open(&db_path).expect("open db");
        let stamp_count: i64 = conn
            .query_row("SELECT COUNT(*) FROM stamps", [], |r| r.get(0))
            .expect("count stamps");
        assert_eq!(
            stamp_count, 1,
            "Must seed exactly 1 starter placeholder stamp"
        );

        let (sg, series, desc, img_path): (String, String, String, String) = conn
            .query_row(
                "SELECT sg_number, series, description, image_path FROM stamps LIMIT 1",
                [],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
            )
            .expect("read starter stamp");
        assert_eq!(sg, "1");
        assert_eq!(series, "Starter Placeholder");
        assert!(desc.contains("Starter placeholder"));
        assert_eq!(img_path, "images/placeholder.jpg");

        // Running again must be idempotent and not create duplicate records
        let res2 = create_bootstrap_country_or_theme(&BootstrapCreateCountryRequest {
            name: "Test Country".to_string(),
        })
        .expect("bootstrap existing country");
        assert!(res2.ok);

        let stamp_count_after: i64 = conn
            .query_row("SELECT COUNT(*) FROM stamps", [], |r| r.get(0))
            .expect("count stamps after");
        assert_eq!(stamp_count_after, 1, "Must remain exactly 1 stamp");
    }
}
pub mod pdf_parser;
