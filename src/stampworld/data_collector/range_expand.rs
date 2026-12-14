//! Grouped-range expansion (`"1067-1068"`) into detail-fetched rows or
//! placeholder stamp entries.

use super::persistence::{ensure_sw_catalog_code, insert_placeholder_and_record};
use super::row_extract::{
    GROUP_URL_RE, STAMP_TR_SELECTOR, baseline_description_and_issued, extract_day_month,
    extract_row_year, flatten_row_cells,
};
use log::{debug, error, info};
use rusqlite::Connection;
use scraper::{ElementRef, Html};
use std::collections::HashSet;

/// Context for handling a grouped-range row token such as `"1067-1068"`.
pub(super) struct GroupedRangeContext<'a> {
    pub fetcher: &'a dyn crate::stampworld::fetch::Fetcher,
    pub conn: &'a Connection,
    pub content_div: &'a ElementRef<'a>,
    pub tds: &'a [ElementRef<'a>],
    pub sg_number: &'a str,
    pub description: &'a str,
    pub block_year_int: i32,
    pub site_name: &'a str,
    pub series_desc: &'a str,
    pub expand_mode: Option<&'a str>,
    pub emit_row_diag: bool,
    pub month_number: &'a dyn Fn(&str) -> String,
}

/// Processes a grouped-range row (e.g. `"1067-1068"`), expanding it via
/// `"detail_fetch"` or `"placeholders"` when configured, or skipping it.
pub(super) async fn handle_grouped_range(
    ctx: GroupedRangeContext<'_>,
    seen_stamps: &mut HashSet<String>,
    new_stamps_this_page: &mut i32,
    all_stamp_data: &mut Vec<String>,
) {
    let stamp_year = extract_row_year(ctx.tds, ctx.description, ctx.block_year_int);

    // Normalize common Unicode hyphen variants to ASCII
    let norm = ctx
        .sg_number
        .replace(['\u{2011}', '\u{2013}', '\u{2012}', '\u{2010}'], "-");
    if ctx.emit_row_diag {
        info!(
            "Encountered grouped-range token='{}' (normalized='{}')",
            ctx.sg_number, norm
        );
    }

    if let Some(expand) = ctx.expand_mode {
        let parts: Vec<&str> = norm
            .split('-')
            .map(|s| s.trim())
            .filter(|s| !s.is_empty())
            .collect();
        if parts.len() == 2
            && let (Ok(a), Ok(b)) = (parts[0].parse::<i32>(), parts[1].parse::<i32>())
        {
            let start = a.min(b);
            let end = a.max(b);

            if expand == "detail_fetch" {
                expand_range_detail_fetch(
                    &ctx,
                    start,
                    end,
                    stamp_year,
                    seen_stamps,
                    new_stamps_this_page,
                    all_stamp_data,
                )
                .await;
                return;
            } else if expand == "placeholders" {
                for n in start..=end {
                    let s = n.to_string();
                    insert_placeholder_and_record(
                        ctx.conn,
                        ctx.site_name,
                        ctx.series_desc,
                        stamp_year,
                        &s,
                        ctx.emit_row_diag,
                        "",
                        seen_stamps,
                        new_stamps_this_page,
                        all_stamp_data,
                    );
                }
                return;
            }
        }
    }

    if ctx.emit_row_diag {
        info!(
            "Skipping sg_number='{}' because it looks like a range/group",
            ctx.sg_number
        );
    }
}

async fn expand_range_detail_fetch(
    ctx: &GroupedRangeContext<'_>,
    start: i32,
    end: i32,
    stamp_year: i32,
    seen_stamps: &mut HashSet<String>,
    new_stamps_this_page: &mut i32,
    all_stamp_data: &mut Vec<String>,
) {
    let block_html = ctx.content_div.html();
    let maybe_group_base = GROUP_URL_RE
        .find(&block_html)
        .map(|m| m.as_str().to_string());

    let max_fetch_per_range: i32 = 50;
    let mut fetch_count: i32 = 0;

    for n in start..=end {
        let s = n.to_string();
        let keyp = format!("{}||{}||{}", ctx.site_name, ctx.series_desc, s);
        if seen_stamps.contains(&keyp) {
            continue;
        }

        if fetch_count >= max_fetch_per_range {
            debug!(
                "Reached per-range fetch limit {} for grouped-range {}-{}; inserting placeholders for remaining",
                max_fetch_per_range, start, end
            );
            for m in n..=end {
                let ms = m.to_string();
                insert_placeholder_and_record(
                    ctx.conn,
                    ctx.site_name,
                    ctx.series_desc,
                    stamp_year,
                    &ms,
                    false,
                    "fetch-limit",
                    seen_stamps,
                    new_stamps_this_page,
                    all_stamp_data,
                );
            }
            break;
        }

        let mut did_insert = false;
        if let Some(group_base) = maybe_group_base.as_deref() {
            let detail_url = format!("{}#{}", group_base.trim_end_matches('/'), s);
            debug!("Attempting detail fetch for {} -> {}", s, detail_url);
            if let Ok((_status, text)) = ctx.fetcher.fetch_text(&detail_url).await {
                did_insert = parse_and_insert_detail_row(
                    ctx,
                    &text,
                    &s,
                    &keyp,
                    stamp_year,
                    seen_stamps,
                    new_stamps_this_page,
                    all_stamp_data,
                );
                if did_insert {
                    fetch_count += 1;
                    continue;
                }
            } else {
                debug!("Detail fetch error for {}: fetch failed", detail_url);
            }
        }

        if !did_insert {
            insert_placeholder_and_record(
                ctx.conn,
                ctx.site_name,
                ctx.series_desc,
                stamp_year,
                &s,
                ctx.emit_row_diag,
                "fallback",
                seen_stamps,
                new_stamps_this_page,
                all_stamp_data,
            );
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn parse_and_insert_detail_row(
    ctx: &GroupedRangeContext<'_>,
    html_text: &str,
    target_sg: &str,
    keyp: &str,
    stamp_year: i32,
    seen_stamps: &mut HashSet<String>,
    new_stamps_this_page: &mut i32,
    all_stamp_data: &mut Vec<String>,
) -> bool {
    let doc = Html::parse_document(html_text);
    let anchor_id = format!("a_s_{}", target_sg);

    for tr_doc in doc.select(&STAMP_TR_SELECTOR) {
        if !(tr_doc.html().contains(&anchor_id)
            || tr_doc.text().collect::<String>().contains(target_sg))
        {
            continue;
        }

        let (_tds2, row_cells2) = flatten_row_cells(&tr_doc);
        if row_cells2.is_empty() {
            continue;
        }

        let sg_number_f = row_cells2
            .first()
            .map(|s| s.trim().to_string())
            .unwrap_or_default();
        let type_f = row_cells2.get(1).cloned().unwrap_or_default();
        let denomination_f = row_cells2.get(2).cloned().unwrap_or_default();
        let color_f = row_cells2.get(4).cloned().unwrap_or_default();
        let (description_f, _) = baseline_description_and_issued(&row_cells2);

        let joined_cells = row_cells2.join(" \n");
        let (month_f, day_f, month_num_f) =
            extract_day_month(std::iter::once(joined_cells.as_str()), ctx.month_number);

        let si = crate::db_utils::StampInsert {
            country: ctx.site_name.to_string(),
            series: ctx.series_desc.to_string(),
            year: stamp_year,
            month: month_f.clone(),
            month_num: month_num_f,
            day: day_f.clone(),
            sg_number: sg_number_f.clone(),
            type_: type_f.clone(),
            denomination: denomination_f,
            color: color_f,
            description: description_f.clone(),
            stamps_issued: String::new(),
            mint_condition: String::new(),
            unused: String::new(),
            used: String::new(),
            letter_fdc: String::new(),
            currency: String::new(),
            image_path: String::new(),
            remote_image_url: String::new(),
            original_image_url: String::new(),
            watermark: String::new(),
            design: String::new(),
            engraving: String::new(),
            perforation: String::new(),
            context: String::new(),
        };

        match crate::db_utils::insert_stamp_from_struct(ctx.conn, &si) {
            Ok(true) => {
                ensure_sw_catalog_code(
                    ctx.conn,
                    ctx.site_name,
                    ctx.series_desc,
                    stamp_year,
                    &sg_number_f,
                );
                if ctx.emit_row_diag {
                    info!(
                        "Detail-fetch inserted stamp {} {}",
                        ctx.series_desc, sg_number_f
                    );
                }
                seen_stamps.insert(keyp.to_string());
                *new_stamps_this_page += 1;
                all_stamp_data.push(format!(
                    "STAMP;{};{};{};{};{};{};{}",
                    stamp_year, month_f, day_f, ctx.series_desc, sg_number_f, type_f, description_f
                ));
                return true;
            }
            Ok(false) => {}
            Err(e) => {
                error!("Detail-fetch DB insert failed for {}: {}", sg_number_f, e);
            }
        }
        return false;
    }

    false
}
