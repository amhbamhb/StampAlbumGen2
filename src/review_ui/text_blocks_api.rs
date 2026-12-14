//! Review UI HTTP API endpoints for Album Text Blocks (Phase 3).
//!
//! Routes (all protected by `protect_local_request` loopback + same-origin CSRF checks):
//! - `GET  /api/text-blocks`                  — list blocks + series/year anchor choices
//! - `POST /api/text-blocks/save`             — create or update a text block
//! - `POST /api/text-blocks/delete`           — delete a text block by id
//! - `POST /api/text-blocks/reorder`          — persist updated `sort_order` sequence
//! - `POST /api/text-blocks/import-wikipedia` — load/fetch Wikipedia or Grokipedia as Markdown
//! - `POST /api/text-blocks/preview`          — dry-run render via `native_pdf` + HTML preview
//! - `GET  /api/text-blocks/preview-pdf`      — serve the last dry-run rendered PDF inline

use super::http_handlers::respond_secure;
use super::*;
use crate::db_utils::text_blocks::{
    AlbumTextBlock, TextBlockStyleConfig, album_text_blocks_table_exists, delete_text_block,
    list_anchor_choices, list_text_blocks, reorder_text_blocks, save_text_block,
};
use crate::native_pdf::colour::NamedColour;
use crate::native_pdf::text_block::{
    InlineSpan, TextBlockFormat, TextBlockItem, parse_body, parse_header_options,
};
use crate::wikipedia::models::ContentSource;
use serde_json::{Value, json};
use std::io::Read;
use std::sync::atomic::AtomicU64;

const MAX_JSON_BODY_BYTES: usize = 2_000_000;
static PREVIEW_SEQ: AtomicU64 = AtomicU64::new(1);
static LAST_PREVIEW_PDF: OnceLock<Mutex<Option<Vec<u8>>>> = OnceLock::new();

fn last_preview_pdf_slot() -> &'static Mutex<Option<Vec<u8>>> {
    LAST_PREVIEW_PDF.get_or_init(|| Mutex::new(None))
}

#[derive(Deserialize)]
struct DeleteTextBlockRequest {
    id: i64,
}

#[derive(Deserialize)]
struct ReorderTextBlockRequest {
    ordered_ids: Vec<i64>,
}

#[derive(Deserialize)]
struct ImportWikipediaRequest {
    #[serde(default)]
    topic: Option<String>,
    #[serde(default)]
    source_preference: Option<String>,
    #[serde(default)]
    force_refresh: bool,
}

#[derive(Deserialize)]
struct PreviewTextBlockRequest {
    #[serde(default)]
    title: String,
    #[serde(default)]
    anchor_type: String,
    #[serde(default)]
    anchor_key: String,
    #[serde(default)]
    body_markdown: String,
    #[serde(default)]
    style: TextBlockStyleConfig,
}

fn read_json_body<T: serde::de::DeserializeOwned>(
    request: &mut tiny_http::Request,
) -> Result<T, String> {
    let mut text = String::new();
    request
        .as_reader()
        .take((MAX_JSON_BODY_BYTES + 1) as u64)
        .read_to_string(&mut text)
        .map_err(|e| format!("Cannot read request body: {e}"))?;
    if text.len() > MAX_JSON_BODY_BYTES {
        return Err("Request body exceeds 2 MB limit.".to_string());
    }
    serde_json::from_str(&text).map_err(|e| format!("Invalid JSON payload: {e}"))
}

fn respond_json(request: tiny_http::Request, status: u16, value: Value) {
    let mut resp = Response::from_string(value.to_string()).with_status_code(StatusCode(status));
    if let Ok(h) = Header::from_bytes(
        &b"Content-Type"[..],
        &b"application/json; charset=utf-8"[..],
    ) {
        resp = resp.with_header(h);
    }
    let _ = respond_secure(request, resp);
}

fn build_list_payload(conn: &Connection, album_name: &str) -> Result<Value, String> {
    let table_ready = album_text_blocks_table_exists(conn);
    let blocks = list_text_blocks(conn, Some(album_name))
        .map_err(|e| format!("Failed listing album_text_blocks: {e}"))?;
    let enabled_count = blocks.iter().filter(|b| b.enabled).count();
    let (series_choices, year_choices) = list_anchor_choices(conn);
    Ok(json!({
        "ok": true,
        "table_ready": table_ready,
        "country": album_name,
        "enabled_count": enabled_count,
        "blocks": blocks,
        "series_choices": series_choices,
        "year_choices": year_choices,
    }))
}

fn escape_html(raw: &str) -> String {
    raw.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}

fn render_inline_spans_html(spans: &[InlineSpan]) -> String {
    let mut out = String::new();
    for span in spans {
        let escaped = escape_html(&span.text);
        if span.code {
            out.push_str("<code>");
            out.push_str(&escaped);
            out.push_str("</code>");
        } else if span.bold && span.italic {
            out.push_str("<strong><em>");
            out.push_str(&escaped);
            out.push_str("</em></strong>");
        } else if span.bold {
            out.push_str("<strong>");
            out.push_str(&escaped);
            out.push_str("</strong>");
        } else if span.italic {
            out.push_str("<em>");
            out.push_str(&escaped);
            out.push_str("</em>");
        } else {
            out.push_str(&escaped);
        }
    }
    out
}

/// Convert a text block body into safe, collector-friendly HTML preview markup
/// matching the native PDF `parse_body` semantics.
fn render_text_block_preview_html(body: &str, style: &TextBlockStyleConfig) -> String {
    let format = if style.format.eq_ignore_ascii_case("plain") {
        TextBlockFormat::Plain
    } else {
        TextBlockFormat::Markdown
    };
    let items = parse_body(body, format);
    if items.is_empty() {
        return "<p class='tbPreviewEmpty'>Start typing Markdown above to see a live preview.</p>"
            .to_string();
    }

    let mut sections: Vec<String> = vec![String::new()];
    let mut in_ul = false;
    let mut in_ol = false;

    let close_lists = |buf: &mut String, ul: &mut bool, ol: &mut bool| {
        if *ul {
            buf.push_str("</ul>");
            *ul = false;
        }
        if *ol {
            buf.push_str("</ol>");
            *ol = false;
        }
    };

    for item in items {
        let Some(cur) = sections.last_mut() else {
            continue;
        };
        match item {
            TextBlockItem::Heading { level, spans } => {
                close_lists(cur, &mut in_ul, &mut in_ol);
                let tag = match level {
                    1 => "h1",
                    2 => "h2",
                    _ => "h3",
                };
                cur.push('<');
                cur.push_str(tag);
                cur.push('>');
                cur.push_str(&render_inline_spans_html(&spans));
                cur.push_str("</");
                cur.push_str(tag);
                cur.push('>');
            }
            TextBlockItem::Paragraph { spans } => {
                close_lists(cur, &mut in_ul, &mut in_ol);
                cur.push_str("<p>");
                cur.push_str(&render_inline_spans_html(&spans));
                cur.push_str("</p>");
            }
            TextBlockItem::BulletItem { spans } => {
                if in_ol {
                    cur.push_str("</ol>");
                    in_ol = false;
                }
                if !in_ul {
                    cur.push_str("<ul>");
                    in_ul = true;
                }
                cur.push_str("<li>");
                cur.push_str(&render_inline_spans_html(&spans));
                cur.push_str("</li>");
            }
            TextBlockItem::NumberedItem { label, spans } => {
                if in_ul {
                    cur.push_str("</ul>");
                    in_ul = false;
                }
                if !in_ol {
                    cur.push_str("<ol>");
                    in_ol = true;
                }
                let num_prefix: String = label.chars().take_while(|c| c.is_ascii_digit()).collect();
                if let Ok(val) = num_prefix.parse::<u32>() {
                    cur.push_str(&format!(
                        "<li value='{}'>{}</li>",
                        val,
                        render_inline_spans_html(&spans)
                    ));
                } else {
                    cur.push_str("<li>");
                    cur.push_str(&render_inline_spans_html(&spans));
                    cur.push_str("</li>");
                }
            }
            TextBlockItem::Blockquote { spans } => {
                close_lists(cur, &mut in_ul, &mut in_ol);
                cur.push_str("<blockquote>");
                cur.push_str(&render_inline_spans_html(&spans));
                cur.push_str("</blockquote>");
            }
            TextBlockItem::HorizontalRule => {
                close_lists(cur, &mut in_ul, &mut in_ol);
                cur.push_str("<hr />");
            }
            TextBlockItem::ColumnBreak => {
                close_lists(cur, &mut in_ul, &mut in_ol);
                sections.push(String::new());
            }
        }
    }
    if let Some(cur) = sections.last_mut() {
        close_lists(cur, &mut in_ul, &mut in_ol);
    }

    if sections.len() > 1 {
        let mut combined = String::from("<div class='tbPreviewManualCols'>");
        for sec in sections {
            combined.push_str("<div class='tbPreviewManualCol'>");
            combined.push_str(&sec);
            combined.push_str("</div>");
        }
        combined.push_str("</div>");
        combined
    } else {
        sections.into_iter().next().unwrap_or_default()
    }
}

/// Normalize fetched Wikipedia / Grokipedia text into clean collector Markdown.
fn normalize_imported_wiki_markdown(
    topic: &str,
    raw_content: &str,
    source: &ContentSource,
) -> String {
    let display_topic = topic.replace(['-', '_'], " ").trim().to_string();
    let mut out_lines: Vec<String> = Vec::new();
    let mut has_h1 = false;

    for raw_line in raw_content.lines() {
        let trimmed = raw_line.trim();
        if trimmed.is_empty() {
            if !out_lines.last().is_some_and(|l| l.is_empty()) {
                out_lines.push(String::new());
            }
            continue;
        }
        if trimmed.starts_with('#') {
            let hashes = trimmed.chars().take_while(|&c| c == '#').count();
            let rest = trimmed[hashes..].trim();
            if rest.is_empty() {
                continue;
            }
            // Clamp h4-h6 to h3 (supported by native_pdf::text_block)
            let level = hashes.clamp(1, 3);
            if level == 1 {
                has_h1 = true;
            }
            out_lines.push(format!("{} {}", "#".repeat(level), rest));
        } else {
            out_lines.push(trimmed.to_string());
        }
    }

    while out_lines.last().is_some_and(|l| l.is_empty()) {
        out_lines.pop();
    }

    let mut body = if !has_h1 && !display_topic.is_empty() {
        let mut prefixed = vec![
            format!("# Postal History of {}", display_topic),
            String::new(),
        ];
        prefixed.extend(out_lines);
        prefixed.join("\n")
    } else {
        out_lines.join("\n")
    };

    // Always include standard source & license attribution (idempotent)
    let lower = body.to_ascii_lowercase();
    if !lower.contains("cc by-sa 4.0") && !lower.contains("xai community license") {
        let attr = crate::wikipedia::build_source_attribution_markdown(topic, source);
        if !body.trim().is_empty() {
            body.push_str("\n\n");
        }
        body.push_str(&attr);
    }
    body
}

fn cache_wikipedia_entry(
    cache_db_path: &str,
    topic: &str,
    content: &str,
    source: &ContentSource,
) -> Result<(), String> {
    let conn = Connection::open(cache_db_path)
        .map_err(|e| format!("Failed opening cache DB '{cache_db_path}': {e}"))?;
    conn.execute(
        "CREATE TABLE IF NOT EXISTS wikipedia_content (
            id INTEGER PRIMARY KEY,
            topic TEXT UNIQUE,
            content TEXT,
            source TEXT,
            fetched_at DATETIME DEFAULT CURRENT_TIMESTAMP
        )",
        [],
    )
    .map_err(|e| format!("Failed preparing wikipedia_content table: {e}"))?;
    conn.execute(
        "INSERT OR REPLACE INTO wikipedia_content (topic, content, source) VALUES (?1, ?2, ?3)",
        params![topic, content, source.as_str()],
    )
    .map_err(|e| format!("Failed caching Wikipedia/Grokipedia entry: {e}"))?;
    Ok(())
}

fn fetch_wiki_on_worker_thread(
    topic: String,
    source_pref: String,
) -> Result<(String, ContentSource), String> {
    let handle = std::thread::spawn(move || -> Result<(String, ContentSource), String> {
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .map_err(|e| format!("Failed creating async runtime for fetch: {e}"))?;
        let fetcher = crate::stampworld::fetch::ReqwestFetcher::new_for_api();

        rt.block_on(async move {
            match source_pref.as_str() {
                "wikipedia" => {
                    match crate::wikipedia::fetch_wikipedia_content(&topic, &fetcher).await {
                        Ok(content) => Ok((content, ContentSource::Wikipedia)),
                        Err(wiki_err) => {
                            match crate::wikipedia::fetch_grokipedia_content(&topic, &fetcher).await
                            {
                                Ok(content) => Ok((content, ContentSource::Grokipedia)),
                                Err(grok_err) => Err(format!(
                                    "Wikipedia fetch failed ({wiki_err}); Grokipedia fallback also failed ({grok_err})"
                                )),
                            }
                        }
                    }
                }
                _ => match crate::wikipedia::fetch_grokipedia_content(&topic, &fetcher).await {
                    Ok(content) => Ok((content, ContentSource::Grokipedia)),
                    Err(grok_err) => {
                        match crate::wikipedia::fetch_wikipedia_content(&topic, &fetcher).await {
                            Ok(content) => Ok((content, ContentSource::Wikipedia)),
                            Err(wiki_err) => Err(format!(
                                "Grokipedia fetch failed ({grok_err}); Wikipedia fallback also failed ({wiki_err})"
                            )),
                        }
                    }
                },
            }
        })
    });

    handle
        .join()
        .map_err(|_| "Wikipedia/Grokipedia fetch worker thread panicked".to_string())?
}

fn import_wikipedia_content(
    topic: &str,
    source_pref: &str,
    force_refresh: bool,
    cache_db_path: &str,
) -> Result<(String, ContentSource, bool), String> {
    let pref = source_pref.trim().to_ascii_lowercase();
    if !force_refresh
        && let Ok(Some((cached_content, cached_source))) =
            crate::wikipedia::get_cached_content(topic, cache_db_path)
    {
        let matches_pref = match pref.as_str() {
            "wikipedia" => matches!(cached_source, ContentSource::Wikipedia),
            "grokipedia" => matches!(cached_source, ContentSource::Grokipedia),
            _ => true,
        };
        let trimmed_cache = cached_content.trim();
        let is_redirect_stub = trimmed_cache
            .to_ascii_lowercase()
            .starts_with("redirect to:")
            && trimmed_cache.len() < 160;
        if matches_pref && !trimmed_cache.is_empty() && !is_redirect_stub {
            return Ok((cached_content, cached_source, true));
        }
    }

    let (fetched, source) = fetch_wiki_on_worker_thread(topic.to_string(), pref)?;
    let _ = cache_wikipedia_entry(cache_db_path, topic, &fetched, &source);
    Ok((fetched, source, false))
}

struct DryRunPreviewResult {
    page_count: usize,
    warnings: Vec<String>,
    header_options: String,
    preview_html: String,
    pdf_bytes: Vec<u8>,
}

/// Build a self-contained US Letter (or configured page size) `.stampalbum` preview script
/// and dry-run render it via `native_pdf::albumeasy::render`.
fn dry_run_preview_text_block(
    album_name: &str,
    req: &PreviewTextBlockRequest,
) -> Result<DryRunPreviewResult, String> {
    req.style.validate()?;
    let header_options = req.style.to_header_options();
    let parsed_opts = parse_header_options(&header_options, NamedColour::from_rgb(0, 0, 0))?;

    let mut warnings: Vec<String> = Vec::new();
    if req.body_markdown.trim().is_empty() {
        warnings.push("Text block body is currently empty.".to_string());
    }
    if matches!(req.anchor_type.trim(), "series_above" | "series_below")
        && req.anchor_key.trim().is_empty()
    {
        warnings.push(
            "Select a Series in the Series / Year Anchor picker before saving this series note."
                .to_string(),
        );
    }
    if req.style.column_flow.eq_ignore_ascii_case("manual")
        && parsed_opts.column_ratios.len() > 1
        && !req
            .body_markdown
            .lines()
            .any(|l| l.trim().eq_ignore_ascii_case(":::column"))
    {
        warnings.push(
            "Column Flow is set to Manual, but no `:::column` split marker was found in the text."
                .to_string(),
        );
    }
    if parsed_opts.column_ratios.len() > 2 {
        warnings.push(
            "Note: 3-column layouts render in full 3-column Native PDF (.stampalbum), while legacy AlbumEasy .txt export falls back to single column."
                .to_string(),
        );
    }
    if parsed_opts.box_border_mm > 0.0 || parsed_opts.box_fill.is_some() {
        // Informative only if callout box is used — not a warning, no-op.
    }

    let cfg = crate::config::load_effective_config("config.toml");
    let page_w = f64::from(cfg.album_page_width_mm.unwrap_or(215.9));
    let page_h = f64::from(cfg.album_page_height_mm.unwrap_or(279.4));
    let margin_l = f64::from(cfg.page_left_margin_mm.unwrap_or(18.0));
    let margin_r = f64::from(cfg.page_right_margin_mm.unwrap_or(14.0));
    let margin_t = f64::from(cfg.page_top_margin_mm.unwrap_or(16.0));
    let margin_b = f64::from(cfg.page_bottom_margin_mm.unwrap_or(16.0));

    let safe_title = if req.title.trim().is_empty() {
        format!("{} — Text Block Preview", album_name)
    } else {
        req.title.trim().replace('"', "'")
    };

    let mut script = String::new();
    script.push_str("STAMPALBUM 1\n");
    script.push_str(&format!("ALBUM_TITLE (\"{}\")\n", safe_title));
    script.push_str(&format!("NATIVE_PAGE_SIZE ({:.2} {:.2})\n", page_w, page_h));
    script.push_str(&format!(
        "NATIVE_PAGE_MARGINS ({:.2} {:.2} {:.2} {:.2})\n",
        margin_l, margin_r, margin_t, margin_b
    ));
    script.push_str("NATIVE_PAGE_BORDER (0.5 0.1 0.8)\n");
    script.push_str("NATIVE_PAGE_SPACING (5.0 5.0)\n");
    script.push_str("NATIVE_PAGE_START\n");
    script.push_str(&format!("NATIVE_TEXT_BLOCK_START ({})\n", header_options));
    for line in req.body_markdown.lines() {
        if line
            .trim_start()
            .to_ascii_uppercase()
            .starts_with("NATIVE_TEXT_BLOCK_END")
        {
            script.push('\\');
        }
        script.push_str(line);
        script.push('\n');
    }
    script.push_str("NATIVE_TEXT_BLOCK_END\n");

    let seq = PREVIEW_SEQ.fetch_add(1, Ordering::SeqCst);
    let temp_pdf = std::env::temp_dir().join(format!(
        "sag2_text_block_preview_{}_{}.pdf",
        std::process::id(),
        seq
    ));

    let render_res = crate::native_pdf::albumeasy::render(&script, Path::new("."), &temp_pdf);
    let (page_count, pdf_bytes) = match render_res {
        Ok(pages) => {
            let bytes = fs::read(&temp_pdf)
                .map_err(|e| format!("Failed reading rendered preview PDF: {e}"))?;
            let _ = fs::remove_file(&temp_pdf);
            (pages, bytes)
        }
        Err(err) => {
            let _ = fs::remove_file(&temp_pdf);
            return Err(format!("Native PDF preview render failed: {err}"));
        }
    };

    let preview_html = render_text_block_preview_html(&req.body_markdown, &req.style);
    Ok(DryRunPreviewResult {
        page_count,
        warnings,
        header_options,
        preview_html,
        pdf_bytes,
    })
}

/// Dispatch `/api/text-blocks*` Review UI requests.
/// Returns `None` if handled, or `Some(request)` if the route belongs elsewhere.
pub(super) fn handle_text_blocks_request(
    mut request: tiny_http::Request,
    conn: &Connection,
    album_name: &str,
    _db_path: &str,
) -> Option<tiny_http::Request> {
    let method = request.method().clone();
    let req_url = request.url().to_string();
    let path_only = req_url.split('?').next().unwrap_or(&req_url);

    if !path_only.starts_with("/api/text-blocks") {
        return Some(request);
    }

    if method == Method::Get && path_only == "/api/text-blocks" {
        match build_list_payload(conn, album_name) {
            Ok(payload) => respond_json(request, 200, payload),
            Err(err) => respond_json(request, 500, json!({ "ok": false, "error": err })),
        }
        return None;
    }

    if method == Method::Get && path_only == "/api/text-blocks/preview-pdf" {
        let bytes_opt = last_preview_pdf_slot()
            .lock()
            .ok()
            .and_then(|guard| guard.clone());
        match bytes_opt {
            Some(bytes) if !bytes.is_empty() => {
                let mut resp = Response::from_data(bytes);
                if let Ok(h) = Header::from_bytes(&b"Content-Type"[..], &b"application/pdf"[..]) {
                    resp = resp.with_header(h);
                }
                if let Ok(h) = Header::from_bytes(
                    &b"Content-Disposition"[..],
                    &b"inline; filename=\"text-block-preview.pdf\""[..],
                ) {
                    resp = resp.with_header(h);
                }
                if let Ok(h) = Header::from_bytes(&b"Cache-Control"[..], &b"no-store"[..]) {
                    resp = resp.with_header(h);
                }
                let _ = respond_secure(request, resp);
            }
            _ => {
                respond_json(
                    request,
                    404,
                    json!({
                        "ok": false,
                        "error": "No preview PDF rendered yet. Click 'Test Render Page' first."
                    }),
                );
            }
        }
        return None;
    }

    if method == Method::Post && path_only == "/api/text-blocks/save" {
        let mut block: AlbumTextBlock = match read_json_body(&mut request) {
            Ok(b) => b,
            Err(err) => {
                respond_json(request, 400, json!({ "ok": false, "error": err }));
                return None;
            }
        };
        if block.country.trim().is_empty() {
            block.country = album_name.to_string();
        }
        match save_text_block(conn, &block) {
            Ok(saved) => {
                let list_payload = build_list_payload(conn, album_name).unwrap_or_else(
                    |_| json!({ "blocks": [], "enabled_count": 0, "table_ready": true }),
                );
                log_runtime_event(&format!(
                    "Review UI: saved text block '{}' ({}, id={:?}) for '{}'",
                    saved.title, saved.anchor_type, saved.id, album_name
                ));
                respond_json(
                    request,
                    200,
                    json!({
                        "ok": true,
                        "block": saved,
                        "blocks": list_payload["blocks"],
                        "enabled_count": list_payload["enabled_count"],
                        "table_ready": true,
                    }),
                );
            }
            Err(err) => {
                respond_json(request, 400, json!({ "ok": false, "error": err }));
            }
        }
        return None;
    }

    if method == Method::Post && path_only == "/api/text-blocks/delete" {
        let req: DeleteTextBlockRequest = match read_json_body(&mut request) {
            Ok(r) => r,
            Err(err) => {
                respond_json(request, 400, json!({ "ok": false, "error": err }));
                return None;
            }
        };
        match delete_text_block(conn, req.id) {
            Ok(deleted) => {
                let list_payload = build_list_payload(conn, album_name).unwrap_or_else(
                    |_| json!({ "blocks": [], "enabled_count": 0, "table_ready": true }),
                );
                log_runtime_event(&format!(
                    "Review UI: deleted text block id={} (rows={}) for '{}'",
                    req.id, deleted, album_name
                ));
                respond_json(
                    request,
                    200,
                    json!({
                        "ok": true,
                        "deleted": deleted,
                        "blocks": list_payload["blocks"],
                        "enabled_count": list_payload["enabled_count"],
                    }),
                );
            }
            Err(err) => {
                respond_json(
                    request,
                    500,
                    json!({ "ok": false, "error": format!("Delete failed: {err}") }),
                );
            }
        }
        return None;
    }

    if method == Method::Post && path_only == "/api/text-blocks/reorder" {
        let req: ReorderTextBlockRequest = match read_json_body(&mut request) {
            Ok(r) => r,
            Err(err) => {
                respond_json(request, 400, json!({ "ok": false, "error": err }));
                return None;
            }
        };
        match reorder_text_blocks(conn, &req.ordered_ids) {
            Ok(updated) => {
                let list_payload = build_list_payload(conn, album_name).unwrap_or_else(
                    |_| json!({ "blocks": [], "enabled_count": 0, "table_ready": true }),
                );
                respond_json(
                    request,
                    200,
                    json!({
                        "ok": true,
                        "updated": updated,
                        "blocks": list_payload["blocks"],
                        "enabled_count": list_payload["enabled_count"],
                    }),
                );
            }
            Err(err) => {
                respond_json(
                    request,
                    500,
                    json!({ "ok": false, "error": format!("Reorder failed: {err}") }),
                );
            }
        }
        return None;
    }

    if method == Method::Post && path_only == "/api/text-blocks/import-wikipedia" {
        let req: ImportWikipediaRequest = match read_json_body(&mut request) {
            Ok(r) => r,
            Err(err) => {
                respond_json(request, 400, json!({ "ok": false, "error": err }));
                return None;
            }
        };
        let topic = req
            .topic
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or(album_name)
            .to_string();
        let source_pref = req.source_preference.unwrap_or_else(|| "auto".to_string());
        let cfg = crate::config::load_effective_config("config.toml");
        let cache_db_path = cfg
            .wikipedia_cache_db_path
            .as_deref()
            .unwrap_or("wikipedia_cache.db");

        match import_wikipedia_content(&topic, &source_pref, req.force_refresh, cache_db_path) {
            Ok((raw_content, source, cached)) => {
                let body_markdown = normalize_imported_wiki_markdown(&topic, &raw_content, &source);
                let display_topic = topic.replace(['-', '_'], " ");
                let title = format!("Postal History of {}", display_topic.trim());
                log_runtime_event(&format!(
                    "Review UI: imported {} content for '{}' (cached={})",
                    source.as_str(),
                    topic,
                    cached
                ));
                respond_json(
                    request,
                    200,
                    json!({
                        "ok": true,
                        "topic": topic,
                        "title": title,
                        "source": source.as_str(),
                        "cached": cached,
                        "body_markdown": body_markdown,
                    }),
                );
            }
            Err(err) => {
                respond_json(request, 502, json!({ "ok": false, "error": err }));
            }
        }
        return None;
    }

    if method == Method::Post && path_only == "/api/text-blocks/preview" {
        let req: PreviewTextBlockRequest = match read_json_body(&mut request) {
            Ok(r) => r,
            Err(err) => {
                respond_json(request, 400, json!({ "ok": false, "error": err }));
                return None;
            }
        };
        match dry_run_preview_text_block(album_name, &req) {
            Ok(DryRunPreviewResult {
                page_count,
                warnings,
                header_options,
                preview_html,
                pdf_bytes,
            }) => {
                if let Ok(mut guard) = last_preview_pdf_slot().lock() {
                    *guard = Some(pdf_bytes);
                }
                let seq = PREVIEW_SEQ.load(Ordering::SeqCst);
                respond_json(
                    request,
                    200,
                    json!({
                        "ok": true,
                        "page_count": page_count,
                        "warnings": warnings,
                        "header_options": header_options,
                        "preview_html": preview_html,
                        "preview_pdf_url": format!("/api/text-blocks/preview-pdf?t={}", seq),
                    }),
                );
            }
            Err(err) => {
                respond_json(request, 400, json!({ "ok": false, "error": err }));
            }
        }
        return None;
    }

    respond_json(
        request,
        405,
        json!({ "ok": false, "error": "Unsupported method or route for /api/text-blocks" }),
    );
    None
}

#[cfg(test)]
#[path = "text_blocks_api_tests.rs"]
mod tests;
