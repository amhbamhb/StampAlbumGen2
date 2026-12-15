//! StampWorld data collection orchestrator.
//!
//! Coordinates page fetching, 404 slug fallbacks, HTML block/row extraction,
//! grouped-range expansion, image downloading, and SQLite persistence.

mod image_download;
mod persistence;
mod range_expand;
mod row_extract;
mod slug_fallback;

use crate::stampworld::parser::{
    compress_context, extract_block_metadata, normalize_stamps_issued,
};
use crate::types::ImageStatus;
use log::{debug, error, info};
use scraper::Html;
use std::collections::HashSet;

pub use row_extract::{DAY_MONTH_RE, GROUP_URL_RE, RANGE_RE, YEAR_RANGE_RE};

use image_download::download_and_canonicalize_image;
use persistence::{RawRowDisplayFields, persist_stamp_row, resolve_collector_db_path};
use range_expand::{GroupedRangeContext, handle_grouped_range};
use row_extract::{
    CONTENT_SELECTOR, STAMP_TR_SELECTOR, baseline_description_and_issued, extract_block_context,
    extract_day_month, extract_pricing_and_issued, extract_row_year, flatten_row_cells,
    select_row_image,
};
use slug_fallback::build_slug_fallback_urls;

/// Inputs for a StampWorld collection run.
pub struct CollectStampworldParams<'a> {
    pub sequencer: &'a mut i32,
    pub separator: &'a str,
    pub site_name: &'a str,
    pub images_directory: &'a str,
    pub month_number_fn: &'a dyn Fn(&str) -> String,
    pub downloader: &'a dyn Fn(&str, &str, bool) -> ImageStatus,
    pub base_url: &'a str,
    pub start_year: i32,
    pub end_year: i32,
    pub overwrite_images: bool,
    pub page_callback: Option<&'a dyn Fn(usize)>,
    pub max_pages: i32,
    pub stop_after_no_hits: i32,
}

/// Consolidated StampWorld collector implementing the key heuristics:
/// - Prefer images scoped to a stamp row; fall back to block/global images only when needed
/// - Stop after N consecutive pages that add zero new stamps (`stop_after_no_hits`)
/// - In-run dedupe using an in-memory HashSet keyed by `country||series||sg_number`
/// - Enforce requested year range strictly
pub async fn collect_stampworld_data_with_fetcher(
    fetcher: &dyn crate::stampworld::fetch::Fetcher,
    params: CollectStampworldParams<'_>,
) -> Vec<String> {
    let CollectStampworldParams {
        sequencer,
        separator: _separator,
        site_name,
        images_directory,
        month_number_fn: month_number,
        downloader: get_stampworld_image,
        base_url,
        start_year,
        end_year,
        overwrite_images,
        page_callback,
        max_pages,
        stop_after_no_hits,
    } = params;
    info!(
        "collect_stampworld_data called for {} base_url={} range={}..{}",
        site_name, base_url, start_year, end_year
    );

    let cfg = crate::config::load_config("config.toml");
    let emit_row_diag = cfg.detailed_page_fit_diagnostics.unwrap_or(false);

    let db_path = resolve_collector_db_path(images_directory, site_name);
    let conn = match crate::db_utils::init_db(&db_path) {
        Ok(c) => c,
        Err(e) => {
            error!("Failed to initialize DB {}: {}", db_path, e);
            return Vec::new();
        }
    };
    info!("Using DB at: {}", db_path);

    let mut all_stamp_data: Vec<String> = Vec::new();
    let mut done = false;
    let mut page_num: i32 = 1;
    let mut consecutive_no_hits: i32 = 0;
    let mut seen_stamps: HashSet<String> = HashSet::new();

    let mut working_base_url = base_url.to_string();
    let mut slug_variants: Vec<String> = Vec::new();

    while !done {
        if max_pages > 0 && page_num > max_pages {
            debug!("Reached max_pages={} stopping", max_pages);
            break;
        }

        let url = format!("{}{}", working_base_url, page_num);
        info!("Request URL: {}", url);

        let extract_file = crate::stampworld::state::EXTRACT_FILE_NAME
            .lock()
            .map(|s| s.clone())
            .unwrap_or_default();

        let (status, body) = if !extract_file.is_empty() && page_num == 1 {
            match std::fs::read_to_string(&extract_file) {
                Ok(contents) => (reqwest::StatusCode::OK, contents),
                Err(e) => {
                    error!("Failed to read extract file {}: {}", extract_file, e);
                    break;
                }
            }
        } else {
            match fetcher.fetch_text(&url).await {
                Ok((s, b)) => (s, b),
                Err(e) => {
                    error!("Problem retrieving page {}: {}", url, e);
                    break;
                }
            }
        };

        if status.as_u16() == 404 && page_num == 1 {
            if slug_variants.is_empty() {
                slug_variants = build_slug_fallback_urls(site_name, start_year, end_year);
            }
            if !slug_variants.is_empty() {
                let alt_base = slug_variants.remove(0);
                info!(
                    "Page 1 returned 404; retrying with slug-variant URL: {}",
                    alt_base
                );
                working_base_url = alt_base;
                page_num = 1;
                continue;
            }
        }

        if !extract_file.is_empty() && page_num == 1 {
            done = true;
        }
        if let Some(cb) = page_callback {
            cb(page_num as usize);
        }

        let document = Html::parse_document(&body);
        let mut new_stamps_this_page: i32 = 0;
        let content_blocks: Vec<_> = document.select(&CONTENT_SELECTOR).collect();
        info!(
            "Found {} content blocks on page {}",
            content_blocks.len(),
            page_num
        );

        for (block_idx, content_div) in content_blocks.into_iter().enumerate() {
            let block = extract_block_context(&content_div);

            if block.block_year_int > 0 && block.block_year_int > end_year + 10 {
                debug!(
                    "Block year {} significantly > endYear {} — stopping",
                    block.block_year_int, end_year
                );
                done = true;
                break;
            }

            let mut image_idx = 0usize;
            let rows: Vec<_> = content_div.select(&STAMP_TR_SELECTOR).collect();
            info!(
                "Block {} has {} table rows matching selector",
                block_idx,
                rows.len()
            );
            if let Some(first_row) = rows.first() {
                let sample_snippet: String = first_row.inner_html().chars().take(300).collect();
                debug!("Block {} first row snippet: {}", block_idx, sample_snippet);
            }

            let (month, day, month_num) = extract_day_month(
                block.deduped_details.iter().map(String::as_str),
                month_number,
            );
            let (watermark, design, engraving, perforation) =
                extract_block_metadata(&block.deduped_details);
            let raw_context = block
                .deduped_details
                .iter()
                .filter(|l| !l.trim().is_empty() && l.trim() != "\u{200b}")
                .map(|s| s.as_str())
                .collect::<Vec<_>>()
                .join(" | ");
            let cleaned_context_details = compress_context(&raw_context, 1024);

            for (ridx, tr) in rows.into_iter().enumerate() {
                let (tds, row_cells) = flatten_row_cells(&tr);
                if row_cells.is_empty() {
                    if emit_row_diag {
                        info!("Block {} Row {} skipped: empty row_cells", block_idx, ridx);
                    }
                    continue;
                }
                if ridx < 3 {
                    if emit_row_diag {
                        info!(
                            "Block {} Row {} cells sample: {:?}",
                            block_idx, ridx, row_cells
                        );
                    } else {
                        debug!(
                            "Block {} Row {} cells sample: {:?}",
                            block_idx, ridx, row_cells
                        );
                    }
                }

                let sg_number = row_cells
                    .first()
                    .map(|s| s.trim().to_string())
                    .unwrap_or_default();
                debug!(
                    "Processing row with sg_number: '{}', cells: {}",
                    sg_number,
                    row_cells.len()
                );

                let (description, baseline_stamps_issued) =
                    baseline_description_and_issued(&row_cells);

                if RANGE_RE.is_match(&sg_number) {
                    handle_grouped_range(
                        GroupedRangeContext {
                            fetcher,
                            conn: &conn,
                            content_div: &content_div,
                            tds: &tds,
                            sg_number: &sg_number,
                            description: &description,
                            block_year_int: block.block_year_int,
                            site_name,
                            series_desc: &block.series_desc,
                            expand_mode: cfg.expand_grouped_ranges.as_deref(),
                            emit_row_diag,
                            month_number,
                        },
                        &mut seen_stamps,
                        &mut new_stamps_this_page,
                        &mut all_stamp_data,
                    )
                    .await;
                    continue;
                }

                let type_ = row_cells.get(1).cloned().unwrap_or_default();
                let denomination = row_cells.get(2).cloned().unwrap_or_default();
                let color = row_cells.get(4).cloned().unwrap_or_default();

                let (selected_image_url, _selected_alt) =
                    select_row_image(&tr, &block.global_images, &mut image_idx);

                let stamp_year = extract_row_year(&tds, &description, block.block_year_int);
                if stamp_year < start_year {
                    if emit_row_diag {
                        info!(
                            "Skipping {}: year {} < start_year {}",
                            sg_number, stamp_year, start_year
                        );
                    } else {
                        debug!("Skipping {}: year {} < start", sg_number, stamp_year);
                    }
                    continue;
                }
                if stamp_year > end_year {
                    if emit_row_diag {
                        info!(
                            "Skipping {}: year {} > end_year {}",
                            sg_number, stamp_year, end_year
                        );
                    } else {
                        debug!(
                            "Skipping {}: year {} > endYear {}",
                            sg_number, stamp_year, end_year
                        );
                    }
                    continue;
                }

                let mut series_name = if !block.series_desc.is_empty() {
                    block.series_desc.clone()
                } else {
                    description.clone()
                };
                if series_name.is_empty() {
                    series_name = site_name.to_string();
                    debug!("Using site_name as fallback: '{}'", series_name);
                }
                debug!(
                    "series_name set to: '{}' (series_desc: '{}', description: '{}')",
                    series_name, block.series_desc, description
                );

                let key = format!("{}||{}||{}", site_name, series_name, sg_number);
                if seen_stamps.contains(&key) {
                    if emit_row_diag {
                        info!("Duplicate in-run stamp skipped: {}", key);
                    } else {
                        debug!("Duplicate in-run stamp skipped: {}", key);
                    }
                    continue;
                }

                let resolved_img = download_and_canonicalize_image(
                    &selected_image_url,
                    &sg_number,
                    images_directory,
                    overwrite_images,
                    get_stampworld_image,
                );

                let pricing = extract_pricing_and_issued(
                    &tr,
                    &tds,
                    &block,
                    &block.series_desc,
                    &sg_number,
                    baseline_stamps_issued,
                );
                let stamps_issued_norm = normalize_stamps_issued(&pricing.stamps_issued);

                let si = crate::db_utils::StampInsert {
                    country: site_name.to_string(),
                    series: series_name,
                    year: stamp_year,
                    month: month.clone(),
                    month_num: month_num.clone(),
                    day: day.clone(),
                    sg_number,
                    type_,
                    denomination,
                    color,
                    description,
                    stamps_issued: stamps_issued_norm,
                    mint_condition: pricing.mint_condition.clone(),
                    unused: pricing.unused.clone(),
                    used: pricing.used.clone(),
                    letter_fdc: pricing.letter_fdc.clone(),
                    currency: pricing.currency_norm,
                    image_path: resolved_img.local_image_path,
                    remote_image_url: resolved_img.remote_image_url,
                    original_image_url: resolved_img.original_image_url,
                    watermark: watermark.clone(),
                    design: design.clone(),
                    engraving: engraving.clone(),
                    perforation: perforation.clone(),
                    context: cleaned_context_details.clone(),
                };
                let raw_display = RawRowDisplayFields {
                    stamps_issued: &pricing.stamps_issued,
                    mint_condition: &pricing.mint_condition,
                    unused: &pricing.unused,
                    used: &pricing.used,
                    letter_fdc: &pricing.letter_fdc,
                    currency: &pricing.raw_currency,
                };
                persist_stamp_row(
                    &conn,
                    &si,
                    &raw_display,
                    &key,
                    overwrite_images,
                    &mut seen_stamps,
                    &mut new_stamps_this_page,
                    &mut all_stamp_data,
                );

                if *sequencer < 0 {
                    *sequencer = 0;
                }
            }

            if done {
                break;
            }
        }

        if new_stamps_this_page == 0 {
            consecutive_no_hits += 1;
        } else {
            consecutive_no_hits = 0;
        }
        if stop_after_no_hits > 0 && consecutive_no_hits >= stop_after_no_hits {
            debug!(
                "Stopping due to {} consecutive pages with no new stamps",
                consecutive_no_hits
            );
            break;
        }

        if done {
            break;
        }
        page_num += 1;
    }

    debug!("Total stamp data lines collected: {}", all_stamp_data.len());
    all_stamp_data
}

/// Backwards-compatible wrapper which constructs the default `ReqwestFetcher` and
/// calls the injected-fetcher implementation. Callers that wish to inject a
/// test double should call [`collect_stampworld_data_with_fetcher`] directly.
pub async fn collect_stampworld_data(params: CollectStampworldParams<'_>) -> Vec<String> {
    info!("stampworld::collect_stampworld_data wrapper invoked");
    let fetcher = crate::stampworld::fetch::ReqwestFetcher::new();
    collect_stampworld_data_with_fetcher(&fetcher, params).await
}

#[cfg(test)]
mod tests;
