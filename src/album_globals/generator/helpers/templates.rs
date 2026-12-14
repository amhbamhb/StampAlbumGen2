//! Row-start, diagnostic, and page-text-centre command template builders.

use crate::config::Config;
use std::io::Write;

pub enum RowSpacingMode {
    ES,
    JS,
    FS,
}

pub fn emit_row_start(
    output: &mut dyn Write,
    mode: RowSpacingMode,
    config_opt: Option<&Config>,
) -> std::io::Result<()> {
    let (rs_font, rs_size, rs_spacing, rs_vspace) = if let Some(cfg) = config_opt {
        (
            cfg.row_start_es_font
                .clone()
                .unwrap_or_else(|| "HN".to_string()),
            cfg.row_start_es_size.unwrap_or(6.0),
            cfg.row_start_es_spacing.unwrap_or(0.1),
            cfg.row_start_es_vspace.unwrap_or(5.0),
        )
    } else {
        ("HN".to_string(), 6.0_f32, 0.1_f32, 5.0_f32)
    };

    match mode {
        RowSpacingMode::ES => writeln!(
            output,
            "ROW_START_ES ({} {} {:.1})",
            rs_font, rs_size as i32, rs_spacing
        ),
        RowSpacingMode::JS => writeln!(
            output,
            "ROW_START_JS ({} {} {:.1})",
            rs_font, rs_size as i32, rs_spacing
        ),
        RowSpacingMode::FS => writeln!(
            output,
            "ROW_START_FS ({} {} {:.1} {:.1})",
            rs_font, rs_size as i32, rs_spacing, rs_vspace
        ),
    }
}

/// Emit a concise per-stamp diagnostic line that mirrors the legacy generator
/// output. Centralizing this helps keep `generator.rs` free of direct writes.
pub fn emit_stamp_diag<W: Write>(output: &mut W, diag: &StampDiag<'_>) -> std::io::Result<()> {
    writeln!(
        output,
        "# STAMP_DIAG sg=\"{}\" source=\"{}\" est_w_mm=\"{:.2}\" est_h_mm=\"{:.2}\" px=\"{}x{}\" img=\"{}\"",
        diag.sg.replace('"', "'"),
        diag.source,
        diag.est_w_mm,
        diag.est_h_mm,
        diag.px_w,
        diag.px_h,
        diag.img.replace('"', "'")
    )
}

/// Values written by [`emit_stamp_diag`].
pub struct StampDiag<'a> {
    pub sg: &'a str,
    pub source: &'a str,
    pub est_w_mm: f64,
    pub est_h_mm: f64,
    pub px_w: i32,
    pub px_h: i32,
    pub img: &'a str,
}

pub fn build_page_text_template(cfg: &Config, kind: &str) -> String {
    match kind {
        "centre" => {
            if let Some(t) = cfg.page_text_centre_format.clone() {
                return t;
            }
            let font = cfg
                .page_text_centre_font
                .clone()
                .unwrap_or_else(|| "TN".to_string());
            let size = cfg.page_text_centre_size.unwrap_or(8.0) as i32;
            let vspace = cfg.page_text_centre_vspace.unwrap_or(1.0_f32);
            let head = format!("PAGE_TEXT_CENTRE ({} {} \"", font, size);
            let tail = format!("\" {:.1})", vspace);
            head + "{}" + &tail
        }
        "right" => {
            if let Some(t) = cfg.page_text_right_format.clone() {
                return t;
            }
            let font = cfg
                .page_text_right_font
                .clone()
                .unwrap_or_else(|| "HN".to_string());
            let size = cfg.page_text_right_size.unwrap_or(10.0) as i32;
            let vspace = cfg.page_text_right_vspace.unwrap_or(1.0_f32);
            let head = format!("PAGE_TEXT_RIGHT ({} {} \"", font, size);
            let tail = format!("\" {:.1})", vspace);
            head + "{}" + &tail
        }
        _ => {
            if let Some(t) = cfg.page_text_format.clone() {
                return t;
            }
            let font = cfg
                .page_text_font
                .clone()
                .unwrap_or_else(|| "HN".to_string());
            let size = cfg.page_text_size.unwrap_or(10.0) as i32;
            let vspace = cfg.page_text_vspace.unwrap_or(1.0_f32);
            let head = format!("PAGE_TEXT ({} {} \"", font, size);
            let tail = format!("\" {:.1})", vspace);
            head + "{}" + &tail
        }
    }
}

pub fn build_series_page_text_centre_template(cfg: &Config) -> String {
    if cfg.series_page_text_centre_format_enabled
        && let Some(t) = cfg.series_page_text_centre_format.clone()
    {
        return t;
    }
    let has_series_override = cfg.series_page_text_centre_font.is_some()
        || cfg.series_page_text_centre_size.is_some()
        || cfg.series_page_text_centre_vspace.is_some();

    if !has_series_override {
        return build_page_text_template(cfg, "centre");
    }

    let font = cfg
        .series_page_text_centre_font
        .clone()
        .or_else(|| cfg.page_text_centre_font.clone())
        .unwrap_or_else(|| "TN".to_string());
    let size = cfg
        .series_page_text_centre_size
        .or(cfg.page_text_centre_size)
        .unwrap_or(8.0) as i32;
    let vspace = cfg
        .series_page_text_centre_vspace
        .or(cfg.page_text_centre_vspace)
        .unwrap_or(1.0_f32);

    format!(
        "PAGE_TEXT_CENTRE ({} {} \"{{}}\" {:.1})",
        font, size, vspace
    )
}

fn build_scoped_page_text_centre_template(
    cfg: &Config,
    format_enabled: bool,
    format_opt: Option<String>,
    font_opt: Option<String>,
    size_opt: Option<f32>,
    vspace_opt: Option<f32>,
) -> String {
    if format_enabled && let Some(t) = format_opt {
        return t;
    }

    let has_override = font_opt.is_some() || size_opt.is_some() || vspace_opt.is_some();
    if !has_override {
        return build_page_text_template(cfg, "centre");
    }

    let font = font_opt
        .or_else(|| cfg.page_text_centre_font.clone())
        .unwrap_or_else(|| "TN".to_string());
    let size = size_opt.or(cfg.page_text_centre_size).unwrap_or(8.0) as i32;
    let vspace = vspace_opt
        .or(cfg.page_text_centre_vspace)
        .unwrap_or(1.0_f32);
    format!(
        "PAGE_TEXT_CENTRE ({} {} \"{{}}\" {:.1})",
        font, size, vspace
    )
}

pub fn build_date_page_text_centre_template(cfg: &Config) -> String {
    build_scoped_page_text_centre_template(
        cfg,
        cfg.date_page_text_centre_format_enabled,
        cfg.date_page_text_centre_format.clone(),
        cfg.date_page_text_centre_font.clone(),
        cfg.date_page_text_centre_size,
        cfg.date_page_text_centre_vspace,
    )
}

pub fn build_watermark_page_text_centre_template(cfg: &Config) -> String {
    build_scoped_page_text_centre_template(
        cfg,
        cfg.watermark_page_text_centre_format_enabled,
        cfg.watermark_page_text_centre_format.clone(),
        cfg.watermark_page_text_centre_font.clone(),
        cfg.watermark_page_text_centre_size,
        cfg.watermark_page_text_centre_vspace,
    )
}

pub fn build_engraving_page_text_centre_template(cfg: &Config) -> String {
    build_scoped_page_text_centre_template(
        cfg,
        cfg.engraving_page_text_centre_format_enabled,
        cfg.engraving_page_text_centre_format.clone(),
        cfg.engraving_page_text_centre_font.clone(),
        cfg.engraving_page_text_centre_size,
        cfg.engraving_page_text_centre_vspace,
    )
}
