//! AlbumEasy / `.stampalbum` command interpreter.
//!
//! Splits execution cleanly into a preamble phase (`preamble`) that resolves
//! document-level `PageSettings`, followed by a stateful body execution phase
//! (`InterpreterState`) dispatched across page/flow commands (`page_cmds`) and
//! row/stamp/style commands (`stamp_cmds`).

mod page_cmds;
mod preamble;
mod stamp_cmds;

use super::super::{
    Result,
    colour::NamedColour,
    commands::{
        colour::colour_album_border::AlbumBorderColour, page::album_pages_border::PageBorder,
    },
    document::PageSettings,
    renderer::ImportedPdfPage,
    stamp_heading::VerticalAlignment,
    stamp_image::{ImageAspectRatio, ImagePaddingUnit, StampImageOptions},
    stamp_inner_border::{BorderStyleState, InnerBorderStyle},
    stamp_shape::StampShapeSpec,
    stamp_text::{FooterTextAlignment, StampTextPolicy},
};
use super::parser::{Command, count, input_commands, n};
use super::row_layout::{ColumnModeState, Row, active_bounds_for_page, flush_onto_pages};
use std::path::Path;

/// Returns true when `name` (case-insensitive) starts a new page.
pub(super) fn is_page_start_command(name: &str) -> bool {
    matches!(
        name.to_uppercase().as_str(),
        "PAGE_START"
            | "PAGE_START_VAR"
            | "NATIVE_PAGE_START_VAR"
            | "NATIVE_PAGE_BREAK"
            | "NATIVE_PAGE_START"
    )
}

/// Parses `ALBUM_PAGES_BORDER` / `NATIVE_PAGE_BORDER` / `NATIVE_PAGES_BORDER`
/// (3 to 5 arguments, with optional 4th line-width or trailing border colour).
pub(super) fn parse_page_border_args(
    c: &Command,
) -> Result<(PageBorder, Option<(AlbumBorderColour, String)>)> {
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
                (
                    vec![n(c, 0)?, n(c, 1)?, n(c, 2)?],
                    Some((col, c.args[3].value.clone())),
                )
            }
        }
        5 => {
            let col = AlbumBorderColour::parse(&[&c.args[4].value])?;
            (
                vec![n(c, 0)?, n(c, 1)?, n(c, 2)?, n(c, 3)?],
                Some((col, c.args[4].value.clone())),
            )
        }
        _ => unreachable!(),
    };
    Ok((PageBorder::parse(&border_nums)?, col_opt))
}

/// Saved stamp styling state for `ALBUM_STAMP_SETTINGS_SAVE` / `_RESTORE`.
#[derive(Clone, Copy)]
pub(super) struct StampSettingsSnapshot {
    pub(super) adjust: f64,
    pub(super) options: StampImageOptions,
    pub(super) frame: bool,
    pub(super) background: Option<NamedColour>,
    pub(super) stamp_colour: NamedColour,
    pub(super) text_colour: NamedColour,
    pub(super) heading_colour: NamedColour,
    pub(super) inner_dimensions: (f64, f64),
    pub(super) inner_style: BorderStyleState,
    pub(super) inner_colour: NamedColour,
    pub(super) outer_style: BorderStyleState,
    pub(super) heading_padding: f64,
    pub(super) footer_alignment: FooterTextAlignment,
    pub(super) footer_padding_mm: f64,
    pub(super) auto_expand: bool,
    pub(super) stamp_shape: StampShapeSpec,
}

/// Encapsulates all runtime mutable state while interpreting album body commands.
pub(super) struct InterpreterState<'a> {
    pub(super) assets: &'a Path,
    pub(super) stamp_text_policy: Option<&'a StampTextPolicy>,
    pub(super) side_label_cfg: Option<crate::native_pdf::config::StampImageSideLabelConfig>,
    pub(super) settings: PageSettings,
    pub(super) page_settings: PageSettings,
    pub(super) border_colour: NamedColour,
    pub(super) current_border_colour: AlbumBorderColour,
    pub(super) border_colour_overridden_mid_doc: bool,
    pub(super) generation_date: Option<chrono::NaiveDate>,
    pub(super) total: usize,

    pub(super) pages: Vec<ImportedPdfPage>,
    pub(super) row: Option<Row>,
    pub(super) top: f64,
    pub(super) column_mode: Option<ColumnModeState>,

    pub(super) adjust: f64,
    pub(super) auto_expand: bool,
    pub(super) options: StampImageOptions,
    pub(super) frame: bool,
    pub(super) background: Option<NamedColour>,
    pub(super) stamp_colour: NamedColour,
    pub(super) text_colour: NamedColour,
    pub(super) page_text_colour: NamedColour,
    pub(super) heading_colour: NamedColour,
    pub(super) saved_stamp_settings: Option<StampSettingsSnapshot>,
    pub(super) inner_dimensions: (f64, f64),
    pub(super) inner_style: BorderStyleState,
    pub(super) outer_style: BorderStyleState,
    pub(super) inner_colour: NamedColour,
    pub(super) heading_padding: f64,
    pub(super) footer_alignment: FooterTextAlignment,
    pub(super) footer_padding_mm: f64,
    pub(super) vertical: VerticalAlignment,
    pub(super) stamp_shape: StampShapeSpec,
}

impl<'a> InterpreterState<'a> {
    fn new(
        preamble: preamble::PreambleResult,
        assets: &'a Path,
        native_cfg: Option<&'a crate::config::EffectiveNativePdfConfig>,
        total: usize,
    ) -> Result<Self> {
        let stamp_text_policy = native_cfg.and_then(|ncfg| ncfg.config.stamp_text.as_ref());
        let side_label_cfg = native_cfg.and_then(|ncfg| ncfg.config.stamp_image_side_labels);
        let generation_date = preamble.settings.capture_generation_date();
        let stamp_colour = NamedColour::parse("black")?;
        let current_border_colour = AlbumBorderColour::parse(&[&preamble.border_colour_name])?;
        let page_settings = preamble.settings.clone();

        Ok(Self {
            assets,
            stamp_text_policy,
            side_label_cfg,
            settings: preamble.settings,
            page_settings,
            border_colour: preamble.border_colour,
            current_border_colour,
            border_colour_overridden_mid_doc: false,
            generation_date,
            total,

            pages: Vec::new(),
            row: None,
            top: 0.0,
            column_mode: None,

            adjust: 0.0,
            auto_expand: false,
            options: StampImageOptions {
                padding_unit: ImagePaddingUnit::Millimetres,
                padding_horizontal: 0.7,
                padding_vertical: 0.7,
                stretch_small: false,
                aspect_ratio: ImageAspectRatio::Fit,
                grayscale: false,
                visible: true,
                rotation_deg: 0.0,
                rotation_fill_rgb: None,
                shaped_matte_fill_rgb: None,
            },
            frame: true,
            background: None,
            stamp_colour,
            text_colour: stamp_colour,
            page_text_colour: stamp_colour,
            heading_colour: stamp_colour,
            saved_stamp_settings: None,
            inner_dimensions: (0.0, 0.0),
            inner_style: BorderStyleState::new(InnerBorderStyle::Solid),
            outer_style: BorderStyleState::new(InnerBorderStyle::Solid),
            inner_colour: stamp_colour,
            heading_padding: 0.0,
            footer_alignment: FooterTextAlignment::Align,
            footer_padding_mm: 0.0,
            vertical: VerticalAlignment::Top,
            stamp_shape: StampShapeSpec::default(),
        })
    }

    pub(super) fn flush_current_row(&mut self) -> Result<()> {
        let active_bounds = self.column_mode.map(|cm| cm.active_bounds());
        self.flush_row_with_bounds(active_bounds)
    }

    pub(super) fn flush_row_with_bounds(
        &mut self,
        active_bounds: Option<super::super::document::Bounds>,
    ) -> Result<()> {
        flush_onto_pages(
            &mut self.row,
            &mut self.pages,
            &mut self.top,
            &self.page_settings,
            self.total,
            self.generation_date,
            active_bounds,
        )
    }

    /// Resolves and appends a fresh blank page using `self.page_settings`,
    /// returning the new page's `content_bounds.top`.
    pub(super) fn push_blank_page(&mut self) -> Result<f64> {
        let new_page_num = self.pages.len() + 1;
        let layout = self.page_settings.resolve_with_context(
            new_page_num,
            self.total.max(new_page_num),
            self.generation_date,
        )?;
        let content_top = layout.content_bounds.top;
        self.pages.push(ImportedPdfPage {
            settings: self.page_settings.clone(),
            layout,
            images: Vec::new(),
            image_clips: Vec::new(),
            text: Vec::new(),
            frames: Vec::new(),
            backgrounds: Vec::new(),
            shaped_backgrounds: Vec::new(),
            inner_borders: Vec::new(),
            rules: Vec::new(),
            had_native_flow_override: false,
        });
        Ok(content_top)
    }

    pub(super) fn active_content_width(&self) -> Option<f64> {
        self.pages.last().map(|page| {
            let bounds = active_bounds_for_page(page, self.column_mode);
            bounds.right - bounds.left
        })
    }

    pub(super) fn refresh_active_page_border_strokes(&mut self) -> Result<()> {
        if let Some(page) = self.pages.last_mut() {
            let margin_bounds = page.layout.margin_bounds;
            page.layout.border_strokes = self
                .page_settings
                .border()
                .strokes(margin_bounds)?
                .into_iter()
                .map(|stroke| {
                    (
                        stroke.bounds,
                        stroke.width_mm,
                        self.page_settings.border_line_colour(stroke.line).rgb(),
                    )
                })
                .collect();
        }
        Ok(())
    }

    fn execute_command(&mut self, commands: &[Command], command_index: usize) -> Result<()> {
        let c = &commands[command_index];
        match c.name.to_uppercase().as_str() {
            "PAGE_START"
            | "PAGE_START_VAR"
            | "NATIVE_PAGE_START_VAR"
            | "NATIVE_PAGE_BREAK"
            | "NATIVE_PAGE_START" => self.handle_page_start(c),
            "ROW_ALIGN_TOP" | "ROW_ALIGN_MIDDLE" | "ROW_ALIGN_BOTTOM" => self.handle_row_align(c),
            "ALBUM_STAMP_SETTINGS_SAVE" | "NATIVE_STAMP_SETTINGS_SAVE" => {
                self.handle_save_stamp_settings(c)
            }
            "ALBUM_STAMP_SETTINGS_RESTORE" | "NATIVE_STAMP_SETTINGS_RESTORE" => {
                self.handle_restore_stamp_settings(c)
            }
            "COLOR_STAMP_BORDER"
            | "COLOUR_STAMP_BORDER"
            | "COLOR_STAMP_TEXT"
            | "COLOUR_STAMP_TEXT"
            | "COLOR_PAGE_TEXT"
            | "COLOUR_PAGE_TEXT"
            | "COLOR_STAMP_HEADING"
            | "COLOUR_STAMP_HEADING" => self.handle_stamp_colour(c),
            "ALBUM_PAGES_BORDER" | "NATIVE_PAGES_BORDER" | "NATIVE_PAGE_BORDER" => {
                self.handle_page_border(c)
            }
            "COLOR_ALBUM_BORDER"
            | "COLOUR_ALBUM_BORDER"
            | "NATIVE_PAGES_BORDER_COLOUR"
            | "NATIVE_PAGES_BORDER_COLOR"
            | "NATIVE_PAGE_BORDER_COLOUR"
            | "NATIVE_PAGE_BORDER_COLOR"
            | "NATIVE_BORDER_COLOUR"
            | "NATIVE_BORDER_COLOR" => self.handle_album_border_colour(c),
            "ALBUM_PAGES_SIZE" | "NATIVE_PAGES_SIZE" | "NATIVE_PAGE_SIZE" => {
                self.handle_page_size(c)
            }
            "ALBUM_PAGES_CROP_MARKS" | "NATIVE_PAGES_CROP_MARKS" | "NATIVE_PAGE_CROP_MARKS" => {
                self.handle_page_crop_marks(c)
            }
            "COLOR_STAMP_BACKGROUND" | "COLOUR_STAMP_BACKGROUND" | "NATIVE_STAMP_BACKGROUND" => {
                self.handle_stamp_background(c)
            }
            "STAMP_BOXES_SIZE_ADJUST" => self.handle_stamp_boxes_size_adjust(c),
            "NATIVE_STAMP_BOX_SIZE_ADJUST_DELTA" => self.handle_stamp_box_size_adjust_delta(c),
            "NATIVE_STAMP_AUTO_EXPAND" => self.handle_stamp_auto_expand(c),
            "STAMP_BORDER_STYLE"
            | "NATIVE_STAMP_BORDER_STYLE"
            | "STAMP_INNER_BORDER_STYLE"
            | "NATIVE_STAMP_INNER_BORDER_STYLE" => self.handle_stamp_border_style(c),
            "STAMP_INNER_BORDER" => self.handle_stamp_inner_border(c),
            "COLOR_STAMP_INNER_BORDER" | "COLOUR_STAMP_INNER_BORDER" => {
                self.handle_stamp_inner_border_colour(c)
            }
            "ALBUM_STAMP_IMG_SETTING"
            | "ALBUM_STAMP_IMG_NEW_SETTING"
            | "ALBUM_STAMP_IMG_NEW_SETTING_PCNT" => self.handle_stamp_img_setting(c),
            "ALBUM_STAMP_IMG_ASPECT_RATIO" => self.handle_stamp_img_aspect_ratio(c),
            "ALBUM_STAMP_IMG_GREYSCALE_ON" | "ALBUM_STAMP_IMG_GRAYSCALE_ON" => {
                count(c, 0, 0)?;
                self.options.grayscale = true;
                Ok(())
            }
            "ALBUM_STAMP_IMG_GREYSCALE_OFF" | "ALBUM_STAMP_IMG_GRAYSCALE_OFF" => {
                count(c, 0, 0)?;
                self.options.grayscale = false;
                Ok(())
            }
            "ALBUM_STAMP_IMG_HIDE" => {
                count(c, 0, 0)?;
                self.options.visible = false;
                Ok(())
            }
            "ALBUM_STAMP_IMG_SHOW" => {
                count(c, 0, 0)?;
                self.options.visible = true;
                Ok(())
            }
            "ROW_START_ES" | "ROW_START_FS" | "ROW_START_JS" => self.handle_row_start(c),
            "STAMP_ADD_BLANK" | "STAMP_ADD_BLANK_IMG" => self.handle_stamp_add_blank(c),
            "STAMP_ADD" => self.handle_stamp_add(c),
            "STAMP_ADD_IMG" => self.handle_stamp_add_img(c),
            "STAMP_ADD_DIAMOND"
            | "STAMP_ADD_OVAL"
            | "STAMP_ADD_ROUND"
            | "STAMP_ADD_PENTAGON"
            | "STAMP_ADD_HEXAGON"
            | "STAMP_ADD_OCTAGON"
            | "STAMP_ADD_TRIANGLE"
            | "STAMP_ADD_TRIANGLE_INV"
            | "STAMP_ADD_RT_TRIANGLE" => self.handle_stamp_add_shaped(c),
            "NATIVE_STAMP_SHAPE" => self.handle_native_stamp_shape(c),
            "STAMP_HEADING_PADDING" | "NATIVE_STAMP_HEADING_PADDING" => {
                self.handle_stamp_heading_padding(c)
            }
            "STAMP_FOOTER_TXT_ALIGN" | "NATIVE_STAMP_FOOTER_TEXT_ALIGN" => {
                self.handle_stamp_footer_txt_align(c)
            }
            "STAMP_FOOTER_TXT_PAD" | "NATIVE_STAMP_FOOTER_TEXT_PAD" => {
                self.handle_stamp_footer_txt_pad(c)
            }
            "NATIVE_STAMP_IMAGE_POLICY" => self.handle_native_stamp_image_policy(c),
            "NATIVE_STAMP_IMAGE_ROTATE" => self.handle_native_stamp_image_rotate(c),
            "NATIVE_STAMP_IMAGE_LABEL" => self.handle_native_stamp_image_label(c),
            "NATIVE_STAMP_IMAGE_SIDE_LABEL" => self.handle_native_stamp_image_side_label(c),
            "TEXT_LINE_LEADING" => self.handle_text_line_leading(c),
            "STAMP_HEADING" | "STAMP_HEADING_VA" => {
                self.handle_stamp_heading(commands, command_index)
            }
            "PAGE_COLUMN_START" | "NATIVE_PAGE_COLUMN_START" => self.handle_column_start(c),
            "PAGE_COLUMN_NEXT" | "NATIVE_PAGE_COLUMN_NEXT" => self.handle_column_next(c),
            "PAGE_COLUMN_STOP" | "NATIVE_PAGE_COLUMN_STOP" => self.handle_column_stop(c),
            "PAGE_RULE_H" => self.handle_page_rule_h(c),
            "NATIVE_TEXT_BLOCK_START" => self.handle_native_text_block(c),
            "PAGE_TEXT_PARAGRAPH_START" => self.handle_paragraph_start(c),
            "PAGE_VSPACE" | "PAGE_TEXT" | "PAGE_TEXT_CENTRE" | "PAGE_TEXT_RIGHT" => {
                self.handle_vspace_or_page_text(c)
            }
            _ if is_preamble_only_command(&c.name) => {
                if !self.pages.is_empty() {
                    return Err("Changing page settings after PAGE_START is not implemented".into());
                }
                Ok(())
            }
            _ => Err(format!("Unsupported AlbumEasy command {}", c.name)),
        }
    }

    fn finalize(mut self) -> Result<(PageSettings, Vec<ImportedPdfPage>)> {
        if self.pages.is_empty() {
            return Err("No pages".into());
        }
        self.flush_current_row()?;
        let final_total = self.pages.len();
        if final_total > self.total {
            for (index, page) in self.pages.iter_mut().enumerate() {
                let refreshed = page.settings.resolve_with_context(
                    index + 1,
                    final_total,
                    self.generation_date,
                )?;
                page.layout.header_number = refreshed.header_number;
                page.layout.footer_number = refreshed.footer_number;
            }
        }
        Ok((self.settings, self.pages))
    }
}

fn is_preamble_only_command(name: &str) -> bool {
    name.starts_with("ALBUM_PAGES_")
        || (name.starts_with("COLOR_ALBUM_")
            && !matches!(name.to_uppercase().as_str(), "COLOR_ALBUM_BORDER"))
        || matches!(
            name.to_uppercase().as_str(),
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
        )
}

pub(in super::super) fn build_pages_with_config(
    source: &str,
    assets: &Path,
    native_cfg: Option<&crate::config::EffectiveNativePdfConfig>,
) -> Result<(PageSettings, Vec<ImportedPdfPage>)> {
    let commands = input_commands(source)?;
    let preamble = preamble::parse_preamble(&commands, assets, native_cfg)?;
    let total = commands
        .iter()
        .filter(|c| is_page_start_command(&c.name))
        .count();
    if total == 0 {
        return Err("AlbumEasy input requires PAGE_START or PAGE_START_VAR".into());
    }

    let mut state = InterpreterState::new(preamble, assets, native_cfg, total)?;
    for command_index in 0..commands.len() {
        let c = &commands[command_index];
        state
            .execute_command(&commands, command_index)
            .map_err(|e| format!("{} ({}): {e}", c.location(), c.name))?;
    }
    state.finalize()
}
