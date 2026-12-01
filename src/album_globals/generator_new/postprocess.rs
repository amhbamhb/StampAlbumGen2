use std::path::Path;

const CENTERING_MARKER: &str = "# PAGE_CENTERING";

/// Center stamp pages using the same measured heights used for pagination.
/// Explicit header and row spacing is preserved; only previously inserted
/// centering space is replaced.
pub fn center_tmp_pages(
    tmp_path: &Path,
    config: &crate::config::Config,
    usable_height: f64,
) -> std::io::Result<()> {
    let max_vspace = config.max_page_vspace_mm.unwrap_or(60.0).max(0.0) as f64;
    let content = std::fs::read_to_string(tmp_path)?;
    let mut output = Vec::new();
    let mut page = Vec::new();
    for line in content.lines() {
        if line.starts_with("### Page ") && !page.is_empty() {
            center_page(&page, config, usable_height, max_vspace, &mut output);
            page.clear();
        }
        page.push(line);
    }
    center_page(&page, config, usable_height, max_vspace, &mut output);
    std::fs::write(tmp_path, output.join("\n") + "\n")
}

fn center_page(
    page: &[&str],
    config: &crate::config::Config,
    usable_height: f64,
    max_vspace: f64,
    output: &mut Vec<String>,
) {
    let mut cleaned = Vec::new();
    let mut skip_centering_space = false;
    for line in page {
        if line.trim() == CENTERING_MARKER {
            skip_centering_space = true;
            continue;
        }
        if skip_centering_space {
            skip_centering_space = false;
            if line.trim().starts_with("PAGE_VSPACE") {
                continue;
            }
        }
        cleaned.push(*line);
    }
    let rows = cleaned
        .iter()
        .filter(|line| line.starts_with("# ROW_HEIGHT "))
        .count();
    let is_cover = cleaned
        .iter()
        .any(|line| line.starts_with("###") && line.contains("Flag"));
    let used = compute_page_used_height(&cleaned, config);
    let extra = (usable_height - used).max(0.0);

    let alignment = config
        .page_vertical_alignment
        .as_deref()
        .unwrap_or("center")
        .to_lowercase();
    let equal_spacing = config.page_vertical_equal_spacing.unwrap_or(true);

    let (top_gap, row_gap) = if is_cover || rows == 0 || extra <= 0.0 {
        (0.0, 0.0)
    } else {
        match alignment.as_str() {
            "none" => (0.0, 0.0),
            "top" => {
                if equal_spacing && rows > 1 {
                    let r_gap = ((extra / (rows as f64)).min(max_vspace) * 10.0).floor() / 10.0;
                    (0.0, r_gap)
                } else {
                    (0.0, 0.0)
                }
            }
            "bottom" => {
                let t_gap = (extra.min(max_vspace) * 10.0).floor() / 10.0;
                (t_gap, 0.0)
            }
            _ => {
                if equal_spacing {
                    let slot_gap =
                        ((extra / ((rows + 1) as f64)).min(max_vspace) * 10.0).floor() / 10.0;
                    (slot_gap, slot_gap)
                } else {
                    let t_gap = ((extra / 2.0).min(max_vspace) * 10.0).floor() / 10.0;
                    (t_gap, 0.0)
                }
            }
        }
    };

    let page_series = if is_cover {
        Vec::new()
    } else {
        extract_series_names_from_page_lines(&cleaned)
    };
    let mut current_row_index = 0;
    for line in cleaned {
        if line.starts_with("# ROW_HEIGHT ") {
            if current_row_index > 0 && row_gap > 0.0 && !is_cover {
                output.push(CENTERING_MARKER.to_string());
                output.push(super::layout::format_page_vspace_mm(row_gap));
            }
            current_row_index += 1;
        }
        if !is_cover
            && !page_series.is_empty()
            && let Some(enriched) = format_page_banner_with_series(line, &page_series)
        {
            output.push(enriched);
        } else {
            output.push(line.to_string());
        }
        if line.trim() == "PAGE_START" && rows > 0 && !is_cover && top_gap > 0.0 {
            output.push(CENTERING_MARKER.to_string());
            output.push(super::layout::format_page_vspace_mm(top_gap));
        }
    }
}

/// Extract ordered, deduplicated series names that appear on a generated page.
pub(crate) fn extract_series_names_from_page_lines(lines: &[&str]) -> Vec<String> {
    fn extract_attr(line: &str, key: &str) -> Option<String> {
        let needle = format!("{key}=\"");
        let start = line.find(&needle)? + needle.len();
        let rest = &line[start..];
        let end = rest.find('"')?;
        let val = rest[..end].trim();
        if val.is_empty() {
            None
        } else {
            Some(val.to_string())
        }
    }

    fn push_unique(out: &mut Vec<String>, seen: &mut Vec<String>, name: String) {
        let cleaned = name.trim();
        if cleaned.is_empty() {
            return;
        }
        let key = cleaned.to_ascii_lowercase();
        if !seen.contains(&key) {
            seen.push(key);
            out.push(cleaned.to_string());
        }
    }

    let mut out: Vec<String> = Vec::new();
    let mut seen: Vec<String> = Vec::new();

    // Prefer # HEADING_DIAG lines because they are emitted directly alongside
    // the stamps placed on this exact page.
    for line in lines {
        let t = line.trim();
        if t.starts_with("# HEADING_DIAG ")
            && let Some(series) = extract_attr(t, "series")
        {
            push_unique(&mut out, &mut seen, series);
        }
    }
    if !out.is_empty() {
        return out;
    }

    // Fallback to # PAGE_FIT entries that actually fit on this page.
    for line in lines {
        let t = line.trim();
        if t.starts_with("# PAGE_FIT ")
            && t.contains("will_fit=\"true\"")
            && let Some(series) = extract_attr(t, "series")
        {
            push_unique(&mut out, &mut seen, series);
        }
    }
    out
}

/// Rewrite a `### Page <N> ... ###` banner line to include the page's series name(s).
pub(crate) fn format_page_banner_with_series(line: &str, series: &[String]) -> Option<String> {
    let trimmed = line.trim();
    let rest = trimmed.strip_prefix("### Page ")?;
    if !trimmed.ends_with(" ###") {
        return None;
    }
    let digits_end = rest
        .find(|c: char| !c.is_ascii_digit())
        .unwrap_or(rest.len());
    let page_num = &rest[..digits_end];
    if page_num.is_empty() || series.is_empty() {
        return None;
    }
    Some(format!("### Page {page_num} - {} ###", series.join(" / ")))
}

/// Sum measured header/row content and explicit page spacing.
/// The generator's row measurements already include heading text, row-start
/// spacing, image adjustments, and the configured packing safety allowance.
pub fn compute_page_used_height(page: &[&str], _config: &crate::config::Config) -> f64 {
    page.iter()
        .filter_map(|line| {
            let line = line.trim();
            if let Some(value) = line
                .strip_prefix("# ROW_HEIGHT mm=")
                .or_else(|| line.strip_prefix("# HEADER_HEIGHT mm="))
            {
                return value.parse::<f64>().ok();
            }
            line.strip_prefix("PAGE_VSPACE (")
                .and_then(|value| value.strip_suffix(')'))
                .and_then(|value| value.parse::<f64>().ok())
        })
        .sum::<f64>()
        .max(0.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn centering_preserves_explicit_spacing_and_is_idempotent() {
        let dir = tempfile::tempdir().expect("temporary output directory");
        let path = dir.path().join("album.txt");
        let original = "### Page 1 - Stamps ###\nPAGE_START\nROW_START_ES (HN 6 0.1 6)\n\
            PAGE_VSPACE (1)\n# HEADER_HEIGHT mm=12.0\nPAGE_TEXT_CENTRE (HN 8 \"Series\" 1)\n\
            PAGE_VSPACE (2)\n# ROW_HEIGHT mm=95.0\nROW_START_ES (HN 6 0.1 6)\n\
            STAMP_ADD (24 28 \"test\" \"\" \"\" \"\")\nPAGE_VSPACE (4)\n\
            # ROW_HEIGHT mm=90.0\nROW_START_ES (HN 6 0.1 6)\n";
        std::fs::write(&path, original).expect("write output");
        let mut config = crate::config::Config::with_defaults();
        config.page_vertical_equal_spacing = Some(false);
        assert_eq!(
            compute_page_used_height(&original.lines().collect::<Vec<_>>(), &config),
            204.0
        );
        center_tmp_pages(&path, &config, 220.0).expect("center pages");
        let once = std::fs::read_to_string(&path).expect("read centered output");
        assert!(once.contains("# PAGE_CENTERING\nPAGE_VSPACE (8)"));
        for spacing in ["PAGE_VSPACE (1)", "PAGE_VSPACE (2)", "PAGE_VSPACE (4)"] {
            assert!(once.contains(spacing));
        }
        center_tmp_pages(&path, &config, 220.0).expect("repeat centering");
        assert_eq!(std::fs::read_to_string(&path).expect("read output"), once);
    }

    #[test]
    fn equal_spacing_distributes_between_top_rows_and_bottom() {
        let dir = tempfile::tempdir().expect("temporary output directory");
        let path = dir.path().join("album.txt");
        let original = "### Page 1 - Stamps ###\nPAGE_START\n# ROW_HEIGHT mm=95.0\n\
            ROW_START_ES (HN 6 0.1 6)\nSTAMP_ADD (24 28 \"test\" \"\" \"\" \"\")\n\
            # ROW_HEIGHT mm=90.0\nROW_START_ES (HN 6 0.1 6)\n";
        std::fs::write(&path, original).expect("write output");
        let mut config = crate::config::Config::with_defaults();
        config.page_vertical_alignment = Some("center".to_string());
        config.page_vertical_equal_spacing = Some(true);
        // used = 185, usable = 200, extra = 15, rows = 2 => slots = 3 => gap = 5.0
        center_tmp_pages(&path, &config, 200.0).expect("center pages");
        let content = std::fs::read_to_string(&path).expect("read content");
        let vspace_count = content.matches("PAGE_VSPACE (5)").count();
        assert_eq!(vspace_count, 2); // 1 at PAGE_START, 1 before row 2
    }

    #[test]
    fn full_pages_covers_and_disabled_centering_get_no_extra_space() {
        let config = crate::config::Config::with_defaults();
        let mut output = Vec::new();
        let full_page = [
            "### Page 1 - Stamps ###",
            "PAGE_START",
            "# ROW_HEIGHT mm=250",
        ];
        center_page(&full_page, &config, 240.0, 10.0, &mut output);
        assert!(!output.iter().any(|line| line == CENTERING_MARKER));
        output.clear();
        center_page(&full_page, &config, 300.0, 0.0, &mut output);
        assert!(!output.iter().any(|line| line == CENTERING_MARKER));
        output.clear();
        let cover = ["### Spain Flag ###", "PAGE_START", "PAGE_VSPACE (20)"];
        center_page(&cover, &config, 240.0, 10.0, &mut output);
        assert_eq!(output, cover);
    }

    #[test]
    fn page_banners_include_ordered_series_names_and_stay_idempotent() {
        let dir = tempfile::tempdir().expect("temporary output directory");
        let path = dir.path().join("series_pages.txt");
        let original = concat!(
            "### Page 1 ###\n",
            "### Great Britain Flag ###\n",
            "PAGE_START\n",
            "PAGE_VSPACE (20)\n",
            "### Page 2 - Stamps ###\n",
            "PAGE_START\n",
            "# ROW_HEIGHT mm=95.0\n",
            "# HEADING_DIAG sg=\"1\" catalog_code=\"sg\" label=\"Stanley Gibbons\" series=\"Queen Victoria - Line Engraved\"\n",
            "# HEADING_DIAG sg=\"2\" catalog_code=\"sg\" label=\"Stanley Gibbons\" series=\"Queen Victoria - Line Engraved\"\n",
            "# HEADING_DIAG sg=\"3\" catalog_code=\"sg\" label=\"Stanley Gibbons\" series=\"Queen Victoria - Surface Printed\"\n",
            "STAMP_ADD (24 28 \"1d\" \"\" \"\" \"\")\n",
        );
        std::fs::write(&path, original).expect("write output");
        let config = crate::config::Config::with_defaults();
        center_tmp_pages(&path, &config, 220.0).expect("center pages");
        let once = std::fs::read_to_string(&path).expect("read centered output");
        assert!(once.contains("### Page 1 ###\n### Great Britain Flag ###"));
        assert!(once.contains(
            "### Page 2 - Queen Victoria - Line Engraved / Queen Victoria - Surface Printed ###"
        ));
        center_tmp_pages(&path, &config, 220.0).expect("repeat centering");
        assert_eq!(std::fs::read_to_string(&path).expect("read output"), once);
    }
}
