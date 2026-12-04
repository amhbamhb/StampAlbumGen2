//! Per-stamp Native PDF styling overrides stored in SQLite (`stamps.native_style_json`)
//! and emitted into `.stampalbum` files around individual `STAMP_ADD_IMG` / `STAMP_ADD` items.

use super::colour::NamedColour;
use serde::{Deserialize, Serialize};

/// Comment marker emitted into `.txt` immediately before a styled stamp so `.txt`
/// remains parseable by classic AlbumEasy (which safely ignores `#` comments) while
/// `.stampalbum` conversion expands it into Native PDF `NATIVE_STAMP_*` commands.
/// Per-stamp styling is a Native PDF (`.stampalbum`) feature only.
pub const NATIVE_STAMP_STYLE_MARKER: &str = "# NATIVE_STAMP_STYLE ";

/// Valid Native PDF border styles accepted by `InnerBorderStyle::parse`.
pub const VALID_BORDER_STYLES: &[&str] =
    &["SOLID", "DOTTED", "DASHED", "DOT_DASH", "BLANK", "CORNER"];

/// Valid Native PDF footer/caption text alignments accepted by `FooterTextAlignment::parse`.
pub const VALID_FOOTER_TEXT_ALIGNS: &[&str] =
    &["ALIGN", "CENTER", "CENTRE", "CNR_CENTER", "CNR_CENTRE"];

/// Valid built-in AlbumEasy/Native PDF font tokens accepted by `MeasuredText::new`.
pub const VALID_FONT_TOKENS: &[&str] = &[
    "HN", "HB", "HI", "HS", "TN", "TB", "TI", "TS", "CN", "CB", "CI", "CS",
];

/// Extract the per-stamp `box_size_adjust_mm` delta from a raw `native_style_json`
/// string, returning `0.0` when absent or invalid.
pub fn box_size_adjust_from_json(raw: &str) -> f64 {
    StampNativeStyle::from_json_str(raw)
        .and_then(|s| s.box_size_adjust_mm)
        .filter(|v| v.is_finite())
        .unwrap_or(0.0)
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct StampLabelStyle {
    #[serde(default)]
    pub text: String,
    #[serde(default)]
    pub font: String,
    #[serde(default)]
    pub size_pt: Option<f64>,
    #[serde(default)]
    pub color: String,
}

impl StampLabelStyle {
    pub fn has_text(&self) -> bool {
        !self.text.trim().is_empty()
    }

    pub fn normalized(&self) -> Self {
        let text = self.text.trim().to_string();
        if text.is_empty() {
            return Self::default();
        }
        Self {
            text,
            font: normalize_font_token(&self.font),
            size_pt: self.size_pt.filter(|v| v.is_finite() && *v > 0.0),
            color: sanitize_token(&self.color),
        }
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct StampNativeStyle {
    // Frame & Background
    #[serde(default)]
    pub background_color: String,
    #[serde(default)]
    pub border_color: String,
    #[serde(default)]
    pub border_style: String,
    #[serde(default)]
    pub no_frame: bool,
    #[serde(default)]
    pub inner_border_enabled: bool,
    #[serde(default)]
    pub inner_border_offset_mm: Option<f64>,
    #[serde(default)]
    pub inner_border_width_mm: Option<f64>,
    #[serde(default)]
    pub inner_border_style: String,
    #[serde(default)]
    pub inner_border_color: String,
    #[serde(default)]
    pub box_size_adjust_mm: Option<f64>,

    // Side & Inside Image Labels
    #[serde(default)]
    pub label_above: StampLabelStyle,
    #[serde(default)]
    pub label_below: StampLabelStyle,
    #[serde(default)]
    pub label_left: StampLabelStyle,
    #[serde(default)]
    pub label_right: StampLabelStyle,
    #[serde(default)]
    pub side_label_wrap_width_mm: Option<f64>,
    #[serde(default)]
    pub side_label_max_lines: Option<usize>,

    // Image & Text Layout
    #[serde(default)]
    pub grayscale: Option<bool>,
    #[serde(default)]
    pub hide_image: bool,
    #[serde(default)]
    pub padding_unit: String,
    #[serde(default)]
    pub padding_h: Option<f64>,
    #[serde(default)]
    pub padding_v: Option<f64>,
    #[serde(default)]
    pub stretch_small: Option<bool>,
    #[serde(default)]
    pub aspect_ratio: String,
    #[serde(default)]
    pub heading_padding_mm: Option<f64>,
    #[serde(default)]
    pub footer_text_align: String,
    #[serde(default)]
    pub footer_text_pad_mm: Option<f64>,
}

fn quote_stampalbum_arg(raw: &str) -> String {
    let escaped = raw
        .replace('\\', "\\\\")
        .replace('"', "\\\"")
        .replace('\r', "")
        .replace('\n', "\\n");
    format!("\"{escaped}\"")
}

fn sanitize_token(raw: &str) -> String {
    raw.trim()
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '#' | '.'))
        .collect()
}

fn normalize_border_style(raw: &str) -> String {
    let tok = sanitize_token(raw).to_ascii_uppercase();
    match tok.as_str() {
        "" => String::new(),
        "SOLID" | "DOTTED" | "DASHED" | "DOT_DASH" | "BLANK" | "CORNER" => tok,
        // Backward-compatibility: earlier UI revisions offered "DOUBLE", which Native PDF does
        // not support as a border style (double frames are built via STAMP_INNER_BORDER).
        // Map gracefully to SOLID so previously saved SQLite rows render cleanly.
        "DOUBLE" => "SOLID".to_string(),
        _ => String::new(),
    }
}

fn normalize_footer_text_align(raw: &str) -> String {
    let tok = sanitize_token(raw).to_ascii_uppercase();
    match tok.as_str() {
        "" => String::new(),
        "ALIGN" => "ALIGN".to_string(),
        "CENTER" | "CENTRE" => "CENTER".to_string(),
        "CNR_CENTER" | "CNR_CENTRE" => "CNR_CENTER".to_string(),
        // Backward-compatibility: earlier UI offered LEFT / RIGHT.
        "LEFT" | "RIGHT" => "ALIGN".to_string(),
        _ => String::new(),
    }
}

fn normalize_font_token(raw: &str) -> String {
    let tok = sanitize_token(raw).to_ascii_uppercase();
    if VALID_FONT_TOKENS.contains(&tok.as_str()) {
        tok
    } else {
        String::new()
    }
}

fn normalize_padding_unit(raw: &str) -> String {
    let tok = sanitize_token(raw).to_ascii_uppercase();
    match tok.as_str() {
        "MM" | "PERCENT" => tok,
        _ => String::new(),
    }
}

fn normalize_aspect_ratio(raw: &str) -> String {
    let tok = sanitize_token(raw).to_ascii_uppercase();
    match tok.as_str() {
        "PRESERVE" | "FIT" => tok,
        _ => String::new(),
    }
}

fn clean_opt_f64(val: Option<f64>, allow_negative: bool) -> Option<f64> {
    val.filter(|v| v.is_finite() && (allow_negative || *v >= 0.0))
}

fn validate_optional_color(field_label: &str, raw: &str) -> Result<(), String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Ok(());
    }
    NamedColour::parse(trimmed).map(|_| ()).map_err(|e| {
        format!(
            "{field_label} '{trimmed}' is not a valid Native PDF color ({e}). Use a named color like 'navy' or 'ivory', or hex like '#1E4A7A'."
        )
    })
}

fn valid_color_or_none(raw: &str) -> Option<&str> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    NamedColour::parse(trimmed).ok().map(|_| trimmed)
}

impl StampNativeStyle {
    /// Validate user-submitted style settings before saving to SQLite so collectors get
    /// immediate, plain-English feedback in the Stamp Style dialog instead of a PDF render error.
    pub fn validate(&self) -> Result<(), String> {
        validate_optional_color("Background color", &self.background_color)?;
        validate_optional_color("Outer border color", &self.border_color)?;
        if !self.border_style.trim().is_empty() {
            let tok = sanitize_token(&self.border_style).to_ascii_uppercase();
            if !VALID_BORDER_STYLES.contains(&tok.as_str()) {
                return Err(format!(
                    "Outer border style '{}' is not supported by Native PDF. Choose SOLID, DOTTED, DASHED, DOT_DASH, CORNER, or BLANK.",
                    self.border_style.trim()
                ));
            }
        }
        if self.inner_border_enabled {
            validate_optional_color("Inner border color", &self.inner_border_color)?;
            if !self.inner_border_style.trim().is_empty() {
                let tok = sanitize_token(&self.inner_border_style).to_ascii_uppercase();
                if !VALID_BORDER_STYLES.contains(&tok.as_str()) {
                    return Err(format!(
                        "Inner border style '{}' is not supported by Native PDF. Choose SOLID, DOTTED, DASHED, DOT_DASH, CORNER, or BLANK.",
                        self.inner_border_style.trim()
                    ));
                }
            }
        }
        for (label_name, lbl) in [
            ("Above label", &self.label_above),
            ("Below label", &self.label_below),
            ("Left side label", &self.label_left),
            ("Right side label", &self.label_right),
        ] {
            if lbl.has_text() {
                validate_optional_color(&format!("{label_name} color"), &lbl.color)?;
                if !lbl.font.trim().is_empty() {
                    let ft = sanitize_token(&lbl.font).to_ascii_uppercase();
                    if !VALID_FONT_TOKENS.contains(&ft.as_str()) {
                        return Err(format!(
                            "{label_name} font '{}' is not a built-in Native PDF font (supported: {}).",
                            lbl.font.trim(),
                            VALID_FONT_TOKENS.join(", ")
                        ));
                    }
                }
            }
        }
        if !self.footer_text_align.trim().is_empty() {
            let tok = sanitize_token(&self.footer_text_align).to_ascii_uppercase();
            if !VALID_FOOTER_TEXT_ALIGNS.contains(&tok.as_str()) {
                return Err(format!(
                    "Caption alignment '{}' is not supported by Native PDF. Choose ALIGN, CENTER, or CNR_CENTER.",
                    self.footer_text_align.trim()
                ));
            }
        }
        if sanitize_token(&self.padding_unit).eq_ignore_ascii_case("PERCENT")
            && (self.padding_h.is_some_and(|v| v >= 45.0)
                || self.padding_v.is_some_and(|v| v >= 45.0))
        {
            return Err(
                "Percent image padding must be less than 45% (since padding is applied to both sides of the stamp box)."
                    .to_string(),
            );
        }
        Ok(())
    }

    pub fn normalized(&self) -> Self {
        let mut out = Self {
            background_color: sanitize_token(&self.background_color),
            border_color: sanitize_token(&self.border_color),
            border_style: normalize_border_style(&self.border_style),
            no_frame: self.no_frame,
            inner_border_enabled: self.inner_border_enabled,
            inner_border_offset_mm: clean_opt_f64(self.inner_border_offset_mm, false),
            inner_border_width_mm: clean_opt_f64(self.inner_border_width_mm, false),
            inner_border_style: normalize_border_style(&self.inner_border_style),
            inner_border_color: sanitize_token(&self.inner_border_color),
            box_size_adjust_mm: clean_opt_f64(self.box_size_adjust_mm, true),
            label_above: self.label_above.normalized(),
            label_below: self.label_below.normalized(),
            label_left: self.label_left.normalized(),
            label_right: self.label_right.normalized(),
            side_label_wrap_width_mm: self
                .side_label_wrap_width_mm
                .filter(|v| v.is_finite() && *v > 0.0),
            side_label_max_lines: self.side_label_max_lines.filter(|v| *v >= 1),
            grayscale: self.grayscale,
            hide_image: self.hide_image,
            padding_unit: normalize_padding_unit(&self.padding_unit),
            padding_h: clean_opt_f64(self.padding_h, false),
            padding_v: clean_opt_f64(self.padding_v, false),
            stretch_small: self.stretch_small,
            aspect_ratio: normalize_aspect_ratio(&self.aspect_ratio),
            heading_padding_mm: clean_opt_f64(self.heading_padding_mm, true),
            footer_text_align: normalize_footer_text_align(&self.footer_text_align),
            footer_text_pad_mm: clean_opt_f64(self.footer_text_pad_mm, true),
        };
        if !out.inner_border_enabled {
            out.inner_border_offset_mm = None;
            out.inner_border_width_mm = None;
            out.inner_border_style.clear();
            out.inner_border_color.clear();
        }
        out
    }

    pub fn is_empty(&self) -> bool {
        let n = self.normalized();
        n == Self::default()
    }

    pub fn from_json_str(raw: &str) -> Option<Self> {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return None;
        }
        let parsed: Self = serde_json::from_str(trimmed).ok()?;
        let normalized = parsed.normalized();
        if normalized.is_empty() {
            None
        } else {
            Some(normalized)
        }
    }

    pub fn to_json_string(&self) -> String {
        let n = self.normalized();
        if n.is_empty() {
            return String::new();
        }
        serde_json::to_string(&n).unwrap_or_default()
    }

    /// Returns whether the emitted `STAMP_ADD_IMG` / `STAMP_ADD` needs `NO_FRAME` appended.
    pub fn wants_no_frame(&self) -> bool {
        self.no_frame
    }

    /// Returns whether any saved/restored stamp state command will be emitted before the stamp.
    pub fn has_pre_state_commands(&self) -> bool {
        valid_color_or_none(&self.background_color).is_some()
            || valid_color_or_none(&self.border_color).is_some()
            || !self.border_style.is_empty()
            || self.inner_border_enabled
            || self.box_size_adjust_mm.is_some()
            || self.heading_padding_mm.is_some()
            || !self.footer_text_align.is_empty()
            || self.footer_text_pad_mm.is_some()
            || self.has_image_policy_override()
    }

    pub fn has_image_policy_override(&self) -> bool {
        self.grayscale.is_some()
            || self.hide_image
            || self.padding_h.is_some()
            || self.padding_v.is_some()
            || self.stretch_small.is_some()
            || !self.aspect_ratio.is_empty()
    }

    /// Emit `NATIVE_STAMP_*` commands placed immediately BEFORE `STAMP_ADD_IMG` / `STAMP_ADD`.
    pub fn emit_pre_commands(&self) -> Vec<String> {
        let s = self.normalized();
        if !s.has_pre_state_commands() {
            return Vec::new();
        }
        let mut lines = vec!["NATIVE_STAMP_SETTINGS_SAVE".to_string()];
        if let Some(bg) = valid_color_or_none(&s.background_color) {
            lines.push(format!("NATIVE_STAMP_BACKGROUND ({bg})"));
        }
        let outer_border_color = valid_color_or_none(&s.border_color);
        if let Some(bc) = outer_border_color {
            lines.push(format!("COLOR_STAMP_BORDER ({bc})"));
        }
        if !s.border_style.is_empty() {
            lines.push(format!("NATIVE_STAMP_BORDER_STYLE ({})", s.border_style));
        }
        if s.inner_border_enabled {
            let offset = s.inner_border_offset_mm.unwrap_or(1.0);
            let width = s.inner_border_width_mm.unwrap_or(0.2);
            lines.push(format!("STAMP_INNER_BORDER ({offset:.2} {width:.2})"));
            if !s.inner_border_style.is_empty() {
                lines.push(format!(
                    "NATIVE_STAMP_INNER_BORDER_STYLE ({})",
                    s.inner_border_style
                ));
            }
            if let Some(ic) = valid_color_or_none(&s.inner_border_color).or(outer_border_color) {
                lines.push(format!("COLOR_STAMP_INNER_BORDER ({ic})"));
            }
        }
        if let Some(adj) = s.box_size_adjust_mm {
            lines.push(format!("NATIVE_STAMP_BOX_SIZE_ADJUST_DELTA ({adj:.2})"));
        }
        if let Some(pad) = s.heading_padding_mm {
            lines.push(format!("NATIVE_STAMP_HEADING_PADDING ({pad:.2})"));
        }
        if !s.footer_text_align.is_empty() {
            lines.push(format!(
                "NATIVE_STAMP_FOOTER_TEXT_ALIGN ({})",
                s.footer_text_align
            ));
        }
        if let Some(pad) = s.footer_text_pad_mm {
            lines.push(format!("NATIVE_STAMP_FOOTER_TEXT_PAD ({pad:.2})"));
        }
        if s.has_image_policy_override() {
            // Only override fields explicitly chosen on this stamp; emit INHERIT for
            // every other slot so album defaults (padding, aspect ratio, grayscale, etc.)
            // are preserved intact.
            let unit =
                if (s.padding_h.is_some() || s.padding_v.is_some()) && !s.padding_unit.is_empty() {
                    s.padding_unit.as_str()
                } else {
                    "INHERIT"
                };
            let ph = s
                .padding_h
                .map(|v| format!("{v:.2}"))
                .unwrap_or_else(|| "INHERIT".to_string());
            let pv = s
                .padding_v
                .map(|v| format!("{v:.2}"))
                .unwrap_or_else(|| "INHERIT".to_string());
            let stretch = match s.stretch_small {
                Some(true) => "STRETCH_SMALL",
                Some(false) => "NO_STRETCH",
                None => "INHERIT",
            };
            let aspect = if !s.aspect_ratio.is_empty() {
                s.aspect_ratio.as_str()
            } else {
                "INHERIT"
            };
            let colour_mode = match s.grayscale {
                Some(true) => "GRAYSCALE",
                Some(false) => "COLOUR",
                None => "INHERIT",
            };
            let visibility = if s.hide_image { "HIDDEN" } else { "INHERIT" };
            lines.push(format!(
                "NATIVE_STAMP_IMAGE_POLICY ({unit} {ph} {pv} {stretch} {aspect} {colour_mode} {visibility})"
            ));
        }
        lines
    }

    /// Emit `NATIVE_STAMP_IMAGE_*` label commands and `NATIVE_STAMP_SETTINGS_RESTORE`
    /// placed immediately AFTER `STAMP_ADD_IMG` / `STAMP_ADD` (+ its heading).
    pub fn emit_post_commands(&self) -> Vec<String> {
        let s = self.normalized();
        let mut lines = Vec::new();
        if s.label_above.has_text() || s.label_below.has_text() {
            let primary = if s.label_above.has_text() {
                &s.label_above
            } else {
                &s.label_below
            };
            let font = if primary.font.is_empty() {
                "HN"
            } else {
                primary.font.as_str()
            };
            let size = primary.size_pt.unwrap_or(6.0);
            let color = valid_color_or_none(&primary.color).unwrap_or("black");
            lines.push(format!(
                "NATIVE_STAMP_IMAGE_LABEL ({font} {size:.1} {color} {} {})",
                quote_stampalbum_arg(&s.label_above.text),
                quote_stampalbum_arg(&s.label_below.text),
            ));
        }
        if s.label_left.has_text() || s.label_right.has_text() {
            let primary = if s.label_left.has_text() {
                &s.label_left
            } else {
                &s.label_right
            };
            let font = if primary.font.is_empty() {
                "HN"
            } else {
                primary.font.as_str()
            };
            let color = valid_color_or_none(&primary.color).unwrap_or("black");
            let left_q = quote_stampalbum_arg(&s.label_left.text);
            let right_q = quote_stampalbum_arg(&s.label_right.text);
            let mut parts = vec![font.to_string()];
            if let Some(sz) = primary.size_pt {
                parts.push(format!("{sz:.1}"));
            }
            parts.push(color.to_string());
            if s.side_label_wrap_width_mm.is_some() || s.side_label_max_lines.is_some() {
                let w = s.side_label_wrap_width_mm.unwrap_or(14.0);
                let ml = s.side_label_max_lines.unwrap_or(4);
                parts.push(format!("{w:.1}"));
                parts.push(ml.to_string());
            }
            parts.push(left_q);
            parts.push(right_q);
            lines.push(format!(
                "NATIVE_STAMP_IMAGE_SIDE_LABEL ({})",
                parts.join(" ")
            ));
        }
        if s.has_pre_state_commands() {
            lines.push("NATIVE_STAMP_SETTINGS_RESTORE".to_string());
        }
        lines
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_pdf::albumeasy::{convert_txt_to_stampalbum, render_file_with_config};

    #[test]
    fn empty_style_serializes_to_empty_and_emits_nothing() {
        let style = StampNativeStyle::default();
        assert!(style.is_empty());
        assert_eq!(style.to_json_string(), "");
        assert!(style.emit_pre_commands().is_empty());
        assert!(style.emit_post_commands().is_empty());
    }

    #[test]
    fn legacy_double_border_and_left_right_footer_align_normalize_gracefully() {
        let raw_json = r##"{
            "background_color": "mistyrose",
            "border_color": "darkred",
            "border_style": "DOUBLE",
            "inner_border_enabled": true,
            "inner_border_offset_mm": 0.7,
            "inner_border_width_mm": 0.35,
            "inner_border_style": "DOUBLE",
            "inner_border_color": "#2477eb",
            "footer_text_align": "LEFT"
        }"##;
        let parsed = StampNativeStyle::from_json_str(raw_json).expect("legacy json parses");
        assert_eq!(parsed.border_style, "SOLID");
        assert_eq!(parsed.inner_border_style, "SOLID");
        assert_eq!(parsed.footer_text_align, "ALIGN");
        let pre = parsed.emit_pre_commands();
        assert!(pre.iter().any(|l| l == "NATIVE_STAMP_BORDER_STYLE (SOLID)"));
        assert!(
            pre.iter()
                .any(|l| l == "NATIVE_STAMP_INNER_BORDER_STYLE (SOLID)")
        );
        assert!(
            pre.iter()
                .any(|l| l == "COLOR_STAMP_INNER_BORDER (#2477eb)")
        );
        assert!(
            pre.iter()
                .any(|l| l == "NATIVE_STAMP_FOOTER_TEXT_ALIGN (ALIGN)")
        );
    }

    #[test]
    fn partial_image_policy_preserves_album_defaults_via_inherit() {
        let style = StampNativeStyle {
            grayscale: Some(true),
            ..Default::default()
        };
        let pre = style.emit_pre_commands();
        assert!(pre.iter().any(|l| {
            l == "NATIVE_STAMP_IMAGE_POLICY (INHERIT INHERIT INHERIT INHERIT INHERIT GRAYSCALE INHERIT)"
        }));

        let pad_only = StampNativeStyle {
            padding_unit: "PERCENT".to_string(),
            padding_h: Some(12.0),
            ..Default::default()
        };
        let pre_pad = pad_only.emit_pre_commands();
        assert!(pre_pad.iter().any(|l| {
            l == "NATIVE_STAMP_IMAGE_POLICY (PERCENT 12.00 INHERIT INHERIT INHERIT INHERIT INHERIT)"
        }));
    }

    #[test]
    fn blank_inner_border_color_inherits_outer_border_color() {
        let style = StampNativeStyle {
            border_color: "darkgreen".to_string(),
            inner_border_enabled: true,
            ..Default::default()
        };
        let pre = style.emit_pre_commands();
        assert!(
            pre.iter()
                .any(|l| l == "COLOR_STAMP_INNER_BORDER (darkgreen)")
        );
    }

    #[test]
    fn box_size_adjust_emits_relative_delta_command() {
        let style = StampNativeStyle {
            box_size_adjust_mm: Some(4.0),
            ..Default::default()
        };
        let pre = style.emit_pre_commands();
        assert!(
            pre.iter()
                .any(|l| l == "NATIVE_STAMP_BOX_SIZE_ADJUST_DELTA (4.00)")
        );
        assert!((box_size_adjust_from_json(&style.to_json_string()) - 4.0).abs() < 1e-6);
    }

    #[test]
    fn validate_rejects_invalid_border_style_color_align_and_percent_padding() {
        let bad_border = StampNativeStyle {
            border_style: "DOUBLE".to_string(),
            ..Default::default()
        };
        assert!(bad_border.validate().is_err());

        let bad_inner = StampNativeStyle {
            inner_border_enabled: true,
            inner_border_style: "WAVY".to_string(),
            ..Default::default()
        };
        assert!(bad_inner.validate().is_err());

        let bad_color = StampNativeStyle {
            background_color: "not_a_real_color".to_string(),
            ..Default::default()
        };
        assert!(bad_color.validate().is_err());

        let bad_align = StampNativeStyle {
            footer_text_align: "LEFT".to_string(),
            ..Default::default()
        };
        assert!(bad_align.validate().is_err());

        let bad_pct = StampNativeStyle {
            padding_unit: "PERCENT".to_string(),
            padding_h: Some(50.0),
            ..Default::default()
        };
        assert!(bad_pct.validate().is_err());

        let good_hex = StampNativeStyle {
            background_color: "mistyrose".to_string(),
            border_color: "darkred".to_string(),
            border_style: "DOT_DASH".to_string(),
            inner_border_enabled: true,
            inner_border_style: "CORNER".to_string(),
            inner_border_color: "#2477eb".to_string(),
            footer_text_align: "CNR_CENTER".to_string(),
            ..Default::default()
        };
        assert!(good_hex.validate().is_ok());
    }

    #[test]
    fn full_style_roundtrips_json_and_emits_save_restore_and_labels() {
        let style = StampNativeStyle {
            background_color: "ivory".to_string(),
            border_color: "darkblue".to_string(),
            border_style: "dashed".to_string(),
            no_frame: false,
            inner_border_enabled: true,
            inner_border_offset_mm: Some(1.2),
            inner_border_width_mm: Some(0.25),
            inner_border_style: "corner".to_string(),
            inner_border_color: "navy".to_string(),
            label_above: StampLabelStyle {
                text: "Die I".to_string(),
                font: "HB".to_string(),
                size_pt: Some(5.5),
                color: "darkblue".to_string(),
            },
            label_left: StampLabelStyle {
                text: "Perf 14".to_string(),
                font: "HN".to_string(),
                size_pt: Some(4.0),
                color: "black".to_string(),
            },
            side_label_wrap_width_mm: Some(14.0),
            side_label_max_lines: Some(3),
            grayscale: Some(true),
            ..Default::default()
        };
        let json = style.to_json_string();
        let parsed = StampNativeStyle::from_json_str(&json).expect("roundtrip parse");
        let pre = parsed.emit_pre_commands();
        let post = parsed.emit_post_commands();
        assert_eq!(
            pre.first().map(String::as_str),
            Some("NATIVE_STAMP_SETTINGS_SAVE")
        );
        assert!(pre.iter().any(|l| l == "NATIVE_STAMP_BACKGROUND (ivory)"));
        assert!(
            pre.iter()
                .any(|l| l == "NATIVE_STAMP_BORDER_STYLE (DASHED)")
        );
        assert!(
            pre.iter()
                .any(|l| l == "NATIVE_STAMP_INNER_BORDER_STYLE (CORNER)")
        );
        assert!(
            pre.iter()
                .any(|l| l.starts_with("NATIVE_STAMP_IMAGE_POLICY ("))
        );
        assert!(
            post.iter()
                .any(|l| l.contains("NATIVE_STAMP_IMAGE_LABEL (HB 5.5 darkblue \"Die I\" \"\")"))
        );
        assert!(post.iter().any(|l| {
            l.contains("NATIVE_STAMP_IMAGE_SIDE_LABEL (HN 4.0 black 14.0 3 \"Perf 14\" \"\")")
        }));
        assert_eq!(
            post.last().map(String::as_str),
            Some("NATIVE_STAMP_SETTINGS_RESTORE")
        );
    }

    #[test]
    fn exhaustive_stamp_style_options_render_end_to_end_in_native_pdf() {
        let dir = tempfile::tempdir().expect("tempdir");
        // Create a tiny valid 1x1 PNG so STAMP_ADD_IMG can load it.
        let img_dir = dir.path().join("images");
        std::fs::create_dir_all(&img_dir).expect("mkdir images");
        let img_path = img_dir.join("sample.png");
        let img = image::RgbaImage::from_pixel(4, 4, image::Rgba([30, 90, 180, 255]));
        img.save(&img_path).expect("save sample png");

        let mut styles: Vec<StampNativeStyle> = Vec::new();

        // 1. All 6 valid border styles for both outer and inner border + hex inner color
        for &bs in VALID_BORDER_STYLES {
            styles.push(StampNativeStyle {
                background_color: "mistyrose".to_string(),
                border_color: "darkred".to_string(),
                border_style: bs.to_string(),
                inner_border_enabled: true,
                inner_border_offset_mm: Some(0.7),
                inner_border_width_mm: Some(0.35),
                inner_border_style: bs.to_string(),
                inner_border_color: "#2477eb".to_string(),
                box_size_adjust_mm: Some(2.0),
                ..Default::default()
            });
        }

        // 2. All 3 canonical footer alignments + heading/footer padding
        for &align in &["ALIGN", "CENTER", "CNR_CENTER"] {
            styles.push(StampNativeStyle {
                footer_text_align: align.to_string(),
                footer_text_pad_mm: Some(1.2),
                heading_padding_mm: Some(0.8),
                ..Default::default()
            });
        }

        // 3. All 12 built-in font tokens on above/below + side labels
        for &font in VALID_FONT_TOKENS {
            styles.push(StampNativeStyle {
                label_above: StampLabelStyle {
                    text: format!("Above {font}"),
                    font: font.to_string(),
                    size_pt: Some(5.5),
                    color: "#1E4A7A".to_string(),
                },
                label_below: StampLabelStyle {
                    text: "Below".to_string(),
                    font: font.to_string(),
                    size_pt: Some(5.5),
                    color: "#1E4A7A".to_string(),
                },
                label_left: StampLabelStyle {
                    text: "Long left side variety note".to_string(),
                    font: font.to_string(),
                    size_pt: Some(4.5),
                    color: "navy".to_string(),
                },
                label_right: StampLabelStyle {
                    text: "Right watermark note".to_string(),
                    font: font.to_string(),
                    size_pt: Some(4.5),
                    color: "navy".to_string(),
                },
                side_label_wrap_width_mm: Some(12.0),
                side_label_max_lines: Some(3),
                ..Default::default()
            });
        }

        // 4. Image policies (MM/PERCENT, grayscale, hidden, stretch, fit) + NO_FRAME
        styles.push(StampNativeStyle {
            no_frame: true,
            grayscale: Some(true),
            padding_unit: "PERCENT".to_string(),
            padding_h: Some(8.0),
            padding_v: Some(6.0),
            stretch_small: Some(true),
            aspect_ratio: "FIT".to_string(),
            ..Default::default()
        });
        styles.push(StampNativeStyle {
            hide_image: true,
            border_style: "CORNER".to_string(),
            ..Default::default()
        });

        // 5. Legacy "DOUBLE" & "LEFT" JSON (reproducing the Canada 1967 bug report!)
        let legacy_canada_json = r##"{"background_color":"mistyrose","border_color":"darkred","border_style":"DASHED","inner_border_enabled":true,"inner_border_offset_mm":0.7,"inner_border_width_mm":0.35,"inner_border_style":"DOUBLE","inner_border_color":"#2477eb","box_size_adjust_mm":2.5,"footer_text_align":"LEFT"}"##;

        let mut txt_lines = vec![
            "ALBUM_PAGES_SIZE (215.9 279.4)".to_string(),
            "ALBUM_PAGES_MARGINS (15.0 15.0 15.0 15.0)".to_string(),
            "ALBUM_PAGES_BORDER (0.5 0.1 0.0 1.0)".to_string(),
            "ALBUM_PAGES_SPACING (4.0 4.0)".to_string(),
            "ALBUM_STAMP_IMG_ASPECT_RATIO (true)".to_string(),
            "ALBUM_STAMP_IMG_NEW_SETTING (3.0 3.0 true)".to_string(),
            "STAMP_BOXES_SIZE_ADJUST (2.0)".to_string(),
        ];

        // Put 2 stamps per page so rows never overflow vertically or horizontally.
        let mut all_jsons: Vec<String> = styles.iter().map(|s| s.to_json_string()).collect();
        all_jsons.push(legacy_canada_json.to_string());

        for (idx, chunk) in all_jsons.chunks(2).enumerate() {
            txt_lines.push("PAGE_START".to_string());
            txt_lines.push("ROW_START_ES (HN 6 0.2)".to_string());
            for (sub, json) in chunk.iter().enumerate() {
                txt_lines.push(format!("{NATIVE_STAMP_STYLE_MARKER}{json}"));
                if (idx + sub) % 5 == 4 {
                    txt_lines.push(
                        "STAMP_ADD (30.0 24.0 \"Inside\" \"5c\" \"Center\" \"Right\")".to_string(),
                    );
                } else {
                    txt_lines.push(
                        "STAMP_ADD_IMG (30.0 24.0 \"images/sample.png\" \"5c\" \"Center\" \"Right\")"
                            .to_string(),
                    );
                }
                txt_lines.push("STAMP_HEADING_VA (HN 6 \"Scott 473i\")".to_string());
            }
        }

        let txt_path = dir.path().join("matrix.txt");
        let stampalbum_path = dir.path().join("matrix.stampalbum");
        let pdf_path = dir.path().join("matrix.pdf");
        std::fs::write(&txt_path, txt_lines.join("\n")).expect("write txt");

        convert_txt_to_stampalbum(&txt_path, &stampalbum_path).expect("convert txt to stampalbum");
        let rendered_pages = render_file_with_config(&stampalbum_path, &pdf_path, None)
            .expect("native pdf render of exhaustive style matrix must succeed");
        assert!(rendered_pages >= 1);
        assert!(pdf_path.exists());
    }
}
