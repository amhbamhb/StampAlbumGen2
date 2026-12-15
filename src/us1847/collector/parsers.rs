//! HTML table, section, and line parsers for 1847us.com pages.

use super::db_sync::insert_stamp_if_not_exists;
use super::{StampInfo, Us1847PageOptions, process_1847us_page};
use log::{error, info};
use regex::Regex;
use reqwest::blocking::Client;
use rusqlite::Connection;
use scraper::{ElementRef, Html, Selector};
use std::error::Error;
use std::sync::LazyLock;

pub(super) static H1_SELECTOR: LazyLock<Selector> =
    LazyLock::new(|| Selector::parse("h1").expect("valid static h1 selector"));
pub(super) static H2_SELECTOR: LazyLock<Selector> =
    LazyLock::new(|| Selector::parse("h2").expect("valid static h2 selector"));
pub(super) static H3_SELECTOR: LazyLock<Selector> =
    LazyLock::new(|| Selector::parse("h3").expect("valid static h3 selector"));
pub(super) static P_SELECTOR: LazyLock<Selector> =
    LazyLock::new(|| Selector::parse("p").expect("valid static p selector"));
pub(super) static A_SELECTOR: LazyLock<Selector> =
    LazyLock::new(|| Selector::parse("a").expect("valid static a selector"));
pub(super) static TABLE_SELECTOR: LazyLock<Selector> =
    LazyLock::new(|| Selector::parse("table").expect("valid static table selector"));
pub(super) static TR_SELECTOR: LazyLock<Selector> =
    LazyLock::new(|| Selector::parse("tr").expect("valid static tr selector"));
pub(super) static TD_SELECTOR: LazyLock<Selector> =
    LazyLock::new(|| Selector::parse("td").expect("valid static td selector"));
pub(super) static IMG_SELECTOR: LazyLock<Selector> =
    LazyLock::new(|| Selector::parse("img").expect("valid static img selector"));
pub(super) static SCOTT_IMG_SELECTOR: LazyLock<Selector> = LazyLock::new(|| {
    Selector::parse("img[title*='Scott'], img[alt*='Scott']")
        .expect("valid static scott img selector")
});

pub(super) static PRESIDENT_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"President:\s*([^·]+)").expect("valid static president regex"));
pub(super) static PM_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"Postmaster General:\s*([^·]+)").expect("valid static postmaster regex")
});
pub(super) static DOMESTIC_RATE_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"Domestic Letter Rate:\s*([^·]+)").expect("valid static domestic rate regex")
});
pub(super) static POSTCARD_RATE_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"Postcard Rate:\s*([^·]+)").expect("valid static postcard rate regex")
});
pub(super) static AIRMAIL_RATE_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"Air Mail Rate:\s*([^·]+)").expect("valid static airmail rate regex")
});
pub(super) static PORTRAIT_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"Portrait Stamps:\s*([^·]+)").expect("valid static portrait regex")
});
pub(super) static LANDSCAPE_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"Landscape Stamps:\s*([^·]+)").expect("valid static landscape regex")
});
pub(super) static SCOTT_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"Scott\s+(\w+)").expect("valid static scott regex"));
pub(super) static CENT_DENOM_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(\d+)&cent;").expect("valid static cent denom regex"));
pub(super) static TITLE_DENOM_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(\d+(?:\.\d+)?)¢|(\$\d+(?:\.\d+)?)").expect("valid static title denom regex")
});
pub(super) static DATE_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"([A-Z][a-z]+\.?\s+\d{1,2},\s+(?:18|19|20)\d{2})").expect("valid static date regex")
});
pub(super) static QUANT_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"([\d,]+) issued").expect("valid static quantity regex"));
pub(super) static ORDINARY_SCOTT_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"Scott\s+(\w+)\s+–\s+(.+?)\s+–\s+(.+?)\s+–\s+(.+)")
        .expect("valid static ordinary scott regex")
});
pub(super) static ORDINARY_DENOM_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^(\d+(?:\.\d+)?|\$?\d+(?:\.\d+)?)¢?\s+(.+)$")
        .expect("valid static ordinary denom regex")
});
pub(super) static COMMEM_SCOTT_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"Scott\s+(\w+)\s+–\s+(.+?)\s+–\s+Designer:\s*([^–]+)\s+–\s+Engraver:\s*(.+)")
        .expect("valid static commem scott regex")
});
pub(super) static COMMEM_DENOM_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^(\d+(?:\.\d+)?)¢\s+(.+)$").expect("valid static commem denom regex")
});
pub(super) static YEAR_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\b((?:18|19|20)\d{2})\b").expect("valid static year regex"));

/// Extracts a reasonable 4-digit stamp year (1800–2099) from a date string or series title.
/// Handles both standalone years (e.g. `"June 21, 1955"`, `"1976 Bicentennial"`) and years
/// glued directly onto following digits (e.g. `"June 21, 1955125,944,400 issued"`).
pub(super) fn extract_year_from_text(text: &str) -> Option<i32> {
    if let Some(cap) = YEAR_RE.captures(text)
        && let Some(m) = cap.get(1)
        && let Ok(year) = m.as_str().parse::<i32>()
    {
        return Some(year);
    }
    if let Some(cap) = DATE_RE.captures(text)
        && let Some(m) = cap.get(1)
    {
        let matched = m.as_str();
        if matched.len() >= 4
            && let Ok(year) = matched[matched.len() - 4..].parse::<i32>()
        {
            return Some(year);
        }
    }
    None
}

/// Removes a 4-digit year (1800–2099) accidentally glued to the front of a printed quantity
/// (for example `"1955125,944,400"` -> `"125,944,400"` or `"197650,000,000"` -> `"50,000,000"`),
/// while leaving normal quantities (such as `"195,500"` or `"1955"`) untouched.
pub(super) fn strip_glued_year_prefix(quantity: &str, expected_year: Option<i32>) -> String {
    let trimmed = quantity.trim();
    if trimmed.len() <= 4 || !trimmed.is_char_boundary(4) {
        return trimmed.to_string();
    }

    let prefix = &trimmed[..4];
    let rest = &trimmed[4..];
    let Ok(prefix_year) = prefix.parse::<i32>() else {
        return trimmed.to_string();
    };
    if !(1800..=2099).contains(&prefix_year) {
        return trimmed.to_string();
    }

    // Comma-grouped quantities never legitimately have more than 3 digits before the first comma.
    // A 5..=7 digit prefix before the first comma beginning with a plausible year indicates a
    // glued 4-digit year followed by a 1..=3 digit leading group (e.g. "1955125,944,400").
    if let Some(comma_idx) = trimmed.find(',') {
        let before_comma = &trimmed[..comma_idx];
        if (5..=7).contains(&before_comma.len())
            && before_comma.chars().all(|c| c.is_ascii_digit())
            && expected_year.is_none_or(|y| y == prefix_year)
        {
            return rest.to_string();
        }
    } else if expected_year == Some(prefix_year)
        && rest.len() >= 4
        && rest.chars().all(|c| c.is_ascii_digit())
    {
        return rest.to_string();
    }

    trimmed.to_string()
}

/// Builds the default 1847us.com image URL for a Scott catalog number,
/// handling the special `QE`/`FA` dry-print uploads path.
pub(super) fn default_stamp_image_url(scott_number: &str) -> String {
    if scott_number.starts_with("QE") || scott_number.starts_with("FA") {
        format!(
            "https://1847us.com/wp-content/uploads/2017/12/{}_dry-print.jpg",
            scott_number
        )
    } else {
        format!("https://1847us.com/ByYear/images2/{}.jpg", scott_number)
    }
}

fn collect_descendant_text(node: &ElementRef<'_>) -> String {
    let mut text = String::new();
    for descendant in node.descendants() {
        if let scraper::Node::Text(t) = descendant.value() {
            text.push_str(t);
        }
    }
    text
}

pub(super) fn parse_html_tables(
    client: &Client,
    conn: &Connection,
    document: &Html,
    series_id: i64,
    series_title: &str,
    opts: &Us1847PageOptions<'_>,
) -> Result<usize, Box<dyn Error>> {
    let mut stamps_found = 0;

    // First, parse the detailed stamp list at the bottom (Commemoratives section)
    let mut commemoratives_text = String::new();
    for h2 in document.select(&H2_SELECTOR) {
        let header_text = h2.text().collect::<String>();
        if header_text.contains("Commemoratives:") {
            let mut current = h2.next_sibling();
            while let Some(sibling) = current {
                if let scraper::Node::Element(elem) = sibling.value()
                    && elem.name() == "h2"
                {
                    break;
                }
                if let Some(elem_ref) = ElementRef::wrap(sibling) {
                    commemoratives_text.push_str(&collect_descendant_text(&elem_ref));
                } else if let scraper::Node::Text(t) = sibling.value() {
                    commemoratives_text.push_str(t);
                }
                current = sibling.next_sibling();
            }
            break;
        }
    }

    let stamp_lines: Vec<&str> = commemoratives_text
        .lines()
        .map(|line| line.trim())
        .filter(|line| line.contains("Scott") && line.contains('–'))
        .collect();

    // Handle h2 sections (Certified Mail, Special Handling, Commemoratives, Ordinary)
    for h2 in document.select(&H2_SELECTOR) {
        let section_title = h2.text().collect::<String>().trim().to_string();
        let stamp_type = if section_title.contains("Certified Mail") {
            "certified".to_string()
        } else if section_title.contains("Special Handling") {
            "special_handling".to_string()
        } else if section_title.contains("Commemoratives")
            || section_title.contains("Commemorative")
        {
            "commemorative".to_string()
        } else if section_title.contains("Ordinary")
            || section_title.contains("Air Mail")
            || section_title.contains("Special Delivery")
        {
            "ordinary".to_string()
        } else {
            continue;
        };

        info!("Found {} section: {}", stamp_type, section_title);

        let mut current = h2.next_sibling();
        let mut section_stamps = Vec::new();

        while let Some(sibling) = current {
            if let scraper::Node::Element(elem) = sibling.value() {
                if elem.name() == "h2" || elem.name() == "h3" {
                    break;
                }
                if elem.name() == "table" {
                    if let Some(elem_ref) = ElementRef::wrap(sibling) {
                        let mut table_stamps =
                            parse_table_stamps(&elem_ref, "", "", "", &stamp_type);
                        for stamp in &mut table_stamps {
                            stamp.stamp_type = stamp_type.clone();
                        }
                        section_stamps.extend(table_stamps);
                    }
                } else if elem.name() == "img" {
                    if let Some(elem_ref) = ElementRef::wrap(sibling)
                        && let Some(single_stamp) = parse_single_image_stamp(&elem_ref, &stamp_type)
                    {
                        section_stamps.push(single_stamp);
                    }
                } else if let Some(elem_ref) = ElementRef::wrap(sibling) {
                    for img in elem_ref.select(&SCOTT_IMG_SELECTOR) {
                        if let Some(single_stamp) = parse_single_image_stamp(&img, &stamp_type) {
                            section_stamps.push(single_stamp);
                        }
                    }
                }
            }
            current = sibling.next_sibling();
        }

        for stamp in section_stamps {
            if let Err(e) = insert_stamp_if_not_exists(conn, series_id, series_title, &stamp) {
                error!("Failed to insert stamp from {} section: {}", stamp_type, e);
            } else {
                stamps_found += 1;
            }
        }
    }

    // Check for "see also" links to other series (like Liberty Issue)
    for h2 in document.select(&H2_SELECTOR) {
        let h2_text = h2.text().collect::<String>();
        if h2_text.contains("Ordinary issue") {
            info!("Found Ordinary issue section");
            let mut current = h2.next_sibling();
            while let Some(sibling) = current {
                if let Some(sibling_element) = ElementRef::wrap(sibling)
                    && sibling_element.value().name() == "p"
                {
                    let p_text = sibling_element.text().collect::<String>();

                    if p_text.contains("see also") {
                        info!("Found 'see also' reference in paragraph");
                        for link in sibling_element.select(&A_SELECTOR) {
                            if let Some(href) = link.value().attr("href") {
                                let full_url = if href.starts_with("http") {
                                    href.to_string()
                                } else {
                                    format!("https://1847us.com{}", href)
                                };
                                info!("Found Ordinary issue URL: {}", full_url);

                                match process_1847us_page(client, conn, &full_url, opts) {
                                    Ok(count) => {
                                        info!(
                                            "Processed {} ordinary stamps from {}",
                                            count, full_url
                                        );
                                        stamps_found += count;
                                    }
                                    Err(e) => {
                                        error!(
                                            "Failed to process ordinary issue page {}: {}",
                                            full_url, e
                                        );
                                    }
                                }
                            }
                        }
                    }

                    let ordinary_lines: Vec<&str> = p_text
                        .lines()
                        .map(|line| line.trim())
                        .filter(|line| line.contains("Scott") && line.contains('–'))
                        .collect();

                    for line in ordinary_lines {
                        if let Some(mut stamp) = parse_ordinary_stamp_line(line) {
                            stamp.stamp_type = "ordinary".to_string();
                            if let Err(e) =
                                insert_stamp_if_not_exists(conn, series_id, series_title, &stamp)
                            {
                                error!("Failed to insert ordinary stamp from line: {}", e);
                            } else {
                                stamps_found += 1;
                            }
                        }
                    }
                }
                current = sibling.next_sibling();
            }
        }
    }

    // Handle h3 sections (printing methods)
    for h3 in document.select(&H3_SELECTOR) {
        let section_title = h3.text().collect::<String>().trim().to_string();
        if section_title.contains("Rotary Press") || section_title.contains("Flat Plate") {
            let (printer, perforation, printing_details) = parse_printing_section(&section_title);

            let mut current = h3.next_sibling();
            let mut section_stamps = Vec::new();

            while let Some(sibling) = current {
                if let scraper::Node::Element(elem) = sibling.value() {
                    if elem.name() == "h2" || elem.name() == "h3" {
                        break;
                    }
                    if elem.name() == "table"
                        && let Some(elem_ref) = ElementRef::wrap(sibling)
                    {
                        section_stamps.extend(parse_table_stamps(
                            &elem_ref,
                            &printer,
                            &perforation,
                            &printing_details,
                            "commemorative",
                        ));
                    }
                }
                current = sibling.next_sibling();
            }

            for stamp in section_stamps {
                if let Err(e) = insert_stamp_if_not_exists(conn, series_id, series_title, &stamp) {
                    error!("Failed to insert stamp: {}", e);
                } else {
                    stamps_found += 1;
                }
            }
        }
    }

    // Parse stamps from the detailed commemoratives list
    for line in stamp_lines {
        if let Some(stamp) = parse_commemorative_line(line) {
            if let Err(e) = insert_stamp_if_not_exists(conn, series_id, series_title, &stamp) {
                error!("Failed to insert stamp from commemoratives: {}", e);
            } else {
                stamps_found += 1;
            }
        }
    }

    Ok(stamps_found)
}

pub(super) fn parse_printing_section(title: &str) -> (String, String, String) {
    let mut printer = String::new();
    let mut perforation = String::new();
    let mut printing_details = String::new();

    // Parse "Rotary Press – Perf 11 x 10½ – 200 Subject Electric Eye Plates"
    let parts: Vec<&str> = title.split(" – ").collect();

    if !parts.is_empty() {
        printer = parts[0].trim().to_string();
    }
    if parts.len() >= 2 {
        perforation = parts[1].trim().to_string();
    }
    if parts.len() >= 3 {
        printing_details = parts[2..].join(" – ").trim().to_string();
    }

    (printer, perforation, printing_details)
}

pub(super) fn parse_single_image_stamp(
    img_elem: &ElementRef<'_>,
    stamp_type: &str,
) -> Option<StampInfo> {
    let title = img_elem.value().attr("title").unwrap_or("");
    let alt = img_elem.value().attr("alt").unwrap_or("");
    let scott_source = if title.contains("Scott") { title } else { alt };

    if scott_source.is_empty() {
        return None;
    }

    let scott_number = SCOTT_RE
        .captures(scott_source)?
        .get(1)?
        .as_str()
        .to_string();

    let denomination = CENT_DENOM_RE
        .captures(scott_source)
        .and_then(|c| c.get(1))
        .map(|m| format!("{}¢", m.as_str()))
        .unwrap_or_else(|| "Unknown".to_string());

    let name = if let Some(dash_pos) = scott_source.find(" - ") {
        scott_source[dash_pos + 3..].trim().to_string()
    } else {
        "Unknown".to_string()
    };

    let image_url = img_elem.value().attr("src").unwrap_or("").to_string();

    Some(StampInfo {
        scott_number,
        denomination,
        name,
        image_url,
        stamp_type: stamp_type.to_string(),
        ..StampInfo::default()
    })
}

pub(super) fn parse_table_stamps(
    table_elem: &ElementRef<'_>,
    printer: &str,
    perforation: &str,
    printing_details: &str,
    stamp_type: &str,
) -> Vec<StampInfo> {
    let mut stamps = Vec::new();
    let mut images = Vec::new();
    let mut descriptions = Vec::new();

    for img in table_elem.select(&SCOTT_IMG_SELECTOR) {
        let title = img.value().attr("title").unwrap_or("");
        let alt = img.value().attr("alt").unwrap_or("");
        let scott_source = if title.contains("Scott") { title } else { alt };
        if !scott_source.is_empty() {
            images.push(scott_source.to_string());
        }
    }

    for td in table_elem.select(&TD_SELECTOR) {
        let text = td.text().collect::<String>().trim().to_string();
        if !text.is_empty() && text.len() > 10 {
            descriptions.push(text);
        }
    }

    for (i, title) in images.iter().enumerate() {
        let description = descriptions.get(i).cloned().unwrap_or_default();
        if let Some(stamp) = parse_stamp_from_title_and_description(
            title,
            &description,
            printer,
            perforation,
            printing_details,
            stamp_type,
        ) {
            stamps.push(stamp);
        }
    }

    stamps
}

pub(super) fn parse_stamp_from_title_and_description(
    title: &str,
    description: &str,
    printer: &str,
    perforation: &str,
    printing_details: &str,
    stamp_type: &str,
) -> Option<StampInfo> {
    // Parse title like "Scott 1065 - 3¢ Land Grant Colleges Centennial Stamp"
    let scott_number = SCOTT_RE.captures(title)?.get(1)?.as_str().to_string();
    let denomination = TITLE_DENOM_RE
        .captures(title)
        .and_then(|c| c.get(1).or_else(|| c.get(2)))
        .map(|m| m.as_str().to_string())
        .unwrap_or_default();

    let name = if let Some(dash_pos) = title.find(" - ") {
        if let Some(second_dash) = title[dash_pos + 3..].find(" - ") {
            title[dash_pos + 3..dash_pos + 3 + second_dash]
                .trim()
                .to_string()
        } else {
            title[dash_pos + 3..].trim().to_string()
        }
    } else {
        String::new()
    };

    let mut place_issued = String::new();
    let mut issue_date = String::new();
    let mut quantity_issued = String::new();
    let mut printing_method = String::new();

    let separators = [" – ", " - ", "–"];
    let mut desc_parts = Vec::new();
    for sep in &separators {
        if description.contains(sep) {
            desc_parts = description.split(sep).map(|s| s.trim()).collect();
            break;
        }
    }

    if desc_parts.len() >= 2 {
        place_issued = desc_parts[0].to_string();
        let date_quantity_part = desc_parts[1..].join(" ");

        if let Some(date_cap) = DATE_RE.captures(&date_quantity_part)
            && let (Some(date_match), Some(date_group)) = (date_cap.get(0), date_cap.get(1))
        {
            issue_date = date_group.as_str().to_string();
            let after_date = &date_quantity_part[date_match.end()..];
            if let Some(quant_cap) = QUANT_RE.captures(after_date)
                && let (Some(quant_match), Some(quant_group)) = (quant_cap.get(0), quant_cap.get(1))
            {
                quantity_issued = quant_group.as_str().to_string();
                printing_method = after_date[..quant_match.start()].trim().to_string();
            } else if let Some(issued_pos) = after_date.find(" issued") {
                quantity_issued = after_date[..issued_pos].trim().to_string();
            }
        }
    }

    if quantity_issued.is_empty() {
        if let Some(date_cap) = DATE_RE.captures(description)
            && let (Some(date_match), Some(date_group)) = (date_cap.get(0), date_cap.get(1))
        {
            if issue_date.is_empty() {
                issue_date = date_group.as_str().to_string();
            }
            let after_date = &description[date_match.end()..];
            if let Some(quant_cap) = QUANT_RE.captures(after_date)
                && let Some(quant_group) = quant_cap.get(1)
            {
                quantity_issued = quant_group.as_str().to_string();
            }
        } else if let Some(quant_cap) = QUANT_RE.captures(description)
            && let Some(quant_group) = quant_cap.get(1)
        {
            quantity_issued = quant_group.as_str().to_string();
        }
    }

    if !quantity_issued.is_empty() {
        let parsed_year =
            extract_year_from_text(&issue_date).or_else(|| extract_year_from_text(description));
        quantity_issued = strip_glued_year_prefix(&quantity_issued, parsed_year);
    }

    let image_url = default_stamp_image_url(&scott_number);
    let combined_printing = if !printing_method.is_empty() {
        if !printing_details.is_empty() {
            format!("{} - {}", printing_details, printing_method)
        } else {
            printing_method
        }
    } else {
        printing_details.to_string()
    };

    Some(StampInfo {
        scott_number,
        denomination,
        name,
        place_issued,
        issue_date,
        quantity_issued,
        image_url,
        printer: printer.to_string(),
        perforation: perforation.to_string(),
        printing_details: combined_printing,
        description: description.to_string(),
        stamp_type: stamp_type.to_string(),
        ..StampInfo::default()
    })
}

pub(super) fn parse_ordinary_stamp_line(line: &str) -> Option<StampInfo> {
    // Parse lines like "Scott 1030a – ½¢ Benjamin Franklin – Wet Printing – Oct. 20, 1955"
    let caps = ORDINARY_SCOTT_RE.captures(line)?;
    let scott_number = caps.get(1)?.as_str().to_string();
    let stamp_info = caps.get(2)?.as_str().trim();
    let printing_details = caps.get(3)?.as_str().trim().to_string();
    let issue_date = caps.get(4)?.as_str().trim().to_string();

    let (denomination, name) = if let Some(denom_caps) = ORDINARY_DENOM_RE.captures(stamp_info) {
        (
            denom_caps.get(1)?.as_str().to_string(),
            denom_caps.get(2)?.as_str().trim().to_string(),
        )
    } else {
        (String::new(), stamp_info.to_string())
    };

    let image_url = default_stamp_image_url(&scott_number);

    Some(StampInfo {
        scott_number,
        denomination,
        name,
        issue_date,
        image_url,
        printing_details,
        stamp_type: "ordinary".to_string(),
        ..StampInfo::default()
    })
}

pub(super) fn parse_commemorative_line(line: &str) -> Option<StampInfo> {
    // Parse lines like "Scott 1064 – 3¢ Pennsylvania Academy of the Arts Sesquicentennial – Designer: McCloskey, Jr. – Engraver: C. A. Brooks"
    let caps = COMMEM_SCOTT_RE.captures(line)?;
    let scott_number = caps.get(1)?.as_str().to_string();
    let stamp_info = caps.get(2)?.as_str().trim();
    let designer = caps.get(3)?.as_str().trim().to_string();
    let engraver = caps.get(4)?.as_str().trim().to_string();

    let (denomination, name) = if let Some(denom_caps) = COMMEM_DENOM_RE.captures(stamp_info) {
        (
            denom_caps.get(1)?.as_str().to_string(),
            denom_caps.get(2)?.as_str().trim().to_string(),
        )
    } else {
        (String::new(), stamp_info.to_string())
    };

    let image_url = default_stamp_image_url(&scott_number);

    Some(StampInfo {
        scott_number,
        denomination,
        name,
        designer,
        engraver,
        image_url,
        stamp_type: "commemorative".to_string(),
        ..StampInfo::default()
    })
}
