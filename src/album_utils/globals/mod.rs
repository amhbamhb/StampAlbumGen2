//! AlbumEasy global headers, cover page, and Wikipedia intro section emission.

mod cover_page;
mod wikipedia_section;

pub use wikipedia_section::balance_pages;

#[cfg(test)]
use cover_page::cover_image_reference;

use crate::album_globals::generator::helpers::RowSpacingMode;
use crate::album_globals::generator::layout;
use log::info;
use std::io::Write;

/// Build the standard auto-generated file metadata header shared by both
/// AlbumEasy `.txt` and native `.stampalbum` files.
pub fn build_album_metadata_header(album_name: &str) -> Vec<String> {
    // Get current date/time and user information using chrono (cross-platform)
    // Use UTC for the canonical generated timestamp and Local for the host localtime
    use chrono::Utc;
    let datetime_str = Utc::now().format("%Y-%m-%d %H:%M:%S").to_string();
    let localdatetime = crate::time_utils::formatted_now("%Y-%m-%d %H:%M:%S");

    // Get user information (cross-platform)
    let username = std::env::var("USER")
        .or_else(|_| std::env::var("USERNAME"))
        .unwrap_or_else(|_| "unknown".to_string());
    let hostname = std::env::var("HOSTNAME").unwrap_or_else(|_| "localhost".to_string());

    // Get command line arguments and present them as the full CLI used
    let args: Vec<String> = std::env::args().collect();
    let command_line = if args.len() > 1 {
        args[1..].join(" ")
    } else {
        "No arguments".to_string()
    };

    vec![
        "################################################################################"
            .to_string(),
        format!("# {}", album_name),
        "################################################################################"
            .to_string(),
        format!(
            "# Generated: UTC: {} localtime : {}",
            datetime_str, localdatetime
        ),
        format!("# User: {}@{}", username, hostname),
        format!("# OS: {}", std::env::consts::OS),
        format!("# Architecture: {}", std::env::consts::ARCH),
        format!(
            "# Working Directory: {}",
            std::env::current_dir()
                .unwrap_or_else(|_| std::path::PathBuf::from("."))
                .display()
        ),
        format!("# Command Line: {}", command_line),
    ]
}

/// Writes global AlbumEasy header information to the output stream
pub async fn write_globals<W: Write>(
    writer: &mut W,
    album_name: &str,
    conn_opt: Option<&rusqlite::Connection>,
    start_year: Option<i32>,
    end_year: Option<i32>,
) -> usize {
    // Load config so we can emit the values used for header formatting toggles
    let cfg = crate::config::load_effective_config("config.toml");
    let cfg_print_flag_cover = cfg.print_flag_cover.unwrap_or(true);
    let cfg_include_design = cfg.include_design.unwrap_or(true);
    let cfg_include_engraving = cfg.include_engraving.unwrap_or(true);
    let cfg_row_start_es = cfg.row_start_es_enabled.unwrap_or(true);

    // Build AlbumEasy header lines dynamically from config so the emitted
    // header matches the layout math used later in the generator.
    let page_w = cfg.album_page_width_mm.unwrap_or(216.0);
    let page_h = cfg.album_page_height_mm.unwrap_or(279.4);
    let top_margin = cfg.page_top_margin_mm.unwrap_or(10.0);
    let bottom_margin = cfg.page_bottom_margin_mm.unwrap_or(10.0);
    let left_margin = cfg.page_left_margin_mm.unwrap_or(10.0);
    let right_margin = cfg.page_right_margin_mm.unwrap_or(10.0);
    let border_outer = cfg.page_border_outer.unwrap_or(0.5);
    let border_inner1 = cfg.page_border_inner1.unwrap_or(0.1);
    let border_inner2 = cfg.page_border_inner2.unwrap_or(0.0);
    let border_spacing = cfg.page_border_spacing.unwrap_or(3.0);
    let pages_spacing_h = cfg.album_pages_spacing_h.unwrap_or(0.0);
    let pages_spacing_v = cfg.album_pages_spacing_v.unwrap_or(0.0);
    let img_new_w = cfg.extra_width_mm.unwrap_or(6.0);
    let img_new_h = cfg.extra_height_mm.unwrap_or(6.0);
    let img_preserve = cfg
        .album_stamp_img_new_setting_preserve_aspect
        .unwrap_or(true);
    let stamp_box_adj = cfg.stamp_box_adjust.unwrap_or(0.0);

    let mut lines: Vec<String> = build_album_metadata_header(album_name);
    let cfg_include_wikipedia = cfg
        .include_wikipedia_content
        .unwrap_or(cfg.fetch_wikipedia.unwrap_or(false));

    // Emit a short, unconditional marker so automated runs always have a
    // greppable line indicating the wiki-metrics subsystem was considered for
    // this album generation.
    info!(
        "WIKI_PAGE_METRICS_RUN album={} include_wikipedia={}",
        album_name, cfg_include_wikipedia
    );

    wikipedia_section::init_force_metrics_runlog(album_name, cfg_include_wikipedia);

    if !cfg_include_wikipedia {
        info!(
            "WIKI_PAGE_PAGINATION_SUMMARY album={} sections=0 pages=0 total_height=0.0 usable_height=0.0 strategy=none reason=no_wikipedia",
            album_name
        );
    }

    let mut page_counter = 0usize;
    let cfg_allow_single_large = cfg.allow_single_large_stamp_per_page.unwrap_or(true);
    let cfg_preserve_aspect = cfg
        .preserve_aspect
        .or(cfg.album_stamp_img_aspect_ratio)
        .unwrap_or(img_preserve);
    let cfg_emit_placeholder_diags = cfg.emit_placeholder_diagnostics.unwrap_or(false);
    let cfg_detailed_page_fit = cfg
        .detailed_page_fit
        .unwrap_or(cfg.detailed_page_fit_diagnostics.unwrap_or(false));

    lines.push(format!(
        "# Config: print_flag_cover={}",
        cfg_print_flag_cover
    ));
    lines.push(format!("# Config: include_design={}", cfg_include_design));
    lines.push(format!(
        "# Config: include_engraving={}",
        cfg_include_engraving
    ));
    lines.push(format!(
        "# Config: include_watermark={}",
        cfg.include_watermark.unwrap_or(true)
    ));
    lines.push(format!(
        "# Config: include_perforation={}",
        cfg.include_perforation.unwrap_or(true)
    ));
    lines.push(format!(
        "# Config: include_catalog_numbers={}",
        cfg.include_catalog_numbers.unwrap_or(true)
    ));
    lines.push(format!(
        "# Config: include_series={}",
        cfg.include_series.unwrap_or(true)
    ));
    lines.push(format!(
        "# Config: include_country={}",
        cfg.include_country.unwrap_or(true)
    ));
    lines.push(format!(
        "# Config: include_date={}",
        cfg.include_date.unwrap_or(true)
    ));
    lines.push(format!(
        "# Config: include_wikipedia_content={}",
        cfg_include_wikipedia
    ));
    lines.push(format!(
        "# Config: row_start_es_enabled={}",
        cfg_row_start_es
    ));
    lines.push(format!(
        "# Config: allow_single_large_stamp={}",
        cfg_allow_single_large
    ));
    lines.push(format!("# Config: preserve_aspect={}", cfg_preserve_aspect));
    lines.push(format!(
        "# Config: emit_placeholder_diagnostics={}",
        cfg_emit_placeholder_diags
    ));
    lines.push(format!(
        "# Config: detailed_page_fit={}",
        cfg_detailed_page_fit
    ));
    lines.push(format!(
        "# Config: stamp_heading_in_row_height={}",
        cfg.stamp_heading_in_row_height.unwrap_or(false)
    ));
    lines.push(format!(
        "# Config: pages_vspace_in_row_height={}",
        cfg.pages_vspace_in_row_height.unwrap_or(false)
    ));
    lines.push(format!(
        "# Config_SAFETY: packing_horizontal_safety_mm={:?} packing_vertical_safety_mm={:?}",
        cfg.packing_horizontal_safety_mm, cfg.packing_vertical_safety_mm
    ));
    lines.push("".to_string());
    lines.push(format!(
        "ALBUM_PAGES_SIZE  ({:.1} {:.1}) # Page size in mm (width height)",
        page_w, page_h
    ));
    lines.push("".to_string());
    // Emit margins as (left right top bottom) to match internal layout assumptions
    lines.push(format!(
        "ALBUM_PAGES_MARGINS  ({:.1} {:.1} {:.1} {:.1} )",
        left_margin, right_margin, top_margin, bottom_margin
    ));
    lines.push("".to_string());
    lines.push(format!(
        "ALBUM_PAGES_BORDER ({:.2} {:.2} {:.2} {:.2})    #outer inner1 inner2 spacing",
        border_outer, border_inner1, border_inner2, border_spacing
    ));
    lines.push("#ALBUM_PAGES_BORDER3  (0.1 0.0 0.0 3.0) #single line border".to_string());
    lines.push("".to_string());

    // Use ALBUM_PAGES_HEADER with configurable font/size/position
    let title_font = cfg
        .album_pages_title_font
        .clone()
        .unwrap_or_else(|| "HN".to_string());
    let title_size = cfg.album_pages_title_size.unwrap_or(10.0);
    let title_pos = cfg
        .album_pages_header_position
        .clone()
        .unwrap_or_else(|| "C".to_string());
    let title_body = build_header_title_body(album_name, conn_opt, start_year, end_year);
    lines.push(format!(
        "ALBUM_PAGES_HEADER ({} {} {} \"{}\")",
        title_font, title_size as i32, title_pos, title_body
    ));
    lines.push("".to_string());
    lines.push(format!(
        "ALBUM_PAGES_SPACING ({:.1} {:.1})",
        pages_spacing_h, pages_spacing_v
    ));
    lines.push("".to_string());
    lines.push(format!(
        "ALBUM_STAMP_IMG_ASPECT_RATIO ({}) ",
        cfg_preserve_aspect
    ));

    // Emit color overrides if present in config
    if let Some(ref c) = cfg.color_album_border {
        lines.push(format!("COLOR_ALBUM_BORDER({})", c));
    }
    if let Some(ref c) = cfg.color_album_footer {
        lines.push(format!("COLOR_ALBUM_FOOTER({})", c));
    }
    if let Some(ref c) = cfg.color_album_header {
        lines.push(format!("COLOR_ALBUM_HEADER({})", c));
    }
    if let Some(ref c) = cfg.color_album_title {
        lines.push(format!("COLOR_ALBUM_TITLE({})", c));
    }
    if let Some(ref c) = cfg.color_album_margin_txt {
        lines.push(format!("COLOR_ALBUM_MARGIN_TXT({})", c));
    }
    if let Some(ref c) = cfg.color_stamp_border {
        lines.push(format!("COLOR_STAMP_BORDER({})", c));
    }
    if let Some(ref c) = cfg.color_stamp_heading {
        lines.push(format!("COLOR_STAMP_HEADING({})", c));
    }
    if let Some(ref c) = cfg.color_stamp_text {
        lines.push(format!("COLOR_STAMP_TEXT({})", c));
    }
    if let Some(ref c) = cfg.color_stamp_background {
        lines.push(format!("COLOR_STAMP_BACKGROUND({})", c));
    }
    lines.push("".to_string());
    lines.push("#ALBUM_PAGES_NUMBER (TN 10 R)".to_string());

    if cfg.album_pages_footer_number_enabled.unwrap_or(true) {
        let foot_font = cfg
            .album_pages_footer_number_font
            .clone()
            .unwrap_or_else(|| "HN".to_string());
        let foot_size = cfg.album_pages_footer_number_size.unwrap_or(10.0);
        let foot_pos = cfg
            .album_pages_footer_number_position
            .clone()
            .unwrap_or_else(|| "C".to_string());
        let foot_start = cfg.album_pages_footer_number_start.unwrap_or(1);
        let foot_before = cfg
            .album_pages_footer_number_before
            .clone()
            .unwrap_or_else(|| "Page ".to_string());
        let foot_after = cfg
            .album_pages_footer_number_after
            .clone()
            .unwrap_or_else(|| " of $PAGES$".to_string());
        lines.push(format!(
            "ALBUM_PAGES_FOOTER_NUMBER ({} {} {} {} \"{}\" \"{}\")",
            foot_font, foot_size as i32, foot_pos, foot_start, foot_before, foot_after
        ));
    }
    lines.push("".to_string());
    lines.push(format!(
        "ALBUM_STAMP_IMG_NEW_SETTING ({:.1} {:.1} {})",
        img_new_w, img_new_h, img_preserve
    ));
    lines.push("".to_string());
    lines.push("ROW_ALIGN_TOP".to_string());
    lines.push("".to_string());
    lines.push("# The stamp boxes in this album are sized approximately".to_string());
    lines.push("# 4mm larger than the actual stamps giving a 2mm border".to_string());
    lines.push("# To have the boxes drawn the actual stamp size use".to_string());
    lines.push("#STAMP_BOXES_SIZE_ADJUST(-4.0)".to_string());
    lines.push("# To increase the border, e.g by 1mm use STAMP_BOXES_SIZE_ADJUST(2.0)".to_string());
    lines.push(format!("STAMP_BOXES_SIZE_ADJUST ({:.1})", stamp_box_adj));
    let heading_pad = cfg.stamp_heading_padding.unwrap_or(2.5);
    lines.push(format!("STAMP_HEADING_PADDING ({:.1})", heading_pad));

    // Emit each global line, ensuring PAGE_START precedes any PAGE_ command.
    let mut last_was_page_start = false;
    for line in lines.iter() {
        let trimmed = line.trim();
        if trimmed.starts_with("PAGE_") {
            if !last_was_page_start {
                let _ = layout::write_page_start(writer);
                if cfg_row_start_es {
                    let _ = layout::emit_row_start(writer, RowSpacingMode::FS, &cfg);
                }
                last_was_page_start = true;
            }
            let _ = writeln!(writer, "{}", line);
            continue;
        }

        if trimmed == "PAGE_START" {
            let _ = layout::write_page_start(writer);
            if cfg_row_start_es {
                let _ = layout::emit_row_start(writer, RowSpacingMode::FS, &cfg);
            }
            last_was_page_start = true;
            continue;
        }

        let _ = writeln!(writer, "{}", line);
        last_was_page_start = false;
    }

    if cfg_print_flag_cover {
        page_counter =
            cover_page::emit_cover_page(writer, album_name, &cfg, cfg_row_start_es, page_counter)
                .await;
    }

    // Emit collector-authored country_intro text blocks from album_text_blocks
    // independently of print_flag_cover. Legacy wikipedia_cache.db auto-emission
    // remains as a fallback when no country_intro block exists and include_wikipedia=true.
    let country_intro_blocks: Vec<crate::db_utils::text_blocks::AlbumTextBlock> = conn_opt
        .and_then(|c| crate::db_utils::text_blocks::list_enabled_text_blocks(c, None).ok())
        .unwrap_or_default()
        .into_iter()
        .filter(|b| b.anchor_type.eq_ignore_ascii_case("country_intro"))
        .collect();

    if !country_intro_blocks.is_empty() {
        for block in &country_intro_blocks {
            if crate::db_utils::text_blocks::emit_text_block_for_album(writer, block, true).is_ok()
            {
                page_counter += 1;
            }
        }
    } else if cfg_print_flag_cover && cfg_include_wikipedia {
        page_counter = wikipedia_section::add_wikipedia_section(
            writer,
            album_name,
            &cfg,
            page_counter,
            conn_opt,
        );
    }

    page_counter
}

fn build_header_title_body(
    album_name: &str,
    conn_opt: Option<&rusqlite::Connection>,
    start_year: Option<i32>,
    end_year: Option<i32>,
) -> String {
    use chrono::Datelike;
    let db_min_year = conn_opt.and_then(|c| {
        c.query_row("SELECT MIN(year) FROM stamps", [], |r| {
            r.get::<_, Option<i32>>(0)
        })
        .ok()
        .flatten()
    });
    let db_max_year = conn_opt.and_then(|c| {
        c.query_row("SELECT MAX(year) FROM stamps", [], |r| {
            r.get::<_, Option<i32>>(0)
        })
        .ok()
        .flatten()
    });
    let current_year = chrono::Utc::now().year();
    match (start_year, end_year) {
        (Some(s), Some(e)) => {
            if s == e {
                format!("{} {}", album_name, s)
            } else {
                format!("{} - {} - {}", album_name, s, e)
            }
        }
        (Some(s), None) => {
            let maxy = db_max_year.unwrap_or(current_year);
            if s == maxy {
                format!("{} {}", album_name, s)
            } else {
                format!("{} - {} - {}", album_name, s, maxy)
            }
        }
        (None, Some(e)) => {
            let miny = db_min_year.unwrap_or(current_year);
            if miny == e {
                format!("{} {}", album_name, e)
            } else {
                format!("{} - {} - {}", album_name, miny, e)
            }
        }
        (None, None) => album_name.to_string(),
    }
}

#[cfg(test)]
mod tests;
