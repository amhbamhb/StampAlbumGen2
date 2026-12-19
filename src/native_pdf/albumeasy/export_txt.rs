//! One-way legacy AlbumEasy `.txt` exporter from a Native PDF `.stampalbum` file.
//!
//! Exporting a `.stampalbum` file to `.txt` strips/comments out native-only
//! `.stampalbum` features (such as `STAMPALBUM 1`, `NATIVE_TEXT_BLOCK_*`,
//! `NATIVE_STAMP_IMAGE_*`, `NATIVE_STAMP_BORDER_STYLE`, hex colors, etc.) and
//! maps 1-to-1 reversible `NATIVE_*` aliases back to their AlbumEasy command
//! names. The country remains in `.stampalbum`-only mode going forward.

use super::super::{Result, lexer::strip_comment};
use super::convert::ConversionChange;
use std::fs;
use std::io::{BufRead, BufReader};
use std::path::Path;

/// Header marker placed on the first line of `.txt` files produced by
/// [`export_stampalbum_to_txt`]. Used by Review UI status inspection to
/// distinguish exported compatibility copies from legacy AlbumEasy source files.
pub const EXPORTED_TXT_MARKER: &str = "# [EXPORTED_FROM_STAMPALBUM]";

#[derive(Clone, Debug, serde::Serialize)]
pub struct TxtExportReport {
    pub source_path: String,
    pub output_path: String,
    pub backup_path: Option<String>,
    pub total_lines: usize,
    pub preserved_commands: usize,
    pub mapped_commands: usize,
    pub omitted_native_commands: usize,
    pub omitted_command_names: Vec<String>,
    pub changes: Vec<ConversionChange>,
}

/// Returns `true` if `path` starts with [`EXPORTED_TXT_MARKER`] within its first
/// few lines, indicating it is a compatibility `.txt` exported from `.stampalbum`.
pub fn is_exported_legacy_txt_file(path: &Path) -> bool {
    let Ok(file) = fs::File::open(path) else {
        return false;
    };
    let reader = BufReader::new(file);
    for line in reader.lines().take(8).flatten() {
        let trimmed = line.trim_start_matches('\u{feff}').trim();
        if trimmed == EXPORTED_TXT_MARKER {
            return true;
        }
    }
    false
}

/// Returns `true` if a single color argument token uses a Native PDF–only colour
/// representation (`#RGB`/`#RGBA`/`#RRGGBB`/`#RRGGBBAA`, `rgb(...)`/`rgba(...)`,
/// or, when `allow_bare_hex` is `true`, a bare 6-digit hex code like `FF0000`)
/// that legacy AlbumEasy `.txt` does not accept.
fn token_is_native_only_color(raw: &str, allow_bare_hex: bool) -> bool {
    let s = raw.trim();
    if let Some(hex) = s.strip_prefix('#') {
        return matches!(hex.len(), 3 | 4 | 6 | 8) && hex.chars().all(|c| c.is_ascii_hexdigit());
    }
    let lower = s.to_ascii_lowercase();
    if (lower.starts_with("rgb(") || lower.starts_with("rgba(")) && lower.ends_with(')') {
        return true;
    }
    if allow_bare_hex
        && s.len() == 6
        && s.chars().all(|c| c.is_ascii_hexdigit())
        && !s.chars().all(|c| c.is_ascii_digit())
    {
        return true;
    }
    false
}

/// Tokenizes the parenthesized argument list of a command line, returning
/// `(unquoted_value, raw_token_text)` pairs.
fn extract_parenthesized_args(code_part: &str) -> Option<Vec<(String, String)>> {
    let open_idx = code_part.find('(')?;
    let rest = &code_part[open_idx + 1..];
    // Find the closing `)` outside quotes so trailing inline comments are ignored.
    let mut in_quotes = false;
    let mut prev_escape = false;
    let mut close_idx = rest.len();
    for (idx, ch) in rest.char_indices() {
        if prev_escape {
            prev_escape = false;
            continue;
        }
        if ch == '\\' && in_quotes {
            prev_escape = true;
            continue;
        }
        if ch == '"' {
            in_quotes = !in_quotes;
            continue;
        }
        if !in_quotes && ch == ')' {
            close_idx = idx;
            break;
        }
    }
    let inside = &rest[..close_idx];

    let mut args = Vec::new();
    let mut chars = inside.chars().peekable();
    while let Some(&ch) = chars.peek() {
        if ch.is_whitespace() || ch == '\\' {
            chars.next();
            continue;
        }
        if ch == '"' {
            chars.next();
            let mut val = String::new();
            let mut raw = String::from("\"");
            let mut esc = false;
            for c in chars.by_ref() {
                raw.push(c);
                if esc {
                    val.push(c);
                    esc = false;
                } else if c == '\\' {
                    esc = true;
                } else if c == '"' {
                    break;
                } else {
                    val.push(c);
                }
            }
            args.push((val, raw));
        } else {
            let mut val = String::new();
            let mut depth = 0usize;
            while let Some(&c) = chars.peek() {
                if depth == 0 && (c.is_whitespace() || c == ')' || c == '\\') {
                    break;
                }
                if c == '(' {
                    depth += 1;
                } else if c == ')' {
                    depth = depth.saturating_sub(1);
                }
                val.push(c);
                chars.next();
            }
            if !val.is_empty() {
                args.push((val.clone(), val));
            }
        }
    }
    Some(args)
}

/// Returns true if the command's colour argument(s) contain a Native PDF–only colour
/// format (`#hex`, bare 6-digit hex like `FF0000`, or `rgb(...)`/`rgba(...)`),
/// without misclassifying numeric border dimensions as bare hex.
fn command_has_native_only_color(cmd_upper: &str, code_part: &str) -> bool {
    let Some(args) = extract_parenthesized_args(code_part) else {
        return false;
    };
    let is_border_or_mixed = matches!(
        cmd_upper,
        "NATIVE_PAGE_BORDER"
            | "NATIVE_PAGES_BORDER"
            | "ALBUM_PAGES_BORDER"
            | "ALBUM_PAGES_BORDER2"
            | "ALBUM_PAGES_BORDER3"
            | "NATIVE_PAGE_CROP_MARKS"
            | "NATIVE_PAGES_CROP_MARKS"
            | "ALBUM_PAGES_CROP_MARKS"
            | "STAMP_INNER_BORDER"
            | "NATIVE_STAMP_INNER_BORDER"
    );
    if is_border_or_mixed {
        // For page borders (4 numeric dims + optional 5th color), inner borders (2 dims + optional style/color),
        // or crop marks (numeric lengths + optional color), check only non-numeric / trailing color arguments.
        let color_candidates: Vec<&str> = match cmd_upper {
            "NATIVE_PAGE_BORDER"
            | "NATIVE_PAGES_BORDER"
            | "ALBUM_PAGES_BORDER"
            | "ALBUM_PAGES_BORDER2"
            | "ALBUM_PAGES_BORDER3" => args.get(4).map(|(v, _)| v.as_str()).into_iter().collect(),
            "STAMP_INNER_BORDER" | "NATIVE_STAMP_INNER_BORDER" => {
                args.iter().skip(2).map(|(v, _)| v.as_str()).collect()
            }
            _ => args.iter().skip(1).map(|(v, _)| v.as_str()).collect(),
        };
        color_candidates
            .into_iter()
            .any(|v| token_is_native_only_color(v, true))
    } else {
        // Pure colour commands (COLOR_*, COLOUR_*, NATIVE_BORDER_COLOR, NATIVE_STAMP_BACKGROUND, etc.):
        // check every argument token for #hex, rgb(...), or bare hex.
        args.iter()
            .any(|(v, _)| token_is_native_only_color(v, true))
    }
}

/// If `NATIVE_PAGE_BORDER` / `NATIVE_PAGES_BORDER` carries a 5th inline color argument
/// (e.g. `NATIVE_PAGE_BORDER (0.1 0.5 0.1 1.0 black)`), splits it into two valid legacy
/// AlbumEasy commands: `COLOR_ALBUM_BORDER (black)` + `ALBUM_PAGES_BORDER (0.1 0.5 0.1 1.0)`.
fn split_inline_page_border_color(cmd_upper: &str, code_part: &str) -> Option<(String, String)> {
    if !matches!(cmd_upper, "NATIVE_PAGE_BORDER" | "NATIVE_PAGES_BORDER") {
        return None;
    }
    let args = extract_parenthesized_args(code_part)?;
    if args.len() != 5 {
        return None;
    }
    let dims = args[..4]
        .iter()
        .map(|(_, raw)| raw.as_str())
        .collect::<Vec<_>>()
        .join(" ");
    let color_token = args[4].1.trim();
    Some((
        format!("COLOR_ALBUM_BORDER ({color_token})"),
        format!("ALBUM_PAGES_BORDER ({dims})"),
    ))
}

fn is_color_command(upper: &str) -> bool {
    upper.contains("COLOR")
        || upper.contains("COLOUR")
        || matches!(
            upper,
            "NATIVE_STAMP_BACKGROUND"
                | "NATIVE_PAGE_BORDER"
                | "NATIVE_PAGES_BORDER"
                | "ALBUM_PAGES_BORDER"
                | "ALBUM_PAGES_BORDER2"
                | "ALBUM_PAGES_BORDER3"
                | "NATIVE_PAGE_CROP_MARKS"
                | "NATIVE_PAGES_CROP_MARKS"
                | "ALBUM_PAGES_CROP_MARKS"
                | "STAMP_INNER_BORDER"
                | "NATIVE_STAMP_INNER_BORDER"
        )
}

/// Returns `true` if the active (non-comment) portion of `raw` ends with a
/// backslash line continuation (`\`), matching the Native PDF parser.
fn ends_with_line_continuation(raw: &str) -> bool {
    strip_comment(raw).trim_end().ends_with('\\')
}

/// Collects the active code of a potentially backslash-continued statement
/// starting at `start_idx` so hex-color checks see arguments on continuation lines.
fn collect_continued_statement_code(raw_lines: &[&str], start_idx: usize) -> String {
    let mut combined = String::new();
    let mut idx = start_idx;
    while idx < raw_lines.len() {
        let stripped = strip_comment(raw_lines[idx]).trim();
        let continued = stripped.ends_with('\\');
        let seg = if continued {
            stripped.strip_suffix('\\').unwrap_or(stripped).trim_end()
        } else {
            stripped
        };
        if !combined.is_empty() && !seg.is_empty() {
            combined.push(' ');
        }
        combined.push_str(seg);
        if !continued {
            break;
        }
        idx += 1;
    }
    combined
}

/// Maps 1-to-1 reversible `NATIVE_*` command aliases back to their AlbumEasy
/// `.txt` equivalents. Returns `None` for native-only commands that have no
/// legacy AlbumEasy equivalent.
fn reversible_native_to_albumeasy(cmd_name: &str) -> Option<&'static str> {
    match cmd_name {
        "NATIVE_PAGE_SIZE" | "NATIVE_PAGES_SIZE" => Some("ALBUM_PAGES_SIZE"),
        "NATIVE_PAGE_MARGINS" | "NATIVE_PAGES_MARGINS" => Some("ALBUM_PAGES_MARGINS"),
        "NATIVE_PAGE_MARGINSE" | "NATIVE_PAGES_MARGINSE" => Some("ALBUM_PAGES_MARGINSE"),
        "NATIVE_PAGE_SPACING" | "NATIVE_PAGES_SPACING" => Some("ALBUM_PAGES_SPACING"),
        "NATIVE_PAGE_BORDER" | "NATIVE_PAGES_BORDER" => Some("ALBUM_PAGES_BORDER"),
        "NATIVE_PAGE_CROP_MARKS" | "NATIVE_PAGES_CROP_MARKS" => Some("ALBUM_PAGES_CROP_MARKS"),
        "NATIVE_PAGE_DECORATIVE_BORDER" => Some("ALBUM_PAGES_DECORATIVE_BORDER"),
        "NATIVE_BORDER_COLOR"
        | "NATIVE_BORDER_COLOUR"
        | "NATIVE_PAGE_BORDER_COLOR"
        | "NATIVE_PAGE_BORDER_COLOUR"
        | "NATIVE_PAGES_BORDER_COLOR"
        | "NATIVE_PAGES_BORDER_COLOUR" => Some("COLOR_ALBUM_BORDER"),
        "NATIVE_DECORATIVE_BORDER_COLOR" | "NATIVE_DECORATIVE_BORDER_COLOUR" => {
            Some("COLOR_ALBUM_DECORATIVE_BORDER")
        }
        "NATIVE_STAMP_BACKGROUND" => Some("COLOR_STAMP_BACKGROUND"),
        "NATIVE_STAMP_HEADING_PADDING" => Some("STAMP_HEADING_PADDING"),
        "NATIVE_STAMP_FOOTER_TEXT_ALIGN" => Some("STAMP_FOOTER_TXT_ALIGN"),
        "NATIVE_STAMP_FOOTER_TEXT_PAD" => Some("STAMP_FOOTER_TXT_PAD"),
        "NATIVE_STAMP_SETTINGS_SAVE" => Some("ALBUM_STAMP_SETTINGS_SAVE"),
        "NATIVE_STAMP_SETTINGS_RESTORE" => Some("ALBUM_STAMP_SETTINGS_RESTORE"),
        "NATIVE_PAGE_START" | "NATIVE_PAGE_BREAK" => Some("PAGE_START"),
        "NATIVE_PAGE_START_VAR" => Some("PAGE_START_VAR"),
        "NATIVE_PAGE_COLUMN_START" => Some("PAGE_COLUMN_START"),
        "NATIVE_PAGE_COLUMN_NEXT" => Some("PAGE_COLUMN_NEXT"),
        "NATIVE_PAGE_COLUMN_STOP" => Some("PAGE_COLUMN_STOP"),
        _ => None,
    }
}

fn replace_leading_command_token(raw: &str, old_cmd: &str, new_cmd: &str) -> String {
    let trimmed_start = raw.trim_start();
    let leading_ws = &raw[..raw.len() - trimmed_start.len()];
    let rest = &trimmed_start[old_cmd.len()..];
    format!("{leading_ws}{new_cmd}{rest}")
}

/// Export a `.stampalbum` file to a legacy AlbumEasy `.txt` compatibility copy.
///
/// - Any existing file at `output` is backed up to `<stem>.created-<timestamp>.txt`
///   before overwriting.
/// - Native-only `.stampalbum` features (`STAMPALBUM 1`, `NATIVE_TEXT_BLOCK_*`,
///   `NATIVE_STAMP_*` styling/rotations/labels, hex colors, etc.) are commented
///   out with `# [OMITTED-NATIVE]` so AlbumEasy ignores them cleanly.
/// - The original `.stampalbum` file is never modified.
pub fn export_stampalbum_to_txt(input: &Path, output: &Path) -> Result<TxtExportReport> {
    let source =
        fs::read_to_string(input).map_err(|e| format!("Cannot read {}: {e}", input.display()))?;
    let src_name = input
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("album.stampalbum");

    let raw_lines: Vec<&str> = source.lines().collect();
    let total_lines = raw_lines.len();

    let mut out_lines: Vec<String> = Vec::with_capacity(total_lines + 8);
    out_lines.push(EXPORTED_TXT_MARKER.to_string());
    out_lines.push(format!(
        "# Exported from {src_name} — legacy AlbumEasy .txt compatibility copy."
    ));
    out_lines.push(
        "# NOTE: Native .stampalbum styling, rotations, text blocks, and native-only directives were omitted."
            .to_string(),
    );
    out_lines.push(
        "# This AlbumEasy .txt export will NOT look the same as the Native PDF (.stampalbum) album."
            .to_string(),
    );
    out_lines.push("# This country continues using .stampalbum going forward.".to_string());

    let mut preserved_commands = 0usize;
    let mut mapped_commands = 0usize;
    let mut omitted_native_commands = 0usize;
    let mut omitted_command_names: Vec<String> = Vec::new();
    let mut changes: Vec<ConversionChange> = Vec::new();
    let mut in_native_text_block = false;
    let mut in_omitted_continuation = false;

    let mut record_omitted_name = |name: &str| {
        if !omitted_command_names
            .iter()
            .any(|existing| existing == name)
        {
            omitted_command_names.push(name.to_string());
        }
    };

    for (idx, raw) in raw_lines.iter().enumerate() {
        let line_no = idx + 1;
        let trimmed = raw.trim();

        if in_native_text_block {
            out_lines.push(format!("# [OMITTED-NATIVE] {raw}"));
            let normalized_end = strip_comment(raw).trim().trim_end_matches(';').trim();
            if normalized_end.eq_ignore_ascii_case("NATIVE_TEXT_BLOCK_END") {
                in_native_text_block = false;
            }
            continue;
        }

        if in_omitted_continuation {
            out_lines.push(format!("# [OMITTED-NATIVE] {raw}"));
            if !ends_with_line_continuation(raw) {
                in_omitted_continuation = false;
            }
            continue;
        }

        if trimmed.is_empty() || trimmed.starts_with('#') {
            if trimmed != EXPORTED_TXT_MARKER {
                out_lines.push((*raw).to_string());
            }
            continue;
        }

        let code = strip_comment(raw).trim().trim_end_matches(';').trim();
        if code.is_empty() {
            out_lines.push((*raw).to_string());
            continue;
        }

        if code.eq_ignore_ascii_case("STAMPALBUM 1") {
            let commented = format!("# [OMITTED-NATIVE] {raw}");
            omitted_native_commands += 1;
            record_omitted_name("STAMPALBUM");
            changes.push(ConversionChange {
                line: line_no,
                kind: "omitted_native".to_string(),
                before: Some((*raw).to_string()),
                after: commented.clone(),
                note: "Omitted .stampalbum version header for legacy AlbumEasy .txt".to_string(),
            });
            out_lines.push(commented);
            continue;
        }

        let raw_token = code
            .split(|c: char| c.is_whitespace() || c == '(')
            .next()
            .unwrap_or("");
        let cmd_name = raw_token.to_ascii_uppercase();

        if cmd_name == "NATIVE_TEXT_BLOCK_START" {
            let commented = format!("# [OMITTED-NATIVE] {raw}");
            in_native_text_block = true;
            omitted_native_commands += 1;
            record_omitted_name("NATIVE_TEXT_BLOCK_START");
            changes.push(ConversionChange {
                line: line_no,
                kind: "omitted_native".to_string(),
                before: Some((*raw).to_string()),
                after: commented.clone(),
                note: "Omitted Native PDF Markdown text block (not supported in AlbumEasy .txt)"
                    .to_string(),
            });
            out_lines.push(commented);
            continue;
        }

        if cmd_name == "NATIVE_TEXT_BLOCK_END" {
            let commented = format!("# [OMITTED-NATIVE] {raw}");
            omitted_native_commands += 1;
            record_omitted_name("NATIVE_TEXT_BLOCK_END");
            out_lines.push(commented);
            continue;
        }

        let full_stmt_code = if ends_with_line_continuation(raw) {
            collect_continued_statement_code(&raw_lines, idx)
        } else {
            code.to_string()
        };

        if is_color_command(&cmd_name) && command_has_native_only_color(&cmd_name, &full_stmt_code)
        {
            let commented = format!("# [OMITTED-NATIVE] {raw}");
            omitted_native_commands += 1;
            record_omitted_name(&cmd_name);
            changes.push(ConversionChange {
                line: line_no,
                kind: "omitted_native".to_string(),
                before: Some((*raw).to_string()),
                after: commented.clone(),
                note: format!(
                    "Omitted {cmd_name} with Native PDF-only color format (AlbumEasy .txt only supports named colors)"
                ),
            });
            out_lines.push(commented);
            if ends_with_line_continuation(raw) {
                in_omitted_continuation = true;
            }
            continue;
        }

        if let Some((color_cmd, border_cmd)) =
            split_inline_page_border_color(&cmd_name, &full_stmt_code)
        {
            mapped_commands += 1;
            changes.push(ConversionChange {
                line: line_no,
                kind: "mapped_to_albumeasy".to_string(),
                before: Some((*raw).to_string()),
                after: format!("{color_cmd} ; {border_cmd}"),
                note: format!(
                    "Split {cmd_name} inline color into legacy COLOR_ALBUM_BORDER + 4-argument ALBUM_PAGES_BORDER"
                ),
            });
            out_lines.push(color_cmd);
            out_lines.push(border_cmd);
            if ends_with_line_continuation(raw) {
                in_omitted_continuation = true;
            }
            continue;
        }

        if let Some(ae_cmd) = reversible_native_to_albumeasy(&cmd_name) {
            let rewritten = replace_leading_command_token(raw, raw_token, ae_cmd);
            mapped_commands += 1;
            changes.push(ConversionChange {
                line: line_no,
                kind: "mapped_to_albumeasy".to_string(),
                before: Some((*raw).to_string()),
                after: rewritten.clone(),
                note: format!("Mapped {cmd_name} -> {ae_cmd}"),
            });
            out_lines.push(rewritten);
            continue;
        }

        if cmd_name.starts_with("NATIVE_") {
            let commented = format!("# [OMITTED-NATIVE] {raw}");
            omitted_native_commands += 1;
            record_omitted_name(&cmd_name);
            changes.push(ConversionChange {
                line: line_no,
                kind: "omitted_native".to_string(),
                before: Some((*raw).to_string()),
                after: commented.clone(),
                note: format!(
                    "Omitted native-only command {cmd_name} (not supported in legacy AlbumEasy .txt)"
                ),
            });
            out_lines.push(commented);
            if ends_with_line_continuation(raw) {
                in_omitted_continuation = true;
            }
            continue;
        }

        preserved_commands += 1;
        out_lines.push((*raw).to_string());
    }

    let backup_path = match crate::file_utils::backup_existing_file_timestamped(output) {
        Ok(Some(backup)) => {
            log::info!(
                "Created backup of existing .txt file before legacy export at {}",
                backup.display()
            );
            Some(backup.display().to_string())
        }
        Ok(None) => None,
        Err(err) => {
            log::error!(
                "Failed to create backup of existing .txt before legacy export ({}): {}",
                output.display(),
                err
            );
            return Err(format!(
                "Cannot back up existing {} before overwrite: {err}",
                output.display()
            ));
        }
    };

    let content = format!("{}\n", out_lines.join("\n"));
    fs::write(output, content).map_err(|e| format!("Cannot write {}: {e}", output.display()))?;

    Ok(TxtExportReport {
        source_path: input.display().to_string(),
        output_path: output.display().to_string(),
        backup_path,
        total_lines,
        preserved_commands,
        mapped_commands,
        omitted_native_commands,
        omitted_command_names,
        changes,
    })
}

#[cfg(test)]
#[path = "export_txt_tests.rs"]
mod tests;
