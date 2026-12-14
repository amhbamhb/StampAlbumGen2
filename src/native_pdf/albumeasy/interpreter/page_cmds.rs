//! Page, column, rule, text-block, and paragraph command handlers for `InterpreterState`.

use super::{InterpreterState, parse_page_border_args};
use crate::native_pdf::{
    Result,
    albumeasy::{
        parser::{Command, count, n, text},
        row_layout::{
            ColumnModeState, active_bounds_for_page, parse_column_start_bounds, positioned,
        },
    },
    commands::{
        colour::colour_album_border::AlbumBorderColour,
        page::{
            album_pages_crop_marks::AlbumPagesCropMarks, album_pages_size::PageSize,
            album_pages_spacing::Spacing,
        },
    },
    document::Bounds,
    text::MeasuredText,
    text_block::{
        TextBlockAlign, TextBlockLayout, layout_legacy_paragraph, layout_text_block,
        parse_header_options,
    },
};

impl InterpreterState<'_> {
    pub(super) fn handle_page_start(&mut self, c: &Command) -> Result<()> {
        if !self.pages.is_empty() {
            self.flush_current_row()?;
        }
        self.column_mode = None;
        self.page_settings = self.settings.clone();
        if self.border_colour_overridden_mid_doc {
            self.page_settings
                .set_border_colour(self.current_border_colour);
        }
        if matches!(
            c.name.to_uppercase().as_str(),
            "PAGE_START_VAR" | "NATIVE_PAGE_START_VAR"
        ) || (matches!(
            c.name.to_uppercase().as_str(),
            "NATIVE_PAGE_BREAK" | "NATIVE_PAGE_START"
        ) && c.args.len() == 2)
        {
            self.page_settings
                .set_page_spacing(Some(Spacing::parse(&[n(c, 0)?, n(c, 1)?])?));
        }
        self.top = self.push_blank_page()?;
        Ok(())
    }

    pub(super) fn handle_page_border(&mut self, c: &Command) -> Result<()> {
        let (parsed, col_opt) = parse_page_border_args(c)?;
        self.page_settings.set_border(parsed);
        if let Some((col, _)) = col_opt {
            self.current_border_colour = col;
            self.page_settings.set_border_colour(col);
        }
        self.refresh_active_page_border_strokes()
    }

    pub(super) fn handle_album_border_colour(&mut self, c: &Command) -> Result<()> {
        count(c, 1, 1)?;
        let parsed = AlbumBorderColour::parse(&[&c.args[0].value])?;
        if !self.pages.is_empty() {
            self.current_border_colour = parsed;
            self.border_colour_overridden_mid_doc = true;
            self.page_settings.set_border_colour(parsed);
        }
        self.refresh_active_page_border_strokes()
    }

    pub(super) fn handle_page_size(&mut self, c: &Command) -> Result<()> {
        count(c, 2, 2)?;
        let parsed = PageSize::parse(&[n(c, 0)?, n(c, 1)?])?;
        self.page_settings.set_size(parsed);
        let page_num = self.pages.len();
        if let Some(page) = self.pages.last_mut() {
            let new_layout = self.page_settings.resolve_with_context(
                page_num,
                self.total.max(page_num),
                self.generation_date,
            )?;
            self.top = new_layout.content_bounds.top;
            page.settings = self.page_settings.clone();
            page.layout = new_layout;
        }
        Ok(())
    }

    pub(super) fn handle_page_crop_marks(&mut self, c: &Command) -> Result<()> {
        let arg_strs: Vec<&str> = c.args.iter().map(|a| a.value.as_str()).collect();
        let parsed = AlbumPagesCropMarks::parse_command_args(&arg_strs)?;
        self.page_settings.set_crop_marks_opt(parsed);
        if let Some(page) = self.pages.last_mut() {
            page.layout.crop_marks = parsed
                .map(|marks| marks.layout(self.page_settings.size()))
                .transpose()?;
        }
        Ok(())
    }

    pub(super) fn handle_column_start(&mut self, c: &Command) -> Result<()> {
        if self.pages.is_empty() {
            return Err("PAGE_COLUMN_START requires PAGE_START".into());
        }
        if self.column_mode.is_some() {
            return Err(
                "Nested PAGE_COLUMN_START is not supported; call PAGE_COLUMN_STOP first".into(),
            );
        }
        self.flush_row_with_bounds(None)?;
        let page = self
            .pages
            .last()
            .ok_or("PAGE_COLUMN_START requires PAGE_START")?;
        // AlbumEasy PAGE_COLUMN_START measures left_pct and explicit outer_l/outer_r
        // padding from the inner border area (before ALBUM_PAGES_SPACING horizontal inset).
        let h_space = page.settings.spacing().horizontal_mm();
        let full_bounds = Bounds {
            left: (page.layout.content_bounds.left - h_space).max(page.layout.margin_bounds.left),
            right: (page.layout.content_bounds.right + h_space)
                .min(page.layout.margin_bounds.right),
            bottom: page.layout.content_bounds.bottom,
            top: page.layout.content_bounds.top,
        };
        let (left_bounds, right_bounds) = parse_column_start_bounds(c, full_bounds, h_space)?;
        self.column_mode = Some(ColumnModeState {
            active_col: 0,
            left_bounds,
            right_bounds,
            start_y: self.top,
            left_bottom_y: self.top,
            start_page_index: self.pages.len().saturating_sub(1),
        });
        Ok(())
    }

    pub(super) fn handle_column_next(&mut self, c: &Command) -> Result<()> {
        count(c, 0, 0)?;
        let Some(col) = self.column_mode else {
            return Err("PAGE_COLUMN_NEXT requires PAGE_COLUMN_START".into());
        };
        if col.active_col != 0 {
            return Err(
                "PAGE_COLUMN_NEXT already called for this column section; call PAGE_COLUMN_STOP first"
                    .into(),
            );
        }
        self.flush_row_with_bounds(Some(col.left_bounds))?;
        let mut updated = col;
        updated.left_bottom_y = self.top;
        updated.active_col = 1;
        if self.pages.len().saturating_sub(1) == updated.start_page_index {
            self.top = updated.start_y;
        } else if let Some(page) = self.pages.last() {
            self.top = page.layout.content_bounds.top;
        }
        self.column_mode = Some(updated);
        Ok(())
    }

    pub(super) fn handle_column_stop(&mut self, c: &Command) -> Result<()> {
        count(c, 0, 0)?;
        let Some(col) = self.column_mode else {
            return Err("PAGE_COLUMN_STOP without matching PAGE_COLUMN_START".into());
        };
        self.flush_row_with_bounds(Some(col.active_bounds()))?;
        self.column_mode = None;
        if col.active_col == 1 && self.pages.len().saturating_sub(1) == col.start_page_index {
            self.top = self.top.min(col.left_bottom_y);
        }
        Ok(())
    }

    pub(super) fn handle_page_rule_h(&mut self, c: &Command) -> Result<()> {
        count(c, 1, 3)?;
        if self.pages.is_empty() {
            return Err("PAGE_RULE_H requires PAGE_START".into());
        }
        self.flush_current_row()?;
        let column_mode = self.column_mode;
        let border_colour = self.border_colour;
        let page = self
            .pages
            .last_mut()
            .ok_or("PAGE_RULE_H requires PAGE_START")?;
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
        let y = self.top - thickness / 2.0;
        page.rules
            .push(((left, y), (right, y), thickness, border_colour));
        self.top -= thickness + vspace;
        if !self.top.is_finite() || self.top < active_bounds.bottom || self.top > active_bounds.top
        {
            return Err("PAGE_RULE_H exceeds content bounds".into());
        }
        Ok(())
    }

    pub(super) fn handle_native_text_block(&mut self, c: &Command) -> Result<()> {
        if c.args.len() != 2 {
            return Err("NATIVE_TEXT_BLOCK_START requires options and body".into());
        }
        if self.pages.is_empty() {
            return Err("NATIVE_TEXT_BLOCK_START requires PAGE_START".into());
        }
        self.flush_current_row()?;
        let page = self
            .pages
            .last()
            .ok_or("NATIVE_TEXT_BLOCK_START requires PAGE_START")?;
        let content_bounds = active_bounds_for_page(page, self.column_mode);
        let style = parse_header_options(&c.args[0].value, self.page_text_colour)?;
        let layout = layout_text_block(&style, &c.args[1].value, content_bounds, self.top)?;
        self.apply_text_block_layout(layout)
    }

    pub(super) fn handle_paragraph_start(&mut self, c: &Command) -> Result<()> {
        // Last argument is the collected paragraph body attached by input_commands().
        if c.args.len() < 3 {
            return Err("PAGE_TEXT_PARAGRAPH_START requires font, size, and body".into());
        }
        if self.pages.is_empty() {
            return Err("PAGE_TEXT_PARAGRAPH_START requires PAGE_START".into());
        }
        self.flush_current_row()?;
        let page = self
            .pages
            .last()
            .ok_or("PAGE_TEXT_PARAGRAPH_START requires PAGE_START")?;
        let content_bounds = active_bounds_for_page(page, self.column_mode);
        let body = c.args.last().map(|a| a.value.as_str()).unwrap_or("");
        let header_len = c.args.len() - 1;
        let font = &c.args[0].value;
        let size_pt = n(c, 1)?;
        let parse_para_align = |raw: &str| match raw.to_ascii_uppercase().as_str() {
            "CENTRE" | "CENTER" => TextBlockAlign::Center,
            "RIGHT" => TextBlockAlign::Right,
            "JUSTIFIED" | "JUSTIFY" => TextBlockAlign::Justified,
            _ => TextBlockAlign::Left,
        };
        let (align, left_pad, vspace, right_pad) = if header_len == 2 {
            (TextBlockAlign::Left, 0.0, 2.0, 0.0)
        } else if n(c, 2).is_ok() {
            // Official AlbumEasy order: (font size vspace [align [left_pad [right_pad]]])
            let vs = n(c, 2)?;
            let al = if header_len > 3 {
                parse_para_align(&c.args[3].value)
            } else {
                TextBlockAlign::Left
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
                return Err("PAGE_TEXT_PARAGRAPH_START padding leaves no text width".into());
            }
            let layout = layout_legacy_paragraph(
                font,
                size_pt,
                align,
                self.page_text_colour,
                left_pad,
                right_pad,
                vspace,
                body,
                content_bounds,
                self.top,
            )?;
            self.apply_text_block_layout(layout)?;
        }
        Ok(())
    }

    pub(super) fn handle_vspace_or_page_text(&mut self, c: &Command) -> Result<()> {
        if self.pages.is_empty() {
            return Err("Page content requires PAGE_START".into());
        }
        self.flush_current_row()?;
        if c.name.to_uppercase() == "PAGE_VSPACE" {
            count(c, 1, 1)?;
            let vspace = n(c, 0)?;
            let column_mode = self.column_mode;
            let page = self
                .pages
                .last_mut()
                .ok_or("Page content requires PAGE_START")?;
            let active_bounds = active_bounds_for_page(page, column_mode);
            if vspace >= 0.0
                && self.top - vspace < active_bounds.bottom
                && page.had_native_flow_override
            {
                // A rotated or auto-expanded row on this page consumed more height
                // than the classic `.txt` layout predicted; clamp the trailing spacer
                // so the following row or header cleanly paginates onto the next page.
                self.top = active_bounds.bottom;
            } else {
                self.top -= vspace;
            }
        } else {
            count(c, 3, 4)?;
            let vspace = if c.args.len() == 4 { n(c, 3)? } else { 0.0 };
            let raw_measured = MeasuredText::new(&c.args[0].value, n(c, 1)?, text(c, 2)?)?;
            let align = match c.name.to_uppercase().as_str() {
                "PAGE_TEXT" => 0,
                "PAGE_TEXT_RIGHT" => 2,
                _ => 1,
            };
            let needs_new_page = {
                let page = self
                    .pages
                    .last()
                    .ok_or("Page content requires PAGE_START")?;
                let active_bounds = active_bounds_for_page(page, self.column_mode);
                let width = active_bounds.right - active_bounds.left;
                let measured = if raw_measured.lines.iter().any(|line| line.width_mm > width) {
                    raw_measured.wrapped_to_width(width)?
                } else {
                    raw_measured.clone()
                };
                let preview = positioned(
                    measured,
                    active_bounds.left,
                    self.top,
                    width,
                    align,
                    self.page_text_colour,
                );
                let at_page_top = self.top >= active_bounds.top - 1.0;
                page.had_native_flow_override
                    && !at_page_top
                    && (preview.bounds.bottom - vspace) < active_bounds.bottom
            };
            if needs_new_page {
                self.top = self.push_blank_page()?;
                self.column_mode = None;
            }
            let column_mode = self.column_mode;
            let page_text_colour = self.page_text_colour;
            let page = self
                .pages
                .last_mut()
                .ok_or("Page content requires PAGE_START")?;
            let active_bounds = active_bounds_for_page(page, column_mode);
            let width = active_bounds.right - active_bounds.left;
            let measured = if raw_measured.lines.iter().any(|line| line.width_mm > width) {
                raw_measured.wrapped_to_width(width)?
            } else {
                raw_measured
            };
            let block = positioned(
                measured,
                active_bounds.left,
                self.top,
                width,
                align,
                page_text_colour,
            );
            self.top = block.bounds.bottom - vspace;
            page.text.push(block);
        }
        let page = self
            .pages
            .last()
            .ok_or("Page content requires PAGE_START")?;
        let active_bounds = active_bounds_for_page(page, self.column_mode);
        if !self.top.is_finite() || self.top < active_bounds.bottom || self.top > active_bounds.top
        {
            return Err("Page text/space exceeds content bounds".into());
        }
        Ok(())
    }

    fn apply_text_block_layout(&mut self, layout: TextBlockLayout) -> Result<()> {
        if layout.slices.is_empty() {
            return Ok(());
        }
        for (slice_idx, slice) in layout.slices.into_iter().enumerate() {
            if slice_idx > 0 || layout.starts_on_new_page {
                let _ = self.push_blank_page()?;
            }
            let page = self
                .pages
                .last_mut()
                .ok_or("Text block layout requires an active page")?;
            page.backgrounds.extend(slice.backgrounds);
            page.text.extend(slice.text);
            page.frames.extend(slice.frames);
            page.rules.extend(slice.rules);
        }
        self.top = layout.final_cursor_y_mm;
        Ok(())
    }
}
