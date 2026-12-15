use super::first_run::ensure_config_and_template_files;
use super::schema::Config;
use super::{EMBEDDED_CONFIG_TEMPLATE, SCOPED_ALBUM_CONFIG_DIR, SCOPED_STAMP_SORT_ORDER};
use log::{debug, info};
use std::fs;
use std::path::{Path, PathBuf};

/// Build the ordered candidate paths to search for a config or mapping file:
/// - If `path` is absolute, only that exact file is checked.
/// - Otherwise, searches up to 8 parent directories from the current working
///   directory, then up to 8 parent directories from the executable directory,
///   falling back to the literal `path`.
pub(super) fn candidate_config_search_paths(path: &str) -> Vec<PathBuf> {
    if Path::new(path).is_absolute() {
        return vec![PathBuf::from(path)];
    }

    let mut paths = Vec::new();

    if let Ok(mut dir) = std::env::current_dir() {
        for _ in 0..8 {
            paths.push(dir.join(path));
            if !dir.pop() {
                break;
            }
        }
    }

    if let Ok(exe_path) = std::env::current_exe()
        && let Some(mut exe_dir) = exe_path.parent()
    {
        for _ in 0..8 {
            paths.push(exe_dir.join(path));
            if let Some(parent) = exe_dir.parent() {
                exe_dir = parent;
            } else {
                break;
            }
        }
    }

    paths.push(PathBuf::from(path));
    paths
}

/// Find the active global config file using the same search order as `load_config`.
pub(super) fn find_config_file_path(path: &str) -> Option<PathBuf> {
    candidate_config_search_paths(path)
        .into_iter()
        .find(|candidate| candidate.is_file())
}

/// Compare the keys in the user's config file against the embedded template.
/// Returns a list of key names that appear in the template but are absent from
/// the user config, indicating options added since the user last initialised
/// their config.
///
/// Only top-level TOML keys are compared (section headers and comments are
/// ignored).  The check is purely additive — it never reports keys that exist
/// in the user config but not in the template.
pub fn check_config_staleness(user_config_content: &str) -> Vec<String> {
    fn extract_keys(content: &str) -> std::collections::HashSet<String> {
        let Ok(re) = regex::Regex::new(r"(?m)^([a-z_][a-z_0-9]*)\s*=") else {
            return std::collections::HashSet::new();
        };
        re.captures_iter(content)
            .map(|c| c[1].to_string())
            .collect()
    }

    let template_keys = extract_keys(EMBEDDED_CONFIG_TEMPLATE);
    let user_keys = extract_keys(user_config_content);

    let mut missing: Vec<String> = template_keys.difference(&user_keys).cloned().collect();
    missing.sort();
    missing
}

/// Create or update the canonical config file from the template or defaults.
/// If `force` is false and the target file exists, this function will return
/// Ok(()) without modifying the file. If `force` is true and the file exists,
/// the existing file will be renamed to a timestamped backup before writing.
pub fn create_config_from_template(
    path: &str,
    force: bool,
) -> Result<(), Box<dyn std::error::Error>> {
    let cwd = std::env::current_dir()?;
    let target = cwd.join(path);
    let template = cwd.join("config_template.toml");

    if target.exists() && !force {
        // Do not overwrite by default
        println!(
            "Config file '{}' already exists; not overwriting (use --force-init-config to overwrite).",
            target.display()
        );
        return Ok(());
    }

    // If target exists and force is true, back it up first
    if target.exists() && force {
        let ts = chrono::Utc::now().format("%Y%m%dT%H%M%SZ").to_string();
        let backup_name = format!("{}.bak.{}", target.display(), ts);
        fs::copy(&target, &backup_name)?;
        println!("Backed up existing config to {}", backup_name);
    }

    if template.exists() {
        fs::copy(&template, &target)?;
        println!(
            "Copied template {} -> {}",
            template.display(),
            target.display()
        );
    } else {
        fs::write(&template, EMBEDDED_CONFIG_TEMPLATE)?;
        fs::copy(&template, &target)?;
        println!(
            "Template was missing. Wrote embedded template {} and copied to {}",
            template.display(),
            target.display()
        );
    }

    Ok(())
}

/// Detects duplicate keys in TOML content by parsing line by line
/// Returns a vector of duplicate key names if any are found
pub(super) fn detect_duplicate_keys(content: &str) -> Option<Vec<String>> {
    use std::collections::HashMap;

    let mut key_counts: HashMap<String, usize> = HashMap::new();
    let mut duplicates: Vec<String> = Vec::new();
    let mut current_table_path = String::new();

    for line in content.lines() {
        let trimmed_no_comment = line.split('#').next().unwrap_or_default().trim();

        // Skip comments and empty lines
        if trimmed_no_comment.is_empty() {
            continue;
        }

        // Track table scope so keys with the same name in different
        // sections (for example `description` in multiple tables) are not
        // reported as duplicates.
        if trimmed_no_comment.starts_with("[[") && trimmed_no_comment.ends_with("]]") {
            current_table_path = trimmed_no_comment
                .trim_start_matches("[[")
                .trim_end_matches("]]")
                .trim()
                .to_string();
            continue;
        }
        if trimmed_no_comment.starts_with('[') && trimmed_no_comment.ends_with(']') {
            current_table_path = trimmed_no_comment
                .trim_start_matches('[')
                .trim_end_matches(']')
                .trim()
                .to_string();
            continue;
        }

        // Look for key = value patterns (basic detection)
        if let Some(key_end) = trimmed_no_comment.find('=') {
            let key = trimmed_no_comment[..key_end].trim();

            // Skip if key contains brackets (array/table syntax)
            if key.contains('[') || key.contains(']') {
                continue;
            }

            // Remove quotes if present
            let clean_key = key.trim_matches('"').trim_matches('\'');
            let scoped_key = if current_table_path.is_empty() {
                clean_key.to_string()
            } else {
                format!("{}.{}", current_table_path, clean_key)
            };

            *key_counts.entry(scoped_key).or_insert(0) += 1;
        }
    }

    // Collect keys that appear more than once
    for (key, count) in key_counts {
        if count > 1 {
            duplicates.push(key);
        }
    }

    if duplicates.is_empty() {
        None
    } else {
        duplicates.sort();
        Some(duplicates)
    }
}

pub fn load_config(path: &str) -> Config {
    // If the caller provided an absolute path, only try that exact file.
    // This is useful for tests which create a temporary config file and want
    // to parse it without changing the process-wide current working directory.
    let try_paths = candidate_config_search_paths(path);

    for candidate in try_paths.iter() {
        debug!("Trying config path: {}", candidate.display());
        if let Ok(content) = fs::read_to_string(candidate) {
            info!("Found config file at: {}", candidate.display());
            debug!(
                "Config file content (first 200 chars): {}",
                content.chars().take(200).collect::<String>()
            );

            // Check for duplicate keys in the TOML content
            if let Some(duplicates) = detect_duplicate_keys(&content) {
                eprintln!(
                    "WARNING: Config file '{}' contains duplicate keys:",
                    candidate.display()
                );
                for key in duplicates {
                    eprintln!("  - '{}' appears multiple times", key);
                }
                eprintln!("The last value for each duplicate key will be used.");
                eprintln!("Consider removing the duplicate entries to clean up your config file.");
            }

            // First parse into a generic toml::Value to inspect raw mapping
            if let Ok(_value) = toml::from_str::<toml::Value>(&content) {
                // Successfully parsed into toml::Value; suppress noisy stdout debug prints
                // and use the log crate for structured logging instead.
                debug!("Successfully parsed as TOML");
            } else {
                // Provide user-friendly error message for TOML parsing failures
                eprintln!(
                    "ERROR: Config file '{}' contains invalid TOML syntax.",
                    candidate.display()
                );
                eprintln!("Common issues:");
                eprintln!("- Duplicate keys (same setting appears multiple times)");
                eprintln!("- Invalid value format (e.g., missing quotes around strings)");
                eprintln!("- Syntax errors (unmatched brackets, invalid characters)");
                eprintln!("Please check the file and fix any syntax errors.");
                eprintln!("File content preview (first 10 lines):");
                for (i, line) in content.lines().enumerate().take(10) {
                    eprintln!("  {}: {}", i + 1, line);
                }
                continue;
            }

            // Parse the content into a toml::Value so we can detect keys that
            // may have been placed inside `[header_formatting]` by mistake.
            match toml::from_str::<toml::Value>(&content) {
                Ok(mut value) => {
                    debug!(
                        "Successfully parsed TOML structure from {}",
                        candidate.display()
                    );
                    // If keys are present inside the header_formatting table but
                    // not at top-level, promote them to top-level so deserialization
                    // into `Config` picks them up. This handles malformed or
                    // legacy configs that put page/layout keys inside
                    // `[header_formatting]`.
                    if let Some(hf_table) = value
                        .get("header_formatting")
                        .and_then(|v| v.as_table())
                        .cloned()
                    {
                        // Only promote keys that are missing from top-level. We cloned
                        // the header_formatting table above so we don't hold an immutable
                        // borrow on `value` while mutating it.
                        if let Some(tbl) = value.as_table_mut() {
                            for (k, v) in hf_table.iter() {
                                if tbl.get(k).is_none() {
                                    tbl.insert(k.clone(), v.clone());
                                }
                            }
                        }
                    }

                    // Support sectioned config layouts by promoting known
                    // top-level section tables into the root TOML table.
                    // This keeps backward compatibility with the existing
                    // flat Config struct while allowing cleaner config files.
                    let promotable_sections = [
                        "page",
                        "stamps",
                        "layout",
                        "header",
                        "footer",
                        "colors",
                        "flag_cover",
                        "data_sources",
                        "wikipedia",
                        "images",
                        "text_templates",
                        "runtime",
                    ];
                    for section in promotable_sections.iter() {
                        if let Some(sec_table) =
                            value.get(*section).and_then(|v| v.as_table()).cloned()
                            && let Some(tbl) = value.as_table_mut()
                        {
                            for (k, v) in sec_table.iter() {
                                // Sectioned keys should win over stale top-level values
                                // so explicit [stamps]/[layout]/... edits are honored.
                                tbl.insert(k.clone(), v.clone());
                            }
                        }
                    }

                    // Now serialize the possibly-modified `Value` back to TOML
                    // and deserialize into the strongly-typed `Config`.
                    match toml::to_string(&value) {
                        Ok(s) => match toml::from_str::<Config>(&s) {
                            Ok(mut cfg) => {
                                // Auto-fix missing fields by adding defaults
                                let defaults = Config::with_defaults();
                                let mut has_missing = false;

                                // Check and set missing fields
                                if cfg.reference_width_mm.is_none() {
                                    cfg.reference_width_mm = defaults.reference_width_mm;
                                    has_missing = true;
                                }
                                if cfg.reference_height_mm.is_none() {
                                    cfg.reference_height_mm = defaults.reference_height_mm;
                                    has_missing = true;
                                }
                                if cfg.target_stamp_height_mm.is_none() {
                                    cfg.target_stamp_height_mm = defaults.target_stamp_height_mm;
                                    has_missing = true;
                                }
                                if cfg.album_page_width_mm.is_none() {
                                    cfg.album_page_width_mm = defaults.album_page_width_mm;
                                    has_missing = true;
                                }
                                if cfg.album_page_height_mm.is_none() {
                                    cfg.album_page_height_mm = defaults.album_page_height_mm;
                                    has_missing = true;
                                }
                                if cfg.album_pages_title_font.is_none() {
                                    cfg.album_pages_title_font = defaults.album_pages_title_font;
                                    has_missing = true;
                                }
                                if cfg.album_pages_title_size.is_none() {
                                    cfg.album_pages_title_size = defaults.album_pages_title_size;
                                    has_missing = true;
                                }
                                if cfg.album_pages_header_position.is_none() {
                                    cfg.album_pages_header_position =
                                        defaults.album_pages_header_position;
                                    has_missing = true;
                                }
                                if cfg.page_top_margin_mm.is_none() {
                                    cfg.page_top_margin_mm = defaults.page_top_margin_mm;
                                    has_missing = true;
                                }
                                if cfg.page_bottom_margin_mm.is_none() {
                                    cfg.page_bottom_margin_mm = defaults.page_bottom_margin_mm;
                                    has_missing = true;
                                }
                                if cfg.page_left_margin_mm.is_none() {
                                    cfg.page_left_margin_mm = defaults.page_left_margin_mm;
                                    has_missing = true;
                                }
                                if cfg.page_right_margin_mm.is_none() {
                                    cfg.page_right_margin_mm = defaults.page_right_margin_mm;
                                    has_missing = true;
                                }
                                if cfg.page_border_outer.is_none() {
                                    cfg.page_border_outer = defaults.page_border_outer;
                                    has_missing = true;
                                }
                                if cfg.page_border_inner1.is_none() {
                                    cfg.page_border_inner1 = defaults.page_border_inner1;
                                    has_missing = true;
                                }
                                if cfg.page_border_inner2.is_none() {
                                    cfg.page_border_inner2 = defaults.page_border_inner2;
                                    has_missing = true;
                                }
                                if cfg.page_border_spacing.is_none() {
                                    cfg.page_border_spacing = defaults.page_border_spacing;
                                    has_missing = true;
                                }
                                if cfg.album_pages_spacing_h.is_none() {
                                    cfg.album_pages_spacing_h = defaults.album_pages_spacing_h;
                                    has_missing = true;
                                }
                                if cfg.album_pages_spacing_v.is_none() {
                                    cfg.album_pages_spacing_v = defaults.album_pages_spacing_v;
                                    has_missing = true;
                                }
                                if cfg.row_font_spacing.is_none() {
                                    cfg.row_font_spacing = defaults.row_font_spacing;
                                    has_missing = true;
                                }
                                if cfg.header_font_spacing.is_none() {
                                    cfg.header_font_spacing = defaults.header_font_spacing;
                                    has_missing = true;
                                }
                                if cfg.album_pages_footer_number_enabled.is_none() {
                                    cfg.album_pages_footer_number_enabled =
                                        defaults.album_pages_footer_number_enabled;
                                    has_missing = true;
                                }
                                if cfg.album_pages_footer_number_font.is_none() {
                                    cfg.album_pages_footer_number_font =
                                        defaults.album_pages_footer_number_font;
                                    has_missing = true;
                                }
                                if cfg.album_pages_footer_number_size.is_none() {
                                    cfg.album_pages_footer_number_size =
                                        defaults.album_pages_footer_number_size;
                                    has_missing = true;
                                }
                                if cfg.album_pages_footer_number_position.is_none() {
                                    cfg.album_pages_footer_number_position =
                                        defaults.album_pages_footer_number_position;
                                    has_missing = true;
                                }
                                if cfg.album_pages_footer_number_start.is_none() {
                                    cfg.album_pages_footer_number_start =
                                        defaults.album_pages_footer_number_start;
                                    has_missing = true;
                                }
                                if cfg.album_pages_footer_number_before.is_none() {
                                    cfg.album_pages_footer_number_before =
                                        defaults.album_pages_footer_number_before;
                                    has_missing = true;
                                }
                                if cfg.album_pages_footer_number_after.is_none() {
                                    cfg.album_pages_footer_number_after =
                                        defaults.album_pages_footer_number_after;
                                    has_missing = true;
                                }
                                if cfg.include_design.is_none() {
                                    cfg.include_design = defaults.include_design;
                                    has_missing = true;
                                }
                                if cfg.include_engraving.is_none() {
                                    cfg.include_engraving = defaults.include_engraving;
                                    has_missing = true;
                                }
                                if cfg.include_watermark.is_none() {
                                    cfg.include_watermark = defaults.include_watermark;
                                    has_missing = true;
                                }
                                if cfg.include_perforation.is_none() {
                                    cfg.include_perforation = defaults.include_perforation;
                                    has_missing = true;
                                }
                                if cfg.include_catalog_numbers.is_none() {
                                    cfg.include_catalog_numbers = defaults.include_catalog_numbers;
                                    has_missing = true;
                                }
                                if cfg.include_series.is_none() {
                                    cfg.include_series = defaults.include_series;
                                    has_missing = true;
                                }
                                if cfg.include_country.is_none() {
                                    cfg.include_country = defaults.include_country;
                                    has_missing = true;
                                }
                                if cfg.include_date.is_none() {
                                    cfg.include_date = defaults.include_date;
                                    has_missing = true;
                                }
                                if cfg.include_denomination.is_none() {
                                    cfg.include_denomination = defaults.include_denomination;
                                    has_missing = true;
                                }
                                if cfg.include_stamps_issued.is_none() {
                                    cfg.include_stamps_issued = defaults.include_stamps_issued;
                                    has_missing = true;
                                }
                                if cfg.include_description.is_none() {
                                    cfg.include_description = defaults.include_description;
                                    has_missing = true;
                                }
                                if cfg.include_color.is_none() {
                                    cfg.include_color = defaults.include_color;
                                    has_missing = true;
                                }
                                if cfg.include_mint_unused.is_none() {
                                    cfg.include_mint_unused = defaults.include_mint_unused;
                                    has_missing = true;
                                }
                                if cfg.include_used.is_none() {
                                    cfg.include_used = defaults.include_used;
                                    has_missing = true;
                                }
                                if cfg.max_rows_per_page.is_none() {
                                    cfg.max_rows_per_page = defaults.max_rows_per_page;
                                    has_missing = true;
                                }
                                if cfg.max_page_vspace_mm.is_none() {
                                    cfg.max_page_vspace_mm = defaults.max_page_vspace_mm;
                                    has_missing = true;
                                }
                                if cfg.row_start_es_enabled.is_none() {
                                    cfg.row_start_es_enabled = defaults.row_start_es_enabled;
                                    has_missing = true;
                                }
                                if cfg.row_start_es_font.is_none() {
                                    cfg.row_start_es_font = defaults.row_start_es_font;
                                    has_missing = true;
                                }
                                if cfg.row_start_es_size.is_none() {
                                    cfg.row_start_es_size = defaults.row_start_es_size;
                                    has_missing = true;
                                }
                                if cfg.row_start_es_spacing.is_none() {
                                    cfg.row_start_es_spacing = defaults.row_start_es_spacing;
                                    has_missing = true;
                                }
                                if cfg.row_start_es_vspace.is_none() {
                                    cfg.row_start_es_vspace = defaults.row_start_es_vspace;
                                    has_missing = true;
                                }
                                if cfg.print_flag_cover.is_none() {
                                    cfg.print_flag_cover = defaults.print_flag_cover;
                                    has_missing = true;
                                }
                                if cfg.include_wikipedia_content.is_none() {
                                    cfg.include_wikipedia_content =
                                        defaults.include_wikipedia_content;
                                    has_missing = true;
                                }
                                if cfg.wikipedia_ingest_enable.is_none() {
                                    cfg.wikipedia_ingest_enable = defaults.wikipedia_ingest_enable;
                                    has_missing = true;
                                }
                                if cfg.wikipedia_ingest_max_entries.is_none() {
                                    cfg.wikipedia_ingest_max_entries =
                                        defaults.wikipedia_ingest_max_entries;
                                    has_missing = true;
                                }
                                if cfg.wikipedia_ingest_series_prefix.is_none() {
                                    cfg.wikipedia_ingest_series_prefix =
                                        defaults.wikipedia_ingest_series_prefix;
                                    has_missing = true;
                                }
                                if cfg.album_stamp_img_aspect_ratio.is_none() {
                                    cfg.album_stamp_img_aspect_ratio =
                                        defaults.album_stamp_img_aspect_ratio;
                                    has_missing = true;
                                }
                                if cfg.color_album_border.is_none() {
                                    cfg.color_album_border = defaults.color_album_border;
                                    has_missing = true;
                                }
                                if cfg.color_album_footer.is_none() {
                                    cfg.color_album_footer = defaults.color_album_footer;
                                    has_missing = true;
                                }
                                if cfg.color_album_header.is_none() {
                                    cfg.color_album_header = defaults.color_album_header;
                                    has_missing = true;
                                }
                                if cfg.color_album_title.is_none() {
                                    cfg.color_album_title = defaults.color_album_title;
                                    has_missing = true;
                                }
                                if cfg.color_album_margin_txt.is_none() {
                                    cfg.color_album_margin_txt = defaults.color_album_margin_txt;
                                    has_missing = true;
                                }
                                if cfg.color_stamp_border.is_none() {
                                    cfg.color_stamp_border = defaults.color_stamp_border;
                                    has_missing = true;
                                }
                                if cfg.color_stamp_heading.is_none() {
                                    cfg.color_stamp_heading = defaults.color_stamp_heading;
                                    has_missing = true;
                                }
                                if cfg.color_stamp_text.is_none() {
                                    cfg.color_stamp_text = defaults.color_stamp_text;
                                    has_missing = true;
                                }
                                if cfg.color_stamp_background.is_none() {
                                    cfg.color_stamp_background = defaults.color_stamp_background;
                                    has_missing = true;
                                }
                                if cfg.flag_cover_img_w_mm.is_none() {
                                    cfg.flag_cover_img_w_mm = defaults.flag_cover_img_w_mm;
                                    has_missing = true;
                                }
                                if cfg.flag_cover_img_h_mm.is_none() {
                                    cfg.flag_cover_img_h_mm = defaults.flag_cover_img_h_mm;
                                    has_missing = true;
                                }
                                if cfg.flag_cover_page_vspace_top.is_none() {
                                    cfg.flag_cover_page_vspace_top =
                                        defaults.flag_cover_page_vspace_top;
                                    has_missing = true;
                                }
                                if cfg.flag_cover_image_vspace_after.is_none() {
                                    cfg.flag_cover_image_vspace_after =
                                        defaults.flag_cover_image_vspace_after;
                                    has_missing = true;
                                }
                                if cfg.flag_cover_image_title_font.is_none() {
                                    cfg.flag_cover_image_title_font =
                                        defaults.flag_cover_image_title_font;
                                    has_missing = true;
                                }
                                if cfg.flag_cover_image_title_size.is_none() {
                                    cfg.flag_cover_image_title_size =
                                        defaults.flag_cover_image_title_size;
                                    has_missing = true;
                                }
                                if cfg.flag_cover_image_title_scale.is_none() {
                                    cfg.flag_cover_image_title_scale =
                                        defaults.flag_cover_image_title_scale;
                                    has_missing = true;
                                }
                                if cfg.flag_cover_text_only_vspace_top.is_none() {
                                    cfg.flag_cover_text_only_vspace_top =
                                        defaults.flag_cover_text_only_vspace_top;
                                    has_missing = true;
                                }
                                if cfg.flag_cover_text_only_title_font.is_none() {
                                    cfg.flag_cover_text_only_title_font =
                                        defaults.flag_cover_text_only_title_font;
                                    has_missing = true;
                                }
                                if cfg.flag_cover_text_only_title_size.is_none() {
                                    cfg.flag_cover_text_only_title_size =
                                        defaults.flag_cover_text_only_title_size;
                                    has_missing = true;
                                }
                                if cfg.flag_cover_text_only_title_scale.is_none() {
                                    cfg.flag_cover_text_only_title_scale =
                                        defaults.flag_cover_text_only_title_scale;
                                    has_missing = true;
                                }
                                if cfg.flag_cover_text_only_vspace_after.is_none() {
                                    cfg.flag_cover_text_only_vspace_after =
                                        defaults.flag_cover_text_only_vspace_after;
                                    has_missing = true;
                                }
                                if cfg.series_order.is_none() {
                                    cfg.series_order = defaults.series_order;
                                    has_missing = true;
                                }
                                if cfg.page_text_format.is_none() {
                                    cfg.page_text_format = defaults.page_text_format;
                                    has_missing = true;
                                }
                                if cfg.page_text_centre_format.is_none() {
                                    cfg.page_text_centre_format = defaults.page_text_centre_format;
                                    has_missing = true;
                                }
                                if cfg.page_text_right_format.is_none() {
                                    cfg.page_text_right_format = defaults.page_text_right_format;
                                    has_missing = true;
                                }
                                if cfg.page_text_font.is_none() {
                                    cfg.page_text_font = defaults.page_text_font;
                                    has_missing = true;
                                }
                                if cfg.page_text_size.is_none() {
                                    cfg.page_text_size = defaults.page_text_size;
                                    has_missing = true;
                                }
                                if cfg.page_text_vspace.is_none() {
                                    cfg.page_text_vspace = defaults.page_text_vspace;
                                    has_missing = true;
                                }
                                if cfg.page_text_centre_font.is_none() {
                                    cfg.page_text_centre_font = defaults.page_text_centre_font;
                                    has_missing = true;
                                }
                                if cfg.page_text_centre_size.is_none() {
                                    cfg.page_text_centre_size = defaults.page_text_centre_size;
                                    has_missing = true;
                                }
                                if cfg.page_text_centre_vspace.is_none() {
                                    cfg.page_text_centre_vspace = defaults.page_text_centre_vspace;
                                    has_missing = true;
                                }
                                // Keep series-specific centered text overrides optional.
                                if cfg.page_text_right_font.is_none() {
                                    cfg.page_text_right_font = defaults.page_text_right_font;
                                    has_missing = true;
                                }
                                if cfg.page_text_right_size.is_none() {
                                    cfg.page_text_right_size = defaults.page_text_right_size;
                                    has_missing = true;
                                }
                                if cfg.page_text_right_vspace.is_none() {
                                    cfg.page_text_right_vspace = defaults.page_text_right_vspace;
                                    has_missing = true;
                                }
                                if cfg.stamp_heading_font.is_none() {
                                    cfg.stamp_heading_font = defaults.stamp_heading_font;
                                    has_missing = true;
                                }
                                if cfg.stamp_heading_size.is_none() {
                                    cfg.stamp_heading_size = defaults.stamp_heading_size;
                                    has_missing = true;
                                }
                                if cfg.stamp_heading_label.is_none() {
                                    cfg.stamp_heading_label = defaults.stamp_heading_label;
                                    has_missing = true;
                                }
                                if cfg.stamp_heading_padding.is_none() {
                                    cfg.stamp_heading_padding = defaults.stamp_heading_padding;
                                    has_missing = true;
                                }
                                if cfg.page_vertical_alignment.is_none() {
                                    cfg.page_vertical_alignment = defaults.page_vertical_alignment;
                                    has_missing = true;
                                }
                                if cfg.page_vertical_equal_spacing.is_none() {
                                    cfg.page_vertical_equal_spacing =
                                        defaults.page_vertical_equal_spacing;
                                    has_missing = true;
                                }
                                if cfg.keep_series_together_widen_captions.is_none() {
                                    cfg.keep_series_together_widen_captions =
                                        defaults.keep_series_together_widen_captions;
                                    has_missing = true;
                                }
                                if cfg.stamp_sort_order.is_none() {
                                    cfg.stamp_sort_order = defaults.stamp_sort_order;
                                    has_missing = true;
                                }
                                if cfg.stamp_caption_max_width_mm.is_none() {
                                    cfg.stamp_caption_max_width_mm =
                                        defaults.stamp_caption_max_width_mm;
                                    has_missing = true;
                                }
                                if cfg.default_catalog_code.is_none() {
                                    cfg.default_catalog_code = defaults.default_catalog_code;
                                    has_missing = true;
                                }
                                if cfg.force_dpi.is_none() {
                                    cfg.force_dpi = defaults.force_dpi;
                                    has_missing = true;
                                }
                                if cfg.sizing_mode.is_none() {
                                    cfg.sizing_mode = defaults.sizing_mode;
                                    has_missing = true;
                                }
                                if cfg.show_progress_indicator.is_none() {
                                    cfg.show_progress_indicator = defaults.show_progress_indicator;
                                    has_missing = true;
                                }
                                if cfg.colnect_inbox_path.is_none() {
                                    cfg.colnect_inbox_path = defaults.colnect_inbox_path;
                                    has_missing = true;
                                }
                                if cfg.pdf_renderer.is_none() {
                                    cfg.pdf_renderer = defaults.pdf_renderer;
                                    has_missing = true;
                                }
                                if cfg.albumeasy_cli_path.is_none() {
                                    cfg.albumeasy_cli_path = defaults.albumeasy_cli_path;
                                    has_missing = true;
                                }
                                if cfg.bootstrap_albums_root_path.is_none() {
                                    cfg.bootstrap_albums_root_path =
                                        defaults.bootstrap_albums_root_path;
                                    has_missing = true;
                                }
                                if cfg.albumeasy_auto_generate_pdf.is_none() {
                                    cfg.albumeasy_auto_generate_pdf =
                                        defaults.albumeasy_auto_generate_pdf;
                                    has_missing = true;
                                }
                                if cfg.albumeasy_pdf_timeout_secs.is_none() {
                                    cfg.albumeasy_pdf_timeout_secs =
                                        defaults.albumeasy_pdf_timeout_secs;
                                    has_missing = true;
                                }
                                if cfg.pdf_dx_logging.is_none() {
                                    cfg.pdf_dx_logging = defaults.pdf_dx_logging;
                                    has_missing = true;
                                }
                                if cfg.wikipedia_cache_db_path.is_none() {
                                    cfg.wikipedia_cache_db_path = defaults.wikipedia_cache_db_path;
                                    has_missing = true;
                                }
                                if cfg.content_wiki_font.is_none() {
                                    cfg.content_wiki_font = defaults.content_wiki_font;
                                    has_missing = true;
                                }
                                if cfg.content_wiki_font_size.is_none() {
                                    cfg.content_wiki_font_size = defaults.content_wiki_font_size;
                                    has_missing = true;
                                }
                                if cfg.content_wiki_max_lines_per_page.is_none() {
                                    cfg.content_wiki_max_lines_per_page =
                                        defaults.content_wiki_max_lines_per_page;
                                    has_missing = true;
                                }
                                if cfg.content_wiki_estimated_chars_per_line.is_none() {
                                    cfg.content_wiki_estimated_chars_per_line =
                                        defaults.content_wiki_estimated_chars_per_line;
                                    has_missing = true;
                                }
                                if cfg.wikipedia_paragraph_font.is_none() {
                                    cfg.wikipedia_paragraph_font =
                                        defaults.wikipedia_paragraph_font;
                                    has_missing = true;
                                }
                                if cfg.wikipedia_paragraph_font_size.is_none() {
                                    cfg.wikipedia_paragraph_font_size =
                                        defaults.wikipedia_paragraph_font_size;
                                    has_missing = true;
                                }
                                if cfg.wikipedia_paragraph_alignment.is_none() {
                                    cfg.wikipedia_paragraph_alignment =
                                        defaults.wikipedia_paragraph_alignment;
                                    has_missing = true;
                                }
                                if cfg.wikipedia_paragraph_padding.is_none() {
                                    cfg.wikipedia_paragraph_padding =
                                        defaults.wikipedia_paragraph_padding;
                                    has_missing = true;
                                }
                                if cfg.wikipedia_paragraph_vspace.is_none() {
                                    cfg.wikipedia_paragraph_vspace =
                                        defaults.wikipedia_paragraph_vspace;
                                    has_missing = true;
                                }
                                if cfg.wikipedia_paragraph_right_padding.is_none() {
                                    cfg.wikipedia_paragraph_right_padding =
                                        defaults.wikipedia_paragraph_right_padding;
                                    has_missing = true;
                                }
                                if cfg.wikipedia_section_title_font.is_none() {
                                    cfg.wikipedia_section_title_font =
                                        defaults.wikipedia_section_title_font;
                                    has_missing = true;
                                }
                                if cfg.wikipedia_section_title_font_size.is_none() {
                                    cfg.wikipedia_section_title_font_size =
                                        defaults.wikipedia_section_title_font_size;
                                    has_missing = true;
                                }
                                if cfg.wikipedia_section_title_spacing.is_none() {
                                    cfg.wikipedia_section_title_spacing =
                                        defaults.wikipedia_section_title_spacing;
                                    has_missing = true;
                                }
                                if cfg.wikipedia_use_math_spacing.is_none() {
                                    cfg.wikipedia_use_math_spacing =
                                        defaults.wikipedia_use_math_spacing;
                                    has_missing = true;
                                }

                                if has_missing {
                                    // Do NOT modify the user's existing config file automatically.
                                    // Previously the code would write missing default fields back
                                    // into the file which could overwrite comments or user edits.
                                    // Instead, log an informational message so the user can
                                    // choose to update the file manually or run a dedicated
                                    // initialization/upgrade command if desired.
                                    log::info!(
                                        "Config file {} is missing some fields. Defaults will be used at runtime but the file will not be modified.",
                                        candidate.display()
                                    );
                                    log::debug!(
                                        "Missing fields were detected and would have been added automatically in older versions. To write defaults back into the file, run the configuration initializer or edit the file manually."
                                    );
                                }

                                // If the file places the include_* toggles inside the
                                // `[header_formatting]` table (common), ensure those
                                // values are propagated into the top-level `Config` fields
                                // when the top-level ones are not present.
                                if let Some(hf) = cfg.header_formatting.clone() {
                                    cfg.include_design = cfg.include_design.or(hf.include_design);
                                    cfg.include_engraving =
                                        cfg.include_engraving.or(hf.include_engraving);
                                    cfg.include_watermark =
                                        cfg.include_watermark.or(hf.include_watermark);
                                    cfg.include_perforation =
                                        cfg.include_perforation.or(hf.include_perforation);
                                    cfg.include_catalog_numbers =
                                        cfg.include_catalog_numbers.or(hf.include_catalog_numbers);
                                    cfg.include_series = cfg.include_series.or(hf.include_series);
                                    cfg.include_country =
                                        cfg.include_country.or(hf.include_country);
                                    cfg.include_date = cfg.include_date.or(hf.include_date);
                                    cfg.print_flag_cover =
                                        cfg.print_flag_cover.or(hf.print_flag_cover);
                                    // header_formatting currently does not include the detailed
                                    // diagnostics toggle; leave it as-is when present at top-level.
                                }

                                info!("Loaded config from {}", candidate.display());
                                // Avoid dumping the entire `Config` struct into the logs
                                // (it can be large). Emit a small summary instead.
                                // Compute a stable 'include_wikipedia' summary from the
                                // possibly-optional fields to avoid referencing a
                                // non-existent field directly.
                                let cfg_include_wikipedia = cfg
                                    .include_wikipedia_content
                                    .unwrap_or(cfg.fetch_wikipedia.unwrap_or(false));
                                debug!(
                                    "Parsed Config (summary): page_size={:?}x{:?} include_wikipedia={:?}",
                                    cfg.album_page_width_mm,
                                    cfg.album_page_height_mm,
                                    cfg_include_wikipedia
                                );

                                // Debug log a few targeted color configuration values to help troubleshoot
                                debug!(
                                    "Color config values: album_border={:?} stamp_background={:?}",
                                    cfg.color_album_border, cfg.color_stamp_background
                                );

                                return cfg;
                            }
                            Err(e) => {
                                eprintln!(
                                    "ERROR: Failed to deserialize config from '{}': {}",
                                    candidate.display(),
                                    e
                                );
                                eprintln!(
                                    "This usually means there are unknown or invalid configuration keys."
                                );
                                eprintln!(
                                    "Please check that all setting names are correct and values are in the right format."
                                );
                                break;
                            }
                        },
                        Err(e) => {
                            eprintln!(
                                "ERROR: Failed to process config file '{}': {}",
                                candidate.display(),
                                e
                            );
                            eprintln!(
                                "This is an internal error while processing the configuration."
                            );
                            break;
                        }
                    }
                }
                Err(e) => {
                    eprintln!(
                        "ERROR: Config file '{}' has invalid TOML structure: {}",
                        candidate.display(),
                        e
                    );
                    eprintln!("File content preview (first 5 lines):");
                    for line in content.lines().take(5) {
                        eprintln!("  {}", line);
                    }
                    continue;
                }
            }
        } else {
            debug!("Could not read file: {}", candidate.display());
        }
    }

    // Log all the paths that were tried to help with debugging
    debug!("Config file '{}' not found. Searched paths:", path);
    for p in try_paths.iter() {
        debug!("  - {}", p.display());
    }

    // If no config file was found, create one with the canonical template
    // Preference order when creating a base `config.toml`:
    // 1. If a `config_template.toml` exists in the current working dir, copy it verbatim
    //    (preserves comments and human-friendly documentation).
    // 2. Otherwise fall back to serializing `Config::with_defaults()` (machine-friendly).
    //
    // IMPORTANT MAINTAINER NOTE / COPILOT: When you add/remove configuration
    // keys you MUST keep these three things in sync:
    //  - the `Config` struct and its `with_defaults()` implementation,
    //  - the `config_template.toml` human-readable template, and
    //  - this default-creation logic (so created files contain the template where possible).
    //
    // This comment serves as the canonical reminder for automated assistants and
    // maintainers to update all three places whenever configuration changes.
    if let Err(e) = ensure_config_and_template_files(
        path,
        "config_template.toml",
        "StampAlbumGenerator2HelpManual.pdf",
    ) {
        log::warn!(
            "Failed to ensure config/template files for '{}': {}",
            path,
            e
        );
    }

    log::info!("config.toml not found in parent dirs or failed to parse, using default values");
    Config::default()
}

pub fn with_album_config_override<R>(album_dir: &Path, f: impl FnOnce() -> R) -> R {
    SCOPED_ALBUM_CONFIG_DIR.with(|slot| {
        let previous = slot.replace(Some(album_dir.to_path_buf()));
        let result = f();
        slot.replace(previous);
        result
    })
}

/// Async sibling of [`with_album_config_override`]. Unlike the sync version, this
/// actually awaits the future produced by `f` while the thread-local override is
/// set, so the override stays in effect for the whole async operation instead of
/// being reset before the future's body actually runs.
pub async fn with_album_config_override_async<R, Fut>(
    album_dir: &Path,
    f: impl FnOnce() -> Fut,
) -> R
where
    Fut: std::future::Future<Output = R>,
{
    let previous = SCOPED_ALBUM_CONFIG_DIR.with(|slot| slot.replace(Some(album_dir.to_path_buf())));
    let result = f().await;
    SCOPED_ALBUM_CONFIG_DIR.with(|slot| slot.replace(previous));
    result
}

pub fn with_sort_order_override<R>(sort_order: Option<String>, f: impl FnOnce() -> R) -> R {
    let previous = SCOPED_STAMP_SORT_ORDER.with(|slot| slot.replace(sort_order));
    let result = f();
    SCOPED_STAMP_SORT_ORDER.with(|slot| slot.replace(previous));
    result
}

pub async fn with_sort_order_override_async<R, Fut>(
    sort_order: Option<String>,
    f: impl FnOnce() -> Fut,
) -> R
where
    Fut: std::future::Future<Output = R>,
{
    let previous = SCOPED_STAMP_SORT_ORDER.with(|slot| slot.replace(sort_order));
    let result = f().await;
    SCOPED_STAMP_SORT_ORDER.with(|slot| slot.replace(previous));
    result
}

pub fn load_effective_config(path: &str) -> Config {
    let album_dir = SCOPED_ALBUM_CONFIG_DIR.with(|slot| slot.borrow().clone());
    let mut config = match album_dir {
        Some(album_dir) => load_config_with_override(path, &album_dir),
        None => load_config(path),
    };
    if let Some(sort_order) = SCOPED_STAMP_SORT_ORDER.with(|slot| slot.borrow().clone()) {
        config.stamp_sort_order = Some(sort_order);
    }
    config
}

/// Recursively merge two `toml::Value` trees.  When both sides are tables the
/// overlay's keys win (scalars/arrays are replaced; inner tables are merged
/// recurively).  For any non-table type the overlay always wins.
pub(super) fn deep_merge_toml_values(base: toml::Value, overlay: toml::Value) -> toml::Value {
    match (base, overlay) {
        (toml::Value::Table(mut base_table), toml::Value::Table(overlay_table)) => {
            for (key, overlay_val) in overlay_table {
                if let Some(base_val) = base_table.get(&key).cloned() {
                    base_table.insert(key, deep_merge_toml_values(base_val, overlay_val));
                } else {
                    base_table.insert(key, overlay_val);
                }
            }
            toml::Value::Table(base_table)
        }
        // For non-table types the overlay wins unconditionally.
        (_, overlay) => overlay,
    }
}

/// Load the global `config.toml` and, if a `config.toml` also exists inside
/// `album_dir`, deep-merge it on top so that per-album settings override the
/// global defaults.
///
/// The album-local file does **not** need to be a complete config.  Any key
/// present in the album file overrides the corresponding global value; missing
/// keys simply keep their global value.  The file supports the same section
/// groupings as the global config (`[stamps]`, `[runtime]`, `[colnect]`, …).
///
/// Examples – create `Albums/Great-Britain/config.toml` containing only:
/// ```toml
/// default_catalog_code = "sg"
/// stamp_heading_label = "Stanley Gibbons"
/// ```
/// and run generation for Great Britain.  All other settings still come from
/// the global `config.toml`.
pub fn load_config_with_override(global_path: &str, album_dir: &std::path::Path) -> Config {
    // Always load the global config first (handles search-up-path, defaults, etc.)
    let base = load_config(global_path);

    // Look for an album-local override file.
    let override_path = album_dir.join("config.toml");
    if !override_path.exists() {
        return base;
    }

    let override_content = match fs::read_to_string(&override_path) {
        Ok(c) => c,
        Err(e) => {
            eprintln!(
                "WARNING: Cannot read album config override '{}': {}. Using global config.",
                override_path.display(),
                e
            );
            return base;
        }
    };

    let mut override_val: toml::Value = match toml::from_str(&override_content) {
        Ok(v) => v,
        Err(e) => {
            eprintln!(
                "WARNING: Album config override '{}' has invalid TOML: {}. Using global config.",
                override_path.display(),
                e
            );
            return base;
        }
    };

    // Apply the same section-promotion logic as load_config so the album
    // override can use convenience groupings like [stamps] or [runtime].
    let promotable_sections = [
        "page",
        "stamps",
        "layout",
        "header",
        "footer",
        "colors",
        "flag_cover",
        "data_sources",
        "wikipedia",
        "images",
        "text_templates",
        "runtime",
    ];
    if let Some(hf_table) = override_val
        .get("header_formatting")
        .and_then(|v| v.as_table())
        .cloned()
        && let Some(tbl) = override_val.as_table_mut()
    {
        for (k, v) in hf_table.iter() {
            if tbl.get(k).is_none() {
                tbl.insert(k.clone(), v.clone());
            }
        }
    }
    for section in promotable_sections.iter() {
        if let Some(sec_table) = override_val
            .get(*section)
            .and_then(|v| v.as_table())
            .cloned()
            && let Some(tbl) = override_val.as_table_mut()
        {
            for (k, v) in sec_table.iter() {
                // In album overrides, sectioned keys should override root keys
                // to avoid old preserved values masking current UI edits.
                tbl.insert(k.clone(), v.clone());
            }
        }
    }

    // Serialize the (already-defaulted) base Config to toml::Value so we can
    // deep-merge the override on top of it.
    let base_str = match toml::to_string(&base) {
        Ok(s) => s,
        Err(e) => {
            log::warn!(
                "Failed to serialize base config for album override merge: {}. Using global config.",
                e
            );
            return base;
        }
    };
    let mut base_val: toml::Value = match toml::from_str(&base_str) {
        Ok(v) => v,
        Err(e) => {
            log::warn!(
                "Failed to re-parse base config as toml::Value for merge: {}. Using global config.",
                e
            );
            return base;
        }
    };

    // Overlay: album keys win over global keys.
    base_val = deep_merge_toml_values(base_val, override_val);

    // Deserialize the merged value into a final Config.
    match toml::to_string(&base_val)
        .map_err(|e| e.to_string())
        .and_then(|s| toml::from_str::<Config>(&s).map_err(|e| e.to_string()))
    {
        Ok(merged) => {
            info!(
                "Applied album config override from '{}'",
                override_path.display()
            );
            merged
        }
        Err(e) => {
            eprintln!(
                "WARNING: Failed to apply album config override '{}': {}. Using global config.",
                override_path.display(),
                e
            );
            base
        }
    }
}
