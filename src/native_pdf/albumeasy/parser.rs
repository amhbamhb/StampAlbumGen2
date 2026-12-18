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

#[derive(Debug)]
pub(super) struct Command {
    pub(super) name: String,
    pub(super) args: Vec<Argument>,
    pub(super) line: usize,
    pub(super) invocation_line: Option<usize>,
}

impl Command {
    pub(super) fn location(&self) -> String {
        match self.invocation_line {
            Some(line) => format!(
                "Line {} (page-start group invoked at line {line})",
                self.line
            ),
            None => format!("Line {}", self.line),
        }
    }
}

pub(super) fn supported(name: &str) -> bool {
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
            | "STAMP_ADD_DIAMOND"
            | "STAMP_ADD_OVAL"
            | "STAMP_ADD_ROUND"
            | "STAMP_ADD_PENTAGON"
            | "STAMP_ADD_HEXAGON"
            | "STAMP_ADD_OCTAGON"
            | "STAMP_ADD_TRIANGLE"
            | "STAMP_ADD_TRIANGLE_INV"
            | "STAMP_ADD_RT_TRIANGLE"
            | "NATIVE_STAMP_SHAPE"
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

pub(super) fn command(line: &str, source_line: usize) -> Result<Command> {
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

pub(super) fn expand_group_line(template: &str, args: &[Argument]) -> Result<String> {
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

pub(super) fn input_commands(source: &str) -> Result<Vec<Command>> {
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

pub(super) fn count(c: &Command, min: usize, max: usize) -> Result<()> {
    if !(min..=max).contains(&c.args.len()) {
        return Err(format!("{} expects {min}..{max} arguments", c.name));
    }
    Ok(())
}

pub(super) fn n(c: &Command, index: usize) -> Result<f64> {
    number(
        c.args.get(index).ok_or("Missing numeric argument")?,
        &c.name,
        index + 1,
    )
}

pub(super) fn text(c: &Command, index: usize) -> Result<&str> {
    let arg = c.args.get(index).ok_or("Missing text argument")?;
    if !arg.quoted {
        return Err(format!("{} argument {} must be quoted", c.name, index + 1));
    }
    Ok(&arg.value)
}

pub(super) fn flag(c: &Command, index: usize) -> Result<bool> {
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
