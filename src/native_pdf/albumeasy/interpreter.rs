#[allow(unused_imports)]
use super::super::{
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
use super::parser::{count, flag, input_commands, n, text};
use super::row_layout::{
    ColumnModeState, Item, Row, RowMode, active_bounds_for_page, flush_onto_pages,
    parse_column_start_bounds, positioned, stamp_image_overload,
};
use std::path::Path;

fn measure_paragraph_text(font: &str, size_pt: f64, text: &str) -> Result<MeasuredText> {
    match MeasuredText::new(font, size_pt, text) {
        Ok(m) => Ok(m),
        Err(_) => {
            let cleaned = super::super::text_block::sanitize_for_winansi_text(text);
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
    layout: super::super::text_block::TextBlockLayout,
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

pub(super) fn build_pages_with_config(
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
    let mut crop_marks: Option<
        super::super::commands::page::album_pages_crop_marks::AlbumPagesCropMarks,
    > = None;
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
                        if let Some(last) = c.args.last() {
                            border_colour_name = last.value.clone();
                        }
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
                    use super::super::commands::page::album_pages_crop_marks::AlbumPagesCropMarks;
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
                    use super::super::commands::page::album_pages_crop_marks::AlbumPagesCropMarks;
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
                        super::super::stamp_style::normalize_rotation_deg(deg).unwrap_or(0.0);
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
                    let gap = super::super::units::points_to_mm(measured.size_pt) + heading_padding;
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
                    let style = super::super::text_block::parse_header_options(
                        &c.args[0].value,
                        page_text_colour,
                    )?;
                    let layout = super::super::text_block::layout_text_block(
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
                        "CENTRE" | "CENTER" => super::super::text_block::TextBlockAlign::Center,
                        "RIGHT" => super::super::text_block::TextBlockAlign::Right,
                        "JUSTIFIED" | "JUSTIFY" => {
                            super::super::text_block::TextBlockAlign::Justified
                        }
                        _ => super::super::text_block::TextBlockAlign::Left,
                    };
                    let (align, left_pad, vspace, right_pad) = if header_len == 2 {
                        (
                            super::super::text_block::TextBlockAlign::Left,
                            0.0,
                            2.0,
                            0.0,
                        )
                    } else if n(c, 2).is_ok() {
                        // Official AlbumEasy order: (font size vspace [align [left_pad [right_pad]]])
                        let vs = n(c, 2)?;
                        let al = if header_len > 3 {
                            parse_para_align(&c.args[3].value)
                        } else {
                            super::super::text_block::TextBlockAlign::Left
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
                        let layout = super::super::text_block::layout_legacy_paragraph(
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
