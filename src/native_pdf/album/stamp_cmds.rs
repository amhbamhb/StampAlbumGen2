//! Stamp frame, style, policy, heading, footer-text, label, and `STAMP_IMAGE` command
//! handlers for `NativeAlbumBuilder`.

use super::builder::{NativeAlbumBuilder, NativeImageSpec};
use crate::native_pdf::{
    Result,
    colour::NamedColour,
    document::Bounds,
    lexer::{
        Argument, boolean, integer, number, numbers, quoted, quoted_text, restore_stamp_settings,
        save_stamp_settings, set_once, unquoted, words,
    },
    stamp_box::StampBoxGeometry,
    stamp_heading::{self, HeadingMode, NativeHeadingItem, StampHeading},
    stamp_image::{
        ImageAspectRatio, ImagePaddingUnit, StampImageLabels, StampImageOptions,
        StampSideLabelSettings, StampTextSettings,
    },
    stamp_inner_border::{BorderStyleState, InnerBorderStyle, StampInnerBorder},
    stamp_style,
    stamp_text::{
        ExpandedWidthLimit, FooterTextAlignment, StampFooterText, StampTextPolicy, TextWidthPolicy,
    },
    text::MeasuredText,
    units::mm_to_points,
};
use std::path::PathBuf;

impl NativeAlbumBuilder<'_> {
    /// Handles stamp frame, style, save/restore, policy, heading, label, and `STAMP_IMAGE` commands.
    /// Returns `Ok(true)` if `name` was handled, or `Ok(false)` if unknown.
    pub(super) fn try_handle_stamp_command(
        &mut self,
        name: &str,
        args: &[Argument],
        fail: &impl Fn(String) -> String,
    ) -> Result<bool> {
        match name {
            "NATIVE_STAMP_FRAME" => {
                if !matches!(args.len(), 2 | 3) {
                    return Err(fail(format!(
                        "{name} requires line width, named colour, and optional total frame additions in millimetres"
                    )));
                }
                let width = number(&args[0], name, 1).map_err(fail)?;
                if width <= 0.0 || !mm_to_points(width).is_finite() {
                    return Err(fail(format!(
                        "{name} line width must be finite and positive"
                    )));
                }
                let colour = words(name, std::slice::from_ref(&args[1]), 1)
                    .map_err(fail)?
                    .into_iter()
                    .next()
                    .ok_or_else(|| fail(format!("{name} requires a named colour")))?;
                if let Some(addition) = args.get(2) {
                    self.frame_addition_mm = number(addition, name, 3).map_err(fail)?;
                    if self.frame_addition_mm < 0.0
                        || !mm_to_points(self.frame_addition_mm).is_finite()
                    {
                        return Err(fail(format!(
                            "{name} total frame additions must be finite and nonnegative"
                        )));
                    }
                }
                set_once(
                    &mut self.stamp_frame,
                    (width, NamedColour::parse(&colour).map_err(fail)?),
                    name,
                )
                .map_err(fail)?;
            }
            "NATIVE_STAMP_TEXT_POLICY" => {
                let [mode, limit_unit, limit_value, horizontal, vertical, gap] = args else {
                    return Err(fail(format!(
                        "{name} requires six arguments: mode, limit unit, limit value, horizontal padding, vertical padding, text gap"
                    )));
                };
                let mode = unquoted(mode, name).map_err(fail)?;
                let limit_unit = unquoted(limit_unit, name).map_err(fail)?;
                let limit_value = number(limit_value, name, 3).map_err(fail)?;
                let horizontal = number(horizontal, name, 4).map_err(fail)?;
                let vertical = number(vertical, name, 5).map_err(fail)?;
                let gap = number(gap, name, 6).map_err(fail)?;
                let policy = StampTextPolicy::new(
                    TextWidthPolicy::parse(&mode).map_err(fail)?,
                    ExpandedWidthLimit::new(&limit_unit, limit_value).map_err(fail)?,
                    horizontal,
                    vertical,
                    gap,
                )
                .map_err(fail)?;
                set_once(&mut self.text_policy, policy, name).map_err(fail)?;
            }
            "NATIVE_STAMP_SETTINGS_SAVE" => {
                words(name, args, 0).map_err(fail)?;
                save_stamp_settings(
                    &mut self.saved_stamp_settings,
                    (
                        self.image_options,
                        self.frame_style,
                        self.heading_padding,
                        self.footer_text_alignment,
                        self.footer_text_padding,
                    ),
                    name,
                )
                .map_err(fail)?;
            }
            "NATIVE_STAMP_SETTINGS_RESTORE" => {
                words(name, args, 0).map_err(fail)?;
                (
                    self.image_options,
                    self.frame_style,
                    self.heading_padding,
                    self.footer_text_alignment,
                    self.footer_text_padding,
                ) = restore_stamp_settings(&mut self.saved_stamp_settings, name).map_err(fail)?;
            }
            "NATIVE_STAMP_BACKGROUND" => {
                let colour = words(name, args, 1).map_err(fail)?;
                let background = if colour[0] == "none" {
                    None
                } else {
                    Some(NamedColour::parse(&colour[0]).map_err(fail)?)
                };
                self.ensure_frame_style().background = background;
            }
            "NATIVE_STAMP_OUTLINE" => {
                let values = words(name, args, 1).map_err(fail)?;
                let outline = match values[0].as_str() {
                    "show" => true,
                    "hide" => false,
                    _ => return Err(fail(format!("{name} requires show or hide"))),
                };
                self.ensure_frame_style().outline = outline;
            }
            "NATIVE_STAMP_INNER_BORDER" => {
                if args.len() != 4 {
                    return Err(fail(format!(
                        "{name} requires padding mm, thickness mm, style and colour"
                    )));
                }
                let inner = StampInnerBorder::new(
                    number(&args[0], name, 1).map_err(fail)?,
                    number(&args[1], name, 2).map_err(fail)?,
                    InnerBorderStyle::parse(&unquoted(&args[2], name).map_err(fail)?)
                        .map_err(|error| fail(format!("{name}: {error}")))?,
                    NamedColour::parse(&unquoted(&args[3], name).map_err(fail)?).map_err(fail)?,
                )
                .map_err(fail)?;
                let style = self.ensure_frame_style();
                if let Some(state) = &mut style.inner_style {
                    state.style = inner.state.style;
                }
                style.inner_border = Some(inner);
            }
            "NATIVE_STAMP_BORDER_STYLE" | "NATIVE_STAMP_INNER_BORDER_STYLE" => {
                if args.iter().any(|arg| arg.quoted) {
                    return Err(fail(format!("{name} requires unquoted styles/selectors")));
                }
                let values = args
                    .iter()
                    .map(|arg| unquoted(arg, name))
                    .collect::<Result<Vec<_>>>()
                    .map_err(fail)?;
                let style = self.ensure_frame_style();
                let initial = BorderStyleState::new(InnerBorderStyle::Solid);
                let (target, inherited) = if name == "NATIVE_STAMP_BORDER_STYLE" {
                    (&mut style.outer_style, initial)
                } else {
                    (
                        &mut style.inner_style,
                        style
                            .inner_border
                            .map(|inner| inner.state)
                            .unwrap_or(initial),
                    )
                };
                target
                    .get_or_insert(inherited)
                    .apply(&values.iter().map(String::as_str).collect::<Vec<_>>())
                    .map_err(fail)?;
            }
            "NATIVE_STAMP_IMAGE_POLICY" => {
                self.handle_image_policy(name, args, fail)?;
            }
            "NATIVE_STAMP_IMAGE_ROTATE" => {
                if args.len() != 1 {
                    return Err(fail(format!(
                        "{name} requires one numeric rotation angle in degrees"
                    )));
                }
                let deg = number(&args[0], name, 1).map_err(fail)?;
                if !deg.is_finite() {
                    return Err(fail(format!("{name} angle must be finite")));
                }
                self.image_options.rotation_deg =
                    stamp_style::normalize_rotation_deg(deg).unwrap_or(0.0);
            }
            "NATIVE_STAMP_HEADING_PADDING" => {
                let values = numbers(name, args, 1).map_err(fail)?;
                self.heading_padding =
                    Some(stamp_heading::signed_mm(values[0], name).map_err(fail)?);
            }
            "NATIVE_STAMP_FOOTER_TEXT_ALIGN" => {
                if args.len() != 1 || args[0].quoted {
                    return Err(fail(format!("{name} requires one unquoted alignment")));
                }
                self.footer_text_alignment =
                    Some(FooterTextAlignment::parse(&args[0].value).map_err(fail)?);
            }
            "NATIVE_STAMP_FOOTER_TEXT_PAD" => {
                let values = numbers(name, args, 1).map_err(fail)?;
                self.footer_text_padding =
                    Some(stamp_heading::signed_mm(values[0], name).map_err(fail)?);
            }
            "NATIVE_STAMP_HEADING" => {
                self.handle_stamp_heading(name, args, fail)?;
            }
            "NATIVE_STAMP_FOOTER_TEXT" => {
                self.handle_stamp_footer_text(name, args, fail)?;
            }
            "NATIVE_STAMP_IMAGE_LABEL" => {
                self.handle_stamp_image_label(name, args, fail)?;
            }
            "NATIVE_STAMP_IMAGE_SIDE_LABEL" => {
                self.handle_stamp_image_side_label(name, args, fail)?;
            }
            "STAMP_IMAGE" => {
                self.handle_stamp_image(name, args, fail)?;
            }
            _ => return Ok(false),
        }
        Ok(true)
    }

    fn handle_image_policy(
        &mut self,
        name: &str,
        args: &[Argument],
        fail: &impl Fn(String) -> String,
    ) -> Result<()> {
        if args.len() != 7 {
            return Err(fail(format!(
                "{name} requires seven arguments: padding unit, horizontal padding, vertical padding, stretch-small, aspect ratio, colour mode, and visibility"
            )));
        }
        let padding_unit = match unquoted(&args[0], name).map_err(fail)?.as_str() {
            "millimetres" => ImagePaddingUnit::Millimetres,
            "percent" => ImagePaddingUnit::Percent,
            _ => {
                return Err(fail(format!(
                    "{name} padding unit must be millimetres or percent"
                )));
            }
        };
        let padding_horizontal = number(&args[1], name, 2).map_err(fail)?;
        let padding_vertical = number(&args[2], name, 3).map_err(fail)?;
        if padding_horizontal < 0.0 || padding_vertical < 0.0 {
            return Err(fail(format!("{name} padding values must be nonnegative")));
        }
        let stretch_small = boolean(&args[3], name, 4).map_err(fail)?;
        let aspect_ratio = match unquoted(&args[4], name).map_err(fail)?.as_str() {
            "preserve" => ImageAspectRatio::Preserve,
            "fit" => ImageAspectRatio::Fit,
            _ => {
                return Err(fail(format!("{name} aspect ratio must be preserve or fit")));
            }
        };
        let grayscale = match unquoted(&args[5], name).map_err(fail)?.as_str() {
            "colour" => false,
            "grayscale" => true,
            _ => {
                return Err(fail(format!(
                    "{name} colour mode must be colour or grayscale"
                )));
            }
        };
        let visible = match unquoted(&args[6], name).map_err(fail)?.as_str() {
            "show" => true,
            "hide" => false,
            _ => return Err(fail(format!("{name} visibility must be show or hide"))),
        };
        self.image_options = StampImageOptions {
            padding_unit,
            padding_horizontal,
            padding_vertical,
            stretch_small,
            aspect_ratio,
            grayscale,
            visible,
            rotation_deg: self.image_options.rotation_deg,
            rotation_fill_rgb: self.image_options.rotation_fill_rgb,
            shaped_matte_fill_rgb: self.image_options.shaped_matte_fill_rgb,
        };
        Ok(())
    }

    fn handle_stamp_heading(
        &mut self,
        name: &str,
        args: &[Argument],
        fail: &impl Fn(String) -> String,
    ) -> Result<()> {
        if args.len() != 7 {
            return Err(fail(format!(
                "{name} requires mode, font, size, quoted text, offset mm, baseline gap mm and colour"
            )));
        }
        if !matches!(
            self.previous_command.as_str(),
            "STAMP_IMAGE" | "NATIVE_STAMP_FOOTER_TEXT"
        ) {
            return Err(fail(format!("{name} must immediately follow STAMP_IMAGE")));
        }
        if [0, 1].iter().any(|&index| args[index].quoted) {
            return Err(fail(format!("{name} mode and font must be unquoted")));
        }
        let padding = self
            .heading_padding
            .ok_or_else(|| fail("Missing explicit NATIVE_STAMP_HEADING_PADDING".into()))?;
        let measured = MeasuredText::new(
            &args[1].value,
            number(&args[2], name, 3).map_err(fail)?,
            &quoted(&args[3], name).map_err(fail)?,
        )
        .map_err(fail)?;
        let heading = StampHeading::new(
            measured,
            HeadingMode::parse(&args[0].value).map_err(fail)?,
            number(&args[4], name, 5).map_err(fail)?,
            number(&args[5], name, 6).map_err(fail)? + padding,
            NamedColour::parse(&args[6].value).map_err(fail)?,
        )
        .map_err(fail)?;
        self.headings
            .last_mut()
            .ok_or_else(|| fail("Heading has no preceding stamp".into()))?
            .heading = Some(heading);
        Ok(())
    }

    fn handle_stamp_footer_text(
        &mut self,
        name: &str,
        args: &[Argument],
        fail: &impl Fn(String) -> String,
    ) -> Result<()> {
        if args.len() != 6 {
            return Err(fail(format!(
                "{name} requires font, size, colour, and quoted left, centre, and right text"
            )));
        }
        if !matches!(
            self.previous_command.as_str(),
            "STAMP_IMAGE" | "NATIVE_STAMP_HEADING"
        ) {
            return Err(fail(format!(
                "{name} must immediately follow STAMP_IMAGE or NATIVE_STAMP_HEADING"
            )));
        }
        if args[0].quoted {
            return Err(fail(format!("{name} font must be unquoted")));
        }
        let alignment = self
            .footer_text_alignment
            .ok_or_else(|| fail("Missing explicit NATIVE_STAMP_FOOTER_TEXT_ALIGN".into()))?;
        let padding_mm = self
            .footer_text_padding
            .ok_or_else(|| fail("Missing explicit NATIVE_STAMP_FOOTER_TEXT_PAD".into()))?;
        if self
            .image_specs
            .last()
            .is_some_and(|image| image.caption.is_some())
        {
            return Err(fail(format!(
                "{name} cannot be combined with STAMP_IMAGE's single caption"
            )));
        }
        let font = args[0].value.clone();
        let size = number(&args[1], name, 2).map_err(fail)?;
        let colour = NamedColour::parse(&args[2].value).map_err(fail)?;
        let make_text = |argument: &Argument| -> Result<_> {
            let text = quoted_text(argument, name)?;
            if text.trim().is_empty() {
                Ok(None)
            } else {
                Ok(Some(StampTextSettings::new(text, &font, size, colour)))
            }
        };
        let left = make_text(&args[3]).map_err(fail)?;
        let centre = make_text(&args[4]).map_err(fail)?;
        let right = make_text(&args[5]).map_err(fail)?;
        if left.is_none() && centre.is_none() && right.is_none() {
            return Err(fail(format!(
                "{name} requires at least one visible caption"
            )));
        }
        let item = self
            .headings
            .last_mut()
            .ok_or_else(|| fail("Footer text has no preceding stamp".into()))?;
        if item.footer_text.is_some() {
            return Err(fail(format!("{name} may be attached only once per stamp")));
        }
        item.footer_text = Some(StampFooterText {
            left,
            centre,
            right,
            alignment,
            padding_mm,
        });
        Ok(())
    }

    fn handle_stamp_image_label(
        &mut self,
        name: &str,
        args: &[Argument],
        fail: &impl Fn(String) -> String,
    ) -> Result<()> {
        if args.len() != 5 {
            return Err(fail(format!(
                "{name} requires font, size, colour, and quoted above/below text"
            )));
        }
        if !matches!(
            self.previous_command.as_str(),
            "STAMP_IMAGE" | "NATIVE_STAMP_IMAGE_SIDE_LABEL"
        ) {
            return Err(fail(format!("{name} must immediately follow STAMP_IMAGE")));
        }
        if args[0].quoted {
            return Err(fail(format!("{name} font must be unquoted")));
        }
        if !args[3].quoted || !args[4].quoted {
            return Err(fail(format!("{name} above and below text must be quoted")));
        }
        let font = args[0].value.clone();
        let size = number(&args[1], name, 2).map_err(fail)?;
        let colour = NamedColour::parse(&args[2].value).map_err(fail)?;
        let make_text = |argument: &Argument| -> Result<_> {
            let text = quoted_text(argument, name)?;
            if text.trim().is_empty() {
                Ok(None)
            } else {
                MeasuredText::new(&font, size, &text)?;
                Ok(Some(StampTextSettings::new(text, &font, size, colour)))
            }
        };
        let above = make_text(&args[3]).map_err(fail)?;
        let below = make_text(&args[4]).map_err(fail)?;
        if above.is_none() && below.is_none() {
            return Err(fail(format!("{name} requires at least one visible label")));
        }
        let spec = self
            .image_specs
            .last_mut()
            .ok_or_else(|| fail("Image label has no preceding stamp".into()))?;
        if spec
            .labels
            .as_ref()
            .is_some_and(|labels| labels.above.is_some() || labels.below.is_some())
        {
            return Err(fail(format!("{name} may be attached only once per stamp")));
        }
        let labels = spec.labels.get_or_insert_with(StampImageLabels::default);
        labels.above = above;
        labels.below = below;
        Ok(())
    }

    fn handle_stamp_image_side_label(
        &mut self,
        name: &str,
        args: &[Argument],
        fail: &impl Fn(String) -> String,
    ) -> Result<()> {
        if !matches!(args.len(), 4..=7) {
            return Err(fail(format!(
                "{name} requires font, optional size, colour, optional wrap width and maximum lines, and quoted left/right text"
            )));
        }
        if !matches!(
            self.previous_command.as_str(),
            "STAMP_IMAGE" | "NATIVE_STAMP_IMAGE_LABEL"
        ) {
            return Err(fail(format!(
                "{name} must immediately follow STAMP_IMAGE or NATIVE_STAMP_IMAGE_LABEL"
            )));
        }
        let has_size = matches!(args.len(), 5 | 7);
        let has_wrap_settings = matches!(args.len(), 6 | 7);
        let colour_index = if has_size { 2 } else { 1 };
        if args[0].quoted {
            return Err(fail(format!("{name} font must be unquoted")));
        }
        let (wrap_width_mm, max_lines, left_index, right_index) = if has_wrap_settings {
            let width_index = colour_index + 1;
            let lines_index = colour_index + 2;
            let width = number(&args[width_index], name, width_index + 1).map_err(fail)?;
            let lines = integer(&args[lines_index], name, lines_index + 1).map_err(fail)?;
            if width <= 0.0 || lines <= 0 {
                return Err(fail(format!(
                    "{name} wrap width and maximum lines must be positive"
                )));
            }
            (
                Some(width),
                Some(
                    usize::try_from(lines)
                        .map_err(|_| fail(format!("{name} maximum lines is out of range")))?,
                ),
                lines_index + 1,
                lines_index + 2,
            )
        } else {
            (None, None, colour_index + 1, colour_index + 2)
        };
        if !args[left_index].quoted || !args[right_index].quoted {
            return Err(fail(format!("{name} left and right text must be quoted")));
        }
        let font = args[0].value.clone();
        let size = if has_size {
            Some(number(&args[1], name, 2).map_err(fail)?)
        } else {
            None
        };
        let colour = NamedColour::parse(&args[colour_index].value).map_err(fail)?;
        let make_text = |argument: &Argument| -> Result<_> {
            let text = quoted_text(argument, name)?;
            if text.trim().is_empty() {
                Ok(None)
            } else {
                if let Some(size) = size {
                    MeasuredText::new(&font, size, &text)?;
                }
                Ok(Some(StampSideLabelSettings::new(text, &font, size, colour)))
            }
        };
        let left = make_text(&args[left_index]).map_err(fail)?;
        let right = make_text(&args[right_index]).map_err(fail)?;
        if left.is_none() && right.is_none() {
            return Err(fail(format!(
                "{name} requires at least one visible side label"
            )));
        }
        let spec = self
            .image_specs
            .last_mut()
            .ok_or_else(|| fail("Side label has no preceding stamp".into()))?;
        if spec
            .labels
            .as_ref()
            .is_some_and(|labels| labels.left.is_some() || labels.right.is_some())
        {
            return Err(fail(format!("{name} may be attached only once per stamp")));
        }
        let labels = spec.labels.get_or_insert_with(StampImageLabels::default);
        labels.left = left;
        labels.right = right;
        labels.wrap_width_mm = wrap_width_mm;
        labels.max_lines = max_lines;
        Ok(())
    }

    fn handle_stamp_image(
        &mut self,
        name: &str,
        args: &[Argument],
        fail: &impl Fn(String) -> String,
    ) -> Result<()> {
        if !matches!(args.len(), 4 | 7) {
            return Err(fail(format!(
                "{name} requires image path, physical width, physical height, image scale, and optional caption font, size, and text"
            )));
        }
        let image_path = PathBuf::from(quoted(&args[0], name).map_err(fail)?);
        let width = number(&args[1], name, 2).map_err(fail)?;
        let height = number(&args[2], name, 3).map_err(fail)?;
        let scale_mm_per_pixel = number(&args[3], name, 4).map_err(fail)?;
        if width <= 0.0 || height <= 0.0 || scale_mm_per_pixel <= 0.0 {
            return Err(fail(format!(
                "{name} physical dimensions and image scale must be positive"
            )));
        }
        let caption = if args.len() == 7 {
            Some(StampTextSettings::new(
                quoted(&args[6], name).map_err(fail)?,
                unquoted(&args[4], name).map_err(fail)?,
                number(&args[5], name, 6).map_err(fail)?,
                NamedColour::parse("black").map_err(fail)?,
            ))
        } else {
            None
        };
        let geometry = StampBoxGeometry::from_total_additions(
            Bounds {
                left: 0.0,
                bottom: 0.0,
                right: width,
                top: height,
            },
            self.frame_addition_mm,
            self.frame_addition_mm,
            0.0,
        )
        .map_err(fail)?;
        self.image_specs.push(NativeImageSpec {
            image_path: self.asset_root.join(image_path),
            geometry,
            image_scale_pt_per_pixel: mm_to_points(scale_mm_per_pixel),
            options: self.image_options,
            caption,
            frame_style: self.frame_style,
            labels: None,
        });
        self.headings.push(NativeHeadingItem {
            heading: None,
            footer_text: None,
            vertical: self.vertical,
        });
        Ok(())
    }
}
