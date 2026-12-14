//! Stateful `.stampalbum` v1 document parser (`NativeAlbumBuilder`).

use super::NativeAlbum;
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
            album_pages_footer_number::AlbumPagesFooterNumber,
            album_pages_header::AlbumPagesHeader,
            album_pages_header_number::AlbumPagesHeaderNumber,
            album_pages_margin_txt::AlbumPagesMarginText,
            album_pages_margins::Margins,
            album_pages_marginse::EvenMargins,
            album_pages_size::PageSize,
            album_pages_spacing::Spacing,
            album_pages_title::AlbumPagesTitle,
        },
    },
    document::PageSettings,
    lexer::{Argument, parse_command, strip_comment},
    pagination::{NativePageBreak, StampRowSection},
    stamp_box::StampBoxGeometry,
    stamp_heading::{NativeHeadingItem, VerticalAlignment},
    stamp_image::{
        NativePageBackgroundImage, StampFrameStyle, StampImageLabels, StampImageOptions,
        StampImageRowItem, StampTextSettings,
    },
    stamp_rows::RowAlignment,
    stamp_text::{FooterTextAlignment, StampTextItem, StampTextPolicy},
};
use std::path::{Path, PathBuf};

pub(super) type SavedStampSettings = (
    StampImageOptions,
    Option<StampFrameStyle>,
    Option<f64>,
    Option<FooterTextAlignment>,
    Option<f64>,
);

pub(super) struct NativeImageSpec {
    pub image_path: PathBuf,
    pub geometry: StampBoxGeometry,
    pub image_scale_pt_per_pixel: f64,
    pub options: StampImageOptions,
    pub caption: Option<StampTextSettings>,
    pub frame_style: Option<StampFrameStyle>,
    pub labels: Option<StampImageLabels>,
}

pub(super) struct NativeAlbumBuilder<'a> {
    pub(super) asset_root: &'a Path,
    pub(super) header_seen: bool,
    pub(super) author: Option<String>,
    pub(super) pdf_title: Option<String>,
    pub(super) page_size: Option<PageSize>,
    pub(super) margins: Option<Margins>,
    pub(super) even_margins: Option<EvenMargins>,
    pub(super) spacing: Option<Spacing>,
    pub(super) border: Option<PageBorder>,
    pub(super) border_colour: Option<AlbumBorderColour>,
    pub(super) crop_marks: Option<Option<AlbumPagesCropMarks>>,
    pub(super) decorative_border_file: Option<String>,
    pub(super) decorative_border_colour: Option<NamedColour>,
    pub(super) page_title: Option<AlbumPagesTitle>,
    pub(super) page_header: Option<AlbumPagesHeader>,
    pub(super) header_number: Option<AlbumPagesHeaderNumber>,
    pub(super) footer_number: Option<AlbumPagesFooterNumber>,
    pub(super) margin_text: Vec<AlbumPagesMarginText>,
    pub(super) alignment: Option<RowAlignment>,
    pub(super) stamp_frame: Option<(f64, NamedColour)>,
    pub(super) frame_addition_mm: f64,
    pub(super) text_policy: Option<StampTextPolicy>,
    pub(super) image_options: StampImageOptions,
    pub(super) frame_style: Option<StampFrameStyle>,
    pub(super) saved_stamp_settings: Option<SavedStampSettings>,
    pub(super) page_background: Option<NativePageBackgroundImage>,
    pub(super) image_specs: Vec<NativeImageSpec>,
    pub(super) section_start: usize,
    pub(super) section_counts: Vec<usize>,
    pub(super) page_breaks: Vec<NativePageBreak>,
    pub(super) numbering_section_starts: Vec<usize>,
    pub(super) headings: Vec<NativeHeadingItem>,
    pub(super) vertical: VerticalAlignment,
    pub(super) heading_padding: Option<f64>,
    pub(super) footer_text_alignment: Option<FooterTextAlignment>,
    pub(super) footer_text_padding: Option<f64>,
    pub(super) previous_command: String,
}

impl<'a> NativeAlbumBuilder<'a> {
    pub(super) fn new(asset_root: &'a Path) -> Self {
        Self {
            asset_root,
            header_seen: false,
            author: None,
            pdf_title: None,
            page_size: None,
            margins: None,
            even_margins: None,
            spacing: None,
            border: None,
            border_colour: None,
            crop_marks: None,
            decorative_border_file: None,
            decorative_border_colour: None,
            page_title: None,
            page_header: None,
            header_number: None,
            footer_number: None,
            margin_text: Vec::new(),
            alignment: None,
            stamp_frame: None,
            frame_addition_mm: 0.0,
            text_policy: None,
            image_options: StampImageOptions::default(),
            frame_style: None,
            saved_stamp_settings: None,
            page_background: None,
            image_specs: Vec::new(),
            section_start: 0,
            section_counts: Vec::new(),
            page_breaks: Vec::new(),
            numbering_section_starts: Vec::new(),
            headings: Vec::new(),
            vertical: VerticalAlignment::Top,
            heading_padding: None,
            footer_text_alignment: None,
            footer_text_padding: None,
            previous_command: String::new(),
        }
    }

    pub(super) fn ensure_frame_style(&mut self) -> &mut StampFrameStyle {
        self.frame_style.get_or_insert(StampFrameStyle {
            outline: true,
            background: None,
            inner_border: None,
            outer_style: None,
            inner_style: None,
        })
    }

    pub(super) fn parse_source(&mut self, source: &str) -> Result<()> {
        for (index, line) in source.lines().enumerate() {
            let line_number = index + 1;
            let line = strip_comment(line).trim();
            if line.is_empty() {
                continue;
            }
            if !self.header_seen {
                if !line.eq_ignore_ascii_case("STAMPALBUM 1") {
                    return Err(format!(
                        "Line {line_number}: expected the version header `STAMPALBUM 1`"
                    ));
                }
                self.header_seen = true;
                continue;
            }

            let (name, args) =
                parse_command(line).map_err(|error| format!("Line {line_number}: {error}"))?;
            let fail = |message: String| format!("Line {line_number}: {message}");
            self.dispatch(&name, &args, &fail)?;
            self.previous_command = name;
        }
        Ok(())
    }

    fn dispatch(
        &mut self,
        name: &str,
        args: &[Argument],
        fail: &impl Fn(String) -> String,
    ) -> Result<()> {
        if self.try_handle_page_command(name, args, fail)? {
            return Ok(());
        }
        if self.try_handle_stamp_command(name, args, fail)? {
            return Ok(());
        }
        Err(fail(format!("Unsupported native command {name}")))
    }

    pub(super) fn finish(mut self) -> Result<NativeAlbum> {
        if !self.header_seen {
            return Err("Missing version header `STAMPALBUM 1`".into());
        }
        let page_size = self
            .page_size
            .ok_or("Missing required ALBUM_PAGES_SIZE command")?;
        let margins = self
            .margins
            .ok_or("Missing required ALBUM_PAGES_MARGINS command")?;
        let spacing = self
            .spacing
            .ok_or("Missing required ALBUM_PAGES_SPACING command")?;
        let border = self.border.unwrap_or_default();
        let border_colour = self
            .border_colour
            .ok_or("Missing required COLOUR_ALBUM_BORDER command")?;
        let alignment = self
            .alignment
            .ok_or("Missing required NATIVE_ROW_ALIGNMENT command")?;
        let (frame_width_mm, frame_colour) = self
            .stamp_frame
            .ok_or("Missing required NATIVE_STAMP_FRAME command")?;
        let stamp_text_policy = self
            .text_policy
            .ok_or("Missing required NATIVE_STAMP_TEXT_POLICY command")?;
        if self.image_specs.is_empty() && self.page_breaks.is_empty() {
            return Err("At least one STAMP_IMAGE command is required".into());
        }
        if self
            .numbering_section_starts
            .last()
            .is_some_and(|start| *start >= self.image_specs.len())
        {
            return Err("NATIVE_PAGE_NUMBER_SECTION must be followed by a STAMP_IMAGE".into());
        }
        let remaining_items = self.image_specs.len().saturating_sub(self.section_start);
        if remaining_items == 0
            && self.page_breaks.last().map(|entry| entry.item_index) != Some(self.image_specs.len())
        {
            return Err("NATIVE_ROW_BREAK must not follow the final STAMP_IMAGE".into());
        }
        if remaining_items > 0 {
            self.section_counts.push(remaining_items);
        }

        let mut page_settings =
            PageSettings::new(page_size, margins, spacing, border, border_colour);
        page_settings.set_row_alignment(alignment);
        if let Some(marks) = self.crop_marks.flatten() {
            page_settings.set_crop_marks(marks);
        }
        if let Some(filename) = self.decorative_border_file {
            let resolved = resolve_definition_path(&filename, self.asset_root);
            let policy = DecorativeBorderPolicy::default().with_colour(
                self.decorative_border_colour
                    .unwrap_or_else(|| border_colour.named()),
            );
            let border = AlbumPagesDecorativeBorder::load(&resolved, policy)?;
            page_settings.set_decorative_border(border);
        }
        if let Some(author) = self.author {
            page_settings.set_author(author);
        }
        if let Some(title) = self.pdf_title {
            page_settings.set_pdf_title(title);
        }
        if let Some(even) = self.even_margins {
            page_settings.set_even_margins(even);
        }
        if let Some(title) = self.page_title {
            page_settings.set_title(title);
        }
        if let Some(header) = self.page_header {
            page_settings.set_header(header);
        }
        if let Some(number) = self.header_number {
            page_settings.set_header_number(number);
        }
        if let Some(number) = self.footer_number {
            page_settings.set_footer_number(number);
        }
        for text in self.margin_text {
            page_settings.add_margin_text(text)?;
        }
        let sections = self
            .section_counts
            .into_iter()
            .map(|item_count| StampRowSection {
                item_count,
                alignment,
            })
            .collect();
        let items = self
            .image_specs
            .into_iter()
            .map(|spec| {
                let options = spec.options.with_default_rotation_fill(
                    spec.frame_style.and_then(|style| style.background),
                );
                StampImageRowItem {
                    stamp: StampTextItem {
                        geometry: spec.geometry,
                        heading: None,
                        caption: spec.caption,
                    },
                    image_path: spec.image_path,
                    image_scale_pt_per_pixel: spec.image_scale_pt_per_pixel,
                    options,
                    frame_style: spec.frame_style,
                    labels: spec.labels,
                }
            })
            .collect();

        Ok(NativeAlbum {
            page_settings,
            stamp_text_policy,
            frame_width_mm,
            frame_colour,
            page_background: self.page_background,
            items,
            sections,
            page_breaks: self.page_breaks,
            numbering_section_starts: self.numbering_section_starts,
            headings: self.headings,
        })
    }
}
