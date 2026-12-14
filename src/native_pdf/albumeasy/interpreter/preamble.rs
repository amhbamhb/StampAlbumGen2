//! Preamble parser for AlbumEasy / `.stampalbum` documents.
//!
//! Reads all page-level commands occurring before the first `PAGE_START*` and
//! constructs the base `PageSettings` (plus default border colour metadata)
//! with optional `[native_pdf.*]` config overrides applied.

use super::{is_page_start_command, parse_page_border_args};
use crate::native_pdf::{
    Result,
    albumeasy::parser::{Command, count, n, text},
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
    document::PageSettings,
    lexer::integer,
    text::MeasuredText,
};
use std::path::Path;

pub(super) struct PreambleResult {
    pub(super) settings: PageSettings,
    pub(super) border_colour: NamedColour,
    pub(super) border_colour_name: String,
}

struct PageNumberSpec {
    line: usize,
    font: String,
    size_pt: f64,
    position: HeaderPosition,
    start: i32,
    before: String,
    after: String,
}

fn parse_page_number_spec(c: &Command, pos_token: &str) -> Result<PageNumberSpec> {
    Ok(PageNumberSpec {
        line: c.line,
        font: c.args[0].value.clone(),
        size_pt: n(c, 1)?,
        position: HeaderPosition::parse(pos_token)?,
        start: if c.args.len() > 3 {
            integer(&c.args[3], &c.name, 4)?
        } else {
            1
        },
        before: if c.args.len() > 4 {
            text(c, 4)?.to_string()
        } else {
            String::new()
        },
        after: if c.args.len() > 5 {
            text(c, 5)?.to_string()
        } else {
            String::new()
        },
    })
}

struct PreambleBuilder {
    size: Option<PageSize>,
    margins: Option<Margins>,
    even_margins: Option<EvenMargins>,
    spacing: Option<Spacing>,
    border: Option<PageBorder>,
    title: Option<(String, f64, String, f64)>,
    header: Option<(String, f64, HeaderPosition, String)>,
    header_number: Option<PageNumberSpec>,
    header_pad: f64,
    footer_number: Option<PageNumberSpec>,
    footer_pad: f64,
    margin_text: Vec<(
        usize,
        MeasuredText,
        MarginPosition,
        MarginAlignment,
        MarginDirection,
    )>,
    margin_padding: f64,
    author: Option<String>,
    pdf_title: Option<String>,
    border_colour: NamedColour,
    border_colour_name: String,
    header_colour: NamedColour,
    title_colour: NamedColour,
    footer_colour: NamedColour,
    margin_colour: NamedColour,
    decorative_border_file: Option<(usize, String)>,
    decorative_border_colour: Option<NamedColour>,
    crop_marks: Option<AlbumPagesCropMarks>,
}

impl PreambleBuilder {
    fn new() -> Result<Self> {
        let black = NamedColour::parse("black")?;
        Ok(Self {
            size: None,
            margins: None,
            even_margins: None,
            spacing: None,
            border: None,
            title: None,
            header: None,
            header_number: None,
            header_pad: 0.0,
            footer_number: None,
            footer_pad: 0.0,
            margin_text: Vec::new(),
            margin_padding: 0.0,
            author: None,
            pdf_title: None,
            border_colour: black,
            border_colour_name: "black".to_string(),
            header_colour: black,
            title_colour: black,
            footer_colour: black,
            margin_colour: black,
            decorative_border_file: None,
            decorative_border_colour: None,
            crop_marks: None,
        })
    }

    fn apply_command(&mut self, c: &Command) -> Result<()> {
        match c.name.to_uppercase().as_str() {
            "ALBUM_PAGES_SIZE" | "NATIVE_PAGES_SIZE" | "NATIVE_PAGE_SIZE" => {
                count(c, 2, 2)?;
                self.size = Some(PageSize::parse(&[n(c, 0)?, n(c, 1)?])?);
            }
            "ALBUM_AUTHOR" => {
                count(c, 1, 1)?;
                self.author = Some(text(c, 0)?.to_string());
            }
            "ALBUM_TITLE" => {
                count(c, 1, 1)?;
                self.pdf_title = Some(text(c, 0)?.to_string());
            }
            "ALBUM_PAGES_MARGINS" | "NATIVE_PAGES_MARGINS" | "NATIVE_PAGE_MARGINS" => {
                count(c, 4, 4)?;
                self.margins = Some(Margins::parse(&[n(c, 0)?, n(c, 1)?, n(c, 2)?, n(c, 3)?])?);
            }
            "ALBUM_PAGES_MARGINSE" | "NATIVE_PAGES_MARGINSE" | "NATIVE_PAGE_MARGINSE" => {
                count(c, 4, 4)?;
                self.even_margins = Some(EvenMargins::parse(&[
                    n(c, 0)?,
                    n(c, 1)?,
                    n(c, 2)?,
                    n(c, 3)?,
                ])?);
            }
            "ALBUM_PAGES_SPACING" | "NATIVE_PAGE_SPACING" | "NATIVE_PAGES_SPACING" => {
                count(c, 2, 2)?;
                self.spacing = Some(Spacing::parse(&[n(c, 0)?, n(c, 1)?])?);
            }
            "ALBUM_PAGES_BORDER" | "NATIVE_PAGES_BORDER" | "NATIVE_PAGE_BORDER" => {
                let (parsed_border, col_opt) = parse_page_border_args(c)?;
                self.border = Some(parsed_border);
                if let Some((col, col_name)) = col_opt {
                    self.border_colour = col.named();
                    self.border_colour_name = col_name;
                }
            }
            "ALBUM_PAGES_DECORATIVE_BORDER" | "NATIVE_PAGE_DECORATIVE_BORDER" => {
                count(c, 1, 1)?;
                self.decorative_border_file = Some((c.line, text(c, 0)?.to_string()));
            }
            "COLOR_ALBUM_DECORATIVE_BORDER"
            | "COLOUR_ALBUM_DECORATIVE_BORDER"
            | "NATIVE_DECORATIVE_BORDER_COLOR"
            | "NATIVE_DECORATIVE_BORDER_COLOUR" => {
                count(c, 1, 1)?;
                if c.args[0].quoted {
                    return Err("Decorative border colour requires an unquoted named colour".into());
                }
                self.decorative_border_colour = Some(NamedColour::parse(&c.args[0].value)?);
            }
            "ALBUM_PAGES_CROP_MARKS" | "NATIVE_PAGES_CROP_MARKS" | "NATIVE_PAGE_CROP_MARKS" => {
                let arg_strs: Vec<&str> = c.args.iter().map(|a| a.value.as_str()).collect();
                self.crop_marks = AlbumPagesCropMarks::parse_command_args(&arg_strs)?;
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
                self.border_colour = NamedColour::parse(&c.args[0].value)?;
                self.border_colour_name = c.args[0].value.clone();
            }
            "COLOR_ALBUM_HEADER" | "COLOUR_ALBUM_HEADER" => {
                count(c, 1, 1)?;
                self.header_colour = NamedColour::parse(&c.args[0].value)?;
            }
            "COLOR_ALBUM_TITLE" | "COLOUR_ALBUM_TITLE" => {
                count(c, 1, 1)?;
                self.title_colour = NamedColour::parse(&c.args[0].value)?;
            }
            "COLOR_ALBUM_FOOTER" | "COLOUR_ALBUM_FOOTER" => {
                count(c, 1, 1)?;
                if c.args[0].quoted {
                    return Err("Footer colour requires an unquoted named colour".into());
                }
                self.footer_colour = NamedColour::parse(&c.args[0].value)?;
            }
            "COLOR_ALBUM_MARGIN_TXT" | "COLOUR_ALBUM_MARGIN_TXT" => {
                count(c, 1, 1)?;
                if c.args[0].quoted {
                    return Err("Margin colour must be an unquoted named colour".into());
                }
                self.margin_colour = NamedColour::parse(&c.args[0].value)?;
            }
            "ALBUM_PAGES_MARGIN_TXT_PAD" => {
                count(c, 1, 1)?;
                self.margin_padding = n(c, 0)?;
            }
            "ALBUM_PAGES_MARGIN_TXT" => {
                count(c, 4, 6)?;
                if [0, 3, 4, 5]
                    .iter()
                    .any(|index| c.args.get(*index).is_some_and(|a| a.quoted))
                {
                    return Err(
                        "Margin font, position, alignment and direction must be unquoted".into(),
                    );
                }
                if self.margin_text.len() == 2 {
                    return Err(
                        "ALBUM_PAGES_MARGIN_TXT supports at most two definitions; extra definitions are not silently ignored"
                            .into(),
                    );
                }
                self.margin_text.push((
                    c.line,
                    MeasuredText::new(&c.args[0].value, n(c, 1)?, text(c, 2)?)?,
                    MarginPosition::parse(&c.args[3].value)?,
                    MarginAlignment::parse(c.args.get(4).map_or("CENTRE", |a| a.value.as_str()))?,
                    MarginDirection::parse(c.args.get(5).map_or("UP", |a| a.value.as_str()))?,
                ));
            }
            "ALBUM_PAGES_HEADER_NUMBER" => {
                count(c, 3, 6)?;
                if c.args[0].quoted || c.args[2].quoted {
                    return Err("Header font and position must be unquoted".into());
                }
                self.header_number = Some(parse_page_number_spec(c, &c.args[2].value)?);
            }
            "ALBUM_PAGES_HEADER_PAD" => {
                count(c, 1, 1)?;
                self.header_pad = n(c, 0)?;
            }
            "ALBUM_PAGES_FOOTER_PAD" => {
                count(c, 1, 1)?;
                self.footer_pad = n(c, 0)?;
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
                let parsed = parse_page_number_spec(c, pos_token)?;
                if is_header {
                    self.header_number = Some(parsed);
                } else {
                    self.footer_number = Some(parsed);
                }
            }
            "ALBUM_PAGES_TITLE" => {
                count(c, 3, 4)?;
                self.title = Some((
                    c.args[0].value.clone(),
                    n(c, 1)?,
                    text(c, 2)?.to_string(),
                    if c.args.len() == 4 { n(c, 3)? } else { 0.0 },
                ));
            }
            "ALBUM_PAGES_HEADER" => {
                count(c, 4, 4)?;
                self.header = Some((
                    c.args[0].value.clone(),
                    n(c, 1)?,
                    HeaderPosition::parse(&c.args[2].value)?,
                    text(c, 3)?.to_string(),
                ));
            }
            _ => {}
        }
        Ok(())
    }

    fn build(
        self,
        assets: &Path,
        native_cfg: Option<&crate::config::EffectiveNativePdfConfig>,
    ) -> Result<PreambleResult> {
        let mut settings = PageSettings::new(
            self.size.ok_or("Missing ALBUM_PAGES_SIZE")?,
            self.margins.ok_or("Missing ALBUM_PAGES_MARGINS")?,
            self.spacing.ok_or("Missing ALBUM_PAGES_SPACING")?,
            self.border.unwrap_or_default(),
            AlbumBorderColour::parse(&[&self.border_colour_name])?,
        );
        if let Some(marks) = self.crop_marks {
            settings.set_crop_marks(marks);
        }
        if let Some(author) = self.author {
            settings.set_author(author);
        }
        if let Some(pdf_title) = self.pdf_title {
            settings.set_pdf_title(pdf_title);
        }
        if let Some(even) = self.even_margins {
            settings.set_even_margins(even);
        }
        if let Some((line, filename)) = self.decorative_border_file {
            let resolved = resolve_definition_path(&filename, assets);
            let policy = DecorativeBorderPolicy::default()
                .with_colour(self.decorative_border_colour.unwrap_or(self.border_colour));
            let border = AlbumPagesDecorativeBorder::load(&resolved, policy)
                .map_err(|e| format!("Line {line}: ALBUM_PAGES_DECORATIVE_BORDER: {e}"))?;
            settings.set_decorative_border(border);
        }
        if let Some((font, size, text, gap)) = self.title {
            settings.set_title(AlbumPagesTitle::new(
                &font,
                size,
                &text,
                gap + settings.spacing().vertical_mm(),
                0.0,
                self.title_colour,
            )?);
        }
        if let Some((font, size, position, text)) = self.header {
            settings.set_header(AlbumPagesHeader::new(
                &font,
                size,
                position,
                &text,
                HeaderPadding::parse(&[self.header_pad])?,
                0.0,
                self.header_colour,
            )?);
        }
        if let Some(spec) = self.header_number {
            let hdr = (|| -> Result<AlbumPagesHeaderNumber> {
                let style = AlbumPagesHeader::new(
                    &spec.font,
                    spec.size_pt,
                    spec.position,
                    "1",
                    HeaderPadding::parse(&[self.header_pad])?,
                    0.0,
                    self.header_colour,
                )?;
                AlbumPagesHeaderNumber::new(style, spec.start, &spec.before, &spec.after)
            })()
            .map_err(|error| format!("Line {}: ALBUM_PAGES_HEADER_NUMBER: {error}", spec.line))?;
            settings.set_header_number(hdr);
        }
        if let Some(spec) = self.footer_number {
            let footer = (|| -> Result<AlbumPagesFooterNumber> {
                let style = AlbumPagesFooter::new(
                    &spec.font,
                    spec.size_pt,
                    spec.position,
                    "1",
                    FooterPadding::parse(&[self.footer_pad])?,
                    0.0,
                    self.footer_colour,
                )?;
                AlbumPagesFooterNumber::new(style, spec.start, &spec.before, &spec.after)
            })()
            .map_err(|error| format!("Line {}: ALBUM_PAGES_FOOTER_NUMBER: {error}", spec.line))?;
            settings.set_footer_number(footer);
        }
        for (line, text, position, alignment, direction) in self.margin_text {
            settings
                .add_margin_text(
                    AlbumPagesMarginText::new(
                        text,
                        position,
                        alignment,
                        direction,
                        2.0 + self.margin_padding,
                        self.margin_colour,
                    )
                    .map_err(|e| format!("Line {line}: ALBUM_PAGES_MARGIN_TXT: {e}"))?,
                )
                .map_err(|e| format!("Line {line}: {e}"))?;
        }
        if let Some(ncfg) = native_cfg {
            settings.apply_native_overrides(&ncfg.config.page_settings, ncfg.apply_border_colors);
        }
        Ok(PreambleResult {
            settings,
            border_colour: self.border_colour,
            border_colour_name: self.border_colour_name,
        })
    }
}

pub(super) fn parse_preamble(
    commands: &[Command],
    assets: &Path,
    native_cfg: Option<&crate::config::EffectiveNativePdfConfig>,
) -> Result<PreambleResult> {
    let mut builder = PreambleBuilder::new()?;
    for c in commands
        .iter()
        .take_while(|c| !is_page_start_command(&c.name))
    {
        builder
            .apply_command(c)
            .map_err(|e| format!("{}: {e}", c.location()))?;
    }
    builder.build(assets, native_cfg)
}
