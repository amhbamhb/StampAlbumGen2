//! Wikipedia/Grokipedia cached intro-section pagination and AlbumEasy emission.

use crate::album_globals::generator::helpers::RowSpacingMode;
use crate::album_globals::generator::layout;
use crate::config::Config;
use log::info;
use std::io::Write;
use std::path::PathBuf;

fn force_metrics_runlog_path(album_name: &str) -> PathBuf {
    let safe_album = album_name.replace(' ', "_");
    std::env::temp_dir().join(format!("forcemetrics_{}.runlog", safe_album))
}

/// Initializes the optional `FORCE_WIKI_PAGE_METRICS` per-run summary file in temp dir.
pub(super) fn init_force_metrics_runlog(album_name: &str, include_wikipedia: bool) {
    if std::env::var("FORCE_WIKI_PAGE_METRICS").is_err() {
        return;
    }
    let metrics_path = force_metrics_runlog_path(album_name);
    if let Ok(mut mf) = std::fs::File::create(&metrics_path) {
        let _ = writeln!(
            mf,
            "FORCE_WIKI_PAGE_METRICS_RUN album={} include_wikipedia={}",
            album_name, include_wikipedia
        );
        if !include_wikipedia {
            let _ = writeln!(
                mf,
                "WIKI_PAGE_PAGINATION_SUMMARY album={} sections=0 pages=0 total_height=0.0 usable_height=0.0 strategy=none reason=no_wikipedia",
                album_name
            );
        } else {
            let _ = writeln!(
                mf,
                "WIKI_PAGE_PAGINATION_SUMMARY_PENDING album={} note=awaiting_pagination",
                album_name
            );
        }
    }
}

/// Adds a Wikipedia content section to the album and returns the updated page counter.
pub(super) fn add_wikipedia_section<W: Write>(
    writer: &mut W,
    album_name: &str,
    cfg: &Config,
    mut page_counter: usize,
    conn_opt: Option<&rusqlite::Connection>,
) -> usize {
    let cache_db_path = cfg
        .wikipedia_cache_db_path
        .as_deref()
        .unwrap_or("wikipedia_cache.db");

    let usable_height = crate::album_globals::compute_usable_height(cfg);

    let topic = if let Some(conn) = conn_opt {
        let mut stmt = match conn.prepare("SELECT DISTINCT country FROM stamps LIMIT 1") {
            Ok(stmt) => stmt,
            Err(_) => {
                info!("Could not query stamps table for country; using album_name as fallback");
                return page_counter;
            }
        };

        match stmt.query_row([], |row| row.get::<_, String>(0)) {
            Ok(country) => country,
            Err(_) => {
                info!("No country found in stamps table; using album_name as fallback");
                album_name.to_string()
            }
        }
    } else {
        album_name.to_string()
    };

    match crate::wikipedia::get_cached_content(&topic, cache_db_path) {
        Ok(Some((content, source))) => {
            info!("Wikipedia pagination: usable_height={:.1}", usable_height);

            page_counter += 1;

            let source_name = match source {
                crate::wikipedia::ContentSource::Grokipedia => "Grokipedia",
                crate::wikipedia::ContentSource::Wikipedia => "Wikipedia",
            };

            let _ = writeln!(writer, "### Page {} ###", page_counter);
            let _ = writeln!(writer, "### {} Content ###", source_name);
            let _ = layout::write_page_start(writer);

            if cfg.row_start_es_enabled.unwrap_or(true) {
                let _ = layout::emit_row_start(writer, RowSpacingMode::FS, cfg);
                let _ = writeln!(
                    writer,
                    "################################################################################"
                );
            }

            let mut content_sections = parse_content_into_sections(&content);
            let attribution = crate::wikipedia::build_source_attribution_plain(&topic, &source);
            let has_attribution = content_sections.iter().any(|section| match section {
                ContentSection::Paragraph(text) => {
                    text.contains("CC BY-SA 4.0") || text.contains("xAI Community License")
                }
                ContentSection::Header(_) => false,
            });
            if !has_attribution {
                content_sections.push(ContentSection::Paragraph(attribution));
            }

            let heights: Vec<f64> = content_sections
                .iter()
                .map(|section| match section {
                    ContentSection::Header(header_text) => {
                        crate::wikipedia::estimate_header_height(header_text, cfg)
                    }
                    ContentSection::Paragraph(paragraph_text) => {
                        crate::wikipedia::estimate_text_height(paragraph_text, cfg)
                    }
                })
                .collect();

            let total_content_height: f64 = heights.iter().sum();

            let pagination_strategy = cfg
                .wikipedia_pagination_strategy
                .as_deref()
                .unwrap_or("balanced");

            let balanced_pages = match pagination_strategy {
                "conservative" => {
                    let frac = cfg
                        .wikipedia_pagination_conservative_fraction
                        .unwrap_or(0.75_f32) as f64;
                    let page_target = (usable_height * frac).max(10.0);
                    create_greedy_pages(&content_sections, &heights, page_target)
                }
                "no_balance" => create_greedy_pages(&content_sections, &heights, usable_height),
                _ => {
                    let pages_needed = if total_content_height <= 0.0 {
                        1
                    } else {
                        (total_content_height / usable_height).ceil() as usize
                    };
                    let hard_cap_height = usable_height * 0.45;
                    let mut pagination_height = if pages_needed == 0 {
                        hard_cap_height
                    } else {
                        (total_content_height / (pages_needed as f64)).min(hard_cap_height)
                    };
                    if total_content_height < usable_height * 0.30 {
                        pagination_height = usable_height * 0.30;
                    }
                    create_balanced_pages(&content_sections, &heights, pagination_height)
                }
            };

            info!(
                "Wikipedia content pagination: {} sections, {} pages, total_height={:.1}, usable_height={:.1}, strategy={}",
                content_sections.len(),
                balanced_pages.len(),
                total_content_height,
                usable_height,
                pagination_strategy
            );

            // Emit one concise pagination summary line for automation.
            info!(
                "WIKI_PAGE_PAGINATION_SUMMARY album={} sections={} pages={} total_height={:.1} usable_height={:.1} strategy={}",
                album_name,
                content_sections.len(),
                balanced_pages.len(),
                total_content_height,
                usable_height,
                pagination_strategy
            );

            info!(
                "WIKI_PAGE_METRICS_UNCOND pages={} usable_height={:.1} total_content_height={:.1} strategy={}",
                balanced_pages.len(),
                usable_height,
                total_content_height,
                pagination_strategy
            );

            emit_optional_wiki_metrics(
                album_name,
                &content_sections,
                &balanced_pages,
                &heights,
                total_content_height,
                usable_height,
                pagination_strategy,
            );

            for (page_index, page_sections) in balanced_pages.iter().enumerate() {
                if page_index > 0 {
                    let _ = writeln!(
                        writer,
                        "################################################################################"
                    );
                    let _ = layout::write_page_start(writer);
                    page_counter += 1;
                    let _ = writeln!(writer, "### Page {} ###", page_counter);
                    let _ = writeln!(writer, "### {} Content (continued) ###", source_name);
                }

                let page_content_height: f64 = page_sections.iter().map(|&idx| heights[idx]).sum();
                let final_centering_vspace = if let Some(true) = cfg.wikipedia_center_content {
                    let leftover = usable_height - page_content_height;
                    if leftover > 0.5 { leftover / 2.0 } else { 3.0 }
                } else {
                    info!("Wikipedia centering disabled: using minimum top spacing of 3mm");
                    3.0
                };

                info!(
                    "Wikipedia page {}: centering_vspace={:.1}",
                    page_index, final_centering_vspace
                );

                let page_fill_percent = if usable_height > 0.0 {
                    (page_content_height / usable_height) * 100.0
                } else {
                    0.0
                };

                let page_level_vspace = if cfg.wikipedia_use_math_spacing.unwrap_or(true) {
                    if page_fill_percent > 85.0 {
                        0.3
                    } else if page_fill_percent > 75.0 {
                        0.5
                    } else if page_fill_percent > 65.0 {
                        0.8
                    } else if page_fill_percent > 50.0 {
                        1.2
                    } else {
                        1.5
                    }
                } else {
                    cfg.wikipedia_paragraph_vspace.unwrap_or(2.0) as f64
                };

                info!(
                    "Wikipedia page {}: content_height={:.1}, usable_height={:.1}, fill={:.1}%, vspace={:.2}",
                    page_index,
                    page_content_height,
                    usable_height,
                    page_fill_percent,
                    page_level_vspace
                );

                if final_centering_vspace > 0.0 {
                    let _ = layout::write_page_vspace(writer, final_centering_vspace);
                }

                for &section_index in page_sections {
                    match &content_sections[section_index] {
                        ContentSection::Header(header_text) => {
                            let section_title_font =
                                cfg.wikipedia_section_title_font.as_deref().unwrap_or("HB");
                            let section_title_font_size =
                                cfg.wikipedia_section_title_font_size.unwrap_or(14);
                            let section_title_spacing =
                                cfg.wikipedia_section_title_spacing.unwrap_or(1.0);

                            if section_index > 0 {
                                let _ =
                                    layout::write_page_vspace(writer, section_title_spacing * 0.5);
                            }

                            let _ = writeln!(
                                writer,
                                "PAGE_TEXT ({} {} \"{}\" {:.1})",
                                section_title_font,
                                section_title_font_size,
                                header_text,
                                section_title_spacing
                            );
                        }
                        ContentSection::Paragraph(paragraph_text) => {
                            let paragraph_font =
                                cfg.wikipedia_paragraph_font.as_deref().unwrap_or("HN");
                            let paragraph_font_size =
                                cfg.wikipedia_paragraph_font_size.unwrap_or(12);
                            let paragraph_alignment = cfg
                                .wikipedia_paragraph_alignment
                                .as_deref()
                                .unwrap_or("JUSTIFIED");
                            let paragraph_padding = cfg.wikipedia_paragraph_padding.unwrap_or(5.0);
                            let paragraph_right_padding =
                                cfg.wikipedia_paragraph_right_padding.unwrap_or(5.0);

                            let _ = writeln!(
                                writer,
                                "PAGE_TEXT_PARAGRAPH_START({} {} {} {:.1} {:.2} {:.1})",
                                paragraph_font,
                                paragraph_font_size,
                                paragraph_alignment,
                                paragraph_padding,
                                page_level_vspace,
                                paragraph_right_padding
                            );
                            let escaped_content = paragraph_text.replace('"', "\\\"");
                            let _ = writeln!(writer, "{}", escaped_content);
                            let _ = writeln!(writer, "PAGE_TEXT_PARAGRAPH_END");
                        }
                    }
                }
            }

            let _ = writeln!(
                writer,
                "################################################################################"
            );
        }
        Ok(None) => {
            if std::env::var("FORCE_WIKI_PAGE_METRICS").is_ok() {
                let metrics_path = force_metrics_runlog_path(album_name);
                if let Ok(mut mf) = std::fs::OpenOptions::new()
                    .append(true)
                    .create(true)
                    .open(&metrics_path)
                {
                    let _ = writeln!(
                        mf,
                        "WIKI_PAGE_PAGINATION_SUMMARY album={} sections=0 pages=0 total_height=0.0 usable_height={:.1} strategy=none reason=no_cached_content",
                        album_name, usable_height
                    );
                    let _ = writeln!(
                        mf,
                        "WIKI_PAGE_METRICS page=1 usable_height={:.1} content_height=0.0 percent_used=0.0 strategy=none",
                        usable_height
                    );
                }
            }
        }
        Err(e) => {
            info!("Error retrieving cached content for {}: {}", album_name, e);
        }
    }

    page_counter
}

fn emit_optional_wiki_metrics(
    album_name: &str,
    content_sections: &[ContentSection],
    balanced_pages: &[Vec<usize>],
    heights: &[f64],
    total_content_height: f64,
    usable_height: f64,
    pagination_strategy: &str,
) {
    let force_metrics = std::env::var("FORCE_WIKI_PAGE_METRICS").is_ok();
    if std::env::var("WIKI_PAGE_DEBUG").is_ok() || force_metrics {
        for (pi, page_secs) in balanced_pages.iter().enumerate() {
            let content_height: f64 = page_secs.iter().map(|&idx| heights[idx]).sum();
            let percent = if usable_height > 0.0 {
                (content_height / usable_height) * 100.0
            } else {
                0.0
            };
            info!(
                "WIKI_PAGE_METRICS page={} usable_height={:.1} content_height={:.1} percent_used={:.1} strategy={}",
                pi + 1,
                usable_height,
                content_height,
                percent,
                pagination_strategy
            );
        }
    }

    if std::env::var("FORCE_WIKI_PAGE_METRICS_DEMO").is_ok() {
        for demo_page in 1..=3 {
            info!(
                "WIKI_PAGE_METRICS_DEMO page={} usable_height={:.1} content_height={:.1} percent_used={:.1} strategy={}",
                demo_page,
                usable_height,
                usable_height * 0.5,
                50.0,
                pagination_strategy
            );
        }
    }

    if force_metrics {
        let metrics_path = force_metrics_runlog_path(album_name);
        if let Ok(mut mf) = std::fs::File::create(&metrics_path) {
            let _ = writeln!(
                mf,
                "WIKI_PAGE_PAGINATION_SUMMARY album={} sections={} pages={} total_content_height={:.1} usable_height={:.1} strategy={}",
                album_name,
                content_sections.len(),
                balanced_pages.len(),
                total_content_height,
                usable_height,
                pagination_strategy
            );
            if balanced_pages.is_empty() {
                let _ = writeln!(
                    mf,
                    "WIKI_PAGE_METRICS page=1 usable_height={:.1} content_height=0.0 percent_used=0.0 strategy={}",
                    usable_height, pagination_strategy
                );
            } else {
                for (pi, page_secs) in balanced_pages.iter().enumerate() {
                    let content_height: f64 = page_secs.iter().map(|&idx| heights[idx]).sum();
                    let percent = if usable_height > 0.0 {
                        (content_height / usable_height) * 100.0
                    } else {
                        0.0
                    };
                    let _ = writeln!(
                        mf,
                        "WIKI_PAGE_METRICS page={} usable_height={:.1} content_height={:.1} percent_used={:.1} strategy={}",
                        pi + 1,
                        usable_height,
                        content_height,
                        percent,
                        pagination_strategy
                    );
                }
            }
        }
    }
}

/// Parsed content section (header or paragraph) for pagination.
#[derive(Debug)]
enum ContentSection {
    Header(String),
    Paragraph(String),
}

fn parse_content_into_sections(content: &str) -> Vec<ContentSection> {
    let mut sections = Vec::new();
    let content_lines: Vec<&str> = content.lines().collect();
    let mut i = 0;

    while i < content_lines.len() {
        let line = content_lines[i].trim();

        if line.is_empty() {
            i += 1;
            continue;
        }

        if line.starts_with('#') {
            let header_text = line.trim_start_matches('#').trim().to_string();
            if !header_text.is_empty() {
                sections.push(ContentSection::Header(header_text));
            }
        } else {
            let mut paragraph_lines = Vec::new();
            while i < content_lines.len() && !content_lines[i].trim().is_empty() {
                paragraph_lines.push(content_lines[i].trim());
                i += 1;
            }

            if !paragraph_lines.is_empty() {
                let paragraph_text = paragraph_lines.join(" ");

                if paragraph_text.len() > 700 {
                    let mut chunk_start = 0;
                    let max_chunk = 600;

                    while chunk_start < paragraph_text.len() {
                        let chunk_end = (chunk_start + max_chunk).min(paragraph_text.len());
                        let mut best_split = chunk_end;
                        if chunk_end < paragraph_text.len() {
                            if let Some((j, _)) = paragraph_text[chunk_start..chunk_end]
                                .rmatch_indices(". ")
                                .take(1)
                                .next()
                            {
                                best_split = chunk_start + j + 2;
                            }

                            if best_split == chunk_end
                                && let Some((j, _)) = paragraph_text[chunk_start..chunk_end]
                                    .rmatch_indices(" ")
                                    .take(1)
                                    .next()
                            {
                                best_split = chunk_start + j + 1;
                            }
                        }

                        let chunk_text = paragraph_text[chunk_start..best_split].trim().to_string();
                        if !chunk_text.is_empty() {
                            sections.push(ContentSection::Paragraph(chunk_text));
                        }

                        chunk_start = best_split;
                    }
                } else {
                    sections.push(ContentSection::Paragraph(paragraph_text));
                }
            }
        }

        i += 1;
    }

    sections
}

/// Create balanced pages by distributing content evenly across pages.
fn create_balanced_pages(
    sections: &[ContentSection],
    heights: &[f64],
    usable_height: f64,
) -> Vec<Vec<usize>> {
    if sections.is_empty() {
        return Vec::new();
    }
    let mut pages = create_greedy_pages(sections, heights, usable_height);
    if pages.len() > 1 {
        balance_pages(&mut pages, heights, usable_height);
    }
    info!(
        "Created {} pages for content with total height {:.1}",
        pages.len(),
        heights.iter().sum::<f64>()
    );
    pages
}

/// Create pages greedily without attempting to rebalance across pages.
fn create_greedy_pages(
    sections: &[ContentSection],
    heights: &[f64],
    usable_height: f64,
) -> Vec<Vec<usize>> {
    let mut pages = Vec::new();
    let mut current_page = Vec::new();
    let mut current_page_height = 0.0;
    let mut idx = 0;

    while idx < sections.len() {
        let h = heights[idx];
        if current_page_height + h > usable_height {
            if !current_page.is_empty() {
                pages.push(current_page);
                current_page = Vec::new();
                current_page_height = 0.0;
            } else {
                pages.push(vec![idx]);
                idx += 1;
                continue;
            }
        }
        current_page.push(idx);
        current_page_height += h;
        idx += 1;
    }
    if !current_page.is_empty() {
        pages.push(current_page);
    }
    pages
}

/// Helper function to balance content between existing pages by moving items
/// from later pages to earlier under-utilized pages when they fit.
pub fn balance_pages(pages: &mut [Vec<usize>], heights: &[f64], usable_height: f64) {
    let mut page_heights: Vec<f64> = pages
        .iter()
        .map(|page| page.iter().map(|&idx| heights[idx]).sum())
        .collect();

    let mut i = 0;
    while i < pages.len() - 1 {
        let current_height = page_heights[i];

        if current_height < usable_height * 0.9 && i + 1 < pages.len() {
            let next_page_idx = i + 1;
            let next_height = page_heights[next_page_idx];

            if !pages[next_page_idx].is_empty() {
                let item_to_move = pages[next_page_idx][0];
                let item_height = heights[item_to_move];

                if current_height + item_height <= usable_height
                    && next_height - item_height <= usable_height
                {
                    let moved_item = pages[next_page_idx].remove(0);
                    pages[i].push(moved_item);

                    page_heights[i] += item_height;
                    page_heights[next_page_idx] -= item_height;
                    continue;
                }
            }
        }

        i += 1;
    }
}
