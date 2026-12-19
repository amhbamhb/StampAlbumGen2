//! Stamp heading/caption text building, policy-aware wrapping, and footprint geometry.

use super::dedupe::{is_effectively_duplicate_text, strip_bracket_tags};
use super::preview::unescape_preview_newlines;
use crate::album_globals::structs::Stamp;
use crate::album_utils::clean_text;
use std::path::Path;

/// Format a number string with thousand separators (commas).
/// Input: "1000000" Output: "1,000,000"
/// Also normalizes malformed grouped values (e.g. "4,545,4320" -> "45,454,320").
/// Leaves non-numeric parts unchanged.
pub(super) fn format_number_with_commas(s: &str) -> String {
    let trimmed = s.trim();
    if trimmed.is_empty() {
        return String::new();
    }

    // Accept digits plus common grouping separators and normalize from raw digits.
    // If any other character appears, treat as non-numeric and preserve as-is.
    let mut digits = String::new();
    for ch in trimmed.chars() {
        if ch.is_ascii_digit() {
            digits.push(ch);
        } else if matches!(ch, ',' | '.' | ' ' | '_' | '\'') {
            continue;
        } else {
            return trimmed.to_string();
        }
    }

    if digits.is_empty() {
        return trimmed.to_string();
    }

    let normalized = digits.trim_start_matches('0');
    let digits = if normalized.is_empty() {
        "0"
    } else {
        normalized
    };

    if digits.len() <= 3 {
        return digits.to_string();
    }

    let first_group_len = digits.len() % 3;
    let mut out = String::with_capacity(digits.len() + (digits.len() / 3));

    if first_group_len > 0 {
        out.push_str(&digits[..first_group_len]);
    }

    let mut i = first_group_len;
    while i < digits.len() {
        if !out.is_empty() {
            out.push(',');
        }
        out.push_str(&digits[i..i + 3]);
        i += 3;
    }

    out
}

pub(super) fn count_albumeasy_text_lines(s: &str) -> usize {
    // AlbumEasy line breaks can be represented as real newlines or escaped "\\n".
    // Count both so page-fit estimates match rendered PDF height.
    1 + s.matches('\n').count() + s.matches("\\n").count()
}

pub(super) fn count_nonempty_albumeasy_text_lines(s: &str) -> usize {
    if s.trim().is_empty() {
        return 0;
    }

    s.replace("\\n", "\n")
        .lines()
        .filter(|line| !line.trim().is_empty())
        .count()
}

pub(super) fn pad_centre_body_for_side_columns(
    top_block: &str,
    body: &str,
    left: &str,
    right_first_line: &str,
    right_second_line: &str,
) -> String {
    if top_block.trim().is_empty() && body.trim().is_empty() {
        return String::new();
    }

    let left_lines = count_nonempty_albumeasy_text_lines(left);
    let right = format!(
        "{}
{}",
        right_first_line, right_second_line
    );
    let right_lines = count_nonempty_albumeasy_text_lines(&right);
    let side_lines = left_lines.max(right_lines);

    let full_content = if !top_block.trim().is_empty() && !body.trim().is_empty() {
        format!("{}\n{}", top_block, body)
    } else if !top_block.trim().is_empty() {
        top_block.to_string()
    } else {
        body.to_string()
    };

    if side_lines == 0 {
        full_content
    } else {
        format!("{}{}", "\n".repeat(side_lines), full_content)
    }
}

pub(super) struct StampText {
    pub(super) left: String,
    pub(super) centre: String,
    pub(super) right: String,
    pub(super) raw_left: String,
    pub(super) raw_stamps_issued: String,
    pub(super) wrapped_desc: String,
    pub(super) raw_color: String,
}

pub(super) fn field_visibility_for_stamp(
    stamp: &Stamp,
) -> std::collections::BTreeMap<String, bool> {
    stamp
        .attrs
        .get("native_style_json")
        .map(|raw| crate::native_pdf::stamp_style::field_visibility_from_json(raw))
        .unwrap_or_default()
}

pub(super) fn series_field_visibility(
    stamp_rows: &[Vec<Stamp>],
) -> std::collections::BTreeMap<String, bool> {
    let mut merged = std::collections::BTreeMap::new();
    for row in stamp_rows {
        for stamp in row {
            let vis = field_visibility_for_stamp(stamp);
            for &key in crate::native_pdf::stamp_style::SERIES_HEADER_VISIBILITY_KEYS {
                if !merged.contains_key(key)
                    && let Some(&val) = vis.get(key)
                {
                    merged.insert(key.to_string(), val);
                }
            }
        }
    }
    merged
}

pub(super) fn resolve_vis(
    overrides: &std::collections::BTreeMap<String, bool>,
    key: &str,
    config_default: bool,
) -> bool {
    crate::native_pdf::stamp_style::resolve_field_visibility(overrides, key, config_default)
}

pub(super) fn usable_page_content_width_mm(config: &crate::config::Config) -> f64 {
    let page_width = config.album_page_width_mm.unwrap_or(215.9) as f64;
    let left_margin = config.page_left_margin_mm.unwrap_or(10.0) as f64;
    let right_margin = config.page_right_margin_mm.unwrap_or(10.0) as f64;
    let border_outer = config.page_border_outer.unwrap_or(0.5) as f64;
    let border_inner1 = config.page_border_inner1.unwrap_or(0.1) as f64;
    let border_inner2 = config.page_border_inner2.unwrap_or(0.0) as f64;
    let border_spacing = config.page_border_spacing.unwrap_or(3.0) as f64;
    let border_occupancy = border_outer
        + if border_inner1 > 0.0 {
            border_inner1 + border_spacing
        } else {
            0.0
        }
        + if border_inner2 > 0.0 {
            border_inner2 + border_spacing
        } else {
            0.0
        };
    let pages_spacing_h = config.album_pages_spacing_h.unwrap_or(0.0) as f64;
    (page_width - left_margin - right_margin - 2.0 * border_occupancy - 2.0 * pages_spacing_h)
        .max(40.0)
}

pub(super) fn effective_policy_wrap_width_mm(
    stamp_text_policy: Option<&crate::native_pdf::stamp_text::StampTextPolicy>,
    emit_width: f64,
    config: &crate::config::Config,
) -> Option<f64> {
    let max_page_w = usable_page_content_width_mm(config);
    stamp_text_policy.and_then(|policy| policy.wrap_width_mm_clamped(emit_width, max_page_w).ok())
}

pub(super) fn load_effective_stamp_text_policy(
    config: &crate::config::Config,
    album_dir: Option<&Path>,
) -> Option<crate::native_pdf::stamp_text::StampTextPolicy> {
    if !config.uses_native_pdf() {
        return None;
    }
    let loaded = match album_dir {
        Some(dir) => crate::config::with_album_config_override(dir, || {
            crate::config::load_effective_native_pdf_config("config.toml")
        }),
        None => crate::config::load_effective_native_pdf_config("config.toml"),
    };
    loaded.ok().and_then(|ncfg| ncfg.config.stamp_text)
}

pub(super) fn measure_wrapped_text(
    font: &str,
    size_pt: f64,
    albumeasy_text: &str,
    wrap_width_mm: Option<f64>,
) -> Option<crate::native_pdf::text::MeasuredText> {
    let clean = albumeasy_text.replace(" \\n ", "\n").replace("\\n", "\n");
    if clean.trim().is_empty() {
        return None;
    }
    let measured =
        crate::native_pdf::text::MeasuredText::new(font, size_pt.max(1.0), &clean).ok()?;
    if let Some(wrap_w) = wrap_width_mm {
        Some(measured.wrapped_to_width(wrap_w).unwrap_or(measured))
    } else {
        Some(measured)
    }
}

pub(super) fn format_preview_text_with_policy(
    font: &str,
    size_pt: f64,
    albumeasy_text: &str,
    wrap_width_mm: Option<f64>,
) -> String {
    if let Some(wrap_w) = wrap_width_mm
        && let Some(measured) = measure_wrapped_text(font, size_pt, albumeasy_text, Some(wrap_w))
    {
        return measured
            .lines
            .iter()
            .map(|l| l.text.as_str())
            .collect::<Vec<_>>()
            .join("\n");
    }
    unescape_preview_newlines(albumeasy_text)
}

pub(super) fn normalize_unwrapped_lines(raw: &str) -> String {
    let normalized = raw.replace("\\n", "\n");
    let lines: Vec<String> = normalized
        .split('\n')
        .map(|seg| seg.split_whitespace().collect::<Vec<_>>().join(" "))
        .filter(|seg| !seg.is_empty())
        .collect();
    lines.join("\\n")
}

pub(super) fn wrap_words_measured_to_mm(
    raw: &str,
    font: &str,
    size_pt: f64,
    max_width_mm: f64,
    fallback_max_chars: usize,
) -> String {
    let normalized = raw.replace("\\n", "\n");
    let probe = crate::native_pdf::text::MeasuredText::new(font, size_pt.max(1.0), " ").ok();
    let target_w = max_width_mm.max(1.0);
    let mut out_lines: Vec<String> = Vec::new();
    for seg in normalized.split('\n') {
        let trimmed = seg.trim();
        if trimmed.is_empty() {
            continue;
        }
        let mut current = String::new();
        for word in trimmed.split_whitespace() {
            let candidate = if current.is_empty() {
                word.to_string()
            } else {
                format!("{current} {word}")
            };
            let fits = probe
                .as_ref()
                .and_then(|p| p.with_text(&candidate).ok())
                .and_then(|m| m.lines.first().map(|l| l.width_mm <= target_w))
                .unwrap_or_else(|| candidate.chars().count() <= fallback_max_chars);
            if current.is_empty() || fits {
                current = candidate;
            } else {
                out_lines.push(current);
                current = word.to_string();
            }
        }
        if !current.is_empty() {
            out_lines.push(current);
        }
    }
    out_lines.join("\\n")
}

#[allow(dead_code)]
pub(super) fn build_stamp_text(
    stamp: &Stamp,
    config: &crate::config::Config,
    emit_width: f64,
    emit_height: f64,
) -> StampText {
    build_stamp_text_with_policy(stamp, config, emit_width, emit_height, None)
}

pub(super) fn build_stamp_text_with_policy(
    stamp: &Stamp,
    config: &crate::config::Config,
    emit_width: f64,
    _emit_height: f64,
    stamp_text_policy: Option<&crate::native_pdf::stamp_text::StampTextPolicy>,
) -> StampText {
    let vis = field_visibility_for_stamp(stamp);
    let include_denomination = resolve_vis(
        &vis,
        "denomination",
        config.include_denomination.unwrap_or(true),
    );
    let include_stamps_issued = resolve_vis(
        &vis,
        "stamps_issued",
        config.include_stamps_issued.unwrap_or(true),
    );
    let include_description = resolve_vis(
        &vis,
        "description",
        config.include_description.unwrap_or(true),
    );
    let include_color = resolve_vis(&vis, "color", config.include_color.unwrap_or(true));
    let include_mint_unused = resolve_vis(
        &vis,
        "mint_unused",
        config.include_mint_unused.unwrap_or(true),
    );
    let include_used = resolve_vis(&vis, "used", config.include_used.unwrap_or(true));
    // Left: denomination (may include surcharge like "20+10 (C)").
    // Wrap/split the denomination so a surcharge does not force the
    // centre/right columns to be overwritten. Prefer splitting at
    // a '+' when present (keep the '+' with the second line),
    // otherwise perform a small greedy word-wrap.
    let mut raw_left = clean_text(stamp.attrs.get("denomination").unwrap_or(&"".to_string()));
    if raw_left.trim().is_empty() {
        let face = clean_text(
            stamp
                .attrs
                .get("colnect_face_value")
                .unwrap_or(&"".to_string()),
        );
        let cur = clean_text(
            stamp
                .attrs
                .get("colnect_currency")
                .unwrap_or(&"".to_string()),
        );
        if !face.trim().is_empty() {
            raw_left = if cur.trim().is_empty() {
                face
            } else {
                format!("{} {}", face, cur)
            };
        }
    }
    if !include_denomination {
        raw_left.clear();
    }
    let caption_font = config.row_start_es_font.as_deref().unwrap_or("HN");
    let caption_size_pt = config.row_start_es_size.unwrap_or(6.0).max(1.0) as f64;
    let defer_to_native_policy = stamp_text_policy.is_some();

    let max_page_w = usable_page_content_width_mm(config);
    let col_w = config
        .stamp_caption_max_width_mm
        .map(|v| v as f64)
        .unwrap_or(45.0)
        .max(emit_width)
        .min(max_page_w);
    let padding_mm = 4.0_f64;
    let avail_width_mm = if col_w > padding_mm {
        col_w - padding_mm
    } else {
        col_w
    };
    let approx_char_width_mm = (caption_size_pt * 0.185).max(0.9);
    let fallback_chars_per_line =
        ((avail_width_mm / approx_char_width_mm).floor() as usize).clamp(14, 120);
    let left_max_width_mm = (avail_width_mm / 2.0).max(12.0);
    let fallback_chars_left =
        ((left_max_width_mm / approx_char_width_mm).floor() as usize).clamp(8, 60);

    let wrap_left = |s: &str| -> String {
        if s.trim().is_empty() {
            return String::new();
        }
        // If string contains a '+' and not whitespace around it (common surcharge form),
        // split at the first '+' and keep the '+' on the second line.
        if s.contains('+')
            && !s.contains(' ')
            && let Some(pos) = s.find('+')
        {
            let first = s[..pos].to_string();
            let second = format!("+{}", s[pos + 1..].trim());
            return format!("{}\\n{}", first, second);
        }
        if defer_to_native_policy {
            normalize_unwrapped_lines(s)
        } else {
            wrap_words_measured_to_mm(
                s,
                caption_font,
                caption_size_pt,
                left_max_width_mm,
                fallback_chars_left,
            )
        }
    };

    let left = wrap_left(&raw_left);
    // Centre: color, description, and stamps_issued (counts are shown here when present).
    // When `[native_pdf.stamp_text]` is enabled, emit logical lines without heuristic
    // pre-wrapping so Native PDF wraps using real AFM metrics against the configured
    // `StampTextPolicy` width (wrap_to_frame or expand_footprint). Otherwise wrap with
    // real AFM font metrics against `avail_width_mm` so captions use the true column width.
    let mut raw_stamps_issued = format_number_with_commas(&clean_text(
        stamp.attrs.get("stamps_issued").unwrap_or(&"".to_string()),
    ));
    if raw_stamps_issued.trim().is_empty() {
        raw_stamps_issued = format_number_with_commas(&clean_text(
            stamp
                .attrs
                .get("colnect_print_run")
                .unwrap_or(&"".to_string()),
        ));
    }
    if !include_stamps_issued {
        raw_stamps_issued.clear();
    }
    let raw_description = if include_description {
        clean_text(stamp.attrs.get("description").unwrap_or(&"".to_string()))
    } else {
        String::new()
    };
    let raw_color = if include_color {
        clean_text(stamp.attrs.get("color").unwrap_or(&"".to_string()))
    } else {
        String::new()
    };

    let wrap_description_words = |s: &str| -> String {
        if s.trim().is_empty() {
            return String::new();
        }
        if defer_to_native_policy {
            normalize_unwrapped_lines(s)
        } else {
            wrap_words_measured_to_mm(
                s,
                caption_font,
                caption_size_pt,
                avail_width_mm,
                fallback_chars_per_line,
            )
        }
    };

    let caption_probe =
        crate::native_pdf::text::MeasuredText::new(caption_font, caption_size_pt, " ").ok();

    enum ColnectPart {
        Labeled(&'static str, String),
        Prose(String),
    }

    // Format a labeled metadata field while keeping `Label: value` together.
    // Unlabeled prose descriptions (which may themselves contain colons such as
    // `two plates: Plate 3`) are handled directly as prose so the first line
    // is never treated as a non-wrapping label prefix.
    let wrap_colnect_part = |part: &ColnectPart| -> Option<String> {
        match part {
            ColnectPart::Labeled(label, value_raw) => {
                let value = value_raw.trim();
                if value.is_empty() {
                    return None;
                }
                if defer_to_native_policy {
                    let clean_val = normalize_unwrapped_lines(value);
                    if clean_val.is_empty() {
                        return None;
                    }
                    return Some(format!("{label}: {clean_val}"));
                }
                let value_words: Vec<&str> = value.split_whitespace().collect();
                if value_words.is_empty() {
                    return None;
                }
                let mut lines: Vec<String> = Vec::new();
                // Keep at least the first value word attached to the label so
                // `Label:` is never orphaned on its own line.
                let mut current = format!("{label}: {}", value_words[0]);
                for word in value_words.iter().skip(1) {
                    let candidate = format!("{current} {word}");
                    let fits = caption_probe
                        .as_ref()
                        .and_then(|p| p.with_text(&candidate).ok())
                        .and_then(|m| m.lines.first().map(|l| l.width_mm <= avail_width_mm))
                        .unwrap_or_else(|| candidate.chars().count() <= fallback_chars_per_line);
                    if fits {
                        current = candidate;
                    } else {
                        lines.push(current);
                        current = (*word).to_string();
                    }
                }
                if !current.is_empty() {
                    lines.push(current);
                }
                Some(lines.join("\\n"))
            }
            ColnectPart::Prose(raw) => {
                let trimmed = raw.trim();
                if trimmed.is_empty() {
                    return None;
                }
                let wrapped = wrap_description_words(trimmed);
                if wrapped.is_empty() {
                    None
                } else {
                    Some(wrapped)
                }
            }
        }
    };

    let wrapped_desc = wrap_description_words(&raw_description);

    // Get layout mode from config
    let detail_layout = config.stamp_detail_layout.as_deref().unwrap_or("inline");

    // Build Colnect data based on layout mode and config (plus per-stamp field_visibility overrides)
    let mut colnect_parts: Vec<ColnectPart> = Vec::new();
    let base_colnect_enabled = config.colnect_details_enabled() && detail_layout != "minimal";
    let mut enabled_fields = if base_colnect_enabled {
        config.effective_colnect_detail_field_set()
    } else {
        std::collections::HashSet::new()
    };
    let mut any_colnect_override_on = false;
    for (k, &show) in &vis {
        if let Some(cf) = k.strip_prefix("colnect.") {
            if show {
                enabled_fields.insert(cf.to_string());
                any_colnect_override_on = true;
            } else {
                enabled_fields.remove(cf);
                if cf == "printing" {
                    enabled_fields.remove("printing_type");
                }
            }
        }
    }
    let colnect_enabled = base_colnect_enabled || any_colnect_override_on;

    // Collect Colnect data when globally enabled (non-minimal) or explicitly toggled on for this stamp
    if colnect_enabled {
        if enabled_fields.contains("name")
            && let Some(v) = stamp.attrs.get("colnect_name")
        {
            colnect_parts.push(ColnectPart::Labeled("Name", v.clone()));
        }
        if enabled_fields.contains("catalog_codes")
            && let Some(v) = stamp.attrs.get("colnect_catalog_codes")
        {
            colnect_parts.push(ColnectPart::Labeled("Catalog", v.clone()));
        }
        if enabled_fields.contains("country")
            && let Some(v) = stamp.attrs.get("colnect_country")
        {
            colnect_parts.push(ColnectPart::Labeled("Country", v.clone()));
        }
        if enabled_fields.contains("colnect_link")
            && let Some(v) = stamp.attrs.get("colnect_page_url")
        {
            colnect_parts.push(ColnectPart::Labeled("Colnect link", v.clone()));
        }
        if enabled_fields.contains("description")
            && let Some(v) = stamp.attrs.get("colnect_description")
        {
            let cleaned_colnect_desc = clean_text(&strip_bracket_tags(v));
            if !cleaned_colnect_desc.trim().is_empty()
                && !is_effectively_duplicate_text(&raw_description, &cleaned_colnect_desc)
            {
                colnect_parts.push(ColnectPart::Prose(cleaned_colnect_desc));
            }
        }
        if enabled_fields.contains("themes")
            && let Some(v) = stamp.attrs.get("colnect_themes")
        {
            colnect_parts.push(ColnectPart::Labeled("Themes", v.clone()));
        }
        if (enabled_fields.contains("printing") || enabled_fields.contains("printing_type"))
            && let Some(v) = stamp.attrs.get("colnect_printing")
        {
            colnect_parts.push(ColnectPart::Labeled("Printing type", v.clone()));
        }
        if enabled_fields.contains("format")
            && let Some(v) = stamp.attrs.get("colnect_format")
        {
            colnect_parts.push(ColnectPart::Labeled("Format", v.clone()));
        }
        if enabled_fields.contains("emission")
            && let Some(v) = stamp.attrs.get("colnect_emission")
        {
            colnect_parts.push(ColnectPart::Labeled("Emission", v.clone()));
        }
        if enabled_fields.contains("paper")
            && let Some(v) = stamp.attrs.get("colnect_paper")
        {
            colnect_parts.push(ColnectPart::Labeled("Paper", v.clone()));
        }
        if enabled_fields.contains("gum")
            && let Some(v) = stamp.attrs.get("colnect_gum")
        {
            colnect_parts.push(ColnectPart::Labeled("Gum", v.clone()));
        }
        if enabled_fields.contains("designers")
            && let Some(v) = stamp.attrs.get("colnect_designers")
        {
            colnect_parts.push(ColnectPart::Labeled("Designers", v.clone()));
        }
        if enabled_fields.contains("printers")
            && let Some(v) = stamp.attrs.get("colnect_printers")
        {
            colnect_parts.push(ColnectPart::Labeled("Printers", v.clone()));
        }
        if enabled_fields.contains("colors")
            && let Some(v) = stamp.attrs.get("colnect_colors")
        {
            colnect_parts.push(ColnectPart::Labeled("Colors", v.clone()));
        }
        if enabled_fields.contains("watermark")
            && let Some(v) = stamp.attrs.get("colnect_watermark")
        {
            colnect_parts.push(ColnectPart::Labeled("Watermark", v.clone()));
        }
        // Perforation is shown in STAMP_HEADING; keep it out of stamp body text to avoid duplicate clutter.
        if enabled_fields.contains("issued_on")
            && let Some(v) = stamp.attrs.get("colnect_issued_on")
        {
            colnect_parts.push(ColnectPart::Labeled("Issued", v.clone()));
        }
        if enabled_fields.contains("expiry_date")
            && let Some(v) = stamp.attrs.get("colnect_expiry_date")
        {
            colnect_parts.push(ColnectPart::Labeled("Expiry", v.clone()));
        }
        if enabled_fields.contains("size")
            && let (Some(w), Some(h)) = (
                stamp.attrs.get("colnect_width_mm"),
                stamp.attrs.get("colnect_height_mm"),
            )
        {
            colnect_parts.push(ColnectPart::Labeled("Size", format!("{} x {} mm", w, h)));
        }
        if enabled_fields.contains("width")
            && let Some(v) = stamp.attrs.get("colnect_width_mm")
        {
            colnect_parts.push(ColnectPart::Labeled("Width", format!("{} mm", v)));
        }
        if enabled_fields.contains("height")
            && let Some(v) = stamp.attrs.get("colnect_height_mm")
        {
            colnect_parts.push(ColnectPart::Labeled("Height", format!("{} mm", v)));
        }
        if enabled_fields.contains("face_value")
            && let Some(v) = stamp.attrs.get("colnect_face_value")
        {
            if enabled_fields.contains("currency")
                && let Some(cur) = stamp.attrs.get("colnect_currency")
            {
                colnect_parts.push(ColnectPart::Labeled("Face value", format!("{} {}", v, cur)));
            } else {
                colnect_parts.push(ColnectPart::Labeled("Face value", v.clone()));
            }
        }
        if enabled_fields.contains("currency")
            && let Some(v) = stamp.attrs.get("colnect_currency")
        {
            colnect_parts.push(ColnectPart::Labeled("Currency", v.clone()));
        }
        if enabled_fields.contains("score")
            && let Some(v) = stamp.attrs.get("colnect_score")
        {
            if enabled_fields.contains("accuracy")
                && let Some(acc) = stamp.attrs.get("colnect_accuracy")
            {
                colnect_parts.push(ColnectPart::Labeled(
                    "Score",
                    format!("{} (Accuracy: {})", v, acc),
                ));
            } else {
                colnect_parts.push(ColnectPart::Labeled("Score", v.clone()));
            }
        }
        if enabled_fields.contains("accuracy")
            && let Some(v) = stamp.attrs.get("colnect_accuracy")
        {
            colnect_parts.push(ColnectPart::Labeled("Accuracy", v.clone()));
        }
        if enabled_fields.contains("ord_mi")
            && let Some(v) = stamp.attrs.get("colnect_ord_mi")
        {
            colnect_parts.push(ColnectPart::Labeled("MI order", v.clone()));
        }
        if enabled_fields.contains("ord_sn")
            && let Some(v) = stamp.attrs.get("colnect_ord_sn")
        {
            colnect_parts.push(ColnectPart::Labeled("SN order", v.clone()));
        }
        if enabled_fields.contains("ord_yt")
            && let Some(v) = stamp.attrs.get("colnect_ord_yt")
        {
            colnect_parts.push(ColnectPart::Labeled("YT order", v.clone()));
        }
        if enabled_fields.contains("ord_sg")
            && let Some(v) = stamp.attrs.get("colnect_ord_sg")
        {
            colnect_parts.push(ColnectPart::Labeled("SG order", v.clone()));
        }
        if enabled_fields.contains("parent_item")
            && let Some(v) = stamp.attrs.get("colnect_parent_item")
        {
            colnect_parts.push(ColnectPart::Labeled("Parent item", v.clone()));
        }
        if enabled_fields.contains("variant")
            && let Some(v) = stamp.attrs.get("colnect_variant")
        {
            colnect_parts.push(ColnectPart::Labeled("Variant", v.clone()));
        }
        if enabled_fields.contains("overprint_variant")
            && let Some(v) = stamp.attrs.get("colnect_overprint_variant")
        {
            colnect_parts.push(ColnectPart::Labeled("Overprint variant", v.clone()));
        }
        if enabled_fields.contains("list")
            && let Some(v) = stamp.attrs.get("colnect_list")
        {
            colnect_parts.push(ColnectPart::Labeled("List", v.clone()));
        }
        if enabled_fields.contains("quantity")
            && let Some(v) = stamp.attrs.get("colnect_quantity")
        {
            colnect_parts.push(ColnectPart::Labeled("Quantity", v.clone()));
        }
        if enabled_fields.contains("condition")
            && let Some(v) = stamp.attrs.get("colnect_condition")
        {
            colnect_parts.push(ColnectPart::Labeled("Condition", v.clone()));
        }
        if enabled_fields.contains("public_note")
            && let Some(v) = stamp.attrs.get("colnect_public_note")
        {
            colnect_parts.push(ColnectPart::Labeled("Public note", v.clone()));
        }
        if enabled_fields.contains("private_note")
            && let Some(v) = stamp.attrs.get("colnect_private_note")
        {
            colnect_parts.push(ColnectPart::Labeled("Private note", v.clone()));
        }
    }

    // Remove empty fields before formatting (prose descriptions are never split on `:`).
    colnect_parts.retain(|entry| match entry {
        ColnectPart::Labeled(_, value) => !value.trim().is_empty(),
        ColnectPart::Prose(text) => !text.trim().is_empty(),
    });

    let wrapped_colnect = {
        let mut wrapped_entries: Vec<String> = Vec::new();
        for (idx, entry) in colnect_parts.iter().enumerate() {
            if let Some(mut wrapped) = wrap_colnect_part(entry) {
                if idx + 1 < colnect_parts.len() {
                    wrapped.push(';');
                }
                wrapped_entries.push(wrapped);
            }
        }
        wrapped_entries.join("\\n")
    };

    // Build centre text based on layout mode, keeping stamps_issued at the top.
    let centre_body = match detail_layout {
        "minimal" => {
            // Minimal: suppress unmodified defaults, but honor any core or
            // Colnect fields explicitly toggled on for this stamp.
            let explicit_desc = vis.get("description").copied() == Some(true);
            let explicit_color = vis.get("color").copied() == Some(true);
            let mut blocks: Vec<String> = Vec::new();
            if explicit_desc && !wrapped_desc.is_empty() {
                blocks.push(wrapped_desc.clone());
            }
            if !wrapped_colnect.is_empty() {
                if explicit_desc && !wrapped_desc.is_empty() {
                    blocks.push(wrapped_colnect.clone());
                } else if !raw_stamps_issued.is_empty() {
                    blocks.push(format!("\\n{}", wrapped_colnect));
                } else {
                    blocks.push(wrapped_colnect.clone());
                }
            }
            if explicit_color && !raw_color.is_empty() {
                blocks.push(raw_color.clone());
            }
            blocks.join("\\n")
        }
        _ => {
            // Inline / separate_rows (now merged): detail text goes in the centre
            // parameter of STAMP_ADD_IMG, below the issued count.
            let mut blocks: Vec<String> = Vec::new();
            if !wrapped_desc.is_empty() {
                blocks.push(wrapped_desc.clone());
            }
            if !wrapped_colnect.is_empty() {
                if !wrapped_desc.is_empty() {
                    blocks.push(wrapped_colnect.clone());
                } else if !raw_stamps_issued.is_empty() {
                    blocks.push(format!("\\n{}", wrapped_colnect));
                } else {
                    blocks.push(wrapped_colnect.clone());
                }
            }
            if !raw_color.is_empty() {
                blocks.push(raw_color.clone());
            }
            blocks.join("\\n")
        }
    };

    // Helper: consider common placeholders as "empty"
    let get_meaningful = |key: &str| -> Option<String> {
        let v = clean_text(stamp.attrs.get(key).unwrap_or(&"".to_string()))
            .trim()
            .to_string();
        let low = v.to_lowercase();
        if v.is_empty() || low == "0" || low == "-" || low == "n/a" || low == "—" {
            None
        } else {
            Some(v)
        }
    };

    // Fetch cleaned values for all relevant keys
    let v_mint = get_meaningful("mint_condition");
    let v_unused = get_meaningful("unused");
    let v_used = get_meaningful("used");

    // Right-hand field rule: per user preference the right column must be
    //   - first line: mint_condition (if meaningful) else fallback to unused
    //   - second line: used
    // Do NOT shift used/unused into a separate third-right line here. The centre
    // field continues to hold `stamps_issued` when present.
    let first_line = if include_mint_unused {
        v_mint
            .or(v_unused.clone())
            .unwrap_or_else(|| "".to_string())
    } else {
        String::new()
    };
    let second_line = if include_used {
        v_used.clone().unwrap_or_else(|| "".to_string())
    } else {
        String::new()
    };
    let centre = pad_centre_body_for_side_columns(
        &raw_stamps_issued,
        &centre_body,
        &left,
        &first_line,
        &second_line,
    );
    let right = format!("{}\\n{}", first_line, second_line);

    StampText {
        left,
        centre,
        right,
        raw_left,
        raw_stamps_issued,
        wrapped_desc,
        raw_color,
    }
}

#[allow(dead_code)]
pub(super) fn stamp_content_height(
    stamp: &Stamp,
    config: &crate::config::Config,
    emit_width: f64,
    emit_height: f64,
) -> f64 {
    stamp_content_height_with_policy(stamp, config, emit_width, emit_height, None)
}

pub(super) fn stamp_content_height_with_policy(
    stamp: &Stamp,
    config: &crate::config::Config,
    emit_width: f64,
    emit_height: f64,
    stamp_text_policy: Option<&crate::native_pdf::stamp_text::StampTextPolicy>,
) -> f64 {
    let text =
        build_stamp_text_with_policy(stamp, config, emit_width, emit_height, stamp_text_policy);
    stamp_content_height_from_text(
        stamp,
        config,
        emit_width,
        emit_height,
        &text,
        stamp_text_policy,
    )
}

pub(super) fn stamp_content_height_from_text(
    stamp: &Stamp,
    config: &crate::config::Config,
    emit_width: f64,
    emit_height: f64,
    text: &StampText,
    stamp_text_policy: Option<&crate::native_pdf::stamp_text::StampTextPolicy>,
) -> f64 {
    let font = config.row_start_es_font.as_deref().unwrap_or("HN");
    let font_size = config.row_start_es_size.unwrap_or(6.0).max(1.0) as f64;
    let wrap_w = effective_policy_wrap_width_mm(stamp_text_policy, emit_width, config);
    let line_count = [&text.left, &text.centre, &text.right]
        .into_iter()
        .filter(|field| !field.replace("\\n", "").trim().is_empty())
        .map(|field| {
            if let Some(w) = wrap_w
                && let Some(measured) = measure_wrapped_text(font, font_size, field, Some(w))
            {
                measured.lines.len()
            } else {
                count_albumeasy_text_lines(field)
            }
        })
        .max()
        .unwrap_or(0);
    let vis = field_visibility_for_stamp(stamp);
    let show_catalog_numbers = resolve_vis(
        &vis,
        "catalog_numbers",
        config.include_catalog_numbers.unwrap_or(true),
    );
    let show_perforation = resolve_vis(
        &vis,
        "perforation",
        config.include_perforation.unwrap_or(true),
    );
    let heading_name = if resolve_vis(&vis, "stamp_name", true) {
        stamp.attrs.get("colnect_name").map(String::as_str)
    } else {
        None
    };
    let label = if show_catalog_numbers {
        crate::album_globals::generator::emit::resolve_stamp_heading_label(
            config,
            stamp.attrs.get("catalog_code").map(String::as_str),
        )
    } else {
        String::new()
    };
    let number = stamp
        .attrs
        .get("catalog_number")
        .or_else(|| stamp.attrs.get("scott_number"))
        .or_else(|| stamp.attrs.get("sg_number"))
        .map(String::as_str)
        .unwrap_or("");
    let sh_font = config.stamp_heading_font.as_deref().unwrap_or("HN");
    let heading_size = config.stamp_heading_size.unwrap_or(10.0) as i32;
    let heading_lines =
        crate::album_globals::generator::emit::estimate_stamp_heading_line_count_with_policy_capped(
            &label,
            number,
            heading_name,
            stamp
                .attrs
                .get("colnect_perforation")
                .or_else(|| stamp.attrs.get("perforation"))
                .map(String::as_str),
            show_perforation,
            emit_width,
            sh_font,
            heading_size,
            stamp_text_policy,
            Some(usable_page_content_width_mm(config)),
        );
    let text_line_height = (config.text_line_height_mm.unwrap_or(2.6) as f64)
        .max(config.row_start_es_size.unwrap_or(6.0) as f64 * 25.4 / 72.0);
    let heading_line_height = (heading_size.max(1) as f64) * 25.4 / 72.0
        + config.row_start_es_spacing.unwrap_or(0.1) as f64;
    emit_height
        + config.image_spacing_mm.unwrap_or(5.0) as f64
        + line_count as f64 * text_line_height
        + heading_lines as f64 * heading_line_height
}

#[allow(dead_code)]
pub(super) fn stamp_content_width(
    stamp: &Stamp,
    config: &crate::config::Config,
    emit_width: f64,
    emit_height: f64,
) -> f64 {
    stamp_content_width_with_policy(stamp, config, emit_width, emit_height, None)
}

pub(super) fn stamp_content_width_with_policy(
    stamp: &Stamp,
    config: &crate::config::Config,
    emit_width: f64,
    emit_height: f64,
    stamp_text_policy: Option<&crate::native_pdf::stamp_text::StampTextPolicy>,
) -> f64 {
    let text =
        build_stamp_text_with_policy(stamp, config, emit_width, emit_height, stamp_text_policy);
    stamp_content_width_from_text(stamp, config, emit_width, &text, stamp_text_policy)
}

pub(super) fn stamp_content_width_from_text(
    stamp: &Stamp,
    config: &crate::config::Config,
    emit_width: f64,
    text: &StampText,
    stamp_text_policy: Option<&crate::native_pdf::stamp_text::StampTextPolicy>,
) -> f64 {
    let font = config.row_start_es_font.as_deref().unwrap_or("HN");
    let font_size = config.row_start_es_size.unwrap_or(6.0).max(1.0) as f64;
    let wrap_w = effective_policy_wrap_width_mm(stamp_text_policy, emit_width, config);

    let measure = |t: &str| -> f64 {
        let clean = t.replace("\\n", "\n");
        if clean.trim().is_empty() {
            return 0.0;
        }
        if let Some(m) = measure_wrapped_text(font, font_size, t, wrap_w) {
            m.lines.iter().map(|l| l.width_mm).fold(0.0, f64::max)
        } else {
            clean
                .lines()
                .map(|line| line.chars().count() as f64 * font_size * 0.5 * 25.4 / 72.0)
                .fold(0.0, f64::max)
        }
    };

    let mut max_w = emit_width;

    let vis = field_visibility_for_stamp(stamp);
    let show_catalog_numbers = resolve_vis(
        &vis,
        "catalog_numbers",
        config.include_catalog_numbers.unwrap_or(true),
    );
    let show_perforation = resolve_vis(
        &vis,
        "perforation",
        config.include_perforation.unwrap_or(true),
    );
    let label = if show_catalog_numbers {
        crate::album_globals::generator::emit::resolve_stamp_heading_label(
            config,
            stamp.attrs.get("catalog_code").map(String::as_str),
        )
    } else {
        String::new()
    };
    let number = stamp
        .attrs
        .get("catalog_number")
        .or_else(|| stamp.attrs.get("scott_number"))
        .or_else(|| stamp.attrs.get("sg_number"))
        .map(String::as_str)
        .unwrap_or("");
    let sh_font = config.stamp_heading_font.as_deref().unwrap_or("HN");
    let sh_size = config.stamp_heading_size.unwrap_or(6.0).max(1.0) as f64;
    let stamp_name = if resolve_vis(&vis, "stamp_name", true) {
        stamp.attrs.get("colnect_name").map(String::as_str)
    } else {
        None
    };
    let heading_perforation = stamp
        .attrs
        .get("colnect_perforation")
        .or_else(|| stamp.attrs.get("perforation"))
        .map(String::as_str);

    let heading_w = crate::album_globals::generator::emit::format_stamp_heading_with_policy(
        &label,
        number,
        stamp_name,
        heading_perforation,
        show_perforation,
        emit_width,
        sh_font,
        sh_size as i32,
        stamp_text_policy,
    )
    .and_then(|heading| measure_wrapped_text(sh_font, sh_size, &heading, wrap_w))
    .map(|m| m.lines.iter().map(|l| l.width_mm).fold(0.0, f64::max))
    .unwrap_or(0.0);
    max_w = max_w.max(heading_w);

    let centre_w = measure(&text.centre);
    let left_w = measure(&text.left);
    let right_w = measure(&text.right);

    let extent_left = (emit_width / 2.0)
        .max(centre_w / 2.0)
        .max(heading_w / 2.0)
        .max(emit_width / 2.0 + left_w);
    let extent_right = (emit_width / 2.0)
        .max(centre_w / 2.0)
        .max(heading_w / 2.0)
        .max(emit_width / 2.0 + right_w);
    max_w = max_w.max(extent_left + extent_right);

    max_w
}
