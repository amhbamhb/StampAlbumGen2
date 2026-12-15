//! Specialized parser for the 1847us.com 1954 Liberty Issue table format.

use super::StampInfo;
use super::db_sync::insert_stamp_if_not_exists;
use super::parsers::{IMG_SELECTOR, P_SELECTOR, TABLE_SELECTOR, TD_SELECTOR, TR_SELECTOR};
use log::{debug, error, info};
use rusqlite::Connection;
use scraper::{ElementRef, Html};
use std::error::Error;

/// Extracts portrait and landscape design sizes from the Liberty Issue page text.
pub(super) fn extract_design_size(document: &Html) -> String {
    // Pattern: "Design size · Portrait Stamps: .75 x .82 inches ... · Landscape Stamps: .82 x .75 in."
    for p in document.select(&P_SELECTOR) {
        let text = p.text().collect::<String>();
        if text.contains("Design size") {
            let mut portrait = String::new();
            let mut landscape = String::new();

            if let Some(start) = text.find("Portrait Stamps:") {
                let after = &text[start + "Portrait Stamps:".len()..];
                if let Some(first_dot) = after.find('.') {
                    let from_first = &after[first_dot..];
                    if let Some(end_inch) = from_first.find(" in") {
                        portrait = from_first[0..end_inch].trim().to_string();
                    }
                }
            }

            if let Some(start) = text.find("Landscape Stamps:") {
                let after = &text[start + "Landscape Stamps:".len()..];
                if let Some(first_dot) = after.find('.') {
                    let from_first = &after[first_dot..];
                    if let Some(end_in_pos) = from_first.find(" in") {
                        landscape = from_first[0..end_in_pos].trim().to_string();
                    }
                }
            }

            if !portrait.is_empty() && !landscape.is_empty() {
                return format!("Portrait: {}; Landscape: {}", portrait, landscape);
            }
        }
    }

    String::new()
}

/// Parses the 1954–1968 Liberty Issue denomination-grouped table and inserts
/// each variation into SQLite.
pub(super) fn parse_liberty_issue_stamp(
    document: &Html,
    series_id: i64,
    series_title: &str,
    conn: &Connection,
    _base_url: &str,
) -> Result<usize, Box<dyn Error>> {
    let mut stamps_found = 0;
    let design_size = extract_design_size(document);

    let main_table = document.select(&TABLE_SELECTOR).find(|table| {
        table
            .select(&TD_SELECTOR)
            .any(|td| td.text().collect::<String>().contains("Cat. #"))
    });

    if let Some(table) = main_table {
        info!("Found main Liberty Issue table, parsing sections");

        let rows: Vec<ElementRef> = table.select(&TR_SELECTOR).collect();
        let mut i = 0;
        while i < rows.len() {
            let row = &rows[i];
            let td_elements: Vec<ElementRef> = row.select(&TD_SELECTOR).collect();

            if td_elements.is_empty() {
                i += 1;
                continue;
            }

            let first_td = &td_elements[0];
            let colspan = first_td.value().attr("colspan").unwrap_or("");
            if colspan == "8" {
                let denom_text = first_td.text().collect::<String>();
                let parts: Vec<&str> = denom_text.split('·').collect();

                let mut denomination = String::new();
                let mut color = String::new();
                let mut designer = String::new();
                let mut engraver = String::new();
                let mut vignette = String::new();
                let mut frame = String::new();
                let mut lettering = String::new();

                if parts.len() >= 2 {
                    let denom_and_name = parts[0].trim();
                    let color_part = parts[1].trim();

                    let denom_parts: Vec<&str> = denom_and_name.split_whitespace().collect();
                    if !denom_parts.is_empty() {
                        denomination = denom_parts[0].to_string();
                    }
                    color = color_part.to_string();
                }

                for part in parts.iter().skip(2) {
                    let trimmed = part.trim();
                    if let Some(colon) = trimmed.find(':') {
                        let key = trimmed[..colon].trim();
                        let value = trimmed[colon + 1..].trim();
                        match key {
                            "Designer" | "Designers" => designer = value.to_string(),
                            "Vignette" => vignette = value.to_string(),
                            "Frame" => frame = value.to_string(),
                            "Lettering" => lettering = value.to_string(),
                            "Engraver" | "Engravers" => engraver = value.to_string(),
                            _ => {}
                        }
                    }
                }

                // Extract actual image URL from the next row's <img> tag
                let mut image_url = String::new();
                i += 1;

                while i < rows.len() {
                    let next_row = &rows[i];
                    let next_tds: Vec<ElementRef> = next_row.select(&TD_SELECTOR).collect();

                    if !next_tds.is_empty()
                        && let Some(img_elem) = next_tds[0].select(&IMG_SELECTOR).next()
                    {
                        if let Some(src) = img_elem.value().attr("src") {
                            image_url = if src.starts_with("http") {
                                src.to_string()
                            } else if src.starts_with("//") {
                                format!("https:{}", src)
                            } else {
                                format!("https://1847us.com{}", src)
                            };
                            debug!("Extracted image URL for {}: {}", denomination, image_url);
                        }
                        i += 1;
                        break;
                    }
                    i += 1;
                }

                // Parse all variation rows for this denomination until next colspan="8"
                let mut found_new_denomination = false;
                while i < rows.len() {
                    let data_row = &rows[i];
                    let data_tds: Vec<ElementRef> = data_row.select(&TD_SELECTOR).collect();

                    let has_colspan_8 = data_tds
                        .iter()
                        .any(|td| td.value().attr("colspan") == Some("8"));
                    if has_colspan_8 {
                        found_new_denomination = true;
                        break;
                    }

                    if data_tds.is_empty() {
                        i += 1;
                        break;
                    }

                    let scott_text_str = data_tds[0].text().collect::<String>();
                    let scott_text = scott_text_str.trim();

                    if !scott_text.is_empty()
                        && scott_text.chars().next().unwrap_or(' ').is_ascii_digit()
                    {
                        let cell_text = |idx: usize| -> String {
                            data_tds
                                .get(idx)
                                .map(|td| td.text().collect::<String>().trim().to_string())
                                .unwrap_or_default()
                        };

                        let stamp = StampInfo {
                            scott_number: scott_text.to_string(),
                            denomination: denomination.clone(),
                            color: color.clone(),
                            issue_date: cell_text(1),
                            printing_details: cell_text(2),
                            perforation: cell_text(3),
                            tagging: cell_text(4),
                            collectible_varieties: cell_text(5),
                            usage: cell_text(6),
                            designer: designer.clone(),
                            vignette: vignette.clone(),
                            frame: frame.clone(),
                            lettering: lettering.clone(),
                            engraver: engraver.clone(),
                            image_url: image_url.clone(),
                            stamp_type: "liberty_issue".to_string(),
                            design_size: design_size.clone(),
                            ..StampInfo::default()
                        };

                        if let Err(e) =
                            insert_stamp_if_not_exists(conn, series_id, series_title, &stamp)
                        {
                            error!("Failed to insert Liberty stamp {}: {}", scott_text, e);
                        } else {
                            stamps_found += 1;
                        }
                    } else if !scott_text.is_empty()
                        && (scott_text.contains('¢') || scott_text.contains('$'))
                    {
                        found_new_denomination = true;
                        break;
                    }

                    i += 1;
                }

                if !found_new_denomination {
                    i += 1;
                }
            } else {
                i += 1;
            }
        }
    } else {
        info!("No main Liberty Issue table found with 'Cat. #' header");
    }

    info!("Total Liberty Issue stamps parsed: {}", stamps_found);
    Ok(stamps_found)
}
