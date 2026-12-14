//! US 1847us.com page collector orchestrator.

mod db_sync;
mod liberty;
mod parsers;

use log::{error, info};
use reqwest::blocking::Client;
use rusqlite::Connection;
use scraper::Html;
use std::error::Error;

pub use db_sync::sync_us1847_to_stamps;

use db_sync::download_stamp_images;
use liberty::parse_liberty_issue_stamp;
use parsers::{
    AIRMAIL_RATE_RE, DOMESTIC_RATE_RE, H1_SELECTOR, LANDSCAPE_RE, P_SELECTOR, PM_RE, PORTRAIT_RE,
    POSTCARD_RATE_RE, PRESIDENT_RE, parse_html_tables,
};

#[derive(Debug, Clone, Default)]
pub(super) struct StampInfo {
    pub scott_number: String,
    pub denomination: String,
    pub name: String,
    pub color: String,
    pub place_issued: String,
    pub issue_date: String,
    pub quantity_issued: String,
    pub designer: String,
    pub vignette: String,
    pub frame: String,
    pub lettering: String,
    pub engraver: String,
    pub image_url: String,
    pub printer: String,
    pub perforation: String,
    pub printing_details: String,
    pub tagging: String,
    pub collectible_varieties: String,
    pub usage: String,
    pub description: String,
    pub stamp_type: String,
    pub design_size: String,
}

/// Run-wide options passed to [`process_1847us_page`] and its helpers.
pub struct Us1847PageOptions<'a> {
    pub site_name: &'a str,
    pub start_year: i32,
    pub end_year: i32,
    pub image_path: &'a str,
    pub overwrite_images: bool,
}

#[derive(Default)]
struct SeriesPageMeta {
    title: String,
    description: String,
    president: String,
    postmaster_general: String,
    domestic_letter_rate: String,
    postcard_rate: String,
    airmail_rate: String,
    printing_info: String,
    tagging_info: String,
    size_info: String,
    design_size_portrait: String,
    design_size_landscape: String,
}

fn extract_series_page_meta(document: &Html) -> SeriesPageMeta {
    let title = document
        .select(&H1_SELECTOR)
        .next()
        .map(|h| h.text().collect::<String>().trim().to_string())
        .unwrap_or_else(|| "Unknown Series".to_string());

    let mut meta = SeriesPageMeta {
        title,
        ..SeriesPageMeta::default()
    };

    for p in document.select(&P_SELECTOR) {
        let text = p.text().collect::<String>();
        let lower = text.to_lowercase();

        if lower.contains("president:")
            && let Some(cap) = PRESIDENT_RE.captures(&text)
        {
            meta.president = cap
                .get(1)
                .map(|m| m.as_str().trim())
                .unwrap_or("")
                .to_string();
        }
        if lower.contains("postmaster general:")
            && let Some(cap) = PM_RE.captures(&text)
        {
            meta.postmaster_general = cap
                .get(1)
                .map(|m| m.as_str().trim())
                .unwrap_or("")
                .to_string();
        }
        if lower.contains("domestic letter rate:")
            && let Some(cap) = DOMESTIC_RATE_RE.captures(&text)
        {
            meta.domestic_letter_rate = cap
                .get(1)
                .map(|m| m.as_str().trim())
                .unwrap_or("")
                .to_string();
        }
        if lower.contains("postcard rate:")
            && let Some(cap) = POSTCARD_RATE_RE.captures(&text)
        {
            meta.postcard_rate = cap
                .get(1)
                .map(|m| m.as_str().trim())
                .unwrap_or("")
                .to_string();
        }
        if (lower.contains("air mail rate:") || lower.contains("airmail rate:"))
            && let Some(cap) = AIRMAIL_RATE_RE.captures(&text)
        {
            meta.airmail_rate = cap
                .get(1)
                .map(|m| m.as_str().trim())
                .unwrap_or("")
                .to_string();
        }

        if lower.contains("bureau of engraving") || lower.contains("printing") {
            meta.printing_info = text.trim().to_string();
        } else if lower.contains("tagging") || lower.contains("tagged") {
            meta.tagging_info = text.trim().to_string();
        } else if lower.contains("size") || lower.contains("design size") {
            meta.size_info = text.trim().to_string();
            if lower.contains("portrait stamps")
                && let Some(cap) = PORTRAIT_RE.captures(&text)
            {
                meta.design_size_portrait = cap
                    .get(1)
                    .map(|m| m.as_str().trim())
                    .unwrap_or("")
                    .to_string();
            }
            if lower.contains("landscape stamps")
                && let Some(cap) = LANDSCAPE_RE.captures(&text)
            {
                meta.design_size_landscape = cap
                    .get(1)
                    .map(|m| m.as_str().trim())
                    .unwrap_or("")
                    .to_string();
            }
        } else if meta.description.is_empty()
            && text.len() > 50
            && !text.contains("President:")
            && !text.contains("Postmaster")
        {
            meta.description = text.trim().to_string();
        }
    }

    meta
}

pub fn process_1847us_page(
    client: &Client,
    conn: &Connection,
    url: &str,
    opts: &Us1847PageOptions<'_>,
) -> Result<usize, Box<dyn Error>> {
    let image_path = opts.image_path;
    let overwrite_images = opts.overwrite_images;
    info!("Processing 1847us page: {}", url);

    let resp = client.get(url).send()?;
    let status = resp.status();
    if !status.is_success() {
        return Err(format!("HTTP error: {}", status).into());
    }

    let body = resp.text()?;
    let document = Html::parse_document(&body);
    let meta = extract_series_page_meta(&document);
    info!("Extracted series title: {}", meta.title);

    let series_id = conn
        .query_row(
            "INSERT OR IGNORE INTO us1847_series (series_name, series_url, description, president, postmaster_general, domestic_letter_rate, postcard_rate, airmail_rate, printing_info, tagging_info, size_info, design_size_portrait, design_size_landscape) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?) RETURNING id",
            rusqlite::params![
                meta.title,
                url,
                meta.description,
                meta.president,
                meta.postmaster_general,
                meta.domestic_letter_rate,
                meta.postcard_rate,
                meta.airmail_rate,
                meta.printing_info,
                meta.tagging_info,
                meta.size_info,
                meta.design_size_portrait,
                meta.design_size_landscape
            ],
            |row| row.get::<_, i64>(0),
        )
        .unwrap_or_else(|insert_err| {
            error!("INSERT failed: {}", insert_err);
            error!("Attempting SELECT fallback with URL: {}", url);
            error!("Series title: {}", meta.title);
            conn.query_row(
                "SELECT id FROM us1847_series WHERE series_url = ?",
                rusqlite::params![url],
                |row| row.get::<_, i64>(0),
            )
            .unwrap_or_else(|select_err| {
                error!("SELECT fallback also failed: {}", select_err);
                0
            })
        });

    if series_id == 0 {
        error!("Could not create or retrieve series for URL: {}", url);
        error!("Series name was: {}", meta.title);
        return Err("Failed to get or create series".into());
    }

    info!("Series ID: {}", series_id);

    let stamps_found = if url.contains("1954-liberty-issue") {
        info!("Detected Liberty Issue page, using specialized parser");
        parse_liberty_issue_stamp(&document, series_id, &meta.title, conn, url)?
    } else {
        parse_html_tables(client, conn, &document, series_id, &meta.title, opts)?
    };

    info!("Total stamps found: {}", stamps_found);

    if !image_path.is_empty() {
        download_stamp_images(
            client,
            conn,
            series_id,
            &meta.title,
            image_path,
            overwrite_images,
            url,
        )?;
    }

    sync_us1847_to_stamps(conn, series_id, &meta.title)?;
    Ok(stamps_found)
}

#[cfg(test)]
use db_sync::insert_stamp_if_not_exists;
#[cfg(test)]
use liberty::extract_design_size;
#[cfg(test)]
use parsers::{
    A_SELECTOR, CENT_DENOM_RE, COMMEM_DENOM_RE, COMMEM_SCOTT_RE, DATE_RE, H2_SELECTOR, H3_SELECTOR,
    IMG_SELECTOR, ORDINARY_DENOM_RE, ORDINARY_SCOTT_RE, QUANT_RE, SCOTT_IMG_SELECTOR, SCOTT_RE,
    TABLE_SELECTOR, TD_SELECTOR, TITLE_DENOM_RE, TR_SELECTOR, YEAR_RE, default_stamp_image_url,
    extract_year_from_text, parse_commemorative_line, parse_ordinary_stamp_line,
    parse_stamp_from_title_and_description, strip_glued_year_prefix,
};

#[cfg(test)]
mod tests;
