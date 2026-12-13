//! Standalone, bounded AlbumEasy compatibility input for the native renderer.

use super::{
    Result,
    album::{
        Argument, integer, number, parse_command, restore_stamp_settings, save_stamp_settings,
        strip_comment,
    },
    colour::NamedColour,
    commands::{
        colour::colour_album_border::AlbumBorderColour,
        page::{
            album_pages_border::PageBorder,
            album_pages_footer::AlbumPagesFooter,
            album_pages_footer_number::AlbumPagesFooterNumber,
            album_pages_footer_pad::FooterPadding,
            album_pages_header::{AlbumPagesHeader, HeaderPosition},
            album_pages_header_number::AlbumPagesHeaderNumber,
            album_pages_header_pad::HeaderPadding,
            album_pages_margin_txt::{
                AlbumPagesMarginText, MarginAlignment, MarginDirection, MarginPosition,
            },
            album_pages_margins::Margins,
            album_pages_marginse::EvenMargins,
            album_pages_size::PageSize,
            album_pages_spacing::Spacing,
            album_pages_title::AlbumPagesTitle,
        },
    },
    document::{Bounds, PageSettings},
    renderer::{ImportedPdfPage, write_imported_album_pdf},
    stamp_heading::{self, HeadingMode, HeadingRowItem, StampHeading, VerticalAlignment},
    stamp_image::{
        ImageAspectRatio, ImagePaddingUnit, StampImageLabels, StampImageOptions,
        StampImageSettings, StampSideLabelSettings, StampTextSettings,
    },
    stamp_inner_border::{BorderStyleState, InnerBorderStyle, StampInnerBorder},
    stamp_rows::RowAlignment,
    stamp_style::{
        NATIVE_STAMP_PHYSICAL_DIMS_MARKER, NATIVE_STAMP_STYLE_MARKER, StampNativeStyle,
        parse_physical_dims_marker,
    },
    stamp_text::{
        FooterTextAlignment, FooterTextSide, PositionedStampText, StampTextPolicy,
        position_footer_caption,
    },
    text::{MeasuredText, PositionedTextLine},
    units::mm_to_points,
};
use std::{
    fs,
    path::{Path, PathBuf},
};

#[derive(Debug)]
struct Command {
    name: String,
    args: Vec<Argument>,
    line: usize,
    invocation_line: Option<usize>,
}

impl Command {
    fn location(&self) -> String {
        match self.invocation_line {
            Some(line) => format!(
                "Line {} (page-start group invoked at line {line})",
                self.line
            ),
            None => format!("Line {}", self.line),
        }
    }
}

/// An unsupported command is never omitted during rendering. A caller can
/// explicitly prepare a commented test copy and retain this loss inventory.
#[derive(Clone, Debug)]
pub struct UnsupportedCommand {
    pub line: usize,
    pub name: String,
    pub source: String,
}

#[derive(Clone, Debug, serde::Serialize)]
pub struct ConversionChange {
    pub line: usize,
    pub kind: String,
    pub before: Option<String>,
    pub after: String,
    pub note: String,
}

#[derive(Clone, Debug, serde::Serialize)]
pub struct ConversionIssue {
    pub severity: String,
    pub line: Option<usize>,
    pub command: Option<String>,
    pub message: String,
    pub suggestion: String,
}

#[derive(Clone, Debug, serde::Serialize)]
pub struct StampAlbumConversionReport {
    pub source_path: String,
    pub output_path: String,
    pub total_lines: usize,
    pub supported_commands: usize,
    pub unsupported_commands: Vec<String>,
    pub validated_pages: Option<usize>,
    pub changes: Vec<ConversionChange>,
    pub issues: Vec<ConversionIssue>,
}

/// Provide a collector-friendly suggestion for an AlbumEasy command that is
/// not yet implemented in `native_pdf`.
pub fn suggest_for_unsupported_command(cmd_name: &str) -> String {
    let upper = cmd_name.trim().to_ascii_uppercase();
    if upper.contains("FONT") {
        "Built-in fonts (HN, HB, HI, TN, TB, TI, CN, CB, CI) work automatically in Native PDF. Custom font definitions are commented with '# NATIVE-TODO:' until custom font embedding is added."
            .to_string()
    } else if upper.contains("FOOTER") {
        "Configure page footers in Review UI -> Config Editor under [native_pdf.footer], or use ALBUM_PAGES_FOOTER_NUMBER."
            .to_string()
    } else if upper.contains("HEADER") {
        "Use ALBUM_PAGES_HEADER / ALBUM_PAGES_HEADER_NUMBER, or configure [native_pdf.header] in Config Editor."
            .to_string()
    } else if upper.contains("BACKGROUND") {
        "Stamp background colors work via COLOR_STAMP_BACKGROUND. Unsupported page/background directives were commented with '# NATIVE-TODO:' so the rest of the album still generates."
            .to_string()
    } else if upper.starts_with("STAMP_ADD_")
        && (upper.contains("TRIANGLE")
            || upper.contains("DIAMOND")
            || upper.contains("OVAL")
            || upper.contains("ROUND")
            || upper.contains("HEX")
            || upper.contains("OCTAGON"))
    {
        "Shaped stamp frames are not yet supported in Native PDF and were commented with '# NATIVE-TODO:'. As a workaround, replace with a rectangular STAMP_ADD or STAMP_ADD_IMG box."
            .to_string()
    } else if upper.starts_with("ROW_START_") {
        "Supported row commands are ROW_START_ES, ROW_START_FS, and ROW_START_JS. Change this row command to one of those modes."
            .to_string()
    } else if upper.starts_with("PAGE_TEXT") || upper.starts_with("NATIVE_TEXT_BLOCK") {
        "Supported page text commands are PAGE_TEXT, PAGE_TEXT_CENTRE, PAGE_TEXT_RIGHT, PAGE_TEXT_PARAGRAPH_START / PAGE_TEXT_PARAGRAPH_END, and NATIVE_TEXT_BLOCK_START / NATIVE_TEXT_BLOCK_END."
            .to_string()
    } else if upper.starts_with("COLOR_") || upper.starts_with("COLOUR_") {
        "Supported color commands include COLOR_ALBUM_BORDER, COLOR_ALBUM_TITLE, COLOR_ALBUM_HEADER, COLOR_ALBUM_FOOTER, COLOR_PAGE_TEXT, COLOR_STAMP_BORDER, COLOR_STAMP_TEXT, COLOR_STAMP_HEADING, and COLOR_STAMP_BACKGROUND (both COLOR_ and COLOUR_ spellings work)."
            .to_string()
    } else if upper.contains("BORDER") {
        "Check ALBUM_PAGES_BORDER, STAMP_BORDER_STYLE, STAMP_INNER_BORDER, or [native_pdf.border_colours] / [native_pdf.stamp_border] in Config Editor."
            .to_string()
    } else {
        format!(
            "Command '{upper}' is not yet supported by Native PDF. It was commented out with '# NATIVE-TODO:' so the rest of your album can still render; your original .txt file is untouched."
        )
    }
}

/// Convert a dry-run Native PDF parser, layout, or config error string into a
/// structured `ConversionIssue` with line/command extraction and a collector-friendly suggestion.
pub fn suggest_for_validation_error(err: &str) -> ConversionIssue {
    let trimmed = err.trim();
    let mut line_num: Option<usize> = None;
    let mut command_name: Option<String> = None;

    if let Some(rest) = trimmed.strip_prefix("Line ") {
        let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
        if let Ok(parsed_line) = digits.parse::<usize>() {
            line_num = Some(parsed_line);
            let after_digits = rest[digits.len()..].trim_start();
            if let Some(after_open) = after_digits.strip_prefix('(')
                && let Some(close_idx) = after_open.find(')')
            {
                let cmd = after_open[..close_idx].trim();
                if !cmd.is_empty() {
                    command_name = Some(cmd.to_string());
                }
            }
        }
    }

    let lower = trimmed.to_ascii_lowercase();
    let suggestion = if lower.contains("invalid [native_pdf") || lower.contains("native_pdf.") {
        "Open Config Editor in Review UI and fix the [native_pdf.*] value shown above, then click Save."
            .to_string()
    } else if lower.contains("cannot read")
        || lower.contains("no such file")
        || lower.contains("image") && (lower.contains("not found") || lower.contains("missing"))
    {
        "A referenced stamp image file could not be found in the album folder. Verify the images folder exists next to the .stampalbum file, or check the image path on this line."
            .to_string()
    } else if lower.contains("exceeds content width")
        || lower.contains("exceeds content bounds")
        || lower.contains("wider than")
        || lower.contains("overflow")
        || lower.contains("no text width")
    {
        "A stamp row, text block, or image is larger than the printable page area. Reduce stamp/font size, increase page width/height, or reduce page margins in Config Editor."
            .to_string()
    } else if lower.contains("native_text_block") {
        "Make sure every NATIVE_TEXT_BLOCK_START has a matching NATIVE_TEXT_BLOCK_END on its own line and all key=value options are valid."
            .to_string()
    } else if lower.contains("page_text_paragraph") {
        "Make sure every PAGE_TEXT_PARAGRAPH_START has a matching PAGE_TEXT_PARAGRAPH_END on its own line."
            .to_string()
    } else if lower.contains("page_column") {
        "Make sure every PAGE_COLUMN_START has matching PAGE_COLUMN_NEXT and PAGE_COLUMN_STOP commands, with valid left-column percentage (5..95) and non-negative padding."
            .to_string()
    } else if lower.contains("missing album_pages_") {
        "Add the required page setup command (such as ALBUM_PAGES_SIZE, ALBUM_PAGES_MARGINS, or ALBUM_PAGES_SPACING) near the top of the file before the first PAGE_START."
            .to_string()
    } else if lower.contains("no pages") || lower.contains("requires page_start") {
        "No PAGE_START command was found before page content. Ensure the album includes at least one PAGE_START."
            .to_string()
    } else if lower.contains("after page_start") {
        "Move page-level setup commands (ALBUM_PAGES_*) above the first PAGE_START command."
            .to_string()
    } else if lower.contains("expected")
        || lower.contains("argument")
        || lower.contains("invalid number")
        || lower.contains("parse")
        || lower.contains("unterminated")
    {
        "Check the command syntax and parameter count on this line (missing quotes around text, stray parenthesis, or non-numeric mm value)."
            .to_string()
    } else {
        "Review the line shown above in the generated .stampalbum file (your original .txt is preserved), or temporarily switch [runtime].pdf_renderer to 'albumeasy' in Config Editor if needed."
            .to_string()
    };

    ConversionIssue {
        severity: "error".to_string(),
        line: line_num,
        command: command_name,
        message: trimmed.to_string(),
        suggestion,
    }
}

fn page_start_has_two_leading_numeric_args(trimmed_line: &str) -> bool {
    if let Ok((_, args)) = parse_command(trimmed_line) {
        return args.len() >= 2
            && !args[0].quoted
            && !args[1].quoted
            && args[0].value.parse::<f64>().is_ok()
            && args[1].value.parse::<f64>().is_ok();
    }
    false
}

/// Maps safe 1-to-1 AlbumEasy commands to their canonical `NATIVE_*` equivalents
/// (preferring `COLOR` spelling) while preserving indentation, arguments, and comments.
fn upgrade_command_to_native(
    cmd_name: &str,
    trimmed_line: &str,
    raw: &str,
) -> Option<(&'static str, String)> {
    let native_name = match cmd_name {
        "ALBUM_PAGES_SIZE" => "NATIVE_PAGE_SIZE",
        "ALBUM_PAGES_MARGINS" => "NATIVE_PAGE_MARGINS",
        "ALBUM_PAGES_MARGINSE" => "NATIVE_PAGE_MARGINSE",
        "ALBUM_PAGES_SPACING" => "NATIVE_PAGE_SPACING",
        "ALBUM_PAGES_BORDER" => "NATIVE_PAGE_BORDER",
        "ALBUM_PAGES_CROP_MARKS" => "NATIVE_PAGE_CROP_MARKS",
        "ALBUM_PAGES_DECORATIVE_BORDER" => "NATIVE_PAGE_DECORATIVE_BORDER",
        "COLOR_ALBUM_BORDER" | "COLOUR_ALBUM_BORDER" => "NATIVE_BORDER_COLOR",
        "COLOR_ALBUM_DECORATIVE_BORDER" | "COLOUR_ALBUM_DECORATIVE_BORDER" => {
            "NATIVE_DECORATIVE_BORDER_COLOR"
        }
        "COLOR_STAMP_BACKGROUND" | "COLOUR_STAMP_BACKGROUND" => "NATIVE_STAMP_BACKGROUND",
        "STAMP_BORDER_STYLE" => "NATIVE_STAMP_BORDER_STYLE",
        "STAMP_INNER_BORDER_STYLE" => "NATIVE_STAMP_INNER_BORDER_STYLE",
        "ALBUM_STAMP_SETTINGS_SAVE" => "NATIVE_STAMP_SETTINGS_SAVE",
        "ALBUM_STAMP_SETTINGS_RESTORE" => "NATIVE_STAMP_SETTINGS_RESTORE",
        "STAMP_HEADING_PADDING" => "NATIVE_STAMP_HEADING_PADDING",
        "STAMP_FOOTER_TXT_ALIGN" => "NATIVE_STAMP_FOOTER_TEXT_ALIGN",
        "STAMP_FOOTER_TXT_PAD" => "NATIVE_STAMP_FOOTER_TEXT_PAD",
        "PAGE_START_VAR" => "NATIVE_PAGE_START_VAR",
        "PAGE_START" if !page_start_has_two_leading_numeric_args(trimmed_line) => {
            "NATIVE_PAGE_START"
        }
        _ => return None,
    };

    let raw_trimmed_end = raw.trim_end();
    let leading_ws_len = raw_trimmed_end.len() - raw_trimmed_end.trim_start().len();
    let after_ws = &raw_trimmed_end[leading_ws_len..];
    let ident_len = after_ws
        .find(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
        .unwrap_or(after_ws.len());
    if ident_len == 0 {
        return None;
    }
    let upgraded = format!(
        "{}{}{}",
        &raw_trimmed_end[..leading_ws_len],
        native_name,
        &after_ws[ident_len..]
    );
    Some((native_name, upgraded))
}

/// Convert an AlbumEasy `.txt` file into a `.stampalbum` file in place,
/// preserving the original `.txt` file untouched, ensuring the `STAMPALBUM 1`
/// version header is always present, upgrading safe 1-to-1 commands to
/// `NATIVE_*` syntax, and commenting out unsupported commands with `# NATIVE-TODO:`.
fn is_page_start_statement(raw: &str) -> bool {
    let trimmed = strip_comment(raw).trim().trim_end_matches(';').trim();
    if trimmed.is_empty() {
        return false;
    }
    let cmd = trimmed
        .split('(')
        .next()
        .unwrap_or(trimmed)
        .trim()
        .to_ascii_uppercase();
    matches!(
        cmd.as_str(),
        "PAGE_START" | "NATIVE_PAGE_START" | "PAGE_START_VAR" | "NATIVE_PAGE_START_VAR"
    )
}

fn is_hash_rule_line(raw: &str) -> bool {
    let t = raw.trim();
    t.len() >= 10 && t.chars().all(|c| c == '#')
}

fn is_page_banner_subtitle_line(raw: &str) -> bool {
    let t = raw.trim();
    t.starts_with("### ") && t.ends_with(" ###") && !t.starts_with("### Page ")
}

fn is_auto_page_banner_line(raw: &str) -> bool {
    let t = raw.trim();
    is_hash_rule_line(t) || (t.starts_with("### ") && t.ends_with(" ###"))
}

/// Classic AlbumEasy `.txt` files compute `# PAGE_CENTERING` `PAGE_VSPACE` values from
/// unrotated stamp heights. On `.stampalbum` pages containing rotated or auto-expanded
/// stamps, those precomputed gaps are stale and can waste top space or push a subsequent
/// row's spacer past the page bottom. Strip `# PAGE_CENTERING` and its immediately
/// following `PAGE_VSPACE` on such pages while keeping normal pages untouched.
fn strip_stale_page_centering_for_native_flow_pages(lines: &mut Vec<String>) {
    let mut page_starts: Vec<usize> = Vec::new();
    let mut page_has_override: Vec<bool> = Vec::new();
    let mut in_block_end: Option<&'static str> = None;
    let mut rotation_deg = 0.0_f64;
    let mut auto_expand = false;
    let mut saved_stack: Vec<(f64, bool)> = Vec::new();
    for (idx, line) in lines.iter().enumerate() {
        if let Some(end_marker) = in_block_end {
            let raw_trim = line.trim().trim_end_matches(';').trim();
            if raw_trim.eq_ignore_ascii_case(end_marker) {
                in_block_end = None;
            }
            continue;
        }
        let trimmed = strip_comment(line).trim().trim_end_matches(';').trim();
        if trimmed.is_empty() {
            continue;
        }
        let cmd = trimmed
            .split('(')
            .next()
            .unwrap_or(trimmed)
            .trim()
            .to_ascii_uppercase();
        if cmd == "PAGE_TEXT_PARAGRAPH_START" {
            in_block_end = Some("PAGE_TEXT_PARAGRAPH_END");
            continue;
        }
        if cmd == "NATIVE_TEXT_BLOCK_START" {
            in_block_end = Some("NATIVE_TEXT_BLOCK_END");
            continue;
        }
        if is_page_start_statement(line) {
            page_starts.push(idx);
            page_has_override.push(false);
            continue;
        }
        match cmd.as_str() {
            "ALBUM_STAMP_SETTINGS_SAVE" | "NATIVE_STAMP_SETTINGS_SAVE" => {
                saved_stack.push((rotation_deg, auto_expand));
            }
            "ALBUM_STAMP_SETTINGS_RESTORE" | "NATIVE_STAMP_SETTINGS_RESTORE" => {
                if let Some((saved_rot, saved_expand)) = saved_stack.pop() {
                    rotation_deg = saved_rot;
                    auto_expand = saved_expand;
                }
            }
            "NATIVE_STAMP_IMAGE_ROTATE" => {
                if let Ok(c) = command(trimmed, idx + 1)
                    && c.args.len() == 1
                    && !c.args[0].quoted
                    && let Ok(deg) = c.args[0].value.parse::<f64>()
                {
                    rotation_deg = super::stamp_style::normalize_rotation_deg(deg).unwrap_or(0.0);
                }
            }
            "NATIVE_STAMP_AUTO_EXPAND" => {
                if let Ok(c) = command(trimmed, idx + 1)
                    && c.args.len() == 1
                    && !c.args[0].quoted
                {
                    match c.args[0].value.to_ascii_uppercase().as_str() {
                        "ON" | "TRUE" | "YES" | "1" => auto_expand = true,
                        "OFF" | "FALSE" | "NO" | "0" => auto_expand = false,
                        _ => {}
                    }
                }
            }
            "STAMP_ADD" | "STAMP_ADD_IMG" => {
                if let Some(flag) = page_has_override.last_mut()
                    && (super::stamp_style::normalize_rotation_deg(rotation_deg).is_some()
                        || auto_expand)
                {
                    *flag = true;
                }
            }
            _ => {}
        }
    }
    if page_starts.is_empty() {
        return;
    }

    let mut drop_line = vec![false; lines.len()];
    for (p_idx, &start_idx) in page_starts.iter().enumerate() {
        if !page_has_override[p_idx] {
            continue;
        }
        let end_idx = page_starts.get(p_idx + 1).copied().unwrap_or(lines.len());
        let mut idx = start_idx;
        let mut in_block_end: Option<&'static str> = None;
        while idx < end_idx {
            if let Some(end_marker) = in_block_end {
                let raw_trim = lines[idx].trim().trim_end_matches(';').trim();
                if raw_trim.eq_ignore_ascii_case(end_marker) {
                    in_block_end = None;
                }
                idx += 1;
                continue;
            }
            let trimmed = strip_comment(&lines[idx])
                .trim()
                .trim_end_matches(';')
                .trim();
            let cmd = trimmed
                .split('(')
                .next()
                .unwrap_or(trimmed)
                .trim()
                .to_ascii_uppercase();
            if cmd == "PAGE_TEXT_PARAGRAPH_START" {
                in_block_end = Some("PAGE_TEXT_PARAGRAPH_END");
                idx += 1;
                continue;
            }
            if cmd == "NATIVE_TEXT_BLOCK_START" {
                in_block_end = Some("NATIVE_TEXT_BLOCK_END");
                idx += 1;
                continue;
            }
            if lines[idx].trim().eq_ignore_ascii_case("# PAGE_CENTERING") {
                drop_line[idx] = true;
                if idx + 1 < end_idx {
                    let next_cmd = strip_comment(&lines[idx + 1])
                        .trim()
                        .split('(')
                        .next()
                        .unwrap_or("")
                        .trim()
                        .to_ascii_uppercase();
                    if next_cmd == "PAGE_VSPACE" {
                        drop_line[idx + 1] = true;
                        idx += 1;
                    }
                }
            }
            idx += 1;
        }
    }

    if drop_line.iter().any(|&d| d) {
        let mut idx = 0usize;
        lines.retain(|_| {
            let keep = !drop_line[idx];
            idx += 1;
            keep
        });
    }
}

/// Remove any old auto-generated page banners directly preceding each page start
/// and emit fresh, uniform `####` + `### Page N - <Series> ###` banners for every page.
fn regenerate_stampalbum_page_banners(lines: &mut Vec<String>) {
    let mut page_starts: Vec<usize> = Vec::new();
    let mut in_block_end: Option<&'static str> = None;
    for (idx, line) in lines.iter().enumerate() {
        if let Some(end_marker) = in_block_end {
            let raw_trim = line.trim().trim_end_matches(';').trim();
            if raw_trim.eq_ignore_ascii_case(end_marker) {
                in_block_end = None;
            }
            continue;
        }
        let trimmed = strip_comment(line).trim().trim_end_matches(';').trim();
        let cmd = trimmed
            .split('(')
            .next()
            .unwrap_or(trimmed)
            .trim()
            .to_ascii_uppercase();
        if cmd == "PAGE_TEXT_PARAGRAPH_START" {
            in_block_end = Some("PAGE_TEXT_PARAGRAPH_END");
            continue;
        }
        if cmd == "NATIVE_TEXT_BLOCK_START" {
            in_block_end = Some("NATIVE_TEXT_BLOCK_END");
            continue;
        }
        if is_page_start_statement(line) {
            page_starts.push(idx);
        }
    }
    if page_starts.is_empty() {
        return;
    }

    let mut drop_line = vec![false; lines.len()];
    let mut banners_before: std::collections::HashMap<usize, Vec<String>> =
        std::collections::HashMap::new();

    for (p_idx, &start_idx) in page_starts.iter().enumerate() {
        let page_num = p_idx + 1;
        let end_idx = page_starts.get(p_idx + 1).copied().unwrap_or(lines.len());

        // Scan immediately preceding auto page-banner lines (divider rules + ### ... ###)
        // and preserve any Flag / Content subtitle line.
        let mut preserved_subtitle: Option<String> = None;
        let mut cursor = start_idx;
        while cursor > 0 {
            let prev = cursor - 1;
            if is_auto_page_banner_line(&lines[prev]) {
                if preserved_subtitle.is_none() && is_page_banner_subtitle_line(&lines[prev]) {
                    preserved_subtitle = Some(lines[prev].trim().to_string());
                }
                drop_line[prev] = true;
                cursor = prev;
            } else {
                break;
            }
        }

        let page_slice: Vec<&str> = lines[start_idx..end_idx]
            .iter()
            .map(String::as_str)
            .collect();
        let is_cover_or_content = preserved_subtitle
            .as_deref()
            .is_some_and(|s| s.contains("Flag") || s.contains("Content"))
            || page_slice.iter().any(|l| {
                let low = l.to_ascii_lowercase();
                low.contains("cover flag image for album")
                    || low.contains("coat of arms for album")
                    || low.contains("flag_placeholder")
            });

        let series_names = if is_cover_or_content {
            Vec::new()
        } else {
            let mut names =
                crate::album_globals::generator_new::postprocess::extract_series_names_from_page_lines(
                    &page_slice,
                );
            // Fallback for older .txt files without # HEADING_DIAG / # PAGE_FIT comments:
            // inspect the first non-metadata PAGE_TEXT_CENTRE title on a stamp page.
            if names.is_empty()
                && page_slice.iter().any(|l| {
                    let u = l.trim_start().to_ascii_uppercase();
                    u.starts_with("STAMP_ADD")
                })
            {
                for l in &page_slice {
                    let t = l.trim();
                    let upper = t.to_ascii_uppercase();
                    if (upper.starts_with("PAGE_TEXT_CENTRE") || upper.starts_with("PAGE_TEXT "))
                        && let (Some(q1), Some(q2)) = (t.find('"'), t.rfind('"'))
                        && q2 > q1 + 1
                    {
                        let candidate = t[q1 + 1..q2].trim();
                        let cand_low = candidate.to_ascii_lowercase();
                        let is_meta_subline = candidate.chars().all(|c| c.is_ascii_digit())
                            || cand_low.starts_with("watermark:")
                            || cand_low.starts_with("perforation:")
                            || cand_low.starts_with("engraving:")
                            || cand_low.starts_with("design:");
                        if !candidate.is_empty() && !is_meta_subline {
                            names.push(candidate.to_string());
                            break;
                        }
                    }
                }
            }
            names
        };

        let mut banner = vec![
            "################################################################################"
                .to_string(),
        ];
        if let Some(sub) = preserved_subtitle {
            banner.push(format!("### Page {page_num} ###"));
            banner.push(sub);
        } else if !series_names.is_empty() {
            banner.push(format!(
                "### Page {page_num} - {} ###",
                series_names.join(" / ")
            ));
        } else {
            banner.push(format!("### Page {page_num} ###"));
        }
        banners_before.insert(start_idx, banner);
    }

    let mut rebuilt: Vec<String> = Vec::with_capacity(lines.len() + page_starts.len() * 3);
    for (idx, line) in lines.drain(..).enumerate() {
        if drop_line[idx] {
            continue;
        }
        if let Some(banner) = banners_before.remove(&idx) {
            rebuilt.extend(banner);
        }
        rebuilt.push(line);
    }
    *lines = rebuilt;
}

pub fn convert_txt_to_stampalbum(
    input: &Path,
    output: &Path,
) -> Result<StampAlbumConversionReport> {
    let source =
        fs::read_to_string(input).map_err(|e| format!("Cannot read {}: {e}", input.display()))?;
    let mut unsupported_names = Vec::new();
    let mut supported_commands = 0usize;
    let mut lines = Vec::new();
    let mut changes = Vec::new();
    let mut issues = Vec::new();
    let mut in_block_end: Option<&'static str> = None;
    let mut skipping_native_text_block_fallback = false;
    let raw_lines: Vec<&str> = source.lines().collect();
    let is_hash_banner_rule = |raw: &str| {
        let t = raw.trim();
        t.len() >= 10 && t.chars().all(|c| c == '#')
    };
    let mut auto_banner_lines = vec![false; raw_lines.len()];
    let mut i = 0usize;
    while i + 2 < raw_lines.len() {
        if is_hash_banner_rule(raw_lines[i])
            && raw_lines[i + 1].trim_start().starts_with('#')
            && is_hash_banner_rule(raw_lines[i + 2])
        {
            auto_banner_lines[i] = true;
            auto_banner_lines[i + 1] = true;
            auto_banner_lines[i + 2] = true;
            i += 3;
            continue;
        }
        i += 1;
    }
    let has_metadata_header = raw_lines.iter().any(|l| {
        let t = l.trim_start();
        t.starts_with('#')
            && t.trim_start_matches('#')
                .trim_start()
                .to_ascii_uppercase()
                .starts_with("GENERATED:")
    });
    let album_title = output
        .file_stem()
        .or_else(|| input.file_stem())
        .and_then(|s| s.to_str())
        .filter(|s| !s.trim().is_empty())
        .unwrap_or("Stamp Album");
    let has_version_header = raw_lines
        .iter()
        .map(|l| strip_comment(l).trim().trim_end_matches(';').trim())
        .find(|l| !l.is_empty())
        .is_some_and(|first| first.eq_ignore_ascii_case("STAMPALBUM 1"));
    let mut emitted_auto_metadata = has_metadata_header;
    if !has_version_header {
        let src_name = input
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("album.txt");
        let version_line = "STAMPALBUM 1".to_string();
        changes.push(ConversionChange {
            line: 1,
            kind: "header_added".to_string(),
            before: None,
            after: version_line.clone(),
            note: "Added required STAMPALBUM 1 version header".to_string(),
        });
        lines.push(version_line);
        lines.push(format!("# Converted from {src_name} for native_pdf"));
        if !emitted_auto_metadata {
            lines.extend(crate::album_utils::globals::build_album_metadata_header(
                album_title,
            ));
            emitted_auto_metadata = true;
        }
    }
    const LEGACY_INFO_START: &str = "# === [LEGACY_INFO — carried over from old AlbumEasy .txt; may not apply to .stampalbum] ===";
    const LEGACY_INFO_END: &str = "# === [END LEGACY_INFO] ===";

    fn is_legacy_comment_line(raw: &str, is_auto_banner: bool) -> bool {
        if is_auto_banner {
            return false;
        }
        let t = raw.trim();
        if !t.starts_with('#') {
            return false;
        }
        // Full `#` divider rules (e.g. 80 `#` chars) and `### ... ###` page/section
        // banners are auto-generated structural markers, not legacy comments.
        if t.len() >= 10 && t.chars().all(|c| c == '#') {
            return false;
        }
        if t.starts_with("### ") && t.ends_with(" ###") {
            return false;
        }
        let body = t.trim_start_matches('#').trim_start();
        let upper = body.to_ascii_uppercase();
        if upper.starts_with("=== [LEGACY_INFO")
            || upper.starts_with("=== [END LEGACY_INFO")
            || upper.starts_with("[LEGACY_INFO]")
            || upper.starts_with("NATIVE-TODO:")
            || upper.starts_with("CONVERTED FROM ")
            || upper.starts_with("FORMAT: .STAMPALBUM")
            || upper.starts_with("GENERATED:")
            || upper.starts_with("USER:")
            || upper.starts_with("OS:")
            || upper.starts_with("ARCHITECTURE:")
            || upper.starts_with("WORKING DIRECTORY:")
            || upper.starts_with("COMMAND LINE:")
            || upper.starts_with("CONFIG:")
            || upper.starts_with("CONFIG_SAFETY:")
            || upper == "PAGE_CENTERING"
            || upper.starts_with("PAGE_FIT ")
            || upper.starts_with("PAGE_FIT_STATE ")
            || upper.starts_with("HEADER_HEIGHT ")
            || upper.starts_with("ROW_HEIGHT ")
            || upper.starts_with("ROW_META ")
            || upper.starts_with("STAMP_DIAG ")
            || upper.starts_with("STAMP_DIAG_PLACEHOLDER ")
            || upper.starts_with("HEADING_DIAG ")
            || upper.starts_with("COAT OF ARMS FOR ALBUM")
            || upper.starts_with("COVER FLAG IMAGE FOR ALBUM")
        {
            return false;
        }
        true
    }

    fn flush_legacy_comment_block(
        block: &mut Vec<(usize, String)>,
        out_lines: &mut Vec<String>,
        changes: &mut Vec<ConversionChange>,
    ) {
        if block.is_empty() {
            return;
        }
        let start_line = block[0].0;
        let first_before = block[0].1.clone();
        let count = block.len();
        out_lines.push(LEGACY_INFO_START.to_string());
        let mut first_after = String::new();
        for (_, orig) in block.iter() {
            let trimmed = orig.trim_end();
            let after_hash = trimmed.trim_start().strip_prefix('#').unwrap_or("");
            let body = after_hash.strip_prefix(' ').unwrap_or(after_hash);
            let tagged = if body.is_empty() {
                "# [LEGACY_INFO]".to_string()
            } else {
                format!("# [LEGACY_INFO] {body}")
            };
            if first_after.is_empty() {
                first_after = tagged.clone();
            }
            out_lines.push(tagged);
        }
        out_lines.push(LEGACY_INFO_END.to_string());
        let preview_before = if count > 1 {
            format!("{first_before} (+{} more line(s))", count - 1)
        } else {
            first_before
        };
        let preview_after = if count > 1 {
            format!("{first_after} (+{} more line(s))", count - 1)
        } else {
            first_after
        };
        changes.push(ConversionChange {
            line: start_line,
            kind: "tagged_legacy_comment".to_string(),
            before: Some(preview_before),
            after: preview_after,
            note: format!(
                "Preserved {count} legacy .txt comment line(s) inside [LEGACY_INFO] block"
            ),
        });
        block.clear();
    }

    let total_lines = raw_lines.len();
    let mut first_statement_seen = false;
    let mut legacy_block: Vec<(usize, String)> = Vec::new();
    let mut pending_stamp_style: Option<StampNativeStyle> = None;
    let mut pending_physical_dims: Option<(f64, f64, f64, f64)> = None;
    let mut post_stamp_style: Option<StampNativeStyle> = None;

    fn flush_post_stamp_style(
        post_style: &mut Option<StampNativeStyle>,
        out_lines: &mut Vec<String>,
    ) {
        if let Some(style) = post_style.take() {
            out_lines.extend(style.emit_post_commands());
        }
    }

    fn append_no_frame_if_needed(cmd_line: &str) -> String {
        let trimmed = cmd_line.trim_end();
        if trimmed.to_ascii_uppercase().contains("NO_FRAME") {
            return trimmed.to_string();
        }
        if let Some(close_idx) = trimmed.rfind(')') {
            let mut out = String::with_capacity(trimmed.len() + 9);
            out.push_str(trimmed[..close_idx].trim_end());
            out.push_str(" NO_FRAME)");
            out.push_str(&trimmed[close_idx + 1..]);
            out
        } else {
            trimmed.to_string()
        }
    }

    fn rewrite_stamp_dimensions_for_rotation(
        cmd_line: &str,
        style: &StampNativeStyle,
        physical_dims: Option<(f64, f64, f64, f64)>,
    ) -> String {
        if !style.rotation_adjust_dimensions {
            return cmd_line.to_string();
        }
        let Some(deg) = style
            .image_rotation_deg
            .and_then(super::stamp_style::normalize_rotation_deg)
        else {
            return cmd_line.to_string();
        };
        let Some(open_idx) = cmd_line.find('(') else {
            return cmd_line.to_string();
        };
        let after_open = &cmd_line[open_idx + 1..];
        let mut iter = after_open.char_indices().peekable();
        while let Some(&(_, ch)) = iter.peek() {
            if ch.is_whitespace() {
                iter.next();
            } else {
                break;
            }
        }
        let Some(&(w_start, _)) = iter.peek() else {
            return cmd_line.to_string();
        };
        while let Some(&(_, ch)) = iter.peek() {
            if !ch.is_whitespace() && ch != ')' {
                iter.next();
            } else {
                break;
            }
        }
        let w_end = iter.peek().map_or(after_open.len(), |&(i, _)| i);
        while let Some(&(_, ch)) = iter.peek() {
            if ch.is_whitespace() {
                iter.next();
            } else {
                break;
            }
        }
        let Some(&(h_start, _)) = iter.peek() else {
            return cmd_line.to_string();
        };
        while let Some(&(_, ch)) = iter.peek() {
            if !ch.is_whitespace() && ch != ')' {
                iter.next();
            } else {
                break;
            }
        }
        let h_end = iter.peek().map_or(after_open.len(), |&(i, _)| i);
        let Ok(orig_w) = after_open[w_start..w_end].parse::<f64>() else {
            return cmd_line.to_string();
        };
        let Ok(orig_h) = after_open[h_start..h_end].parse::<f64>() else {
            return cmd_line.to_string();
        };
        if !orig_w.is_finite() || !orig_h.is_finite() || orig_w <= 0.0 || orig_h <= 0.0 {
            return cmd_line.to_string();
        }
        let (rot_w, rot_h) = if let Some((phys_w, phys_h, add_w, add_h)) = physical_dims {
            let (rw, rh) = super::stamp_style::rotated_dimensions_mm(phys_w, phys_h, deg);
            ((rw + add_w).max(0.1), (rh + add_h).max(0.1))
        } else {
            super::stamp_style::rotated_dimensions_mm(orig_w, orig_h, deg)
        };
        if (rot_w - orig_w).abs() < 1e-4 && (rot_h - orig_h).abs() < 1e-4 {
            return cmd_line.to_string();
        }
        let prefix = &cmd_line[..open_idx + 1 + w_start];
        let suffix = &after_open[h_end..];
        format!("{prefix}{rot_w:.1} {rot_h:.1}{suffix}")
    }

    for (index, &raw) in raw_lines.iter().enumerate() {
        if skipping_native_text_block_fallback {
            if raw.trim() == crate::db_utils::text_blocks::NATIVE_TEXT_BLOCK_END_MARKER {
                skipping_native_text_block_fallback = false;
            }
            continue;
        }
        if let Some(end_marker) = in_block_end {
            flush_legacy_comment_block(&mut legacy_block, &mut lines, &mut changes);
            lines.push(raw.trim_end().to_string());
            let raw_trim = raw.trim().trim_end_matches(';').trim();
            if raw_trim.eq_ignore_ascii_case(end_marker) {
                in_block_end = None;
                supported_commands += 1;
            }
            continue;
        }
        let trimmed_upper = strip_comment(raw).trim().trim_end_matches(';').trim();
        if trimmed_upper.is_empty() {
            let trimmed_raw = raw.trim();
            if let Some(dims_part) = trimmed_raw.strip_prefix(NATIVE_STAMP_PHYSICAL_DIMS_MARKER) {
                flush_legacy_comment_block(&mut legacy_block, &mut lines, &mut changes);
                flush_post_stamp_style(&mut post_stamp_style, &mut lines);
                pending_physical_dims = parse_physical_dims_marker(dims_part);
                continue;
            }
            if let Some(json_part) = trimmed_raw
                .strip_prefix(crate::db_utils::text_blocks::NATIVE_TEXT_BLOCK_BEGIN_MARKER)
            {
                flush_legacy_comment_block(&mut legacy_block, &mut lines, &mut changes);
                flush_post_stamp_style(&mut post_stamp_style, &mut lines);
                if let Ok(payload) = serde_json::from_str::<
                    crate::db_utils::text_blocks::NativeTextBlockMarkerPayload,
                >(json_part)
                {
                    if payload.options.trim().is_empty() {
                        lines.push("NATIVE_TEXT_BLOCK_START ()".to_string());
                    } else {
                        lines.push(format!(
                            "NATIVE_TEXT_BLOCK_START ({})",
                            payload.options.trim()
                        ));
                    }
                    for body_line in payload.body.replace("\r\n", "\n").split('\n') {
                        if body_line
                            .trim_start()
                            .to_ascii_uppercase()
                            .starts_with("NATIVE_TEXT_BLOCK_END")
                        {
                            lines.push(format!("\\{body_line}"));
                        } else {
                            lines.push(body_line.to_string());
                        }
                    }
                    lines.push("NATIVE_TEXT_BLOCK_END".to_string());
                    supported_commands += 2;
                    skipping_native_text_block_fallback = true;
                    continue;
                }
            }
            if let Some(json_part) = trimmed_raw.strip_prefix(NATIVE_STAMP_STYLE_MARKER) {
                flush_legacy_comment_block(&mut legacy_block, &mut lines, &mut changes);
                flush_post_stamp_style(&mut post_stamp_style, &mut lines);
                if let Some(parsed_style) = StampNativeStyle::from_json_str(json_part) {
                    pending_stamp_style = Some(parsed_style);
                }
                continue;
            }
            if trimmed_raw.starts_with("# STAMP_DIAG")
                || trimmed_raw.starts_with("# PAGE_FIT")
                || trimmed_raw.starts_with("# ROW_META")
                || trimmed_raw.starts_with("# HEADER_HEIGHT")
                || trimmed_raw.starts_with("# ROW_HEIGHT")
                || trimmed_raw.starts_with("# HEADING_DIAG")
                || trimmed_raw.starts_with("###")
            {
                flush_post_stamp_style(&mut post_stamp_style, &mut lines);
            }
            if is_legacy_comment_line(raw, auto_banner_lines[index]) {
                legacy_block.push((index + 1, raw.trim_end().to_string()));
            } else {
                flush_legacy_comment_block(&mut legacy_block, &mut lines, &mut changes);
                lines.push(raw.to_string());
            }
            continue;
        }
        flush_legacy_comment_block(&mut legacy_block, &mut lines, &mut changes);
        if !first_statement_seen {
            first_statement_seen = true;
            if trimmed_upper.eq_ignore_ascii_case("STAMPALBUM 1") {
                lines.push("STAMPALBUM 1".to_string());
                if !emitted_auto_metadata {
                    lines.extend(crate::album_utils::globals::build_album_metadata_header(
                        album_title,
                    ));
                    emitted_auto_metadata = true;
                }
                continue;
            }
        }
        let cmd_name = trimmed_upper
            .split('(')
            .next()
            .unwrap_or(trimmed_upper)
            .trim()
            .to_ascii_uppercase();
        if cmd_name == "PAGE_TEXT_PARAGRAPH_START" {
            pending_physical_dims = None;
            in_block_end = Some("PAGE_TEXT_PARAGRAPH_END");
            supported_commands += 1;
            lines.push(raw.trim_end().to_string());
            continue;
        }
        if cmd_name == "NATIVE_TEXT_BLOCK_START" {
            pending_physical_dims = None;
            in_block_end = Some("NATIVE_TEXT_BLOCK_END");
            supported_commands += 1;
            lines.push(raw.trim_end().to_string());
            continue;
        }
        if !matches!(cmd_name.as_str(), "STAMP_HEADING" | "STAMP_HEADING_VA") {
            flush_post_stamp_style(&mut post_stamp_style, &mut lines);
        }
        if supported(&cmd_name) {
            supported_commands += 1;
            let is_stamp_cmd = matches!(cmd_name.as_str(), "STAMP_ADD_IMG" | "STAMP_ADD");
            let active_style = if is_stamp_cmd {
                pending_stamp_style.take()
            } else {
                None
            };
            let active_physical_dims = if is_stamp_cmd {
                pending_physical_dims.take()
            } else {
                pending_physical_dims = None;
                None
            };
            if let Some(ref style) = active_style {
                let pre = style.emit_pre_commands();
                let post_count = style.emit_post_commands().len();
                let cmd_total = pre.len() + post_count + usize::from(style.wants_no_frame());
                if !pre.is_empty() {
                    lines.extend(pre);
                }
                if cmd_total > 0 {
                    changes.push(ConversionChange {
                        line: index + 1,
                        kind: "expanded_stamp_style".to_string(),
                        before: None,
                        after: format!("Applied {cmd_total} per-stamp Native PDF style command(s)"),
                        note: "Expanded per-stamp Native PDF style overrides from SQLite"
                            .to_string(),
                    });
                }
            }
            if let Some((native_name, upgraded)) =
                upgrade_command_to_native(&cmd_name, trimmed_upper, raw)
            {
                let mut final_upgraded = if let Some(ref style) = active_style {
                    rewrite_stamp_dimensions_for_rotation(&upgraded, style, active_physical_dims)
                } else {
                    upgraded
                };
                if active_style
                    .as_ref()
                    .is_some_and(StampNativeStyle::wants_no_frame)
                {
                    final_upgraded = append_no_frame_if_needed(&final_upgraded);
                }
                let line_no = index + 1;
                changes.push(ConversionChange {
                    line: line_no,
                    kind: "upgraded_to_native".to_string(),
                    before: Some(raw.trim_end().to_string()),
                    after: final_upgraded.clone(),
                    note: format!("Upgraded {cmd_name} -> {native_name}"),
                });
                lines.push(final_upgraded);
            } else {
                let mut emitted = raw.trim_end().to_string();
                if let Some(ref style) = active_style {
                    emitted = rewrite_stamp_dimensions_for_rotation(
                        &emitted,
                        style,
                        active_physical_dims,
                    );
                    if style.wants_no_frame() {
                        emitted = append_no_frame_if_needed(&emitted);
                    }
                }
                lines.push(emitted);
            }
            if let Some(style) = active_style {
                post_stamp_style = Some(style);
            } else if matches!(cmd_name.as_str(), "STAMP_HEADING" | "STAMP_HEADING_VA") {
                flush_post_stamp_style(&mut post_stamp_style, &mut lines);
            }
        } else {
            pending_physical_dims = None;
            let line_no = index + 1;
            let commented = format!("# NATIVE-TODO: {raw}");
            unsupported_names.push(format!("Line {line_no}: {cmd_name}"));
            changes.push(ConversionChange {
                line: line_no,
                kind: "commented_unsupported".to_string(),
                before: Some(raw.trim_end().to_string()),
                after: commented.clone(),
                note: format!("Commented unsupported command {cmd_name} with # NATIVE-TODO:"),
            });
            issues.push(ConversionIssue {
                severity: "warning".to_string(),
                line: Some(line_no),
                command: Some(cmd_name.clone()),
                message: format!(
                    "Unsupported command '{cmd_name}' commented out with '# NATIVE-TODO:'"
                ),
                suggestion: suggest_for_unsupported_command(&cmd_name),
            });
            lines.push(commented);
        }
    }
    flush_post_stamp_style(&mut post_stamp_style, &mut lines);
    flush_legacy_comment_block(&mut legacy_block, &mut lines, &mut changes);
    strip_stale_page_centering_for_native_flow_pages(&mut lines);
    regenerate_stampalbum_page_banners(&mut lines);
    let content = format!("{}\n", lines.join("\n"));
    match crate::file_utils::backup_existing_file_timestamped(output) {
        Ok(Some(backup_path)) => {
            log::info!(
                "Created backup of existing .stampalbum file at {}",
                backup_path.display()
            );
        }
        Ok(None) => {}
        Err(e) => {
            log::error!(
                "Failed to create backup of existing .stampalbum before overwrite ({}): {}",
                output.display(),
                e
            );
            return Err(format!(
                "Cannot back up existing {} before overwrite: {e}",
                output.display()
            ));
        }
    }
    fs::write(output, content).map_err(|e| format!("Cannot write {}: {e}", output.display()))?;
    Ok(StampAlbumConversionReport {
        source_path: input.display().to_string(),
        output_path: output.display().to_string(),
        total_lines,
        supported_commands,
        unsupported_commands: unsupported_names,
        validated_pages: None,
        changes,
        issues,
    })
}

pub fn commented_test_source(source: &str) -> Result<(String, Vec<UnsupportedCommand>)> {
    let mut unsupported = Vec::new();
    let mut lines = Vec::new();
    let mut in_block_end: Option<&'static str> = None;
    for (index, raw) in source.lines().enumerate() {
        if let Some(end_marker) = in_block_end {
            lines.push(raw.trim_end().to_string());
            let raw_trim = raw.trim().trim_end_matches(';').trim();
            if raw_trim.eq_ignore_ascii_case(end_marker) {
                in_block_end = None;
            }
            continue;
        }
        let line = strip_comment(raw).trim().trim_end_matches(';').trim();
        if line.is_empty() || line.eq_ignore_ascii_case("STAMPALBUM 1") {
            lines.push(raw.to_string());
            continue;
        }
        let head = line
            .split('(')
            .next()
            .unwrap_or(line)
            .trim()
            .to_ascii_uppercase();
        if head == "NATIVE_TEXT_BLOCK_START" {
            in_block_end = Some("NATIVE_TEXT_BLOCK_END");
            lines.push(raw.trim_end().to_string());
            continue;
        }
        let command = command(line, index + 1)?;
        if command
            .name
            .eq_ignore_ascii_case("PAGE_TEXT_PARAGRAPH_START")
        {
            in_block_end = Some("PAGE_TEXT_PARAGRAPH_END");
            lines.push(raw.trim_end().to_string());
            continue;
        }
        if supported(&command.name) {
            lines.push(raw.trim_end().to_string());
        } else {
            unsupported.push(UnsupportedCommand {
                line: index + 1,
                name: command.name,
                source: raw.to_string(),
            });
            lines.push(format!("# NATIVE-TODO: {raw}"));
        }
    }
    Ok((format!("{}\n", lines.join("\n")), unsupported))
}

fn supported(name: &str) -> bool {
    matches!(
        name,
        "ALBUM_PAGES_SIZE"
            | "NATIVE_PAGES_SIZE"
            | "NATIVE_PAGE_SIZE"
            | "ALBUM_AUTHOR"
            | "ALBUM_TITLE"
            | "ALBUM_PAGES_MARGINS"
            | "NATIVE_PAGES_MARGINS"
            | "NATIVE_PAGE_MARGINS"
            | "ALBUM_PAGES_MARGINSE"
            | "NATIVE_PAGES_MARGINSE"
            | "NATIVE_PAGE_MARGINSE"
            | "ALBUM_PAGES_SPACING"
            | "NATIVE_PAGE_SPACING"
            | "NATIVE_PAGES_SPACING"
            | "ALBUM_PAGES_CROP_MARKS"
            | "NATIVE_PAGES_CROP_MARKS"
            | "NATIVE_PAGE_CROP_MARKS"
            | "ALBUM_PAGES_BORDER"
            | "NATIVE_PAGES_BORDER"
            | "NATIVE_PAGE_BORDER"
            | "ALBUM_PAGES_DECORATIVE_BORDER"
            | "NATIVE_PAGE_DECORATIVE_BORDER"
            | "COLOR_ALBUM_DECORATIVE_BORDER"
            | "COLOUR_ALBUM_DECORATIVE_BORDER"
            | "NATIVE_DECORATIVE_BORDER_COLOR"
            | "NATIVE_DECORATIVE_BORDER_COLOUR"
            | "ALBUM_PAGES_TITLE"
            | "ALBUM_PAGES_HEADER"
            | "ALBUM_PAGES_HEADER_NUMBER"
            | "ALBUM_PAGES_HEADER_PAD"
            | "ALBUM_PAGES_FOOTER_PAD"
            | "ALBUM_PAGES_FOOTER_NUMBER"
            | "ALBUM_PAGES_NUMBER"
            | "COLOR_ALBUM_FOOTER"
            | "COLOUR_ALBUM_FOOTER"
            | "ALBUM_PAGES_MARGIN_TXT"
            | "ALBUM_PAGES_MARGIN_TXT_PAD"
            | "COLOR_ALBUM_MARGIN_TXT"
            | "COLOUR_ALBUM_MARGIN_TXT"
            | "COLOR_ALBUM_BORDER"
            | "COLOUR_ALBUM_BORDER"
            | "NATIVE_PAGES_BORDER_COLOUR"
            | "NATIVE_PAGES_BORDER_COLOR"
            | "NATIVE_PAGE_BORDER_COLOUR"
            | "NATIVE_PAGE_BORDER_COLOR"
            | "NATIVE_BORDER_COLOUR"
            | "NATIVE_BORDER_COLOR"
            | "COLOR_ALBUM_HEADER"
            | "COLOUR_ALBUM_HEADER"
            | "COLOR_ALBUM_TITLE"
            | "COLOUR_ALBUM_TITLE"
            | "COLOR_STAMP_BORDER"
            | "COLOUR_STAMP_BORDER"
            | "COLOR_PAGE_TEXT"
            | "COLOUR_PAGE_TEXT"
            | "COLOR_STAMP_TEXT"
            | "COLOUR_STAMP_TEXT"
            | "COLOR_STAMP_HEADING"
            | "COLOUR_STAMP_HEADING"
            | "COLOR_STAMP_BACKGROUND"
            | "COLOUR_STAMP_BACKGROUND"
            | "NATIVE_STAMP_BACKGROUND"
            | "STAMP_BOXES_SIZE_ADJUST"
            | "NATIVE_STAMP_BOX_SIZE_ADJUST_DELTA"
            | "NATIVE_STAMP_AUTO_EXPAND"
            | "STAMP_BORDER_STYLE"
            | "NATIVE_STAMP_BORDER_STYLE"
            | "STAMP_INNER_BORDER"
            | "STAMP_INNER_BORDER_STYLE"
            | "NATIVE_STAMP_INNER_BORDER_STYLE"
            | "COLOR_STAMP_INNER_BORDER"
            | "COLOUR_STAMP_INNER_BORDER"
            | "ALBUM_STAMP_IMG_SETTING"
            | "ALBUM_STAMP_IMG_NEW_SETTING"
            | "ALBUM_STAMP_IMG_NEW_SETTING_PCNT"
            | "ALBUM_STAMP_IMG_ASPECT_RATIO"
            | "ALBUM_STAMP_IMG_GREYSCALE_ON"
            | "ALBUM_STAMP_IMG_GRAYSCALE_OFF"
            | "ALBUM_STAMP_IMG_GREYSCALE_OFF"
            | "ALBUM_STAMP_IMG_GRAYSCALE_ON"
            | "ALBUM_STAMP_IMG_HIDE"
            | "ALBUM_STAMP_IMG_SHOW"
            | "ALBUM_STAMP_SETTINGS_SAVE"
            | "NATIVE_STAMP_SETTINGS_SAVE"
            | "ALBUM_STAMP_SETTINGS_RESTORE"
            | "NATIVE_STAMP_SETTINGS_RESTORE"
            | "PAGE_START"
            | "PAGE_START_VAR"
            | "NATIVE_PAGE_START_VAR"
            | "NATIVE_PAGE_BREAK"
            | "NATIVE_PAGE_START"
            | "PAGE_START_GROUP_BEGIN"
            | "PAGE_START_GROUP_END"
            | "PAGE_VSPACE"
            | "PAGE_RULE_H"
            | "PAGE_COLUMN_START"
            | "PAGE_COLUMN_NEXT"
            | "PAGE_COLUMN_STOP"
            | "NATIVE_PAGE_COLUMN_START"
            | "NATIVE_PAGE_COLUMN_NEXT"
            | "NATIVE_PAGE_COLUMN_STOP"
            | "PAGE_TEXT"
            | "PAGE_TEXT_CENTRE"
            | "PAGE_TEXT_RIGHT"
            | "PAGE_TEXT_PARAGRAPH_START"
            | "PAGE_TEXT_PARAGRAPH_END"
            | "NATIVE_TEXT_BLOCK_START"
            | "NATIVE_TEXT_BLOCK_END"
            | "ROW_START_ES"
            | "ROW_START_FS"
            | "ROW_START_JS"
            | "ROW_ALIGN_TOP"
            | "ROW_ALIGN_MIDDLE"
            | "ROW_ALIGN_BOTTOM"
            | "STAMP_ADD"
            | "STAMP_ADD_IMG"
            | "STAMP_ADD_BLANK"
            | "STAMP_ADD_BLANK_IMG"
            | "STAMP_HEADING_VA"
            | "STAMP_HEADING"
            | "STAMP_HEADING_PADDING"
            | "NATIVE_STAMP_HEADING_PADDING"
            | "STAMP_FOOTER_TXT_ALIGN"
            | "NATIVE_STAMP_FOOTER_TEXT_ALIGN"
            | "STAMP_FOOTER_TXT_PAD"
            | "NATIVE_STAMP_FOOTER_TEXT_PAD"
            | "NATIVE_STAMP_IMAGE_POLICY"
            | "NATIVE_STAMP_IMAGE_ROTATE"
            | "NATIVE_STAMP_IMAGE_LABEL"
            | "NATIVE_STAMP_IMAGE_SIDE_LABEL"
            | "TEXT_LINE_LEADING"
    )
}

fn command(line: &str, source_line: usize) -> Result<Command> {
    let parsed = if line.contains('(') {
        parse_command(line)
    } else {
        parse_command(&format!("{line} ()"))
    };
    let (name, args) = parsed.map_err(|e| format!("Line {source_line}: {e}"))?;
    Ok(Command {
        name,
        args,
        line: source_line,
        invocation_line: None,
    })
}

fn expand_group_line(template: &str, args: &[Argument]) -> Result<String> {
    let mut expanded = String::new();
    let mut rest = template;
    while let Some(index) = rest.find("$$") {
        expanded.push_str(&rest[..index]);
        rest = &rest[index + 2..];
        let digit = rest
            .chars()
            .next()
            .ok_or("Incomplete page-start placeholder")?;
        if !matches!(digit, '1'..='9') {
            return Err("Page-start placeholders must be $$1 through $$9".into());
        }
        let arg = args
            .get(digit as usize - '1' as usize)
            .ok_or_else(|| format!("Missing PAGE_START argument for $${digit}"))?;
        if arg.quoted {
            expanded.push('"');
            for character in arg.value.chars() {
                match character {
                    '"' => expanded.push_str("\\\""),
                    '\\' => expanded.push_str("\\\\"),
                    '\n' => expanded.push_str("\\n"),
                    other => expanded.push(other),
                }
            }
            expanded.push('"');
        } else {
            expanded.push_str(&arg.value);
        }
        rest = &rest[digit.len_utf8()..];
    }
    expanded.push_str(rest);
    Ok(expanded)
}

fn extract_raw_header_options(line: &str, line_number: usize) -> Result<String> {
    let Some(open) = line.find('(') else {
        return Ok(String::new());
    };
    let rest = line[open + 1..].trim();
    let inner = rest.strip_suffix(')').ok_or_else(|| {
        format!("Line {line_number}: NATIVE_TEXT_BLOCK_START options must end with `)`")
    })?;
    Ok(inner.trim().to_string())
}

fn input_commands(source: &str) -> Result<Vec<Command>> {
    let mut commands = Vec::new();
    let mut group: Option<Vec<(usize, String)>> = None;
    let mut group_open = false;
    let mut page_seen = false;
    let mut first_statement_seen = false;
    let mut open_paragraph: Option<(Command, Vec<String>)> = None;
    let mut open_text_block: Option<(usize, String, Vec<String>)> = None;
    let mut continued_line: Option<(usize, String)> = None;
    for (index, raw) in source.lines().enumerate() {
        let line_number = index + 1;
        if let Some((start_line, raw_options, mut body_lines)) = open_text_block.take() {
            let raw_trimmed = raw.trim().trim_end_matches(';').trim();
            if raw_trimmed.eq_ignore_ascii_case("NATIVE_TEXT_BLOCK_END") {
                commands.push(Command {
                    name: "NATIVE_TEXT_BLOCK_START".to_string(),
                    args: vec![
                        Argument {
                            value: raw_options,
                            quoted: false,
                        },
                        Argument {
                            value: body_lines.join("\n"),
                            quoted: true,
                        },
                    ],
                    line: start_line,
                    invocation_line: None,
                });
            } else {
                let line_clean = raw.trim_end();
                if let Some(rest) = line_clean
                    .trim_start()
                    .strip_prefix("\\NATIVE_TEXT_BLOCK_END")
                {
                    body_lines.push(format!("NATIVE_TEXT_BLOCK_END{rest}"));
                } else {
                    body_lines.push(line_clean.to_string());
                }
                open_text_block = Some((start_line, raw_options, body_lines));
            }
            continue;
        }
        if let Some((mut para_cmd, mut body_lines)) = open_paragraph.take() {
            let trimmed = strip_comment(raw).trim().trim_end_matches(';').trim();
            if trimmed.eq_ignore_ascii_case("PAGE_TEXT_PARAGRAPH_END") {
                let mut paragraphs: Vec<String> = Vec::new();
                let mut cur = String::new();
                for bline in &body_lines {
                    let t = bline.trim();
                    if t.is_empty() {
                        if !cur.is_empty() {
                            paragraphs.push(std::mem::take(&mut cur));
                        }
                    } else {
                        if !cur.is_empty() {
                            cur.push(' ');
                        }
                        cur.push_str(t);
                    }
                }
                if !cur.is_empty() {
                    paragraphs.push(cur);
                }
                let joined = paragraphs
                    .join("\n")
                    .replace("\\\"", "\"")
                    .replace("\\n", "\n");
                para_cmd.args.push(Argument {
                    value: joined,
                    quoted: true,
                });
                commands.push(para_cmd);
            } else {
                body_lines.push(raw.trim().to_string());
                open_paragraph = Some((para_cmd, body_lines));
            }
            continue;
        }
        let stripped = strip_comment(raw);
        let (line_number, owned_line) = if let Some((start_line, mut buf)) = continued_line.take() {
            let next_part = stripped.trim();
            if let Some(without_bs) = next_part.strip_suffix('\\') {
                let seg = without_bs.trim_end();
                if buf.ends_with('"') && seg.starts_with('"') {
                    buf.pop();
                    buf.push_str(&seg[1..]);
                } else {
                    if !buf.is_empty() && !seg.is_empty() {
                        buf.push(' ');
                    }
                    buf.push_str(seg);
                }
                continued_line = Some((start_line, buf));
                continue;
            }
            if buf.ends_with('"') && next_part.starts_with('"') {
                buf.pop();
                buf.push_str(&next_part[1..]);
            } else {
                if !buf.is_empty() && !next_part.is_empty() {
                    buf.push(' ');
                }
                buf.push_str(next_part);
            }
            (start_line, buf)
        } else {
            let trimmed_raw = stripped.trim();
            if let Some(without_bs) = trimmed_raw.strip_suffix('\\') {
                continued_line = Some((line_number, without_bs.trim_end().to_string()));
                continue;
            }
            (line_number, trimmed_raw.to_string())
        };
        let line = owned_line.trim().trim_end_matches(';').trim();
        if line.is_empty() {
            continue;
        }
        if !first_statement_seen {
            first_statement_seen = true;
            if line.eq_ignore_ascii_case("STAMPALBUM 1") {
                continue;
            }
            if line
                .split_whitespace()
                .next()
                .is_some_and(|w| w.eq_ignore_ascii_case("STAMPALBUM"))
            {
                return Err(format!(
                    "Line {line_number}: Unsupported version header `{line}`; expected `STAMPALBUM 1`"
                ));
            }
        } else if line
            .split_whitespace()
            .next()
            .is_some_and(|w| w.eq_ignore_ascii_case("STAMPALBUM"))
        {
            return Err(format!(
                "Line {line_number}: `STAMPALBUM 1` version header must appear before any commands"
            ));
        }
        let name = line
            .split('(')
            .next()
            .unwrap_or(line)
            .trim()
            .to_ascii_uppercase();
        let name = name.as_str();
        if !supported(name) {
            return Err(format!(
                "Line {line_number}: Unsupported AlbumEasy command {name}; record it in the plan and comment it out in a test copy"
            ));
        }
        if name == "PAGE_TEXT_PARAGRAPH_START" {
            let c = command(line, line_number)?;
            open_paragraph = Some((c, Vec::new()));
            continue;
        }
        if name == "PAGE_TEXT_PARAGRAPH_END" {
            return Err(format!(
                "Line {line_number}: PAGE_TEXT_PARAGRAPH_END without matching PAGE_TEXT_PARAGRAPH_START"
            ));
        }
        if name == "NATIVE_TEXT_BLOCK_START" {
            let raw_options = extract_raw_header_options(line, line_number)?;
            open_text_block = Some((line_number, raw_options, Vec::new()));
            continue;
        }
        if name == "NATIVE_TEXT_BLOCK_END" {
            return Err(format!(
                "Line {line_number}: NATIVE_TEXT_BLOCK_END without matching NATIVE_TEXT_BLOCK_START"
            ));
        }
        match name {
            "PAGE_START_GROUP_BEGIN" => {
                let c = command(line, line_number)?;
                count(&c, 0, 0).map_err(|error| format!("{}: {error}", c.location()))?;
                if group.is_some() || page_seen {
                    return Err(format!(
                        "Line {line_number}: Define only one PAGE_START group, before all pages; nested groups are not supported"
                    ));
                }
                group = Some(Vec::new());
                group_open = true;
            }
            "PAGE_START_GROUP_END" => {
                let c = command(line, line_number)?;
                count(&c, 0, 0).map_err(|error| format!("{}: {error}", c.location()))?;
                if !group_open {
                    return Err(format!(
                        "Line {line_number}: PAGE_START_GROUP_END has no open group"
                    ));
                }
                group_open = false;
            }
            _ if group_open => {
                if matches!(
                    name,
                    "PAGE_START"
                        | "PAGE_START_VAR"
                        | "NATIVE_PAGE_START_VAR"
                        | "NATIVE_PAGE_BREAK"
                        | "NATIVE_PAGE_START"
                ) {
                    return Err(format!(
                        "Line {line_number}: {name} is not allowed inside its own group"
                    ));
                }
                group
                    .as_mut()
                    .ok_or("Missing page-start group")?
                    .push((line_number, line.to_string()));
            }
            _ => {
                let mut c = command(line, line_number)?;
                if matches!(
                    c.name.to_uppercase().as_str(),
                    "PAGE_START"
                        | "PAGE_START_VAR"
                        | "NATIVE_PAGE_START_VAR"
                        | "NATIVE_PAGE_BREAK"
                        | "NATIVE_PAGE_START"
                ) {
                    let spacing_count = if matches!(
                        c.name.to_uppercase().as_str(),
                        "PAGE_START_VAR" | "NATIVE_PAGE_START_VAR"
                    ) || (matches!(
                        c.name.to_uppercase().as_str(),
                        "NATIVE_PAGE_BREAK" | "NATIVE_PAGE_START"
                    ) && c.args.len() >= 2
                        && n(&c, 0).is_ok()
                        && n(&c, 1).is_ok())
                    {
                        2
                    } else {
                        0
                    };
                    count(&c, spacing_count, spacing_count + 9)
                        .map_err(|error| format!("{}: {error}", c.location()))?;
                    if spacing_count == 2 {
                        let spacing = (|| Spacing::parse(&[n(&c, 0)?, n(&c, 1)?]))();
                        spacing
                            .map_err(|error| format!("{} ({}): {error}", c.location(), c.name))?;
                    }
                    if group.is_none() && c.args.len() > spacing_count {
                        return Err(format!(
                            "Line {line_number}: {} group arguments require a PAGE_START group",
                            c.name
                        ));
                    }
                    page_seen = true;
                    let args = c.args.split_off(spacing_count);
                    commands.push(c);
                    if let Some(group) = &group {
                        for (origin, template) in group {
                            let context = |error| {
                                format!(
                                    "Line {origin} (page-start group invoked at line {line_number}): {error}"
                                )
                            };
                            let expanded = expand_group_line(template, &args).map_err(&context)?;
                            let mut c = command(&expanded, *origin).map_err(&context)?;
                            c.invocation_line = Some(line_number);
                            commands.push(c);
                        }
                    }
                } else {
                    commands.push(c);
                }
            }
        }
    }
    if let Some((start_line, _)) = continued_line {
        return Err(format!(
            "Line {start_line}: Unterminated backslash line continuation"
        ));
    }
    if let Some((start_line, _, _)) = open_text_block {
        return Err(format!(
            "Line {start_line}: Unclosed NATIVE_TEXT_BLOCK_START: expected NATIVE_TEXT_BLOCK_END"
        ));
    }
    if let Some((para_cmd, _)) = open_paragraph {
        return Err(format!(
            "{}: Unclosed PAGE_TEXT_PARAGRAPH_START: expected PAGE_TEXT_PARAGRAPH_END",
            para_cmd.location()
        ));
    }
    if group_open {
        return Err("Unclosed PAGE_START_GROUP_BEGIN: expected PAGE_START_GROUP_END".into());
    }
    Ok(commands)
}

fn count(c: &Command, min: usize, max: usize) -> Result<()> {
    if !(min..=max).contains(&c.args.len()) {
        return Err(format!("{} expects {min}..{max} arguments", c.name));
    }
    Ok(())
}

fn n(c: &Command, index: usize) -> Result<f64> {
    number(
        c.args.get(index).ok_or("Missing numeric argument")?,
        &c.name,
        index + 1,
    )
}

fn text(c: &Command, index: usize) -> Result<&str> {
    let arg = c.args.get(index).ok_or("Missing text argument")?;
    if !arg.quoted {
        return Err(format!("{} argument {} must be quoted", c.name, index + 1));
    }
    Ok(&arg.value)
}

fn flag(c: &Command, index: usize) -> Result<bool> {
    let arg = c.args.get(index).ok_or("Missing boolean argument")?;
    if arg.quoted {
        return Err("Boolean arguments must not be quoted".into());
    }
    match arg.value.to_ascii_lowercase().as_str() {
        "true" => Ok(true),
        "false" => Ok(false),
        _ => Err("Expected True or False".into()),
    }
}

struct StampImageOverload {
    no_frame: bool,
    inside_text: Option<String>,
    image_horizontal_offset_mm: f64,
    image_vertical_offset_mm: f64,
    text_horizontal_offset_mm: f64,
    text_vertical_offset_mm: f64,
}

fn stamp_image_overload(c: &Command) -> Result<StampImageOverload> {
    let (combined, no_frame, horizontal_offsets) = match c.args.len() {
        6 => (false, false, false),
        7 => (false, true, false),
        9 => (true, false, false),
        10 => (true, true, false),
        11 => (true, false, true),
        12 => (true, true, true),
        _ => {
            return Err(
                "STAMP_ADD_IMG expects the basic form or a documented combined overload".into(),
            );
        }
    };
    if no_frame {
        let index = c.args.len() - 1;
        if c.args[index].quoted || c.args[index].value != "NO_FRAME" {
            return Err("Optional STAMP_ADD_IMG suffix must be unquoted NO_FRAME".into());
        }
    }
    if !combined {
        return Ok(StampImageOverload {
            no_frame,
            inside_text: None,
            image_horizontal_offset_mm: 0.0,
            image_vertical_offset_mm: 0.0,
            text_horizontal_offset_mm: 0.0,
            text_vertical_offset_mm: 0.0,
        });
    }
    let inside_text = text(c, 6)?.to_string();
    let image_vertical_offset_mm = n(c, 7)?;
    let text_vertical_offset_mm = n(c, 8)?;
    let (image_horizontal_offset_mm, text_horizontal_offset_mm) = if horizontal_offsets {
        (n(c, 9)?, n(c, 10)?)
    } else {
        (0.0, 0.0)
    };
    Ok(StampImageOverload {
        no_frame,
        inside_text: Some(inside_text),
        image_horizontal_offset_mm,
        image_vertical_offset_mm,
        text_horizontal_offset_mm,
        text_vertical_offset_mm,
    })
}

struct Item {
    width: f64,
    height: f64,
    image: Option<PathBuf>,
    options: StampImageOptions,
    captions: Vec<Option<MeasuredText>>,
    raw_captions: Vec<Option<MeasuredText>>,
    policy_wrap_width_mm: Option<f64>,
    footer_alignment: FooterTextAlignment,
    footer_padding_mm: f64,
    heading: Option<StampHeading>,
    raw_heading: Option<MeasuredText>,
    frame: bool,
    outer_style: BorderStyleState,
    background: Option<NamedColour>,
    border_colour: NamedColour,
    text_colour: NamedColour,
    inner_border: Option<StampInnerBorder>,
    inside_text: Option<MeasuredText>,
    inside_text_colour: Option<NamedColour>,
    center_inside_text_vertically: bool,
    image_horizontal_offset_mm: f64,
    image_vertical_offset_mm: f64,
    text_horizontal_offset_mm: f64,
    text_vertical_offset_mm: f64,
    labels: Option<StampImageLabels>,
    auto_expand: bool,
}

fn height(t: &MeasuredText) -> f64 {
    t.ascent_mm + t.descent_mm + (t.lines.len() - 1) as f64 * t.line_advance_mm
}

fn positioned(
    t: MeasuredText,
    left: f64,
    top: f64,
    width: f64,
    align: usize,
    colour: NamedColour,
) -> PositionedStampText {
    let lines = t
        .lines
        .iter()
        .enumerate()
        .map(|(index, line)| PositionedTextLine {
            text: line.text.clone(),
            left_mm: match align {
                0 => left,
                2 => left + width - line.width_mm,
                _ => left + (width - line.width_mm) / 2.0,
            },
            baseline_mm: top - t.ascent_mm - index as f64 * t.line_advance_mm,
            width_mm: line.width_mm,
        })
        .collect();
    let bounds = Bounds {
        left,
        right: left + width,
        top,
        bottom: top - height(&t),
    };
    PositionedStampText {
        measured: t,
        colour,
        lines,
        bounds,
    }
}

fn position_inside_text(
    measured: MeasuredText,
    frame: Bounds,
    horizontal_offset_mm: f64,
    vertical_offset_mm: f64,
    colour: NamedColour,
) -> Result<PositionedStampText> {
    let first = measured
        .lines
        .first()
        .ok_or("Inside text has no measured lines")?;
    let text_height = height(&measured);
    let centre_x = (frame.left + frame.right) / 2.0 + horizontal_offset_mm;
    let top = frame.top - vertical_offset_mm;
    let first_left = centre_x - first.width_mm / 2.0;
    let align_subsequent_to_first = horizontal_offset_mm != 0.0;
    let lines = measured
        .lines
        .iter()
        .enumerate()
        .map(|(index, line)| PositionedTextLine {
            text: line.text.clone(),
            left_mm: if align_subsequent_to_first {
                first_left
            } else {
                centre_x - line.width_mm / 2.0
            },
            baseline_mm: top - measured.ascent_mm - index as f64 * measured.line_advance_mm,
            width_mm: line.width_mm,
        })
        .collect::<Vec<_>>();
    let left = lines
        .iter()
        .map(|line| line.left_mm)
        .fold(f64::INFINITY, f64::min);
    let right = lines
        .iter()
        .map(|line| line.left_mm + line.width_mm)
        .fold(f64::NEG_INFINITY, f64::max);
    let bottom = top - text_height;
    if ![left, right, bottom, top]
        .iter()
        .all(|value| value.is_finite() && mm_to_points(*value).is_finite())
        || lines.iter().any(|line| {
            !line.baseline_mm.is_finite()
                || !mm_to_points(line.baseline_mm).is_finite()
                || !line.width_mm.is_finite()
                || !mm_to_points(line.width_mm).is_finite()
        })
    {
        return Err("STAMP_ADD_IMG inside-text offsets exceed native PDF coordinates".into());
    }
    Ok(PositionedStampText {
        measured,
        colour,
        lines,
        bounds: Bounds {
            left,
            right,
            bottom,
            top,
        },
    })
}

#[derive(Clone, Copy, Debug)]
enum RowMode {
    EqualSpace,
    FixedSpace(f64),
    Justified,
}

struct Row {
    font: String,
    size: f64,
    border: f64,
    mode: RowMode,
    alignment: RowAlignment,
    items: Vec<Item>,
    vertical: VerticalAlignment,
}

fn estimate_side_label_reserve_mm(
    opt: Option<&StampSideLabelSettings>,
    wrap_width_mm: Option<f64>,
    page_w: f64,
) -> f64 {
    let Some(side) = opt else {
        return 0.0;
    };
    let side_gap = super::stamp_image::STAMP_IMAGE_LABEL_GAP_MM;
    let cap_w = wrap_width_mm.unwrap_or(28.0).min(page_w * 0.28).max(4.0);
    let measured_w = MeasuredText::new(&side.font, side.size_pt.unwrap_or(6.0), &side.text)
        .map(|m| m.lines.iter().map(|l| l.width_mm).fold(0.0, f64::max))
        .unwrap_or(cap_w);
    measured_w.min(cap_w) + side_gap + 1.0
}

/// Evaluates each stamp in `row` as a self-contained assembled unit (physical stamp
/// image + inside Above/Below labels + inner border/padding + outside Left/Right side
/// labels + heading + caption). Whenever a stamp's inside labels exceed its standard
/// box OR `item.auto_expand` is explicitly enabled, the box automatically expands up
/// to the usable page frame while keeping the stamp image at its true physical size.
///
/// Returns a per-item boolean vector indicating which items were assembled/expanded.
fn assemble_row_items(
    row: &mut Row,
    page_layout: &super::document::PageLayout,
    current_top: f64,
    page_has_frames: bool,
) -> Vec<bool> {
    let page_w = page_layout.content_bounds.right - page_layout.content_bounds.left;
    let page_h = page_layout.content_bounds.top - page_layout.content_bounds.bottom;
    let remaining_h = (current_top - page_layout.content_bounds.bottom).max(0.0);
    // When this row is the very first stamp row on a page (only a compact title/series
    // header above it), fit oversized vertical frames into the remaining height so we
    // never leave an orphaned header-only page before an overflow page.
    let vertical_budget_h = if !page_has_frames && remaining_h >= page_h * 0.72 {
        remaining_h
    } else {
        page_h
    };
    let side_gap = super::stamp_image::STAMP_IMAGE_LABEL_GAP_MM;
    let mut expanded = vec![false; row.items.len()];

    let row_max_above = row
        .items
        .iter()
        .filter_map(|item| item.heading.as_ref())
        .map(|h| {
            h.measured.ascent_mm
                + h.measured.lines.len().saturating_sub(1) as f64 * h.measured.line_advance_mm
                + h.gap_mm
        })
        .fold(0.0, f64::max);

    for (idx, item) in row.items.iter_mut().enumerate() {
        let has_inside_labels = item
            .labels
            .as_ref()
            .is_some_and(|l| l.above.is_some() || l.below.is_some());
        let heading_above = item
            .heading
            .as_ref()
            .map(|h| {
                h.measured.ascent_mm
                    + h.measured.lines.len().saturating_sub(1) as f64 * h.measured.line_advance_mm
                    + h.gap_mm
            })
            .unwrap_or(0.0);
        let shared_heading_above = match item.heading.as_ref() {
            Some(h) if h.mode == HeadingMode::Local => heading_above,
            _ => row_max_above,
        };
        let caption_below = item
            .captions
            .iter()
            .flatten()
            .map(|caption| (height(caption) + 0.5 + item.footer_padding_mm).max(0.0))
            .fold(0.0, f64::max);
        let is_rotated =
            super::stamp_style::normalize_rotation_deg(item.options.rotation_deg).is_some();
        let rotated_exceeds_page = is_rotated
            && ((shared_heading_above + item.height + caption_below) > vertical_budget_h - 0.5
                || item.width > page_w - 0.5);
        if !item.auto_expand && !has_inside_labels && !rotated_exceeds_page {
            continue;
        }

        let orig_w = item.width;
        let orig_h = item.height;
        let inner_edge_inset = item
            .inner_border
            .and_then(|inner| inner.inner_edge_inset_mm(row.border))
            .unwrap_or(0.0);
        let (opt_pad_h, opt_pad_v) = match item.options.padding_unit {
            ImagePaddingUnit::Millimetres => (
                item.options.padding_horizontal,
                item.options.padding_vertical,
            ),
            ImagePaddingUnit::Percent => (
                orig_w * item.options.padding_horizontal / 100.0,
                orig_h * item.options.padding_vertical / 100.0,
            ),
        };
        let cap_w = (orig_w - 2.0 * opt_pad_h).max(5.0);
        let cap_h = (orig_h - 2.0 * opt_pad_v).max(5.0);

        let inner_inset = if inner_edge_inset > 0.0 {
            inner_edge_inset + 0.4
        } else {
            0.0
        };
        let label_inset_h = inner_inset.max(opt_pad_h.min(0.7));
        let label_inset_v = inner_inset.max(opt_pad_v.min(0.7));

        let orig_slot_w = (orig_w - 2.0 * label_inset_h).max(2.0);
        let mut orig_above_reserve = 0.0_f64;
        let mut orig_below_reserve = 0.0_f64;
        if let Some(labels) = item.labels.as_ref() {
            if let Some(above) = labels.above.as_ref()
                && let Ok(m) = super::stamp_image::measure_wrapped_label(above, orig_slot_w)
            {
                orig_above_reserve = super::stamp_image::measured_text_height_mm(&m) + side_gap;
            }
            if let Some(below) = labels.below.as_ref()
                && let Ok(m) = super::stamp_image::measure_wrapped_label(below, orig_slot_w)
            {
                orig_below_reserve = super::stamp_image::measured_text_height_mm(&m) + side_gap;
            }
        }

        let inner_avail_h = (orig_h - 2.0 * label_inset_v).max(0.0);
        let min_preserved_img_h = if item.image.is_some() {
            (cap_h * 0.65).max(6.0).min(inner_avail_h)
        } else {
            0.0
        };
        let total_orig_reserve = orig_above_reserve + orig_below_reserve;
        let inside_labels_need_expand = total_orig_reserve > 0.0
            && total_orig_reserve > (inner_avail_h - min_preserved_img_h).max(0.0) + 1e-6;

        if !item.auto_expand && !inside_labels_need_expand && !rotated_exceeds_page {
            continue;
        }

        let (left_reserve, right_reserve) = if let Some(labels) = item.labels.as_ref() {
            let l =
                estimate_side_label_reserve_mm(labels.left.as_ref(), labels.wrap_width_mm, page_w);
            let r =
                estimate_side_label_reserve_mm(labels.right.as_ref(), labels.wrap_width_mm, page_w);
            let max_sides = (page_w - orig_w.min(page_w)).max(0.0);
            if l + r > max_sides && (l + r) > 1e-6 {
                let s = max_sides / (l + r);
                (l * s, r * s)
            } else {
                (l, r)
            }
        } else {
            (0.0, 0.0)
        };
        let max_box_w = (page_w - left_reserve - right_reserve)
            .max(orig_w.min(page_w))
            .min(page_w);

        let mut natural_label_w = 0.0_f64;
        if let Some(labels) = item.labels.as_ref() {
            for opt in [labels.above.as_ref(), labels.below.as_ref()]
                .into_iter()
                .flatten()
            {
                if let Ok(m) = MeasuredText::new(&opt.font, opt.size_pt, &opt.text) {
                    let mw = m.lines.iter().map(|l| l.width_mm).fold(0.0, f64::max);
                    natural_label_w = natural_label_w.max(mw);
                }
            }
        }
        let target_w = if natural_label_w > orig_w - 2.0 * label_inset_h {
            (natural_label_w + 2.0 * label_inset_h + 2.0).clamp(orig_w.min(max_box_w), max_box_w)
        } else {
            orig_w.min(max_box_w)
        };

        let slot_w = (target_w - 2.0 * label_inset_h).max(2.0);
        let mut above_reserve = 0.0_f64;
        let mut below_reserve = 0.0_f64;
        if let Some(labels) = item.labels.as_ref() {
            if let Some(above) = labels.above.as_ref()
                && let Ok(m) = super::stamp_image::measure_wrapped_label(above, slot_w)
            {
                above_reserve = super::stamp_image::measured_text_height_mm(&m) + side_gap;
            }
            if let Some(below) = labels.below.as_ref()
                && let Ok(m) = super::stamp_image::measure_wrapped_label(below, slot_w)
            {
                below_reserve = super::stamp_image::measured_text_height_mm(&m) + side_gap;
            }
        }

        let min_for_labels = if !has_inside_labels {
            0.0
        } else if item.image.is_some() {
            cap_h + 2.0 * label_inset_v + above_reserve + below_reserve + 2.0
        } else {
            2.0 * label_inset_v + above_reserve + below_reserve + 4.0
        };
        // Never allow the frame height plus its heading and caption to exceed the usable
        // vertical page budget (fixes tall rotated panes and large box_size_adjust deltas).
        let max_box_h = (vertical_budget_h - heading_above - caption_below - 2.0).max(16.0);
        let mut final_w = target_w;
        let mut final_h = orig_h.max(min_for_labels).min(max_box_h);
        let mut final_cap_w = cap_w;
        let mut final_cap_h = cap_h;
        if !has_inside_labels && orig_w > 0.0 && orig_h > 0.0 {
            let scale_w = max_box_w / orig_w;
            let scale_h = max_box_h / orig_h;
            let scale = scale_w.min(scale_h).min(1.0);
            if scale < 1.0 - 1e-4 {
                final_w = (orig_w * scale).max(1.0).min(max_box_w);
                final_h = (orig_h * scale).max(1.0).min(max_box_h);
                let (eff_pad_h, eff_pad_v) = match item.options.padding_unit {
                    ImagePaddingUnit::Millimetres => (
                        item.options.padding_horizontal,
                        item.options.padding_vertical,
                    ),
                    ImagePaddingUnit::Percent => (
                        final_w * item.options.padding_horizontal / 100.0,
                        final_h * item.options.padding_vertical / 100.0,
                    ),
                };
                final_cap_w = (final_w - 2.0 * eff_pad_h).max(1.0).min(cap_w * scale);
                final_cap_h = (final_h - 2.0 * eff_pad_v).max(1.0).min(cap_h * scale);
                log::warn!(
                    "Native PDF: oversized stamp box ({:.1}x{:.1} mm + {:.1} mm heading/caption) exceeded usable page area ({:.1}x{:.1} mm); proportionally auto-fitted box to {:.1}x{:.1} mm.",
                    orig_w,
                    orig_h,
                    heading_above + caption_below,
                    max_box_w,
                    vertical_budget_h,
                    final_w,
                    final_h
                );
            } else {
                final_w = orig_w;
                final_h = orig_h;
            }
        } else if (final_h < orig_h - 0.1 || final_w < orig_w - 0.1) && orig_w > 0.0 && orig_h > 0.0
        {
            let scale = (final_w / orig_w).min(final_h / orig_h).clamp(0.1, 1.0);
            let (eff_pad_h, eff_pad_v) = match item.options.padding_unit {
                ImagePaddingUnit::Millimetres => (
                    item.options.padding_horizontal,
                    item.options.padding_vertical,
                ),
                ImagePaddingUnit::Percent => (
                    final_w * item.options.padding_horizontal / 100.0,
                    final_h * item.options.padding_vertical / 100.0,
                ),
            };
            final_cap_h = (final_h - 2.0 * eff_pad_v).max(1.0).min(cap_h * scale);
            final_cap_w = (final_w - 2.0 * eff_pad_h).max(1.0).min(cap_w * scale);
            log::warn!(
                "Native PDF: tall/wide labeled stamp box ({:.1}x{:.1} mm + {:.1} mm heading/caption) exceeded usable page area ({:.1}x{:.1} mm); auto-fitted box to {:.1}x{:.1} mm.",
                orig_w,
                orig_h,
                heading_above + caption_below,
                max_box_w,
                vertical_budget_h,
                final_w,
                final_h
            );
        }

        item.width = final_w;
        item.height = final_h;
        if let Some(labels) = item.labels.as_mut() {
            labels.max_image_size_mm = Some((final_cap_w, final_cap_h));
            labels.clamp_to_page_bounds = true;
        }
        expanded[idx] = true;
    }

    // Also isolate any stamp in a multi-stamp row whose Left/Right side labels would
    // collide with a neighboring stamp in the row's spacing mode, or whose rotated
    // dimensions pushed the multi-stamp row past the usable page width.
    let count = row.items.len();
    if count > 1 {
        let sum_w: f64 = row.items.iter().map(|i| i.width).sum();
        let min_gap = match row.mode {
            RowMode::FixedSpace(g) => g.max(0.0),
            RowMode::EqualSpace | RowMode::Justified => 0.0,
        };
        if sum_w + min_gap * (count - 1) as f64 > page_w + 1e-6 {
            for (idx, item) in row.items.iter().enumerate() {
                if super::stamp_style::normalize_rotation_deg(item.options.rotation_deg).is_some() {
                    expanded[idx] = true;
                }
            }
        }
        let est_gap = match row.mode {
            RowMode::EqualSpace => ((page_w - sum_w) / (count + 1) as f64).max(0.0),
            RowMode::FixedSpace(g) => g.max(0.0),
            RowMode::Justified => ((page_w - sum_w) / (count - 1) as f64).max(0.0),
        };
        let side_reserves: Vec<(f64, f64)> = row
            .items
            .iter()
            .map(|item| {
                item.labels
                    .as_ref()
                    .map(|l| {
                        (
                            estimate_side_label_reserve_mm(
                                l.left.as_ref(),
                                l.wrap_width_mm,
                                page_w,
                            ),
                            estimate_side_label_reserve_mm(
                                l.right.as_ref(),
                                l.wrap_width_mm,
                                page_w,
                            ),
                        )
                    })
                    .unwrap_or((0.0, 0.0))
            })
            .collect();
        for idx in 0..count {
            let (l_need, r_need) = side_reserves[idx];
            if l_need <= 0.0 && r_need <= 0.0 {
                continue;
            }
            let collides_left = idx > 0 && (l_need + side_reserves[idx - 1].1) > est_gap + 0.5;
            let collides_right =
                idx + 1 < count && (r_need + side_reserves[idx + 1].0) > est_gap + 0.5;
            if collides_left || collides_right {
                expanded[idx] = true;
            }
        }
    }

    expanded
}

fn estimate_row_vertical_span(row: &Row) -> f64 {
    let max_height = row.items.iter().map(|item| item.height).fold(0.0, f64::max);
    let max_above = row
        .items
        .iter()
        .filter_map(|item| item.heading.as_ref())
        .map(|h| {
            h.measured.ascent_mm
                + h.measured.lines.len().saturating_sub(1) as f64 * h.measured.line_advance_mm
                + h.gap_mm
        })
        .fold(0.0, f64::max);
    let align_factor = match row.vertical {
        VerticalAlignment::Top => 0.0,
        VerticalAlignment::Middle => 0.5,
        VerticalAlignment::Bottom => 1.0,
    };
    row.items
        .iter()
        .map(|item| {
            let shift = (max_height - item.height) * align_factor;
            let above = match item.heading.as_ref() {
                Some(h) if h.mode == HeadingMode::Local => {
                    h.measured.ascent_mm
                        + h.measured.lines.len().saturating_sub(1) as f64
                            * h.measured.line_advance_mm
                        + h.gap_mm
                }
                _ => max_above,
            };
            let caption_below = item
                .captions
                .iter()
                .flatten()
                .map(|caption| (height(caption) + 0.5 + item.footer_padding_mm).max(0.0))
                .fold(0.0, f64::max);
            let frame_span = above + shift + item.height + caption_below;
            let heading_span = item
                .heading
                .as_ref()
                .map(|h| {
                    let heading_shift = if h.mode == HeadingMode::Local {
                        shift
                    } else {
                        0.0
                    };
                    heading_shift
                        + h.measured.ascent_mm
                        + h.measured.descent_mm
                        + h.measured.lines.len().saturating_sub(1) as f64
                            * h.measured.line_advance_mm
                })
                .unwrap_or(0.0);
            frame_span.max(heading_span)
        })
        .fold(0.0, f64::max)
}

#[derive(Debug, Clone, Copy)]
struct ColumnModeState {
    active_col: u8,
    left_bounds: Bounds,
    right_bounds: Bounds,
    start_y: f64,
    left_bottom_y: f64,
    start_page_index: usize,
}

impl ColumnModeState {
    fn active_bounds(&self) -> Bounds {
        if self.active_col == 0 {
            self.left_bounds
        } else {
            self.right_bounds
        }
    }
}

fn active_bounds_for_page(page: &ImportedPdfPage, column_mode: Option<ColumnModeState>) -> Bounds {
    column_mode
        .map(|col| col.active_bounds())
        .unwrap_or(page.layout.content_bounds)
}

fn parse_column_start_bounds(
    c: &Command,
    full_bounds: Bounds,
    default_outer_pad: f64,
) -> Result<(Bounds, Bounds)> {
    count(c, 0, 5)?;
    let (left_pct, outer_l, inner_l, inner_r, outer_r) = match c.args.len() {
        0 => (50.0, default_outer_pad, 2.0, 2.0, default_outer_pad),
        1 => {
            let v0 = n(c, 0)?;
            if !v0.is_finite() || v0 < 0.0 {
                return Err("PAGE_COLUMN_START parameter must be nonnegative".into());
            }
            if v0 <= 10.0 {
                // Legacy AlbumEasy 4.2.1 single-argument center-gap padding (mm)
                (50.0, default_outer_pad, v0, v0, default_outer_pad)
            } else {
                // AlbumEasy 4.5.0 left-column width percentage
                (v0, default_outer_pad, 2.0, 2.0, default_outer_pad)
            }
        }
        2 => {
            let lp = n(c, 0)?;
            let ol = n(c, 1)?;
            (lp, ol, 0.0, 0.0, ol)
        }
        3 => {
            let lp = n(c, 0)?;
            let ol = n(c, 1)?;
            let il = n(c, 2)?;
            (lp, ol, il, il, ol)
        }
        4 => {
            let lp = n(c, 0)?;
            let ol = n(c, 1)?;
            let il = n(c, 2)?;
            let ir = n(c, 3)?;
            (lp, ol, il, ir, ol)
        }
        _ => (n(c, 0)?, n(c, 1)?, n(c, 2)?, n(c, 3)?, n(c, 4)?),
    };
    if !left_pct.is_finite() || left_pct <= 5.0 || left_pct >= 95.0 {
        return Err("PAGE_COLUMN_START left width percentage must be between 5 and 95".into());
    }
    for pad in [outer_l, inner_l, inner_r, outer_r] {
        if !pad.is_finite() || pad < 0.0 {
            return Err("PAGE_COLUMN_START padding values must be nonnegative".into());
        }
    }
    let total_w = full_bounds.right - full_bounds.left;
    let split_x = full_bounds.left + total_w * (left_pct / 100.0);
    let left_bounds = Bounds {
        left: full_bounds.left + outer_l,
        right: split_x - inner_l,
        bottom: full_bounds.bottom,
        top: full_bounds.top,
    };
    let right_bounds = Bounds {
        left: split_x + inner_r,
        right: full_bounds.right - outer_r,
        bottom: full_bounds.bottom,
        top: full_bounds.top,
    };
    if left_bounds.right - left_bounds.left <= 2.0 || right_bounds.right - right_bounds.left <= 2.0
    {
        return Err("PAGE_COLUMN_START padding leaves no usable column width".into());
    }
    Ok((left_bounds, right_bounds))
}

fn flush_onto_pages(
    row: &mut Option<Row>,
    pages: &mut Vec<ImportedPdfPage>,
    top: &mut f64,
    page_settings: &PageSettings,
    total: usize,
    generation_date: Option<chrono::NaiveDate>,
    bounds_override: Option<Bounds>,
) -> Result<()> {
    let Some(mut active_row) = row.take() else {
        return Ok(());
    };
    if active_row.items.is_empty() {
        return Ok(());
    }

    let expanded = if let Some(current_page) = pages.last() {
        let mut effective_layout = current_page.layout.clone();
        if let Some(b) = bounds_override {
            effective_layout.content_bounds = b;
        }
        assemble_row_items(
            &mut active_row,
            &effective_layout,
            *top,
            !current_page.frames.is_empty(),
        )
    } else {
        vec![false; active_row.items.len()]
    };

    // Treat every auto-expanded / showcase stamp as a single self-contained assembled
    // unit placed cleanly on its own centered sub-row so it never collides with neighbors
    // or overflows the row width.
    let any_expanded = expanded.iter().any(|&flag| flag);
    let was_split = any_expanded && active_row.items.len() > 1;
    let sub_rows: Vec<(Row, bool)> = if was_split {
        let mut out = Vec::new();
        let mut pending_normal: Vec<Item> = Vec::new();
        let font = active_row.font;
        let size = active_row.size;
        let border = active_row.border;
        let mode = active_row.mode;
        let alignment = active_row.alignment;
        let vertical = active_row.vertical;
        for (item, is_exp) in active_row.items.into_iter().zip(expanded) {
            if is_exp {
                if !pending_normal.is_empty() {
                    out.push((
                        Row {
                            font: font.clone(),
                            size,
                            border,
                            mode,
                            alignment,
                            items: std::mem::take(&mut pending_normal),
                            vertical,
                        },
                        false,
                    ));
                }
                out.push((
                    Row {
                        font: font.clone(),
                        size,
                        border,
                        mode,
                        alignment: RowAlignment::Center,
                        items: vec![item],
                        vertical,
                    },
                    true,
                ));
            } else {
                pending_normal.push(item);
            }
        }
        if !pending_normal.is_empty() {
            out.push((
                Row {
                    font,
                    size,
                    border,
                    mode,
                    alignment,
                    items: pending_normal,
                    vertical,
                },
                false,
            ));
        }
        out
    } else {
        vec![(active_row, any_expanded)]
    };

    for (sub_row, is_assembled) in sub_rows {
        let any_rotated = sub_row
            .items
            .iter()
            .any(|i| super::stamp_style::normalize_rotation_deg(i.options.rotation_deg).is_some());
        let row_has_native_override = is_assembled || was_split || any_rotated;
        if let Some(current_page) = pages.last()
            && (row_has_native_override || current_page.had_native_flow_override)
        {
            let needed_h = estimate_row_vertical_span(&sub_row);
            let remaining_h = *top - current_page.layout.content_bounds.bottom;
            let at_page_top = *top >= current_page.layout.content_bounds.top - 1.0;
            if needed_h > remaining_h - 0.5 && !at_page_top {
                let new_page_num = pages.len() + 1;
                let layout = page_settings.resolve_with_context(
                    new_page_num,
                    total.max(new_page_num),
                    generation_date,
                )?;
                *top = layout.content_bounds.top;
                pages.push(ImportedPdfPage {
                    settings: page_settings.clone(),
                    layout,
                    images: Vec::new(),
                    text: Vec::new(),
                    frames: Vec::new(),
                    backgrounds: Vec::new(),
                    inner_borders: Vec::new(),
                    rules: Vec::new(),
                    had_native_flow_override: false,
                });
            }
        }
        let Some(page) = pages.last_mut() else {
            return Err("Row requires PAGE_START".into());
        };
        if row_has_native_override {
            page.had_native_flow_override = true;
        }
        let mut wrapped = Some(sub_row);
        flush(
            &mut wrapped,
            page,
            top,
            page_settings.spacing().vertical_mm(),
            bounds_override,
        )?;
    }
    Ok(())
}

fn flush(
    row: &mut Option<Row>,
    page: &mut ImportedPdfPage,
    top: &mut f64,
    spacing: f64,
    bounds_override: Option<Bounds>,
) -> Result<()> {
    let Some(mut row) = row.take() else {
        return Ok(());
    };
    if row.items.is_empty() {
        return Ok(());
    }
    let active_bounds = bounds_override.unwrap_or(page.layout.content_bounds);
    let available = active_bounds.right - active_bounds.left;
    if row.items.len() == 1 && row.items[0].width > available + 1e-6 && available > 1.0 {
        let orig_w = row.items[0].width;
        let orig_h = row.items[0].height;
        let scale = available / orig_w;
        row.items[0].width = available;
        row.items[0].height = (orig_h * scale).max(1.0);
        log::warn!(
            "Native PDF: oversized single stamp box ({:.1}x{:.1} mm) exceeded usable page width ({:.1} mm); scaled proportionally to {:.1}x{:.1} mm to fit. To print at full 1:1 size, use wider/landscape paper or edit the stamp dimensions.",
            orig_w,
            orig_h,
            available,
            row.items[0].width,
            row.items[0].height
        );
    }
    let sum: f64 = row.items.iter().map(|i| i.width).sum();
    let count = row.items.len();
    let (gap, left) = match row.mode {
        RowMode::EqualSpace => {
            let g = (available - sum) / (count + 1) as f64;
            let used = sum + g * (count - 1) as f64;
            if g < 0.0 || used > available + 1e-6 {
                return Err(
                    "Imported AlbumEasy row exceeds the page width; split the row explicitly"
                        .into(),
                );
            }
            let start = match row.alignment {
                RowAlignment::Left => active_bounds.left,
                RowAlignment::Right => active_bounds.right - used,
                RowAlignment::Center | RowAlignment::Justified => {
                    active_bounds.left + (available - used) / 2.0
                }
            };
            (g, start)
        }
        RowMode::FixedSpace(g) => {
            let used = sum + g * (count - 1) as f64;
            if g < 0.0 || used > available + 1e-6 {
                return Err(
                    "Imported AlbumEasy row exceeds the page width; split the row explicitly"
                        .into(),
                );
            }
            let start = match row.alignment {
                RowAlignment::Left => active_bounds.left,
                RowAlignment::Right => active_bounds.right - used,
                RowAlignment::Justified if count > 1 => {
                    let jg = (available - sum) / (count - 1) as f64;
                    return flush_with_gap(
                        row,
                        page,
                        top,
                        spacing,
                        jg,
                        active_bounds.left,
                        active_bounds,
                    );
                }
                RowAlignment::Center | RowAlignment::Justified => {
                    active_bounds.left + (available - used) / 2.0
                }
            };
            (g, start)
        }
        RowMode::Justified => {
            if sum > available + 1e-6 {
                return Err(
                    "Imported AlbumEasy row exceeds the page width; split the row explicitly"
                        .into(),
                );
            }
            if count == 1 {
                (0.0, active_bounds.left + (available - sum) / 2.0)
            } else {
                let g = (available - sum) / (count - 1) as f64;
                (g, active_bounds.left)
            }
        }
    };
    let left = if row.items.len() == 1
        && let Some(labels) = row.items[0].labels.as_ref()
        && labels.clamp_to_page_bounds
        && (labels.left.is_some() || labels.right.is_some())
    {
        let left_need =
            estimate_side_label_reserve_mm(labels.left.as_ref(), labels.wrap_width_mm, available);
        let right_need =
            estimate_side_label_reserve_mm(labels.right.as_ref(), labels.wrap_width_mm, available);
        let item_w = row.items[0].width;
        let avail_left = left - active_bounds.left;
        let avail_right = active_bounds.right - (left + item_w);
        if avail_left < left_need - 0.1 || avail_right < right_need - 0.1 {
            let total_unit = left_need + item_w + right_need;
            let balanced = if total_unit <= available {
                active_bounds.left + (available - total_unit) / 2.0 + left_need
            } else {
                let min_l = active_bounds.left;
                let max_l = (active_bounds.right - item_w).max(min_l);
                let ratio = if left_need + right_need > 1e-6 {
                    left_need / (left_need + right_need)
                } else {
                    0.5
                };
                min_l + (max_l - min_l) * ratio
            };
            balanced.clamp(
                active_bounds.left,
                (active_bounds.right - item_w).max(active_bounds.left),
            )
        } else {
            left
        }
    } else {
        left
    };
    flush_with_gap(row, page, top, spacing, gap, left, active_bounds)
}

fn clamp_row_policy_text_to_bounds(row: &mut Row, lefts: &[f64], active_bounds: Bounds) {
    let available = (active_bounds.right - active_bounds.left).max(1.0);
    for (item, &item_left) in row.items.iter_mut().zip(lefts.iter()) {
        let Some(policy_w) = item.policy_wrap_width_mm else {
            continue;
        };
        let item_right = item_left + item.width;
        let frame_centre = (item_left + item_right) / 2.0;
        let max_center_w = (2.0
            * (frame_centre - active_bounds.left).min(active_bounds.right - frame_centre))
        .clamp(1.0, available);

        for (align, caption_slot) in item.captions.iter_mut().enumerate() {
            let Some(caption) = caption_slot.as_ref() else {
                continue;
            };
            let max_side_w = match align {
                0 => (active_bounds.right - item_left).clamp(1.0, available),
                2 => (item_right - active_bounds.left).clamp(1.0, available),
                _ => max_center_w,
            };
            let target_w = policy_w.min(max_side_w).max(1.0);
            let exceeds = caption
                .lines
                .iter()
                .any(|line| line.width_mm > target_w + 0.05);
            if exceeds
                && let Some(raw) = item.raw_captions.get(align).and_then(|c| c.as_ref())
                && let Ok(rewrapped) = raw.wrapped_to_width(target_w)
            {
                *caption_slot = Some(rewrapped);
            }
        }

        if let Some(heading) = item.heading.as_mut() {
            let target_heading_w = policy_w.min(max_center_w).max(1.0);
            let exceeds = heading
                .measured
                .lines
                .iter()
                .any(|line| line.width_mm > target_heading_w + 0.05);
            if exceeds
                && let Some(raw_h) = item.raw_heading.as_ref()
                && let Ok(rewrapped) = raw_h.wrapped_to_width(target_heading_w)
            {
                heading.measured = rewrapped;
            }
        }
    }
}

fn flush_with_gap(
    mut row: Row,
    page: &mut ImportedPdfPage,
    top: &mut f64,
    spacing: f64,
    gap: f64,
    mut left: f64,
    active_bounds: Bounds,
) -> Result<()> {
    let lefts = row
        .items
        .iter()
        .map(|item| {
            let position = left;
            left += item.width + gap;
            position
        })
        .collect::<Vec<_>>();
    clamp_row_policy_text_to_bounds(&mut row, &lefts, active_bounds);
    let row_items = row
        .items
        .iter()
        .map(|item| {
            let caption_below = item
                .captions
                .iter()
                .flatten()
                .map(|caption| (height(caption) + 0.5 + item.footer_padding_mm).max(0.0))
                .fold(0.0, f64::max);
            HeadingRowItem {
                width_mm: item.width,
                height_mm: item.height,
                heading: item.heading.as_ref(),
                below_mm: caption_below,
                left_overhang_mm: 0.0,
                right_overhang_mm: 0.0,
                top_overhang_mm: 0.0,
                bottom_overhang_mm: 0.0,
            }
        })
        .collect::<Vec<_>>();
    let layout = stamp_heading::layout_row(active_bounds, *top, &row_items, &lefts, row.vertical)
        .map_err(|error| {
        format!("Imported AlbumEasy row: {error}; add PAGE_START or correct heading/row settings")
    })?;
    for (item, placed) in row.items.into_iter().zip(layout.items) {
        let bounds = placed.frame;
        let inner_edge_inset = item
            .inner_border
            .and_then(|inner| inner.inner_edge_inset_mm(row.border));
        let mut item_labels = item.labels;
        if let (Some(edge), Some(labels)) = (inner_edge_inset, item_labels.as_mut()) {
            labels.inner_border_inset_mm = edge + 0.4;
        }
        if let Some(image_path) = item.image {
            let image_bounds = Bounds {
                left: bounds.left + item.image_horizontal_offset_mm,
                right: bounds.right + item.image_horizontal_offset_mm,
                bottom: bounds.bottom - item.image_vertical_offset_mm,
                top: bounds.top - item.image_vertical_offset_mm,
            };
            let has_inside_labels = item_labels
                .as_ref()
                .is_some_and(|l| l.above.is_some() || l.below.is_some());
            let (extra_pad_h, extra_pad_v) = if let (Some(edge), true) =
                (inner_edge_inset, has_inside_labels)
            {
                let (opt_h, opt_v) = match item.options.padding_unit {
                    ImagePaddingUnit::Millimetres => (
                        item.options.padding_horizontal,
                        item.options.padding_vertical,
                    ),
                    ImagePaddingUnit::Percent => (
                        (image_bounds.right - image_bounds.left) * item.options.padding_horizontal
                            / 100.0,
                        (image_bounds.top - image_bounds.bottom) * item.options.padding_vertical
                            / 100.0,
                    ),
                };
                let target = edge + 0.4;
                ((target - opt_h).max(0.0), (target - opt_v).max(0.0))
            } else {
                (0.0, 0.0)
            };
            let img_options = item.options.with_default_rotation_fill(item.background);
            page.images.push(StampImageSettings {
                image_path,
                box_bounds: image_bounds,
                image_scale_pt_per_pixel: 1.0,
                options: img_options,
                image_padding_horizontal_mm: extra_pad_h,
                image_padding_vertical_mm: extra_pad_v,
                text_gap_mm: 0.0,
                heading: None,
                caption: None,
                labels: item_labels,
            });
        } else if let Some(labels) = item_labels {
            let box_inset = inner_edge_inset.map(|edge| edge + 0.4).unwrap_or(0.7);
            let positioned =
                super::stamp_image::prepare_box_labels(bounds, &labels, box_inset, &page.layout)?;
            page.text.extend(positioned);
        }
        if item.frame && row.border > 0.0 {
            if item.outer_style.uses_legacy_rectangle() {
                page.frames.push((bounds, row.border, item.border_colour));
            } else {
                page.inner_borders.push(item.outer_style.outer_paths(
                    bounds,
                    row.border,
                    item.border_colour,
                )?);
            }
        }
        if let Some(inner) = item.inner_border
            && let Some(paths) = inner.layout(bounds, row.border)?
        {
            page.inner_borders.push(paths);
        }
        if let Some(colour) = item.background {
            page.backgrounds.push((bounds, colour));
        }
        if let Some(heading) = placed.heading {
            page.text.push(heading);
        }
        if let Some(inside_text) = item.inside_text {
            let v_offset =
                if item.center_inside_text_vertically && item.text_vertical_offset_mm == 0.0 {
                    let th = height(&inside_text);
                    let bh = bounds.top - bounds.bottom;
                    ((bh - th) / 2.0).max(0.5)
                } else {
                    item.text_vertical_offset_mm
                };
            page.text.push(position_inside_text(
                inside_text,
                bounds,
                item.text_horizontal_offset_mm,
                v_offset,
                item.inside_text_colour.unwrap_or(item.text_colour),
            )?);
        }
        for (align, caption) in item.captions.into_iter().enumerate() {
            if let Some(caption) = caption {
                let side = match align {
                    0 => FooterTextSide::Left,
                    1 => FooterTextSide::Centre,
                    _ => FooterTextSide::Right,
                };
                page.text.push(position_footer_caption(
                    caption,
                    bounds,
                    super::stamp_text::footer_caption_top(
                        bounds.bottom,
                        (1.2 + row.border / 2.0).max(1.5),
                        item.footer_padding_mm,
                    )?,
                    side,
                    item.footer_alignment,
                    item.text_colour,
                )?);
            }
        }
    }
    *top = layout.bottom_mm - spacing;
    Ok(())
}

/// Generates a PDF without invoking AlbumEasy. Unsupported commands are errors;
/// comments must be applied explicitly to a separate test copy beforehand.
pub fn render_file(input: &Path, output: &Path) -> Result<usize> {
    render_file_with_config(input, output, None)
}

/// Generates a PDF with the native renderer, optionally overlaying all enabled
/// `[native_pdf.*]` settings from the active `config.toml`.
pub fn render_file_with_config(
    input: &Path,
    output: &Path,
    native_cfg: Option<&crate::config::EffectiveNativePdfConfig>,
) -> Result<usize> {
    if !matches!(
        input.extension().and_then(|e| e.to_str()),
        Some("txt" | "stampalbum")
    ) {
        return Err("AlbumEasy input must use .txt or .stampalbum".into());
    }
    let source =
        fs::read_to_string(input).map_err(|e| format!("Cannot read {}: {e}", input.display()))?;
    render_with_config(
        &source,
        input.parent().unwrap_or_else(|| Path::new("")),
        output,
        native_cfg,
    )
}

/// Dry-run parse and layout validation of an album `.txt` or `.stampalbum` file
/// without writing a PDF. Returns the validated page count on success.
pub fn validate_file_with_config(
    input: &Path,
    native_cfg: Option<&crate::config::EffectiveNativePdfConfig>,
) -> Result<usize> {
    if !matches!(
        input.extension().and_then(|e| e.to_str()),
        Some("txt" | "stampalbum")
    ) {
        return Err("AlbumEasy input must use .txt or .stampalbum".into());
    }
    let source =
        fs::read_to_string(input).map_err(|e| format!("Cannot read {}: {e}", input.display()))?;
    validate_with_config(
        &source,
        input.parent().unwrap_or_else(|| Path::new("")),
        native_cfg,
    )
}

/// Dry-run parse and layout validation of album source text without writing a PDF.
pub fn validate_with_config(
    source: &str,
    assets: &Path,
    native_cfg: Option<&crate::config::EffectiveNativePdfConfig>,
) -> Result<usize> {
    build_or_render_with_config(source, assets, None, native_cfg)
}

pub fn render(source: &str, assets: &Path, output: &Path) -> Result<usize> {
    render_with_config(source, assets, output, None)
}

fn measure_paragraph_text(font: &str, size_pt: f64, text: &str) -> Result<MeasuredText> {
    match MeasuredText::new(font, size_pt, text) {
        Ok(m) => Ok(m),
        Err(_) => {
            let cleaned = super::text_block::sanitize_for_winansi_text(text);
            MeasuredText::new(font, size_pt, &cleaned)
        }
    }
}

fn apply_text_block_layout(
    pages: &mut Vec<ImportedPdfPage>,
    top: &mut f64,
    page_settings: &PageSettings,
    total: usize,
    generation_date: Option<chrono::NaiveDate>,
    layout: super::text_block::TextBlockLayout,
) -> Result<()> {
    if layout.slices.is_empty() {
        return Ok(());
    }
    for (slice_idx, slice) in layout.slices.into_iter().enumerate() {
        if slice_idx > 0 || layout.starts_on_new_page {
            let new_page_num = pages.len() + 1;
            let resolved = page_settings.resolve_with_context(
                new_page_num,
                total.max(new_page_num),
                generation_date,
            )?;
            pages.push(ImportedPdfPage {
                settings: page_settings.clone(),
                layout: resolved,
                images: Vec::new(),
                text: Vec::new(),
                frames: Vec::new(),
                backgrounds: Vec::new(),
                inner_borders: Vec::new(),
                rules: Vec::new(),
                had_native_flow_override: false,
            });
        }
        let page = pages
            .last_mut()
            .ok_or("Text block layout requires an active page")?;
        page.backgrounds.extend(slice.backgrounds);
        page.text.extend(slice.text);
        page.frames.extend(slice.frames);
        page.rules.extend(slice.rules);
    }
    *top = layout.final_cursor_y_mm;
    Ok(())
}

fn is_builtin_font_token(token: &str) -> bool {
    matches!(
        token,
        "HN" | "HB" | "HI" | "HS" | "TN" | "TB" | "TI" | "TS" | "CN" | "CB" | "CI" | "CS"
    )
}

pub fn render_with_config(
    source: &str,
    assets: &Path,
    output: &Path,
    native_cfg: Option<&crate::config::EffectiveNativePdfConfig>,
) -> Result<usize> {
    build_or_render_with_config(source, assets, Some(output), native_cfg)
}

fn build_or_render_with_config(
    source: &str,
    assets: &Path,
    output: Option<&Path>,
    native_cfg: Option<&crate::config::EffectiveNativePdfConfig>,
) -> Result<usize> {
    let (settings, pages) = build_pages_with_config(source, assets, native_cfg)?;
    let count = pages.len();
    if let Some(output_path) = output {
        write_imported_album_pdf(&settings, pages, output_path)?;
    }
    Ok(count)
}

fn build_pages_with_config(
    source: &str,
    assets: &Path,
    native_cfg: Option<&crate::config::EffectiveNativePdfConfig>,
) -> Result<(PageSettings, Vec<ImportedPdfPage>)> {
    let commands = input_commands(source)?;
    let mut size = None;
    let mut margins = None;
    let mut even_margins = None;
    let mut spacing = None;
    let mut border = None;
    let mut title = None;
    let mut header = None;
    let mut header_number = None;
    let mut header_pad = 0.0;
    let mut footer_number = None;
    let mut footer_pad = 0.0;
    let mut margin_text = Vec::new();
    let mut margin_padding = 0.0;
    let mut author = None;
    let mut pdf_title = None;
    let mut border_colour = NamedColour::parse("black")?;
    let mut border_colour_name = "black".to_string();
    let mut header_colour = border_colour;
    let mut title_colour = border_colour;
    let mut footer_colour = border_colour;
    let mut margin_colour = border_colour;
    let mut decorative_border_file = None;
    let mut decorative_border_colour = None;
    let mut crop_marks: Option<super::commands::page::album_pages_crop_marks::AlbumPagesCropMarks> =
        None;
    for c in commands.iter().take_while(|c| {
        !matches!(
            c.name.to_uppercase().as_str(),
            "PAGE_START"
                | "PAGE_START_VAR"
                | "NATIVE_PAGE_START_VAR"
                | "NATIVE_PAGE_BREAK"
                | "NATIVE_PAGE_START"
        )
    }) {
        let result = (|| -> Result<()> {
            match c.name.to_uppercase().as_str() {
                "ALBUM_PAGES_SIZE" | "NATIVE_PAGES_SIZE" | "NATIVE_PAGE_SIZE" => {
                    count(c, 2, 2)?;
                    size = Some(PageSize::parse(&[n(c, 0)?, n(c, 1)?])?);
                }
                "ALBUM_AUTHOR" => {
                    count(c, 1, 1)?;
                    author = Some(text(c, 0)?.to_string());
                }
                "ALBUM_TITLE" => {
                    count(c, 1, 1)?;
                    pdf_title = Some(text(c, 0)?.to_string());
                }
                "ALBUM_PAGES_MARGINS" | "NATIVE_PAGES_MARGINS" | "NATIVE_PAGE_MARGINS" => {
                    count(c, 4, 4)?;
                    margins = Some(Margins::parse(&[n(c, 0)?, n(c, 1)?, n(c, 2)?, n(c, 3)?])?);
                }
                "ALBUM_PAGES_MARGINSE" | "NATIVE_PAGES_MARGINSE" | "NATIVE_PAGE_MARGINSE" => {
                    count(c, 4, 4)?;
                    even_margins = Some(EvenMargins::parse(&[
                        n(c, 0)?,
                        n(c, 1)?,
                        n(c, 2)?,
                        n(c, 3)?,
                    ])?);
                }
                "ALBUM_PAGES_SPACING" | "NATIVE_PAGE_SPACING" | "NATIVE_PAGES_SPACING" => {
                    count(c, 2, 2)?;
                    spacing = Some(Spacing::parse(&[n(c, 0)?, n(c, 1)?])?);
                }
                "ALBUM_PAGES_BORDER" | "NATIVE_PAGES_BORDER" | "NATIVE_PAGE_BORDER" => {
                    count(c, 3, 5)?;
                    let (border_nums, col_opt) = match c.args.len() {
                        3 => (vec![n(c, 0)?, n(c, 1)?, n(c, 2)?], None),
                        4 => {
                            if !c.args[3].quoted
                                && !c.args[3].value.starts_with('#')
                                && c.args[3].value.parse::<f64>().is_ok()
                            {
                                (vec![n(c, 0)?, n(c, 1)?, n(c, 2)?, n(c, 3)?], None)
                            } else {
                                let col = AlbumBorderColour::parse(&[&c.args[3].value])?;
                                (vec![n(c, 0)?, n(c, 1)?, n(c, 2)?], Some(col))
                            }
                        }
                        5 => {
                            let col = AlbumBorderColour::parse(&[&c.args[4].value])?;
                            (vec![n(c, 0)?, n(c, 1)?, n(c, 2)?, n(c, 3)?], Some(col))
                        }
                        _ => unreachable!(),
                    };
                    border = Some(PageBorder::parse(&border_nums)?);
                    if let Some(col) = col_opt {
                        border_colour = col.named();
                        border_colour_name = c.args.last().unwrap().value.clone();
                    }
                }
                "ALBUM_PAGES_DECORATIVE_BORDER" | "NATIVE_PAGE_DECORATIVE_BORDER" => {
                    count(c, 1, 1)?;
                    decorative_border_file = Some((c.line, text(c, 0)?.to_string()));
                }
                "COLOR_ALBUM_DECORATIVE_BORDER"
                | "COLOUR_ALBUM_DECORATIVE_BORDER"
                | "NATIVE_DECORATIVE_BORDER_COLOR"
                | "NATIVE_DECORATIVE_BORDER_COLOUR" => {
                    count(c, 1, 1)?;
                    if c.args[0].quoted {
                        return Err(
                            "Decorative border colour requires an unquoted named colour".into()
                        );
                    }
                    decorative_border_colour = Some(NamedColour::parse(&c.args[0].value)?);
                }
                "ALBUM_PAGES_CROP_MARKS" | "NATIVE_PAGES_CROP_MARKS" | "NATIVE_PAGE_CROP_MARKS" => {
                    use super::commands::page::album_pages_crop_marks::AlbumPagesCropMarks;
                    let arg_strs: Vec<&str> = c.args.iter().map(|a| a.value.as_str()).collect();
                    crop_marks = AlbumPagesCropMarks::parse_command_args(&arg_strs)?;
                }

                "COLOR_ALBUM_BORDER"
                | "COLOUR_ALBUM_BORDER"
                | "NATIVE_PAGES_BORDER_COLOUR"
                | "NATIVE_PAGES_BORDER_COLOR"
                | "NATIVE_PAGE_BORDER_COLOUR"
                | "NATIVE_PAGE_BORDER_COLOR"
                | "NATIVE_BORDER_COLOUR"
                | "NATIVE_BORDER_COLOR" => {
                    count(c, 1, 1)?;
                    border_colour = NamedColour::parse(&c.args[0].value)?;
                    border_colour_name = c.args[0].value.clone();
                }
                "COLOR_ALBUM_HEADER" | "COLOUR_ALBUM_HEADER" => {
                    count(c, 1, 1)?;
                    header_colour = NamedColour::parse(&c.args[0].value)?;
                }
                "COLOR_ALBUM_TITLE" | "COLOUR_ALBUM_TITLE" => {
                    count(c, 1, 1)?;
                    title_colour = NamedColour::parse(&c.args[0].value)?;
                }
                "COLOR_ALBUM_FOOTER" | "COLOUR_ALBUM_FOOTER" => {
                    count(c, 1, 1)?;
                    if c.args[0].quoted {
                        return Err("Footer colour requires an unquoted named colour".into());
                    }
                    footer_colour = NamedColour::parse(&c.args[0].value)?;
                }
                "COLOR_ALBUM_MARGIN_TXT" | "COLOUR_ALBUM_MARGIN_TXT" => {
                    count(c, 1, 1)?;
                    if c.args[0].quoted {
                        return Err("Margin colour must be an unquoted named colour".into());
                    }
                    margin_colour = NamedColour::parse(&c.args[0].value)?;
                }
                "ALBUM_PAGES_MARGIN_TXT_PAD" => {
                    count(c, 1, 1)?;
                    margin_padding = n(c, 0)?;
                }
                "ALBUM_PAGES_MARGIN_TXT" => {
                    count(c, 4, 6)?;
                    if [0, 3, 4, 5]
                        .iter()
                        .any(|index| c.args.get(*index).is_some_and(|a| a.quoted))
                    {
                        return Err(
                            "Margin font, position, alignment and direction must be unquoted"
                                .into(),
                        );
                    }
                    if margin_text.len() == 2 {
                        return Err("ALBUM_PAGES_MARGIN_TXT supports at most two definitions; extra definitions are not silently ignored".into());
                    }
                    margin_text.push((
                        c.line,
                        MeasuredText::new(&c.args[0].value, n(c, 1)?, text(c, 2)?)?,
                        MarginPosition::parse(&c.args[3].value)?,
                        MarginAlignment::parse(
                            c.args.get(4).map_or("CENTRE", |a| a.value.as_str()),
                        )?,
                        MarginDirection::parse(c.args.get(5).map_or("UP", |a| a.value.as_str()))?,
                    ));
                }
                "ALBUM_PAGES_HEADER_NUMBER" => {
                    count(c, 3, 6)?;
                    if c.args[0].quoted || c.args[2].quoted {
                        return Err("Header font and position must be unquoted".into());
                    }
                    header_number = Some((
                        c.line,
                        c.args[0].value.clone(),
                        n(c, 1)?,
                        HeaderPosition::parse(&c.args[2].value)?,
                        if c.args.len() > 3 {
                            integer(&c.args[3], &c.name, 4)?
                        } else {
                            1
                        },
                        if c.args.len() > 4 {
                            text(c, 4)?.to_string()
                        } else {
                            String::new()
                        },
                        if c.args.len() > 5 {
                            text(c, 5)?.to_string()
                        } else {
                            String::new()
                        },
                    ));
                }
                "ALBUM_PAGES_HEADER_PAD" => {
                    count(c, 1, 1)?;
                    header_pad = n(c, 0)?;
                }
                "ALBUM_PAGES_FOOTER_PAD" => {
                    count(c, 1, 1)?;
                    footer_pad = n(c, 0)?;
                }
                "ALBUM_PAGES_FOOTER_NUMBER" | "ALBUM_PAGES_NUMBER" => {
                    count(c, 3, 6)?;
                    if c.args[0].quoted || c.args[2].quoted {
                        return Err("Page number font and position must be unquoted".into());
                    }
                    let pos_upper = c.args[2].value.to_ascii_uppercase();
                    let (is_header, pos_token) = match pos_upper.as_str() {
                        "TL" => (true, "L"),
                        "TR" => (true, "R"),
                        "TC" => (true, "C"),
                        "BL" => (false, "L"),
                        "BR" => (false, "R"),
                        "BC" => (false, "C"),
                        other => (false, other),
                    };
                    let parsed = (
                        c.line,
                        c.args[0].value.clone(),
                        n(c, 1)?,
                        HeaderPosition::parse(pos_token)?,
                        if c.args.len() > 3 {
                            integer(&c.args[3], &c.name, 4)?
                        } else {
                            1
                        },
                        if c.args.len() > 4 {
                            text(c, 4)?.to_string()
                        } else {
                            String::new()
                        },
                        if c.args.len() > 5 {
                            text(c, 5)?.to_string()
                        } else {
                            String::new()
                        },
                    );
                    if is_header {
                        header_number = Some(parsed);
                    } else {
                        footer_number = Some(parsed);
                    }
                }
                "ALBUM_PAGES_TITLE" => {
                    count(c, 3, 4)?;
                    title = Some((
                        c.args[0].value.clone(),
                        n(c, 1)?,
                        text(c, 2)?.to_string(),
                        if c.args.len() == 4 { n(c, 3)? } else { 0.0 },
                    ));
                }
                "ALBUM_PAGES_HEADER" => {
                    count(c, 4, 4)?;
                    header = Some((
                        c.args[0].value.clone(),
                        n(c, 1)?,
                        HeaderPosition::parse(&c.args[2].value)?,
                        text(c, 3)?.to_string(),
                    ));
                }
                _ => {}
            }
            Ok(())
        })();
        result.map_err(|e| format!("{}: {e}", c.location()))?;
    }
    let mut settings = PageSettings::new(
        size.ok_or("Missing ALBUM_PAGES_SIZE")?,
        margins.ok_or("Missing ALBUM_PAGES_MARGINS")?,
        spacing.ok_or("Missing ALBUM_PAGES_SPACING")?,
        border.unwrap_or_default(),
        AlbumBorderColour::parse(&[&border_colour_name])?,
    );
    if let Some(marks) = crop_marks {
        settings.set_crop_marks(marks);
    }
    if let Some(author) = author {
        settings.set_author(author);
    }
    if let Some(pdf_title) = pdf_title {
        settings.set_pdf_title(pdf_title);
    }
    if let Some(even) = even_margins {
        settings.set_even_margins(even);
    }
    if let Some((line, filename)) = decorative_border_file {
        use crate::native_pdf::commands::page::album_pages_decorative_border::{
            AlbumPagesDecorativeBorder, DecorativeBorderPolicy, resolve_definition_path,
        };
        let resolved = resolve_definition_path(&filename, assets);
        let policy = DecorativeBorderPolicy::default()
            .with_colour(decorative_border_colour.unwrap_or(border_colour));
        let border = AlbumPagesDecorativeBorder::load(&resolved, policy)
            .map_err(|e| format!("Line {line}: ALBUM_PAGES_DECORATIVE_BORDER: {e}"))?;
        settings.set_decorative_border(border);
    }
    if let Some((font, size, text, gap)) = title {
        settings.set_title(AlbumPagesTitle::new(
            &font,
            size,
            &text,
            gap + settings.spacing().vertical_mm(),
            0.0,
            title_colour,
        )?);
    }
    if let Some((font, size, position, text)) = header {
        settings.set_header(AlbumPagesHeader::new(
            &font,
            size,
            position,
            &text,
            HeaderPadding::parse(&[header_pad])?,
            0.0,
            header_colour,
        )?);
    }
    if let Some((line, font, size, position, start, before, after)) = header_number {
        let hdr = (|| -> Result<AlbumPagesHeaderNumber> {
            let style = AlbumPagesHeader::new(
                &font,
                size,
                position,
                "1",
                HeaderPadding::parse(&[header_pad])?,
                0.0,
                header_colour,
            )?;
            AlbumPagesHeaderNumber::new(style, start, &before, &after)
        })()
        .map_err(|error| format!("Line {line}: ALBUM_PAGES_HEADER_NUMBER: {error}"))?;
        settings.set_header_number(hdr);
    }
    if let Some((line, font, size, position, start, before, after)) = footer_number {
        let footer = (|| -> Result<AlbumPagesFooterNumber> {
            let style = AlbumPagesFooter::new(
                &font,
                size,
                position,
                "1",
                FooterPadding::parse(&[footer_pad])?,
                0.0,
                footer_colour,
            )?;
            AlbumPagesFooterNumber::new(style, start, &before, &after)
        })()
        .map_err(|error| format!("Line {line}: ALBUM_PAGES_FOOTER_NUMBER: {error}"))?;
        settings.set_footer_number(footer);
    }
    for (line, text, position, alignment, direction) in margin_text {
        settings
            .add_margin_text(
                AlbumPagesMarginText::new(
                    text,
                    position,
                    alignment,
                    direction,
                    2.0 + margin_padding,
                    margin_colour,
                )
                .map_err(|e| format!("Line {line}: ALBUM_PAGES_MARGIN_TXT: {e}"))?,
            )
            .map_err(|e| format!("Line {line}: {e}"))?;
    }
    if let Some(ncfg) = native_cfg {
        settings.apply_native_overrides(&ncfg.config.page_settings, ncfg.apply_border_colors);
    }
    let stamp_text_policy: Option<&StampTextPolicy> =
        native_cfg.and_then(|ncfg| ncfg.config.stamp_text.as_ref());
    let side_label_cfg = native_cfg.and_then(|ncfg| ncfg.config.stamp_image_side_labels);
    let generation_date = settings.capture_generation_date();
    let total = commands
        .iter()
        .filter(|c| {
            matches!(
                c.name.to_uppercase().as_str(),
                "PAGE_START"
                    | "PAGE_START_VAR"
                    | "NATIVE_PAGE_START_VAR"
                    | "NATIVE_PAGE_BREAK"
                    | "NATIVE_PAGE_START"
            )
        })
        .count();
    if total == 0 {
        return Err("AlbumEasy input requires PAGE_START or PAGE_START_VAR".into());
    }
    let mut pages: Vec<ImportedPdfPage> = Vec::new();
    let mut row = None;
    let mut top = 0.0;
    let mut adjust = 0.0;
    let mut auto_expand = false;
    let mut options = StampImageOptions {
        padding_unit: ImagePaddingUnit::Millimetres,
        padding_horizontal: 0.7,
        padding_vertical: 0.7,
        stretch_small: false,
        aspect_ratio: ImageAspectRatio::Fit,
        grayscale: false,
        visible: true,
        rotation_deg: 0.0,
        rotation_fill_rgb: None,
    };
    let mut frame = true;
    let mut background = None;
    let mut stamp_colour = NamedColour::parse("black")?;
    let mut text_colour = stamp_colour;
    let mut page_text_colour = stamp_colour;
    let mut heading_colour = stamp_colour;
    let mut saved_stamp_settings = None;
    let mut inner_dimensions = (0.0, 0.0);
    let mut inner_style = BorderStyleState::new(InnerBorderStyle::Solid);
    let mut outer_style = BorderStyleState::new(InnerBorderStyle::Solid);
    let mut inner_colour = stamp_colour;
    let mut heading_padding = 0.0;
    let mut footer_alignment = FooterTextAlignment::Align;
    let mut footer_padding_mm = 0.0;
    let mut vertical = VerticalAlignment::Top;
    let mut current_border_colour = AlbumBorderColour::parse(&[&border_colour_name])?;
    let mut border_colour_overridden_mid_doc = false;
    let mut page_settings = settings.clone();
    let mut column_mode: Option<ColumnModeState> = None;
    for (command_index, c) in commands.iter().enumerate() {
        let result = (|| -> Result<()> {
            match c.name.to_uppercase().as_str() {
                "PAGE_START"
                | "PAGE_START_VAR"
                | "NATIVE_PAGE_START_VAR"
                | "NATIVE_PAGE_BREAK"
                | "NATIVE_PAGE_START" => {
                    if !pages.is_empty() {
                        flush_onto_pages(
                            &mut row,
                            &mut pages,
                            &mut top,
                            &page_settings,
                            total,
                            generation_date,
                            column_mode.map(|cm| cm.active_bounds()),
                        )?;
                    }
                    column_mode = None;
                    page_settings = settings.clone();
                    if border_colour_overridden_mid_doc {
                        page_settings.set_border_colour(current_border_colour);
                    }
                    if matches!(
                        c.name.to_uppercase().as_str(),
                        "PAGE_START_VAR" | "NATIVE_PAGE_START_VAR"
                    ) || (matches!(
                        c.name.to_uppercase().as_str(),
                        "NATIVE_PAGE_BREAK" | "NATIVE_PAGE_START"
                    ) && c.args.len() == 2)
                    {
                        page_settings
                            .set_page_spacing(Some(Spacing::parse(&[n(c, 0)?, n(c, 1)?])?));
                    }
                    let new_page_num = pages.len() + 1;
                    let layout = page_settings.resolve_with_context(
                        new_page_num,
                        total.max(new_page_num),
                        generation_date,
                    )?;
                    top = layout.content_bounds.top;
                    pages.push(ImportedPdfPage {
                        settings: page_settings.clone(),
                        layout,
                        images: Vec::new(),
                        text: Vec::new(),
                        frames: Vec::new(),
                        backgrounds: Vec::new(),
                        inner_borders: Vec::new(),
                        rules: Vec::new(),
                        had_native_flow_override: false,
                    });
                }
                "ROW_ALIGN_TOP" | "ROW_ALIGN_MIDDLE" | "ROW_ALIGN_BOTTOM" => {
                    count(c, 0, 0)?;
                    let new_vertical =
                        VerticalAlignment::parse(c.name.trim_start_matches("ROW_ALIGN_"))?;
                    if let Some(active_row) = row.as_mut() {
                        if active_row.items.is_empty() {
                            // ROW_ALIGN_* immediately following ROW_START_* applies to the open row.
                            active_row.vertical = new_vertical;
                        } else if !pages.is_empty() {
                            flush_onto_pages(
                                &mut row,
                                &mut pages,
                                &mut top,
                                &page_settings,
                                total,
                                generation_date,
                                column_mode.map(|cm| cm.active_bounds()),
                            )?;
                        }
                    }
                    vertical = new_vertical;
                }
                "ALBUM_STAMP_SETTINGS_SAVE" | "NATIVE_STAMP_SETTINGS_SAVE" => {
                    count(c, 0, 0)?;
                    save_stamp_settings(
                        &mut saved_stamp_settings,
                        (
                            adjust,
                            options,
                            frame,
                            background,
                            stamp_colour,
                            text_colour,
                            heading_colour,
                            inner_dimensions,
                            inner_style,
                            inner_colour,
                            outer_style,
                            heading_padding,
                            footer_alignment,
                            footer_padding_mm,
                            auto_expand,
                        ),
                        &c.name,
                    )?;
                }
                "ALBUM_STAMP_SETTINGS_RESTORE" | "NATIVE_STAMP_SETTINGS_RESTORE" => {
                    count(c, 0, 0)?;
                    (
                        adjust,
                        options,
                        frame,
                        background,
                        stamp_colour,
                        text_colour,
                        heading_colour,
                        inner_dimensions,
                        inner_style,
                        inner_colour,
                        outer_style,
                        heading_padding,
                        footer_alignment,
                        footer_padding_mm,
                        auto_expand,
                    ) = restore_stamp_settings(&mut saved_stamp_settings, &c.name)?;
                }
                "COLOR_STAMP_BORDER"
                | "COLOUR_STAMP_BORDER"
                | "COLOR_STAMP_TEXT"
                | "COLOUR_STAMP_TEXT"
                | "COLOR_PAGE_TEXT"
                | "COLOUR_PAGE_TEXT"
                | "COLOR_STAMP_HEADING"
                | "COLOUR_STAMP_HEADING" => {
                    count(c, 1, 1)?;
                    let colour = NamedColour::parse(&c.args[0].value)?;
                    match c.name.to_uppercase().as_str() {
                        "COLOR_STAMP_BORDER" | "COLOUR_STAMP_BORDER" => stamp_colour = colour,
                        "COLOR_STAMP_TEXT" | "COLOUR_STAMP_TEXT" => text_colour = colour,
                        "COLOR_PAGE_TEXT" | "COLOUR_PAGE_TEXT" => page_text_colour = colour,
                        _ => heading_colour = colour,
                    }
                }
                "ALBUM_PAGES_BORDER" | "NATIVE_PAGES_BORDER" | "NATIVE_PAGE_BORDER" => {
                    count(c, 3, 5)?;
                    let (border_nums, col_opt) = match c.args.len() {
                        3 => (vec![n(c, 0)?, n(c, 1)?, n(c, 2)?], None),
                        4 => {
                            if !c.args[3].quoted
                                && !c.args[3].value.starts_with('#')
                                && c.args[3].value.parse::<f64>().is_ok()
                            {
                                (vec![n(c, 0)?, n(c, 1)?, n(c, 2)?, n(c, 3)?], None)
                            } else {
                                let col = AlbumBorderColour::parse(&[&c.args[3].value])?;
                                (vec![n(c, 0)?, n(c, 1)?, n(c, 2)?], Some(col))
                            }
                        }
                        5 => {
                            let col = AlbumBorderColour::parse(&[&c.args[4].value])?;
                            (vec![n(c, 0)?, n(c, 1)?, n(c, 2)?, n(c, 3)?], Some(col))
                        }
                        _ => unreachable!(),
                    };
                    let parsed = PageBorder::parse(&border_nums)?;
                    page_settings.set_border(parsed);
                    if let Some(col) = col_opt {
                        current_border_colour = col;
                        page_settings.set_border_colour(col);
                    }
                    if let Some(page) = pages.last_mut() {
                        let margin_bounds = page.layout.margin_bounds;
                        page.layout.border_strokes = page_settings
                            .border()
                            .strokes(margin_bounds)?
                            .into_iter()
                            .map(|stroke| {
                                (
                                    stroke.bounds,
                                    stroke.width_mm,
                                    page_settings.border_line_colour(stroke.line).rgb(),
                                )
                            })
                            .collect();
                    }
                }
                "COLOR_ALBUM_BORDER"
                | "COLOUR_ALBUM_BORDER"
                | "NATIVE_PAGES_BORDER_COLOUR"
                | "NATIVE_PAGES_BORDER_COLOR"
                | "NATIVE_PAGE_BORDER_COLOUR"
                | "NATIVE_PAGE_BORDER_COLOR"
                | "NATIVE_BORDER_COLOUR"
                | "NATIVE_BORDER_COLOR" => {
                    count(c, 1, 1)?;
                    let parsed = AlbumBorderColour::parse(&[&c.args[0].value])?;
                    if !pages.is_empty() {
                        current_border_colour = parsed;
                        border_colour_overridden_mid_doc = true;
                        page_settings.set_border_colour(parsed);
                    }
                    if let Some(page) = pages.last_mut() {
                        let margin_bounds = page.layout.margin_bounds;
                        page.layout.border_strokes = page_settings
                            .border()
                            .strokes(margin_bounds)?
                            .into_iter()
                            .map(|stroke| {
                                (
                                    stroke.bounds,
                                    stroke.width_mm,
                                    page_settings.border_line_colour(stroke.line).rgb(),
                                )
                            })
                            .collect();
                    }
                }
                "ALBUM_PAGES_SIZE" | "NATIVE_PAGES_SIZE" | "NATIVE_PAGE_SIZE" => {
                    count(c, 2, 2)?;
                    let parsed = PageSize::parse(&[n(c, 0)?, n(c, 1)?])?;
                    page_settings.set_size(parsed);
                    let page_num = pages.len();
                    if let Some(page) = pages.last_mut() {
                        let new_layout = page_settings.resolve_with_context(
                            page_num,
                            total.max(page_num),
                            generation_date,
                        )?;
                        top = new_layout.content_bounds.top;
                        page.settings = page_settings.clone();
                        page.layout = new_layout;
                    }
                }
                "ALBUM_PAGES_CROP_MARKS" | "NATIVE_PAGES_CROP_MARKS" | "NATIVE_PAGE_CROP_MARKS" => {
                    use super::commands::page::album_pages_crop_marks::AlbumPagesCropMarks;
                    let arg_strs: Vec<&str> = c.args.iter().map(|a| a.value.as_str()).collect();
                    let parsed = AlbumPagesCropMarks::parse_command_args(&arg_strs)?;
                    page_settings.set_crop_marks_opt(parsed);
                    if let Some(page) = pages.last_mut() {
                        page.layout.crop_marks = parsed
                            .map(|marks| marks.layout(page_settings.size()))
                            .transpose()?;
                    }
                }
                "COLOR_STAMP_BACKGROUND"
                | "COLOUR_STAMP_BACKGROUND"
                | "NATIVE_STAMP_BACKGROUND" => {
                    count(c, 1, 1)?;
                    if c.args[0].quoted {
                        return Err("Stamp background requires an unquoted named colour".into());
                    }
                    background = Some(NamedColour::parse(&c.args[0].value)?);
                }
                "STAMP_BOXES_SIZE_ADJUST" => {
                    count(c, 1, 1)?;
                    adjust = n(c, 0)?;
                }
                "NATIVE_STAMP_BOX_SIZE_ADJUST_DELTA" => {
                    count(c, 1, 1)?;
                    adjust += n(c, 0)?;
                }
                "NATIVE_STAMP_AUTO_EXPAND" => {
                    count(c, 1, 1)?;
                    if c.args[0].quoted {
                        return Err(
                            "NATIVE_STAMP_AUTO_EXPAND requires an unquoted ON or OFF".into()
                        );
                    }
                    auto_expand = match c.args[0].value.to_ascii_uppercase().as_str() {
                        "ON" | "TRUE" | "YES" | "1" => true,
                        "OFF" | "FALSE" | "NO" | "0" => false,
                        _ => {
                            return Err(
                                "NATIVE_STAMP_AUTO_EXPAND argument must be ON or OFF".into()
                            );
                        }
                    };
                }
                "STAMP_BORDER_STYLE"
                | "NATIVE_STAMP_BORDER_STYLE"
                | "STAMP_INNER_BORDER_STYLE"
                | "NATIVE_STAMP_INNER_BORDER_STYLE" => {
                    if c.args.iter().any(|arg| arg.quoted) {
                        return Err("Border styles/selectors must be unquoted".into());
                    }
                    let values = c
                        .args
                        .iter()
                        .map(|arg| arg.value.as_str())
                        .collect::<Vec<_>>();
                    if matches!(
                        c.name.as_str(),
                        "STAMP_BORDER_STYLE" | "NATIVE_STAMP_BORDER_STYLE"
                    ) {
                        outer_style.apply(&values)?;
                        frame = !matches!(outer_style.style, InnerBorderStyle::Blank);
                    } else {
                        inner_style.apply(&values)?;
                    }
                }
                "STAMP_INNER_BORDER" => {
                    count(c, 2, 2)?;
                    let dimensions = (n(c, 0)?, n(c, 1)?);
                    StampInnerBorder::new(
                        dimensions.0,
                        dimensions.1,
                        inner_style.style,
                        inner_colour,
                    )?;
                    inner_dimensions = dimensions;
                }
                "COLOR_STAMP_INNER_BORDER" | "COLOUR_STAMP_INNER_BORDER" => {
                    count(c, 1, 1)?;
                    if c.args[0].quoted {
                        return Err("Inner colour must be unquoted".into());
                    }
                    inner_colour = NamedColour::parse(&c.args[0].value)?;
                }
                "ALBUM_STAMP_IMG_SETTING"
                | "ALBUM_STAMP_IMG_NEW_SETTING"
                | "ALBUM_STAMP_IMG_NEW_SETTING_PCNT" => {
                    count(c, 1, 3)?;
                    options.padding_unit = if c.name.ends_with("PCNT") {
                        ImagePaddingUnit::Percent
                    } else {
                        ImagePaddingUnit::Millimetres
                    };
                    options.padding_horizontal = n(c, 0)?;
                    options.padding_vertical = if c.args.len() > 1 {
                        n(c, 1)?
                    } else {
                        options.padding_horizontal
                    };
                    options.stretch_small = if c.args.len() > 2 { flag(c, 2)? } else { false };
                    if options.padding_horizontal < 0.0 || options.padding_vertical < 0.0 {
                        return Err("Image padding must be nonnegative".into());
                    }
                }
                "ALBUM_STAMP_IMG_ASPECT_RATIO" => {
                    count(c, 1, 1)?;
                    options.aspect_ratio = if flag(c, 0)? {
                        ImageAspectRatio::Preserve
                    } else {
                        ImageAspectRatio::Fit
                    };
                }
                "ALBUM_STAMP_IMG_GREYSCALE_ON" | "ALBUM_STAMP_IMG_GRAYSCALE_ON" => {
                    count(c, 0, 0)?;
                    options.grayscale = true;
                }
                "ALBUM_STAMP_IMG_GREYSCALE_OFF" | "ALBUM_STAMP_IMG_GRAYSCALE_OFF" => {
                    count(c, 0, 0)?;
                    options.grayscale = false;
                }
                "ALBUM_STAMP_IMG_HIDE" => {
                    count(c, 0, 0)?;
                    options.visible = false;
                }
                "ALBUM_STAMP_IMG_SHOW" => {
                    count(c, 0, 0)?;
                    options.visible = true;
                }
                "ROW_START_ES" | "ROW_START_FS" | "ROW_START_JS" => {
                    let upper = c.name.to_ascii_uppercase();
                    count(
                        c,
                        if upper.ends_with("FS") { 4 } else { 3 },
                        if upper.ends_with("FS") { 4 } else { 3 },
                    )?;
                    if pages.is_empty() {
                        return Err("Row requires PAGE_START".into());
                    }
                    flush_onto_pages(
                        &mut row,
                        &mut pages,
                        &mut top,
                        &page_settings,
                        total,
                        generation_date,
                        column_mode.map(|cm| cm.active_bounds()),
                    )?;
                    let font = c.args[0].value.clone();
                    let size = n(c, 1)?;
                    MeasuredText::new(&font, size, "Validate font")?;
                    let border = n(c, 2)?;
                    let mode = if upper.ends_with("FS") {
                        let g = n(c, 3)?;
                        if g < 0.0 {
                            return Err("Row border and gap must be nonnegative".into());
                        }
                        RowMode::FixedSpace(g)
                    } else if upper.ends_with("JS") {
                        RowMode::Justified
                    } else {
                        RowMode::EqualSpace
                    };
                    if border < 0.0 {
                        return Err("Row border and gap must be nonnegative".into());
                    }
                    row = Some(Row {
                        font,
                        size,
                        border,
                        mode,
                        alignment: page_settings.row_alignment(),
                        items: Vec::new(),
                        vertical,
                    });
                }
                "STAMP_ADD_BLANK" | "STAMP_ADD_BLANK_IMG" => {
                    count(c, 2, 7)?;
                    let row = row
                        .as_mut()
                        .ok_or_else(|| format!("{} requires ROW_START", c.name))?;
                    let width = n(c, 0)? + adjust;
                    let height = n(c, 1)? + adjust;
                    if width <= 0.0 || height <= 0.0 {
                        return Err("Adjusted stamp dimensions must be positive".into());
                    }
                    row.items.push(Item {
                        width,
                        height,
                        image: None,
                        options,
                        captions: vec![None, None, None],
                        raw_captions: Vec::new(),
                        policy_wrap_width_mm: None,
                        footer_alignment,
                        footer_padding_mm,
                        heading: None,
                        raw_heading: None,
                        frame: false,
                        outer_style,
                        background: None,
                        border_colour: stamp_colour,
                        text_colour,
                        inner_border: None,
                        inside_text: None,
                        inside_text_colour: None,
                        center_inside_text_vertically: true,
                        image_horizontal_offset_mm: 0.0,
                        image_vertical_offset_mm: 0.0,
                        text_horizontal_offset_mm: 0.0,
                        text_vertical_offset_mm: 0.0,
                        labels: None,
                        auto_expand: false,
                    });
                }
                "STAMP_ADD" => {
                    count(c, 6, 7)?;
                    let row = row.as_mut().ok_or("STAMP_ADD requires ROW_START")?;
                    let no_frame = if c.args.len() == 7 {
                        if c.args[6].quoted || c.args[6].value != "NO_FRAME" {
                            return Err(
                                "Optional STAMP_ADD suffix must be unquoted NO_FRAME".into()
                            );
                        }
                        true
                    } else {
                        false
                    };
                    let width = n(c, 0)? + adjust;
                    let height = n(c, 1)? + adjust;
                    if width <= 0.0 || height <= 0.0 {
                        return Err("Adjusted stamp dimensions must be positive".into());
                    }
                    let inside_raw = text(c, 2)?;
                    // Detect legacy US1847 6-arg form: STAMP_ADD (w h "text" "HN" "12" "black")
                    let legacy_us1847 = c.args.len() == 6
                        && is_builtin_font_token(&c.args[3].value)
                        && c.args[4].value.parse::<f64>().is_ok_and(|v| v > 0.0)
                        && NamedColour::parse(&c.args[5].value).is_ok();
                    let active_content_w = pages.last().map(|page| {
                        let bounds = active_bounds_for_page(page, column_mode);
                        bounds.right - bounds.left
                    });
                    let (
                        inside_text,
                        inside_text_colour,
                        captions,
                        raw_captions,
                        policy_wrap_width_mm,
                    ) = if legacy_us1847 {
                        let box_font = &c.args[3].value;
                        let box_size = c.args[4]
                            .value
                            .parse::<f64>()
                            .map_err(|_| "Invalid font size in STAMP_ADD".to_string())?;
                        let box_colour = NamedColour::parse(&c.args[5].value)?;
                        let measured = if inside_raw.trim().is_empty() {
                            None
                        } else {
                            let m = measure_paragraph_text(box_font, box_size, inside_raw)?;
                            let wrap_w = (width - 2.0).max(2.0);
                            Some(m.wrapped_to_width(wrap_w).unwrap_or(m))
                        };
                        (
                            measured,
                            Some(box_colour),
                            vec![None, None, None],
                            Vec::new(),
                            None,
                        )
                    } else {
                        let measured_inside = if inside_raw.trim().is_empty() {
                            None
                        } else {
                            let m = measure_paragraph_text(&row.font, row.size, inside_raw)?;
                            let wrap_w = (width - 2.0).max(2.0);
                            Some(m.wrapped_to_width(wrap_w).unwrap_or(m))
                        };
                        let policy_w = match stamp_text_policy {
                            Some(policy) => Some(policy.wrap_width_mm(width)?),
                            None => None,
                        };
                        let clamped_wrap_w = match (stamp_text_policy, active_content_w) {
                            (Some(policy), Some(max_w)) => {
                                Some(policy.wrap_width_mm_clamped(width, max_w)?)
                            }
                            (Some(policy), None) => Some(policy.wrap_width_mm(width)?),
                            (None, _) => None,
                        };
                        let mut caps = Vec::new();
                        let mut raw_caps = Vec::new();
                        for i in 3..6 {
                            let value = text(c, i)?;
                            if value.trim().is_empty() {
                                caps.push(None);
                                if stamp_text_policy.is_some() {
                                    raw_caps.push(None);
                                }
                            } else {
                                let m = MeasuredText::new(&row.font, row.size, value)?;
                                if let Some(wrap_w) = clamped_wrap_w {
                                    raw_caps.push(Some(m.clone()));
                                    caps.push(Some(m.wrapped_to_width(wrap_w).unwrap_or(m)));
                                } else {
                                    caps.push(Some(m));
                                }
                            }
                        }
                        (measured_inside, None, caps, raw_caps, policy_w)
                    };
                    row.items.push(Item {
                        width,
                        height,
                        image: None,
                        options,
                        captions,
                        raw_captions,
                        policy_wrap_width_mm,
                        footer_alignment,
                        footer_padding_mm,
                        heading: None,
                        raw_heading: None,
                        frame: frame && !no_frame,
                        outer_style,
                        background: if no_frame { None } else { background },
                        border_colour: stamp_colour,
                        text_colour,
                        inner_border: if no_frame {
                            None
                        } else {
                            let mut inner = StampInnerBorder::new(
                                inner_dimensions.0,
                                inner_dimensions.1,
                                inner_style.style,
                                inner_colour,
                            )?;
                            inner.state = inner_style;
                            Some(inner)
                        },
                        inside_text,
                        inside_text_colour,
                        center_inside_text_vertically: true,
                        image_horizontal_offset_mm: 0.0,
                        image_vertical_offset_mm: 0.0,
                        text_horizontal_offset_mm: 0.0,
                        text_vertical_offset_mm: 0.0,
                        labels: None,
                        auto_expand,
                    });
                }
                "STAMP_ADD_IMG" => {
                    count(c, 6, 12)?;
                    let row = row.as_mut().ok_or("STAMP_ADD_IMG requires ROW_START")?;
                    let overload = stamp_image_overload(c)?;
                    let width = n(c, 0)? + adjust;
                    let height = n(c, 1)? + adjust;
                    if width <= 0.0 || height <= 0.0 {
                        return Err("Adjusted stamp dimensions must be positive".into());
                    }
                    let path = text(c, 2)?;
                    if path.is_empty() {
                        return Err("Stamp image path must not be empty".into());
                    }
                    let active_content_w = pages.last().map(|page| {
                        let bounds = active_bounds_for_page(page, column_mode);
                        bounds.right - bounds.left
                    });
                    let policy_wrap_width_mm = match stamp_text_policy {
                        Some(policy) => Some(policy.wrap_width_mm(width)?),
                        None => None,
                    };
                    let clamped_wrap_w = match (stamp_text_policy, active_content_w) {
                        (Some(policy), Some(max_w)) => {
                            Some(policy.wrap_width_mm_clamped(width, max_w)?)
                        }
                        (Some(policy), None) => Some(policy.wrap_width_mm(width)?),
                        (None, _) => None,
                    };
                    let mut captions = Vec::new();
                    let mut raw_captions = Vec::new();
                    for i in 3..6 {
                        let value = text(c, i)?;
                        if value.trim().is_empty() {
                            captions.push(None);
                            if stamp_text_policy.is_some() {
                                raw_captions.push(None);
                            }
                        } else {
                            let m = MeasuredText::new(&row.font, row.size, value)?;
                            if let Some(wrap_w) = clamped_wrap_w {
                                raw_captions.push(Some(m.clone()));
                                captions.push(Some(m.wrapped_to_width(wrap_w).unwrap_or(m)));
                            } else {
                                captions.push(Some(m));
                            }
                        }
                    }
                    row.items.push(Item {
                        width,
                        height,
                        image: Some(assets.join(path)),
                        options,
                        captions,
                        raw_captions,
                        policy_wrap_width_mm,
                        footer_alignment,
                        footer_padding_mm,
                        heading: None,
                        raw_heading: None,
                        frame: frame && !overload.no_frame,
                        outer_style,
                        background: if overload.no_frame { None } else { background },
                        border_colour: stamp_colour,
                        text_colour,
                        inner_border: if overload.no_frame {
                            None
                        } else {
                            let mut inner = StampInnerBorder::new(
                                inner_dimensions.0,
                                inner_dimensions.1,
                                inner_style.style,
                                inner_colour,
                            )?;
                            inner.state = inner_style;
                            Some(inner)
                        },
                        inside_text: overload
                            .inside_text
                            .filter(|value| !value.trim().is_empty())
                            .map(|value| MeasuredText::new(&row.font, row.size, &value))
                            .transpose()?,
                        inside_text_colour: None,
                        center_inside_text_vertically: false,
                        image_horizontal_offset_mm: overload.image_horizontal_offset_mm,
                        image_vertical_offset_mm: overload.image_vertical_offset_mm,
                        text_horizontal_offset_mm: overload.text_horizontal_offset_mm,
                        text_vertical_offset_mm: overload.text_vertical_offset_mm,
                        labels: None,
                        auto_expand,
                    });
                }
                "STAMP_HEADING_PADDING" | "NATIVE_STAMP_HEADING_PADDING" => {
                    count(c, 1, 1)?;
                    heading_padding = stamp_heading::signed_mm(n(c, 0)?, &c.name)?;
                }
                "STAMP_FOOTER_TXT_ALIGN" | "NATIVE_STAMP_FOOTER_TEXT_ALIGN" => {
                    count(c, 1, 1)?;
                    if c.args[0].quoted {
                        return Err("Footer text alignment must be unquoted".into());
                    }
                    footer_alignment = FooterTextAlignment::parse(&c.args[0].value)?;
                }
                "STAMP_FOOTER_TXT_PAD" | "NATIVE_STAMP_FOOTER_TEXT_PAD" => {
                    count(c, 1, 1)?;
                    footer_padding_mm = stamp_heading::signed_mm(n(c, 0)?, &c.name)?;
                }
                "NATIVE_STAMP_IMAGE_POLICY" => {
                    count(c, 7, 7)?;
                    let padding_unit = match c.args[0].value.to_ascii_uppercase().as_str() {
                        "INHERIT" => options.padding_unit,
                        "MM" => ImagePaddingUnit::Millimetres,
                        "PERCENT" => ImagePaddingUnit::Percent,
                        _ => {
                            return Err(
                                "NATIVE_STAMP_IMAGE_POLICY unit must be MM, PERCENT, or INHERIT"
                                    .into(),
                            );
                        }
                    };
                    let padding_horizontal = if c.args[1].value.eq_ignore_ascii_case("INHERIT") {
                        options.padding_horizontal
                    } else {
                        let val = n(c, 1)?;
                        if val < 0.0 {
                            return Err(
                                "NATIVE_STAMP_IMAGE_POLICY horizontal padding must be >= 0".into(),
                            );
                        }
                        val
                    };
                    let padding_vertical = if c.args[2].value.eq_ignore_ascii_case("INHERIT") {
                        options.padding_vertical
                    } else {
                        let val = n(c, 2)?;
                        if val < 0.0 {
                            return Err(
                                "NATIVE_STAMP_IMAGE_POLICY vertical padding must be >= 0".into()
                            );
                        }
                        val
                    };
                    let stretch_small = match c.args[3].value.to_ascii_uppercase().as_str() {
                        "INHERIT" => options.stretch_small,
                        "STRETCH_SMALL" => true,
                        "NO_STRETCH" => false,
                        _ => {
                            return Err(
                                "NATIVE_STAMP_IMAGE_POLICY stretch must be STRETCH_SMALL, NO_STRETCH, or INHERIT"
                                    .into(),
                            );
                        }
                    };
                    let aspect_ratio = match c.args[4].value.to_ascii_uppercase().as_str() {
                        "INHERIT" => options.aspect_ratio,
                        "PRESERVE" => ImageAspectRatio::Preserve,
                        "FIT" => ImageAspectRatio::Fit,
                        _ => {
                            return Err(
                                "NATIVE_STAMP_IMAGE_POLICY aspect must be PRESERVE, FIT, or INHERIT"
                                    .into(),
                            );
                        }
                    };
                    let grayscale = match c.args[5].value.to_ascii_uppercase().as_str() {
                        "INHERIT" => options.grayscale,
                        "GRAYSCALE" => true,
                        "COLOUR" | "COLOR" => false,
                        _ => {
                            return Err(
                                "NATIVE_STAMP_IMAGE_POLICY colour mode must be COLOUR, GRAYSCALE, or INHERIT"
                                    .into(),
                            );
                        }
                    };
                    let visible = match c.args[6].value.to_ascii_uppercase().as_str() {
                        "INHERIT" => options.visible,
                        "VISIBLE" => true,
                        "HIDDEN" => false,
                        _ => {
                            return Err(
                                "NATIVE_STAMP_IMAGE_POLICY visibility must be VISIBLE, HIDDEN, or INHERIT"
                                    .into(),
                            );
                        }
                    };
                    options = StampImageOptions {
                        padding_unit,
                        padding_horizontal,
                        padding_vertical,
                        stretch_small,
                        aspect_ratio,
                        grayscale,
                        visible,
                        rotation_deg: options.rotation_deg,
                        rotation_fill_rgb: options.rotation_fill_rgb,
                    };
                }
                "NATIVE_STAMP_IMAGE_ROTATE" => {
                    count(c, 1, 1)?;
                    let deg = n(c, 0)?;
                    if !deg.is_finite() {
                        return Err("NATIVE_STAMP_IMAGE_ROTATE angle must be finite".into());
                    }
                    options.rotation_deg =
                        super::stamp_style::normalize_rotation_deg(deg).unwrap_or(0.0);
                }
                "NATIVE_STAMP_IMAGE_LABEL" => {
                    count(c, 5, 5)?;
                    let row = row
                        .as_mut()
                        .ok_or("NATIVE_STAMP_IMAGE_LABEL requires a preceding stamp in a row")?;
                    let item = row
                        .items
                        .last_mut()
                        .ok_or("NATIVE_STAMP_IMAGE_LABEL requires a preceding stamp")?;
                    let font = c.args[0].value.clone();
                    let size = n(c, 1)?;
                    let colour = NamedColour::parse(&c.args[2].value)?;
                    let above_txt = text(c, 3)?;
                    let below_txt = text(c, 4)?;
                    let above = if above_txt.trim().is_empty() {
                        None
                    } else {
                        MeasuredText::new(&font, size, above_txt)?;
                        Some(StampTextSettings::new(above_txt, &font, size, colour))
                    };
                    let below = if below_txt.trim().is_empty() {
                        None
                    } else {
                        MeasuredText::new(&font, size, below_txt)?;
                        Some(StampTextSettings::new(below_txt, &font, size, colour))
                    };
                    if above.is_some() || below.is_some() {
                        let labels = item.labels.get_or_insert_with(StampImageLabels::default);
                        labels.above = above;
                        labels.below = below;
                    }
                }
                "NATIVE_STAMP_IMAGE_SIDE_LABEL" => {
                    count(c, 4, 7)?;
                    let row = row.as_mut().ok_or(
                        "NATIVE_STAMP_IMAGE_SIDE_LABEL requires a preceding stamp in a row",
                    )?;
                    let item = row
                        .items
                        .last_mut()
                        .ok_or("NATIVE_STAMP_IMAGE_SIDE_LABEL requires a preceding stamp")?;
                    let has_size = matches!(c.args.len(), 5 | 7);
                    let has_wrap = matches!(c.args.len(), 6 | 7);
                    let colour_idx = if has_size { 2 } else { 1 };
                    let font = c.args[0].value.clone();
                    let default_size = side_label_cfg
                        .map(|cfg| cfg.default_font_size_pt)
                        .unwrap_or(3.5);
                    let size = if has_size {
                        Some(n(c, 1)?)
                    } else {
                        Some(default_size)
                    };
                    let colour = NamedColour::parse(&c.args[colour_idx].value)?;
                    let (wrap_width_mm, max_lines, left_idx, right_idx) = if has_wrap {
                        let w = n(c, colour_idx + 1)?;
                        let ml = n(c, colour_idx + 2)? as usize;
                        (
                            Some(w.max(1.0)),
                            Some(ml.max(1)),
                            colour_idx + 3,
                            colour_idx + 4,
                        )
                    } else {
                        (
                            side_label_cfg.map(|cfg| cfg.default_wrap_width_mm),
                            side_label_cfg.map(|cfg| cfg.default_max_lines),
                            colour_idx + 1,
                            colour_idx + 2,
                        )
                    };
                    let left_txt = text(c, left_idx)?;
                    let right_txt = text(c, right_idx)?;
                    let left = if left_txt.trim().is_empty() {
                        None
                    } else {
                        Some(StampSideLabelSettings::new(left_txt, &font, size, colour))
                    };
                    let right = if right_txt.trim().is_empty() {
                        None
                    } else {
                        Some(StampSideLabelSettings::new(right_txt, &font, size, colour))
                    };
                    if left.is_some() || right.is_some() {
                        let labels = item.labels.get_or_insert_with(StampImageLabels::default);
                        labels.left = left;
                        labels.right = right;
                        labels.clamp_to_page_bounds = true;
                        if wrap_width_mm.is_some() {
                            labels.wrap_width_mm = wrap_width_mm;
                        }
                        if max_lines.is_some() {
                            labels.max_lines = max_lines;
                        }
                    }
                }
                "TEXT_LINE_LEADING" => {
                    count(c, 1, 1)?;
                    if n(c, 0)? != 0.0 {
                        return Err(
                            "Only TEXT_LINE_LEADING (0) is currently supported; nonzero leading is not ignored"
                                .into(),
                        );
                    }
                }
                "STAMP_HEADING" | "STAMP_HEADING_VA" => {
                    count(c, 3, 4)?;
                    if command_index == 0
                        || !matches!(
                            commands[command_index - 1].name.as_str(),
                            "STAMP_ADD_IMG" | "STAMP_ADD"
                        )
                    {
                        return Err(format!("{} must immediately follow STAMP_ADD_IMG", c.name));
                    }
                    let item = row
                        .as_mut()
                        .and_then(|r| r.items.last_mut())
                        .ok_or("STAMP_HEADING_VA must follow a stamp")?;
                    if c.args[0].quoted {
                        return Err("Heading font must be unquoted".into());
                    }
                    let active_content_w = pages.last().map(|page| {
                        let bounds = active_bounds_for_page(page, column_mode);
                        bounds.right - bounds.left
                    });
                    let mut measured = MeasuredText::new(&c.args[0].value, n(c, 1)?, text(c, 2)?)?;
                    if let Some(policy) = stamp_text_policy {
                        item.raw_heading = Some(measured.clone());
                        let wrap_w = match active_content_w {
                            Some(max_w) => policy.wrap_width_mm_clamped(item.width, max_w)?,
                            None => policy.wrap_width_mm(item.width)?,
                        };
                        measured = measured.wrapped_to_width(wrap_w).unwrap_or(measured);
                    }
                    // AlbumEasy's heading gap is one font-size unit to the last baseline.
                    let gap = super::units::points_to_mm(measured.size_pt) + heading_padding;
                    item.heading = Some(StampHeading::new(
                        measured,
                        if c.name == "STAMP_HEADING" {
                            HeadingMode::Local
                        } else {
                            HeadingMode::Aligned
                        },
                        if c.args.len() == 4 { n(c, 3)? } else { 0.0 },
                        gap,
                        heading_colour,
                    )?);
                }
                "PAGE_COLUMN_START" | "NATIVE_PAGE_COLUMN_START" => {
                    if pages.is_empty() {
                        return Err("PAGE_COLUMN_START requires PAGE_START".into());
                    }
                    if column_mode.is_some() {
                        return Err(
                            "Nested PAGE_COLUMN_START is not supported; call PAGE_COLUMN_STOP first"
                                .into(),
                        );
                    }
                    flush_onto_pages(
                        &mut row,
                        &mut pages,
                        &mut top,
                        &page_settings,
                        total,
                        generation_date,
                        None,
                    )?;
                    let page = pages
                        .last()
                        .ok_or("PAGE_COLUMN_START requires PAGE_START")?;
                    // AlbumEasy PAGE_COLUMN_START measures left_pct and explicit outer_l/outer_r
                    // padding from the inner border area (before ALBUM_PAGES_SPACING horizontal inset).
                    let h_space = page.settings.spacing().horizontal_mm();
                    let full_bounds = Bounds {
                        left: (page.layout.content_bounds.left - h_space)
                            .max(page.layout.margin_bounds.left),
                        right: (page.layout.content_bounds.right + h_space)
                            .min(page.layout.margin_bounds.right),
                        bottom: page.layout.content_bounds.bottom,
                        top: page.layout.content_bounds.top,
                    };
                    let (left_bounds, right_bounds) =
                        parse_column_start_bounds(c, full_bounds, h_space)?;
                    column_mode = Some(ColumnModeState {
                        active_col: 0,
                        left_bounds,
                        right_bounds,
                        start_y: top,
                        left_bottom_y: top,
                        start_page_index: pages.len().saturating_sub(1),
                    });
                }
                "PAGE_COLUMN_NEXT" | "NATIVE_PAGE_COLUMN_NEXT" => {
                    count(c, 0, 0)?;
                    let Some(col) = column_mode else {
                        return Err("PAGE_COLUMN_NEXT requires PAGE_COLUMN_START".into());
                    };
                    if col.active_col != 0 {
                        return Err(
                            "PAGE_COLUMN_NEXT already called for this column section; call PAGE_COLUMN_STOP first"
                                .into(),
                        );
                    }
                    flush_onto_pages(
                        &mut row,
                        &mut pages,
                        &mut top,
                        &page_settings,
                        total,
                        generation_date,
                        Some(col.left_bounds),
                    )?;
                    let mut updated = col;
                    updated.left_bottom_y = top;
                    updated.active_col = 1;
                    if pages.len().saturating_sub(1) == updated.start_page_index {
                        top = updated.start_y;
                    } else if let Some(page) = pages.last() {
                        top = page.layout.content_bounds.top;
                    }
                    column_mode = Some(updated);
                }
                "PAGE_COLUMN_STOP" | "NATIVE_PAGE_COLUMN_STOP" => {
                    count(c, 0, 0)?;
                    let Some(col) = column_mode else {
                        return Err("PAGE_COLUMN_STOP without matching PAGE_COLUMN_START".into());
                    };
                    flush_onto_pages(
                        &mut row,
                        &mut pages,
                        &mut top,
                        &page_settings,
                        total,
                        generation_date,
                        Some(col.active_bounds()),
                    )?;
                    column_mode = None;
                    if col.active_col == 1 && pages.len().saturating_sub(1) == col.start_page_index
                    {
                        top = top.min(col.left_bottom_y);
                    }
                }
                "PAGE_RULE_H" => {
                    count(c, 1, 3)?;
                    if pages.is_empty() {
                        return Err("PAGE_RULE_H requires PAGE_START".into());
                    }
                    flush_onto_pages(
                        &mut row,
                        &mut pages,
                        &mut top,
                        &page_settings,
                        total,
                        generation_date,
                        column_mode.map(|cm| cm.active_bounds()),
                    )?;
                    let page = pages.last_mut().ok_or("PAGE_RULE_H requires PAGE_START")?;
                    let active_bounds = active_bounds_for_page(page, column_mode);
                    let thickness = n(c, 0)?;
                    if thickness < 0.0 {
                        return Err("PAGE_RULE_H thickness must be nonnegative".into());
                    }
                    let (inset, vspace) = match c.args.len() {
                        1 => (0.0, 0.0),
                        2 => (0.0, n(c, 1)?),
                        _ => (n(c, 1)?, n(c, 2)?),
                    };
                    let left = active_bounds.left + inset;
                    let right = active_bounds.right - inset;
                    if left >= right {
                        return Err("PAGE_RULE_H horizontal inset leaves no rule width".into());
                    }
                    let y = top - thickness / 2.0;
                    page.rules
                        .push(((left, y), (right, y), thickness, border_colour));
                    top -= thickness + vspace;
                    if !top.is_finite() || top < active_bounds.bottom || top > active_bounds.top {
                        return Err("PAGE_RULE_H exceeds content bounds".into());
                    }
                }
                "NATIVE_TEXT_BLOCK_START" => {
                    if c.args.len() != 2 {
                        return Err("NATIVE_TEXT_BLOCK_START requires options and body".into());
                    }
                    if pages.is_empty() {
                        return Err("NATIVE_TEXT_BLOCK_START requires PAGE_START".into());
                    }
                    flush_onto_pages(
                        &mut row,
                        &mut pages,
                        &mut top,
                        &page_settings,
                        total,
                        generation_date,
                        column_mode.map(|cm| cm.active_bounds()),
                    )?;
                    let page = pages
                        .last()
                        .ok_or("NATIVE_TEXT_BLOCK_START requires PAGE_START")?;
                    let content_bounds = active_bounds_for_page(page, column_mode);
                    let style = super::text_block::parse_header_options(
                        &c.args[0].value,
                        page_text_colour,
                    )?;
                    let layout = super::text_block::layout_text_block(
                        &style,
                        &c.args[1].value,
                        content_bounds,
                        top,
                    )?;
                    apply_text_block_layout(
                        &mut pages,
                        &mut top,
                        &page_settings,
                        total,
                        generation_date,
                        layout,
                    )?;
                }
                "PAGE_TEXT_PARAGRAPH_START" => {
                    // Last argument is the collected paragraph body attached by input_commands().
                    if c.args.len() < 3 {
                        return Err(
                            "PAGE_TEXT_PARAGRAPH_START requires font, size, and body".into()
                        );
                    }
                    if pages.is_empty() {
                        return Err("PAGE_TEXT_PARAGRAPH_START requires PAGE_START".into());
                    }
                    flush_onto_pages(
                        &mut row,
                        &mut pages,
                        &mut top,
                        &page_settings,
                        total,
                        generation_date,
                        column_mode.map(|cm| cm.active_bounds()),
                    )?;
                    let page = pages
                        .last()
                        .ok_or("PAGE_TEXT_PARAGRAPH_START requires PAGE_START")?;
                    let content_bounds = active_bounds_for_page(page, column_mode);
                    let body = c.args.last().map(|a| a.value.as_str()).unwrap_or("");
                    let header_len = c.args.len() - 1;
                    let font = &c.args[0].value;
                    let size_pt = n(c, 1)?;
                    let parse_para_align = |raw: &str| match raw.to_ascii_uppercase().as_str() {
                        "CENTRE" | "CENTER" => super::text_block::TextBlockAlign::Center,
                        "RIGHT" => super::text_block::TextBlockAlign::Right,
                        "JUSTIFIED" | "JUSTIFY" => super::text_block::TextBlockAlign::Justified,
                        _ => super::text_block::TextBlockAlign::Left,
                    };
                    let (align, left_pad, vspace, right_pad) = if header_len == 2 {
                        (super::text_block::TextBlockAlign::Left, 0.0, 2.0, 0.0)
                    } else if n(c, 2).is_ok() {
                        // Official AlbumEasy order: (font size vspace [align [left_pad [right_pad]]])
                        let vs = n(c, 2)?;
                        let al = if header_len > 3 {
                            parse_para_align(&c.args[3].value)
                        } else {
                            super::text_block::TextBlockAlign::Left
                        };
                        let lp = if header_len > 4 { n(c, 4)? } else { 0.0 };
                        let rp = if header_len > 5 { n(c, 5)? } else { lp };
                        (al, lp, vs, rp)
                    } else {
                        // Generator/Wikipedia order: (font size ALIGN [left_pad [vspace [right_pad]]])
                        let al = parse_para_align(&c.args[2].value);
                        let lp = if header_len > 3 { n(c, 3)? } else { 0.0 };
                        let vs = if header_len > 4 { n(c, 4)? } else { 2.0 };
                        let rp = if header_len > 5 { n(c, 5)? } else { lp };
                        (al, lp, vs, rp)
                    };
                    if !body.trim().is_empty() {
                        let content_w = content_bounds.right - content_bounds.left;
                        let para_w = content_w - left_pad - right_pad;
                        if para_w <= 2.0 {
                            return Err(
                                "PAGE_TEXT_PARAGRAPH_START padding leaves no text width".into()
                            );
                        }
                        let layout = super::text_block::layout_legacy_paragraph(
                            font,
                            size_pt,
                            align,
                            page_text_colour,
                            left_pad,
                            right_pad,
                            vspace,
                            body,
                            content_bounds,
                            top,
                        )?;
                        apply_text_block_layout(
                            &mut pages,
                            &mut top,
                            &page_settings,
                            total,
                            generation_date,
                            layout,
                        )?;
                    }
                }
                "PAGE_VSPACE" | "PAGE_TEXT" | "PAGE_TEXT_CENTRE" | "PAGE_TEXT_RIGHT" => {
                    if pages.is_empty() {
                        return Err("Page content requires PAGE_START".into());
                    }
                    flush_onto_pages(
                        &mut row,
                        &mut pages,
                        &mut top,
                        &page_settings,
                        total,
                        generation_date,
                        column_mode.map(|cm| cm.active_bounds()),
                    )?;
                    if c.name.to_uppercase() == "PAGE_VSPACE" {
                        count(c, 1, 1)?;
                        let vspace = n(c, 0)?;
                        let page = pages.last_mut().ok_or("Page content requires PAGE_START")?;
                        let active_bounds = active_bounds_for_page(page, column_mode);
                        if vspace >= 0.0
                            && top - vspace < active_bounds.bottom
                            && page.had_native_flow_override
                        {
                            // A rotated or auto-expanded row on this page consumed more height
                            // than the classic `.txt` layout predicted; clamp the trailing spacer
                            // so the following row or header cleanly paginates onto the next page.
                            top = active_bounds.bottom;
                        } else {
                            top -= vspace;
                        }
                    } else {
                        count(c, 3, 4)?;
                        let vspace = if c.args.len() == 4 { n(c, 3)? } else { 0.0 };
                        let raw_measured =
                            MeasuredText::new(&c.args[0].value, n(c, 1)?, text(c, 2)?)?;
                        let align = match c.name.to_uppercase().as_str() {
                            "PAGE_TEXT" => 0,
                            "PAGE_TEXT_RIGHT" => 2,
                            _ => 1,
                        };
                        let needs_new_page = {
                            let page = pages.last().ok_or("Page content requires PAGE_START")?;
                            let active_bounds = active_bounds_for_page(page, column_mode);
                            let width = active_bounds.right - active_bounds.left;
                            let measured =
                                if raw_measured.lines.iter().any(|line| line.width_mm > width) {
                                    raw_measured.wrapped_to_width(width)?
                                } else {
                                    raw_measured.clone()
                                };
                            let preview = positioned(
                                measured,
                                active_bounds.left,
                                top,
                                width,
                                align,
                                page_text_colour,
                            );
                            let at_page_top = top >= active_bounds.top - 1.0;
                            page.had_native_flow_override
                                && !at_page_top
                                && (preview.bounds.bottom - vspace) < active_bounds.bottom
                        };
                        if needs_new_page {
                            let new_page_num = pages.len() + 1;
                            let layout = page_settings.resolve_with_context(
                                new_page_num,
                                total.max(new_page_num),
                                generation_date,
                            )?;
                            top = layout.content_bounds.top;
                            column_mode = None;
                            pages.push(ImportedPdfPage {
                                settings: page_settings.clone(),
                                layout,
                                images: Vec::new(),
                                text: Vec::new(),
                                frames: Vec::new(),
                                backgrounds: Vec::new(),
                                inner_borders: Vec::new(),
                                rules: Vec::new(),
                                had_native_flow_override: false,
                            });
                        }
                        let page = pages.last_mut().ok_or("Page content requires PAGE_START")?;
                        let active_bounds = active_bounds_for_page(page, column_mode);
                        let width = active_bounds.right - active_bounds.left;
                        let measured =
                            if raw_measured.lines.iter().any(|line| line.width_mm > width) {
                                raw_measured.wrapped_to_width(width)?
                            } else {
                                raw_measured
                            };
                        let block = positioned(
                            measured,
                            active_bounds.left,
                            top,
                            width,
                            align,
                            page_text_colour,
                        );
                        top = block.bounds.bottom - vspace;
                        page.text.push(block);
                    }
                    let page = pages.last().ok_or("Page content requires PAGE_START")?;
                    let active_bounds = active_bounds_for_page(page, column_mode);
                    if !top.is_finite() || top < active_bounds.bottom || top > active_bounds.top {
                        return Err("Page text/space exceeds content bounds".into());
                    }
                }
                _ if c.name.starts_with("ALBUM_PAGES_")
                    || (c.name.starts_with("COLOR_ALBUM_")
                        && !matches!(c.name.to_uppercase().as_str(), "COLOR_ALBUM_BORDER"))
                    || matches!(
                        c.name.to_uppercase().as_str(),
                        "COLOUR_ALBUM_FOOTER"
                            | "COLOUR_ALBUM_MARGIN_TXT"
                            | "COLOUR_ALBUM_HEADER"
                            | "COLOUR_ALBUM_TITLE"
                            | "COLOUR_ALBUM_DECORATIVE_BORDER"
                            | "NATIVE_PAGE_MARGINS"
                            | "NATIVE_PAGES_MARGINS"
                            | "NATIVE_PAGE_MARGINSE"
                            | "NATIVE_PAGES_MARGINSE"
                            | "NATIVE_PAGE_SPACING"
                            | "NATIVE_PAGES_SPACING"
                            | "NATIVE_PAGE_DECORATIVE_BORDER"
                            | "NATIVE_DECORATIVE_BORDER_COLOR"
                            | "NATIVE_DECORATIVE_BORDER_COLOUR"
                            | "ALBUM_AUTHOR"
                            | "ALBUM_TITLE"
                    ) =>
                {
                    if !pages.is_empty() {
                        return Err(
                            "Changing page settings after PAGE_START is not implemented".into()
                        );
                    }
                }
                _ => return Err(format!("Unsupported AlbumEasy command {}", c.name)),
            }
            Ok(())
        })();
        result.map_err(|e| format!("{} ({}): {e}", c.location(), c.name))?;
    }
    if pages.is_empty() {
        return Err("No pages".into());
    }
    flush_onto_pages(
        &mut row,
        &mut pages,
        &mut top,
        &page_settings,
        total,
        generation_date,
        column_mode.map(|cm| cm.active_bounds()),
    )?;
    let final_total = pages.len();
    if final_total > total {
        for (index, page) in pages.iter_mut().enumerate() {
            let refreshed =
                page.settings
                    .resolve_with_context(index + 1, final_total, generation_date)?;
            page.layout.header_number = refreshed.header_number;
            page.layout.footer_number = refreshed.footer_number;
        }
    }
    Ok((settings, pages))
}

#[cfg(test)]
#[path = "albumeasy_tests.rs"]
mod tests;
