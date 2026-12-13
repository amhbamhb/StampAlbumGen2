use super::loader::{deep_merge_toml_values, find_config_file_path};
use super::schema::EffectiveNativePdfConfig;
use super::{EMBEDDED_CONFIG_TEMPLATE, SCOPED_ALBUM_CONFIG_DIR};
use std::fs;
use std::path::PathBuf;

fn has_custom_native_border_colours(table: &toml::Value) -> bool {
    let Some(border) = table
        .get("native_pdf")
        .and_then(|v| v.get("border_colours"))
        .and_then(|v| v.as_table())
    else {
        return false;
    };
    ["outer", "inner1", "inner2"].iter().any(|key| {
        border
            .get(*key)
            .and_then(|v| v.as_str())
            .is_some_and(|val| !val.trim().eq_ignore_ascii_case("black"))
    })
}

/// Load the effective `[native_pdf.*]` configuration by merging:
/// 1) Embedded `config_template.toml` defaults (so older user configs without
///    `[native_pdf.*]` tables remain valid)
/// 2) Global `config.toml` (if found)
/// 3) Scoped album-local `config.toml` override (if active)
fn strip_inline_toml_comment_from_polluted_string(raw: &str) -> Option<&str> {
    let trimmed = raw.trim();
    let bytes = trimmed.as_bytes();
    let mut in_double = false;
    let mut in_single = false;
    let mut escaped = false;
    for (idx, &b) in bytes.iter().enumerate() {
        if in_double {
            if escaped {
                escaped = false;
            } else if b == b'\\' {
                escaped = true;
            } else if b == b'"' {
                in_double = false;
            }
        } else if in_single {
            if b == b'\'' {
                in_single = false;
            }
        } else {
            match b {
                b'"' => in_double = true,
                b'\'' => in_single = true,
                b'#' => {
                    let prefix = trimmed[..idx].trim();
                    if !prefix.is_empty() {
                        return Some(prefix);
                    }
                    return None;
                }
                _ => {}
            }
        }
    }
    None
}

fn sanitize_inline_comment_polluted_toml(value: &mut toml::Value) -> usize {
    let mut repaired = 0;
    match value {
        toml::Value::Table(tbl) => {
            for (_, entry) in tbl.iter_mut() {
                repaired += sanitize_inline_comment_polluted_toml(entry);
            }
        }
        toml::Value::String(text) => {
            if let Some(prefix) = strip_inline_toml_comment_from_polluted_string(text)
                && let Ok(parsed) = toml::from_str::<toml::Table>(&format!("v = {prefix}"))
                && let Some(clean_val) = parsed.get("v")
            {
                *value = clean_val.clone();
                repaired += 1;
            }
        }
        _ => {}
    }
    repaired
}

pub fn load_effective_native_pdf_config(
    global_path: &str,
) -> Result<EffectiveNativePdfConfig, String> {
    let mut merged: toml::Value = toml::from_str(EMBEDDED_CONFIG_TEMPLATE)
        .map_err(|e| format!("Failed to parse embedded config template for native PDF: {e}"))?;
    let mut base_dir = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    let mut apply_border_colors = false;

    if let Some(global_file) = find_config_file_path(global_path) {
        if let Some(parent) = global_file.parent() {
            base_dir = parent.to_path_buf();
        }
        if let Ok(content) = fs::read_to_string(&global_file) {
            let mut user_val: toml::Value = toml::from_str(&content).map_err(|e| {
                format!(
                    "Invalid TOML in {} while loading native_pdf settings: {e}",
                    global_file.display()
                )
            })?;
            let repaired = sanitize_inline_comment_polluted_toml(&mut user_val);
            if repaired > 0 {
                crate::review_ui::log_runtime_event(&format!(
                    "[PDF] Auto-cleaned {} comment-polluted value(s) in {}",
                    repaired,
                    global_file.display()
                ));
            }
            if has_custom_native_border_colours(&user_val) {
                apply_border_colors = true;
            }
            merged = deep_merge_toml_values(merged, user_val);
        }
    }

    if let Some(album_dir) = SCOPED_ALBUM_CONFIG_DIR.with(|slot| slot.borrow().clone()) {
        let override_path = album_dir.join("config.toml");
        if override_path.is_file()
            && let Ok(content) = fs::read_to_string(&override_path)
        {
            let mut override_val: toml::Value = toml::from_str(&content).map_err(|e| {
                format!(
                    "Invalid TOML in {} while loading native_pdf settings: {e}",
                    override_path.display()
                )
            })?;
            let repaired = sanitize_inline_comment_polluted_toml(&mut override_val);
            if repaired > 0 {
                crate::review_ui::log_runtime_event(&format!(
                    "[PDF] Auto-cleaned {} comment-polluted value(s) in {}",
                    repaired,
                    override_path.display()
                ));
            }
            if has_custom_native_border_colours(&override_val) {
                apply_border_colors = true;
            }
            if override_val
                .get("native_pdf")
                .and_then(|v| v.get("decorative_border"))
                .and_then(|v| v.get("definition_file"))
                .and_then(|v| v.as_str())
                .is_some_and(|s| !s.trim().is_empty())
            {
                base_dir = album_dir;
            }
            merged = deep_merge_toml_values(merged, override_val);
        }
    }

    let merged_toml = toml::to_string(&merged)
        .map_err(|e| format!("Failed to serialize merged native PDF config: {e}"))?;
    let config = crate::native_pdf::config::NativePdfConfig::from_toml_in(&merged_toml, &base_dir)?;
    Ok(EffectiveNativePdfConfig {
        config,
        apply_border_colors,
    })
}
