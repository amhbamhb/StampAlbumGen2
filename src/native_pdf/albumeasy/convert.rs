#[allow(unused_imports)]
use super::super::{
    Result,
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
    lexer::{
        Argument, integer, number, parse_command, restore_stamp_settings, save_stamp_settings,
        strip_comment,
    },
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
use super::parser::{command, supported};
use std::{fs, path::Path};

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
    /// 1-based original source line number corresponding to each 1-based line
    /// emitted into the converted `.stampalbum` file (`None` for synthesized
    /// headers, banners, or marker-expanded lines).
    #[serde(skip)]
    pub emitted_to_source_line: Vec<Option<usize>>,
}

impl StampAlbumConversionReport {
    /// Returns the exact 1-based source line in the original `.txt` file for a
    /// 1-based line number in the converted `.stampalbum` output, when known.
    pub fn source_line_for_converted_line(&self, converted_line: usize) -> Option<usize> {
        converted_line
            .checked_sub(1)
            .and_then(|idx| self.emitted_to_source_line.get(idx).copied().flatten())
    }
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
            || upper.contains("PENTAGON")
            || upper.contains("OCTAGON"))
    {
        "Verify the shaped stamp command arguments (width, height/orientation SU or CU, inside text, and captions) or use NATIVE_STAMP_SHAPE (...) with STAMP_ADD_IMG."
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

/// Returns a collector-friendly description of a `NATIVE_*` upgrade explaining
/// both that the existing layout settings are preserved and what additional
/// Native PDF features (such as custom `#RRGGBB` hex colors, vector frame styles,
/// per-stamp overrides, or Markdown text blocks) the native command unlocks.
fn describe_native_upgrade_note(cmd_name: &str, native_name: &str) -> String {
    match native_name {
        "NATIVE_PAGE_SIZE" => format!(
            "Upgraded {cmd_name} -> {native_name} (keeps your exact page size). Native PDF adds direct built-in vector PDF rendering (no external AlbumEasy needed) and custom paper size overrides in Edit Config."
        ),
        "NATIVE_PAGE_MARGINS" => format!(
            "Upgraded {cmd_name} -> {native_name} (keeps your exact margins). Native PDF pairs margins with alternating duplex binding margins, margin text, and automatic page-fit balancing."
        ),
        "NATIVE_PAGE_MARGINSE" => format!(
            "Upgraded {cmd_name} -> {native_name} (keeps your alternating even/odd binding margins). Native PDF integrates duplex margins cleanly with headers, footers, and decorative borders."
        ),
        "NATIVE_PAGE_SPACING" => format!(
            "Upgraded {cmd_name} -> {native_name} (keeps your row and stamp spacing). Native PDF coordinates spacing with auto-expanded showcase rows, rotated stamps, and multi-column text blocks."
        ),
        "NATIVE_PAGE_BORDER" => format!(
            "Upgraded {cmd_name} -> {native_name} (keeps your exact border line weights). Native PDF also unlocks custom #RRGGBB hex border colors, corner trims, and built-in decorative frame presets in Edit Config."
        ),
        "NATIVE_PAGE_CROP_MARKS" => format!(
            "Upgraded {cmd_name} -> {native_name} (keeps your crop marks). Native PDF renders crisp vector trim marks directly into the output PDF for print-shop cutting."
        ),
        "NATIVE_PAGE_DECORATIVE_BORDER" => format!(
            "Upgraded {cmd_name} -> {native_name} (keeps your decorative border). Native PDF adds full #RRGGBB hex color tinting, scalable vector corner ornaments, and per-country border presets."
        ),
        "NATIVE_BORDER_COLOR" => format!(
            "Upgraded {cmd_name} -> {native_name} (keeps your existing border color). Native PDF adds full #RRGGBB hex color support (e.g. #1e3a5f) in addition to named colors, plus independent outer/inner/decorative border coloring."
        ),
        "NATIVE_DECORATIVE_BORDER_COLOR" => format!(
            "Upgraded {cmd_name} -> {native_name} (keeps your existing border color). Native PDF adds full #RRGGBB hex color support (e.g. #6b4c35) alongside named colors for custom decorative frames."
        ),
        "NATIVE_STAMP_BACKGROUND" => format!(
            "Upgraded {cmd_name} -> {native_name} (keeps your existing stamp fill color). Native PDF adds full #RRGGBB hex fill colors (e.g. #f8f4e8 ivory) and per-stamp background overrides in the Stamp Style dialog."
        ),
        "NATIVE_STAMP_BORDER_STYLE" => format!(
            "Upgraded {cmd_name} -> {native_name} (keeps your existing frame style). Native PDF unlocks additional vector stamp frame styles (solid, dashed, dotted, double, rounded corners, or no frame) globally or per stamp."
        ),
        "NATIVE_STAMP_INNER_BORDER_STYLE" => format!(
            "Upgraded {cmd_name} -> {native_name} (keeps your inner frame style). Native PDF supports independent inner-border line styles and per-stamp styling without affecting neighboring stamps."
        ),
        "NATIVE_STAMP_SETTINGS_SAVE" | "NATIVE_STAMP_SETTINGS_RESTORE" => format!(
            "Upgraded {cmd_name} -> {native_name} (keeps your settings scope). In Native PDF, save/restore scopes also isolate per-stamp hex colors, border styles, image rotations, and in-frame/side labels."
        ),
        "NATIVE_STAMP_HEADING_PADDING" => format!(
            "Upgraded {cmd_name} -> {native_name} (keeps your heading spacing). Native PDF pairs this with smart multi-line heading alignment, custom heading colors, and per-stamp overrides."
        ),
        "NATIVE_STAMP_FOOTER_TEXT_ALIGN" | "NATIVE_STAMP_FOOTER_TEXT_PAD" => format!(
            "Upgraded {cmd_name} -> {native_name} (keeps your caption placement). Native PDF adds fine-grained caption alignment, padding, and per-stamp typography controls in the Stamp Style dialog."
        ),
        "NATIVE_PAGE_START" | "NATIVE_PAGE_START_VAR" => format!(
            "Upgraded {cmd_name} -> {native_name} (keeps your exact page break). Native PDF adds automatic page banners, rich Markdown Text Blocks, multi-column layouts, and built-in vector pagination."
        ),
        _ => format!(
            "Upgraded {cmd_name} -> {native_name} (keeps your exact layout settings while enabling Native PDF styling features; no action needed)."
        ),
    }
}

/// Normalizes legacy 4-argument `ROW_START_ES` / `ROW_START_JS` lines produced by
/// older versions of StampAlbumGen2 (e.g. `ROW_START_ES (HN 6 0.1 6.0)` where the
/// 4th spacing value was silently ignored by AlbumEasy). Returns the rewritten line
/// and the removed 4th value when normalization applies.
fn normalize_legacy_row_start_args(cmd_name: &str, raw: &str) -> Option<(String, String)> {
    if !matches!(cmd_name, "ROW_START_ES" | "ROW_START_JS") {
        return None;
    }
    let trimmed_end = raw.trim_end();
    let code = strip_comment(trimmed_end).trim();
    let trailing_comment = &trimmed_end[strip_comment(trimmed_end).len()..];
    let (_, args) = parse_command(code).ok()?;
    if args.len() != 4 {
        return None;
    }
    if args[0].quoted || args[1].quoted || args[2].quoted || args[3].quoted {
        return None;
    }
    // Verify args 1, 2, 3 are valid numeric parameters (font size, border width, unused spacing).
    if args[1].value.parse::<f64>().is_err()
        || args[2].value.parse::<f64>().is_err()
        || args[3].value.parse::<f64>().is_err()
    {
        return None;
    }
    let leading_ws_len = raw.len() - raw.trim_start().len();
    let leading_ws = &raw[..leading_ws_len];
    let rewritten = if trailing_comment.is_empty() {
        format!(
            "{leading_ws}{cmd_name} ({} {} {})",
            args[0].value, args[1].value, args[2].value
        )
    } else {
        format!(
            "{leading_ws}{cmd_name} ({} {} {}) {}",
            args[0].value,
            args[1].value,
            args[2].value,
            trailing_comment.trim_start()
        )
    };
    Some((rewritten, args[3].value.clone()))
}

/// Maps a 1-based line number reported on a converted `.stampalbum` file back to
/// the best matching 1-based line number in the original `.txt` source file.
pub fn resolve_source_line_for_converted_error(
    source_txt: &str,
    converted_stampalbum: &str,
    converted_line: Option<usize>,
    cmd_hint: Option<&str>,
) -> Option<usize> {
    let target_line = converted_line?;
    if target_line == 0 {
        return None;
    }
    let conv_lines: Vec<&str> = converted_stampalbum.lines().collect();
    let src_lines: Vec<&str> = source_txt.lines().collect();
    let conv_text = conv_lines.get(target_line - 1)?.trim();
    if conv_text.is_empty() {
        return None;
    }

    // 1. Exact trimmed match nearest to target_line.
    let mut exact_matches: Vec<usize> = src_lines
        .iter()
        .enumerate()
        .filter(|(_, line)| line.trim() == conv_text)
        .map(|(i, _)| i + 1)
        .collect();
    if !exact_matches.is_empty() {
        exact_matches.sort_by_key(|&ln| ln.abs_diff(target_line));
        return exact_matches.first().copied();
    }

    // 2. Match by command name + parenthesized arguments (handles NATIVE_* upgrades).
    let conv_args = conv_text.find('(').map(|i| conv_text[i..].trim());
    if let Some(args_part) = conv_args {
        let mut arg_matches: Vec<usize> = src_lines
            .iter()
            .enumerate()
            .filter(|(_, line)| {
                let t = line.trim();
                !t.starts_with('#') && t.find('(').is_some_and(|i| t[i..].trim() == args_part)
            })
            .map(|(i, _)| i + 1)
            .collect();
        if !arg_matches.is_empty() {
            arg_matches.sort_by_key(|&ln| ln.abs_diff(target_line));
            return arg_matches.first().copied();
        }
    }

    // 3. Fallback: nearest non-comment line matching the command name.
    if let Some(cmd) = cmd_hint.filter(|c| !c.trim().is_empty()) {
        let cmd_upper = cmd.trim().to_ascii_uppercase();
        let mut cmd_matches: Vec<usize> = src_lines
            .iter()
            .enumerate()
            .filter(|(_, line)| {
                let code = strip_comment(line).trim();
                let head = code
                    .split(|c: char| c.is_whitespace() || c == '(')
                    .next()
                    .unwrap_or("");
                head.eq_ignore_ascii_case(&cmd_upper)
            })
            .map(|(i, _)| i + 1)
            .collect();
        if !cmd_matches.is_empty() {
            cmd_matches.sort_by_key(|&ln| ln.abs_diff(target_line));
            return cmd_matches.first().copied();
        }
    }

    None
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
fn strip_stale_page_centering_for_native_flow_pages(
    lines: &mut Vec<String>,
    line_sources: &mut Vec<Option<usize>>,
) {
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
                    rotation_deg =
                        super::super::stamp_style::normalize_rotation_deg(deg).unwrap_or(0.0);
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
                    && (super::super::stamp_style::normalize_rotation_deg(rotation_deg).is_some()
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
        let mut src_idx = 0usize;
        line_sources.retain(|_| {
            let keep = !drop_line[src_idx];
            src_idx += 1;
            keep
        });
    }
}

/// Remove any old auto-generated page banners directly preceding each page start
/// and emit fresh, uniform `####` + `### Page N - <Series> ###` banners for every page.
fn regenerate_stampalbum_page_banners(
    lines: &mut Vec<String>,
    line_sources: &mut Vec<Option<usize>>,
) {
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
                crate::album_globals::generator::postprocess::extract_series_names_from_page_lines(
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
    let mut rebuilt_sources: Vec<Option<usize>> =
        Vec::with_capacity(line_sources.len() + page_starts.len() * 3);
    for (idx, (line, src_line)) in lines.drain(..).zip(line_sources.drain(..)).enumerate() {
        if drop_line[idx] {
            continue;
        }
        if let Some(banner) = banners_before.remove(&idx) {
            let banner_len = banner.len();
            rebuilt.extend(banner);
            rebuilt_sources.extend(std::iter::repeat_n(None, banner_len));
        }
        rebuilt.push(line);
        rebuilt_sources.push(src_line);
    }
    *lines = rebuilt;
    *line_sources = rebuilt_sources;
}

pub fn convert_txt_to_stampalbum(
    input: &Path,
    output: &Path,
) -> Result<StampAlbumConversionReport> {
    let source =
        fs::read_to_string(input).map_err(|e| format!("Cannot read {}: {e}", input.display()))?;
    convert_txt_str_to_stampalbum(input, &source, output)
}

/// Convert already-loaded AlbumEasy `.txt` source text to `.stampalbum` without
/// re-reading `input` from disk. `input` is used solely for provenance comments
/// and report metadata.
pub fn convert_txt_str_to_stampalbum(
    input: &Path,
    source: &str,
    output: &Path,
) -> Result<StampAlbumConversionReport> {
    let mut unsupported_names = Vec::new();
    let mut supported_commands = 0usize;
    let mut lines = Vec::new();
    let mut line_sources: Vec<Option<usize>> = Vec::new();
    let mut changes = Vec::new();
    let mut issues = Vec::new();
    let mut in_block_end: Option<&'static str> = None;
    let mut skipping_native_text_block_fallback = false;
    let raw_lines: Vec<&str> = source.lines().collect();
    let push_line = |out: &mut Vec<String>,
                     srcs: &mut Vec<Option<usize>>,
                     line: String,
                     src_line: Option<usize>| {
        out.push(line);
        srcs.push(src_line);
    };
    let extend_lines = |out: &mut Vec<String>,
                        srcs: &mut Vec<Option<usize>>,
                        extra: Vec<String>,
                        src_line: Option<usize>| {
        let count = extra.len();
        out.extend(extra);
        srcs.extend(std::iter::repeat_n(src_line, count));
    };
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
            note: "Added the STAMPALBUM 1 native format header. Unlocks built-in Native PDF rendering with custom #RRGGBB hex colors, per-stamp styling & image rotation, in-frame/side labels, decorative borders, and rich Markdown text blocks — no action needed.".to_string(),
        });
        push_line(&mut lines, &mut line_sources, version_line, None);
        if src_name.ends_with(".tmp") {
            push_line(
                &mut lines,
                &mut line_sources,
                "# Format: .stampalbum (Native PDF)".to_string(),
                None,
            );
        } else {
            push_line(
                &mut lines,
                &mut line_sources,
                format!("# Converted from {src_name} for native_pdf"),
                None,
            );
        }
        if !emitted_auto_metadata {
            extend_lines(
                &mut lines,
                &mut line_sources,
                crate::album_utils::globals::build_album_metadata_header(album_title),
                None,
            );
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
        out_sources: &mut Vec<Option<usize>>,
        changes: &mut Vec<ConversionChange>,
    ) {
        if block.is_empty() {
            return;
        }
        let start_line = block[0].0;
        let first_before = block[0].1.clone();
        let count = block.len();
        out_lines.push(LEGACY_INFO_START.to_string());
        out_sources.push(None);
        let mut first_after = String::new();
        for (orig_line_no, orig) in block.iter() {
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
            out_sources.push(Some(*orig_line_no));
        }
        out_lines.push(LEGACY_INFO_END.to_string());
        out_sources.push(None);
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
        let has_commented_command = block.iter().any(|(_, orig)| {
            let body = orig.trim_start().trim_start_matches('#').trim_start();
            let head = body
                .split(|c: char| c.is_whitespace() || c == '(')
                .next()
                .unwrap_or("");
            head.len() >= 4
                && head.contains('_')
                && head
                    .chars()
                    .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_')
        });
        let friendly_note = if has_commented_command {
            format!(
                "Kept {count} already-disabled '#' comment line(s) from your old AlbumEasy .txt file for reference (marked [LEGACY_INFO]). Because these lines were already commented out in the .txt file, they were inactive before and remain inactive now — nothing on your printed pages changed, and no action is needed."
            )
        } else {
            format!(
                "Kept {count} informational '#' comment note(s) from your old .txt file for reference (marked [LEGACY_INFO]). Comments never print on album pages — nothing changed visually, and no action is needed."
            )
        };
        changes.push(ConversionChange {
            line: start_line,
            kind: "tagged_legacy_comment".to_string(),
            before: Some(preview_before),
            after: preview_after,
            note: friendly_note,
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
        out_sources: &mut Vec<Option<usize>>,
    ) {
        if let Some(style) = post_style.take() {
            let cmds = style.emit_post_commands();
            let count = cmds.len();
            out_lines.extend(cmds);
            out_sources.extend(std::iter::repeat_n(None, count));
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
            .and_then(super::super::stamp_style::normalize_rotation_deg)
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
            let (rw, rh) = super::super::stamp_style::rotated_dimensions_mm(phys_w, phys_h, deg);
            ((rw + add_w).max(0.1), (rh + add_h).max(0.1))
        } else {
            super::super::stamp_style::rotated_dimensions_mm(orig_w, orig_h, deg)
        };
        if (rot_w - orig_w).abs() < 1e-4 && (rot_h - orig_h).abs() < 1e-4 {
            return cmd_line.to_string();
        }
        let prefix = &cmd_line[..open_idx + 1 + w_start];
        let suffix = &after_open[h_end..];
        format!("{prefix}{rot_w:.1} {rot_h:.1}{suffix}")
    }

    for (index, &raw) in raw_lines.iter().enumerate() {
        let src_line_no = index + 1;
        if skipping_native_text_block_fallback {
            if raw.trim() == crate::db_utils::text_blocks::NATIVE_TEXT_BLOCK_END_MARKER {
                skipping_native_text_block_fallback = false;
            }
            continue;
        }
        if let Some(end_marker) = in_block_end {
            flush_legacy_comment_block(
                &mut legacy_block,
                &mut lines,
                &mut line_sources,
                &mut changes,
            );
            push_line(
                &mut lines,
                &mut line_sources,
                raw.trim_end().to_string(),
                Some(src_line_no),
            );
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
                flush_legacy_comment_block(
                    &mut legacy_block,
                    &mut lines,
                    &mut line_sources,
                    &mut changes,
                );
                flush_post_stamp_style(&mut post_stamp_style, &mut lines, &mut line_sources);
                pending_physical_dims = parse_physical_dims_marker(dims_part);
                continue;
            }
            if let Some(json_part) = trimmed_raw
                .strip_prefix(crate::db_utils::text_blocks::NATIVE_TEXT_BLOCK_BEGIN_MARKER)
            {
                flush_legacy_comment_block(
                    &mut legacy_block,
                    &mut lines,
                    &mut line_sources,
                    &mut changes,
                );
                flush_post_stamp_style(&mut post_stamp_style, &mut lines, &mut line_sources);
                if let Ok(payload) = serde_json::from_str::<
                    crate::db_utils::text_blocks::NativeTextBlockMarkerPayload,
                >(json_part)
                {
                    if payload.options.trim().is_empty() {
                        push_line(
                            &mut lines,
                            &mut line_sources,
                            "NATIVE_TEXT_BLOCK_START ()".to_string(),
                            Some(src_line_no),
                        );
                    } else {
                        push_line(
                            &mut lines,
                            &mut line_sources,
                            format!("NATIVE_TEXT_BLOCK_START ({})", payload.options.trim()),
                            Some(src_line_no),
                        );
                    }
                    for body_line in payload.body.replace("\r\n", "\n").split('\n') {
                        if body_line
                            .trim_start()
                            .to_ascii_uppercase()
                            .starts_with("NATIVE_TEXT_BLOCK_END")
                        {
                            push_line(
                                &mut lines,
                                &mut line_sources,
                                format!("\\{body_line}"),
                                Some(src_line_no),
                            );
                        } else {
                            push_line(
                                &mut lines,
                                &mut line_sources,
                                body_line.to_string(),
                                Some(src_line_no),
                            );
                        }
                    }
                    push_line(
                        &mut lines,
                        &mut line_sources,
                        "NATIVE_TEXT_BLOCK_END".to_string(),
                        Some(src_line_no),
                    );
                    supported_commands += 2;
                    skipping_native_text_block_fallback = true;
                    continue;
                }
            }
            if let Some(json_part) = trimmed_raw.strip_prefix(NATIVE_STAMP_STYLE_MARKER) {
                flush_legacy_comment_block(
                    &mut legacy_block,
                    &mut lines,
                    &mut line_sources,
                    &mut changes,
                );
                flush_post_stamp_style(&mut post_stamp_style, &mut lines, &mut line_sources);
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
                flush_post_stamp_style(&mut post_stamp_style, &mut lines, &mut line_sources);
            }
            if is_legacy_comment_line(raw, auto_banner_lines[index]) {
                legacy_block.push((src_line_no, raw.trim_end().to_string()));
            } else {
                flush_legacy_comment_block(
                    &mut legacy_block,
                    &mut lines,
                    &mut line_sources,
                    &mut changes,
                );
                push_line(
                    &mut lines,
                    &mut line_sources,
                    raw.to_string(),
                    Some(src_line_no),
                );
            }
            continue;
        }
        flush_legacy_comment_block(
            &mut legacy_block,
            &mut lines,
            &mut line_sources,
            &mut changes,
        );
        if !first_statement_seen {
            first_statement_seen = true;
            if trimmed_upper.eq_ignore_ascii_case("STAMPALBUM 1") {
                push_line(
                    &mut lines,
                    &mut line_sources,
                    "STAMPALBUM 1".to_string(),
                    Some(src_line_no),
                );
                if !emitted_auto_metadata {
                    extend_lines(
                        &mut lines,
                        &mut line_sources,
                        crate::album_utils::globals::build_album_metadata_header(album_title),
                        None,
                    );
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
            push_line(
                &mut lines,
                &mut line_sources,
                raw.trim_end().to_string(),
                Some(src_line_no),
            );
            continue;
        }
        if cmd_name == "NATIVE_TEXT_BLOCK_START" {
            pending_physical_dims = None;
            in_block_end = Some("NATIVE_TEXT_BLOCK_END");
            supported_commands += 1;
            push_line(
                &mut lines,
                &mut line_sources,
                raw.trim_end().to_string(),
                Some(src_line_no),
            );
            continue;
        }
        if !matches!(cmd_name.as_str(), "STAMP_HEADING" | "STAMP_HEADING_VA") {
            flush_post_stamp_style(&mut post_stamp_style, &mut lines, &mut line_sources);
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
                    extend_lines(&mut lines, &mut line_sources, pre, Some(src_line_no));
                }
                if cmd_total > 0 {
                    changes.push(ConversionChange {
                        line: src_line_no,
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
                changes.push(ConversionChange {
                    line: src_line_no,
                    kind: "upgraded_to_native".to_string(),
                    before: Some(raw.trim_end().to_string()),
                    after: final_upgraded.clone(),
                    note: describe_native_upgrade_note(&cmd_name, native_name),
                });
                push_line(
                    &mut lines,
                    &mut line_sources,
                    final_upgraded,
                    Some(src_line_no),
                );
            } else if let Some((normalized_line, extra_arg)) =
                normalize_legacy_row_start_args(&cmd_name, raw)
            {
                changes.push(ConversionChange {
                    line: src_line_no,
                    kind: "normalized_legacy_args".to_string(),
                    before: Some(raw.trim_end().to_string()),
                    after: normalized_line.clone(),
                    note: format!(
                        "Auto-fixed legacy {cmd_name}: removed unused 4th spacing value ({extra_arg}) that older .txt files included — equal-spaced rows calculate spacing automatically in Native PDF. No action needed."
                    ),
                });
                push_line(
                    &mut lines,
                    &mut line_sources,
                    normalized_line,
                    Some(src_line_no),
                );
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
                push_line(&mut lines, &mut line_sources, emitted, Some(src_line_no));
            }
            if let Some(style) = active_style {
                post_stamp_style = Some(style);
            } else if matches!(cmd_name.as_str(), "STAMP_HEADING" | "STAMP_HEADING_VA") {
                flush_post_stamp_style(&mut post_stamp_style, &mut lines, &mut line_sources);
            }
        } else {
            pending_physical_dims = None;
            let commented = format!("# NATIVE-TODO: {raw}");
            unsupported_names.push(format!("Line {src_line_no}: {cmd_name}"));
            changes.push(ConversionChange {
                line: src_line_no,
                kind: "commented_unsupported".to_string(),
                before: Some(raw.trim_end().to_string()),
                after: commented.clone(),
                note: format!(
                    "Disabled unsupported legacy command {cmd_name} with '# NATIVE-TODO:' so the rest of your album still converts cleanly (see Validation & Suggestions above for details)."
                ),
            });
            issues.push(ConversionIssue {
                severity: "warning".to_string(),
                line: Some(src_line_no),
                command: Some(cmd_name.clone()),
                message: format!(
                    "Unsupported command '{cmd_name}' commented out with '# NATIVE-TODO:'"
                ),
                suggestion: suggest_for_unsupported_command(&cmd_name),
            });
            push_line(&mut lines, &mut line_sources, commented, Some(src_line_no));
        }
    }
    flush_post_stamp_style(&mut post_stamp_style, &mut lines, &mut line_sources);
    flush_legacy_comment_block(
        &mut legacy_block,
        &mut lines,
        &mut line_sources,
        &mut changes,
    );
    strip_stale_page_centering_for_native_flow_pages(&mut lines, &mut line_sources);
    regenerate_stampalbum_page_banners(&mut lines, &mut line_sources);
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
        emitted_to_source_line: line_sources,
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
