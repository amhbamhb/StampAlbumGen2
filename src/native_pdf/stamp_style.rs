//! Per-stamp Native PDF styling overrides stored in SQLite (`stamps.native_style_json`)
//! and emitted into `.stampalbum` files around individual `STAMP_ADD_IMG` / `STAMP_ADD` items.

use super::{colour::NamedColour, stamp_shape::StampShape};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Comment marker emitted into `.txt` immediately before a styled stamp so `.txt`
/// remains parseable by classic AlbumEasy (which safely ignores `#` comments) while
/// `.stampalbum` conversion expands it into Native PDF `NATIVE_STAMP_*` commands.
/// Per-stamp styling is a Native PDF (`.stampalbum`) feature only.
pub const NATIVE_STAMP_STYLE_MARKER: &str = "# NATIVE_STAMP_STYLE ";

/// Comment marker emitted into `.txt` immediately before a styled stamp carrying its
/// physical (pre-clearance, pre-adjust) dimensions and per-axis clearance additions:
/// `# NATIVE_STAMP_PHYSICAL_DIMS <phys_w> <phys_h> <add_w> <add_h>`.
/// Classic AlbumEasy ignores `#` comments, while `.stampalbum` conversion rotates only
/// `(phys_w, phys_h)` before reapplying `(add_w, add_h)` so per-axis mounting clearance
/// is never rotated or enlarged.
pub const NATIVE_STAMP_PHYSICAL_DIMS_MARKER: &str = "# NATIVE_STAMP_PHYSICAL_DIMS ";

/// Parse the 4 space-separated millimeter values `(phys_w, phys_h, add_w, add_h)` from
/// the payload after [`NATIVE_STAMP_PHYSICAL_DIMS_MARKER`].
pub fn parse_physical_dims_marker(raw: &str) -> Option<(f64, f64, f64, f64)> {
    let mut parts = raw.split_whitespace();
    let phys_w: f64 = parts.next()?.parse().ok()?;
    let phys_h: f64 = parts.next()?.parse().ok()?;
    let add_w: f64 = parts.next()?.parse().ok()?;
    let add_h: f64 = parts.next()?.parse().ok()?;
    if parts.next().is_some() {
        return None;
    }
    if !phys_w.is_finite()
        || !phys_h.is_finite()
        || !add_w.is_finite()
        || !add_h.is_finite()
        || phys_w <= 0.0
        || phys_h <= 0.0
    {
        return None;
    }
    Some((phys_w, phys_h, add_w, add_h))
}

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

/// Canonical keys supported by per-stamp / per-series `field_visibility` overrides.
pub const VALID_FIELD_VISIBILITY_KEYS: &[&str] = &[
    // Series header fields
    "series",
    "date",
    "watermark",
    "perforation",
    "engraving",
    "design",
    // Stamp heading & core caption fields
    "catalog_numbers",
    "stamp_name",
    "denomination",
    "description",
    "color",
    "stamps_issued",
    "mint_unused",
    "used",
    // Colnect detail fields ([colnect.fields])
    "colnect.name",
    "colnect.catalog_codes",
    "colnect.country",
    "colnect.colnect_link",
    "colnect.description",
    "colnect.themes",
    "colnect.printing",
    "colnect.format",
    "colnect.emission",
    "colnect.paper",
    "colnect.gum",
    "colnect.designers",
    "colnect.printers",
    "colnect.colors",
    "colnect.watermark",
    "colnect.issued_on",
    "colnect.expiry_date",
    "colnect.size",
    "colnect.width",
    "colnect.height",
    "colnect.face_value",
    "colnect.currency",
    "colnect.score",
    "colnect.accuracy",
    "colnect.ord_mi",
    "colnect.ord_sn",
    "colnect.ord_yt",
    "colnect.ord_sg",
    "colnect.parent_item",
    "colnect.variant",
    "colnect.overprint_variant",
    "colnect.list",
    "colnect.quantity",
    "colnect.condition",
    "colnect.public_note",
    "colnect.private_note",
];

/// Series-header visibility keys that control the series title/metadata block.
pub const SERIES_HEADER_VISIBILITY_KEYS: &[&str] = &[
    "series",
    "date",
    "watermark",
    "perforation",
    "engraving",
    "design",
];

/// Normalize a raw `field_visibility` override map, keeping only recognized canonical keys.
pub fn normalize_field_visibility_map(raw: &BTreeMap<String, bool>) -> BTreeMap<String, bool> {
    let mut out = BTreeMap::new();
    for (k, &v) in raw {
        let mut norm = k.trim().to_ascii_lowercase();
        if norm == "colnect.printing_type" {
            norm = "colnect.printing".to_string();
        }
        if VALID_FIELD_VISIBILITY_KEYS.contains(&norm.as_str()) {
            out.insert(norm, v);
        }
    }
    out
}

/// Extract the per-stamp `field_visibility` map from a raw `native_style_json` string.
pub fn field_visibility_from_json(raw: &str) -> BTreeMap<String, bool> {
    StampNativeStyle::from_json_str(raw)
        .map(|s| s.field_visibility)
        .unwrap_or_default()
}

/// Resolve an effective boolean visibility setting by checking per-stamp overrides first
/// and falling back to `config_default`.
pub fn resolve_field_visibility(
    overrides: &BTreeMap<String, bool>,
    key: &str,
    config_default: bool,
) -> bool {
    overrides.get(key).copied().unwrap_or(config_default)
}

/// Merge a new `field_visibility` map into an existing `native_style_json` string while
/// preserving every visual style property already saved on that stamp.
pub fn merge_field_visibility_into_json(
    existing_json: &str,
    overrides: &BTreeMap<String, bool>,
) -> String {
    let mut style = StampNativeStyle::from_json_str(existing_json).unwrap_or_default();
    style.field_visibility = normalize_field_visibility_map(overrides);
    style.to_json_string()
}

/// Compute the active `config.toml` default visibility (`true`/`false`) for every
/// canonical field in [`VALID_FIELD_VISIBILITY_KEYS`].
pub fn config_field_visibility_defaults(config: &crate::config::Config) -> BTreeMap<String, bool> {
    let mut map = BTreeMap::new();
    map.insert("series".to_string(), config.include_series.unwrap_or(true));
    map.insert("date".to_string(), config.include_date.unwrap_or(true));
    map.insert(
        "watermark".to_string(),
        config.include_watermark.unwrap_or(true),
    );
    map.insert(
        "perforation".to_string(),
        config.include_perforation.unwrap_or(true),
    );
    map.insert(
        "engraving".to_string(),
        config.include_engraving.unwrap_or(true),
    );
    map.insert("design".to_string(), config.include_design.unwrap_or(true));
    map.insert(
        "catalog_numbers".to_string(),
        config.include_catalog_numbers.unwrap_or(true),
    );
    map.insert("stamp_name".to_string(), true);
    map.insert(
        "denomination".to_string(),
        config.include_denomination.unwrap_or(true),
    );
    let detail_layout = config.stamp_detail_layout.as_deref().unwrap_or("inline");
    let is_minimal = detail_layout == "minimal";
    map.insert(
        "description".to_string(),
        !is_minimal && config.include_description.unwrap_or(true),
    );
    map.insert(
        "color".to_string(),
        !is_minimal && config.include_color.unwrap_or(true),
    );
    map.insert(
        "stamps_issued".to_string(),
        config.include_stamps_issued.unwrap_or(true),
    );
    map.insert(
        "mint_unused".to_string(),
        config.include_mint_unused.unwrap_or(true),
    );
    map.insert("used".to_string(), config.include_used.unwrap_or(true));

    let colnect_enabled = config.colnect_details_enabled();
    let enabled_fields = if colnect_enabled && detail_layout != "minimal" {
        config.effective_colnect_detail_field_set()
    } else {
        std::collections::HashSet::new()
    };
    for &key in VALID_FIELD_VISIBILITY_KEYS {
        if let Some(cf) = key.strip_prefix("colnect.") {
            let active = if cf == "printing" {
                enabled_fields.contains("printing") || enabled_fields.contains("printing_type")
            } else {
                enabled_fields.contains(cf)
            };
            map.insert(key.to_string(), active);
        }
    }
    map
}

/// Extract the per-stamp `box_size_adjust_mm` delta from a raw `native_style_json`
/// string, returning `0.0` when absent or invalid.
pub fn box_size_adjust_from_json(raw: &str) -> f64 {
    StampNativeStyle::from_json_str(raw)
        .and_then(|s| s.box_size_adjust_mm)
        .filter(|v| v.is_finite())
        .unwrap_or(0.0)
}

/// Extract whether the per-stamp Dedicated Feature / Auto-Expand Box mode is enabled
/// from a raw `native_style_json` string.
pub fn auto_expand_from_json(raw: &str) -> bool {
    StampNativeStyle::from_json_str(raw)
        .map(|s| s.feature_box_auto_expand)
        .unwrap_or(false)
}

fn default_true() -> bool {
    true
}

/// Normalize a clockwise rotation angle in degrees into `(0.0, 360.0)`, snapping values
/// within `0.01°` of right angles (`0°/360°`, `90°`, `180°`, `270°`). Returns `None` when
/// the angle is zero/unrotated or non-finite.
pub fn normalize_rotation_deg(deg: f64) -> Option<f64> {
    if !deg.is_finite() {
        return None;
    }
    let d = deg.rem_euclid(360.0);
    if d < 0.01 || (360.0 - d).abs() < 0.01 {
        return None;
    }
    if (d - 90.0).abs() < 0.01 {
        return Some(90.0);
    }
    if (d - 180.0).abs() < 0.01 {
        return Some(180.0);
    }
    if (d - 270.0).abs() < 0.01 {
        return Some(270.0);
    }
    Some((d * 100.0).round() / 100.0)
}

/// Compute rotated stamp bounding dimensions `(width_mm, height_mm)` for a clockwise rotation
/// angle in degrees:
/// - `0°` / `180°` preserves `(width_mm, height_mm)`
/// - `90°` / `270°` swaps `(height_mm, width_mm)`
/// - Arbitrary angles (such as `45°`) compute `(w*|cos θ| + h*|sin θ|, w*|sin θ| + h*|cos θ|)`.
pub fn rotated_dimensions_mm(width_mm: f64, height_mm: f64, rotation_deg: f64) -> (f64, f64) {
    match normalize_rotation_deg(rotation_deg) {
        None => (width_mm, height_mm),
        Some(d) if (d - 180.0).abs() < 1e-6 => (width_mm, height_mm),
        Some(d) if (d - 90.0).abs() < 1e-6 || (d - 270.0).abs() < 1e-6 => (height_mm, width_mm),
        Some(d) => {
            let rad = d.to_radians();
            let c = rad.cos().abs();
            let s = rad.sin().abs();
            (width_mm * c + height_mm * s, width_mm * s + height_mm * c)
        }
    }
}

/// Apply per-stamp rotation dimension swapping/bounding-box adjustment from `native_style_json`
/// when `image_rotation_deg` is set and `rotation_adjust_dimensions` is enabled.
pub fn rotated_dimensions_from_json(raw: &str, width_mm: f64, height_mm: f64) -> (f64, f64) {
    let Some(style) = StampNativeStyle::from_json_str(raw) else {
        return (width_mm, height_mm);
    };
    if !style.rotation_adjust_dimensions {
        return (width_mm, height_mm);
    }
    match style.image_rotation_deg {
        Some(deg) => rotated_dimensions_mm(width_mm, height_mm, deg),
        None => (width_mm, height_mm),
    }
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

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct StampNativeStyle {
    // Frame & Background
    #[serde(default)]
    pub stamp_shape: String,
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
    #[serde(default)]
    pub feature_box_auto_expand: bool,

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
    #[serde(default)]
    pub image_rotation_deg: Option<f64>,
    #[serde(default = "default_true")]
    pub rotation_adjust_dimensions: bool,

    // Per-stamp / per-series text field print visibility overrides (Edit Stamp dialog).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub field_visibility: BTreeMap<String, bool>,
}

impl Default for StampNativeStyle {
    fn default() -> Self {
        Self {
            stamp_shape: String::new(),
            background_color: String::new(),
            border_color: String::new(),
            border_style: String::new(),
            no_frame: false,
            inner_border_enabled: false,
            inner_border_offset_mm: None,
            inner_border_width_mm: None,
            inner_border_style: String::new(),
            inner_border_color: String::new(),
            box_size_adjust_mm: None,
            feature_box_auto_expand: false,
            label_above: StampLabelStyle::default(),
            label_below: StampLabelStyle::default(),
            label_left: StampLabelStyle::default(),
            label_right: StampLabelStyle::default(),
            side_label_wrap_width_mm: None,
            side_label_max_lines: None,
            grayscale: None,
            hide_image: false,
            padding_unit: String::new(),
            padding_h: None,
            padding_v: None,
            stretch_small: None,
            aspect_ratio: String::new(),
            heading_padding_mm: None,
            footer_text_align: String::new(),
            footer_text_pad_mm: None,
            image_rotation_deg: None,
            rotation_adjust_dimensions: true,
            field_visibility: BTreeMap::new(),
        }
    }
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

fn normalize_stamp_shape(raw: &str) -> String {
    let tok = sanitize_token(raw);
    if tok.is_empty() {
        return String::new();
    }
    match StampShape::parse(&tok) {
        Ok(StampShape::Rectangle) => String::new(),
        Ok(shape) => shape.as_canonical_token().to_string(),
        Err(_) => String::new(),
    }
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
        if !self.stamp_shape.trim().is_empty() {
            StampShape::parse(&self.stamp_shape)?;
        }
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
        if self.image_rotation_deg.is_some_and(|v| !v.is_finite()) {
            return Err("Image rotation angle must be a finite number of degrees.".to_string());
        }
        Ok(())
    }

    pub fn normalized(&self) -> Self {
        let mut out = Self {
            stamp_shape: normalize_stamp_shape(&self.stamp_shape),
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
            feature_box_auto_expand: self.feature_box_auto_expand,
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
            image_rotation_deg: self.image_rotation_deg.and_then(normalize_rotation_deg),
            rotation_adjust_dimensions: self
                .image_rotation_deg
                .and_then(normalize_rotation_deg)
                .map(|_| self.rotation_adjust_dimensions)
                .unwrap_or(true),
            field_visibility: normalize_field_visibility_map(&self.field_visibility),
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
        !self.stamp_shape.is_empty()
            || valid_color_or_none(&self.background_color).is_some()
            || valid_color_or_none(&self.border_color).is_some()
            || !self.border_style.is_empty()
            || self.inner_border_enabled
            || self.box_size_adjust_mm.is_some()
            || self.feature_box_auto_expand
            || self.heading_padding_mm.is_some()
            || !self.footer_text_align.is_empty()
            || self.footer_text_pad_mm.is_some()
            || self.image_rotation_deg.is_some()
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
        if !s.stamp_shape.is_empty() {
            lines.push(format!("NATIVE_STAMP_SHAPE ({})", s.stamp_shape));
        }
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
        if s.feature_box_auto_expand {
            lines.push("NATIVE_STAMP_AUTO_EXPAND (ON)".to_string());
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
        if let Some(deg) = s.image_rotation_deg {
            let formatted = if (deg - deg.round()).abs() < 1e-6 {
                format!("{:.0}", deg.round())
            } else {
                format!("{deg:.2}")
                    .trim_end_matches('0')
                    .trim_end_matches('.')
                    .to_string()
            };
            lines.push(format!("NATIVE_STAMP_IMAGE_ROTATE ({formatted})"));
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
#[path = "stamp_style_tests.rs"]
mod tests;
