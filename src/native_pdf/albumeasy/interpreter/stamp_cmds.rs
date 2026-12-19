//! Row, stamp, image policy, label, heading, and stamp-style command handlers
//! for `InterpreterState`.

use super::{InterpreterState, StampSettingsSnapshot};
use crate::native_pdf::{
    Result,
    albumeasy::{
        parser::{Command, count, flag, n, text},
        row_layout::{Item, Row, RowMode, stamp_image_overload},
    },
    colour::NamedColour,
    lexer::{restore_stamp_settings, save_stamp_settings},
    stamp_heading::{self, HeadingMode, StampHeading, VerticalAlignment},
    stamp_image::{
        ImageAspectRatio, ImagePaddingUnit, StampImageLabels, StampImageOptions,
        StampSideLabelSettings, StampTextSettings,
    },
    stamp_inner_border::{InnerBorderStyle, StampInnerBorder},
    stamp_shape::{StampShape, StampShapeSpec},
    stamp_style::normalize_rotation_deg,
    stamp_text::FooterTextAlignment,
    text::MeasuredText,
    text_block::sanitize_for_winansi_text,
    units::points_to_mm,
};

struct StampCaptions {
    captions: Vec<Option<MeasuredText>>,
    raw_captions: Vec<Option<MeasuredText>>,
    policy_wrap_width_mm: Option<f64>,
}

fn measure_paragraph_text(font: &str, size_pt: f64, text: &str) -> Result<MeasuredText> {
    match MeasuredText::new(font, size_pt, text) {
        Ok(m) => Ok(m),
        Err(_) => {
            let cleaned = sanitize_for_winansi_text(text);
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

impl InterpreterState<'_> {
    pub(super) fn handle_row_align(&mut self, c: &Command) -> Result<()> {
        count(c, 0, 0)?;
        let new_vertical = VerticalAlignment::parse(c.name.trim_start_matches("ROW_ALIGN_"))?;
        let should_flush = match self.row.as_mut() {
            Some(active_row) if active_row.items.is_empty() => {
                // ROW_ALIGN_* immediately following ROW_START_* applies to the open row.
                active_row.vertical = new_vertical;
                false
            }
            Some(_) => !self.pages.is_empty(),
            None => false,
        };
        if should_flush {
            self.flush_current_row()?;
        }
        self.vertical = new_vertical;
        Ok(())
    }

    pub(super) fn handle_save_stamp_settings(&mut self, c: &Command) -> Result<()> {
        count(c, 0, 0)?;
        let snapshot = StampSettingsSnapshot {
            adjust: self.adjust,
            options: self.options,
            frame: self.frame,
            background: self.background,
            stamp_colour: self.stamp_colour,
            text_colour: self.text_colour,
            heading_colour: self.heading_colour,
            inner_dimensions: self.inner_dimensions,
            inner_style: self.inner_style,
            inner_colour: self.inner_colour,
            outer_style: self.outer_style,
            heading_padding: self.heading_padding,
            footer_alignment: self.footer_alignment,
            footer_padding_mm: self.footer_padding_mm,
            auto_expand: self.auto_expand,
            stamp_shape: self.stamp_shape,
        };
        save_stamp_settings(&mut self.saved_stamp_settings, snapshot, &c.name)
    }

    pub(super) fn handle_restore_stamp_settings(&mut self, c: &Command) -> Result<()> {
        count(c, 0, 0)?;
        let snapshot = restore_stamp_settings(&mut self.saved_stamp_settings, &c.name)?;
        self.adjust = snapshot.adjust;
        self.options = snapshot.options;
        self.frame = snapshot.frame;
        self.background = snapshot.background;
        self.stamp_colour = snapshot.stamp_colour;
        self.text_colour = snapshot.text_colour;
        self.heading_colour = snapshot.heading_colour;
        self.inner_dimensions = snapshot.inner_dimensions;
        self.inner_style = snapshot.inner_style;
        self.inner_colour = snapshot.inner_colour;
        self.outer_style = snapshot.outer_style;
        self.heading_padding = snapshot.heading_padding;
        self.footer_alignment = snapshot.footer_alignment;
        self.footer_padding_mm = snapshot.footer_padding_mm;
        self.auto_expand = snapshot.auto_expand;
        self.stamp_shape = snapshot.stamp_shape;
        Ok(())
    }

    pub(super) fn handle_stamp_colour(&mut self, c: &Command) -> Result<()> {
        count(c, 1, 1)?;
        let colour = NamedColour::parse(&c.args[0].value)?;
        match c.name.to_uppercase().as_str() {
            "COLOR_STAMP_BORDER" | "COLOUR_STAMP_BORDER" => self.stamp_colour = colour,
            "COLOR_STAMP_TEXT" | "COLOUR_STAMP_TEXT" => self.text_colour = colour,
            "COLOR_PAGE_TEXT" | "COLOUR_PAGE_TEXT" => self.page_text_colour = colour,
            _ => self.heading_colour = colour,
        }
        Ok(())
    }

    pub(super) fn handle_stamp_background(&mut self, c: &Command) -> Result<()> {
        count(c, 1, 1)?;
        if c.args[0].quoted {
            return Err("Stamp background requires an unquoted named colour".into());
        }
        self.background = Some(NamedColour::parse(&c.args[0].value)?);
        Ok(())
    }

    pub(super) fn handle_stamp_boxes_size_adjust(&mut self, c: &Command) -> Result<()> {
        count(c, 1, 1)?;
        self.adjust = n(c, 0)?;
        Ok(())
    }

    pub(super) fn handle_stamp_box_size_adjust_delta(&mut self, c: &Command) -> Result<()> {
        count(c, 1, 1)?;
        self.adjust += n(c, 0)?;
        Ok(())
    }

    pub(super) fn handle_stamp_auto_expand(&mut self, c: &Command) -> Result<()> {
        count(c, 1, 1)?;
        if c.args[0].quoted {
            return Err("NATIVE_STAMP_AUTO_EXPAND requires an unquoted ON or OFF".into());
        }
        self.auto_expand = match c.args[0].value.to_ascii_uppercase().as_str() {
            "ON" | "TRUE" | "YES" | "1" => true,
            "OFF" | "FALSE" | "NO" | "0" => false,
            _ => return Err("NATIVE_STAMP_AUTO_EXPAND argument must be ON or OFF".into()),
        };
        Ok(())
    }

    pub(super) fn handle_stamp_border_style(&mut self, c: &Command) -> Result<()> {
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
            self.outer_style.apply(&values)?;
            self.frame = !matches!(self.outer_style.style, InnerBorderStyle::Blank);
        } else {
            self.inner_style.apply(&values)?;
        }
        Ok(())
    }

    pub(super) fn handle_stamp_inner_border(&mut self, c: &Command) -> Result<()> {
        count(c, 2, 2)?;
        let dimensions = (n(c, 0)?, n(c, 1)?);
        StampInnerBorder::new(
            dimensions.0,
            dimensions.1,
            self.inner_style.style,
            self.inner_colour,
        )?;
        self.inner_dimensions = dimensions;
        Ok(())
    }

    pub(super) fn handle_stamp_inner_border_colour(&mut self, c: &Command) -> Result<()> {
        count(c, 1, 1)?;
        if c.args[0].quoted {
            return Err("Inner colour must be unquoted".into());
        }
        self.inner_colour = NamedColour::parse(&c.args[0].value)?;
        Ok(())
    }

    pub(super) fn handle_stamp_img_setting(&mut self, c: &Command) -> Result<()> {
        count(c, 1, 3)?;
        self.options.padding_unit = if c.name.ends_with("PCNT") {
            ImagePaddingUnit::Percent
        } else {
            ImagePaddingUnit::Millimetres
        };
        self.options.padding_horizontal = n(c, 0)?;
        self.options.padding_vertical = if c.args.len() > 1 {
            n(c, 1)?
        } else {
            self.options.padding_horizontal
        };
        self.options.stretch_small = if c.args.len() > 2 { flag(c, 2)? } else { false };
        if self.options.padding_horizontal < 0.0 || self.options.padding_vertical < 0.0 {
            return Err("Image padding must be nonnegative".into());
        }
        Ok(())
    }

    pub(super) fn handle_stamp_img_aspect_ratio(&mut self, c: &Command) -> Result<()> {
        count(c, 1, 1)?;
        self.options.aspect_ratio = if flag(c, 0)? {
            ImageAspectRatio::Preserve
        } else {
            ImageAspectRatio::Fit
        };
        Ok(())
    }

    pub(super) fn handle_row_start(&mut self, c: &Command) -> Result<()> {
        let upper = c.name.to_ascii_uppercase();
        count(
            c,
            if upper.ends_with("FS") { 4 } else { 3 },
            if upper.ends_with("FS") { 4 } else { 3 },
        )?;
        if self.pages.is_empty() {
            return Err("Row requires PAGE_START".into());
        }
        self.flush_current_row()?;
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
        self.row = Some(Row {
            font,
            size,
            border,
            mode,
            alignment: self.page_settings.row_alignment(),
            items: Vec::new(),
            vertical: self.vertical,
        });
        Ok(())
    }

    pub(super) fn handle_stamp_add_blank(&mut self, c: &Command) -> Result<()> {
        count(c, 2, 7)?;
        let width = n(c, 0)? + self.adjust;
        let height = n(c, 1)? + self.adjust;
        let row = self
            .row
            .as_mut()
            .ok_or_else(|| format!("{} requires ROW_START", c.name))?;
        if width <= 0.0 || height <= 0.0 {
            return Err("Adjusted stamp dimensions must be positive".into());
        }
        row.items.push(Item {
            width,
            height,
            image: None,
            options: self.options,
            captions: vec![None, None, None],
            raw_captions: Vec::new(),
            policy_wrap_width_mm: None,
            footer_alignment: self.footer_alignment,
            footer_padding_mm: self.footer_padding_mm,
            heading: None,
            raw_heading: None,
            frame: false,
            outer_style: self.outer_style,
            background: None,
            border_colour: self.stamp_colour,
            text_colour: self.text_colour,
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
            shape: StampShapeSpec::default(),
        });
        Ok(())
    }

    pub(super) fn handle_native_stamp_shape(&mut self, c: &Command) -> Result<()> {
        count(c, 1, 2)?;
        if c.args[0].quoted {
            return Err("NATIVE_STAMP_SHAPE shape name must be unquoted".into());
        }
        let shape = StampShape::parse(&c.args[0].value)?;
        let apex_mm = if c.args.len() == 2 {
            let v = n(c, 1)?;
            if v < 0.0 {
                return Err("NATIVE_STAMP_SHAPE apex width must be >= 0".into());
            }
            v
        } else {
            0.0
        };
        self.stamp_shape = StampShapeSpec::with_apex(shape, apex_mm);
        Ok(())
    }

    pub(super) fn handle_stamp_add(&mut self, c: &Command) -> Result<()> {
        count(c, 6, 8)?;
        let (row_font, row_size) = {
            let row = self.row.as_ref().ok_or("STAMP_ADD requires ROW_START")?;
            (row.font.clone(), row.size)
        };
        let legacy_three_inside = c.args.len() == 8;
        let no_frame = if c.args.len() == 7 {
            if c.args[6].quoted || c.args[6].value != "NO_FRAME" {
                return Err("Optional STAMP_ADD suffix must be unquoted NO_FRAME".into());
            }
            true
        } else {
            false
        };
        let width = n(c, 0)? + self.adjust;
        let height = n(c, 1)? + self.adjust;
        if width <= 0.0 || height <= 0.0 {
            return Err("Adjusted stamp dimensions must be positive".into());
        }
        let inside_raw = if legacy_three_inside {
            let parts: Vec<&str> = [text(c, 2)?, text(c, 3)?, text(c, 4)?]
                .into_iter()
                .filter(|s| !s.trim().is_empty())
                .collect();
            parts.join("\n")
        } else {
            text(c, 2)?.to_string()
        };
        // Detect legacy US1847 6-arg form: STAMP_ADD (w h "text" "HN" "12" "black")
        let legacy_us1847 = c.args.len() == 6
            && is_builtin_font_token(&c.args[3].value)
            && c.args[4].value.parse::<f64>().is_ok_and(|v| v > 0.0)
            && NamedColour::parse(&c.args[5].value).is_ok();
        let (inside_text, inside_text_colour, captions, raw_captions, policy_wrap_width_mm) =
            if legacy_us1847 {
                let box_font = &c.args[3].value;
                let box_size = c.args[4]
                    .value
                    .parse::<f64>()
                    .map_err(|_| "Invalid font size in STAMP_ADD".to_string())?;
                let box_colour = NamedColour::parse(&c.args[5].value)?;
                let measured = if inside_raw.trim().is_empty() {
                    None
                } else {
                    let m = measure_paragraph_text(box_font, box_size, &inside_raw)?;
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
                    let m = measure_paragraph_text(&row_font, row_size, &inside_raw)?;
                    let wrap_w = (width - 2.0).max(2.0);
                    Some(m.wrapped_to_width(wrap_w).unwrap_or(m))
                };
                let caption_start = if legacy_three_inside { 5 } else { 3 };
                let built =
                    self.build_stamp_captions_from(c, caption_start, width, &row_font, row_size)?;
                (
                    measured_inside,
                    None,
                    built.captions,
                    built.raw_captions,
                    built.policy_wrap_width_mm,
                )
            };
        let inner_border = self.build_inner_border(no_frame)?;
        let item = Item {
            width,
            height,
            image: None,
            options: self.options,
            captions,
            raw_captions,
            policy_wrap_width_mm,
            footer_alignment: self.footer_alignment,
            footer_padding_mm: self.footer_padding_mm,
            heading: None,
            raw_heading: None,
            frame: self.frame && !no_frame,
            outer_style: self.outer_style,
            background: if no_frame { None } else { self.background },
            border_colour: self.stamp_colour,
            text_colour: self.text_colour,
            inner_border,
            inside_text,
            inside_text_colour,
            center_inside_text_vertically: true,
            image_horizontal_offset_mm: 0.0,
            image_vertical_offset_mm: 0.0,
            text_horizontal_offset_mm: 0.0,
            text_vertical_offset_mm: 0.0,
            labels: None,
            auto_expand: self.auto_expand,
            shape: self.stamp_shape,
        };
        self.row
            .as_mut()
            .ok_or("STAMP_ADD requires ROW_START")?
            .items
            .push(item);
        Ok(())
    }

    pub(super) fn handle_stamp_add_shaped(&mut self, c: &Command) -> Result<()> {
        let (row_font, row_size) = {
            let row = self
                .row
                .as_ref()
                .ok_or_else(|| format!("{} requires ROW_START", c.name))?;
            (row.font.clone(), row.size)
        };
        let upper = c.name.to_ascii_uppercase();
        let (width, height, shape_spec, inside_idx, caption_start) = match upper.as_str() {
            "STAMP_ADD_DIAMOND" => {
                count(c, 6, 7)?;
                (
                    n(c, 0)? + self.adjust,
                    n(c, 1)? + self.adjust,
                    StampShapeSpec::new(StampShape::Diamond),
                    2usize,
                    3usize,
                )
            }
            "STAMP_ADD_OVAL" => {
                count(c, 6, 7)?;
                (
                    n(c, 0)? + self.adjust,
                    n(c, 1)? + self.adjust,
                    StampShapeSpec::new(StampShape::Oval),
                    2usize,
                    3usize,
                )
            }
            "STAMP_ADD_ROUND" => {
                count(c, 5, 6)?;
                let d = n(c, 0)? + self.adjust;
                (d, d, StampShapeSpec::new(StampShape::Oval), 1usize, 2usize)
            }
            "STAMP_ADD_HEXAGON" | "STAMP_ADD_PENTAGON" | "STAMP_ADD_OCTAGON" => {
                count(c, 6, 7)?;
                let orient = c.args[1].value.trim().to_ascii_uppercase();
                let is_cu = orient == "CU";
                let is_su = orient == "SU";
                let (w, h, shape) = if is_cu || is_su {
                    let size = n(c, 0)? + self.adjust;
                    match upper.as_str() {
                        "STAMP_ADD_HEXAGON" => {
                            if is_cu {
                                (size * 0.866_025_4, size, StampShape::HexagonPointy)
                            } else {
                                (size, size * 0.866_025_4, StampShape::HexagonFlat)
                            }
                        }
                        "STAMP_ADD_PENTAGON" => (
                            size,
                            size,
                            if is_cu {
                                StampShape::PentagonPointy
                            } else {
                                StampShape::PentagonFlat
                            },
                        ),
                        _ => (
                            size,
                            size,
                            if is_cu {
                                StampShape::OctagonPointy
                            } else {
                                StampShape::OctagonFlat
                            },
                        ),
                    }
                } else {
                    // Also accept explicit (width height ...) dimensions.
                    let w = n(c, 0)? + self.adjust;
                    let h = n(c, 1)? + self.adjust;
                    let shape = match upper.as_str() {
                        "STAMP_ADD_HEXAGON" => StampShape::HexagonFlat,
                        "STAMP_ADD_PENTAGON" => StampShape::PentagonPointy,
                        _ => StampShape::OctagonFlat,
                    };
                    (w, h, shape)
                };
                (w, h, StampShapeSpec::new(shape), 2usize, 3usize)
            }
            "STAMP_ADD_TRIANGLE" | "STAMP_ADD_TRIANGLE_INV" => {
                count(c, 6, 8)?;
                let shape = if upper == "STAMP_ADD_TRIANGLE_INV" {
                    StampShape::TriangleDown
                } else {
                    StampShape::TriangleUp
                };
                let apex_mm = if c.args.len() >= 7
                    && !(c.args.len() == 7
                        && !c.args[6].quoted
                        && c.args[6].value.eq_ignore_ascii_case("NO_FRAME"))
                {
                    n(c, 6)?
                } else {
                    0.0
                };
                (
                    n(c, 0)? + self.adjust,
                    n(c, 1)? + self.adjust,
                    StampShapeSpec::with_apex(shape, apex_mm),
                    2usize,
                    3usize,
                )
            }
            "STAMP_ADD_RT_TRIANGLE" => {
                count(c, 8, 9)?;
                let vert = c.args[2].value.trim().to_ascii_uppercase();
                let horiz = c.args[3].value.trim().to_ascii_uppercase();
                let corner_up = match vert.as_str() {
                    "CU" => true,
                    "CD" => false,
                    _ => {
                        return Err(
                            "STAMP_ADD_RT_TRIANGLE vertical orientation must be CU or CD".into(),
                        );
                    }
                };
                let left = match horiz.as_str() {
                    "L" => true,
                    "R" => false,
                    _ => {
                        return Err(
                            "STAMP_ADD_RT_TRIANGLE horizontal orientation must be L or R".into(),
                        );
                    }
                };
                (
                    n(c, 0)? + self.adjust,
                    n(c, 1)? + self.adjust,
                    StampShapeSpec::new(StampShape::RightTriangle { corner_up, left }),
                    4usize,
                    5usize,
                )
            }
            _ => return Err(format!("Unsupported shaped stamp command '{}'", c.name)),
        };

        if width <= 0.0 || height <= 0.0 {
            return Err("Adjusted stamp dimensions must be positive".into());
        }
        let inside_raw = text(c, inside_idx)?;
        let inside_text = if inside_raw.trim().is_empty() {
            None
        } else {
            let m = measure_paragraph_text(&row_font, row_size, inside_raw)?;
            let wrap_w = (width - 2.0).max(2.0);
            Some(m.wrapped_to_width(wrap_w).unwrap_or(m))
        };
        let built = self.build_stamp_captions_from(c, caption_start, width, &row_font, row_size)?;
        let trailing_no_frame = c.args.get(caption_start + 3..).is_some_and(|extra| {
            extra
                .iter()
                .any(|arg| !arg.quoted && arg.value.eq_ignore_ascii_case("NO_FRAME"))
        });
        let frame = self.frame && !trailing_no_frame;
        let inner_border = self.build_inner_border(false)?;
        let item = Item {
            width,
            height,
            image: None,
            options: self.options,
            captions: built.captions,
            raw_captions: built.raw_captions,
            policy_wrap_width_mm: built.policy_wrap_width_mm,
            footer_alignment: self.footer_alignment,
            footer_padding_mm: self.footer_padding_mm,
            heading: None,
            raw_heading: None,
            frame,
            outer_style: self.outer_style,
            background: self.background,
            border_colour: self.stamp_colour,
            text_colour: self.text_colour,
            inner_border,
            inside_text,
            inside_text_colour: None,
            center_inside_text_vertically: true,
            image_horizontal_offset_mm: 0.0,
            image_vertical_offset_mm: 0.0,
            text_horizontal_offset_mm: 0.0,
            text_vertical_offset_mm: 0.0,
            labels: None,
            auto_expand: self.auto_expand,
            shape: shape_spec,
        };
        self.row
            .as_mut()
            .ok_or_else(|| format!("{} requires ROW_START", c.name))?
            .items
            .push(item);
        Ok(())
    }

    pub(super) fn handle_stamp_add_img(&mut self, c: &Command) -> Result<()> {
        count(c, 6, 12)?;
        let (row_font, row_size) = {
            let row = self
                .row
                .as_ref()
                .ok_or("STAMP_ADD_IMG requires ROW_START")?;
            (row.font.clone(), row.size)
        };
        let overload = stamp_image_overload(c)?;
        let width = n(c, 0)? + self.adjust;
        let height = n(c, 1)? + self.adjust;
        if width <= 0.0 || height <= 0.0 {
            return Err("Adjusted stamp dimensions must be positive".into());
        }
        let path = text(c, 2)?;
        if path.is_empty() {
            return Err("Stamp image path must not be empty".into());
        }
        let StampCaptions {
            captions,
            raw_captions,
            policy_wrap_width_mm,
        } = self.build_stamp_captions(c, width, &row_font, row_size)?;
        let inner_border = self.build_inner_border(overload.no_frame)?;
        let inside_text = overload
            .inside_text
            .filter(|value| !value.trim().is_empty())
            .map(|value| MeasuredText::new(&row_font, row_size, &value))
            .transpose()?;
        let item = Item {
            width,
            height,
            image: Some(self.assets.join(path)),
            options: self.options,
            captions,
            raw_captions,
            policy_wrap_width_mm,
            footer_alignment: self.footer_alignment,
            footer_padding_mm: self.footer_padding_mm,
            heading: None,
            raw_heading: None,
            frame: self.frame && !overload.no_frame,
            outer_style: self.outer_style,
            background: if overload.no_frame {
                None
            } else {
                self.background
            },
            border_colour: self.stamp_colour,
            text_colour: self.text_colour,
            inner_border,
            inside_text,
            inside_text_colour: None,
            center_inside_text_vertically: false,
            image_horizontal_offset_mm: overload.image_horizontal_offset_mm,
            image_vertical_offset_mm: overload.image_vertical_offset_mm,
            text_horizontal_offset_mm: overload.text_horizontal_offset_mm,
            text_vertical_offset_mm: overload.text_vertical_offset_mm,
            labels: None,
            auto_expand: self.auto_expand,
            shape: self.stamp_shape,
        };
        self.row
            .as_mut()
            .ok_or("STAMP_ADD_IMG requires ROW_START")?
            .items
            .push(item);
        Ok(())
    }

    pub(super) fn handle_stamp_heading_padding(&mut self, c: &Command) -> Result<()> {
        count(c, 1, 1)?;
        self.heading_padding = stamp_heading::signed_mm(n(c, 0)?, &c.name)?;
        Ok(())
    }

    pub(super) fn handle_stamp_footer_txt_align(&mut self, c: &Command) -> Result<()> {
        count(c, 1, 1)?;
        if c.args[0].quoted {
            return Err("Footer text alignment must be unquoted".into());
        }
        self.footer_alignment = FooterTextAlignment::parse(&c.args[0].value)?;
        Ok(())
    }

    pub(super) fn handle_stamp_footer_txt_pad(&mut self, c: &Command) -> Result<()> {
        count(c, 1, 1)?;
        self.footer_padding_mm = stamp_heading::signed_mm(n(c, 0)?, &c.name)?;
        Ok(())
    }

    pub(super) fn handle_native_stamp_image_policy(&mut self, c: &Command) -> Result<()> {
        count(c, 7, 7)?;
        let padding_unit = match c.args[0].value.to_ascii_uppercase().as_str() {
            "INHERIT" => self.options.padding_unit,
            "MM" => ImagePaddingUnit::Millimetres,
            "PERCENT" => ImagePaddingUnit::Percent,
            _ => {
                return Err(
                    "NATIVE_STAMP_IMAGE_POLICY unit must be MM, PERCENT, or INHERIT".into(),
                );
            }
        };
        let padding_horizontal = if c.args[1].value.eq_ignore_ascii_case("INHERIT") {
            self.options.padding_horizontal
        } else {
            let val = n(c, 1)?;
            if val < 0.0 {
                return Err("NATIVE_STAMP_IMAGE_POLICY horizontal padding must be >= 0".into());
            }
            val
        };
        let padding_vertical = if c.args[2].value.eq_ignore_ascii_case("INHERIT") {
            self.options.padding_vertical
        } else {
            let val = n(c, 2)?;
            if val < 0.0 {
                return Err("NATIVE_STAMP_IMAGE_POLICY vertical padding must be >= 0".into());
            }
            val
        };
        let stretch_small = match c.args[3].value.to_ascii_uppercase().as_str() {
            "INHERIT" => self.options.stretch_small,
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
            "INHERIT" => self.options.aspect_ratio,
            "PRESERVE" => ImageAspectRatio::Preserve,
            "FIT" => ImageAspectRatio::Fit,
            _ => {
                return Err(
                    "NATIVE_STAMP_IMAGE_POLICY aspect must be PRESERVE, FIT, or INHERIT".into(),
                );
            }
        };
        let grayscale = match c.args[5].value.to_ascii_uppercase().as_str() {
            "INHERIT" => self.options.grayscale,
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
            "INHERIT" => self.options.visible,
            "VISIBLE" => true,
            "HIDDEN" => false,
            _ => {
                return Err(
                    "NATIVE_STAMP_IMAGE_POLICY visibility must be VISIBLE, HIDDEN, or INHERIT"
                        .into(),
                );
            }
        };
        self.options = StampImageOptions {
            padding_unit,
            padding_horizontal,
            padding_vertical,
            stretch_small,
            aspect_ratio,
            grayscale,
            visible,
            rotation_deg: self.options.rotation_deg,
            rotation_fill_rgb: self.options.rotation_fill_rgb,
            shaped_matte_fill_rgb: self.options.shaped_matte_fill_rgb,
        };
        Ok(())
    }

    pub(super) fn handle_native_stamp_image_rotate(&mut self, c: &Command) -> Result<()> {
        count(c, 1, 1)?;
        let deg = n(c, 0)?;
        if !deg.is_finite() {
            return Err("NATIVE_STAMP_IMAGE_ROTATE angle must be finite".into());
        }
        self.options.rotation_deg = normalize_rotation_deg(deg).unwrap_or(0.0);
        Ok(())
    }

    pub(super) fn handle_native_stamp_image_label(&mut self, c: &Command) -> Result<()> {
        count(c, 5, 5)?;
        let row = self
            .row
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
        Ok(())
    }

    pub(super) fn handle_native_stamp_image_side_label(&mut self, c: &Command) -> Result<()> {
        count(c, 4, 7)?;
        let side_label_cfg = self.side_label_cfg;
        let row = self
            .row
            .as_mut()
            .ok_or("NATIVE_STAMP_IMAGE_SIDE_LABEL requires a preceding stamp in a row")?;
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
        Ok(())
    }

    pub(super) fn handle_text_line_leading(&mut self, c: &Command) -> Result<()> {
        count(c, 1, 1)?;
        if n(c, 0)? != 0.0 {
            return Err(
                "Only TEXT_LINE_LEADING (0) is currently supported; nonzero leading is not ignored"
                    .into(),
            );
        }
        Ok(())
    }

    pub(super) fn handle_stamp_heading(
        &mut self,
        commands: &[Command],
        command_index: usize,
    ) -> Result<()> {
        let c = &commands[command_index];
        count(c, 3, 4)?;
        if command_index == 0
            || !matches!(
                commands[command_index - 1].name.as_str(),
                "STAMP_ADD_IMG"
                    | "STAMP_ADD"
                    | "STAMP_ADD_DIAMOND"
                    | "STAMP_ADD_OVAL"
                    | "STAMP_ADD_ROUND"
                    | "STAMP_ADD_PENTAGON"
                    | "STAMP_ADD_HEXAGON"
                    | "STAMP_ADD_OCTAGON"
                    | "STAMP_ADD_TRIANGLE"
                    | "STAMP_ADD_TRIANGLE_INV"
                    | "STAMP_ADD_RT_TRIANGLE"
            )
        {
            return Err(format!("{} must immediately follow STAMP_ADD_IMG", c.name));
        }
        if c.args[0].quoted {
            return Err("Heading font must be unquoted".into());
        }
        let active_content_w = self.active_content_width();
        let stamp_text_policy = self.stamp_text_policy;
        let heading_padding = self.heading_padding;
        let heading_colour = self.heading_colour;
        let item = self
            .row
            .as_mut()
            .and_then(|r| r.items.last_mut())
            .ok_or("STAMP_HEADING_VA must follow a stamp")?;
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
        let gap = points_to_mm(measured.size_pt) + heading_padding;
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
        Ok(())
    }

    fn build_stamp_captions(
        &self,
        c: &Command,
        width: f64,
        row_font: &str,
        row_size: f64,
    ) -> Result<StampCaptions> {
        self.build_stamp_captions_from(c, 3, width, row_font, row_size)
    }

    fn build_stamp_captions_from(
        &self,
        c: &Command,
        caption_start: usize,
        width: f64,
        row_font: &str,
        row_size: f64,
    ) -> Result<StampCaptions> {
        let active_content_w = self.active_content_width();
        let policy_wrap_width_mm = match self.stamp_text_policy {
            Some(policy) => Some(policy.wrap_width_mm(width)?),
            None => None,
        };
        let clamped_wrap_w = match (self.stamp_text_policy, active_content_w) {
            (Some(policy), Some(max_w)) => Some(policy.wrap_width_mm_clamped(width, max_w)?),
            (Some(policy), None) => Some(policy.wrap_width_mm(width)?),
            (None, _) => None,
        };
        let mut captions = Vec::new();
        let mut raw_captions = Vec::new();
        for i in caption_start..(caption_start + 3) {
            let value = text(c, i)?;
            if value.trim().is_empty() {
                captions.push(None);
                if self.stamp_text_policy.is_some() {
                    raw_captions.push(None);
                }
            } else {
                let m = MeasuredText::new(row_font, row_size, value)?;
                if let Some(wrap_w) = clamped_wrap_w {
                    raw_captions.push(Some(m.clone()));
                    captions.push(Some(m.wrapped_to_width(wrap_w).unwrap_or(m)));
                } else {
                    captions.push(Some(m));
                }
            }
        }
        Ok(StampCaptions {
            captions,
            raw_captions,
            policy_wrap_width_mm,
        })
    }

    fn build_inner_border(&self, no_frame: bool) -> Result<Option<StampInnerBorder>> {
        if no_frame {
            return Ok(None);
        }
        let mut inner = StampInnerBorder::new(
            self.inner_dimensions.0,
            self.inner_dimensions.1,
            self.inner_style.style,
            self.inner_colour,
        )?;
        inner.state = self.inner_style;
        Ok(Some(inner))
    }
}
