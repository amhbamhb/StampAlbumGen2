//! Review UI live stamp preview and series header preview builders.

use super::sorting::sort_stamps_by_mode;
use super::stamp_text::{
    build_stamp_text_with_policy, effective_policy_wrap_width_mm, field_visibility_for_stamp,
    format_preview_text_with_policy, load_effective_stamp_text_policy, resolve_vis,
    series_field_visibility,
};
use crate::album_globals::constants::MONTH_NAMES;
use crate::album_globals::helpers::{
    build_date_page_text_centre_template, build_engraving_page_text_centre_template,
    build_page_text_template, build_series_page_text_centre_template,
    build_watermark_page_text_centre_template,
};
use crate::album_globals::structs::Stamp;
use crate::album_utils::clean_text;
use crate::image_utils::estimate_real_dimensions;
use rusqlite::Connection;
use std::path::Path;

/// Exact `config.toml`-driven heading, caption, and box geometry preview for a
/// single stamp row, consumed by the Review UI Stamp Style modal so collectors
/// see the exact same multi-line caption and heading that will print in Native PDF.
#[derive(Clone, Debug, serde::Serialize)]
pub struct StampPreviewText {
    pub heading: String,
    pub left: String,
    pub centre: String,
    pub right: String,
    pub est_width_mm: f64,
    pub est_height_mm: f64,
    pub base_box_width_mm: f64,
    pub base_box_height_mm: f64,
    pub stamp_box_adjust_mm: f64,
    pub usable_page_width_mm: f64,
    pub usable_page_height_mm: f64,
    pub heading_font: String,
    pub heading_size_pt: f64,
    pub caption_font: String,
    pub caption_size_pt: f64,
    pub include_catalog_numbers: bool,
}

pub(super) fn unescape_preview_newlines(raw: &str) -> String {
    raw.replace(" \\n ", "\n").replace("\\n", "\n")
}

/// Build the exact `config.toml`-formatted heading and left/centre/right caption
/// for a stamp by SQLite `rowid`, matching `generate_album_output_conn`.
pub fn preview_stamp_text_for_rowid(
    conn: &Connection,
    rowid: i64,
    album_name: &str,
    db_path: &str,
) -> Result<StampPreviewText, String> {
    let album_dir = Path::new(db_path).parent();
    let config = match album_dir {
        Some(dir) => crate::config::load_config_with_override("config.toml", dir),
        None => crate::config::load_effective_config("config.toml"),
    };
    let stamp_text_policy = load_effective_stamp_text_policy(&config, album_dir);
    preview_stamp_text_for_rowid_with_policy(
        conn,
        rowid,
        album_name,
        &config,
        stamp_text_policy.as_ref(),
    )
}

pub fn preview_stamp_text_for_rowid_with_config(
    conn: &Connection,
    rowid: i64,
    album_name: &str,
    config: &crate::config::Config,
) -> Result<StampPreviewText, String> {
    preview_stamp_text_for_rowid_with_policy(conn, rowid, album_name, config, None)
}

pub fn preview_stamp_text_for_rowid_with_policy(
    conn: &Connection,
    rowid: i64,
    album_name: &str,
    config: &crate::config::Config,
    stamp_text_policy: Option<&crate::native_pdf::stamp_text::StampTextPolicy>,
) -> Result<StampPreviewText, String> {
    let (series, year, sg_number, image_path, db_catalog_code): (
        String,
        i32,
        String,
        String,
        String,
    ) = conn
        .query_row(
            "SELECT COALESCE(series, ''), COALESCE(year, 0), COALESCE(sg_number, ''), \
             COALESCE(image_path, ''), COALESCE(catalog_code, '') \
             FROM stamps WHERE rowid = ?1",
            [rowid],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
        )
        .map_err(|e| format!("Stamp rowid {rowid} not found: {e}"))?;

    let year_opt = if year > 0 { Some(year) } else { None };
    let fetched = crate::album_globals::generator::helpers::fetch_and_filter_stamps(
        conn, &series, year_opt, year_opt,
    )
    .map_err(|e| format!("Failed to load stamp metadata for preview: {e}"))?;

    let target_sg = sg_number.trim();
    let target_img = image_path.trim();
    let stamp = fetched
        .iter()
        .find(|s| {
            s.attrs.get("sg_number").map(|v| v.trim()).unwrap_or("") == target_sg
                && s.image_path.trim() == target_img
        })
        .or_else(|| {
            fetched
                .iter()
                .find(|s| s.attrs.get("sg_number").map(|v| v.trim()).unwrap_or("") == target_sg)
        })
        .or_else(|| fetched.first())
        .cloned()
        .ok_or_else(|| format!("No stamp record matched rowid {rowid} in series '{series}'"))?;

    let cfg_defaults = crate::config::Config::default();
    let reference_width_mm = config
        .reference_width_mm
        .unwrap_or_else(|| cfg_defaults.reference_width_mm.unwrap_or(25.0))
        as f64;
    let reference_height_mm = config
        .reference_height_mm
        .unwrap_or_else(|| cfg_defaults.reference_height_mm.unwrap_or(30.0))
        as f64;
    let extra_width_mm = config.extra_width_mm.unwrap_or(0.0) as f64;
    let extra_height_mm = config.extra_height_mm.unwrap_or(0.0) as f64;
    let stamp_box_adjust_mm = config.stamp_box_adjust.unwrap_or(0.0) as f64;

    let (mm_per_pixel_w, mm_per_pixel_h) = crate::image_utils::calc_mm_per_pixel_embedded(
        reference_width_mm as f32,
        reference_height_mm as f32,
    )
    .unwrap_or((0.15_f32, 0.15_f32));

    let colnect_w = stamp
        .attrs
        .get("colnect_width_mm")
        .and_then(|v| v.trim().parse::<f64>().ok())
        .filter(|v| v.is_finite() && *v > 0.0);
    let colnect_h = stamp
        .attrs
        .get("colnect_height_mm")
        .and_then(|v| v.trim().parse::<f64>().ok())
        .filter(|v| v.is_finite() && *v > 0.0);

    let (est_width_mm, est_height_mm) = if let (Some(cw), Some(ch)) = (colnect_w, colnect_h) {
        (cw, ch)
    } else if let (Some(pw), Some(ph)) = (stamp.image_width_px, stamp.image_height_px) {
        (
            (pw as f64) * (mm_per_pixel_w as f64),
            (ph as f64) * (mm_per_pixel_h as f64),
        )
    } else {
        let full_img = crate::file_utils::resolve_album_image_path(album_name, &stamp.image_path);
        if let Some((w, h)) =
            estimate_real_dimensions(&full_img.to_string_lossy(), mm_per_pixel_w, mm_per_pixel_h)
        {
            (w as f64, h as f64)
        } else {
            (reference_width_mm, reference_height_mm)
        }
    };

    let base_box_width_mm = est_width_mm + extra_width_mm + stamp_box_adjust_mm;
    let base_box_height_mm = est_height_mm + extra_height_mm + stamp_box_adjust_mm;
    let (rot_est_w, rot_est_h) = stamp
        .attrs
        .get("native_style_json")
        .map(|j| {
            crate::native_pdf::stamp_style::rotated_dimensions_from_json(
                j,
                est_width_mm,
                est_height_mm,
            )
        })
        .unwrap_or((est_width_mm, est_height_mm));
    let style_delta = stamp
        .attrs
        .get("native_style_json")
        .map(|j| crate::native_pdf::stamp_style::box_size_adjust_from_json(j))
        .unwrap_or(0.0);
    let emit_w = (rot_est_w + extra_width_mm + stamp_box_adjust_mm + style_delta).max(10.0);
    let emit_h = (rot_est_h + extra_height_mm + stamp_box_adjust_mm + style_delta).max(10.0);

    let text = build_stamp_text_with_policy(&stamp, config, emit_w, emit_h, stamp_text_policy);

    let sgnum = if let Some(catalog_number) = stamp.attrs.get("catalog_number") {
        clean_text(catalog_number)
    } else if let Some(scott) = stamp.attrs.get("scott_number") {
        clean_text(scott)
    } else {
        clean_text(stamp.attrs.get("sg_number").unwrap_or(&String::new()))
    };
    let default_code =
        crate::catalog::normalize_catalog_type(&config.effective_default_catalog_code());
    let heading_catalog_code = if !db_catalog_code.trim().is_empty() {
        crate::catalog::normalize_catalog_type(&db_catalog_code)
    } else {
        stamp
            .attrs
            .get("catalog_code")
            .map(|v| crate::catalog::normalize_catalog_type(v))
            .filter(|v| !v.trim().is_empty())
            .unwrap_or(default_code)
    };
    let vis = field_visibility_for_stamp(&stamp);
    let include_catalog_numbers = resolve_vis(
        &vis,
        "catalog_numbers",
        config.include_catalog_numbers.unwrap_or(true),
    );
    let include_perforation = resolve_vis(
        &vis,
        "perforation",
        config.include_perforation.unwrap_or(true),
    );
    let heading_label = if include_catalog_numbers {
        crate::album_globals::generator::emit::resolve_stamp_heading_label(
            config,
            Some(heading_catalog_code.as_str()),
        )
    } else {
        String::new()
    };
    let sh_font = config
        .stamp_heading_font
        .clone()
        .unwrap_or_else(|| "HN".to_string());
    let sh_size = config.stamp_heading_size.unwrap_or(10.0) as f64;
    let stamp_name = if resolve_vis(&vis, "stamp_name", true) {
        stamp.attrs.get("colnect_name").map(|s| s.as_str())
    } else {
        None
    };
    let heading_perforation = stamp
        .attrs
        .get("colnect_perforation")
        .or_else(|| stamp.attrs.get("perforation"))
        .map(|s| s.as_str());
    let wrap_w = effective_policy_wrap_width_mm(stamp_text_policy, emit_w, config);
    let heading = crate::album_globals::generator::emit::format_stamp_heading_with_policy(
        &heading_label,
        &sgnum,
        stamp_name,
        heading_perforation,
        include_perforation,
        emit_w,
        &sh_font,
        sh_size as i32,
        stamp_text_policy,
    )
    .map(|h| format_preview_text_with_policy(&sh_font, sh_size, &h, wrap_w))
    .unwrap_or_default();

    let page_width = config.album_page_width_mm.unwrap_or(215.9) as f64;
    let page_height = config.album_page_height_mm.unwrap_or(279.4) as f64;
    let left_margin = config.page_left_margin_mm.unwrap_or(15.0) as f64;
    let right_margin = config.page_right_margin_mm.unwrap_or(15.0) as f64;
    let top_margin = config.page_top_margin_mm.unwrap_or(15.0) as f64;
    let bottom_margin = config.page_bottom_margin_mm.unwrap_or(15.0) as f64;
    let border_outer = config.page_border_outer.unwrap_or(0.5) as f64;
    let border_inner1 = config.page_border_inner1.unwrap_or(0.1) as f64;
    let border_inner2 = config.page_border_inner2.unwrap_or(0.0) as f64;
    let border_spacing = config.page_border_spacing.unwrap_or(1.0) as f64;
    let border_inset = 2.0 * (border_outer + border_inner1 + border_inner2 + border_spacing);
    let usable_page_width_mm = (page_width - left_margin - right_margin - border_inset).max(40.0);
    let usable_page_height_mm = (page_height - top_margin - bottom_margin - border_inset).max(60.0);

    let caption_font = config
        .row_start_es_font
        .clone()
        .unwrap_or_else(|| "HN".to_string());
    let caption_size_pt = config.row_start_es_size.unwrap_or(6.0) as f64;

    Ok(StampPreviewText {
        heading,
        left: format_preview_text_with_policy(&caption_font, caption_size_pt, &text.left, wrap_w),
        centre: format_preview_text_with_policy(
            &caption_font,
            caption_size_pt,
            &text.centre,
            wrap_w,
        ),
        right: format_preview_text_with_policy(&caption_font, caption_size_pt, &text.right, wrap_w),
        est_width_mm,
        est_height_mm,
        base_box_width_mm,
        base_box_height_mm,
        stamp_box_adjust_mm,
        usable_page_width_mm,
        usable_page_height_mm,
        heading_font: sh_font,
        heading_size_pt: sh_size,
        caption_font,
        caption_size_pt,
        include_catalog_numbers,
    })
}

#[derive(Clone, Debug, Default, serde::Deserialize)]
#[serde(default)]
pub struct StampDraftPreviewRequest {
    pub rowid: Option<i64>,
    pub sg_number: String,
    pub catalog_code: String,
    pub year: i32,
    pub series: String,
    pub description: String,
    pub watermark: String,
    pub design: String,
    pub engraving: String,
    pub perforation: String,
    pub context: String,
    pub width: String,
    pub height: String,
    pub colnect_id: Option<String>,
    pub colnect_page_url: String,
    pub colnect_name: String,
    pub colnect_catalog_codes: String,
    pub colnect_country: String,
    pub colnect_width: String,
    pub colnect_height: String,
    pub colnect_format: String,
    pub colnect_emission: String,
    pub colnect_printing: String,
    pub colnect_paper: String,
    pub colnect_gum: String,
    pub colnect_ord_mi: String,
    pub colnect_ord_sn: String,
    pub colnect_ord_yt: String,
    pub colnect_face_value: String,
    pub colnect_currency: String,
    pub colnect_ord_sg: String,
    pub colnect_expiry_date: String,
    pub colnect_print_run: String,
    pub colnect_colors: String,
    pub colnect_parent_item: String,
    pub colnect_variant: String,
    pub colnect_overprint_variant: String,
    pub colnect_score: String,
    pub colnect_accuracy: String,
    pub colnect_list: String,
    pub colnect_quantity: String,
    pub colnect_condition: String,
    pub colnect_public_note: String,
    pub colnect_private_note: String,
    pub field_visibility: std::collections::BTreeMap<String, bool>,
}

#[derive(Clone, Debug, serde::Serialize)]
pub struct StampLivePreviewResponse {
    pub series_header_lines: Vec<String>,
    pub heading: String,
    pub left: String,
    pub centre: String,
    pub right: String,
    pub config_defaults: std::collections::BTreeMap<String, bool>,
    pub effective_visibility: std::collections::BTreeMap<String, bool>,
    pub override_count: usize,
}

pub(super) fn build_series_header_commands(
    series: &str,
    first_stamp: Option<&Stamp>,
    config: &crate::config::Config,
    vis: &std::collections::BTreeMap<String, bool>,
) -> Vec<String> {
    let mut out = Vec::new();
    let name_line = clean_text(series.trim())
        .replace('\n', " ")
        .replace("  ", " ");
    if resolve_vis(vis, "series", config.include_series.unwrap_or(true)) && !name_line.is_empty() {
        let tmpl = build_series_page_text_centre_template(config);
        let safe = name_line.replace('"', "\\\"");
        out.push(tmpl.replace("{}", &safe));
    }
    if let Some(stamp) = first_stamp {
        if resolve_vis(vis, "date", config.include_date.unwrap_or(true)) {
            let date_pattern_cfg = config
                .header_formatting
                .as_ref()
                .and_then(|hf| hf.date_pattern.clone());
            let date_format_cfg = config
                .header_formatting
                .as_ref()
                .and_then(|hf| hf.date_format.clone())
                .unwrap_or_else(|| "commas".to_string());
            let year = stamp.attrs.get("year").map(|s| s.trim()).unwrap_or("");
            let day = stamp.attrs.get("day").map(|s| s.trim()).unwrap_or("");
            let month_num = stamp.attrs.get("month_num").map(|s| s.trim()).unwrap_or("");
            let month_raw = stamp.attrs.get("month").map(|s| s.trim()).unwrap_or("");
            let month = if !month_raw.is_empty() {
                month_raw.to_string()
            } else if let Ok(mn) = month_num.parse::<usize>()
                && (1..=12).contains(&mn)
            {
                MONTH_NAMES[mn].to_string()
            } else {
                String::new()
            };
            let pattern_is_complete = !year.is_empty() && !month.is_empty() && !day.is_empty();
            let mut date_text = if let Some(pattern) = date_pattern_cfg {
                if pattern_is_complete {
                    pattern
                        .replace("{year}", year)
                        .replace("{month}", &month)
                        .replace("{month_num}", month_num)
                        .replace("{day}", day)
                } else {
                    String::new()
                }
            } else {
                String::new()
            };
            if date_text.is_empty() {
                if !year.is_empty() {
                    if date_format_cfg == "dashes" {
                        if !month.is_empty() && !day.is_empty() {
                            date_text = format!("{} - {} - {}", month, day, year);
                        } else if !month.is_empty() {
                            date_text = format!("{} - {}", month, year);
                        } else {
                            date_text = year.to_string();
                        }
                    } else if !month.is_empty() && !day.is_empty() {
                        date_text = format!("{} {}, {}", month, day, year);
                    } else if !month.is_empty() {
                        date_text = format!("{} {}", month, year);
                    } else {
                        date_text = year.to_string();
                    }
                } else if !month.is_empty() && !day.is_empty() {
                    if date_format_cfg == "dashes" {
                        date_text = format!("{} - {}", month, day);
                    } else {
                        date_text = format!("{} {}", month, day);
                    }
                } else if !month.is_empty() {
                    date_text = month;
                }
            }
            if !date_text.is_empty() {
                let tmpl = build_date_page_text_centre_template(config);
                let safe = date_text.replace('"', "\\\"");
                out.push(tmpl.replace("{}", &safe));
            }
        }
        let watermark = clean_text(
            stamp
                .attrs
                .get("watermark")
                .map(String::as_str)
                .unwrap_or("")
                .trim(),
        )
        .replace('\n', " ")
        .replace("  ", " ");
        if resolve_vis(vis, "watermark", config.include_watermark.unwrap_or(true))
            && !watermark.is_empty()
        {
            let tmpl = build_watermark_page_text_centre_template(config);
            let text = format!("Watermark: {}", watermark);
            let safe = text.replace('"', "\\\"");
            out.push(tmpl.replace("{}", &safe));
        }
        let design_field = stamp
            .attrs
            .get("design")
            .map(String::as_str)
            .unwrap_or("")
            .replace('\n', " ")
            .replace("  ", " ");
        let design_raw = design_field
            .split("Engraving:")
            .next()
            .unwrap_or("")
            .split("Perforation:")
            .next()
            .unwrap_or("")
            .trim()
            .to_string();
        let perforation_from_col = stamp
            .attrs
            .get("perforation")
            .map(|s| s.trim())
            .unwrap_or("");
        let perforation_raw = if !perforation_from_col.is_empty() {
            perforation_from_col.to_string()
        } else {
            design_field
                .split("Perforation:")
                .nth(1)
                .map(|p| {
                    p.split("Engraving:")
                        .next()
                        .unwrap_or("")
                        .trim()
                        .to_string()
                })
                .unwrap_or_default()
        };
        let perforation = clean_text(&perforation_raw);
        if resolve_vis(
            vis,
            "perforation",
            config.include_perforation.unwrap_or(true),
        ) && !perforation.is_empty()
        {
            let tmpl = build_page_text_template(config, "centre");
            let text = format!("Perforation: {}", perforation);
            let safe = text.replace('"', "\\\"");
            out.push(tmpl.replace("{}", &safe));
        }
        let engraving_from_col = stamp.attrs.get("engraving").map(|s| s.trim()).unwrap_or("");
        let engraving_raw = if !engraving_from_col.is_empty() {
            engraving_from_col.to_string()
        } else {
            design_field
                .split("Engraving:")
                .nth(1)
                .map(|p| {
                    p.split("Perforation:")
                        .next()
                        .unwrap_or("")
                        .trim()
                        .to_string()
                })
                .unwrap_or_default()
        };
        let design = clean_text(&design_raw);
        let engraving = clean_text(&engraving_raw);
        if resolve_vis(vis, "engraving", config.include_engraving.unwrap_or(true))
            && !engraving.is_empty()
        {
            let tmpl = build_engraving_page_text_centre_template(config);
            let text = format!("Engraving: {}", engraving);
            let safe = text.replace('"', "\\\"");
            out.push(tmpl.replace("{}", &safe));
        }
        if resolve_vis(vis, "design", config.include_design.unwrap_or(true)) && !design.is_empty() {
            let tmpl = build_page_text_template(config, "centre");
            let text = format!("Design: {}", design);
            let safe = text.replace('"', "\\\"");
            out.push(tmpl.replace("{}", &safe));
        }
    }
    out
}

pub(super) fn extract_albumeasy_quoted_text(cmd: &str) -> String {
    let mut chars = cmd.chars();
    while let Some(c) = chars.next() {
        if c == '"' {
            let mut out = String::new();
            while let Some(ch) = chars.next() {
                if ch == '\\' {
                    match chars.next() {
                        Some('n') => out.push('\n'),
                        Some('"') => out.push('"'),
                        Some('\\') => out.push('\\'),
                        Some(other) => {
                            out.push('\\');
                            out.push(other);
                        }
                        None => out.push('\\'),
                    }
                } else if ch == '"' {
                    return out;
                } else {
                    out.push(ch);
                }
            }
            return out;
        }
    }
    cmd.trim().to_string()
}

pub(super) fn format_series_header_preview_lines(
    series: &str,
    stamp: &Stamp,
    config: &crate::config::Config,
    vis: &std::collections::BTreeMap<String, bool>,
) -> Vec<String> {
    build_series_header_commands(series, Some(stamp), config, vis)
        .into_iter()
        .map(|cmd| extract_albumeasy_quoted_text(&cmd))
        .filter(|line| !line.trim().is_empty())
        .collect()
}

/// Build a real-time preview of Series Header, Stamp Heading, and Stamp Caption text
/// from unsaved Edit Stamp form fields and per-field print visibility toggles.
pub fn preview_stamp_draft_for_edit(
    conn: &Connection,
    db_path: &str,
    album_name: &str,
    req: &StampDraftPreviewRequest,
) -> Result<StampLivePreviewResponse, String> {
    let album_dir = Path::new(db_path).parent();
    let config = match album_dir {
        Some(dir) => crate::config::load_config_with_override("config.toml", dir),
        None => crate::config::load_effective_config("config.toml"),
    };
    let stamp_text_policy = load_effective_stamp_text_policy(&config, album_dir);
    preview_stamp_draft_with_policy(conn, album_name, &config, req, stamp_text_policy.as_ref())
}

pub fn preview_stamp_draft_with_config(
    conn: &Connection,
    album_name: &str,
    config: &crate::config::Config,
    req: &StampDraftPreviewRequest,
) -> Result<StampLivePreviewResponse, String> {
    preview_stamp_draft_with_policy(conn, album_name, config, req, None)
}

pub fn preview_stamp_draft_with_policy(
    conn: &Connection,
    album_name: &str,
    config: &crate::config::Config,
    req: &StampDraftPreviewRequest,
    stamp_text_policy: Option<&crate::native_pdf::stamp_text::StampTextPolicy>,
) -> Result<StampLivePreviewResponse, String> {
    let default_code =
        crate::catalog::normalize_catalog_type(&config.effective_default_catalog_code());

    // Seed non-edited DB columns (denomination, color, mint/used, month/day, image dimensions,
    // colnect_id, saved native_style_json) using the same loader rules as album generation.
    let loaded_row = req.rowid.and_then(|rowid| {
        crate::album_globals::generator::helpers::load_stamp_stub_and_meta_by_rowid(conn, rowid)
            .ok()
            .flatten()
    });
    let orig_identity = loaded_row.as_ref().map(|(stub, _)| {
        (
            stub.series.clone(),
            stub.year,
            stub.sg_number.clone(),
            stub.image_path.clone(),
        )
    });
    let (mut draft_stub, mut draft_meta) = loaded_row.unwrap_or_else(|| {
        (
            crate::album_globals::generator::helpers::empty_stamp_stub(),
            crate::album_globals::generator::helpers::StoredColnectMeta::default(),
        )
    });

    // Overlay only the editable stamps-table columns using the exact precedence used after Save.
    draft_stub.series = req.series.trim().to_string();
    draft_stub.year = req.year;
    draft_stub.sg_number = req.sg_number.trim().to_string();
    draft_stub.description = req.description.trim().to_string();
    draft_stub.watermark = req.watermark.trim().to_string();
    draft_stub.design = req.design.trim().to_string();
    draft_stub.engraving = req.engraving.trim().to_string();
    draft_stub.perforation = req.perforation.trim().to_string();

    if let Some(ref cid) = req.colnect_id {
        draft_meta.colnect_id = cid.trim().to_string();
    }
    draft_meta.catalog_code = crate::catalog::normalize_catalog_type(&req.catalog_code);
    draft_meta.colnect_name = req.colnect_name.trim().to_string();
    draft_meta.colnect_catalog_codes = req.colnect_catalog_codes.trim().to_string();
    draft_meta.colnect_width = if !req.colnect_width.trim().is_empty() {
        req.colnect_width.trim().to_string()
    } else {
        req.width.trim().to_string()
    };
    draft_meta.colnect_height = if !req.colnect_height.trim().is_empty() {
        req.colnect_height.trim().to_string()
    } else {
        req.height.trim().to_string()
    };
    draft_meta.colnect_format = req.colnect_format.trim().to_string();
    draft_meta.colnect_emission = req.colnect_emission.trim().to_string();
    draft_meta.colnect_printing = req.colnect_printing.trim().to_string();
    draft_meta.colnect_paper = req.colnect_paper.trim().to_string();
    draft_meta.colnect_gum = req.colnect_gum.trim().to_string();
    draft_meta.colnect_expiry_date = req.colnect_expiry_date.trim().to_string();
    draft_meta.colnect_print_run = req.colnect_print_run.trim().to_string();
    draft_meta.colnect_face_value = req.colnect_face_value.trim().to_string();
    draft_meta.colnect_currency = req.colnect_currency.trim().to_string();
    draft_meta.colnect_colors = req.colnect_colors.trim().to_string();
    draft_meta.colnect_parent_item = req.colnect_parent_item.trim().to_string();
    draft_meta.colnect_variant = req.colnect_variant.trim().to_string();
    draft_meta.colnect_overprint_variant = req.colnect_overprint_variant.trim().to_string();
    draft_meta.colnect_score = req.colnect_score.trim().to_string();
    draft_meta.colnect_accuracy = req.colnect_accuracy.trim().to_string();
    draft_meta.colnect_list = req.colnect_list.trim().to_string();
    draft_meta.colnect_quantity = req.colnect_quantity.trim().to_string();
    draft_meta.colnect_condition = req.colnect_condition.trim().to_string();
    draft_meta.colnect_public_note = req.colnect_public_note.trim().to_string();
    draft_meta.colnect_private_note = req.colnect_private_note.trim().to_string();
    draft_meta.colnect_ord_sg = req.colnect_ord_sg.trim().to_string();

    let norm_vis =
        crate::native_pdf::stamp_style::normalize_field_visibility_map(&req.field_visibility);
    draft_meta.native_style_json = crate::native_pdf::stamp_style::merge_field_visibility_into_json(
        &draft_meta.native_style_json,
        &norm_vis,
    );

    let stamp = crate::album_globals::generator::helpers::build_stamp_from_stub_and_meta(
        conn,
        &draft_stub,
        Some(&draft_meta),
        &default_code,
        true,
        false,
    )
    .map_err(|e| format!("failed to build draft stamp preview: {}", e))?;

    let cfg_defaults = crate::config::Config::default();
    let reference_width_mm = config
        .reference_width_mm
        .unwrap_or_else(|| cfg_defaults.reference_width_mm.unwrap_or(25.0))
        as f64;
    let reference_height_mm = config
        .reference_height_mm
        .unwrap_or_else(|| cfg_defaults.reference_height_mm.unwrap_or(30.0))
        as f64;
    let extra_width_mm = config.extra_width_mm.unwrap_or(0.0) as f64;
    let extra_height_mm = config.extra_height_mm.unwrap_or(0.0) as f64;
    let stamp_box_adjust_mm = config.stamp_box_adjust.unwrap_or(0.0) as f64;
    let (mm_per_pixel_w, mm_per_pixel_h) = crate::image_utils::calc_mm_per_pixel_embedded(
        reference_width_mm as f32,
        reference_height_mm as f32,
    )
    .unwrap_or((0.15_f32, 0.15_f32));

    let colnect_w = stamp
        .attrs
        .get("colnect_width_mm")
        .and_then(|v| v.trim().parse::<f64>().ok())
        .filter(|v| v.is_finite() && *v > 0.0);
    let colnect_h = stamp
        .attrs
        .get("colnect_height_mm")
        .and_then(|v| v.trim().parse::<f64>().ok())
        .filter(|v| v.is_finite() && *v > 0.0);
    let (est_w, est_h) = if let (Some(cw), Some(ch)) = (colnect_w, colnect_h) {
        (cw, ch)
    } else if let (Some(pw), Some(ph)) = (stamp.image_width_px, stamp.image_height_px) {
        (
            (pw as f64) * (mm_per_pixel_w as f64),
            (ph as f64) * (mm_per_pixel_h as f64),
        )
    } else if !stamp.image_path.trim().is_empty() {
        let full_img = crate::file_utils::resolve_album_image_path(album_name, &stamp.image_path);
        if let Some((w, h)) =
            estimate_real_dimensions(&full_img.to_string_lossy(), mm_per_pixel_w, mm_per_pixel_h)
        {
            (w as f64, h as f64)
        } else {
            (reference_width_mm, reference_height_mm)
        }
    } else {
        (reference_width_mm, reference_height_mm)
    };

    // Match saved-row preview wrapping: apply saved rotation and per-stamp box_size_adjust_mm.
    let (rot_est_w, rot_est_h) = stamp
        .attrs
        .get("native_style_json")
        .map(|j| crate::native_pdf::stamp_style::rotated_dimensions_from_json(j, est_w, est_h))
        .unwrap_or((est_w, est_h));
    let style_delta = stamp
        .attrs
        .get("native_style_json")
        .map(|j| crate::native_pdf::stamp_style::box_size_adjust_from_json(j))
        .unwrap_or(0.0);
    let emit_w = (rot_est_w + extra_width_mm + stamp_box_adjust_mm + style_delta).max(10.0);
    let emit_h = (rot_est_h + extra_height_mm + stamp_box_adjust_mm + style_delta).max(10.0);

    let text = build_stamp_text_with_policy(&stamp, config, emit_w, emit_h, stamp_text_policy);

    // Substitute the draft into its resulting series so series-header preview uses
    // generation's exact first-stamp metadata and series-wide visibility merge rules.
    let target_series = req.series.trim();
    let year_opt = if req.year > 0 { Some(req.year) } else { None };
    let mut series_stamps: Vec<Stamp> = if !target_series.is_empty() {
        crate::album_globals::generator::helpers::fetch_and_filter_stamps(
            conn,
            target_series,
            year_opt,
            year_opt,
        )
        .unwrap_or_default()
    } else {
        Vec::new()
    };
    let mut replaced = false;
    if let Some((ref orig_series, orig_year, ref orig_sg, ref orig_img)) = orig_identity
        && orig_series.trim() == target_series
        && (orig_year == req.year || year_opt.is_none())
        && let Some(pos) = series_stamps
            .iter()
            .position(|s| {
                s.attrs.get("sg_number").map(|v| v.trim()).unwrap_or("") == orig_sg.trim()
                    && s.image_path.trim() == orig_img.trim()
            })
            .or_else(|| {
                series_stamps.iter().position(|s| {
                    s.attrs.get("sg_number").map(|v| v.trim()).unwrap_or("") == orig_sg.trim()
                })
            })
    {
        series_stamps[pos] = stamp.clone();
        replaced = true;
    }
    if !replaced {
        series_stamps.push(stamp.clone());
    }
    let effective_sort_mode = config
        .stamp_sort_order
        .as_deref()
        .or(config
            .review_ui
            .as_ref()
            .and_then(|r| r.default_sort_mode.as_deref()))
        .unwrap_or("year_series_date_catalog");
    sort_stamps_by_mode(&mut series_stamps, effective_sort_mode);
    let series_vis = series_field_visibility(std::slice::from_ref(&series_stamps));
    let header_stamp = series_stamps.first().unwrap_or(&stamp);
    let series_header_lines =
        format_series_header_preview_lines(&req.series, header_stamp, config, &series_vis);

    let sgnum = if let Some(catalog_number) = stamp.attrs.get("catalog_number") {
        clean_text(catalog_number)
    } else if let Some(scott) = stamp.attrs.get("scott_number") {
        clean_text(scott)
    } else {
        clean_text(
            stamp
                .attrs
                .get("sg_number")
                .map(String::as_str)
                .unwrap_or(""),
        )
    };
    let heading_catalog_code = if !req.catalog_code.trim().is_empty() {
        crate::catalog::normalize_catalog_type(&req.catalog_code)
    } else {
        stamp
            .attrs
            .get("catalog_code")
            .map(|v| crate::catalog::normalize_catalog_type(v))
            .filter(|v| !v.trim().is_empty())
            .unwrap_or(default_code)
    };
    let include_catalog_numbers = resolve_vis(
        &norm_vis,
        "catalog_numbers",
        config.include_catalog_numbers.unwrap_or(true),
    );
    let include_perforation = resolve_vis(
        &norm_vis,
        "perforation",
        config.include_perforation.unwrap_or(true),
    );
    let heading_label = if include_catalog_numbers {
        crate::album_globals::generator::emit::resolve_stamp_heading_label(
            config,
            Some(heading_catalog_code.as_str()),
        )
    } else {
        String::new()
    };
    let sh_font = config.stamp_heading_font.as_deref().unwrap_or("HN");
    let sh_size = config.stamp_heading_size.unwrap_or(10.0) as i32;
    let caption_font = config.row_start_es_font.as_deref().unwrap_or("HN");
    let caption_size_pt = config.row_start_es_size.unwrap_or(6.0).max(1.0) as f64;
    let wrap_w = effective_policy_wrap_width_mm(stamp_text_policy, emit_w, config);
    let stamp_name = if resolve_vis(&norm_vis, "stamp_name", true) {
        stamp.attrs.get("colnect_name").map(String::as_str)
    } else {
        None
    };
    let heading_perforation = stamp
        .attrs
        .get("colnect_perforation")
        .or_else(|| stamp.attrs.get("perforation"))
        .map(String::as_str);
    let heading = crate::album_globals::generator::emit::format_stamp_heading_with_policy(
        &heading_label,
        &sgnum,
        stamp_name,
        heading_perforation,
        include_perforation,
        emit_w,
        sh_font,
        sh_size,
        stamp_text_policy,
    )
    .map(|h| format_preview_text_with_policy(sh_font, (sh_size.max(1)) as f64, &h, wrap_w))
    .unwrap_or_default();

    let config_defaults = crate::native_pdf::stamp_style::config_field_visibility_defaults(config);
    let mut effective_visibility = std::collections::BTreeMap::new();
    let mut override_count = 0usize;
    for (k, &def) in &config_defaults {
        let eff = resolve_vis(&norm_vis, k, def);
        if eff != def {
            override_count += 1;
        }
        effective_visibility.insert(k.clone(), eff);
    }

    Ok(StampLivePreviewResponse {
        series_header_lines,
        heading,
        left: format_preview_text_with_policy(caption_font, caption_size_pt, &text.left, wrap_w),
        centre: format_preview_text_with_policy(
            caption_font,
            caption_size_pt,
            &text.centre,
            wrap_w,
        ),
        right: format_preview_text_with_policy(caption_font, caption_size_pt, &text.right, wrap_w),
        config_defaults,
        effective_visibility,
        override_count,
    })
}
