//! HTML block, table-header, row-cell, date, image, and pricing extraction
//! for StampWorld catalogue pages.

use crate::stampworld::parser::dedupe_details;
use log::debug;
use regex::Regex;
use scraper::{ElementRef, Selector};
use std::collections::HashMap;
use std::sync::LazyLock;

// Precompiled regexes and CSS selectors used across the StampWorld collector
pub static RANGE_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^\s*\d+\s*\p{Pd}\s*\d+\s*$").expect("invalid range regex"));

pub static DAY_MONTH_RE: LazyLock<Regex> = LazyLock::new(|| {
    // Matches "1. January", "12. Feb", " 3. März", case-insensitive, accepts Unicode letters and hyphens
    Regex::new(r"(?i)^\s*(\d{1,2})\.\s*([\p{L}\-]+)\s*$").expect("invalid day-month regex")
});

pub static YEAR_RANGE_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(\d{4})(?:\s*-\s*(\d{4}))?").expect("invalid year range regex"));

pub static GROUP_URL_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"https?://[^"']+/stamps/[^"']+/Postage[- ]stamps/g\d+/"#)
        .expect("invalid group url regex")
});

pub(super) static YEAR_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\b(?:18|19|20)\d{2}\b").expect("invalid year regex"));

pub(super) static CONTENT_SELECTOR: LazyLock<Selector> = LazyLock::new(|| {
    Selector::parse("div.container-fluid.content_table").expect("invalid content selector")
});
pub(super) static STAMP_TR_SELECTOR: LazyLock<Selector> =
    LazyLock::new(|| Selector::parse("tr.stamp_tr").expect("invalid stamp_tr selector"));
static P_SELECTOR: LazyLock<Selector> =
    LazyLock::new(|| Selector::parse("p").expect("invalid p selector"));
static TABLE_HEADER_A_SELECTOR: LazyLock<Selector> =
    LazyLock::new(|| Selector::parse(".table_header a").expect("invalid table_header selector"));
static IMAGES_CONTAINER_IMG_SELECTOR: LazyLock<Selector> = LazyLock::new(|| {
    Selector::parse(".images_container img").expect("invalid images_container selector")
});
static TABLE_SELECTOR: LazyLock<Selector> =
    LazyLock::new(|| Selector::parse("table").expect("invalid table selector"));
static THEAD_SELECTOR: LazyLock<Selector> =
    LazyLock::new(|| Selector::parse("thead").expect("invalid thead selector"));
pub(super) static TH_SELECTOR: LazyLock<Selector> =
    LazyLock::new(|| Selector::parse("th").expect("invalid th selector"));
pub(super) static TD_SELECTOR: LazyLock<Selector> =
    LazyLock::new(|| Selector::parse("td").expect("invalid td selector"));
static IMG_SELECTOR: LazyLock<Selector> =
    LazyLock::new(|| Selector::parse("img").expect("invalid img selector"));

/// Parsed block-level metadata extracted from one `div.container-fluid.content_table`.
pub(super) struct BlockContext {
    pub deduped_details: Vec<String>,
    pub block_year_int: i32,
    pub series_desc: String,
    pub global_images: Vec<(String, String)>,
    pub col_map: HashMap<String, usize>,
    pub header_texts: Vec<String>,
}

/// Extracted pricing & stamps-issued columns for a single stamp row.
pub(super) struct RowPricingFields {
    pub stamps_issued: String,
    pub mint_condition: String,
    pub unused: String,
    pub used: String,
    pub letter_fdc: String,
    pub raw_currency: String,
    pub currency_norm: String,
}

/// Normalizes a StampWorld `src` attribute to an absolute `https://` URL.
pub(super) fn normalize_stampworld_url(src: &str) -> String {
    if src.starts_with("http") {
        src.to_string()
    } else if src.starts_with("//") {
        format!("https:{}", src)
    } else {
        format!("https://www.stampworld.com{}", src)
    }
}

/// Extracts block-level details, header title/year, fallback images, and table
/// column mappings from a `div.container-fluid.content_table` element.
pub(super) fn extract_block_context(content_div: &ElementRef<'_>) -> BlockContext {
    let mut details_vec: Vec<String> = Vec::new();
    for p in content_div.select(&P_SELECTOR) {
        let t = p.text().collect::<String>();
        if !t.trim().is_empty() {
            details_vec.push(t);
        }
    }
    let deduped_details = dedupe_details(&details_vec);

    let mut block_year_int: i32 = 0;
    let mut series_desc = String::new();
    if let Some(header_a) = content_div.select(&TABLE_HEADER_A_SELECTOR).next() {
        let text = header_a.text().collect::<String>();
        series_desc = text.clone();
        debug!("Extracted series_desc from header: '{}'", series_desc);
        if let Some(caps) = YEAR_RANGE_RE.captures(&text) {
            block_year_int = caps
                .get(1)
                .map_or("0", |m| m.as_str())
                .parse::<i32>()
                .unwrap_or(0);
        }
    }

    let global_images = extract_global_images(content_div);
    let (col_map, header_texts) = extract_table_column_map(content_div);

    BlockContext {
        deduped_details,
        block_year_int,
        series_desc,
        global_images,
        col_map,
        header_texts,
    }
}

/// Collects block/global fallback images from `.images_container img`.
fn extract_global_images(content_div: &ElementRef<'_>) -> Vec<(String, String)> {
    let mut global_images: Vec<(String, String)> = Vec::new();
    for img in content_div.select(&IMAGES_CONTAINER_IMG_SELECTOR) {
        if let Some(src) = img.value().attr("src") {
            let url = normalize_stampworld_url(src);
            let alt = img.value().attr("alt").unwrap_or("").to_string();
            let low = url.to_lowercase();
            if low.contains(".gif") || low.contains("layout") || low.contains("static") {
                continue;
            }
            global_images.push((url, alt));
        }
    }
    global_images
}

/// Builds a semantic column-name -> header-index map from `table thead th`.
pub(super) fn extract_table_column_map(
    content_div: &ElementRef<'_>,
) -> (HashMap<String, usize>, Vec<String>) {
    let mut col_map: HashMap<String, usize> = HashMap::new();
    let mut header_texts: Vec<String> = Vec::new();

    if let Some(table_node) = content_div.select(&TABLE_SELECTOR).next()
        && let Some(thead) = table_node.select(&THEAD_SELECTOR).next()
    {
        for th in thead.select(&TH_SELECTOR) {
            let mut txt = th.text().collect::<String>().trim().to_string();
            if let Some(img) = th.select(&IMG_SELECTOR).next()
                && let Some(alt) = img.value().attr("alt")
            {
                let a = alt.trim();
                if !a.is_empty() {
                    txt = a.to_string();
                }
            }
            header_texts.push(txt);
        }

        for (i, txt) in header_texts.iter().enumerate() {
            let low = txt.to_lowercase();
            if low.contains("stamps issued") || low.contains("released") {
                col_map.insert("stamps_issued".to_string(), i);
            }
            if low.contains("mint condition") || low.contains("mint") {
                col_map.insert("mint_condition".to_string(), i);
            }
            if low.contains("unused") {
                col_map.insert("unused".to_string(), i);
            }
            if low.contains("used") {
                col_map.insert("used".to_string(), i);
            }
            if low.contains("letter") || low.contains("fdc") {
                col_map.insert("letter_fdc".to_string(), i);
            }
            if low.contains("currency") || low.contains("usd") {
                col_map.insert("currency".to_string(), i);
            }
        }
    }

    (col_map, header_texts)
}

/// Builds a flattened `row_cells` vector starting with the row's first `<th>`
/// (if present) followed by all `<td>` cell texts, returning both the raw `<td>`
/// elements and the flattened strings.
pub(super) fn flatten_row_cells<'a>(tr: &ElementRef<'a>) -> (Vec<ElementRef<'a>>, Vec<String>) {
    let ths: Vec<_> = tr.select(&TH_SELECTOR).collect();
    let tds: Vec<_> = tr.select(&TD_SELECTOR).collect();

    let mut row_cells: Vec<String> = Vec::new();
    if let Some(th_row) = ths.first() {
        row_cells.push(th_row.text().collect::<String>().trim().to_string());
    }
    for td in &tds {
        row_cells.push(td.text().collect::<String>().trim().to_string());
    }

    (tds, row_cells)
}

/// Extracts baseline `(description, stamps_issued)` from flattened `row_cells`.
pub(super) fn baseline_description_and_issued(row_cells: &[String]) -> (String, String) {
    let description = if row_cells.len() > 6 {
        row_cells.get(6).cloned().unwrap_or_default()
    } else {
        row_cells.get(5).cloned().unwrap_or_default()
    };
    let stamps_issued = if row_cells.len() > 7 {
        row_cells.get(7).cloned().unwrap_or_default()
    } else {
        row_cells.get(6).cloned().unwrap_or_default()
    };
    (description, stamps_issued)
}

/// Selects the best image URL for a stamp row: prefers row-scoped `<img>` tags
/// (excluding `.gif` and `layout` icons), falling back to `global_images` in order.
pub(super) fn select_row_image(
    tr: &ElementRef<'_>,
    global_images: &[(String, String)],
    image_idx: &mut usize,
) -> (String, String) {
    for img in tr.select(&IMG_SELECTOR) {
        if let Some(src) = img.value().attr("src") {
            let url = normalize_stampworld_url(src);
            let alt = img.value().attr("alt").unwrap_or("").to_string();
            let low = url.to_lowercase();
            if low.contains(".gif") || low.contains("layout") {
                continue;
            }
            return (url, alt);
        }
    }

    if *image_idx < global_images.len() {
        let pair = global_images[*image_idx].clone();
        *image_idx += 1;
        return pair;
    }

    (String::new(), String::new())
}

/// Determines a row's stamp year: prefers explicit 4-digit years in `<td>` cells
/// or `description`, falling back to `block_year_int`.
pub(super) fn extract_row_year(
    tds: &[ElementRef<'_>],
    description: &str,
    block_year_int: i32,
) -> i32 {
    for td in tds {
        let text = td.text().collect::<String>();
        if let Some(m) = YEAR_RE.find(&text) {
            return m.as_str().parse::<i32>().unwrap_or(block_year_int);
        }
    }
    if let Some(m) = YEAR_RE.find(description) {
        return m.as_str().parse::<i32>().unwrap_or(block_year_int);
    }
    block_year_int
}

/// Scans an iterator of multi-line strings for the first `DAY_MONTH_RE` match
/// (e.g. `"27. November"`) and resolves `(month, day, month_num)`.
pub(super) fn extract_day_month<'a, I>(
    texts: I,
    month_number: &dyn Fn(&str) -> String,
) -> (String, String, String)
where
    I: IntoIterator<Item = &'a str>,
{
    let mut month = String::new();
    let mut day = String::new();

    'md_out: for text in texts {
        for line in text.lines() {
            if let Some(cap) = DAY_MONTH_RE.captures(line) {
                day = cap.get(1).map_or("", |m| m.as_str()).to_string();
                month = cap.get(2).map_or("", |m| m.as_str()).to_string();
                break 'md_out;
            }
        }
    }

    let month_num = if month.is_empty() {
        "0".to_string()
    } else {
        month_number(&month)
    };
    (month, day, month_num)
}

/// Checks whether a trimmed cell token looks like a currency indicator.
fn is_currency_like_token(c: &str) -> bool {
    let low = c.to_lowercase();
    low.contains("usd")
        || low == "$"
        || low == "sell"
        || low.contains("us$")
        || low.contains("eur")
        || low.contains('€')
        || low.contains("gbp")
        || low.contains('£')
}

/// Scans cells in reverse order for the first currency-like token.
fn scan_currency_fallback<'a>(cells: impl DoubleEndedIterator<Item = &'a str>) -> String {
    for cell in cells.rev() {
        let c = cell.trim();
        if !c.is_empty() && is_currency_like_token(c) {
            return c.to_string();
        }
    }
    String::new()
}

/// Normalizes raw currency tokens (mapping known site tokens like `'SELL'` to `USD`).
pub(super) fn normalize_currency_token(s: &str) -> String {
    let t = s.trim();
    if t.is_empty() {
        return String::new();
    }
    let low = t.to_lowercase();
    if low == "sell"
        || low == "usd"
        || low == "$"
        || low == "us$"
        || low.contains("usd")
        || low.contains("us$")
    {
        return "USD".to_string();
    }
    if low == "eur" || low.contains('€') {
        return "EUR".to_string();
    }
    if low == "gbp" || low.contains('£') {
        return "GBP".to_string();
    }
    t.to_uppercase()
}

/// Extracts `stamps_issued`, `mint_condition`, `unused`, `used`, `letter_fdc`,
/// and raw + normalized `currency` using header-based column mapping when
/// available, falling back to positional `<td>` heuristics otherwise.
pub(super) fn extract_pricing_and_issued(
    tr: &ElementRef<'_>,
    tds: &[ElementRef<'_>],
    block: &BlockContext,
    series_desc: &str,
    sg_number: &str,
    baseline_stamps_issued: String,
) -> RowPricingFields {
    let mut stamps_issued = baseline_stamps_issued;
    let mut mint_condition = String::new();
    let mut unused = String::new();
    let mut used = String::new();
    let mut letter_fdc = String::new();
    let mut currency = String::new();

    if !block.col_map.is_empty() {
        let mut aligned_cells: Vec<String> = Vec::new();
        if let Some(th_row) = tr.select(&TH_SELECTOR).next() {
            aligned_cells.push(th_row.text().collect::<String>().trim().to_string());
        } else if let Some(first_header) = block.header_texts.first() {
            let first = first_header.to_lowercase();
            if first.contains("no") || first.contains("no.") || first.contains('#') {
                aligned_cells.push(String::new());
            }
        }
        for td in tds {
            aligned_cells.push(td.text().collect::<String>().trim().to_string());
        }

        let get_col = |name: &str| -> String {
            if let Some(&idx) = block.col_map.get(name)
                && idx < aligned_cells.len()
            {
                return aligned_cells[idx].clone();
            }
            String::new()
        };

        if series_desc.contains("1860 -1862 Queen Victoria - Not Watermarked") && sg_number == "2" {
            debug!(
                "[debug-row] sg_number={} row_cells={:?}",
                sg_number, aligned_cells
            );
        }

        stamps_issued = get_col("stamps_issued");
        mint_condition = get_col("mint_condition");
        unused = get_col("unused");
        used = get_col("used");
        letter_fdc = get_col("letter_fdc");
        currency = get_col("currency");

        if currency.is_empty() {
            if let Some(last) = aligned_cells.last() {
                currency = last.clone();
            }
            if currency.trim().is_empty() {
                currency = scan_currency_fallback(aligned_cells.iter().map(|s| s.as_str()));
            }
        }
    } else if tds.len() > 13 {
        mint_condition = tds[9].text().collect::<String>().trim().to_string();
        unused = tds[10].text().collect::<String>().trim().to_string();
        used = tds[11].text().collect::<String>().trim().to_string();
        letter_fdc = tds[12].text().collect::<String>().trim().to_string();
        currency = tds[13].text().collect::<String>().trim().to_string();
    } else if tds.len() > 9 {
        let td_texts: Vec<String> = tds
            .iter()
            .map(|n| n.text().collect::<String>().trim().to_string())
            .collect();
        mint_condition = td_texts.get(9).cloned().unwrap_or_default();
        currency = td_texts.last().cloned().unwrap_or_default();
        if currency.trim().is_empty() {
            currency = scan_currency_fallback(td_texts.iter().map(|s| s.as_str()));
        }
    }

    let currency_norm = normalize_currency_token(&currency);
    RowPricingFields {
        stamps_issued,
        mint_condition,
        unused,
        used,
        letter_fdc,
        raw_currency: currency,
        currency_norm,
    }
}
