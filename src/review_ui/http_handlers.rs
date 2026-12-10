use super::*;

use crate::review_ui::db_query::best_effort_prepare_images_for_pdf;
use crate::review_ui::matcher_service::{
    poll_image_upload_status, save_stamp_field_visibility, save_stamp_native_style,
    upload_left_image_async_aware, upload_right_image_async_aware,
};
use crate::review_ui::pdf_generation::review_pdf_error;
use crate::review_ui::ui_state::{BootstrapHandlersState, ReviewHandlersState};

fn bundled_favicon_png() -> &'static [u8] {
    include_bytes!("../../assets/icons/generated/MainIcon.ico")
}

fn bundled_app_icon() -> &'static [u8] {
    include_bytes!("../../assets/new/app.ico")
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
        if let Err(error) = request.respond(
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
    if let Err(error) = request.respond(response) {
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
            let message = format!(
                "{}: found={}, imported={}, skipped={} (duplicates or year filter). Database: {}",
                picked.file_name.as_deref().unwrap_or(path),
                summary.total_found,
                summary.imported,
                summary.skipped,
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
    if let Err(error) = request.respond(response) {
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
            .unwrap_or_else(|_| include_str!("../../RELEASE_NOTES.md").to_string());
        let safe = content
            .replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;");
        let html = format!(
            r##"<!DOCTYPE html>
<html>
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>Release Notes - Stamp Album Generator</title>
<style>
body {{ font-family: system-ui, -apple-system, BlinkMacSystemFont, 'Segoe UI', Roboto, sans-serif; max-width: 860px; margin: 2rem auto; padding: 0 1.5rem; line-height: 1.6; color: #1e293b; background: #f8fafc; }}
.header-bar {{ display: flex; justify-content: space-between; align-items: center; border-bottom: 2px solid #e2e8f0; padding-bottom: 0.75rem; margin-bottom: 1.5rem; }}
.header-bar h1 {{ margin: 0; color: #1e3a8a; font-size: 20px; }}
.btn-toggle {{ background: #eff6ff; border: 1px solid #bfdbfe; color: #1d4ed8; padding: 5px 12px; border-radius: 4px; font-size: 12px; font-weight: 600; cursor: pointer; text-decoration: none; }}
.btn-toggle:hover {{ background: #dbeafe; }}
.content-box {{ background: #ffffff; border: 1px solid #cbd5e1; padding: 1.75rem; border-radius: 8px; box-shadow: 0 1px 3px rgba(0,0,0,0.05); }}
.content-box h2 {{ font-size: 17px; color: #0f172a; margin-top: 1.5rem; margin-bottom: 0.5rem; border-bottom: 1px solid #e2e8f0; padding-bottom: 0.3rem; }}
.content-box h3 {{ font-size: 15px; color: #1e3a8a; margin-top: 1.25rem; margin-bottom: 0.4rem; }}
.content-box h4 {{ font-size: 13.5px; color: #334155; margin-top: 1rem; margin-bottom: 0.3rem; }}
.content-box h5 {{ font-size: 12px; color: #475467; margin-top: 0.75rem; margin-bottom: 0.2rem; }}
.content-box ul {{ padding-left: 22px; margin: 0.5rem 0; }}
.content-box li {{ margin-bottom: 0.35rem; color: #334155; }}
.content-box code {{ background: #f1f5f9; padding: 2px 6px; border-radius: 4px; font-size: 12px; font-family: monospace; color: #0f172a; }}
.content-box pre {{ background: #f8fafc; border: 1px solid #e2e8f0; padding: 1rem; border-radius: 6px; overflow-x: auto; }}
.content-box hr {{ border: none; border-top: 1px solid #e2e8f0; margin: 1.5rem 0; }}
.content-box a {{ color: #2563eb; text-decoration: underline; }}
#rawBox {{ display: none; background: #ffffff; border: 1px solid #cbd5e1; padding: 1.5rem; border-radius: 8px; white-space: pre-wrap; font-family: monospace; font-size: 12px; line-height: 1.5; color: #334155; }}
</style>
</head>
<body>
<div class="header-bar">
  <h1>Stamp Album Generator Release Notes</h1>
  <div style="display:flex;gap:8px;align-items:center;">
    <button class="btn-toggle" onclick="toggleView()" id="btnToggle">View Raw Markdown</button>
  </div>
</div>
<div id="notesContainer" class="content-box"></div>
<pre id="rawBox">{safe}</pre>
<script>
function formatMarkdownToHtml(raw) {{
    if (!raw) return '';
    var lines = raw.split(/\r?\n/);
    var html = [];
    var inList = false;
    var inCodeBlock = false;

    for (var i = 0; i < lines.length; i++) {{
        var rawLine = lines[i];
        var line = rawLine.trim();

        if (line.startsWith('```')) {{
            if (inList) {{ html.push('</ul>'); inList = false; }}
            if (inCodeBlock) {{
                html.push('</code></pre>');
                inCodeBlock = false;
            }} else {{
                html.push('<pre style="background:#f1f5f9;border:1px solid #cbd5e1;padding:8px 12px;border-radius:6px;overflow-x:auto;"><code style="font-size:11.5px;font-family:monospace;color:#0f172a;">');
                inCodeBlock = true;
            }}
            continue;
        }}

        if (inCodeBlock) {{
            var esc = rawLine.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;');
            html.push(esc + '\n');
            continue;
        }}

        if (!line) {{
            if (inList) {{ html.push('</ul>'); inList = false; }}
            continue;
        }}

        if (/^---+$/.test(line) || /^___+$/.test(line) || /^\*\*\*+$/.test(line)) {{
            if (inList) {{ html.push('</ul>'); inList = false; }}
            html.push('<hr style="border:none;border-top:1px solid #cbd5e1;margin:10px 0;" />');
            continue;
        }}

        var s = line.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;');
        s = s.replace(/`([^`]+)`/g, '<code style="background:#e2e8f0;padding:1px 5px;border-radius:3px;font-size:11px;font-family:monospace;color:#0f172a;">$1</code>');
        s = s.replace(/\*\*([^*]+)\*\*/g, '<strong>$1</strong>');
        s = s.replace(/(^|[^\*])\*([^*]+)\*([^\*]|$)/g, '$1<em>$2</em>$3');
        s = s.replace(/\[([^\]]+)\]\((https?:\/\/[^\s\)]+)\)/g, '<a href="$2" target="_blank" rel="noopener noreferrer" style="color:#2563eb;text-decoration:underline;word-break:break-all;">$1</a>');
        s = s.replace(/(^|[^">])(https?:\/\/[^\s<]+)/g, '$1<a href="$2" target="_blank" rel="noopener noreferrer" style="color:#2563eb;text-decoration:underline;word-break:break-all;">$2</a>');

        if (s.startsWith('#### ')) {{
            if (inList) {{ html.push('</ul>'); inList = false; }}
            html.push('<h5 style="margin:6px 0 2px 0;font-size:12px;font-weight:700;color:#334155;">' + s.substring(5) + '</h5>');
        }} else if (s.startsWith('### ')) {{
            if (inList) {{ html.push('</ul>'); inList = false; }}
            html.push('<h4 style="margin:8px 0 3px 0;font-size:13.5px;font-weight:700;color:#1e293b;">' + s.substring(4) + '</h4>');
        }} else if (s.startsWith('## ')) {{
            if (inList) {{ html.push('</ul>'); inList = false; }}
            html.push('<h3 style="margin:10px 0 4px 0;font-size:15px;font-weight:700;color:#0f172a;">' + s.substring(3) + '</h3>');
        }} else if (s.startsWith('# ')) {{
            if (inList) {{ html.push('</ul>'); inList = false; }}
            html.push('<h2 style="margin:12px 0 5px 0;font-size:17px;font-weight:700;color:#0f172a;">' + s.substring(2) + '</h2>');
        }} else if (s.startsWith('- ') || s.startsWith('* ')) {{
            if (!inList) {{
                html.push('<ul style="margin:4px 0 6px 0;padding-left:18px;list-style-type:disc;">');
                inList = true;
            }}
            html.push('<li style="margin-bottom:3px;color:#334155;line-height:1.4;">' + s.substring(2) + '</li>');
        }} else {{
            if (inList) {{ html.push('</ul>'); inList = false; }}
            html.push('<p style="margin:3px 0 5px 0;color:#334155;line-height:1.45;">' + s + '</p>');
        }}
    }}
    if (inList) {{ html.push('</ul>'); }}
    if (inCodeBlock) {{ html.push('</code></pre>'); }}
    return html.join('');
}}

var rawMarkdown = document.getElementById('rawBox').textContent;
document.getElementById('notesContainer').innerHTML = formatMarkdownToHtml(rawMarkdown);

function toggleView() {{
  var formatted = document.getElementById('notesContainer');
  var raw = document.getElementById('rawBox');
  var btn = document.getElementById('btnToggle');
  if (formatted.style.display === 'none') {{
    formatted.style.display = 'block';
    raw.style.display = 'none';
    btn.textContent = 'View Raw Markdown';
  }} else {{
    formatted.style.display = 'none';
    raw.style.display = 'block';
    btn.textContent = 'View Formatted View';
  }}
}}
</script>
</body>
</html>"##
        );
        let mut response = Response::from_string(html).with_status_code(StatusCode(200));
        if let Ok(header) = Header::from_bytes("Content-Type", "text/html; charset=utf-8") {
            response = response.with_header(header);
        }
        if let Err(error) = request.respond(response) {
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
    if let Err(error) = request.respond(response) {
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
    if let Err(error) = request.respond(response) {
        log_runtime_event(&format!(
            "Failed responding to config staleness request: {error}"
        ));
    }
    None
}

fn get_help_manual_bytes() -> Vec<u8> {
    let local_file = Path::new("StampAlbumGenerator2HelpManual.pdf");
    if local_file.is_file()
        && let Ok(bytes) = std::fs::read(local_file)
    {
        return bytes;
    }
    if let Ok(exe_path) = std::env::current_exe()
        && let Some(parent) = exe_path.parent()
    {
        let exe_help = parent.join("StampAlbumGenerator2HelpManual.pdf");
        if exe_help.is_file()
            && let Ok(bytes) = std::fs::read(exe_help)
        {
            return bytes;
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
        if let Err(error) = request.respond(response) {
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
        if let Err(error) = request.respond(response) {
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
        let _ = request.respond(resp);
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
    if let Err(error) = request.respond(response) {
        log_runtime_event(&format!("StampWorld country URL response failed: {error}"));
    }
    None
}

pub(super) fn serve_bootstrap_requests(server: &Server, html: &str) -> BootstrapHandlersState {
    let mut selected: Option<(String, String)> = None;
    let mut logout_requested = false;
    let reload_requested = false;

    for request in server.incoming_requests() {
        let Some(request) = protect_local_request(request, server) else {
            continue;
        };
        let Some(request) = handle_stampworld_import_request(request, None) else {
            continue;
        };
        let Some(request) = handle_site_account_request(request) else {
            continue;
        };
        let Some(request) = handle_update_request(request) else {
            continue;
        };
        let Some(request) = handle_config_staleness_request(request) else {
            continue;
        };
        let Some(request) = handle_help_manual_request(request) else {
            continue;
        };
        let Some(request) = handle_app_icon_request(request) else {
            continue;
        };
        let Some(request) = external_album_api::handle(request) else {
            continue;
        };
        let Some(mut request) = handle_country_url_request(request) else {
            continue;
        };
        let method = request.method().clone();
        let req_url = request.url().to_string();

        if method == Method::Get && (req_url == "/favicon.ico" || req_url == "/favicon.png") {
            let mut resp = Response::from_data(bundled_favicon_png().to_vec());
            if let Ok(h) = Header::from_bytes(&b"Content-Type"[..], &b"image/png"[..]) {
                resp = resp.with_header(h);
            }
            let _ = request.respond(resp);
            continue;
        }

        if method == Method::Get && req_url == "/api/ping" {
            let mut resp = Response::from_string(ping_response_json());
            if let Ok(h) = Header::from_bytes(&b"Content-Type"[..], &b"application/json"[..]) {
                resp = resp.with_header(h);
            }
            let _ = request.respond(resp);
            continue;
        }

        if method == Method::Get && req_url == "/" {
            let mut resp = Response::from_string(html.to_string());
            if let Ok(h) =
                Header::from_bytes(&b"Content-Type"[..], &b"text/html; charset=utf-8"[..])
            {
                resp = resp.with_header(h);
            }
            if let Ok(h) = Header::from_bytes(
                &b"Cache-Control"[..],
                &b"no-store, no-cache, must-revalidate, max-age=0"[..],
            ) {
                resp = resp.with_header(h);
            }
            if let Ok(h) = Header::from_bytes(&b"Pragma"[..], &b"no-cache"[..]) {
                resp = resp.with_header(h);
            }
            if let Ok(h) = Header::from_bytes(&b"Expires"[..], &b"0"[..]) {
                resp = resp.with_header(h);
            }
            let _ = request.respond(resp);
            continue;
        }

        if method == Method::Get && req_url == "/bootstrap-state" {
            let state = BootstrapStateResponse {
                countries: scan_bootstrap_countries(),
                albums_root: current_bootstrap_albums_root(),
            };
            let mut resp = Response::from_string(
                serde_json::to_string(&state).unwrap_or_else(|_| "{\"countries\":[]}".to_string()),
            );
            if let Ok(h) = Header::from_bytes(&b"Content-Type"[..], &b"application/json"[..]) {
                resp = resp.with_header(h);
            }
            let _ = request.respond(resp);
            continue;
        }

        if method == Method::Post
            && (req_url == "/api/create-country" || req_url == "/create-country")
        {
            let mut body = String::new();
            if request.as_reader().read_to_string(&mut body).is_err() {
                let _ = request.respond(Response::empty(StatusCode(400)));
                continue;
            }

            let parsed: Result<BootstrapCreateCountryRequest, _> = serde_json::from_str(&body);
            let response = match parsed {
                Ok(req) => match create_bootstrap_country_or_theme(&req) {
                    Ok(resp) => resp,
                    Err(error) => BootstrapCreateCountryResponse {
                        ok: false,
                        message: error,
                        country: None,
                        db_path: None,
                    },
                },
                Err(error) => BootstrapCreateCountryResponse {
                    ok: false,
                    message: format!("invalid request: {}", error),
                    country: None,
                    db_path: None,
                },
            };

            let mut resp = Response::from_string(
                serde_json::to_string(&response).unwrap_or_else(|_| {
                    "{\"ok\":false,\"message\":\"serialization failed\",\"country\":null,\"db_path\":null}".to_string()
                }),
            );
            if let Ok(h) = Header::from_bytes(&b"Content-Type"[..], &b"application/json"[..]) {
                resp = resp.with_header(h);
            }
            let _ = request.respond(resp);
            continue;
        }

        if method == Method::Post && req_url == "/bootstrap-set-albums-root" {
            let mut body = String::new();
            if request.as_reader().read_to_string(&mut body).is_err() {
                let _ = request.respond(Response::empty(StatusCode(400)));
                continue;
            }

            let parsed: Result<BootstrapSetAlbumsRootRequest, _> = serde_json::from_str(&body);
            let response = match parsed {
                Ok(req) => match set_bootstrap_albums_root_override(&req.path) {
                    Ok(albums_root) => {
                        let countries_count = scan_bootstrap_countries().len();
                        BootstrapSetAlbumsRootResponse {
                            ok: true,
                            message: if req.path.trim().is_empty() {
                                "Albums root override cleared; using auto-detection".to_string()
                            } else {
                                "Albums root updated".to_string()
                            },
                            albums_root,
                            countries_count,
                        }
                    }
                    Err(error) => BootstrapSetAlbumsRootResponse {
                        ok: false,
                        message: error,
                        albums_root: current_bootstrap_albums_root(),
                        countries_count: scan_bootstrap_countries().len(),
                    },
                },
                Err(error) => BootstrapSetAlbumsRootResponse {
                    ok: false,
                    message: format!("invalid request: {}", error),
                    albums_root: current_bootstrap_albums_root(),
                    countries_count: scan_bootstrap_countries().len(),
                },
            };

            let mut resp = Response::from_string(
                serde_json::to_string(&response).unwrap_or_else(|_| {
                    "{\"ok\":false,\"message\":\"serialization failed\",\"albums_root\":null,\"countries_count\":0}".to_string()
                }),
            );
            if let Ok(h) = Header::from_bytes(&b"Content-Type"[..], &b"application/json"[..]) {
                resp = resp.with_header(h);
            }
            let _ = request.respond(resp);
            continue;
        }

        if method == Method::Post && req_url == "/bootstrap-pick-albums-root" {
            log_runtime_event("Opening Albums Root folder picker...");
            std::thread::spawn(move || {
                let response = match pick_bootstrap_albums_root_via_dialog() {
                    Ok(Some(path)) => match set_bootstrap_albums_root_override(&path) {
                        Ok(albums_root) => BootstrapPickAlbumsRootResponse {
                            ok: true,
                            picked: true,
                            message: "Albums root selected".to_string(),
                            albums_root,
                            countries_count: scan_bootstrap_countries().len(),
                        },
                        Err(error) => BootstrapPickAlbumsRootResponse {
                            ok: false,
                            picked: true,
                            message: error,
                            albums_root: current_bootstrap_albums_root(),
                            countries_count: scan_bootstrap_countries().len(),
                        },
                    },
                    Ok(None) => BootstrapPickAlbumsRootResponse {
                        ok: true,
                        picked: false,
                        message: "Folder selection canceled".to_string(),
                        albums_root: current_bootstrap_albums_root(),
                        countries_count: scan_bootstrap_countries().len(),
                    },
                    Err(error) => BootstrapPickAlbumsRootResponse {
                        ok: false,
                        picked: false,
                        message: error,
                        albums_root: current_bootstrap_albums_root(),
                        countries_count: scan_bootstrap_countries().len(),
                    },
                };
                log_runtime_event(&format!("Albums Root picker: {}", response.message));
                let mut resp = Response::from_string(
                    serde_json::to_string(&response).unwrap_or_else(|_| {
                        "{\"ok\":false,\"picked\":false,\"message\":\"serialization failed\",\"albums_root\":null,\"countries_count\":0}".to_string()
                    }),
                );
                if let Ok(h) = Header::from_bytes(&b"Content-Type"[..], &b"application/json"[..]) {
                    resp = resp.with_header(h);
                }
                let _ = request.respond(resp);
            });
            continue;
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
            let _ = request.respond(resp);
            continue;
        }

        if method == Method::Get && req_url == "/health" {
            let mut resp = Response::from_string(
                serde_json::json!({
                    "ok": true,
                    "mode": "bootstrap"
                })
                .to_string(),
            );
            if let Ok(h) = Header::from_bytes(&b"Content-Type"[..], &b"application/json"[..]) {
                resp = resp.with_header(h);
            }
            let _ = request.respond(resp);
            continue;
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
            let _ = request.respond(resp);
            continue;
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
            let _ = request.respond(resp);
            continue;
        }

        if method == Method::Post && req_url == "/api/stampworld-run" {
            let mut body = String::new();
            if request.as_reader().read_to_string(&mut body).is_err() {
                log_runtime_event(
                    "StampWorld API: failed to read request body for /api/stampworld-run",
                );
                let _ = request.respond(Response::empty(StatusCode(400)));
                continue;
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
                    "{\"ok\":false,\"message\":\"serialization failed\",\"started\":false}"
                        .to_string()
                }))
                .with_status_code(status_code);
            if let Ok(h) = Header::from_bytes(&b"Content-Type"[..], &b"application/json"[..]) {
                resp = resp.with_header(h);
            }
            let _ = request.respond(resp);
            continue;
        }

        if method == Method::Get && req_url == "/api/albumeasy-status" {
            let cfg = crate::config::load_config("config.toml");
            let pdf_renderer = cfg.effective_pdf_renderer().as_str().to_string();
            let cli_path = cfg.effective_albumeasy_cli_path().map(str::to_owned);
            let path_exists = cli_path
                .as_deref()
                .map(|p| Path::new(p).exists())
                .unwrap_or(false);
            let configured = cli_path
                .as_deref()
                .map(|p| !p.trim().is_empty())
                .unwrap_or(false);

            let message = if cfg.uses_native_pdf() {
                "Using built-in Native PDF renderer (AlbumEasy CLI is not required).".to_string()
            } else if configured && path_exists {
                "AlbumEasy CLI is configured and path exists.".to_string()
            } else if configured {
                "AlbumEasy CLI path is set but file was not found.".to_string()
            } else {
                "AlbumEasy CLI is not configured.".to_string()
            };

            let response = BootstrapAlbumEasyStatusResponse {
                ok: true,
                configured,
                cli_path,
                path_exists,
                message,
                download_url: "https://www.thestampweb.com/albumeasy/download".to_string(),
                pdf_renderer,
            };

            let mut resp = Response::from_string(
                serde_json::to_string(&response).unwrap_or_else(|_| {
                    "{\"ok\":false,\"configured\":false,\"cli_path\":null,\"path_exists\":false,\"message\":\"serialization failed\",\"download_url\":\"https://www.thestampweb.com/albumeasy/download\"}".to_string()
                }),
            );
            if let Ok(h) = Header::from_bytes(&b"Content-Type"[..], &b"application/json"[..]) {
                resp = resp.with_header(h);
            }
            let _ = request.respond(resp);
            continue;
        }

        if method == Method::Post && req_url == "/api/albumeasy-set-path" {
            let mut body = String::new();
            if request.as_reader().read_to_string(&mut body).is_err() {
                let _ = request.respond(Response::empty(StatusCode(400)));
                continue;
            }

            let parsed: Result<BootstrapAlbumEasySetPathRequest, _> = serde_json::from_str(&body);
            let response = match parsed {
                Ok(req) => match save_runtime_albumeasy_cli_path(&req.cli_path) {
                    Ok(_) => BootstrapAlbumEasySetPathResponse {
                        ok: true,
                        message: "Saved runtime.albumeasy_cli_path in config.toml".to_string(),
                    },
                    Err(error) => BootstrapAlbumEasySetPathResponse {
                        ok: false,
                        message: error,
                    },
                },
                Err(error) => BootstrapAlbumEasySetPathResponse {
                    ok: false,
                    message: format!("invalid request: {}", error),
                },
            };

            let mut resp =
                Response::from_string(serde_json::to_string(&response).unwrap_or_else(|_| {
                    "{\"ok\":false,\"message\":\"serialization failed\"}".to_string()
                }));
            if let Ok(h) = Header::from_bytes(&b"Content-Type"[..], &b"application/json"[..]) {
                resp = resp.with_header(h);
            }
            let _ = request.respond(resp);
            continue;
        }

        if method == Method::Post && req_url == "/api/albumeasy-pick-path" {
            let mut body = String::new();
            if request.as_reader().read_to_string(&mut body).is_err() {
                let _ = request.respond(Response::empty(StatusCode(400)));
                continue;
            }

            let parsed: Result<BootstrapAlbumEasyPickPathRequest, _> = serde_json::from_str(&body);
            match parsed {
                Ok(req) => {
                    log_runtime_event("Opening AlbumEasy executable picker...");
                    std::thread::spawn(move || {
                        let response =
                            match pick_albumeasy_cli_path_via_dialog(req.current_path.as_deref()) {
                                Ok(Some(path)) => match save_runtime_albumeasy_cli_path(&path) {
                                    Ok(_) => BootstrapAlbumEasyPickPathResponse {
                                        ok: true,
                                        picked: true,
                                        message: "AlbumEasy path selected and saved to config.toml"
                                            .to_string(),
                                        cli_path: Some(path),
                                    },
                                    Err(error) => BootstrapAlbumEasyPickPathResponse {
                                        ok: false,
                                        picked: true,
                                        message: error,
                                        cli_path: Some(path),
                                    },
                                },
                                Ok(None) => BootstrapAlbumEasyPickPathResponse {
                                    ok: true,
                                    picked: false,
                                    message: "Cancelled".to_string(),
                                    cli_path: None,
                                },
                                Err(error) => BootstrapAlbumEasyPickPathResponse {
                                    ok: false,
                                    picked: false,
                                    message: error,
                                    cli_path: None,
                                },
                            };
                        log_runtime_event(&format!("AlbumEasy picker: {}", response.message));
                        let mut resp = Response::from_string(
                            serde_json::to_string(&response).unwrap_or_else(|_| {
                                "{\"ok\":false,\"picked\":false,\"message\":\"serialization failed\",\"cli_path\":null}".to_string()
                            }),
                        );
                        if let Ok(h) =
                            Header::from_bytes(&b"Content-Type"[..], &b"application/json"[..])
                        {
                            resp = resp.with_header(h);
                        }
                        let _ = request.respond(resp);
                    });
                }
                Err(error) => {
                    let response = BootstrapAlbumEasyPickPathResponse {
                        ok: false,
                        picked: false,
                        message: format!("invalid request: {}", error),
                        cli_path: None,
                    };
                    let mut resp = Response::from_string(
                        serde_json::to_string(&response).unwrap_or_else(|_| {
                            "{\"ok\":false,\"picked\":false,\"message\":\"serialization failed\",\"cli_path\":null}".to_string()
                        }),
                    );
                    if let Ok(h) =
                        Header::from_bytes(&b"Content-Type"[..], &b"application/json"[..])
                    {
                        resp = resp.with_header(h);
                    }
                    let _ = request.respond(resp);
                }
            }
            continue;
        }

        if method == Method::Get && req_url == "/api/config-editor" {
            let resp_json = match build_config_editor_data(
                "config.toml",
                "config_template.toml",
                "StampAlbumGenerator2HelpManual.pdf",
            ) {
                Ok(sections) => serde_json::to_string(&ConfigEditorDataResponse {
                    ok: true,
                    message: "Config editor data loaded".to_string(),
                    sections,
                    album_name: String::new(),
                    has_album_override: false,
                })
                .unwrap_or_else(|_| {
                    "{\"ok\":false,\"message\":\"serialization failed\",\"sections\":[],\"album_name\":\"\",\"has_album_override\":false}".to_string()
                }),
                Err(error) => serde_json::to_string(&ConfigEditorDataResponse {
                    ok: false,
                    message: format!("Failed to load config editor data: {}", error),
                    sections: Vec::new(),
                    album_name: String::new(),
                    has_album_override: false,
                })
                .unwrap_or_else(|_| {
                    "{\"ok\":false,\"message\":\"failed to load config editor data\",\"sections\":[],\"album_name\":\"\",\"has_album_override\":false}".to_string()
                }),
            };

            let mut resp = Response::from_string(resp_json);
            if let Ok(h) = Header::from_bytes(&b"Content-Type"[..], &b"application/json"[..]) {
                resp = resp.with_header(h);
            }
            let _ = request.respond(resp);
            continue;
        }

        if method == Method::Post && req_url == "/api/config-editor-save" {
            let mut body = String::new();
            if request.as_reader().read_to_string(&mut body).is_err() {
                let _ = request.respond(Response::empty(StatusCode(400)));
                continue;
            }

            let parsed: Result<SaveConfigEditorRequest, _> = serde_json::from_str(&body);
            let response = match parsed {
                Ok(req) => match save_full_config_values(
                    "config.toml",
                    "config_template.toml",
                    "StampAlbumGenerator2HelpManual.pdf",
                    &req.values,
                ) {
                    Ok(_) => SaveConfigEditorResponse {
                        ok: true,
                        message:
                            "config.toml updated. New startup actions will use the saved values immediately."
                                .to_string(),
                        reload_required: false,
                    },
                    Err(error) => SaveConfigEditorResponse {
                        ok: false,
                        message: format!("Failed to save config.toml: {}", error),
                        reload_required: false,
                    },
                },
                Err(error) => SaveConfigEditorResponse {
                    ok: false,
                    message: format!("invalid request: {}", error),
                    reload_required: false,
                },
            };

            let mut resp =
                Response::from_string(serde_json::to_string(&response).unwrap_or_else(|_| {
                    "{\"ok\":false,\"message\":\"serialization failed\",\"reload_required\":false}"
                        .to_string()
                }));
            if let Ok(h) = Header::from_bytes(&b"Content-Type"[..], &b"application/json"[..]) {
                resp = resp.with_header(h);
            }
            let _ = request.respond(resp);
            if reload_requested {
                break;
            }
            continue;
        }

        if method == Method::Post && req_url == "/start-review" {
            let mut body = String::new();
            if request.as_reader().read_to_string(&mut body).is_err() {
                let _ = request.respond(Response::empty(StatusCode(400)));
                continue;
            }

            let parsed: Result<BootstrapStartRequest, _> = serde_json::from_str(&body);
            let response = match parsed {
                Ok(req) => {
                    let countries = scan_bootstrap_countries();
                    let found = countries
                        .into_iter()
                        .find(|c| c.country.eq_ignore_ascii_case(req.country.trim()));
                    match found {
                        Some(c) => {
                            log_runtime_event(&format!(
                                "Review UI: country selected '{}'; preparing compare view from {}",
                                c.country, c.db_path
                            ));
                            selected = Some((c.db_path.clone(), c.country.clone()));
                            BootstrapStartResponse {
                                ok: true,
                                message: format!(
                                    "Selected {}. Preparing Review UI now...",
                                    c.country
                                ),
                                country: Some(c.country),
                                db_path: Some(c.db_path),
                            }
                        }
                        None => BootstrapStartResponse {
                            ok: false,
                            message: "Selected country not found or missing DB".to_string(),
                            country: None,
                            db_path: None,
                        },
                    }
                }
                Err(e) => BootstrapStartResponse {
                    ok: false,
                    message: format!("invalid request: {}", e),
                    country: None,
                    db_path: None,
                },
            };

            let mut resp = Response::from_string(
                serde_json::to_string(&response).unwrap_or_else(|_| {
                    "{\"ok\":false,\"message\":\"serialization failed\",\"country\":null,\"db_path\":null}"
                        .to_string()
                }),
            );
            if let Ok(h) = Header::from_bytes(&b"Content-Type"[..], &b"application/json"[..]) {
                resp = resp.with_header(h);
            }
            let _ = request.respond(resp);

            if selected.is_some() {
                break;
            }
            continue;
        }

        if method == Method::Post && req_url == "/logout" {
            let response = serde_json::json!({
                "ok": true,
                "message": "Review UI startup closed"
            });
            let mut resp = Response::from_string(response.to_string());
            if let Ok(h) = Header::from_bytes(&b"Content-Type"[..], &b"application/json"[..]) {
                resp = resp.with_header(h);
            }
            let _ = request.respond(resp);
            logout_requested = true;
            break;
        }

        if method == Method::Post && req_url == "/api/generate-pdf-now" {
            let mut body = String::new();
            if request.as_reader().read_to_string(&mut body).is_err() {
                let _ = request.respond(Response::empty(StatusCode(400)));
                continue;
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
                })
                .unwrap_or_else(|_| {
                    "{\"ok\":false,\"message\":\"PDF generation already in progress\",\"generated_output_path\":null,\"generated_pdf_path\":null}"
                        .to_string()
                });

                let mut resp = Response::from_string(resp_json).with_status_code(StatusCode(409));
                if let Ok(h) = Header::from_bytes(&b"Content-Type"[..], &b"application/json"[..]) {
                    resp = resp.with_header(h);
                }
                let _ = request.respond(resp);
                continue;
            };

            let parsed: Result<BootstrapGeneratePdfRequest, _> = serde_json::from_str(&body);
            let resp_json = match parsed {
                Ok(req) => {
                    let countries = scan_bootstrap_countries();
                    let found = countries
                        .into_iter()
                        .find(|c| c.country.eq_ignore_ascii_case(req.country.trim()));
                    match found {
                        Some(c) => {
                            match crate::db_utils::init_db(&c.db_path) {
                                Ok(conn) => {
                                    let log_start = runtime_log_seq();
                                    log_runtime_event(&format!(
                                        "[PDF] Starting generation for '{}' (years: {:?}..={:?})",
                                        c.country, req.start_year, req.end_year
                                    ));
                                    let (real_image_rows, local_real_files) =
                                        tokio::task::block_in_place(|| {
                                            tokio::runtime::Handle::current().block_on(
                                                best_effort_prepare_images_for_pdf(
                                                    &conn, &c.country,
                                                ),
                                            )
                                        });
                                    // Normalize images (strip ICC / rewrite) before PDF generation
                                    let _ = crate::image_downloader::normalize_album_images_for_pdf(&c.country);
                                    let album_dir = album_dir_for_ui(&c.db_path, &c.country);
                                    let artifacts = tokio::task::block_in_place(|| {
                                        tokio::runtime::Handle::current().block_on(
                                            crate::config::with_album_config_override_async(
                                                &album_dir,
                                                || {
                                                    crate::album_globals::generate_album_output_conn_with_pdf_override(
                                                        &conn,
                                                        &c.country,
                                                        None::<fn(usize)>,
                                                        req.start_year,
                                                        req.end_year,
                                                        Some(true),
                                                    )
                                                },
                                            ),
                                        )
                                    });
                                    if let Some(pdf_path) = artifacts.generated_pdf_path.as_ref() {
                                        log_runtime_event(&format!(
                                            "[PDF] Opening generated PDF: {}",
                                            pdf_path.display()
                                        ));
                                        let _ = open_local_path(pdf_path);
                                    }

                                    let gen_msg = if artifacts.generated_pdf_path.is_none() {
                                        if let Some(reason) = artifacts.pdf_failure_reason.as_deref() {
                                            format!(
                                                "Generated album text for {}, but no PDF was produced. Reason: {}",
                                                c.country, reason
                                            )
                                        } else {
                                            format!(
                                                "Generated album text for {}, but no PDF was produced.",
                                                c.country
                                            )
                                        }
                                    } else if real_image_rows > 0 && local_real_files == 0 {
                                        format!(
                                            "Generated album output and PDF for {}. Warning: no local real stamp images were found, so placeholders may dominate output.",
                                            c.country
                                        )
                                    } else {
                                        format!("Generated album output and PDF for {}", c.country)
                                    };
                                    serde_json::to_string(&BootstrapGeneratePdfResponse {
                                        ok: true,
                                        message: gen_msg,
                                        generated_output_path: Some(artifacts.output_txt_path.display().to_string()),
                                        generated_pdf_path: artifacts
                                            .generated_pdf_path
                                            .as_ref()
                                            .map(|p| p.display().to_string()),
                                        action_log: get_runtime_log_since(log_start),
                                    })
                                    .unwrap_or_else(|_| {
                                        "{\"ok\":false,\"message\":\"serialization failed\",\"generated_output_path\":null,\"generated_pdf_path\":null}"
                                            .to_string()
                                    })
                                }
                                Err(e) => serde_json::to_string(&BootstrapGeneratePdfResponse {
                                    ok: false,
                                    message: format!("failed to open DB {}: {}", c.db_path, e),
                                    generated_output_path: None,
                                    generated_pdf_path: None,
                                    action_log: Vec::new(),
                                })
                                .unwrap_or_else(|_| {
                                    "{\"ok\":false,\"message\":\"failed to open DB\",\"generated_output_path\":null,\"generated_pdf_path\":null}"
                                        .to_string()
                                }),
                            }
                        }
                        None => serde_json::to_string(&BootstrapGeneratePdfResponse {
                            ok: false,
                            message: "Selected country not found or missing DB".to_string(),
                            generated_output_path: None,
                            generated_pdf_path: None,
                            action_log: Vec::new(),
                        })
                        .unwrap_or_else(|_| {
                            "{\"ok\":false,\"message\":\"selected country not found\",\"generated_output_path\":null,\"generated_pdf_path\":null}"
                                .to_string()
                        }),
                    }
                }
                Err(e) => serde_json::to_string(&BootstrapGeneratePdfResponse {
                    ok: false,
                    message: format!("invalid request: {}", e),
                    generated_output_path: None,
                    generated_pdf_path: None,
                    action_log: Vec::new(),
                })
                .unwrap_or_else(|_| {
                    "{\"ok\":false,\"message\":\"invalid request\",\"generated_output_path\":null,\"generated_pdf_path\":null}"
                        .to_string()
                }),
            };

            let mut resp = Response::from_string(resp_json);
            if let Ok(h) = Header::from_bytes(&b"Content-Type"[..], &b"application/json"[..]) {
                resp = resp.with_header(h);
            }
            let _ = request.respond(resp);
            continue;
        }

        if method == Method::Post && req_url == "/api/colnect-import" {
            let mut body = String::new();
            if request.as_reader().read_to_string(&mut body).is_err() {
                let _ = request.respond(Response::empty(StatusCode(400)));
                continue;
            }

            let parsed: Result<ColnectImportRequest, _> = serde_json::from_str(&body);
            let resp_json = match parsed {
                Ok(req) => {
                    let requested_country = req.country.as_deref().unwrap_or("").trim();
                    if requested_country.is_empty() {
                        serde_json::to_string(&ColnectImportResponse {
                            ok: false,
                            message: "Select a country first, then use Import Colnect - user defined files.".to_string(),
                            files_processed: 0,
                            stamps_imported: 0,
                            stamps_skipped: 0,
                            errors: vec!["No country selected for bootstrap Colnect - user defined files import".to_string()],
                        })
                        .unwrap_or_else(|_| {
                            "{\"ok\":false,\"message\":\"serialization failed\",\"files_processed\":0,\"stamps_imported\":0,\"stamps_skipped\":0,\"errors\":[]}"
                                .to_string()
                        })
                    } else {
                        let found = scan_bootstrap_countries()
                            .into_iter()
                            .find(|c| c.country.eq_ignore_ascii_case(requested_country));
                        match found {
                            Some(c) => match crate::db_utils::init_db(&c.db_path) {
                                Ok(conn) => serde_json::to_string(&colnect_import_data(
                                    &conn,
                                    req,
                                    &c.db_path,
                                    &c.country,
                                ))
                                .unwrap_or_else(|_| {
                                    "{\"ok\":false,\"message\":\"serialization failed\",\"files_processed\":0,\"stamps_imported\":0,\"stamps_skipped\":0,\"errors\":[]}"
                                        .to_string()
                                }),
                                Err(e) => serde_json::to_string(&ColnectImportResponse {
                                    ok: false,
                                    message: format!("failed to open DB {}: {}", c.db_path, e),
                                    files_processed: 0,
                                    stamps_imported: 0,
                                    stamps_skipped: 0,
                                    errors: vec![format!("failed to open DB {}: {}", c.db_path, e)],
                                })
                                .unwrap_or_else(|_| {
                                    "{\"ok\":false,\"message\":\"failed to open DB\",\"files_processed\":0,\"stamps_imported\":0,\"stamps_skipped\":0,\"errors\":[]}"
                                        .to_string()
                                }),
                            },
                            None => serde_json::to_string(&ColnectImportResponse {
                                ok: false,
                                message: format!("Selected country '{}' not found.", requested_country),
                                files_processed: 0,
                                stamps_imported: 0,
                                stamps_skipped: 0,
                                errors: vec![format!("Selected country '{}' not found.", requested_country)],
                            })
                            .unwrap_or_else(|_| {
                                "{\"ok\":false,\"message\":\"selected country not found\",\"files_processed\":0,\"stamps_imported\":0,\"stamps_skipped\":0,\"errors\":[]}"
                                    .to_string()
                            }),
                        }
                    }
                }
                Err(e) => serde_json::to_string(&ColnectImportResponse {
                    ok: false,
                    message: format!("invalid request: {}", e),
                    files_processed: 0,
                    stamps_imported: 0,
                    stamps_skipped: 0,
                    errors: vec![format!("invalid request: {}", e)],
                })
                .unwrap_or_else(|_| {
                    "{\"ok\":false,\"message\":\"invalid request\",\"files_processed\":0,\"stamps_imported\":0,\"stamps_skipped\":0,\"errors\":[]}"
                        .to_string()
                }),
            };

            let mut resp = Response::from_string(resp_json);
            if let Ok(h) = Header::from_bytes(&b"Content-Type"[..], &b"application/json"[..]) {
                resp = resp.with_header(h);
            }
            let _ = request.respond(resp);
            continue;
        }

        if method == Method::Post && req_url == "/api/bootstrap-pick-stampworld-file" {
            let mut body = String::new();
            let _ = request.as_reader().read_to_string(&mut body);
            match serde_json::from_str::<BootstrapPickColnectFileRequest>(&body) {
                Ok(req) => {
                    log_runtime_event(&format!(
                        "Opening StampWorld file picker for {}...",
                        req.country
                    ));
                    std::thread::spawn(move || {
                        let result = pick_and_copy_stampworld_file_via_dialog(&req.country);
                        log_runtime_event(&format!("StampWorld picker: {}", result.message));
                        let resp_json = serde_json::to_string(&result).unwrap_or_else(|_| {
                            "{\"ok\":false,\"picked\":false,\"message\":\"serialization error\"}"
                                .to_string()
                        });
                        let mut resp = Response::from_string(resp_json);
                        if let Ok(h) =
                            Header::from_bytes(&b"Content-Type"[..], &b"application/json"[..])
                        {
                            resp = resp.with_header(h);
                        }
                        let _ = request.respond(resp);
                    });
                }
                Err(e) => {
                    let resp_json = serde_json::json!({
                        "ok": false,
                        "picked": false,
                        "message": format!("invalid request: {}", e)
                    })
                    .to_string();
                    let mut resp = Response::from_string(resp_json);
                    if let Ok(h) =
                        Header::from_bytes(&b"Content-Type"[..], &b"application/json"[..])
                    {
                        resp = resp.with_header(h);
                    }
                    let _ = request.respond(resp);
                }
            }
            continue;
        }

        if method == Method::Post && req_url == "/api/bootstrap-pick-colnect-file" {
            let mut body = String::new();
            let _ = request.as_reader().read_to_string(&mut body);
            match serde_json::from_str::<BootstrapPickColnectFileRequest>(&body) {
                Ok(req) => {
                    log_runtime_event(&format!(
                        "Opening Colnect CSV file picker for {}...",
                        req.country
                    ));
                    std::thread::spawn(move || {
                        let result = pick_and_copy_colnect_file_via_dialog(&req.country);
                        log_runtime_event(&format!("Colnect CSV picker: {}", result.message));
                        let resp_json = serde_json::to_string(&result).unwrap_or_else(|_| {
                            "{\"ok\":false,\"picked\":false,\"message\":\"serialization error\"}"
                                .to_string()
                        });
                        let mut resp = Response::from_string(resp_json);
                        if let Ok(h) =
                            Header::from_bytes(&b"Content-Type"[..], &b"application/json"[..])
                        {
                            resp = resp.with_header(h);
                        }
                        let _ = request.respond(resp);
                    });
                }
                Err(e) => {
                    let resp_json = serde_json::json!({
                        "ok": false,
                        "picked": false,
                        "message": format!("invalid request: {}", e)
                    })
                    .to_string();
                    let mut resp = Response::from_string(resp_json);
                    if let Ok(h) =
                        Header::from_bytes(&b"Content-Type"[..], &b"application/json"[..])
                    {
                        resp = resp.with_header(h);
                    }
                    let _ = request.respond(resp);
                }
            }
            continue;
        }

        let _ = request.respond(Response::empty(StatusCode(404)));
    }

    BootstrapHandlersState {
        selected,
        logout_requested,
        reload_requested,
    }
}

// In http_handlers.rs:
pub(super) struct ReviewHandlersStateRequests {
    pub(super) conn: Connection,
    pub(super) db_path: String,
    pub(super) album_name: String,
    pub(super) html: String,
    pub(super) right_map: HashMap<String, RightCandidate>,
    pub(super) default_catalog_code: String,
    pub(super) default_sort_mode: String,
    pub(super) odd_row_color: String,
    pub(super) even_row_color: String,
    pub(super) first_column_color: String,
    pub(super) second_column_color: String,
    pub(super) series_default_checked: bool,
    pub(super) description_default_checked: bool,
    pub(super) watermark_default_checked: bool,
    pub(super) design_default_checked: bool,
    pub(super) engraving_default_checked: bool,
    pub(super) perforation_default_checked: bool,
    pub(super) context_default_checked: bool,
    pub(super) colnect_links_default_checked: bool,
    pub(super) colnect_image_url_default_checked: bool,
    pub(super) colnect_metadata_default_checked: bool,
    pub(super) replace_sg_number_default_checked: bool,
    pub(super) right_unmatched_only_default_checked: bool,
    pub(super) show_imageless_left_rows_default: bool,
    pub(super) albumeasy_auto_generate_pdf_default: bool,
    pub(super) albumeasy_cli_configured: bool,
    pub(super) pdf_renderer: String,
    pub(super) catalog_family_options: Vec<String>,
}
// struct ReviewHandlersStateRequests {
//     // server: Server,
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
fn find_latest_album_txt_for_conversion(album_dir: &Path, album_name: &str) -> Option<PathBuf> {
    let primary_names = [
        format!("{album_name}.txt").to_ascii_lowercase(),
        format!("{}.txt", album_name.replace(' ', "_")).to_ascii_lowercase(),
    ];
    if let Ok(entries) = std::fs::read_dir(album_dir) {
        let mut txt_files: Vec<(std::time::SystemTime, bool, PathBuf)> = entries
            .filter_map(|e| e.ok())
            .map(|e| e.path())
            .filter(|p| {
                p.is_file()
                    && p.extension()
                        .and_then(|ext| ext.to_str())
                        .is_some_and(|ext| ext.eq_ignore_ascii_case("txt"))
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
    ]
    .into_iter()
    .find(|p| p.is_file())
}

pub(super) fn serve_review_requests(
    server: &Server,
    mut input: ReviewHandlersStateRequests,
) -> ReviewHandlersState {
    let reload_requested = false;
    let mut return_to_start_requested = false;

    for request in server.incoming_requests() {
        let Some(request) = protect_local_request(request, server) else {
            continue;
        };
        let Some(request) = handle_stampworld_import_request(
            request,
            Some((&input.conn, &input.album_name, &input.db_path)),
        ) else {
            continue;
        };
        let Some(request) = handle_site_account_request(request) else {
            continue;
        };
        let Some(request) = handle_update_request(request) else {
            continue;
        };
        let Some(request) = handle_config_staleness_request(request) else {
            continue;
        };
        let Some(request) = handle_help_manual_request(request) else {
            continue;
        };
        let Some(request) = handle_app_icon_request(request) else {
            continue;
        };
        let Some(request) = handle_country_url_request(request) else {
            continue;
        };
        let Some(mut request) = text_blocks_api::handle_text_blocks_request(
            request,
            &input.conn,
            &input.album_name,
            &input.db_path,
        ) else {
            continue;
        };
        let method = request.method().clone();
        let req_url = request.url().to_string();

        if method == Method::Get && (req_url == "/favicon.ico" || req_url == "/favicon.png") {
            let mut resp = Response::from_data(bundled_favicon_png().to_vec());
            if let Ok(h) = Header::from_bytes(&b"Content-Type"[..], &b"image/png"[..]) {
                resp = resp.with_header(h);
            }
            let _ = request.respond(resp);
            continue;
        }

        if method == Method::Get && req_url == "/api/ping" {
            let mut resp = Response::from_string(ping_response_json());
            if let Ok(h) = Header::from_bytes(&b"Content-Type"[..], &b"application/json"[..]) {
                resp = resp.with_header(h);
            }
            let _ = request.respond(resp);
            continue;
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
            let _ = request.respond(resp);
            continue;
        }

        if method == Method::Get && req_url == "/health" {
            let mut resp = Response::from_string(
                serde_json::json!({
                    "ok": true,
                    "mode": "review"
                })
                .to_string(),
            );
            if let Ok(h) = Header::from_bytes(&b"Content-Type"[..], &b"application/json"[..]) {
                resp = resp.with_header(h);
            }
            let _ = request.respond(resp);
            continue;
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
            let _ = request.respond(resp);
            continue;
        }

        if method == Method::Get && req_url.starts_with("/api/stampworld-log-tail") {
            let lines = tail_current_log(50);
            let response = StampWorldLogTailResponse { ok: true, lines };
            let mut resp = Response::from_string(
                serde_json::to_string(&response)
                    .unwrap_or_else(|_| "{\"ok\":false,\"lines\":[]}".to_string()),
            );
            if let Ok(h) = Header::from_bytes(&b"Content-Type"[..], &b"application/json"[..]) {
                resp = resp.with_header(h);
            }
            let _ = request.respond(resp);
            continue;
        }

        if method == Method::Post && req_url == "/api/review-client-log" {
            let mut body = String::new();
            if request.as_reader().read_to_string(&mut body).is_err() {
                let _ = request.respond(Response::empty(StatusCode(400)));
                continue;
            }

            let message = serde_json::from_str::<serde_json::Value>(&body)
                .ok()
                .and_then(|v| {
                    v.get("message")
                        .and_then(|m| m.as_str())
                        .map(|s| s.trim().to_string())
                })
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| body.trim().to_string());

            if !message.is_empty() {
                log_runtime_event(&format!("Review client: {}", message));
            }

            let mut resp = Response::from_string("{\"ok\":true}".to_string());
            if let Ok(h) = Header::from_bytes(&b"Content-Type"[..], &b"application/json"[..]) {
                resp = resp.with_header(h);
            }
            let _ = request.respond(resp);
            continue;
        }

        if method == Method::Post && req_url == "/api/stampworld-run" {
            let mut body = String::new();
            if request.as_reader().read_to_string(&mut body).is_err() {
                log_runtime_event(
                    "StampWorld API: failed to read request body for /api/stampworld-run",
                );
                let _ = request.respond(Response::empty(StatusCode(400)));
                continue;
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
                    "{\"ok\":false,\"message\":\"serialization failed\",\"started\":false}"
                        .to_string()
                }))
                .with_status_code(status_code);
            if let Ok(h) = Header::from_bytes(&b"Content-Type"[..], &b"application/json"[..]) {
                resp = resp.with_header(h);
            }
            let _ = request.respond(resp);
            continue;
        }

        if method == Method::Get && req_url == "/compare-ready" {
            let mut resp = Response::from_string("{\"ready\":true}".to_string());
            if let Ok(h) = Header::from_bytes(&b"Content-Type"[..], &b"application/json"[..]) {
                resp = resp.with_header(h);
            }
            let _ = request.respond(resp);
            continue;
        }

        if method == Method::Get && req_url == "/api/config-editor" {
            let album_dir = album_dir_for_ui(&input.db_path, &input.album_name);
            let resp_json = match build_config_editor_data_for_album(
                "config.toml",
                "config_template.toml",
                "StampAlbumGenerator2HelpManual.pdf",
                &album_dir,
            ) {
                Ok((sections, has_override)) => serde_json::to_string(&ConfigEditorDataResponse {
                    ok: true,
                    message: "Config editor data loaded".to_string(),
                    sections,
                    album_name: input.album_name.to_string(),
                    has_album_override: has_override,
                })
                .unwrap_or_else(|_| {
                    "{\"ok\":false,\"message\":\"serialization failed\",\"sections\":[],\"album_name\":\"\",\"has_album_override\":false}".to_string()
                }),
                Err(error) => serde_json::to_string(&ConfigEditorDataResponse {
                    ok: false,
                    message: format!("Failed to load config editor data: {}", error),
                    sections: Vec::new(),
                    album_name: input.album_name.to_string(),
                    has_album_override: false,
                })
                .unwrap_or_else(|_| {
                    "{\"ok\":false,\"message\":\"failed to load config editor data\",\"sections\":[],\"album_name\":\"\",\"has_album_override\":false}".to_string()
                }),
            };

            let mut resp = Response::from_string(resp_json);
            if let Ok(h) = Header::from_bytes(&b"Content-Type"[..], &b"application/json"[..]) {
                resp = resp.with_header(h);
            }
            let _ = request.respond(resp);
            continue;
        }

        if method == Method::Get && (req_url == "/" || req_url.starts_with("/?")) {
            let show_imageless_left_rows = parse_query_flag_with_default(
                &req_url,
                "show_no_image",
                input.show_imageless_left_rows_default,
            );
            let html = if show_imageless_left_rows != input.show_imageless_left_rows_default {
                match build_matcher_payload(
                    &input.conn,
                    &input.db_path,
                    &input.album_name,
                    &MatcherPayloadOptions {
                        default_catalog_code: &input.default_catalog_code,
                        default_sort_mode: &input.default_sort_mode,
                        odd_row_color: &input.odd_row_color,
                        even_row_color: &input.even_row_color,
                        first_column_color: &input.first_column_color,
                        second_column_color: &input.second_column_color,
                        series_default_checked: input.series_default_checked,
                        description_default_checked: input.description_default_checked,
                        watermark_default_checked: input.watermark_default_checked,
                        design_default_checked: input.design_default_checked,
                        engraving_default_checked: input.engraving_default_checked,
                        perforation_default_checked: input.perforation_default_checked,
                        context_default_checked: input.context_default_checked,
                        colnect_links_default_checked: input.colnect_links_default_checked,
                        colnect_image_url_default_checked: input.colnect_image_url_default_checked,
                        colnect_metadata_default_checked: input.colnect_metadata_default_checked,
                        replace_sg_number_default_checked: input.replace_sg_number_default_checked,
                        right_unmatched_only_default_checked: input
                            .right_unmatched_only_default_checked,
                        show_imageless_left_rows_default: input.show_imageless_left_rows_default,
                        albumeasy_auto_generate_pdf_default: input
                            .albumeasy_auto_generate_pdf_default,
                        albumeasy_cli_configured: input.albumeasy_cli_configured,
                        pdf_renderer: &input.pdf_renderer,
                        catalog_family_options: &input.catalog_family_options,
                    },
                    show_imageless_left_rows,
                ) {
                    Ok(payload) => render_html(&payload),
                    Err(error) => {
                        log_runtime_event(&format!(
                            "Review UI: failed to reload compare payload with image-less rows: {}",
                            error
                        ));
                        input.html.clone()
                    }
                }
            } else {
                input.html.clone()
            };

            let mut resp = Response::from_string(html);
            if let Ok(h) =
                Header::from_bytes(&b"Content-Type"[..], &b"text/html; charset=utf-8"[..])
            {
                resp = resp.with_header(h);
            }
            if let Ok(h) = Header::from_bytes(
                &b"Cache-Control"[..],
                &b"no-store, no-cache, must-revalidate, max-age=0"[..],
            ) {
                resp = resp.with_header(h);
            }
            if let Ok(h) = Header::from_bytes(&b"Pragma"[..], &b"no-cache"[..]) {
                resp = resp.with_header(h);
            }
            if let Ok(h) = Header::from_bytes(&b"Expires"[..], &b"0"[..]) {
                resp = resp.with_header(h);
            }
            let _ = request.respond(resp);
            continue;
        }

        if method == Method::Get && req_url.starts_with("/image?") {
            let Some(path) = parse_query_param(&req_url, "path") else {
                let _ = request.respond(Response::empty(StatusCode(400)));
                continue;
            };
            let p = PathBuf::from(&path);
            if !is_allowed_image_file(&p) {
                let _ = request.respond(Response::empty(StatusCode(403)));
                continue;
            }
            if !p.exists() || !p.is_file() {
                let _ = request.respond(Response::empty(StatusCode(404)));
                continue;
            }
            if let Ok(canonical) = p.canonicalize()
                && !is_allowed_image_file(&canonical)
            {
                let _ = request.respond(Response::empty(StatusCode(403)));
                continue;
            }
            match fs::File::open(&p) {
                Ok(f) => {
                    let mut resp = Response::from_file(f);
                    if let Ok(h) =
                        Header::from_bytes(&b"Content-Type"[..], mime_from_path(&p).as_bytes())
                    {
                        resp = resp.with_header(h);
                    }
                    let _ = request.respond(resp);
                }
                Err(_) => {
                    let _ = request.respond(Response::empty(StatusCode(500)));
                }
            }
            continue;
        }

        if method == Method::Get && req_url.starts_with("/resolve-colnect-image?") {
            let Some(page_url) = parse_query_param(&req_url, "page_url") else {
                let _ = request.respond(Response::empty(StatusCode(400)));
                continue;
            };

            let image_url = crate::colnect::image_fetcher::resolve_colnect_image_url(&page_url)
                .unwrap_or_default();
            let resp_json = serde_json::json!({
                "ok": !image_url.trim().is_empty(),
                "image_url": image_url,
            })
            .to_string();

            let mut resp = Response::from_string(resp_json);
            if let Ok(h) = Header::from_bytes(&b"Content-Type"[..], &b"application/json"[..]) {
                resp = resp.with_header(h);
            }
            let _ = request.respond(resp);
            continue;
        }

        if method == Method::Post && req_url == "/apply-matches" {
            let mut body = String::new();
            if request.as_reader().read_to_string(&mut body).is_err() {
                let _ = request.respond(Response::empty(StatusCode(400)));
                continue;
            }

            let parsed: Result<ApplyMatchesEnvelope, _> = serde_json::from_str(&body);
            let resp_json = match parsed {
                Ok(req) => serde_json::to_string(&apply_matches(
                    &input.conn,
                    &input.db_path,
                    &input.album_name,
                    req.matches,
                    req.fields,
                    &input.right_map,
                ))
                .unwrap_or_else(|_| {
                    "{\"updated_rows\":0,\"skipped_rows\":0,\"skipped_details\":[],\"processed_colnect_ids\":[],\"errors\":[\"serialization failed\"]}"
                        .to_string()
                }),
                Err(e) => serde_json::to_string(&ApplyMatchesResponse {
                    updated_rows: 0,
                    skipped_rows: 0,
                    skipped_details: Vec::new(),
                    processed_colnect_ids: Vec::new(),
                    errors: vec![format!("invalid request: {}", e)],
                })
                .unwrap_or_else(|_| {
                    "{\"updated_rows\":0,\"skipped_rows\":0,\"skipped_details\":[],\"processed_colnect_ids\":[],\"errors\":[\"invalid request\"]}"
                        .to_string()
                }),
            };

            let mut resp = Response::from_string(resp_json);
            if let Ok(h) = Header::from_bytes(&b"Content-Type"[..], &b"application/json"[..]) {
                resp = resp.with_header(h);
            }
            let _ = request.respond(resp);
            continue;
        }

        if method == Method::Post && req_url == "/save-left-stamp" {
            let mut body = String::new();
            if request.as_reader().read_to_string(&mut body).is_err() {
                let _ = request.respond(Response::empty(StatusCode(400)));
                continue;
            }

            let parsed: Result<SaveLeftStampRequest, _> = serde_json::from_str(&body);
            let resp_json = match parsed {
                Ok(req) => serde_json::to_string(&save_left_stamp(
                    &input.conn,
                    &input.db_path,
                    &input.album_name,
                    req,
                ))
                .unwrap_or_else(|_| {
                    "{\"ok\":false,\"message\":\"serialization failed\",\"updated_left\":null}"
                        .to_string()
                }),
                Err(e) => serde_json::to_string(&SaveLeftStampResponse {
                    ok: false,
                    message: format!("invalid request: {}", e),
                    updated_left: None,
                })
                .unwrap_or_else(|_| {
                    "{\"ok\":false,\"message\":\"invalid request\",\"updated_left\":null}"
                        .to_string()
                }),
            };

            let mut resp = Response::from_string(resp_json);
            if let Ok(h) = Header::from_bytes(&b"Content-Type"[..], &b"application/json"[..]) {
                resp = resp.with_header(h);
            }
            let _ = request.respond(resp);
            continue;
        }

        if method == Method::Post && req_url == "/add-left-stamp" {
            let mut body = String::new();
            if request.as_reader().read_to_string(&mut body).is_err() {
                let _ = request.respond(Response::empty(StatusCode(400)));
                continue;
            }

            let parsed: Result<AddLeftStampRequest, _> = serde_json::from_str(&body);
            let resp_json = match parsed {
                Ok(req) => serde_json::to_string(&add_left_stamp(
                    &input.conn,
                    &input.db_path,
                    &input.album_name,
                    req,
                ))
                .unwrap_or_else(|_| {
                    "{\"ok\":false,\"message\":\"serialization failed\",\"added_left\":null}"
                        .to_string()
                }),
                Err(e) => serde_json::to_string(&AddLeftStampResponse {
                    ok: false,
                    message: format!("invalid request: {}", e),
                    added_left: None,
                })
                .unwrap_or_else(|_| {
                    "{\"ok\":false,\"message\":\"invalid request\",\"added_left\":null}".to_string()
                }),
            };

            let mut resp = Response::from_string(resp_json);
            if let Ok(h) = Header::from_bytes(&b"Content-Type"[..], &b"application/json"[..]) {
                resp = resp.with_header(h);
            }
            let _ = request.respond(resp);
            continue;
        }

        if method == Method::Post && req_url == "/api/upload-left-image" {
            let mut body = String::new();
            if request.as_reader().read_to_string(&mut body).is_err() {
                let _ = request.respond(Response::empty(StatusCode(400)));
                continue;
            }

            let parsed: Result<UploadLeftImageRequest, _> = serde_json::from_str(&body);
            let resp_json = match parsed {
                Ok(req) => serde_json::to_string(&upload_left_image_async_aware(
                    &input.conn,
                    &input.db_path,
                    &input.album_name,
                    req,
                ))
                .unwrap_or_else(|_| {
                    "{\"ok\":false,\"message\":\"serialization failed\",\"updated_left\":null}"
                        .to_string()
                }),
                Err(e) => serde_json::to_string(&UploadLeftImageResponse {
                    ok: false,
                    message: format!("invalid request: {}", e),
                    updated_left: None,
                    pending: None,
                    job_id: None,
                })
                .unwrap_or_else(|_| {
                    "{\"ok\":false,\"message\":\"invalid request\",\"updated_left\":null}"
                        .to_string()
                }),
            };

            let mut resp = Response::from_string(resp_json);
            if let Ok(h) = Header::from_bytes(&b"Content-Type"[..], &b"application/json"[..]) {
                resp = resp.with_header(h);
            }
            let _ = request.respond(resp);
            continue;
        }

        if method == Method::Post && req_url == "/api/upload-right-image" {
            let mut body = String::new();
            if request.as_reader().read_to_string(&mut body).is_err() {
                let _ = request.respond(Response::empty(StatusCode(400)));
                continue;
            }

            let parsed: Result<UploadRightImageRequest, _> = serde_json::from_str(&body);
            let resp_json = match parsed {
                Ok(req) => serde_json::to_string(&upload_right_image_async_aware(
                    &input.conn,
                    &input.db_path,
                    &input.album_name,
                    req,
                    &mut input.right_map,
                ))
                .unwrap_or_else(|_| {
                    "{\"ok\":false,\"message\":\"serialization failed\",\"colnect_id\":\"\",\"image_path\":\"\",\"image_abs\":\"\"}"
                        .to_string()
                }),
                Err(e) => serde_json::to_string(&UploadRightImageResponse {
                    ok: false,
                    message: format!("invalid request: {}", e),
                    colnect_id: String::new(),
                    image_path: String::new(),
                    image_abs: String::new(),
                    pending: None,
                    job_id: None,
                })
                .unwrap_or_else(|_| {
                    "{\"ok\":false,\"message\":\"invalid request\",\"colnect_id\":\"\",\"image_path\":\"\",\"image_abs\":\"\"}"
                        .to_string()
                }),
            };

            let mut resp = Response::from_string(resp_json);
            if let Ok(h) = Header::from_bytes(&b"Content-Type"[..], &b"application/json"[..]) {
                resp = resp.with_header(h);
            }
            let _ = request.respond(resp);
            continue;
        }

        if method == Method::Get
            && (req_url == "/api/image-upload-status"
                || req_url.starts_with("/api/image-upload-status?"))
        {
            let job_id = parse_query_param(&req_url, "job_id").unwrap_or_default();
            let resp_obj = if job_id.trim().is_empty() {
                ImageUploadStatusResponse {
                    ok: false,
                    pending: false,
                    side: String::new(),
                    message: "job_id parameter is required".to_string(),
                    updated_left: None,
                    colnect_id: None,
                    image_path: None,
                    image_abs: None,
                }
            } else {
                poll_image_upload_status(
                    &input.conn,
                    &input.db_path,
                    &input.album_name,
                    job_id.trim(),
                    &mut input.right_map,
                )
            };
            let resp_json = serde_json::to_string(&resp_obj).unwrap_or_else(|_| {
                "{\"ok\":false,\"pending\":false,\"side\":\"\",\"message\":\"serialization failed\"}"
                    .to_string()
            });

            let mut resp = Response::from_string(resp_json);
            if let Ok(h) = Header::from_bytes(&b"Content-Type"[..], &b"application/json"[..]) {
                resp = resp.with_header(h);
            }
            let _ = request.respond(resp);
            continue;
        }

        if method == Method::Get && req_url == "/api/db-upgrade-status" {
            let status =
                crate::db_utils::migrations::inspect_db_upgrade_status(&input.conn, &input.db_path);
            let resp_json = serde_json::json!({
                "needs_upgrade": status.needs_upgrade,
                "db_path": status.db_path,
                "album_name": input.album_name,
                "stamp_count": status.stamp_count,
                "upgrades": status.upgrades,
            })
            .to_string();
            let mut resp = Response::from_string(resp_json);
            if let Ok(h) = Header::from_bytes(&b"Content-Type"[..], &b"application/json"[..]) {
                resp = resp.with_header(h);
            }
            let _ = request.respond(resp);
            continue;
        }

        if method == Method::Post && req_url == "/api/db-upgrade" {
            let outcome =
                crate::db_utils::migrations::apply_optional_db_upgrades_with_backup_and_restore(
                    &mut input.conn,
                    &input.db_path,
                );
            let resp_json = serde_json::to_string(&outcome).unwrap_or_else(|_| {
                "{\"ok\":false,\"message\":\"serialization failed\",\"backup_path\":null,\"restored_from_backup\":false,\"stamp_count_before\":0,\"stamp_count_after\":0,\"applied_upgrades\":[]}".to_string()
            });
            let mut resp = Response::from_string(resp_json);
            if let Ok(h) = Header::from_bytes(&b"Content-Type"[..], &b"application/json"[..]) {
                resp = resp.with_header(h);
            }
            let _ = request.respond(resp);
            continue;
        }

        if method == Method::Get && req_url == "/api/db-backups" {
            let db_path_ref = Path::new(&input.db_path);
            let backups_dir = crate::db_utils::migrations::db_backups_dir_for_db(db_path_ref);
            let backups = crate::db_utils::migrations::list_db_backups(db_path_ref);
            let resp_json = serde_json::json!({
                "ok": true,
                "album_name": input.album_name,
                "db_path": input.db_path,
                "backups_dir": backups_dir.to_string_lossy().to_string(),
                "backups": backups,
            })
            .to_string();
            let mut resp = Response::from_string(resp_json);
            if let Ok(h) = Header::from_bytes(&b"Content-Type"[..], &b"application/json"[..]) {
                resp = resp.with_header(h);
            }
            let _ = request.respond(resp);
            continue;
        }

        if method == Method::Post && req_url == "/api/db-backup-now" {
            let db_path_ref = Path::new(&input.db_path);
            let backups_dir = crate::db_utils::migrations::db_backups_dir_for_db(db_path_ref);
            let resp_json =
                match crate::db_utils::migrations::create_timestamped_db_backup_with_reason(
                    &input.conn,
                    db_path_ref,
                    Some("manual"),
                ) {
                    Ok(backup_path) => {
                        let file_name = backup_path
                            .file_name()
                            .and_then(|s| s.to_str())
                            .unwrap_or_default()
                            .to_string();
                        let size_bytes = std::fs::metadata(&backup_path)
                            .map(|m| m.len())
                            .unwrap_or(0);
                        log_runtime_event(&format!(
                            "Review UI: manual database backup created for '{}' at {}",
                            input.album_name,
                            backup_path.display()
                        ));
                        let backups = crate::db_utils::migrations::list_db_backups(db_path_ref);
                        serde_json::json!({
                            "ok": true,
                            "message": format!("Verified database backup saved: {}", file_name),
                            "backup_path": backup_path.to_string_lossy().to_string(),
                            "file_name": file_name,
                            "size_bytes": size_bytes,
                            "backups_dir": backups_dir.to_string_lossy().to_string(),
                            "backups": backups,
                        })
                        .to_string()
                    }
                    Err(err) => {
                        log_runtime_event(&format!(
                            "Review UI: manual database backup failed for '{}': {}",
                            input.album_name, err
                        ));
                        let backups = crate::db_utils::migrations::list_db_backups(db_path_ref);
                        serde_json::json!({
                            "ok": false,
                            "message": err,
                            "backups_dir": backups_dir.to_string_lossy().to_string(),
                            "backups": backups,
                        })
                        .to_string()
                    }
                };
            let mut resp = Response::from_string(resp_json);
            if let Ok(h) = Header::from_bytes(&b"Content-Type"[..], &b"application/json"[..]) {
                resp = resp.with_header(h);
            }
            let _ = request.respond(resp);
            continue;
        }

        if method == Method::Post && req_url == "/api/open-db-backups-folder" {
            let db_path_ref = Path::new(&input.db_path);
            let backups_dir = crate::db_utils::migrations::db_backups_dir_for_db(db_path_ref);
            let _ = std::fs::create_dir_all(&backups_dir);
            let dir_str = backups_dir.to_string_lossy().to_string();
            let opened = open_folder_in_file_manager(&dir_str);
            let resp_json = serde_json::json!({
                "ok": opened,
                "path": dir_str,
                "message": if opened {
                    "Opened database backups folder."
                } else {
                    "Could not open database backups folder in your file manager."
                }
            })
            .to_string();
            let mut resp = Response::from_string(resp_json);
            if let Ok(h) = Header::from_bytes(&b"Content-Type"[..], &b"application/json"[..]) {
                resp = resp.with_header(h);
            }
            let _ = request.respond(resp);
            continue;
        }

        if method == Method::Post && req_url == "/api/db-restore-backup" {
            let mut body = String::new();
            if request.as_reader().read_to_string(&mut body).is_err() {
                let _ = request.respond(Response::empty(StatusCode(400)));
                continue;
            }
            let requested_path = serde_json::from_str::<serde_json::Value>(&body)
                .ok()
                .and_then(|v| {
                    v.get("backup_path")
                        .and_then(|p| p.as_str())
                        .map(|s| s.to_string())
                })
                .unwrap_or_default();

            let db_path_ref = Path::new(&input.db_path);
            let backups_dir = crate::db_utils::migrations::db_backups_dir_for_db(db_path_ref);
            let resp_json = match crate::db_utils::migrations::restore_db_from_verified_backup_live(
                &mut input.conn,
                &input.db_path,
                &requested_path,
            ) {
                Ok(outcome) => {
                    log_runtime_event(&format!(
                        "Review UI: restored database for '{}' from '{}' (safety backup: {:?})",
                        input.album_name, requested_path, outcome.safety_backup_path
                    ));
                    // Rebuild cached compare HTML & candidate map so a page reload reflects the restored DB immediately.
                    if let Ok(payload) = build_matcher_payload(
                        &input.conn,
                        &input.db_path,
                        &input.album_name,
                        &MatcherPayloadOptions {
                            default_catalog_code: &input.default_catalog_code,
                            default_sort_mode: &input.default_sort_mode,
                            odd_row_color: &input.odd_row_color,
                            even_row_color: &input.even_row_color,
                            first_column_color: &input.first_column_color,
                            second_column_color: &input.second_column_color,
                            series_default_checked: input.series_default_checked,
                            description_default_checked: input.description_default_checked,
                            watermark_default_checked: input.watermark_default_checked,
                            design_default_checked: input.design_default_checked,
                            engraving_default_checked: input.engraving_default_checked,
                            perforation_default_checked: input.perforation_default_checked,
                            context_default_checked: input.context_default_checked,
                            colnect_links_default_checked: input.colnect_links_default_checked,
                            colnect_image_url_default_checked: input
                                .colnect_image_url_default_checked,
                            colnect_metadata_default_checked: input
                                .colnect_metadata_default_checked,
                            replace_sg_number_default_checked: input
                                .replace_sg_number_default_checked,
                            right_unmatched_only_default_checked: input
                                .right_unmatched_only_default_checked,
                            show_imageless_left_rows_default: input
                                .show_imageless_left_rows_default,
                            albumeasy_auto_generate_pdf_default: input
                                .albumeasy_auto_generate_pdf_default,
                            albumeasy_cli_configured: input.albumeasy_cli_configured,
                            pdf_renderer: &input.pdf_renderer,
                            catalog_family_options: &input.catalog_family_options,
                        },
                        input.show_imageless_left_rows_default,
                    ) {
                        input.right_map = payload
                            .right
                            .iter()
                            .cloned()
                            .map(|c| (c.colnect_id.clone(), c))
                            .collect();
                        input.html = render_html(&payload);
                    }
                    let backups = crate::db_utils::migrations::list_db_backups(db_path_ref);
                    serde_json::json!({
                        "ok": true,
                        "message": outcome.message,
                        "restored_from": outcome.restored_from,
                        "safety_backup_path": outcome.safety_backup_path,
                        "stamp_count_after": outcome.stamp_count_after,
                        "backups_dir": backups_dir.to_string_lossy().to_string(),
                        "backups": backups,
                    })
                    .to_string()
                }
                Err(err) => {
                    log_runtime_event(&format!(
                        "Review UI: database restore failed for '{}': {}",
                        input.album_name, err
                    ));
                    let backups = crate::db_utils::migrations::list_db_backups(db_path_ref);
                    serde_json::json!({
                        "ok": false,
                        "message": err,
                        "backups_dir": backups_dir.to_string_lossy().to_string(),
                        "backups": backups,
                    })
                    .to_string()
                }
            };
            let mut resp = Response::from_string(resp_json);
            if let Ok(h) = Header::from_bytes(&b"Content-Type"[..], &b"application/json"[..]) {
                resp = resp.with_header(h);
            }
            let _ = request.respond(resp);
            continue;
        }

        if method == Method::Get && req_url.starts_with("/api/stamp-preview-text") {
            let rowid_opt = req_url.split('?').nth(1).and_then(|q| {
                q.split('&').find_map(|pair| {
                    let (k, v) = pair.split_once('=')?;
                    if k == "rowid" {
                        v.parse::<i64>().ok()
                    } else {
                        None
                    }
                })
            });
            let resp_json = match rowid_opt {
                Some(rowid) => match crate::album_globals::generator::preview_stamp_text_for_rowid(
                    &input.conn,
                    rowid,
                    &input.album_name,
                    &input.db_path,
                ) {
                    Ok(preview) => {
                        serde_json::json!({ "ok": true, "preview": preview }).to_string()
                    }
                    Err(e) => serde_json::json!({ "ok": false, "message": e }).to_string(),
                },
                None => serde_json::json!({
                    "ok": false,
                    "message": "Missing or invalid rowid parameter"
                })
                .to_string(),
            };
            let mut resp = Response::from_string(resp_json);
            if let Ok(h) = Header::from_bytes(&b"Content-Type"[..], &b"application/json"[..]) {
                resp = resp.with_header(h);
            }
            let _ = request.respond(resp);
            continue;
        }

        if method == Method::Post && req_url == "/api/stamp-live-preview" {
            let mut body = String::new();
            if request.as_reader().read_to_string(&mut body).is_err() {
                let _ = request.respond(Response::empty(StatusCode(400)));
                continue;
            }
            let parsed: Result<crate::album_globals::generator::StampDraftPreviewRequest, _> =
                serde_json::from_str(&body);
            let resp_json = match parsed {
                Ok(req) => match crate::album_globals::generator::preview_stamp_draft_for_edit(
                    &input.conn,
                    &input.db_path,
                    &input.album_name,
                    &req,
                ) {
                    Ok(preview) => {
                        serde_json::json!({ "ok": true, "preview": preview }).to_string()
                    }
                    Err(e) => serde_json::json!({ "ok": false, "message": e }).to_string(),
                },
                Err(e) => serde_json::json!({
                    "ok": false,
                    "message": format!("invalid preview request: {}", e)
                })
                .to_string(),
            };
            let mut resp = Response::from_string(resp_json);
            if let Ok(h) = Header::from_bytes(&b"Content-Type"[..], &b"application/json"[..]) {
                resp = resp.with_header(h);
            }
            let _ = request.respond(resp);
            continue;
        }

        if method == Method::Post && req_url == "/save-stamp-field-visibility" {
            let mut body = String::new();
            if request.as_reader().read_to_string(&mut body).is_err() {
                let _ = request.respond(Response::empty(StatusCode(400)));
                continue;
            }
            let parsed: Result<SaveFieldVisibilityRequest, _> = serde_json::from_str(&body);
            let resp_json = match parsed {
                Ok(req) => serde_json::to_string(&save_stamp_field_visibility(&input.conn, req))
                    .unwrap_or_else(|_| {
                        r#"{"ok":false,"message":"serialization failed","updated_count":0,"affected_rowids":[],"updated_styles":[],"upgrade_required":false}"#.to_string()
                    }),
                Err(e) => serde_json::to_string(&SaveFieldVisibilityResponse {
                    ok: false,
                    message: format!("invalid request: {}", e),
                    updated_count: 0,
                    affected_rowids: Vec::new(),
                    updated_styles: Vec::new(),
                    upgrade_required: false,
                })
                .unwrap_or_else(|_| {
                    r#"{"ok":false,"message":"invalid request","updated_count":0,"affected_rowids":[],"updated_styles":[],"upgrade_required":false}"#.to_string()
                }),
            };
            let mut resp = Response::from_string(resp_json);
            if let Ok(h) = Header::from_bytes(&b"Content-Type"[..], &b"application/json"[..]) {
                resp = resp.with_header(h);
            }
            let _ = request.respond(resp);
            continue;
        }

        if method == Method::Post && req_url == "/save-stamp-style" {
            let mut body = String::new();
            if request.as_reader().read_to_string(&mut body).is_err() {
                let _ = request.respond(Response::empty(StatusCode(400)));
                continue;
            }

            let parsed: Result<SaveStampStyleRequest, _> = serde_json::from_str(&body);
            let resp_json = match parsed {
                Ok(req) => serde_json::to_string(&save_stamp_native_style(&input.conn, req))
                    .unwrap_or_else(|_| {
                        "{\"ok\":false,\"message\":\"serialization failed\",\"updated_count\":0,\"native_style_json\":\"\",\"affected_rowids\":[]}".to_string()
                    }),
                Err(e) => serde_json::to_string(&SaveStampStyleResponse {
                    ok: false,
                    message: format!("invalid request: {}", e),
                    updated_count: 0,
                    native_style_json: String::new(),
                    affected_rowids: Vec::new(),
                    updated_styles: Vec::new(),
                    upgrade_required: false,
                })
                .unwrap_or_else(|_| {
                    "{\"ok\":false,\"message\":\"invalid request\",\"updated_count\":0,\"native_style_json\":\"\",\"affected_rowids\":[]}".to_string()
                }),
            };

            let mut resp = Response::from_string(resp_json);
            if let Ok(h) = Header::from_bytes(&b"Content-Type"[..], &b"application/json"[..]) {
                resp = resp.with_header(h);
            }
            let _ = request.respond(resp);
            continue;
        }

        if method == Method::Post && req_url == "/delete-left-stamp" {
            let mut body = String::new();
            if request.as_reader().read_to_string(&mut body).is_err() {
                let _ = request.respond(Response::empty(StatusCode(400)));
                continue;
            }

            let parsed: Result<DeleteLeftStampRequest, _> = serde_json::from_str(&body);
            let resp_json = match parsed {
                Ok(req) => serde_json::to_string(&delete_left_stamp(&input.conn,  req)).unwrap_or_else(|_| {
                    "{\"ok\":false,\"message\":\"serialization failed\",\"deleted_rowid\":null,\"restored_colnect_id\":null}".to_string()
                }),
                Err(e) => serde_json::to_string(&DeleteLeftStampResponse {
                    ok: false,
                    message: format!("invalid request: {}", e),
                    deleted_rowid: None,
                    restored_colnect_id: None,
                })
                .unwrap_or_else(|_| {
                    "{\"ok\":false,\"message\":\"invalid request\",\"deleted_rowid\":null,\"restored_colnect_id\":null}".to_string()
                }),
            };

            let mut resp = Response::from_string(resp_json);
            if let Ok(h) = Header::from_bytes(&b"Content-Type"[..], &b"application/json"[..]) {
                resp = resp.with_header(h);
            }
            let _ = request.respond(resp);
            continue;
        }

        if method == Method::Post && req_url == "/clear-left-colnect-link" {
            let mut body = String::new();
            if request.as_reader().read_to_string(&mut body).is_err() {
                let _ = request.respond(Response::empty(StatusCode(400)));
                continue;
            }

            let parsed: Result<ClearLeftColnectLinkRequest, _> = serde_json::from_str(&body);
            let resp_json = match parsed {
                Ok(req) => serde_json::to_string(&clear_left_colnect_link(
                    &input.conn,
                    &input.db_path,
                    &input.album_name,
                    req,
                ))
                .unwrap_or_else(|_| {
                    "{\"ok\":false,\"message\":\"serialization failed\",\"updated_left\":null,\"restored_colnect_id\":null}"
                        .to_string()
                }),
                Err(e) => serde_json::to_string(&ClearLeftColnectLinkResponse {
                    ok: false,
                    message: format!("invalid request: {}", e),
                    updated_left: None,
                    restored_colnect_id: None,
                })
                .unwrap_or_else(|_| {
                    "{\"ok\":false,\"message\":\"invalid request\",\"updated_left\":null,\"restored_colnect_id\":null}"
                        .to_string()
                }),
            };

            let mut resp = Response::from_string(resp_json);
            if let Ok(h) = Header::from_bytes(&b"Content-Type"[..], &b"application/json"[..]) {
                resp = resp.with_header(h);
            }
            let _ = request.respond(resp);
            continue;
        }

        if method == Method::Post && req_url == "/add-colnect-stamp" {
            let mut body = String::new();
            if request.as_reader().read_to_string(&mut body).is_err() {
                let _ = request.respond(Response::empty(StatusCode(400)));
                continue;
            }

            let parsed: Result<AddColnectStampRequest, _> = serde_json::from_str(&body);
            let resp_json = match parsed {
                Ok(req) => serde_json::to_string(&add_colnect_stamp_to_stamps(
                    &input.conn,
                    &input.db_path,
                    &input.album_name,
                    req,
                ))
                .unwrap_or_else(|_| {
                    "{\"ok\":false,\"message\":\"serialization failed\",\"added_left\":null,\"processed_colnect_id\":null}"
                        .to_string()
                }),
                Err(e) => serde_json::to_string(&AddColnectStampResponse {
                    ok: false,
                    message: format!("invalid request: {}", e),
                    added_left: None,
                    processed_colnect_id: None,
                })
                .unwrap_or_else(|_| {
                    "{\"ok\":false,\"message\":\"invalid request\",\"added_left\":null,\"processed_colnect_id\":null}".to_string()
                }),
            };

            let mut resp = Response::from_string(resp_json);
            if let Ok(h) = Header::from_bytes(&b"Content-Type"[..], &b"application/json"[..]) {
                resp = resp.with_header(h);
            }
            let _ = request.respond(resp);
            continue;
        }

        if method == Method::Post && req_url == "/delete-colnect-candidate" {
            let mut body = String::new();
            if request.as_reader().read_to_string(&mut body).is_err() {
                let _ = request.respond(Response::empty(StatusCode(400)));
                continue;
            }

            let parsed: Result<DeleteColnectCandidateRequest, _> = serde_json::from_str(&body);
            let resp_json = match parsed {
                Ok(req) => serde_json::to_string(&delete_colnect_candidate(&input.conn,  req)).unwrap_or_else(|_| {
                    "{\"ok\":false,\"message\":\"serialization failed\",\"deleted_stamp_rows\":0,\"deleted_code_rows\":0}".to_string()
                }),
                Err(e) => serde_json::to_string(&DeleteColnectCandidateResponse {
                    ok: false,
                    message: format!("invalid request: {}", e),
                    deleted_stamp_rows: 0,
                    deleted_code_rows: 0,
                })
                .unwrap_or_else(|_| {
                    "{\"ok\":false,\"message\":\"invalid request\",\"deleted_stamp_rows\":0,\"deleted_code_rows\":0}".to_string()
                }),
            };

            let mut resp = Response::from_string(resp_json);
            if let Ok(h) = Header::from_bytes(&b"Content-Type"[..], &b"application/json"[..]) {
                resp = resp.with_header(h);
            }
            let _ = request.respond(resp);
            continue;
        }

        if method == Method::Post && req_url == "/undo-colnect-delete" {
            let mut body = String::new();
            if request.as_reader().read_to_string(&mut body).is_err() {
                let _ = request.respond(Response::empty(StatusCode(400)));
                continue;
            }

            let parsed: Result<UndoColnectDeleteRequest, _> = serde_json::from_str(&body);
            let resp_json = match parsed {
                Ok(req) => serde_json::to_string(&undo_colnect_delete(&input.conn, req))
                    .unwrap_or_else(|_| {
                        "{\"ok\":false,\"message\":\"serialization failed\",\"restored_rows\":0}"
                            .to_string()
                    }),
                Err(e) => serde_json::to_string(&UndoColnectDeleteResponse {
                    ok: false,
                    message: format!("invalid request: {}", e),
                    restored_rows: 0,
                })
                .unwrap_or_else(|_| {
                    "{\"ok\":false,\"message\":\"invalid request\",\"restored_rows\":0}".to_string()
                }),
            };

            let mut resp = Response::from_string(resp_json);
            if let Ok(h) = Header::from_bytes(&b"Content-Type"[..], &b"application/json"[..]) {
                resp = resp.with_header(h);
            }
            let _ = request.respond(resp);
            continue;
        }

        if method == Method::Post && req_url == "/api/colnect-import" {
            let mut body = String::new();
            if request.as_reader().read_to_string(&mut body).is_err() {
                let _ = request.respond(Response::empty(StatusCode(400)));
                continue;
            }

            let parsed: Result<ColnectImportRequest, _> = serde_json::from_str(&body);
            let resp_json = match parsed {
                Ok(req) => serde_json::to_string(&colnect_import_data(
                    &input.conn,
                    req,
                    &input.db_path,
                    &input.album_name,
                ))
                    .unwrap_or_else(|_| {
                        "{\"ok\":false,\"message\":\"serialization failed\",\"files_processed\":0,\"stamps_imported\":0,\"stamps_skipped\":0,\"errors\":[]}"
                            .to_string()
                    }),
                Err(e) => serde_json::to_string(&ColnectImportResponse {
                    ok: false,
                    message: format!("invalid request: {}", e),
                    files_processed: 0,
                    stamps_imported: 0,
                    stamps_skipped: 0,
                    errors: vec![format!("invalid request: {}", e)],
                })
                .unwrap_or_else(|_| {
                    "{\"ok\":false,\"message\":\"invalid request\",\"files_processed\":0,\"stamps_imported\":0,\"stamps_skipped\":0,\"errors\":[]}"
                        .to_string()
                }),
            };

            let mut resp = Response::from_string(resp_json);
            if let Ok(h) = Header::from_bytes(&b"Content-Type"[..], &b"application/json"[..]) {
                resp = resp.with_header(h);
            }
            let _ = request.respond(resp);
            continue;
        }

        if method == Method::Get && req_url == "/api/review-pdf-options" {
            let response = match crate::album_globals::selection::colnect_pdf_options(&input.conn) {
                Ok(options) => {
                    let mut response = Response::from_string(
                        serde_json::json!({"ok": true, "options": options}).to_string(),
                    );
                    if let Ok(header) =
                        Header::from_bytes(&b"Content-Type"[..], &b"application/json"[..])
                    {
                        response = response.with_header(header);
                    }
                    response
                }
                Err(error) => review_pdf_error(
                    &format!("Failed to load country PDF filter choices: {error}"),
                    500,
                ),
            };
            let _ = request.respond(response);
            continue;
        }

        if method == Method::Get && req_url == "/api/fresh-candidates" {
            let resp_json =
                match load_right_candidates(&input.conn, &input.db_path, &input.album_name) {
                    Ok(candidates) => {
                        input.right_map = candidates
                            .iter()
                            .map(|c| (c.colnect_id.clone(), c.clone()))
                            .collect();
                        serde_json::to_string(&candidates).unwrap_or_else(|_| "[]".to_string())
                    }
                    Err(e) => {
                        log_runtime_event(&format!("fresh-candidates: load failed: {}", e));
                        "[]".to_string()
                    }
                };
            let mut resp = Response::from_string(resp_json);
            if let Ok(h) = Header::from_bytes(&b"Content-Type"[..], &b"application/json"[..]) {
                resp = resp.with_header(h);
            }
            let _ = request.respond(resp);
            continue;
        }

        if method == Method::Get
            && (req_url == "/api/fresh-left" || req_url.starts_with("/api/fresh-left?"))
        {
            let show_imageless_left_rows = parse_query_flag_with_default(
                &req_url,
                "show_no_image",
                input.show_imageless_left_rows_default,
            );
            let resp_json = match load_left_stamps(
                &input.conn,
                &input.db_path,
                &input.album_name,
                show_imageless_left_rows,
            ) {
                Ok(stamps) => serde_json::to_string(&stamps).unwrap_or_else(|_| "[]".to_string()),
                Err(e) => {
                    log_runtime_event(&format!("fresh-left: load failed: {}", e));
                    "[]".to_string()
                }
            };
            let mut resp = Response::from_string(resp_json);
            if let Ok(h) = Header::from_bytes(&b"Content-Type"[..], &b"application/json"[..]) {
                resp = resp.with_header(h);
            }
            let _ = request.respond(resp);
            continue;
        }

        if method == Method::Post && req_url == "/api/review-pick-colnect-file" {
            let db_path = input.db_path.clone();
            log_runtime_event(&format!(
                "Opening Colnect CSV file picker for {}...",
                input.album_name
            ));
            std::thread::spawn(move || {
                let result = pick_and_copy_colnect_file_for_db(&db_path);
                log_runtime_event(&format!("Colnect CSV picker: {}", result.message));
                let mut resp =
                    Response::from_string(serde_json::to_string(&result).unwrap_or_else(|_| {
                        "{\"ok\":false,\"picked\":false,\"message\":\"serialization error\"}"
                            .to_string()
                    }));
                if let Ok(h) = Header::from_bytes(&b"Content-Type"[..], &b"application/json"[..]) {
                    resp = resp.with_header(h);
                }
                let _ = request.respond(resp);
            });
            continue;
        }

        if method == Method::Post && req_url == "/api/default-catalog-config" {
            let mut body = String::new();
            if request.as_reader().read_to_string(&mut body).is_err() {
                let _ = request.respond(Response::empty(StatusCode(400)));
                continue;
            }

            let parsed: Result<UpdateDefaultCatalogRequest, _> = serde_json::from_str(&body);
            let album_dir = album_dir_for_ui(&input.db_path, &input.album_name);
            let resp_json = match parsed {
                Ok(req) => {
                    match update_default_catalog_code_for_album(
                        &album_dir,
                        &input.album_name,
                        "config.toml",
                        "config_template.toml",
                        "StampAlbumGenerator2HelpManual.pdf",
                        &req.default_catalog_code,
                    ) {
                        Ok(saved) => serde_json::to_string(&UpdateDefaultCatalogResponse {
                            ok: true,
                            message: format!("Updated album default_catalog_code to '{}'", saved),
                        })
                        .unwrap_or_else(|_| {
                            "{\"ok\":false,\"message\":\"serialization failed\"}".to_string()
                        }),
                        Err(e) => serde_json::to_string(&UpdateDefaultCatalogResponse {
                            ok: false,
                            message: format!("Failed to update config: {}", e),
                        })
                        .unwrap_or_else(|_| {
                            "{\"ok\":false,\"message\":\"failed to update config\"}".to_string()
                        }),
                    }
                }
                Err(e) => serde_json::to_string(&UpdateDefaultCatalogResponse {
                    ok: false,
                    message: format!("invalid request: {}", e),
                })
                .unwrap_or_else(|_| "{\"ok\":false,\"message\":\"invalid request\"}".to_string()),
            };

            let mut resp = Response::from_string(resp_json);
            if let Ok(h) = Header::from_bytes(&b"Content-Type"[..], &b"application/json"[..]) {
                resp = resp.with_header(h);
            }
            let _ = request.respond(resp);
            continue;
        }

        if method == Method::Post && req_url == "/api/config-editor-save-album" {
            let mut body = String::new();
            if request.as_reader().read_to_string(&mut body).is_err() {
                let _ = request.respond(Response::empty(StatusCode(400)));
                continue;
            }
            let parsed: Result<SaveConfigEditorRequest, _> = serde_json::from_str(&body);
            let album_dir = album_dir_for_ui(&input.db_path, &input.album_name);
            let response = match parsed {
                Ok(req) => match save_album_config_diff(
                    &album_dir,
                    &input.album_name,
                    "config.toml",
                    "StampAlbumGenerator2HelpManual.pdf",
                    "config_template.toml",
                    &req.values,
                ) {
                    Ok(n) => SaveConfigEditorResponse {
                        ok: true,
                        message: format!(
                            "Album override saved ({} changed field{}) for {}. New generation actions will use it immediately.",
                            n,
                            if n == 1 { "" } else { "s" },
                            input.album_name
                        ),
                        reload_required: false,
                    },
                    Err(error) => SaveConfigEditorResponse {
                        ok: false,
                        message: format!("Failed to save album config override: {}", error),
                        reload_required: false,
                    },
                },
                Err(error) => SaveConfigEditorResponse {
                    ok: false,
                    message: format!("invalid request: {}", error),
                    reload_required: false,
                },
            };
            let mut resp =
                Response::from_string(serde_json::to_string(&response).unwrap_or_else(|_| {
                    "{\"ok\":false,\"message\":\"serialization failed\",\"reload_required\":false}"
                        .to_string()
                }));
            if let Ok(h) = Header::from_bytes(&b"Content-Type"[..], &b"application/json"[..]) {
                resp = resp.with_header(h);
            }
            let _ = request.respond(resp);
            if reload_requested {
                break;
            }
            continue;
        }

        if method == Method::Post && req_url == "/api/config-editor-delete-album-override" {
            let album_dir = album_dir_for_ui(&input.db_path, &input.album_name);
            let override_path = album_dir.join("config.toml");
            let response = if override_path.exists() {
                match fs::remove_file(&override_path) {
                    Ok(_) => SaveConfigEditorResponse {
                        ok: true,
                        message: format!(
                            "Album config override for {} deleted. Refresh the page if you want to reload the current view.",
                            input.album_name
                        ),
                        reload_required: false,
                    },
                    Err(e) => SaveConfigEditorResponse {
                        ok: false,
                        message: format!("Failed to delete album override: {}", e),
                        reload_required: false,
                    },
                }
            } else {
                SaveConfigEditorResponse {
                    ok: false,
                    message: format!("No album config override found for {}.", input.album_name),
                    reload_required: false,
                }
            };
            let mut resp =
                Response::from_string(serde_json::to_string(&response).unwrap_or_else(|_| {
                    "{\"ok\":false,\"message\":\"serialization failed\",\"reload_required\":false}"
                        .to_string()
                }));
            if let Ok(h) = Header::from_bytes(&b"Content-Type"[..], &b"application/json"[..]) {
                resp = resp.with_header(h);
            }
            let _ = request.respond(resp);
            if reload_requested {
                break;
            }
            continue;
        }

        if method == Method::Post && req_url == "/api/config-editor-save" {
            let mut body = String::new();
            if request.as_reader().read_to_string(&mut body).is_err() {
                let _ = request.respond(Response::empty(StatusCode(400)));
                continue;
            }

            let parsed: Result<SaveConfigEditorRequest, _> = serde_json::from_str(&body);
            let response = match parsed {
                Ok(req) => match save_full_config_values(
                    "config.toml",
                    "config_template.toml",
                    "StampAlbumGenerator2HelpManual.pdf",
                    &req.values,
                ) {
                    Ok(_) => SaveConfigEditorResponse {
                        ok: true,
                        message:
                            "config.toml updated. New generation actions will use the saved values immediately."
                                .to_string(),
                        reload_required: false,
                    },
                    Err(error) => SaveConfigEditorResponse {
                        ok: false,
                        message: format!("Failed to save config.toml: {}", error),
                        reload_required: false,
                    },
                },
                Err(error) => SaveConfigEditorResponse {
                    ok: false,
                    message: format!("invalid request: {}", error),
                    reload_required: false,
                },
            };

            let mut resp =
                Response::from_string(serde_json::to_string(&response).unwrap_or_else(|_| {
                    "{\"ok\":false,\"message\":\"serialization failed\",\"reload_required\":false}"
                        .to_string()
                }));
            if let Ok(h) = Header::from_bytes(&b"Content-Type"[..], &b"application/json"[..]) {
                resp = resp.with_header(h);
            }
            let _ = request.respond(resp);
            if reload_requested {
                break;
            }
            continue;
        }

        if method == Method::Post && req_url == "/return-to-start" {
            let stampworld_running = stampworld_job_state()
                .lock()
                .ok()
                .map(|state| matches!(&*state, StampWorldJobState::Running { .. }))
                .unwrap_or(false);

            if stampworld_running {
                log_runtime_event(
                    "Review UI: blocked return-to-start request because StampWorld pull is still running.",
                );
                let mut resp = Response::from_string(
                    "{\"ok\":false,\"message\":\"Cannot return to country selection while StampWorld pull is running.\"}".to_string(),
                )
                .with_status_code(StatusCode(409));
                if let Ok(h) = Header::from_bytes(&b"Content-Type"[..], &b"application/json"[..]) {
                    resp = resp.with_header(h);
                }
                let _ = request.respond(resp);
                continue;
            }

            log_runtime_event("Review UI: processing return-to-start request from compare view.");
            return_to_start_requested = true;
            let mut resp = Response::from_string(
                "{\"ok\":true,\"message\":\"Returning to Start Review page...\"}".to_string(),
            );
            if let Ok(h) = Header::from_bytes(&b"Content-Type"[..], &b"application/json"[..]) {
                resp = resp.with_header(h);
            }
            let _ = request.respond(resp);
            break;
        }

        if method == Method::Post && req_url == "/generate-pdf-now" {
            let mut body = String::new();
            if request.as_reader().read_to_string(&mut body).is_err() {
                let _ = request.respond(review_pdf_error(
                    "Failed to read PDF generation request.",
                    400,
                ));
                continue;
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
                })
                .unwrap_or_else(|_| {
                    "{\"ok\":false,\"message\":\"PDF generation already in progress\",\"generated_output_path\":null,\"generated_pdf_path\":null}"
                        .to_string()
                });

                let mut resp = Response::from_string(resp_json).with_status_code(StatusCode(409));
                if let Ok(h) = Header::from_bytes(&b"Content-Type"[..], &b"application/json"[..]) {
                    resp = resp.with_header(h);
                }
                let _ = request.respond(resp);
                continue;
            };

            let req = match serde_json::from_str::<ReviewGeneratePdfRequest>(&body) {
                Ok(req) => req,
                Err(error) => {
                    let _ = request.respond(review_pdf_error(
                        &format!("Invalid PDF request: {error}"),
                        400,
                    ));
                    continue;
                }
            };
            if let Err(error) = req.validate() {
                let _ = request.respond(review_pdf_error(&error, 400));
                continue;
            }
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
                        let _ = request.respond(review_pdf_error(&error, 422));
                        continue;
                    }
                }
            };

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
            let mut generated_output_path = None;
            let mut generated_pdf_path = None;
            let message = match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                let album_dir = album_dir_for_ui(&input.db_path, &input.album_name);
                tokio::task::block_in_place(|| {
                    tokio::runtime::Handle::current().block_on(
                        crate::config::with_sort_order_override_async(req.sort_mode.clone(), || {
                            crate::config::with_album_config_override_async(&album_dir, || async {
                                if let Some(stamps) = prepared {
                                    crate::album_globals::generate_album_output_conn_with_prepared_pdf(
                                        &input.conn,
                                        &input.album_name,
                                        req_start_year,
                                        req_end_year,
                                        Some(true),
                                        stamps,
                                    )
                                    .await
                                } else {
                                    crate::album_globals::generate_album_output_conn_with_pdf_override(
                                        &input.conn,
                                        &input.album_name,
                                        None::<fn(usize)>,
                                        req_start_year,
                                        req_end_year,
                                        Some(true),
                                    )
                                    .await
                                }
                            })
                        }),
                    )
                })
            })) {
                Ok(artifacts) => {
                    generated_output_path = Some(artifacts.output_txt_path.display().to_string());
                    if let Some(pdf_path) = artifacts.generated_pdf_path {
                        let opened_pdf = if req_open_pdf {
                            open_local_path(&pdf_path)
                        } else {
                            false
                        };
                        generated_pdf_path = Some(pdf_path.display().to_string());
                        if real_image_rows > 0 && local_real_files == 0 {
                            "Album text and PDF generation completed. Warning: no local real stamp images were found, so placeholders may dominate output.".to_string()
                        } else if req_open_pdf && opened_pdf {
                            "Album text and PDF generation completed; opened PDF preview."
                                .to_string()
                        } else if req_open_pdf {
                            "Album text and PDF generation completed, but opening PDF preview failed."
                                .to_string()
                        } else {
                            "Album text and PDF generation completed.".to_string()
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

            let resp_json = serde_json::to_string(&BootstrapGeneratePdfResponse {
                ok: generated_output_path.is_some(),
                message,
                generated_output_path,
                generated_pdf_path,
                action_log: get_runtime_log_since(log_start),
            })
            .unwrap_or_else(|_| {
                "{\"ok\":false,\"message\":\"serialization failed\",\"generated_output_path\":null,\"generated_pdf_path\":null}"
                    .to_string()
            });

            let mut resp = Response::from_string(resp_json);
            if let Ok(h) = Header::from_bytes(&b"Content-Type"[..], &b"application/json"[..]) {
                resp = resp.with_header(h);
            }
            let _ = request.respond(resp);
            continue;
        }

        if method == Method::Post && req_url == "/convert-to-stampalbum" {
            let log_start = runtime_log_seq();
            let album_dir = album_dir_for_ui(&input.db_path, &input.album_name);
            log_runtime_event(&format!(
                "[Convert] Looking for album .txt file in '{}'",
                album_dir.display()
            ));
            let source_path = find_latest_album_txt_for_conversion(&album_dir, &input.album_name);

            let response = match source_path {
                Some(src) => {
                    let output_path = src.with_extension("stampalbum");
                    match crate::native_pdf::albumeasy::convert_txt_to_stampalbum(
                        &src,
                        &output_path,
                    ) {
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
                                            issues.push(
                                                crate::native_pdf::albumeasy::suggest_for_validation_error(
                                                    &val_err,
                                                ),
                                            );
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
                            let msg = if error_count > 0 {
                                format!(
                                    "Converted {src_name} -> {out_name} ({} commands; {} validation issue(s) found — see suggestions). Original .txt preserved.",
                                    report.supported_commands, error_count
                                )
                            } else if let Some(pages) = validated_pages {
                                if report.unsupported_commands.is_empty() {
                                    format!(
                                        "Converted {src_name} -> {out_name} ({} commands ready; {} page(s) validated; 0 issues). Original .txt preserved.",
                                        report.supported_commands, pages
                                    )
                                } else {
                                    format!(
                                        "Converted {src_name} -> {out_name} ({} commands ready; {} page(s) validated; {} unsupported commented with # NATIVE-TODO). Original .txt preserved.",
                                        report.supported_commands,
                                        pages,
                                        report.unsupported_commands.len()
                                    )
                                }
                            } else {
                                format!(
                                    "Converted {src_name} -> {out_name} ({} commands ready; {} unsupported). Original .txt preserved.",
                                    report.supported_commands,
                                    report.unsupported_commands.len()
                                )
                            };
                            log_runtime_event(&format!("Review UI: {}", msg));
                            ReviewConvertStampalbumResponse {
                                ok: true,
                                message: msg,
                                source_path: Some(src.display().to_string()),
                                output_path: Some(output_path.display().to_string()),
                                total_lines: report.total_lines,
                                supported_commands: report.supported_commands,
                                unsupported_commands: report.unsupported_commands,
                                validated_pages,
                                changes: report.changes,
                                issues,
                                action_log: get_runtime_log_since(log_start),
                            }
                        }
                        Err(err) => {
                            log_runtime_event(&format!(
                                "[Convert] Failed to convert '{}': {}",
                                src.display(),
                                err
                            ));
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
                                    crate::native_pdf::albumeasy::suggest_for_validation_error(
                                        &err,
                                    ),
                                ],
                                action_log: get_runtime_log_since(log_start),
                            }
                        }
                    }
                }
                None => {
                    log_runtime_event(&format!(
                        "[Convert] No .txt file found in '{}'",
                        album_dir.display()
                    ));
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
            let _ = request.respond(resp);
            continue;
        }

        if method == Method::Post && req_url == "/open-local-path" {
            let mut body = String::new();
            if request.as_reader().read_to_string(&mut body).is_err() {
                let _ = request.respond(Response::empty(StatusCode(400)));
                continue;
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
            let _ = request.respond(resp);
            continue;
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
            let _ = request.respond(resp);
            continue;
        }

        if method == Method::Post && req_url == "/shutdown" {
            let mut body = String::new();
            if request.as_reader().read_to_string(&mut body).is_err() {
                let _ = request.respond(Response::empty(StatusCode(400)));
                continue;
            }

            let parsed: Result<ShutdownRequest, _> = serde_json::from_str(&body);
            let mut generated_output_path = None;
            let mut generated_pdf_path = None;
            let message = match parsed {
                Ok(req) => {
                    if req.generate_album {
                        let (real_image_rows, local_real_files) =
                            tokio::task::block_in_place(|| {
                                tokio::runtime::Handle::current().block_on(
                                    best_effort_prepare_images_for_pdf(
                                        &input.conn,
                                        &input.album_name,
                                    ),
                                )
                            });
                        let album_dir = album_dir_for_ui(&input.db_path, &input.album_name);
                        let generated = std::panic::catch_unwind(std::panic::AssertUnwindSafe(
                            || {
                                tokio::task::block_in_place(|| {
                                    tokio::runtime::Handle::current().block_on(
                                        crate::config::with_album_config_override_async(&album_dir, || {
                                            crate::album_globals::generate_album_output_conn_with_pdf_override(
                                                &input.conn,
                                                &input.album_name,
                                                None::<fn(usize)>,
                                                req.start_year,
                                                req.end_year,
                                                Some(req.generate_pdf),
                                            )
                                        }),
                                    )
                                })
                            },
                        ));
                        match generated {
                            Ok(artifacts) => {
                                generated_output_path =
                                    Some(artifacts.output_txt_path.display().to_string());
                                if let Some(pdf_path) = artifacts.generated_pdf_path {
                                    let _ = open_local_path(&pdf_path);
                                    generated_pdf_path = Some(pdf_path.display().to_string());
                                }
                                if real_image_rows > 0 && local_real_files == 0 {
                                    "Review UI closed. Album/PDF generation completed, but no local real stamp images were found; placeholders may dominate output.".to_string()
                                } else {
                                    match (req.generate_pdf, generated_pdf_path.is_some()) {
                                    (true, true) => {
                                        "Review UI closed. Album text and PDF generation completed."
                                            .to_string()
                                    }
                                    (true, false) => {
                                        let base = "Review UI closed. Album text generation completed, but no PDF was produced.";
                                        if let Some(reason) = artifacts.pdf_failure_reason {
                                            format!("{} Reason: {}", base, reason)
                                        } else {
                                            format!("{} Check PDF renderer configuration or logs.", base)
                                        }
                                    }
                                    (false, _) => {
                                        "Review UI closed. Album text generation completed without PDF generation."
                                            .to_string()
                                    }
                                }
                                }
                            }
                            Err(_) => {
                                "Review UI closed. Album generation failed unexpectedly (panic)."
                                    .to_string()
                            }
                        }
                    } else {
                        "Review UI closed without album generation.".to_string()
                    }
                }
                Err(e) => format!("Review UI closed (invalid shutdown payload: {}).", e),
            };

            let resp_json = serde_json::to_string(&ShutdownResponse {
                ok: true,
                message,
                generated_output_path,
                generated_pdf_path,
            })
            .unwrap_or_else(|_| {
                "{\"ok\":true,\"message\":\"Review UI closed\",\"generated_output_path\":null,\"generated_pdf_path\":null}"
                    .to_string()
            });

            let mut resp = Response::from_string(resp_json);
            if let Ok(h) = Header::from_bytes(&b"Content-Type"[..], &b"application/json"[..]) {
                resp = resp.with_header(h);
            }
            let _ = request.respond(resp);
            break;
        }

        let _ = request.respond(Response::empty(StatusCode(404)));
    }

    ReviewHandlersState {
        reload_requested,
        return_to_start_requested,
    }
}

#[cfg(test)]
#[path = "http_handlers_tests.rs"]
mod convert_selection_tests;
