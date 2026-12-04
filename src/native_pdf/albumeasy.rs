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
    stamp_style::{NATIVE_STAMP_STYLE_MARKER, StampNativeStyle},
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
    } else if upper.starts_with("PAGE_TEXT") {
        "Supported page text commands are PAGE_TEXT, PAGE_TEXT_CENTRE, PAGE_TEXT_RIGHT, and PAGE_TEXT_PARAGRAPH_START / PAGE_TEXT_PARAGRAPH_END."
            .to_string()
    } else if upper.starts_with("COLOR_") || upper.starts_with("COLOUR_") {
        "Supported color commands include COLOR_ALBUM_BORDER, COLOR_ALBUM_TITLE, COLOR_ALBUM_HEADER, COLOR_ALBUM_FOOTER, COLOR_STAMP_BORDER, COLOR_STAMP_TEXT, COLOR_STAMP_HEADING, and COLOR_STAMP_BACKGROUND (both COLOR_ and COLOUR_ spellings work)."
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
    } else if lower.contains("page_text_paragraph") {
        "Make sure every PAGE_TEXT_PARAGRAPH_START has a matching PAGE_TEXT_PARAGRAPH_END on its own line."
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

/// Remove any old auto-generated page banners directly preceding each page start
/// and emit fresh, uniform `####` + `### Page N - <Series> ###` banners for every page.
fn regenerate_stampalbum_page_banners(lines: &mut Vec<String>) {
    let mut page_starts: Vec<usize> = Vec::new();
    let mut in_paragraph = false;
    for (idx, line) in lines.iter().enumerate() {
        let trimmed = strip_comment(line).trim().trim_end_matches(';').trim();
        if in_paragraph {
            if trimmed.eq_ignore_ascii_case("PAGE_TEXT_PARAGRAPH_END") {
                in_paragraph = false;
            }
            continue;
        }
        let cmd = trimmed
            .split('(')
            .next()
            .unwrap_or(trimmed)
            .trim()
            .to_ascii_uppercase();
        if cmd == "PAGE_TEXT_PARAGRAPH_START" {
            in_paragraph = true;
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
    let mut in_paragraph = false;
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

    for (index, &raw) in raw_lines.iter().enumerate() {
        let trimmed_upper = strip_comment(raw).trim().trim_end_matches(';').trim();
        if in_paragraph {
            flush_legacy_comment_block(&mut legacy_block, &mut lines, &mut changes);
            lines.push(raw.trim_end().to_string());
            if trimmed_upper.eq_ignore_ascii_case("PAGE_TEXT_PARAGRAPH_END") {
                in_paragraph = false;
                supported_commands += 1;
            }
            continue;
        }
        if trimmed_upper.is_empty() {
            let trimmed_raw = raw.trim();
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
            in_paragraph = true;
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
            if let Some(ref style) = active_style {
                let pre = style.emit_pre_commands();
                let post_count = style.emit_post_commands().len();
                let cmd_total = pre.len() + post_count + usize::from(style.wants_no_frame());
                if !pre.is_empty() {
                    lines.extend(pre);
                }
                changes.push(ConversionChange {
                    line: index + 1,
                    kind: "expanded_stamp_style".to_string(),
                    before: None,
                    after: format!("Applied {cmd_total} per-stamp Native PDF style command(s)"),
                    note: "Expanded per-stamp Native PDF style overrides from SQLite".to_string(),
                });
            }
            if let Some((native_name, upgraded)) =
                upgrade_command_to_native(&cmd_name, trimmed_upper, raw)
            {
                let final_upgraded = if active_style
                    .as_ref()
                    .is_some_and(StampNativeStyle::wants_no_frame)
                {
                    append_no_frame_if_needed(&upgraded)
                } else {
                    upgraded
                };
                let line_no = index + 1;
                changes.push(ConversionChange {
                    line: line_no,
                    kind: "upgraded_to_native".to_string(),
                    before: Some(raw.trim_end().to_string()),
                    after: final_upgraded.clone(),
                    note: format!("Upgraded {cmd_name} -> {native_name}"),
                });
                lines.push(final_upgraded);
            } else if active_style
                .as_ref()
                .is_some_and(StampNativeStyle::wants_no_frame)
            {
                lines.push(append_no_frame_if_needed(raw));
            } else {
                lines.push(raw.trim_end().to_string());
            }
            if let Some(style) = active_style {
                post_stamp_style = Some(style);
            } else if matches!(cmd_name.as_str(), "STAMP_HEADING" | "STAMP_HEADING_VA") {
                flush_post_stamp_style(&mut post_stamp_style, &mut lines);
            }
        } else {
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
    regenerate_stampalbum_page_banners(&mut lines);
    let content = format!("{}\n", lines.join("\n"));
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
    let mut in_paragraph = false;
    for (index, raw) in source.lines().enumerate() {
        let line = strip_comment(raw).trim().trim_end_matches(';').trim();
        if in_paragraph {
            lines.push(raw.trim_end().to_string());
            if line.eq_ignore_ascii_case("PAGE_TEXT_PARAGRAPH_END") {
                in_paragraph = false;
            }
            continue;
        }
        if line.is_empty() {
            lines.push(raw.to_string());
            continue;
        }
        let command = command(line, index + 1)?;
        if command
            .name
            .eq_ignore_ascii_case("PAGE_TEXT_PARAGRAPH_START")
        {
            in_paragraph = true;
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
            | "COLOR_STAMP_TEXT"
            | "COLOUR_STAMP_TEXT"
            | "COLOR_STAMP_HEADING"
            | "COLOUR_STAMP_HEADING"
            | "COLOR_STAMP_BACKGROUND"
            | "COLOUR_STAMP_BACKGROUND"
            | "NATIVE_STAMP_BACKGROUND"
            | "STAMP_BOXES_SIZE_ADJUST"
            | "NATIVE_STAMP_BOX_SIZE_ADJUST_DELTA"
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
            | "PAGE_TEXT"
            | "PAGE_TEXT_CENTRE"
            | "PAGE_TEXT_RIGHT"
            | "PAGE_TEXT_PARAGRAPH_START"
            | "PAGE_TEXT_PARAGRAPH_END"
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

fn input_commands(source: &str) -> Result<Vec<Command>> {
    let mut commands = Vec::new();
    let mut group: Option<Vec<(usize, String)>> = None;
    let mut group_open = false;
    let mut page_seen = false;
    let mut first_statement_seen = false;
    let mut open_paragraph: Option<(Command, Vec<String>)> = None;
    for (index, raw) in source.lines().enumerate() {
        let line_number = index + 1;
        if let Some((mut para_cmd, mut body_lines)) = open_paragraph.take() {
            let trimmed = strip_comment(raw).trim().trim_end_matches(';').trim();
            if trimmed.eq_ignore_ascii_case("PAGE_TEXT_PARAGRAPH_END") {
                let joined = body_lines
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
        let line = strip_comment(raw).trim().trim_end_matches(';').trim();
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
    footer_alignment: FooterTextAlignment,
    footer_padding_mm: f64,
    heading: Option<StampHeading>,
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

fn flush(
    row: &mut Option<Row>,
    page: &mut ImportedPdfPage,
    top: &mut f64,
    spacing: f64,
) -> Result<()> {
    let Some(mut row) = row.take() else {
        return Ok(());
    };
    if row.items.is_empty() {
        return Ok(());
    }
    let available = page.layout.content_bounds.right - page.layout.content_bounds.left;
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
                RowAlignment::Left => page.layout.content_bounds.left,
                RowAlignment::Right => page.layout.content_bounds.right - used,
                RowAlignment::Center | RowAlignment::Justified => {
                    page.layout.content_bounds.left + (available - used) / 2.0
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
                RowAlignment::Left => page.layout.content_bounds.left,
                RowAlignment::Right => page.layout.content_bounds.right - used,
                RowAlignment::Justified if count > 1 => {
                    let jg = (available - sum) / (count - 1) as f64;
                    return flush_with_gap(
                        row,
                        page,
                        top,
                        spacing,
                        jg,
                        page.layout.content_bounds.left,
                    );
                }
                RowAlignment::Center | RowAlignment::Justified => {
                    page.layout.content_bounds.left + (available - used) / 2.0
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
                (
                    0.0,
                    page.layout.content_bounds.left + (available - sum) / 2.0,
                )
            } else {
                let g = (available - sum) / (count - 1) as f64;
                (g, page.layout.content_bounds.left)
            }
        }
    };
    flush_with_gap(row, page, top, spacing, gap, left)
}

fn flush_with_gap(
    row: Row,
    page: &mut ImportedPdfPage,
    top: &mut f64,
    spacing: f64,
    gap: f64,
    mut left: f64,
) -> Result<()> {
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
    let lefts = row
        .items
        .iter()
        .map(|item| {
            let position = left;
            left += item.width + gap;
            position
        })
        .collect::<Vec<_>>();
    let layout = stamp_heading::layout_row(
        page.layout.content_bounds,
        *top,
        &row_items,
        &lefts,
        row.vertical,
    )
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
            page.images.push(StampImageSettings {
                image_path,
                box_bounds: image_bounds,
                image_scale_pt_per_pixel: 1.0,
                options: item.options,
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

fn sanitize_for_winansi(text: &str) -> String {
    use oxidize_pdf::text::TextEncoding;
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        if ch == '\n' || ch == '\r' {
            out.push('\n');
            continue;
        }
        if ch.is_control() {
            out.push(' ');
            continue;
        }
        let s = ch.to_string();
        if TextEncoding::WinAnsiEncoding.encode_strict(&s).is_ok() {
            out.push(ch);
        } else {
            let replacement = match ch {
                '\u{2010}' | '\u{2011}' | '\u{2012}' | '\u{2212}' => "-",
                '\u{00A0}' | '\u{2009}' | '\u{202F}' => " ",
                '\u{2032}' => "'",
                '\u{2033}' => "\"",
                '\u{00D7}' => "x",
                _ => "?",
            };
            out.push_str(replacement);
        }
    }
    out
}

fn measure_paragraph_text(font: &str, size_pt: f64, text: &str) -> Result<MeasuredText> {
    match MeasuredText::new(font, size_pt, text) {
        Ok(m) => Ok(m),
        Err(_) => {
            let cleaned = sanitize_for_winansi(text);
            MeasuredText::new(font, size_pt, &cleaned)
        }
    }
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
    let mut options = StampImageOptions {
        padding_unit: ImagePaddingUnit::Millimetres,
        padding_horizontal: 0.7,
        padding_vertical: 0.7,
        stretch_small: false,
        aspect_ratio: ImageAspectRatio::Fit,
        grayscale: false,
        visible: true,
    };
    let mut frame = true;
    let mut background = None;
    let mut stamp_colour = NamedColour::parse("black")?;
    let mut text_colour = stamp_colour;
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
    for (command_index, c) in commands.iter().enumerate() {
        let result = (|| -> Result<()> {
            match c.name.to_uppercase().as_str() {
                "PAGE_START"
                | "PAGE_START_VAR"
                | "NATIVE_PAGE_START_VAR"
                | "NATIVE_PAGE_BREAK"
                | "NATIVE_PAGE_START" => {
                    if let Some(page) = pages.last_mut() {
                        flush(
                            &mut row,
                            page,
                            &mut top,
                            page_settings.spacing().vertical_mm(),
                        )?;
                    }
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
                    let layout = page_settings.resolve_with_context(
                        pages.len() + 1,
                        total,
                        generation_date,
                    )?;
                    top = layout.content_bounds.top;
                    pages.push(ImportedPdfPage {
                        layout,
                        images: Vec::new(),
                        text: Vec::new(),
                        frames: Vec::new(),
                        backgrounds: Vec::new(),
                        inner_borders: Vec::new(),
                        rules: Vec::new(),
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
                        } else if let Some(page) = pages.last_mut() {
                            flush(
                                &mut row,
                                page,
                                &mut top,
                                page_settings.spacing().vertical_mm(),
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
                    ) = restore_stamp_settings(&mut saved_stamp_settings, &c.name)?;
                }
                "COLOR_STAMP_BORDER"
                | "COLOUR_STAMP_BORDER"
                | "COLOR_STAMP_TEXT"
                | "COLOUR_STAMP_TEXT"
                | "COLOR_STAMP_HEADING"
                | "COLOUR_STAMP_HEADING" => {
                    count(c, 1, 1)?;
                    let colour = NamedColour::parse(&c.args[0].value)?;
                    match c.name.to_uppercase().as_str() {
                        "COLOR_STAMP_BORDER" | "COLOUR_STAMP_BORDER" => stamp_colour = colour,
                        "COLOR_STAMP_TEXT" | "COLOUR_STAMP_TEXT" => text_colour = colour,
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
                        let new_layout =
                            page_settings.resolve_with_context(page_num, total, generation_date)?;
                        top = new_layout.content_bounds.top;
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
                    let page = pages.last_mut().ok_or("Row requires PAGE_START")?;
                    flush(
                        &mut row,
                        page,
                        &mut top,
                        page_settings.spacing().vertical_mm(),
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
                        footer_alignment,
                        footer_padding_mm,
                        heading: None,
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
                    let (inside_text, inside_text_colour, captions) = if legacy_us1847 {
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
                        (measured, Some(box_colour), vec![None, None, None])
                    } else {
                        let measured_inside = if inside_raw.trim().is_empty() {
                            None
                        } else {
                            let m = measure_paragraph_text(&row.font, row.size, inside_raw)?;
                            let wrap_w = (width - 2.0).max(2.0);
                            Some(m.wrapped_to_width(wrap_w).unwrap_or(m))
                        };
                        let mut caps = Vec::new();
                        for i in 3..6 {
                            let value = text(c, i)?;
                            let measured = if value.trim().is_empty() {
                                None
                            } else {
                                let m = MeasuredText::new(&row.font, row.size, value)?;
                                if let Some(policy) = stamp_text_policy {
                                    let wrap_w = policy.wrap_width_mm(width)?;
                                    Some(m.wrapped_to_width(wrap_w).unwrap_or(m))
                                } else {
                                    Some(m)
                                }
                            };
                            caps.push(measured);
                        }
                        (measured_inside, None, caps)
                    };
                    row.items.push(Item {
                        width,
                        height,
                        image: None,
                        options,
                        captions,
                        footer_alignment,
                        footer_padding_mm,
                        heading: None,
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
                    let mut captions = Vec::new();
                    for i in 3..6 {
                        let value = text(c, i)?;
                        let measured = if value.trim().is_empty() {
                            None
                        } else {
                            let m = MeasuredText::new(&row.font, row.size, value)?;
                            if let Some(policy) = stamp_text_policy {
                                let wrap_w = policy.wrap_width_mm(width)?;
                                Some(m.wrapped_to_width(wrap_w).unwrap_or(m))
                            } else {
                                Some(m)
                            }
                        };
                        captions.push(measured);
                    }
                    row.items.push(Item {
                        width,
                        height,
                        image: Some(assets.join(path)),
                        options,
                        captions,
                        footer_alignment,
                        footer_padding_mm,
                        heading: None,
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
                    };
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
                    let mut measured = MeasuredText::new(&c.args[0].value, n(c, 1)?, text(c, 2)?)?;
                    if let Some(policy) = stamp_text_policy {
                        let wrap_w = policy.wrap_width_mm(item.width)?;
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
                "PAGE_RULE_H" => {
                    count(c, 1, 3)?;
                    let page = pages.last_mut().ok_or("PAGE_RULE_H requires PAGE_START")?;
                    flush(
                        &mut row,
                        page,
                        &mut top,
                        page_settings.spacing().vertical_mm(),
                    )?;
                    let thickness = n(c, 0)?;
                    if thickness < 0.0 {
                        return Err("PAGE_RULE_H thickness must be nonnegative".into());
                    }
                    let (inset, vspace) = match c.args.len() {
                        1 => (0.0, 0.0),
                        2 => (0.0, n(c, 1)?),
                        _ => (n(c, 1)?, n(c, 2)?),
                    };
                    let left = page.layout.content_bounds.left + inset;
                    let right = page.layout.content_bounds.right - inset;
                    if left >= right {
                        return Err("PAGE_RULE_H horizontal inset leaves no rule width".into());
                    }
                    let y = top - thickness / 2.0;
                    page.rules
                        .push(((left, y), (right, y), thickness, border_colour));
                    top -= thickness + vspace;
                    if !top.is_finite()
                        || top < page.layout.content_bounds.bottom
                        || top > page.layout.content_bounds.top
                    {
                        return Err("PAGE_RULE_H exceeds content bounds".into());
                    }
                }
                "PAGE_TEXT_PARAGRAPH_START" => {
                    // Last argument is the collected paragraph body attached by input_commands().
                    if c.args.len() < 3 {
                        return Err(
                            "PAGE_TEXT_PARAGRAPH_START requires font, size, and body".into()
                        );
                    }
                    let page = pages
                        .last_mut()
                        .ok_or("PAGE_TEXT_PARAGRAPH_START requires PAGE_START")?;
                    flush(
                        &mut row,
                        page,
                        &mut top,
                        page_settings.spacing().vertical_mm(),
                    )?;
                    let body = c.args.last().map(|a| a.value.as_str()).unwrap_or("");
                    let header_len = c.args.len() - 1;
                    let font = &c.args[0].value;
                    let size_pt = n(c, 1)?;
                    let (align, left_pad, vspace, right_pad) = if header_len == 2 {
                        (0usize, 0.0, 2.0, 0.0)
                    } else if n(c, 2).is_ok() {
                        // Official AlbumEasy order: (font size vspace [align [left_pad [right_pad]]])
                        let vs = n(c, 2)?;
                        let al = if header_len > 3 {
                            match c.args[3].value.to_ascii_uppercase().as_str() {
                                "CENTRE" | "CENTER" => 1,
                                "RIGHT" => 2,
                                _ => 0,
                            }
                        } else {
                            0
                        };
                        let lp = if header_len > 4 { n(c, 4)? } else { 0.0 };
                        let rp = if header_len > 5 { n(c, 5)? } else { lp };
                        (al, lp, vs, rp)
                    } else {
                        // Generator/Wikipedia order: (font size ALIGN [left_pad [vspace [right_pad]]])
                        let al = match c.args[2].value.to_ascii_uppercase().as_str() {
                            "CENTRE" | "CENTER" => 1,
                            "RIGHT" => 2,
                            _ => 0,
                        };
                        let lp = if header_len > 3 { n(c, 3)? } else { 0.0 };
                        let vs = if header_len > 4 { n(c, 4)? } else { 2.0 };
                        let rp = if header_len > 5 { n(c, 5)? } else { lp };
                        (al, lp, vs, rp)
                    };
                    if !body.trim().is_empty() {
                        let content_w =
                            page.layout.content_bounds.right - page.layout.content_bounds.left;
                        let para_w = content_w - left_pad - right_pad;
                        if para_w <= 2.0 {
                            return Err(
                                "PAGE_TEXT_PARAGRAPH_START padding leaves no text width".into()
                            );
                        }
                        let raw_measured = measure_paragraph_text(font, size_pt, body)?;
                        let wrapped = raw_measured.wrapped_to_width(para_w)?;
                        let block = positioned(
                            wrapped,
                            page.layout.content_bounds.left + left_pad,
                            top,
                            para_w,
                            align,
                            text_colour,
                        );
                        top = block.bounds.bottom - vspace;
                        page.text.push(block);
                        if !top.is_finite()
                            || top < page.layout.content_bounds.bottom
                            || top > page.layout.content_bounds.top
                        {
                            return Err("PAGE_TEXT_PARAGRAPH_START exceeds content bounds".into());
                        }
                    }
                }
                "PAGE_VSPACE" | "PAGE_TEXT" | "PAGE_TEXT_CENTRE" | "PAGE_TEXT_RIGHT" => {
                    let page = pages.last_mut().ok_or("Page content requires PAGE_START")?;
                    flush(
                        &mut row,
                        page,
                        &mut top,
                        page_settings.spacing().vertical_mm(),
                    )?;
                    if c.name.to_uppercase() == "PAGE_VSPACE" {
                        count(c, 1, 1)?;
                        top -= n(c, 0)?;
                    } else {
                        count(c, 3, 4)?;
                        let raw_measured =
                            MeasuredText::new(&c.args[0].value, n(c, 1)?, text(c, 2)?)?;
                        let width =
                            page.layout.content_bounds.right - page.layout.content_bounds.left;
                        let measured =
                            if raw_measured.lines.iter().any(|line| line.width_mm > width) {
                                raw_measured.wrapped_to_width(width)?
                            } else {
                                raw_measured
                            };
                        let align = match c.name.to_uppercase().as_str() {
                            "PAGE_TEXT" => 0,
                            "PAGE_TEXT_RIGHT" => 2,
                            _ => 1,
                        };
                        let block = positioned(
                            measured,
                            page.layout.content_bounds.left,
                            top,
                            width,
                            align,
                            text_colour,
                        );
                        top = block.bounds.bottom - if c.args.len() == 4 { n(c, 3)? } else { 0.0 };
                        page.text.push(block);
                    }
                    if !top.is_finite()
                        || top < page.layout.content_bounds.bottom
                        || top > page.layout.content_bounds.top
                    {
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
    flush(
        &mut row,
        pages.last_mut().ok_or("No pages")?,
        &mut top,
        page_settings.spacing().vertical_mm(),
    )?;
    Ok((settings, pages))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn page_start_placeholders_preserve_quotes_and_are_expanded_once() -> Result<()> {
        let (_, args) = parse_command(
            r#"PAGE_START ("United States" 1959 "$$1" four five six seven eight "ninth \"value\"")"#,
        )?;
        let result = expand_group_line(r#"PAGE_TEXT_CENTRE (HN 9 $$1 5)"#, &args)?;
        assert_eq!(text(&command(&result, 1)?, 2)?, "United States");
        let result = expand_group_line(r#"PAGE_TEXT_CENTRE (HN 9 $$3)"#, &args)?;
        assert_eq!(text(&command(&result, 1)?, 2)?, "$$1");
        let result = expand_group_line(r#"PAGE_TEXT_CENTRE (HN 9 $$9)"#, &args)?;
        assert_eq!(text(&command(&result, 1)?, 2)?, "ninth \"value\"");
        let result = expand_group_line(
            r#"PAGE_TEXT_CENTRE (HN 9 "$$2 $$4 $$5 $$6 $$7 $$8 / $$2")"#,
            &args,
        )?;
        assert_eq!(
            text(&command(&result, 1)?, 2)?,
            "1959 four five six seven eight / 1959"
        );
        Ok(())
    }

    #[test]
    fn group_syntax_and_argument_limits_fail_with_source_locations() {
        for source in [
            "PAGE_START_GROUP_BEGIN (1)",
            "PAGE_START_GROUP_BEGIN\nPAGE_START_GROUP_END (1)",
            "PAGE_START_GROUP_BEGIN\nPAGE_START_GROUP_END\nPAGE_START_GROUP_BEGIN",
            "PAGE_START_GROUP_BEGIN\nPAGE_START_GROUP_END\nPAGE_START (1 2 3 4 5 6 7 8 9 10)",
        ] {
            let error = input_commands(source).expect_err(source);
            assert!(error.contains("Line "), "{error}");
        }
    }

    fn parse_overload(source: &str) -> Result<StampImageOverload> {
        stamp_image_overload(&command(source, 1)?)
    }

    fn close(actual: f64, expected: f64) {
        assert!((actual - expected).abs() < 0.0001, "{actual} != {expected}");
    }

    #[test]
    fn stamp_image_overloads_accept_documented_optional_argument_combinations() -> Result<()> {
        let cases = [
            (
                r#"STAMP_ADD_IMG (42 34 "a.png" "" "" "")"#,
                false,
                false,
                0.0,
                0.0,
            ),
            (
                r#"STAMP_ADD_IMG (42 34 "a.png" "" "" "" NO_FRAME)"#,
                false,
                true,
                0.0,
                0.0,
            ),
            (
                r#"STAMP_ADD_IMG (42 34 "a.png" "" "" "" "inside" -4 3)"#,
                true,
                false,
                0.0,
                0.0,
            ),
            (
                r#"STAMP_ADD_IMG (42 34 "a.png" "" "" "" "inside" -4 3 NO_FRAME)"#,
                true,
                true,
                0.0,
                0.0,
            ),
            (
                r#"STAMP_ADD_IMG (42 34 "a.png" "" "" "" "inside" -4 3 -2 5)"#,
                true,
                false,
                -2.0,
                5.0,
            ),
            (
                r#"STAMP_ADD_IMG (42 34 "a.png" "" "" "" "inside" -4 3 -2 5 NO_FRAME)"#,
                true,
                true,
                -2.0,
                5.0,
            ),
        ];
        for (source, combined, no_frame, image_x, text_x) in cases {
            let parsed = parse_overload(source)?;
            assert_eq!(parsed.inside_text.is_some(), combined, "{source}");
            assert_eq!(parsed.no_frame, no_frame, "{source}");
            close(parsed.image_horizontal_offset_mm, image_x);
            close(parsed.text_horizontal_offset_mm, text_x);
        }
        Ok(())
    }

    #[test]
    fn stamp_image_overloads_reject_incomplete_or_misplaced_optional_arguments() {
        for source in [
            r#"STAMP_ADD_IMG (42 34 "a.png" "" "" "" "inside" -4)"#,
            r#"STAMP_ADD_IMG (42 34 "a.png" "" "" "" "inside" -4 3 -2)"#,
            r#"STAMP_ADD_IMG (42 34 "a.png" "" "" "" "inside" -4 3 "NO_FRAME")"#,
            r#"STAMP_ADD_IMG (42 34 "a.png" "" "" "" "inside" -4 3 -2 5 "NO_FRAME")"#,
        ] {
            assert!(parse_overload(source).is_err(), "{source}");
        }
    }

    #[test]
    fn inside_text_offsets_and_multiline_alignment_follow_the_reference_rules() -> Result<()> {
        let frame = Bounds {
            left: 10.0,
            bottom: 20.0,
            right: 50.0,
            top: 60.0,
        };
        let text = MeasuredText::new("HN", 8.0, "LONG\nx")?;
        let centred =
            position_inside_text(text.clone(), frame, 0.0, 0.0, NamedColour::parse("black")?)?;
        close(
            centred.lines[0].left_mm + centred.lines[0].width_mm / 2.0,
            30.0,
        );
        close(
            centred.lines[1].left_mm + centred.lines[1].width_mm / 2.0,
            30.0,
        );
        let offset = position_inside_text(text, frame, 3.0, 2.5, NamedColour::parse("black")?)?;
        close(
            offset.lines[0].left_mm + offset.lines[0].width_mm / 2.0,
            33.0,
        );
        close(offset.lines[1].left_mm, offset.lines[0].left_mm);
        close(
            offset.lines[0].baseline_mm,
            frame.top - 2.5 - offset.measured.ascent_mm,
        );
        Ok(())
    }

    #[test]
    fn renders_paragraph_rule_stamp_add_and_row_start_js() -> Result<()> {
        let dir = tempfile::tempdir().map_err(|e| e.to_string())?;
        let pdf = dir.path().join("commands.pdf");
        let source = r#"
ALBUM_PAGES_SIZE (215.9 279.4)
ALBUM_PAGES_MARGINS (15.0 15.0 15.0 15.0)
ALBUM_PAGES_BORDER (0.5 0.1 0.0 1.0)
ALBUM_PAGES_SPACING (6.0 6.0)
PAGE_START
PAGE_TEXT_CENTRE (HB 14 "Command Coverage Page")
PAGE_RULE_H (0.4 5.0 4.0)
PAGE_TEXT_PARAGRAPH_START (HN 10 JUSTIFIED 5.0 3.0 5.0)
The history of philately includes commemorative stamps issued across Europe — including café and Zürich (IPA: /ˈzʏrɪç/).
Second line of the paragraph tests wrapping and WinAnsi sanitization cleanly.
PAGE_TEXT_PARAGRAPH_END
ROW_START_JS (HN 7 0.1)
STAMP_ADD (28 34 "5c" "1901" "Blue" "SG 1")
STAMP_HEADING (HN 6 "First Issue")
STAMP_ADD (30 34 "10c" "HN" "10" "darkblue")
STAMP_ADD (28 34 "20c" "1902" "Red" "SG 3" NO_FRAME)
"#;
        let rendered = render(source, dir.path(), &pdf)?;
        assert_eq!(rendered, 1);
        assert!(pdf.exists());
        let bytes = fs::read(&pdf).map_err(|e| e.to_string())?;
        assert!(bytes.starts_with(b"%PDF-"));
        Ok(())
    }

    #[test]
    fn render_with_config_applies_native_pdf_settings_overrides() -> Result<()> {
        let dir = tempfile::tempdir().map_err(|e| e.to_string())?;
        let pdf = dir.path().join("native_overrides.pdf");
        let source = r#"
ALBUM_PAGES_SIZE (215.9 279.4)
ALBUM_PAGES_MARGINS (15.0 15.0 15.0 15.0)
ALBUM_PAGES_BORDER (0.5 0.1 0.0 1.0)
ALBUM_PAGES_SPACING (6.0 6.0)
PAGE_START
PAGE_TEXT_CENTRE (HB 14 "Native Override Test")
ROW_START_ES (HN 7 0.1)
STAMP_ADD (30 35 "1c" "Long caption that should wrap cleanly when stamp_text is enabled" "" "")
"#;
        let cfg_file = dir.path().join("native_test_config.toml");
        fs::write(
            &cfg_file,
            r#"
[native_pdf.crop_marks]
enabled = true
length_mm = 4.0

[native_pdf.header_date]
enabled = true
format = "YMD"
position = "R"

[native_pdf.border_colours]
outer = "navy"
inner1 = "darkred"

[native_pdf.stamp_text]
enabled = true
width_policy = "wrap_to_frame"
"#,
        )
        .map_err(|e| e.to_string())?;
        let native_cfg = crate::config::load_effective_native_pdf_config(
            cfg_file.to_str().ok_or("non-utf8 config path")?,
        )?;
        let rendered = render_with_config(source, dir.path(), &pdf, Some(&native_cfg))?;
        assert_eq!(rendered, 1);
        assert!(pdf.exists());
        let bytes = fs::read(&pdf).map_err(|e| e.to_string())?;
        assert!(bytes.starts_with(b"%PDF-"));
        Ok(())
    }

    #[test]
    fn convert_txt_to_stampalbum_preserves_txt_and_reports_unsupported_commands() -> Result<()> {
        let dir = tempfile::tempdir().map_err(|e| e.to_string())?;
        let input = dir.path().join("sample.txt");
        let output = dir.path().join("sample.stampalbum");
        let original = r#"ALBUM_PAGES_SIZE (215.9 279.4)
ALBUM_PAGES_MARGINS (15.0 15.0 15.0 15.0)
ALBUM_PAGES_SPACING (4.0 4.0)
PAGE_START
PAGE_TEXT_PARAGRAPH_START (HN 10 LEFT 4.0 2.0 4.0)
Paragraph body line that looks like FREEFORM TEXT without parentheses
PAGE_TEXT_PARAGRAPH_END
CUSTOM_UNSUPPORTED_CMD (1 2 3)
ROW_START_JS (HN 7 0.1)
STAMP_ADD (25 30 "1c" "A" "B" "C")
"#;
        fs::write(&input, original).map_err(|e| e.to_string())?;
        let report = convert_txt_to_stampalbum(&input, &output)?;
        assert_eq!(report.supported_commands, 8);
        assert_eq!(
            report.unsupported_commands,
            vec!["Line 8: CUSTOM_UNSUPPORTED_CMD".to_string()]
        );
        // Original .txt must remain untouched
        assert_eq!(
            fs::read_to_string(&input).map_err(|e| e.to_string())?,
            original
        );
        let converted = fs::read_to_string(&output).map_err(|e| e.to_string())?;
        assert!(converted.starts_with("STAMPALBUM 1\n"));
        assert!(converted.contains("# Generated: UTC:"));
        assert!(converted.contains("# User:"));
        assert!(converted.contains("# OS:"));
        assert!(converted.contains("# Architecture:"));
        assert!(converted.contains("# Working Directory:"));
        assert!(converted.contains("# Command Line:"));
        assert!(converted.contains("NATIVE_PAGE_SIZE (215.9 279.4)"));
        assert!(converted.contains("NATIVE_PAGE_MARGINS (15.0 15.0 15.0 15.0)"));
        assert!(converted.contains("NATIVE_PAGE_SPACING (4.0 4.0)"));
        assert!(converted.contains("NATIVE_PAGE_START\n"));
        assert!(converted.contains("# NATIVE-TODO: CUSTOM_UNSUPPORTED_CMD (1 2 3)"));
        assert!(converted.contains("Paragraph body line that looks like FREEFORM TEXT"));
        assert_eq!(report.changes[0].kind, "header_added");
        assert_eq!(report.changes[0].after, "STAMPALBUM 1");
        assert!(
            report
                .changes
                .iter()
                .any(|c| c.kind == "upgraded_to_native" && c.after.starts_with("NATIVE_PAGE_SIZE"))
        );
        assert!(
            report
                .changes
                .iter()
                .any(|c| c.kind == "commented_unsupported" && c.line == 8)
        );
        assert_eq!(report.issues.len(), 1);
        assert_eq!(report.issues[0].severity, "warning");
        assert_eq!(report.issues[0].line, Some(8));
        assert!(!report.issues[0].suggestion.is_empty());
        // Dry-run validation on the converted .stampalbum (with STAMPALBUM 1 + NATIVE_* commands) should succeed with 1 page
        let pages = validate_file_with_config(&output, None)?;
        assert_eq!(pages, 1);
        Ok(())
    }

    #[test]
    fn suggest_for_validation_error_extracts_line_command_and_guidance() {
        let issue =
            suggest_for_validation_error("Line 42 (STAMP_ADD): STAMP_ADD exceeds content width");
        assert_eq!(issue.severity, "error");
        assert_eq!(issue.line, Some(42));
        assert_eq!(issue.command.as_deref(), Some("STAMP_ADD"));
        assert!(issue.suggestion.contains("printable page area"));

        let cfg_issue = suggest_for_validation_error(
            "Invalid [native_pdf.*] configuration: native_pdf.footer.position must be L, C, R, LR or RL",
        );
        assert_eq!(cfg_issue.line, None);
        assert!(cfg_issue.suggestion.contains("Config Editor"));
    }

    #[test]
    fn convert_txt_to_stampalbum_tags_legacy_comments_losslessly_and_idempotently() -> Result<()> {
        let dir = tempfile::tempdir().map_err(|e| e.to_string())?;
        let input = dir.path().join("legacy.txt");
        let output = dir.path().join("legacy.stampalbum");
        let output2 = dir.path().join("legacy_reconverted.stampalbum");
        let original = r#"################################################################################
# Great Britain
################################################################################
# Generated: UTC: 2026-12-01 17:48:15 localtime : 2026-12-01 11:48:15
# User: ray@localhost
# OS: linux
# Architecture: x86_64
# Working Directory: /tmp/example
# Command Line: No arguments
# Config: active_setting=true
ALBUM_PAGES_SIZE (215.9 279.4)
ALBUM_PAGES_MARGINS (15.0 15.0 15.0 15.0)
ALBUM_PAGES_SPACING (4.0 4.0)
# The stamp boxes in this album are sized approximately
# 4mm larger than the actual stamps giving a 2mm border
#STAMP_BOXES_SIZE_ADJUST(-4.0)
STAMP_BOXES_SIZE_ADJUST (0.0)
################################################################################
### Page 1 ###
### Great Britain Flag ###
PAGE_START
# Cover flag image for album
PAGE_VSPACE (20)
################################################################################
### Page 2 - Stamps ###
PAGE_START
# PAGE_CENTERING
PAGE_VSPACE (10)
ROW_START_JS (HN 7 0.1)
# HEADING_DIAG sg="1" catalog_code="sg" label="Stanley Gibbons" series="Queen Victoria - Line Engraved"
STAMP_ADD (25 30 "1c" "A" "B" "C")
"#;
        fs::write(&input, original).map_err(|e| e.to_string())?;
        let report = convert_txt_to_stampalbum(&input, &output)?;
        let converted = fs::read_to_string(&output).map_err(|e| e.to_string())?;
        // Auto-generated album metadata header stays clean and untagged
        assert!(converted.contains("\n################################################################################\n# Great Britain\n################################################################################\n"));
        assert!(
            converted.contains(
                "\n# Generated: UTC: 2026-12-01 17:48:15 localtime : 2026-12-01 11:48:15\n"
            )
        );
        assert!(converted.contains("\n# User: ray@localhost\n"));
        assert!(converted.contains("\n# OS: linux\n"));
        assert!(converted.contains("\n# Architecture: x86_64\n"));
        assert!(converted.contains("\n# Working Directory: /tmp/example\n"));
        assert!(converted.contains("\n# Command Line: No arguments\n"));
        assert!(!converted.contains("[LEGACY_INFO] Great Britain"));
        assert!(!converted.contains("[LEGACY_INFO] Generated:"));
        // # Config: stays untagged
        assert!(converted.contains("\n# Config: active_setting=true\n"));
        // Legacy comment block is wrapped cleanly with [LEGACY_INFO]
        assert!(converted.contains("# === [LEGACY_INFO — carried over from old AlbumEasy .txt; may not apply to .stampalbum] ==="));
        assert!(
            converted
                .contains("# [LEGACY_INFO] The stamp boxes in this album are sized approximately")
        );
        assert!(
            converted
                .contains("# [LEGACY_INFO] 4mm larger than the actual stamps giving a 2mm border")
        );
        assert!(converted.contains("# [LEGACY_INFO] STAMP_BOXES_SIZE_ADJUST(-4.0)"));
        assert!(converted.contains("# === [END LEGACY_INFO] ==="));
        assert!(
            report
                .changes
                .iter()
                .any(|c| c.kind == "tagged_legacy_comment")
        );
        // Page banners & internal layout markers stay clean (never wrapped in [LEGACY_INFO])
        assert!(
            converted.contains("### Page 1 ###\n### Great Britain Flag ###\nNATIVE_PAGE_START")
        );
        assert!(
            converted
                .contains("### Page 2 - Queen Victoria - Line Engraved ###\nNATIVE_PAGE_START")
        );
        assert!(!converted.contains("[LEGACY_INFO] ## Page"));
        assert!(!converted.contains("[LEGACY_INFO] PAGE_CENTERING"));
        assert!(!converted.contains("[LEGACY_INFO] HEADING_DIAG"));
        assert_eq!(validate_file_with_config(&output, None)?, 2);

        // Re-converting the generated .stampalbum must be idempotent (no double-tagging)
        let report2 = convert_txt_to_stampalbum(&output, &output2)?;
        let converted2 = fs::read_to_string(&output2).map_err(|e| e.to_string())?;
        assert_eq!(converted2, converted);
        assert!(report2.changes.is_empty());
        Ok(())
    }

    #[test]
    fn convert_txt_expands_native_stamp_style_marker_and_renders_pdf() -> Result<()> {
        use super::super::stamp_style::{
            NATIVE_STAMP_STYLE_MARKER, StampLabelStyle, StampNativeStyle,
        };
        let dir = tempfile::tempdir().map_err(|e| e.to_string())?;
        let input = dir.path().join("styled.txt");
        let output = dir.path().join("styled.stampalbum");
        let pdf_out = dir.path().join("styled.pdf");

        let style = StampNativeStyle {
            background_color: "ivory".to_string(),
            border_color: "#1E4A7A".to_string(),
            border_style: "DASHED".to_string(),
            inner_border_enabled: true,
            inner_border_offset_mm: Some(1.0),
            inner_border_width_mm: Some(0.2),
            inner_border_style: "SOLID".to_string(),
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
                size_pt: Some(4.5),
                color: "black".to_string(),
            },
            side_label_wrap_width_mm: Some(14.0),
            side_label_max_lines: Some(3),
            grayscale: Some(true),
            ..Default::default()
        };
        let marker_line = format!("{NATIVE_STAMP_STYLE_MARKER}{}", style.to_json_string());

        let original = format!(
            "ALBUM_PAGES_SIZE (215.9 279.4)\n\
             ALBUM_PAGES_MARGINS (15.0 15.0 15.0 15.0)\n\
             ALBUM_PAGES_BORDER (0.5 0.1 0.0 1.0)\n\
             ALBUM_PAGES_SPACING (4.0 4.0)\n\
             PAGE_START\n\
             ROW_START_ES (HN 7 0.1)\n\
             {marker_line}\n\
             STAMP_ADD (25 30 \"1d\" \"Queen Victoria\" \"1856\" \"SG 15\")\n\
             STAMP_ADD (25 30 \"2d\" \"Next Stamp\" \"1856\" \"SG 16\")\n"
        );
        fs::write(&input, original).map_err(|e| e.to_string())?;

        let report = convert_txt_to_stampalbum(&input, &output)?;
        let converted = fs::read_to_string(&output).map_err(|e| e.to_string())?;
        assert!(converted.contains("NATIVE_STAMP_SETTINGS_SAVE"));
        assert!(converted.contains("NATIVE_STAMP_BACKGROUND (ivory)"));
        assert!(converted.contains("COLOR_STAMP_BORDER (#1E4A7A)"));
        assert!(converted.contains("NATIVE_STAMP_BORDER_STYLE (DASHED)"));
        assert!(converted.contains("STAMP_INNER_BORDER (1.00 0.20)"));
        assert!(converted.contains("NATIVE_STAMP_IMAGE_POLICY ("));
        assert!(converted.contains("NATIVE_STAMP_IMAGE_LABEL (HB 5.5 darkblue \"Die I\" \"\")"));
        assert!(
            converted
                .contains("NATIVE_STAMP_IMAGE_SIDE_LABEL (HN 4.5 black 14.0 3 \"Perf 14\" \"\")")
        );
        assert!(converted.contains("NATIVE_STAMP_SETTINGS_RESTORE"));
        assert!(!converted.contains(NATIVE_STAMP_STYLE_MARKER));
        assert!(
            report
                .changes
                .iter()
                .any(|c| c.kind == "expanded_stamp_style")
        );

        let pages = render_file_with_config(&output, &pdf_out, None)?;
        assert_eq!(pages, 1);
        let pdf_bytes = fs::read(&pdf_out).map_err(|e| e.to_string())?;
        assert!(pdf_bytes.starts_with(b"%PDF-"));
        Ok(())
    }

    #[test]
    fn legacy_external_commands_and_long_page_text_wrap_render_cleanly() -> Result<()> {
        let dir = tempfile::tempdir().map_err(|e| e.to_string())?;
        let pdf_bottom = dir.path().join("legacy_bottom.pdf");
        let source_bottom = r#"ALBUM_PAGES_SIZE (215.9 279.4)
ALBUM_PAGES_MARGINS (15.0 15.0 15.0 15.0)
ALBUM_PAGES_SPACING (4.0 4.0)
ALBUM_PAGES_NUMBER (HN 9 BL 1 "Page " "")
ALBUM_STAMP_IMG_SETTING (2.0 2.0 false)
PAGE_START
PAGE_TEXT_CENTRE (HB 12 "This is an intentionally very long centered album heading that exceeds a single US Letter content line and should wrap smoothly onto multiple lines without failing PDF rendering")
PAGE_TEXT (HN 10 "This left-aligned description line is also long enough to exceed the content width so we verify automatic line wrapping for PAGE_TEXT as well.")
PAGE_TEXT_RIGHT (HN 10 "Right-aligned long explanatory line that also exceeds the printable width and wraps cleanly inside the page margins.")
ROW_START_ES (HN 7 0.1)
STAMP_ADD (25 30 "1c" "First" "1900" "SG 1")
STAMP_ADD_BLANK (25 30)
STAMP_ADD_BLANK_IMG (25 30)
STAMP_ADD (25 30 "2c" "Last" "1900" "SG 2")
"#;
        let pages = render(source_bottom, dir.path(), &pdf_bottom)?;
        assert_eq!(pages, 1);
        assert!(
            fs::read(&pdf_bottom)
                .map_err(|e| e.to_string())?
                .starts_with(b"%PDF-")
        );

        // Also verify top-aligned legacy ALBUM_PAGES_NUMBER (TL/TC/TR) routes to header numbering.
        let pdf_top = dir.path().join("legacy_top.pdf");
        let source_top = source_bottom.replace(
            "ALBUM_PAGES_NUMBER (HN 9 BL 1",
            "ALBUM_PAGES_NUMBER (HN 9 TR 5",
        );
        let pages_top = render(&source_top, dir.path(), &pdf_top)?;
        assert_eq!(pages_top, 1);
        assert!(
            fs::read(&pdf_top)
                .map_err(|e| e.to_string())?
                .starts_with(b"%PDF-")
        );
        Ok(())
    }

    #[test]
    fn oversized_single_stamp_booklet_scales_proportionally_to_fit_page_width() -> Result<()> {
        let dir = tempfile::tempdir().map_err(|e| e.to_string())?;
        let pdf_out = dir.path().join("oversized_booklet.pdf");
        let source = r#"STAMPALBUM 1
ALBUM_PAGES_SIZE (215.9 279.4)
ALBUM_PAGES_MARGINS (12.0 12.0 12.0 12.0)
ALBUM_PAGES_SPACING (4.0 4.0)
NATIVE_PAGE_START
PAGE_TEXT_CENTRE (HN 8 "Queen Juliana and Numeral - 1964-1972 - Booklet" 1.0)
ROW_START_ES (HN 6 0.1)
STAMP_ADD (232.0 47.0 "1" "Unfolded booklet 229 x 44 mm" "" "")
PAGE_VSPACE (6.0)
ROW_START_FS (HN 6 0.1 6.0)
STAMP_ADD (232.0 47.0 "1" "Fixed-space oversized single booklet" "" "")
"#;
        let pages = render(source, dir.path(), &pdf_out)?;
        assert_eq!(pages, 1);
        assert!(
            fs::read(&pdf_out)
                .map_err(|e| e.to_string())?
                .starts_with(b"%PDF-")
        );
        Ok(())
    }

    #[test]
    fn row_align_immediately_after_row_start_applies_to_open_row() -> Result<()> {
        let dir = tempfile::tempdir().map_err(|e| e.to_string())?;
        let pdf_out = dir.path().join("row_align_open.pdf");
        let source = r#"STAMPALBUM 1
ALBUM_PAGES_SIZE (215.9 279.4)
ALBUM_PAGES_MARGINS (12.0 12.0 12.0 12.0)
ALBUM_PAGES_SPACING (4.0 4.0)
NATIVE_PAGE_START
ROW_START_ES (HN 6 0.2)
COLOR_STAMP_BORDER (black)
NATIVE_STAMP_BACKGROUND (white)
ROW_ALIGN_TOP
STAMP_ADD (25.0 30.0 "55C" "Perf 10.5 x 11" "" "")
STAMP_HEADING_VA (HB 9 "Scott 1064")
"#;
        let pages = render(source, dir.path(), &pdf_out)?;
        assert_eq!(pages, 1);
        assert!(
            fs::read(&pdf_out)
                .map_err(|e| e.to_string())?
                .starts_with(b"%PDF-")
        );
        Ok(())
    }

    #[test]
    fn native_stamp_box_size_adjust_delta_adds_relative_to_global_adjust_and_restores() -> Result<()>
    {
        let dir = tempfile::tempdir().map_err(|e| e.to_string())?;
        let source = r#"STAMPALBUM 1
ALBUM_PAGES_SIZE (215.9 279.4)
ALBUM_PAGES_MARGINS (12.0 12.0 12.0 12.0)
ALBUM_PAGES_SPACING (4.0 4.0)
STAMP_BOXES_SIZE_ADJUST (2.0)
NATIVE_PAGE_START
ROW_START_ES (HN 6 0.2)
NATIVE_STAMP_SETTINGS_SAVE
NATIVE_STAMP_BOX_SIZE_ADJUST_DELTA (4.0)
STAMP_ADD (30.0 20.0 "1" "Enlarged stamp" "" "")
NATIVE_STAMP_SETTINGS_RESTORE
STAMP_ADD (30.0 20.0 "2" "Normal stamp" "" "")
"#;
        let (_, pages) = build_pages_with_config(source, dir.path(), None)?;
        assert_eq!(pages.len(), 1);
        assert_eq!(pages[0].frames.len(), 2);
        let (first_bounds, _, _) = pages[0].frames[0];
        let (second_bounds, _, _) = pages[0].frames[1];
        // First stamp: 30 + 2 (global) + 4 (delta) = 36 mm wide, 20 + 2 + 4 = 26 mm tall
        assert!(((first_bounds.right - first_bounds.left) - 36.0).abs() < 0.01);
        assert!(((first_bounds.top - first_bounds.bottom) - 26.0).abs() < 0.01);
        // Second stamp restored to global adjust: 30 + 2 = 32 mm wide, 20 + 2 = 22 mm tall
        assert!(((second_bounds.right - second_bounds.left) - 32.0).abs() < 0.01);
        assert!(((second_bounds.top - second_bounds.bottom) - 22.0).abs() < 0.01);
        Ok(())
    }

    #[test]
    fn native_stamp_image_policy_inherit_preserves_album_padding_and_grayscale() -> Result<()> {
        let dir = tempfile::tempdir().map_err(|e| e.to_string())?;
        let img = dir.path().join("stamp.png");
        image::RgbImage::from_pixel(60, 40, image::Rgb([100, 140, 180]))
            .save(&img)
            .map_err(|e| e.to_string())?;
        let source = r#"STAMPALBUM 1
ALBUM_PAGES_SIZE (215.9 279.4)
ALBUM_PAGES_MARGINS (12.0 12.0 12.0 12.0)
ALBUM_PAGES_SPACING (4.0 4.0)
ALBUM_STAMP_IMG_NEW_SETTING (3.0 3.0 true)
ALBUM_STAMP_IMG_ASPECT_RATIO (true)
ALBUM_STAMP_IMG_GREYSCALE_ON
NATIVE_PAGE_START
ROW_START_ES (HN 6 0.2)
NATIVE_STAMP_SETTINGS_SAVE
NATIVE_STAMP_IMAGE_POLICY (INHERIT INHERIT INHERIT NO_STRETCH INHERIT INHERIT INHERIT)
STAMP_ADD_IMG (36.0 28.0 "stamp.png" "25c" "" "")
NATIVE_STAMP_SETTINGS_RESTORE
"#;
        let (_, pages) = build_pages_with_config(source, dir.path(), None)?;
        assert_eq!(pages[0].images.len(), 1);
        let opts = pages[0].images[0].options;
        assert_eq!(opts.padding_unit, ImagePaddingUnit::Millimetres);
        assert!((opts.padding_horizontal - 3.0).abs() < 0.01);
        assert!((opts.padding_vertical - 3.0).abs() < 0.01);
        assert!(!opts.stretch_small, "explicit NO_STRETCH must take effect");
        assert_eq!(opts.aspect_ratio, ImageAspectRatio::Preserve);
        assert!(
            opts.grayscale,
            "album GREYSCALE_ON must be preserved via INHERIT"
        );
        assert!(opts.visible);
        Ok(())
    }

    #[test]
    fn imageless_stamp_add_renders_inside_and_side_labels() -> Result<()> {
        let dir = tempfile::tempdir().map_err(|e| e.to_string())?;
        let pdf_out = dir.path().join("imageless_labels.pdf");
        let source = r#"STAMPALBUM 1
ALBUM_PAGES_SIZE (215.9 279.4)
ALBUM_PAGES_MARGINS (12.0 12.0 12.0 12.0)
ALBUM_PAGES_SPACING (4.0 4.0)
NATIVE_PAGE_START
ROW_START_ES (HN 6 0.2)
STAMP_ADD (40.0 32.0 "25c" "No image yet" "" "")
NATIVE_STAMP_IMAGE_LABEL (HN 7.0 black "Top Inside" "Bottom Inside")
NATIVE_STAMP_IMAGE_SIDE_LABEL (HN 4.0 black 14 2 "Perf 14 x 13.5 comb perforation" "Wmk Crown")
"#;
        let (_, pages) = build_pages_with_config(source, dir.path(), None)?;
        let texts: Vec<String> = pages[0]
            .text
            .iter()
            .flat_map(|t| t.lines.iter().map(|l| l.text.clone()))
            .collect();
        assert!(texts.iter().any(|t| t.contains("Top Inside")));
        assert!(texts.iter().any(|t| t.contains("Bottom Inside")));
        assert!(texts.iter().any(|t| t.contains("Perf 14")));
        assert!(texts.iter().any(|t| t.contains("Wmk Crown")));
        let pages = render(source, dir.path(), &pdf_out)?;
        assert_eq!(pages, 1);
        Ok(())
    }
}
