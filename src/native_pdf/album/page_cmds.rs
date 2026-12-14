//! Page-level, metadata, border, header/footer, margin-text, and break command handlers
//! for `NativeAlbumBuilder`.

use super::builder::NativeAlbumBuilder;
use crate::native_pdf::{
    Result,
    colour::NamedColour,
    commands::{
        colour::colour_album_border::AlbumBorderColour,
        page::{
            album_pages_border::PageBorder,
            album_pages_crop_marks::AlbumPagesCropMarks,
            album_pages_decorative_border::{
                AlbumPagesDecorativeBorder, DecorativeBorderPolicy, resolve_definition_path,
            },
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
    document::Bounds,
    lexer::{Argument, integer, number, numbers, quoted, quoted_text, set_once, unquoted, words},
    pagination::NativePageBreak,
    stamp_heading::VerticalAlignment,
    stamp_image::NativePageBackgroundImage,
    stamp_rows::RowAlignment,
    text::MeasuredText,
};
use std::path::PathBuf;

impl NativeAlbumBuilder<'_> {
    /// Handles document, page, border, header/footer, margin-text, and break commands.
    /// Returns `Ok(true)` if `name` was handled, or `Ok(false)` if it belongs to another group.
    pub(super) fn try_handle_page_command(
        &mut self,
        name: &str,
        args: &[Argument],
        fail: &impl Fn(String) -> String,
    ) -> Result<bool> {
        match name {
            "ALBUM_AUTHOR" => {
                if args.len() != 1 {
                    return Err(fail(format!("{name} requires one quoted string")));
                }
                let val = quoted_text(&args[0], name).map_err(fail)?;
                set_once(&mut self.author, val, name).map_err(fail)?;
            }
            "ALBUM_TITLE" => {
                if args.len() != 1 {
                    return Err(fail(format!("{name} requires one quoted string")));
                }
                let val = quoted_text(&args[0], name).map_err(fail)?;
                set_once(&mut self.pdf_title, val, name).map_err(fail)?;
            }
            "ALBUM_PAGES_SIZE" | "NATIVE_PAGES_SIZE" | "NATIVE_PAGE_SIZE" => {
                let parsed =
                    PageSize::parse(&numbers(name, args, 2).map_err(fail)?).map_err(fail)?;
                if let Some(pb) = self
                    .page_breaks
                    .last_mut()
                    .filter(|_| !self.image_specs.is_empty())
                {
                    pb.page_size = Some(parsed);
                } else if self.page_size.is_some() {
                    return Err(fail(format!("Duplicate {name} command")));
                } else {
                    self.page_size = Some(parsed);
                }
            }
            "ALBUM_PAGES_MARGINS" | "NATIVE_PAGES_MARGINS" | "NATIVE_PAGE_MARGINS" => {
                set_once(
                    &mut self.margins,
                    Margins::parse(&numbers(name, args, 4).map_err(fail)?).map_err(fail)?,
                    name,
                )
                .map_err(fail)?;
            }
            "ALBUM_PAGES_MARGINSE" | "NATIVE_PAGES_MARGINSE" | "NATIVE_PAGE_MARGINSE" => {
                set_once(
                    &mut self.even_margins,
                    EvenMargins::parse(&numbers(name, args, 4).map_err(fail)?).map_err(fail)?,
                    name,
                )
                .map_err(fail)?;
            }
            "ALBUM_PAGES_SPACING" => {
                set_once(
                    &mut self.spacing,
                    Spacing::parse(&numbers(name, args, 2).map_err(fail)?).map_err(fail)?,
                    name,
                )
                .map_err(fail)?;
            }
            "ALBUM_PAGES_BORDER" | "NATIVE_PAGES_BORDER" | "NATIVE_PAGE_BORDER" => {
                self.handle_page_border(name, args, fail)?;
            }
            "COLOUR_ALBUM_BORDER"
            | "COLOR_ALBUM_BORDER"
            | "NATIVE_PAGES_BORDER_COLOUR"
            | "NATIVE_PAGES_BORDER_COLOR"
            | "NATIVE_PAGE_BORDER_COLOUR"
            | "NATIVE_PAGE_BORDER_COLOR"
            | "NATIVE_BORDER_COLOUR"
            | "NATIVE_BORDER_COLOR" => {
                let colour = words(name, args, 1)
                    .map_err(fail)?
                    .into_iter()
                    .next()
                    .ok_or_else(|| fail(format!("{name} requires one colour argument")))?;
                let parsed = AlbumBorderColour::parse(&[&colour]).map_err(fail)?;
                if let Some(pb) = self
                    .page_breaks
                    .last_mut()
                    .filter(|_| !self.image_specs.is_empty())
                {
                    pb.border_colour = Some(parsed);
                } else if self.border_colour.is_some() {
                    return Err(fail(format!("Duplicate {name} command")));
                } else {
                    self.border_colour = Some(parsed);
                }
            }
            "ALBUM_PAGES_DECORATIVE_BORDER" | "NATIVE_PAGE_DECORATIVE_BORDER" => {
                self.handle_decorative_border(name, args, fail)?;
            }
            "ALBUM_PAGES_CROP_MARKS" | "NATIVE_PAGES_CROP_MARKS" | "NATIVE_PAGE_CROP_MARKS" => {
                let arg_strs: Vec<&str> = args.iter().map(|a| a.value.as_str()).collect();
                let parsed = AlbumPagesCropMarks::parse_command_args(&arg_strs).map_err(fail)?;
                if let Some(pb) = self
                    .page_breaks
                    .last_mut()
                    .filter(|_| !self.image_specs.is_empty())
                {
                    pb.crop_marks = Some(parsed);
                } else if self.crop_marks.is_some() {
                    return Err(fail(format!("Duplicate {name} command")));
                } else {
                    self.crop_marks = Some(parsed);
                }
            }
            "COLOUR_ALBUM_DECORATIVE_BORDER" | "COLOR_ALBUM_DECORATIVE_BORDER" => {
                let colour = words(name, args, 1)
                    .map_err(fail)?
                    .into_iter()
                    .next()
                    .ok_or_else(|| fail(format!("{name} requires one named colour")))?;
                let parsed = NamedColour::parse(&colour).map_err(fail)?;
                if let Some(pb) = self
                    .page_breaks
                    .last_mut()
                    .filter(|_| !self.image_specs.is_empty())
                {
                    if let Some(Some(ref mut b)) = pb.decorative_border {
                        b.set_colour(parsed);
                    }
                } else if self.decorative_border_colour.is_some() {
                    return Err(fail(format!("Duplicate {name} command")));
                } else {
                    self.decorative_border_colour = Some(parsed);
                }
            }
            "NATIVE_PAGE_TITLE" => {
                if !matches!(args.len(), 4 | 5) {
                    return Err(fail(format!(
                        "{name} requires font, size in points, quoted text, following space in millimetres, and optional colour"
                    )));
                }
                let font = unquoted(&args[0], name).map_err(fail)?;
                let size = number(&args[1], name, 2).map_err(fail)?;
                let text = quoted(&args[2], name).map_err(fail)?;
                let following_space = number(&args[3], name, 4).map_err(fail)?;
                let colour = if let Some(arg) = args.get(4) {
                    NamedColour::parse(&arg.value).map_err(fail)?
                } else {
                    NamedColour::parse("black").map_err(fail)?
                };
                set_once(
                    &mut self.page_title,
                    AlbumPagesTitle::new(&font, size, &text, following_space, 0.0, colour)
                        .map_err(fail)?,
                    name,
                )
                .map_err(fail)?;
            }
            "NATIVE_PAGE_HEADER" => {
                if !matches!(args.len(), 6 | 7) {
                    return Err(fail(format!(
                        "{name} requires font, size in points, position, quoted text, margin padding, minimum height, and optional colour"
                    )));
                }
                let font = unquoted(&args[0], name).map_err(fail)?;
                let size = number(&args[1], name, 2).map_err(fail)?;
                let position = HeaderPosition::parse_for(
                    &unquoted(&args[2], name).map_err(fail)?,
                    "native page header position",
                )
                .map_err(fail)?;
                let text = quoted(&args[3], name).map_err(fail)?;
                let padding_mm = number(&args[4], name, 5).map_err(fail)?;
                let minimum_height_mm = number(&args[5], name, 6).map_err(fail)?;
                let colour = if let Some(arg) = args.get(6) {
                    NamedColour::parse(&arg.value).map_err(fail)?
                } else {
                    NamedColour::parse("black").map_err(fail)?
                };
                set_once(
                    &mut self.page_header,
                    AlbumPagesHeader::new(
                        &font,
                        size,
                        position,
                        &text,
                        HeaderPadding::parse(&[padding_mm]).map_err(fail)?,
                        minimum_height_mm,
                        colour,
                    )
                    .map_err(fail)?,
                    name,
                )
                .map_err(fail)?;
            }
            "NATIVE_PAGE_HEADER_NUMBER" => {
                self.handle_native_header_number(name, args, fail)?;
            }
            "ALBUM_PAGES_HEADER_NUMBER" => {
                self.handle_albumeasy_header_number(name, args, fail)?;
            }
            "NATIVE_PAGE_FOOTER_NUMBER" => {
                self.handle_native_footer_number(name, args, fail)?;
            }
            "NATIVE_PAGE_MARGIN_TEXT" => {
                self.handle_margin_text(name, args, fail)?;
            }
            "NATIVE_ROW_ALIGNMENT" => {
                let value = words(name, args, 1)
                    .map_err(fail)?
                    .into_iter()
                    .next()
                    .ok_or_else(|| fail(format!("{name} requires one alignment")))?;
                set_once(
                    &mut self.alignment,
                    RowAlignment::parse(&value).map_err(fail)?,
                    name,
                )
                .map_err(fail)?;
            }
            "NATIVE_PAGE_BACKGROUND_IMAGE" => {
                if args.len() != 5 {
                    return Err(fail(format!(
                        "{name} requires a quoted image path and x, y, width, and height in millimetres"
                    )));
                }
                let image_path = PathBuf::from(quoted(&args[0], name).map_err(fail)?);
                let [x, y, width, height] = numbers(name, &args[1..], 4)
                    .map_err(fail)?
                    .try_into()
                    .map_err(|_| fail(format!("{name} requires four numeric bounds")))?;
                if width <= 0.0 || height <= 0.0 {
                    return Err(fail(format!("{name} width and height must be positive")));
                }
                let bounds = Bounds {
                    left: x,
                    bottom: y,
                    right: x + width,
                    top: y + height,
                };
                bounds
                    .inset(0.0, 0.0)
                    .map_err(|error| fail(format!("{name} bounds: {error}")))?;
                set_once(
                    &mut self.page_background,
                    NativePageBackgroundImage {
                        image_path: self.asset_root.join(image_path),
                        bounds,
                    },
                    name,
                )
                .map_err(fail)?;
            }
            "NATIVE_PAGE_BREAK"
            | "NATIVE_PAGE_START"
            | "PAGE_START"
            | "NATIVE_PAGE_START_VAR"
            | "PAGE_START_VAR" => {
                let is_var = matches!(name, "PAGE_START_VAR" | "NATIVE_PAGE_START_VAR");
                if is_var {
                    if args.len() != 2 {
                        return Err(fail(format!(
                            "{name} takes two spacing values (horizontal and vertical)"
                        )));
                    }
                } else if !matches!(args.len(), 0 | 2) {
                    return Err(fail(format!(
                        "{name} takes no arguments or two spacing values"
                    )));
                }
                let spacing = if args.is_empty() {
                    None
                } else {
                    Some(Spacing::parse(&numbers(name, args, 2).map_err(fail)?).map_err(fail)?)
                };
                let count = self.image_specs.len() - self.section_start;
                if count > 0 {
                    self.section_counts.push(count);
                    self.section_start = self.image_specs.len();
                }
                self.page_breaks.push(NativePageBreak {
                    item_index: self.image_specs.len(),
                    spacing,
                    crop_marks: None,
                    decorative_border: None,
                    border: None,
                    border_colour: None,
                    page_size: None,
                });
            }
            "NATIVE_ROW_BREAK" => {
                if !args.is_empty() {
                    return Err(fail(format!("{name} takes no arguments")));
                }
                let count = self.image_specs.len().saturating_sub(self.section_start);
                if count == 0 {
                    return Err(fail(format!(
                        "{name} must follow a row containing at least one STAMP_IMAGE"
                    )));
                }
                self.section_counts.push(count);
                self.section_start = self.image_specs.len();
            }
            "NATIVE_PAGE_NUMBER_SECTION" => {
                if !args.is_empty() {
                    return Err(fail(format!("{name} takes no arguments")));
                }
                let item_count = self.image_specs.len();
                if item_count == 0
                    || self.numbering_section_starts.last().copied() == Some(item_count)
                {
                    return Err(fail(format!(
                        "{name} must follow at least one stamp and not duplicate a section boundary"
                    )));
                }
                self.numbering_section_starts.push(item_count);
            }
            "NATIVE_ROW_VERTICAL_ALIGNMENT" => {
                let values = words(name, args, 1).map_err(fail)?;
                if args[0].quoted {
                    return Err(fail(format!("{name} requires an unquoted alignment")));
                }
                self.vertical = VerticalAlignment::parse(&values[0]).map_err(fail)?;
            }
            _ => return Ok(false),
        }
        Ok(true)
    }

    fn handle_page_border(
        &mut self,
        name: &str,
        args: &[Argument],
        fail: &impl Fn(String) -> String,
    ) -> Result<()> {
        let (border_nums, border_col) = match args.len() {
            3 => (numbers(name, args, 3).map_err(fail)?, None),
            4 => {
                if !args[3].quoted
                    && !args[3].value.starts_with('#')
                    && args[3].value.parse::<f64>().is_ok()
                {
                    (numbers(name, args, 4).map_err(fail)?, None)
                } else {
                    let nums = numbers(name, &args[0..3], 3).map_err(fail)?;
                    let parsed_col =
                        AlbumBorderColour::parse(&[args[3].value.as_str()]).map_err(fail)?;
                    (nums, Some(parsed_col))
                }
            }
            5 => {
                let nums = numbers(name, &args[0..4], 4).map_err(fail)?;
                let parsed_col =
                    AlbumBorderColour::parse(&[args[4].value.as_str()]).map_err(fail)?;
                (nums, Some(parsed_col))
            }
            _ => {
                return Err(fail(format!(
                    "{name} requires three to five arguments (3 or 4 dimensions and optional colour)"
                )));
            }
        };
        let parsed = PageBorder::parse(&border_nums).map_err(fail)?;
        if let Some(pb) = self
            .page_breaks
            .last_mut()
            .filter(|_| !self.image_specs.is_empty())
        {
            pb.border = Some(parsed);
            if let Some(col) = border_col {
                pb.border_colour = Some(col);
            }
        } else if self.border.is_some() {
            return Err(fail(format!("Duplicate {name} command")));
        } else {
            self.border = Some(parsed);
            if let Some(col) = border_col {
                self.border_colour = Some(col);
            }
        }
        Ok(())
    }

    fn handle_decorative_border(
        &mut self,
        name: &str,
        args: &[Argument],
        fail: &impl Fn(String) -> String,
    ) -> Result<()> {
        if args.len() != 1 {
            return Err(fail(format!(
                "{name} requires a quoted definition filename"
            )));
        }
        let filename = quoted(&args[0], name).map_err(fail)?;
        if let Some(pb) = self
            .page_breaks
            .last_mut()
            .filter(|_| !self.image_specs.is_empty())
        {
            if filename.eq_ignore_ascii_case("none") {
                pb.decorative_border = Some(None);
            } else {
                let resolved = resolve_definition_path(&filename, self.asset_root);
                let active_col = self
                    .decorative_border_colour
                    .or_else(|| pb.border_colour.map(|c| c.named()))
                    .unwrap_or_else(|| {
                        self.border_colour
                            .map(|c| c.named())
                            .unwrap_or(NamedColour::BLACK)
                    });
                let policy = DecorativeBorderPolicy::default().with_colour(active_col);
                let loaded = AlbumPagesDecorativeBorder::load(&resolved, policy)?;
                pb.decorative_border = Some(Some(loaded));
            }
        } else if self.decorative_border_file.is_some() {
            return Err(fail(format!("Duplicate {name} command")));
        } else {
            self.decorative_border_file = Some(filename);
        }
        Ok(())
    }

    fn handle_native_header_number(
        &mut self,
        name: &str,
        args: &[Argument],
        fail: &impl Fn(String) -> String,
    ) -> Result<()> {
        if args.len() != 8 && args.len() != 9 {
            return Err(fail(format!(
                "{name} requires font, point size, position, integer start, quoted prefix, quoted suffix, padding mm, minimum height mm, and optional colour"
            )));
        }
        let colour_str = if args.len() == 9 {
            unquoted(&args[8], name).map_err(fail)?
        } else {
            "black".to_string()
        };
        let style = AlbumPagesHeader::new(
            &unquoted(&args[0], name).map_err(fail)?,
            number(&args[1], name, 2).map_err(fail)?,
            HeaderPosition::parse_for(
                &unquoted(&args[2], name).map_err(fail)?,
                "native page header number position",
            )
            .map_err(fail)?,
            "1",
            HeaderPadding::parse(&[number(&args[6], name, 7).map_err(fail)?]).map_err(fail)?,
            number(&args[7], name, 8).map_err(fail)?,
            NamedColour::parse(&colour_str).map_err(fail)?,
        )
        .map_err(fail)?;
        set_once(
            &mut self.header_number,
            AlbumPagesHeaderNumber::new(
                style,
                integer(&args[3], name, 4).map_err(fail)?,
                &quoted(&args[4], name).map_err(fail)?,
                &quoted(&args[5], name).map_err(fail)?,
            )
            .map_err(fail)?,
            name,
        )
        .map_err(fail)
    }

    fn handle_albumeasy_header_number(
        &mut self,
        name: &str,
        args: &[Argument],
        fail: &impl Fn(String) -> String,
    ) -> Result<()> {
        if args.len() < 3 || args.len() > 6 {
            return Err(fail(format!(
                "{name} requires font, point size, position, and optional start, quoted prefix, quoted suffix"
            )));
        }
        let font = unquoted(&args[0], name).map_err(fail)?;
        let size = number(&args[1], name, 2).map_err(fail)?;
        let position = HeaderPosition::parse_for(
            &unquoted(&args[2], name).map_err(fail)?,
            "header number position",
        )
        .map_err(fail)?;
        let start = if args.len() > 3 {
            integer(&args[3], name, 4).map_err(fail)?
        } else {
            1
        };
        let before = if args.len() > 4 {
            quoted(&args[4], name).map_err(fail)?
        } else {
            String::new()
        };
        let after = if args.len() > 5 {
            quoted(&args[5], name).map_err(fail)?
        } else {
            String::new()
        };
        let style = AlbumPagesHeader::new(
            &font,
            size,
            position,
            "1",
            HeaderPadding::parse(&[0.0]).map_err(fail)?,
            0.0,
            NamedColour::parse("black").map_err(fail)?,
        )
        .map_err(fail)?;
        set_once(
            &mut self.header_number,
            AlbumPagesHeaderNumber::new(style, start, &before, &after).map_err(fail)?,
            name,
        )
        .map_err(fail)
    }

    fn handle_native_footer_number(
        &mut self,
        name: &str,
        args: &[Argument],
        fail: &impl Fn(String) -> String,
    ) -> Result<()> {
        if !matches!(args.len(), 8 | 9) {
            return Err(fail(format!(
                "{name} requires font, point size, position, integer start, quoted prefix, quoted suffix, padding mm, minimum height mm, and optional colour"
            )));
        }
        let style = AlbumPagesFooter::new(
            &unquoted(&args[0], name).map_err(fail)?,
            number(&args[1], name, 2).map_err(fail)?,
            HeaderPosition::parse(&unquoted(&args[2], name).map_err(fail)?).map_err(fail)?,
            "1",
            FooterPadding::parse(&[number(&args[6], name, 7).map_err(fail)?]).map_err(fail)?,
            number(&args[7], name, 8).map_err(fail)?,
            if let Some(arg) = args.get(8) {
                NamedColour::parse(&arg.value).map_err(fail)?
            } else {
                NamedColour::parse("black").map_err(fail)?
            },
        )
        .map_err(fail)?;
        set_once(
            &mut self.footer_number,
            AlbumPagesFooterNumber::new(
                style,
                integer(&args[3], name, 4).map_err(fail)?,
                &quoted(&args[4], name).map_err(fail)?,
                &quoted(&args[5], name).map_err(fail)?,
            )
            .map_err(fail)?,
            name,
        )
        .map_err(fail)
    }

    fn handle_margin_text(
        &mut self,
        name: &str,
        args: &[Argument],
        fail: &impl Fn(String) -> String,
    ) -> Result<()> {
        if args.len() != 8 {
            return Err(fail(format!(
                "{name} requires font, size, quoted text, position, alignment, direction, explicit border gap mm and colour"
            )));
        }
        for index in [0, 3, 4, 5] {
            if args[index].quoted {
                return Err(fail(format!(
                    "{name} argument {} must be unquoted",
                    index + 1
                )));
            }
        }
        if self.margin_text.len() == 2 {
            return Err(fail(format!("{name} supports at most two definitions")));
        }
        self.margin_text.push(
            AlbumPagesMarginText::new(
                MeasuredText::new(
                    &args[0].value,
                    number(&args[1], name, 2).map_err(fail)?,
                    &quoted(&args[2], name).map_err(fail)?,
                )
                .map_err(fail)?,
                MarginPosition::parse(&args[3].value).map_err(fail)?,
                MarginAlignment::parse(&args[4].value).map_err(fail)?,
                MarginDirection::parse(&args[5].value).map_err(fail)?,
                number(&args[6], name, 7).map_err(fail)?,
                NamedColour::parse(&args[7].value).map_err(fail)?,
            )
            .map_err(fail)?,
        );
        Ok(())
    }
}
