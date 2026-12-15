use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use rusqlite::Connection;

pub(super) fn cache_country_info(
    alpha: &str,
    html: &str,
) -> Result<(), Box<dyn std::error::Error>> {
    let db_dir = Path::new("flags");
    let _ = std::fs::create_dir_all(db_dir);
    let db_path = db_dir.join("countries.db");
    let conn = Connection::open(&db_path)?;
    conn.execute(
        "CREATE TABLE IF NOT EXISTS countries (
            alpha TEXT PRIMARY KEY,
            name TEXT,
            flag_url TEXT,
            coa_url TEXT,
            raw_html TEXT,
            fetched_at INTEGER
        )",
        [],
    )?;
    // Attempt to extract simple metadata from the HTML so we can store structured info
    let name = extract_country_name_from_nexperts_html(html).unwrap_or_else(|| alpha.to_string());
    let flag_url = extract_flag_from_nexperts_html(html, alpha);
    let coa_url = extract_coa_from_nexperts_html(html, alpha);
    let ts = SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs() as i64;
    conn.execute(
        "INSERT OR REPLACE INTO countries(alpha, name, flag_url, coa_url, raw_html, fetched_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        rusqlite::params![alpha, name, flag_url, coa_url, html, ts],
    )?;
    Ok(())
}

fn floor_utf8_boundary(s: &str, mut idx: usize) -> usize {
    idx = idx.min(s.len());
    while idx > 0 && !s.is_char_boundary(idx) {
        idx -= 1;
    }
    idx
}

fn ceil_utf8_boundary(s: &str, mut idx: usize) -> usize {
    idx = idx.min(s.len());
    while idx < s.len() && !s.is_char_boundary(idx) {
        idx += 1;
    }
    idx
}

fn extract_nexperts_asset_url(
    html: &str,
    kind: &str,
    alpha: &str,
    lookahead: usize,
    fallback_start_window: bool,
) -> Option<String> {
    for ext in ["png", "svg"] {
        let needle = format!("/{kind}/{alpha}.{ext}");
        if let Some(pos) = html.find(&needle) {
            let start = if fallback_start_window {
                Some(
                    html[..pos]
                        .rfind('"')
                        .unwrap_or_else(|| floor_utf8_boundary(html, pos.saturating_sub(64))),
                )
            } else {
                html[..pos].rfind('"')
            };
            if let Some(start) = start {
                let end = ceil_utf8_boundary(html, pos + needle.len() + lookahead);
                let snippet = &html[start..end];
                if let Some(url_start) = snippet.find("http") {
                    let url = &snippet[url_start..];
                    if let Some(endq) = url.find('"') {
                        return Some(url[..endq].to_string());
                    }
                }
            }
            return Some(format!("https://countries.nexperts.nl{needle}"));
        }
    }
    None
}

fn extract_flag_from_nexperts_html(html: &str, alpha: &str) -> Option<String> {
    extract_nexperts_asset_url(html, "flags", alpha, 64, false)
}

fn extract_country_name_from_nexperts_html(html: &str) -> Option<String> {
    // Try <title> or an <h1> entry
    if let Some(pos) = html.find("<title>")
        && let Some(end) = html[pos..].find("</title>")
    {
        let t = &html[pos + 7..pos + end];
        return Some(t.trim().to_string());
    }
    if let Some(pos) = html.find("<h1") {
        // find closing '>' then closing </h1>
        if let Some(start) = html[pos..].find('>')
            && let Some(end) = html[pos + start..].find("</h1>")
        {
            let t = &html[pos + start + 1..pos + start + end];
            return Some(t.trim().to_string());
        }
    }
    None
}

pub(super) fn extract_coa_from_nexperts_html(html: &str, alpha: &str) -> Option<String> {
    extract_nexperts_asset_url(html, "coa", alpha, 8, true)
}
