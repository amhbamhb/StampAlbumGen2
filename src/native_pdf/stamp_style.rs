//! Per-stamp Native PDF styling overrides stored in SQLite (`stamps.native_style_json`)
//! and emitted into `.stampalbum` files around individual `STAMP_ADD_IMG` / `STAMP_ADD` items.

use serde::{Deserialize, Serialize};

/// Comment marker emitted into `.txt` immediately before a styled stamp so `.txt`
/// remains 100% compatible with legacy AlbumEasy while `.stampalbum` conversion
/// expands it into native `NATIVE_STAMP_*` commands.
pub const NATIVE_STAMP_STYLE_MARKER: &str = "# NATIVE_STAMP_STYLE ";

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
            font: self.font.trim().to_ascii_uppercase(),
            size_pt: self.size_pt.filter(|v| v.is_finite() && *v > 0.0),
            color: self.color.trim().to_string(),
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

fn clean_opt_f64(val: Option<f64>, allow_negative: bool) -> Option<f64> {
    val.filter(|v| v.is_finite() && (allow_negative || *v >= 0.0))
}

impl StampNativeStyle {
    pub fn normalized(&self) -> Self {
        let mut out = Self {
            background_color: sanitize_token(&self.background_color),
            border_color: sanitize_token(&self.border_color),
            border_style: sanitize_token(&self.border_style).to_ascii_uppercase(),
            no_frame: self.no_frame,
            inner_border_enabled: self.inner_border_enabled,
            inner_border_offset_mm: clean_opt_f64(self.inner_border_offset_mm, false),
            inner_border_width_mm: clean_opt_f64(self.inner_border_width_mm, false),
            inner_border_style: sanitize_token(&self.inner_border_style).to_ascii_uppercase(),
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
            padding_unit: sanitize_token(&self.padding_unit).to_ascii_uppercase(),
            padding_h: clean_opt_f64(self.padding_h, false),
            padding_v: clean_opt_f64(self.padding_v, false),
            stretch_small: self.stretch_small,
            aspect_ratio: sanitize_token(&self.aspect_ratio).to_ascii_uppercase(),
            heading_padding_mm: clean_opt_f64(self.heading_padding_mm, true),
            footer_text_align: sanitize_token(&self.footer_text_align).to_ascii_uppercase(),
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
        !self.background_color.is_empty()
            || !self.border_color.is_empty()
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
        if !s.background_color.is_empty() {
            lines.push(format!("NATIVE_STAMP_BACKGROUND ({})", s.background_color));
        }
        if !s.border_color.is_empty() {
            lines.push(format!("COLOR_STAMP_BORDER ({})", s.border_color));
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
            if !s.inner_border_color.is_empty() {
                lines.push(format!(
                    "COLOR_STAMP_INNER_BORDER ({})",
                    s.inner_border_color
                ));
            }
        }
        if let Some(adj) = s.box_size_adjust_mm {
            lines.push(format!("STAMP_BOXES_SIZE_ADJUST ({adj:.2})"));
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
            let unit = if s.padding_unit == "PERCENT" {
                "PERCENT"
            } else {
                "MM"
            };
            let ph = s.padding_h.unwrap_or(0.0);
            let pv = s.padding_v.unwrap_or(ph);
            let stretch = if s.stretch_small.unwrap_or(false) {
                "STRETCH_SMALL"
            } else {
                "NO_STRETCH"
            };
            let aspect = if s.aspect_ratio == "FIT" {
                "FIT"
            } else {
                "PRESERVE"
            };
            let colour_mode = if s.grayscale.unwrap_or(false) {
                "GRAYSCALE"
            } else {
                "COLOUR"
            };
            let visibility = if s.hide_image { "HIDDEN" } else { "VISIBLE" };
            lines.push(format!(
                "NATIVE_STAMP_IMAGE_POLICY ({unit} {ph:.2} {pv:.2} {stretch} {aspect} {colour_mode} {visibility})"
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
            let color = if primary.color.is_empty() {
                "black"
            } else {
                primary.color.as_str()
            };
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
            let color = if primary.color.is_empty() {
                "black"
            } else {
                primary.color.as_str()
            };
            let left_q = quote_stampalbum_arg(&s.label_left.text);
            let right_q = quote_stampalbum_arg(&s.label_right.text);
            let mut parts = vec![font.to_string()];
            if let Some(sz) = primary.size_pt {
                parts.push(format!("{sz:.1}"));
            }
            parts.push(color.to_string());
            if let (Some(w), Some(ml)) = (s.side_label_wrap_width_mm, s.side_label_max_lines) {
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

    #[test]
    fn empty_style_serializes_to_empty_and_emits_nothing() {
        let style = StampNativeStyle::default();
        assert!(style.is_empty());
        assert_eq!(style.to_json_string(), "");
        assert!(style.emit_pre_commands().is_empty());
        assert!(style.emit_post_commands().is_empty());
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
            inner_border_style: "solid".to_string(),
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
}
