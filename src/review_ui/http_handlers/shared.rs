use super::super::*;

/// Incremental Content-Security-Policy for Review UI HTML documents.
/// Locks down `default-src`, `object-src`, `base-uri`, `form-action`, and `frame-ancestors`
/// while remaining compatible with embedded scripts/styles and remote stamp thumbnails.
pub(in crate::review_ui) const REVIEW_UI_HTML_CSP: &str = "default-src 'self'; script-src 'self' 'unsafe-inline'; style-src 'self' 'unsafe-inline'; img-src 'self' data: blob: https: http:; font-src 'self' data:; connect-src 'self'; object-src 'none'; base-uri 'self'; form-action 'self'; frame-ancestors 'none'";

/// Attaches baseline browser security headers (`X-Content-Type-Options`, `X-Frame-Options`,
/// `Referrer-Policy`) to any Review UI HTTP response.
pub(in crate::review_ui) fn with_security_headers<R: std::io::Read>(
    mut response: Response<R>,
) -> Response<R> {
    for (name, value) in [
        ("X-Content-Type-Options", "nosniff"),
        ("X-Frame-Options", "DENY"),
        ("Referrer-Policy", "no-referrer"),
    ] {
        if let Ok(header) = Header::from_bytes(name.as_bytes(), value.as_bytes()) {
            response = response.with_header(header);
        }
    }
    response
}

/// Attaches baseline security headers plus `Content-Security-Policy` to HTML responses.
pub(in crate::review_ui) fn with_html_security_headers<R: std::io::Read>(
    response: Response<R>,
) -> Response<R> {
    let mut response = with_security_headers(response);
    if let Ok(header) = Header::from_bytes(
        &b"Content-Security-Policy"[..],
        REVIEW_UI_HTML_CSP.as_bytes(),
    ) {
        response = response.with_header(header);
    }
    response
}

/// Sends a Review UI HTTP response with baseline security headers attached.
pub(in crate::review_ui) fn respond_secure<R: std::io::Read>(
    request: tiny_http::Request,
    response: Response<R>,
) -> std::io::Result<()> {
    request.respond(with_security_headers(response))
}

/// Sends an HTML Review UI HTTP response with CSP and baseline security headers attached.
pub(in crate::review_ui) fn respond_html_secure<R: std::io::Read>(
    request: tiny_http::Request,
    response: Response<R>,
) -> std::io::Result<()> {
    request.respond(with_html_security_headers(response))
}

fn bundled_favicon_png() -> &'static [u8] {
    include_bytes!("../../../assets/icons/generated/MainIcon.ico")
}

fn bundled_app_icon() -> &'static [u8] {
    include_bytes!("../../../assets/new/app.ico")
}

/// Returns the JSON body for `GET /api/ping`.
/// Used by `probe_for_our_instance()` on startup to detect a running copy.
fn ping_response_json() -> String {
    let build = if cfg!(debug_assertions) {
        "debug"
    } else {
        "release"
    };
    format!("{{\"app\":\"stamp_album_gen2\",\"build\":\"{}\"}}", build)
}

/// Validates that a requested file path has an allowed image extension and
/// contains no directory traversal into hidden or sensitive configuration paths.
pub fn is_allowed_image_file(path: &Path) -> bool {
    let Some(ext) = path.extension().and_then(|e| e.to_str()) else {
        return false;
    };
    match ext.to_ascii_lowercase().as_str() {
        "jpg" | "jpeg" | "png" | "webp" | "gif" | "svg" | "ico" | "bmp" => {}
        _ => return false,
    }

    for comp in path.components() {
        let name = comp.as_os_str().to_string_lossy();
        if (name.starts_with('.') && name != "." && name != "..")
            || name.eq_ignore_ascii_case("config.toml")
            || name.ends_with(".db")
        {
            return false;
        }
    }
    true
}

fn protect_local_request(
    request: tiny_http::Request,
    server: &Server,
) -> Option<tiny_http::Request> {
    let header = |name: &'static str| {
        let mut matches = request.headers().iter().filter(|h| h.field.equiv(name));
        let first = matches.next().map(|h| h.value.as_str());
        if matches.next().is_some() {
            None
        } else {
            first
        }
    };
    let valid = (|| {
        let bound = server.server_addr().to_ip()?;
        let host = header("Host")?;
        let url = reqwest::Url::parse(&format!("http://{host}/")).ok()?;
        if !url.username().is_empty()
            || url.password().is_some()
            || url.path() != "/"
            || url.query().is_some()
            || url.fragment().is_some()
            || url.port_or_known_default()? != bound.port()
        {
            return None;
        }
        let hostname = url.host_str()?;
        let is_local = hostname.eq_ignore_ascii_case("localhost")
            || hostname
                .trim_matches(['[', ']'])
                .parse::<std::net::IpAddr>()
                .is_ok_and(|ip| ip.is_loopback());
        if !is_local
            || header("Sec-Fetch-Site").is_some_and(|s| s.eq_ignore_ascii_case("cross-site"))
        {
            return None;
        }
        if let Some(origin) = header("Origin") {
            if !origin.eq_ignore_ascii_case(&format!("http://{host}")) {
                return None;
            }
        } else if request.method() != &Method::Get
            && request.method() != &Method::Head
            && !header("Content-Type").is_some_and(|value| {
                value
                    .split(';')
                    .next()
                    .is_some_and(|v| v.trim().eq_ignore_ascii_case("application/json"))
            })
        {
            return None;
        }
        Some(())
    })()
    .is_some();
    if valid {
        Some(request)
    } else {
        if let Err(error) = respond_secure(
            request,
            Response::from_string("Forbidden: local same-origin requests only")
                .with_status_code(StatusCode(403)),
        ) {
            log_runtime_event(&format!("Review UI request rejection failed: {error}"));
        }
        None
    }
}

fn respond_stampworld_import_result(
    request: tiny_http::Request,
    result: Result<serde_json::Value, String>,
) {
    let (body, status) = match result {
        Ok(body) => {
            log_runtime_event(&format!("StampWorld import: {}", body["message"]));
            (body, StatusCode(200))
        }
        Err(message) => {
            log_runtime_event(&format!("StampWorld import error: {}", message));
            (
                serde_json::json!({"ok": false, "picked": false, "message": message}),
                StatusCode(400),
            )
        }
    };
    let mut response = Response::from_string(body.to_string()).with_status_code(status);
    if let Ok(header) = Header::from_bytes("Content-Type", "application/json") {
        response = response.with_header(header);
    }
    if let Ok(header) = Header::from_bytes("Cache-Control", "no-store") {
        response = response.with_header(header);
    }
    if let Err(error) = respond_secure(request, response) {
        log_runtime_event(&format!("StampWorld import response failed: {}", error));
    }
}

fn handle_stampworld_import_request(
    mut request: tiny_http::Request,
    review: Option<(&Connection, &str, &str)>,
) -> Option<tiny_http::Request> {
    if request.method() != &Method::Post || request.url() != "/api/stampworld-import-file" {
        return Some(request);
    }
    let resolved = (|| -> Result<(String, String, PathBuf), String> {
        let mut body = String::new();
        request
            .as_reader()
            .read_to_string(&mut body)
            .map_err(|e| format!("Failed to read import request: {}", e))?;
        let req: BootstrapPickColnectFileRequest =
            serde_json::from_str(&body).map_err(|e| format!("Invalid import request: {}", e))?;
        let (country, db_path) = if let Some((_, country, db_path)) = review {
            (country.to_string(), db_path.to_string())
        } else {
            let bootstrap = scan_bootstrap_countries()
                .into_iter()
                .find(|c| c.country == req.country)
                .ok_or_else(|| format!("Country '{}' not found", req.country))?;
            (bootstrap.country, bootstrap.db_path)
        };
        let directory = Path::new(&db_path)
            .parent()
            .ok_or("Destination database has no parent directory")?
            .join("stampworld");
        Ok((country, db_path, directory))
    })();

    let (country, db_path, directory) = match resolved {
        Ok(v) => v,
        Err(message) => {
            respond_stampworld_import_result(request, Err(message));
            return None;
        }
    };

    log_runtime_event(&format!(
        "Opening StampWorld PDF/HTML file picker for {}...",
        country
    ));
    std::thread::spawn(move || {
        let result = (|| -> Result<serde_json::Value, String> {
            let fail = |message| BootstrapPickColnectFileResponse {
                ok: false,
                picked: false,
                message,
                file_name: None,
                dest_path: None,
                colnect_dir: None,
            };
            let picked = pick_and_copy_colnect_file_to_dir(
                &directory,
                &format!("Import StampWorld PDF/HTML for {}", country),
                &directory.to_string_lossy(),
                true,
                fail,
            );
            if !picked.ok {
                return Err(picked.message);
            }
            if !picked.picked {
                return Ok(
                    serde_json::json!({"ok": true, "picked": false, "message": "Cancelled"}),
                );
            }
            let path = picked
                .dest_path
                .as_deref()
                .ok_or("File picker returned no destination")?;
            let conn = crate::db_utils::init_db(&db_path).map_err(|e| e.to_string())?;
            let _ = conn.busy_timeout(Duration::from_secs(5));
            let summary = pdf_parser::import_stampworld_file(
                &conn,
                Path::new(path),
                &country,
                "1840",
                "9999",
            )
            .map_err(|e| format!("Import failed for {}: {}", path, e))?;
            let image_note = if summary.images_extracted > 0
                || summary.images_matched > 0
                || summary.images_backfilled > 0
            {
                let mut parts = vec![format!("{} image(s) linked", summary.images_matched)];
                if summary.images_backfilled > 0 {
                    parts.push(format!(
                        "{} backfilled on existing stamps",
                        summary.images_backfilled
                    ));
                }
                if summary.series_matched_exact > 0
                    || summary.series_matched_first_only > 0
                    || summary.series_unmatched > 0
                {
                    parts.push(format!(
                        "series: {} exact, {} single-image first row, {} unmatched",
                        summary.series_matched_exact,
                        summary.series_matched_first_only,
                        summary.series_unmatched
                    ));
                }
                format!(
                    " | Images: {} (backup kept in stampworld/)",
                    parts.join(", ")
                )
            } else {
                String::new()
            };
            let message = format!(
                "{}: found={}, imported={}, skipped={} (duplicates or year filter){}. Database: {}",
                picked.file_name.as_deref().unwrap_or(path),
                summary.total_found,
                summary.imported,
                summary.skipped,
                image_note,
                db_path,
            );
            Ok(serde_json::json!({
                "ok": true, "picked": true, "message": message,
                "summary": summary, "db_path": db_path, "file_name": picked.file_name,
            }))
        })();
        respond_stampworld_import_result(request, result);
    });
    None
}

// Removed duplicate function

fn handle_site_account_request(mut request: tiny_http::Request) -> Option<tiny_http::Request> {
    let method = request.method().clone();
    let url = request.url();
    let (body, status) = if method == Method::Get && url == "/api/account-auth-status" {
        (
            serde_json::json!(get_account_auth_status()),
            StatusCode(200),
        )
    } else if method == Method::Post && url == "/api/save-site-credentials" {
        let mut body = String::new();
        let result = match request.as_reader().read_to_string(&mut body) {
            Ok(_) => match serde_json::from_str::<SaveSiteCredentialsRequest>(&body) {
                Ok(req) => save_site_credentials(
                    req.stampworld_username.as_deref(),
                    req.stampworld_password.as_deref(),
                    req.colnect_username.as_deref(),
                    req.colnect_password.as_deref(),
                )
                .map_err(|error| (error, StatusCode(500))),
                Err(_) => Err((
                    "Invalid credentials request JSON".to_string(),
                    StatusCode(400),
                )),
            },
            Err(_) => Err((
                "Failed to read credentials request".to_string(),
                StatusCode(400),
            )),
        };
        let (response, status) = match result {
            Ok(()) => (
                SaveSiteCredentialsResponse {
                    ok: true,
                    message: "Site account credentials saved successfully to config.toml"
                        .to_string(),
                },
                StatusCode(200),
            ),
            Err((message, status)) => {
                log_runtime_event(&format!("Site Accounts: {}", message));
                (SaveSiteCredentialsResponse { ok: false, message }, status)
            }
        };
        (serde_json::json!(response), status)
    } else {
        return Some(request);
    };
    let mut response = Response::from_string(body.to_string()).with_status_code(status);
    if let Ok(header) = Header::from_bytes("Content-Type", "application/json") {
        response = response.with_header(header);
    }
    if let Ok(header) = Header::from_bytes("Cache-Control", "no-store") {
        response = response.with_header(header);
    }
    if let Err(error) = respond_secure(request, response) {
        log_runtime_event(&format!(
            "Site Accounts: failed to send response: {}",
            error
        ));
    }
    None
}

fn handle_update_request(request: tiny_http::Request) -> Option<tiny_http::Request> {
    let method = request.method().clone();
    let url = request.url();

    if method == Method::Get && (url == "/release-notes" || url == "/api/release-notes") {
        let content = std::fs::read_to_string("RELEASE_NOTES.md")
            .unwrap_or_else(|_| include_str!("../../../RELEASE_NOTES.md").to_string());
        let safe = content
            .replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;");
        let html = include_str!("release_notes.html").replace("{{RELEASE_NOTES_CONTENT}}", &safe);
        let mut response = Response::from_string(html).with_status_code(StatusCode(200));
        if let Ok(header) = Header::from_bytes("Content-Type", "text/html; charset=utf-8") {
            response = response.with_header(header);
        }
        if let Err(error) = respond_html_secure(request, response) {
            log_runtime_event(&format!(
                "Failed responding to release-notes request: {error}"
            ));
        }
        return None;
    }

    let (body, status) = if method == Method::Get && url == "/api/update-status" {
        let progress = crate::updater::get_update_progress();
        let resp = match crate::updater::check_for_updates(false) {
            Ok(info) => serde_json::json!({
                "ok": true,
                "update_available": info.update_available,
                "current_version": info.current_version,
                "latest_version": info.latest_version,
                "release_name": info.release_name,
                "release_notes": info.release_notes,
                "release_url": info.release_url,
                "asset_size": info.asset_size,
                "published_at": info.published_at,
                "progress": progress,
            }),
            Err(e) => serde_json::json!({
                "ok": false,
                "update_available": false,
                "current_version": crate::updater::current_version(),
                "error": e,
                "progress": progress,
            }),
        };
        (resp, StatusCode(200))
    } else if method == Method::Post && url == "/api/check-update-now" {
        let progress = crate::updater::get_update_progress();
        let resp = match crate::updater::check_for_updates(true) {
            Ok(info) => serde_json::json!({
                "ok": true,
                "update_available": info.update_available,
                "current_version": info.current_version,
                "latest_version": info.latest_version,
                "release_name": info.release_name,
                "release_notes": info.release_notes,
                "release_url": info.release_url,
                "asset_size": info.asset_size,
                "published_at": info.published_at,
                "progress": progress,
            }),
            Err(e) => serde_json::json!({
                "ok": false,
                "update_available": false,
                "current_version": crate::updater::current_version(),
                "error": e,
                "progress": progress,
            }),
        };
        (resp, StatusCode(200))
    } else if method == Method::Post && url == "/api/install-update" {
        match crate::updater::start_background_update() {
            Ok(()) => (
                serde_json::json!({ "ok": true, "message": "Update process started", "restarting": false }),
                StatusCode(200),
            ),
            Err(e) => (
                serde_json::json!({ "ok": false, "message": e, "restarting": false }),
                StatusCode(500),
            ),
        }
    } else {
        return Some(request);
    };

    let mut response = Response::from_string(body.to_string()).with_status_code(status);
    if let Ok(header) = Header::from_bytes("Content-Type", "application/json") {
        response = response.with_header(header);
    }
    if let Ok(header) = Header::from_bytes("Cache-Control", "no-store") {
        response = response.with_header(header);
    }
    if let Err(error) = respond_secure(request, response) {
        log_runtime_event(&format!("Failed responding to update request: {error}"));
    }
    None
}

fn handle_config_staleness_request(request: tiny_http::Request) -> Option<tiny_http::Request> {
    let method = request.method().clone();
    let url = request.url();
    let (body, status) = if method == Method::Get && url == "/api/config-staleness" {
        let user_content = std::fs::read_to_string("config.toml").unwrap_or_default();
        let missing = crate::config::check_config_staleness(&user_content);
        let resp = serde_json::json!({
            "ok": true,
            "stale": !missing.is_empty(),
            "missing_count": missing.len(),
            "missing_keys": missing,
            "current_version": crate::updater::current_version(),
        });
        (resp, StatusCode(200))
    } else if method == Method::Post && url == "/api/config-upgrade" {
        match crate::review_ui::config_editor::upgrade_global_config_file(
            "config.toml",
            "config_template.toml",
            "StampAlbumGenerator2HelpManual.pdf",
        ) {
            Ok(backup_path) => (
                serde_json::json!({
                    "ok": true,
                    "message": "Successfully updated config.toml to include new settings.",
                    "backup_path": backup_path,
                }),
                StatusCode(200),
            ),
            Err(e) => (
                serde_json::json!({
                    "ok": false,
                    "message": format!("Failed to update config.toml: {e}"),
                }),
                StatusCode(500),
            ),
        }
    } else {
        return Some(request);
    };

    let mut response = Response::from_string(body.to_string()).with_status_code(status);
    if let Ok(header) = Header::from_bytes("Content-Type", "application/json") {
        response = response.with_header(header);
    }
    if let Ok(header) = Header::from_bytes("Cache-Control", "no-store") {
        response = response.with_header(header);
    }
    if let Err(error) = respond_secure(request, response) {
        log_runtime_event(&format!(
            "Failed responding to config staleness request: {error}"
        ));
    }
    None
}

fn is_valid_pdf_bytes(bytes: &[u8]) -> bool {
    bytes.starts_with(b"%PDF-")
}

fn get_help_manual_bytes() -> Vec<u8> {
    let local_file = Path::new("StampAlbumGenerator2HelpManual.pdf");
    if local_file.is_file()
        && let Ok(bytes) = std::fs::read(local_file)
    {
        if is_valid_pdf_bytes(&bytes) {
            return bytes;
        }
        log_runtime_event(
            "Warning: local StampAlbumGenerator2HelpManual.pdf is not a valid PDF; serving embedded copy.",
        );
    }
    if let Ok(exe_path) = std::env::current_exe()
        && let Some(parent) = exe_path.parent()
    {
        let exe_help = parent.join("StampAlbumGenerator2HelpManual.pdf");
        if exe_help.is_file()
            && let Ok(bytes) = std::fs::read(exe_help)
        {
            if is_valid_pdf_bytes(&bytes) {
                return bytes;
            }
            log_runtime_event(
                "Warning: executable-adjacent StampAlbumGenerator2HelpManual.pdf is not a valid PDF; serving embedded copy.",
            );
        }
    }
    crate::config::embedded_pdf_help().to_vec()
}

fn handle_help_manual_request(request: tiny_http::Request) -> Option<tiny_http::Request> {
    let method = request.method().clone();
    let path = request.url().split('?').next().unwrap_or("");
    if method == Method::Get
        && (path == "/help-manual.pdf" || path == "/api/help-manual.pdf" || path == "/help-manual")
    {
        let pdf_bytes = get_help_manual_bytes();
        let mut response = Response::from_data(pdf_bytes).with_status_code(StatusCode(200));
        if let Ok(header) = Header::from_bytes(&b"Content-Type"[..], &b"application/pdf"[..]) {
            response = response.with_header(header);
        }
        if let Ok(header) = Header::from_bytes(
            &b"Content-Disposition"[..],
            &b"inline; filename=\"StampAlbumGenerator2HelpManual.pdf\""[..],
        ) {
            response = response.with_header(header);
        }
        if let Ok(header) = Header::from_bytes(
            &b"Cache-Control"[..],
            &b"no-cache, no-store, must-revalidate"[..],
        ) {
            response = response.with_header(header);
        }
        if let Err(error) = respond_secure(request, response) {
            log_runtime_event(&format!(
                "Failed responding to help manual request: {error}"
            ));
        }
        return None;
    }

    if method == Method::Post && path == "/api/open-help-manual" {
        let mut pdf_path = PathBuf::from("StampAlbumGenerator2HelpManual.pdf");
        if !pdf_path.is_file()
            && let Ok(exe_path) = std::env::current_exe()
            && let Some(parent) = exe_path.parent()
        {
            let exe_help = parent.join("StampAlbumGenerator2HelpManual.pdf");
            if exe_help.is_file() {
                pdf_path = exe_help;
            }
        }

        let launch_target = if pdf_path.is_file() {
            pdf_path
        } else {
            let temp_dir = std::env::temp_dir();
            let temp_help = temp_dir.join("StampAlbumGenerator2HelpManual.pdf");
            let _ = std::fs::write(&temp_help, crate::config::embedded_pdf_help());
            temp_help
        };

        let opened = open_local_path(&launch_target);
        let resp_json = if opened {
            serde_json::json!({ "ok": true, "message": "Opened Help Manual in default viewer." })
        } else {
            serde_json::json!({ "ok": false, "message": "Failed to open Help Manual with system viewer." })
        };
        let mut response =
            Response::from_string(resp_json.to_string()).with_status_code(if opened {
                StatusCode(200)
            } else {
                StatusCode(500)
            });
        if let Ok(h) = Header::from_bytes(&b"Content-Type"[..], &b"application/json"[..]) {
            response = response.with_header(h);
        }
        if let Err(error) = respond_secure(request, response) {
            log_runtime_event(&format!(
                "Failed responding to open help manual request: {error}"
            ));
        }
        return None;
    }

    Some(request)
}

fn handle_app_icon_request(request: tiny_http::Request) -> Option<tiny_http::Request> {
    let method = request.method().clone();
    let path = request.url().split('?').next().unwrap_or("");
    if method == Method::Get
        && (path == "/app-icon.ico" || path == "/app-icon.png" || path == "/assets/app.ico")
    {
        let mut resp = Response::from_data(bundled_app_icon().to_vec());
        if let Ok(h) = Header::from_bytes(&b"Content-Type"[..], &b"image/x-icon"[..]) {
            resp = resp.with_header(h);
        }
        if let Ok(h) = Header::from_bytes(&b"Cache-Control"[..], &b"public, max-age=86400"[..]) {
            resp = resp.with_header(h);
        }
        let _ = respond_secure(request, resp);
        return None;
    }
    Some(request)
}

fn handle_country_url_request(mut request: tiny_http::Request) -> Option<tiny_http::Request> {
    let path = request.url().split('?').next().unwrap_or("");
    if path != "/api/stampworld-country-url"
        || !matches!(request.method(), Method::Get | Method::Post)
    {
        return Some(request);
    }
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct SaveRequest {
        country: String,
        url: String,
    }
    let result = if request.method() == &Method::Get {
        let country = parse_query_param(request.url(), "country").unwrap_or_default();
        crate::stampworld::country_url::load_country_url(&country)
    } else {
        let mut body = String::new();
        request
            .as_reader()
            .read_to_string(&mut body)
            .map_err(|error| format!("Cannot read country URL request: {error}"))
            .and_then(|_| {
                serde_json::from_str::<SaveRequest>(&body)
                    .map_err(|error| format!("Invalid country URL request: {error}"))
            })
            .and_then(|input| {
                crate::stampworld::country_url::save_country_url(&input.country, &input.url)
            })
    };
    let (body, status) = match result {
        Ok((url, custom)) => (
            serde_json::json!({"ok":true, "url":url, "custom":custom}),
            StatusCode(200),
        ),
        Err(error) => {
            log_runtime_event(&format!("StampWorld country URL: {error}"));
            (
                serde_json::json!({"ok":false, "message":error}),
                StatusCode(400),
            )
        }
    };
    let mut response = Response::from_string(body.to_string()).with_status_code(status);
    if let Ok(header) = Header::from_bytes("Content-Type", "application/json") {
        response = response.with_header(header);
    }
    if let Ok(header) = Header::from_bytes("Cache-Control", "no-store") {
        response = response.with_header(header);
    }
    if let Err(error) = respond_secure(request, response) {
        log_runtime_event(&format!("StampWorld country URL response failed: {error}"));
    }
    None
}

pub(super) fn handle_common_pre_routes(
    request: tiny_http::Request,
    server: &Server,
    review_context: Option<(&Connection, &str, &str)>,
) -> Option<tiny_http::Request> {
    let request = protect_local_request(request, server)?;
    let request = handle_stampworld_import_request(request, review_context)?;
    let request = handle_site_account_request(request)?;
    let request = handle_update_request(request)?;
    let request = handle_config_staleness_request(request)?;
    let request = handle_help_manual_request(request)?;
    handle_app_icon_request(request)
}

pub(super) fn handle_country_url(request: tiny_http::Request) -> Option<tiny_http::Request> {
    handle_country_url_request(request)
}

pub(super) fn handle_common_status_routes(
    mut request: tiny_http::Request,
    mode: &str,
) -> Option<tiny_http::Request> {
    let method = request.method().clone();
    let req_url = request.url().to_string();

    if method == Method::Get && (req_url == "/favicon.ico" || req_url == "/favicon.png") {
        let mut resp = Response::from_data(bundled_favicon_png().to_vec());
        if let Ok(h) = Header::from_bytes(&b"Content-Type"[..], &b"image/png"[..]) {
            resp = resp.with_header(h);
        }
        let _ = respond_secure(request, resp);
        return None;
    }

    if method == Method::Get && req_url == "/api/ping" {
        let mut resp = Response::from_string(ping_response_json());
        if let Ok(h) = Header::from_bytes(&b"Content-Type"[..], &b"application/json"[..]) {
            resp = resp.with_header(h);
        }
        let _ = respond_secure(request, resp);
        return None;
    }

    if method == Method::Get && req_url == "/runtime-log" {
        let mut resp = Response::from_string(
            serde_json::json!({
                "ok": true,
                "lines": get_runtime_log_lines()
            })
            .to_string(),
        );
        if let Ok(h) = Header::from_bytes(&b"Content-Type"[..], &b"application/json"[..]) {
            resp = resp.with_header(h);
        }
        let _ = respond_secure(request, resp);
        return None;
    }

    if method == Method::Get && req_url == "/health" {
        let mut resp = Response::from_string(
            serde_json::json!({
                "ok": true,
                "mode": mode
            })
            .to_string(),
        );
        if let Ok(h) = Header::from_bytes(&b"Content-Type"[..], &b"application/json"[..]) {
            resp = resp.with_header(h);
        }
        let _ = respond_secure(request, resp);
        return None;
    }

    if method == Method::Get && req_url.starts_with("/api/stampworld-status") {
        let response = {
            let state = stampworld_job_state()
                .lock()
                .ok()
                .map(|s| s.clone())
                .unwrap_or(StampWorldJobState::Idle);

            match state {
                StampWorldJobState::Idle => BootstrapStampWorldStatusResponse {
                    ok: true,
                    running: false,
                    finished: false,
                    success: None,
                    message: "No StampWorld job has started yet.".to_string(),
                    country: None,
                    db_path: None,
                },
                StampWorldJobState::Running { country, db_path } => {
                    let live_message = tail_current_log(1)
                        .into_iter()
                        .last()
                        .filter(|line| !line.trim().is_empty())
                        .unwrap_or_else(|| {
                            format!("StampWorld pull is running for {}...", country)
                        });
                    BootstrapStampWorldStatusResponse {
                        ok: true,
                        running: true,
                        finished: false,
                        success: None,
                        message: live_message,
                        country: Some(country),
                        db_path: Some(db_path),
                    }
                }
                StampWorldJobState::Finished {
                    success,
                    country,
                    db_path,
                    message,
                } => BootstrapStampWorldStatusResponse {
                    ok: true,
                    running: false,
                    finished: true,
                    success: Some(success),
                    message,
                    country: Some(country),
                    db_path: Some(db_path),
                },
            }
        };

        let mut resp = Response::from_string(
            serde_json::to_string(&response).unwrap_or_else(|_| {
                "{\"ok\":false,\"running\":false,\"finished\":false,\"success\":null,\"message\":\"serialization failed\",\"country\":null,\"db_path\":null}".to_string()
            }),
        );
        if let Ok(h) = Header::from_bytes(&b"Content-Type"[..], &b"application/json"[..]) {
            resp = resp.with_header(h);
        }
        let _ = respond_secure(request, resp);
        return None;
    }

    if method == Method::Get && req_url.starts_with("/api/stampworld-log-tail") {
        let lines = tail_current_log(50); // Get last 50 lines
        let response = StampWorldLogTailResponse { ok: true, lines };
        let mut resp = Response::from_string(
            serde_json::to_string(&response)
                .unwrap_or_else(|_| "{\"ok\":false,\"lines\":[]}".to_string()),
        );
        if let Ok(h) = Header::from_bytes(&b"Content-Type"[..], &b"application/json"[..]) {
            resp = resp.with_header(h);
        }
        let _ = respond_secure(request, resp);
        return None;
    }

    if method == Method::Post && req_url == "/api/stampworld-run" {
        let mut body = String::new();
        if request.as_reader().read_to_string(&mut body).is_err() {
            log_runtime_event(
                "StampWorld API: failed to read request body for /api/stampworld-run",
            );
            let _ = respond_secure(request, Response::empty(StatusCode(400)));
            return None;
        }

        log_runtime_event(&format!(
            "StampWorld API: /api/stampworld-run request body => {}",
            body
        ));

        let parsed: Result<BootstrapStampWorldRunRequest, _> = serde_json::from_str(&body);
        let (response, status_code) = match parsed {
            Ok(req) => {
                log_runtime_event(&format!(
                    "StampWorld API: parsed request country={} start_year={} end_year={} preset={} extra_flags={}",
                    req.country.trim(),
                    req.start_year,
                    req.end_year,
                    req.preset.as_deref().unwrap_or("basic"),
                    req.extra_flags.as_deref().unwrap_or("")
                ));
                match start_bootstrap_stampworld_job(req) {
                    Ok(msg) => (
                        BootstrapStampWorldRunResponse {
                            ok: true,
                            message: msg,
                            started: true,
                        },
                        StatusCode(200),
                    ),
                    Err(error) => (
                        BootstrapStampWorldRunResponse {
                            ok: false,
                            message: error,
                            started: false,
                        },
                        StatusCode(409),
                    ),
                }
            }
            Err(error) => (
                BootstrapStampWorldRunResponse {
                    ok: false,
                    message: format!("invalid request: {}", error),
                    started: false,
                },
                StatusCode(400),
            ),
        };

        log_runtime_event(&format!(
            "StampWorld API: /api/stampworld-run response status={} ok={} started={} message={}",
            status_code.0, response.ok, response.started, response.message
        ));

        let mut resp =
            Response::from_string(serde_json::to_string(&response).unwrap_or_else(|_| {
                "{\"ok\":false,\"message\":\"serialization failed\",\"started\":false}".to_string()
            }))
            .with_status_code(status_code);
        if let Ok(h) = Header::from_bytes(&b"Content-Type"[..], &b"application/json"[..]) {
            resp = resp.with_header(h);
        }
        let _ = respond_secure(request, resp);
        return None;
    }

    Some(request)
}
