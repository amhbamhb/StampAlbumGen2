//! Row pagination, series-header placement, and per-stamp command emission on
//! `PageGenerationContext`.

use super::{
    PageGenerationContext, PendingHeader, series::style_box_delta,
    should_force_new_page_before_header,
};
use crate::album_globals::generator::{
    emit::{EmitContext, emit_stamp_with_policy, resolve_stamp_heading_label},
    helpers::{PlaceholderCallOptions, RowSpacingMode, ensure_placeholder_for_stamp_deferred},
    layout,
    preview::build_series_header_commands,
    stamp_text::{
        StampText, build_stamp_text_with_policy, field_visibility_for_stamp, resolve_vis,
        series_field_visibility, stamp_content_height_from_text, stamp_content_width_with_policy,
    },
};
use crate::album_globals::structs::Stamp;
use crate::album_utils::clean_text;
use crate::config::Config;
use crate::image_utils::estimate_real_dimensions;
use crate::native_pdf::stamp_style::{
    NATIVE_STAMP_PHYSICAL_DIMS_MARKER, NATIVE_STAMP_STYLE_MARKER,
};
use std::io::Write;
use std::path::Path;

struct StandardEmitParams<'a> {
    stamp: &'a Stamp,
    is_image: bool,
    image_path: &'a str,
    emit_width: f64,
    emit_height: f64,
    physical_width_mm: f64,
    physical_height_mm: f64,
    clearance_width_mm: f64,
    clearance_height_mm: f64,
    text: &'a StampText,
    heading_label: &'a str,
    sgnum: &'a str,
    show_stamp_perforation: bool,
    hide_heading_colnect_name: bool,
}

impl PageGenerationContext<'_> {
    pub(super) fn emit_series_rows(
        &mut self,
        series: &str,
        stamp_rows: &[Vec<Stamp>],
        row_texts: &[Vec<(f64, StampText)>],
        series_avg: (Option<f64>, Option<f64>),
        config: &Config,
    ) {
        let (series_avg_w_mm, series_avg_h_mm) = series_avg;
        let mut header_written = false;
        let mut header_pending: Option<PendingHeader> = None;
        let mut row_idx = 0;
        let mut cached_row_idx: Option<usize> = None;
        let mut cached_max_row_height = 0.0f64;

        while row_idx < stamp_rows.len() {
            if !header_written {
                header_pending = Some(self.prepare_series_header(
                    series,
                    stamp_rows,
                    row_idx,
                    &row_texts[row_idx],
                    config,
                ));
            }

            let stamps_in_row = &stamp_rows[row_idx];
            let prebuilt_in_row = &row_texts[row_idx];
            let max_row_height = if cached_row_idx == Some(row_idx) {
                cached_max_row_height
            } else {
                let mut m = 0.0f64;
                for (si, stamp) in stamps_in_row.iter().enumerate() {
                    let width = stamp
                        .est_width_mm
                        .unwrap_or(series_avg_w_mm.unwrap_or(self.reference_width_mm))
                        + self.extra_width_mm
                        + self.stamp_box_adjust;
                    let height = stamp
                        .est_height_mm
                        .unwrap_or(series_avg_h_mm.unwrap_or(self.reference_height_mm))
                        + self.extra_height_mm
                        + self.stamp_box_adjust;
                    let can_reuse = prebuilt_in_row.get(si).is_some_and(|(delta, _)| {
                        *delta == 0.0
                            && stamp.est_width_mm.is_some()
                            && stamp.est_height_mm.is_some()
                    });
                    let h_mm = if can_reuse {
                        stamp_content_height_from_text(
                            stamp,
                            config,
                            width,
                            height,
                            &prebuilt_in_row[si].1,
                            self.stamp_text_policy.as_ref(),
                        )
                    } else {
                        let built = build_stamp_text_with_policy(
                            stamp,
                            config,
                            width,
                            height,
                            self.stamp_text_policy.as_ref(),
                        );
                        stamp_content_height_from_text(
                            stamp,
                            config,
                            width,
                            height,
                            &built,
                            self.stamp_text_policy.as_ref(),
                        )
                    };
                    m = m.max(h_mm);
                }
                cached_row_idx = Some(row_idx);
                cached_max_row_height = m;
                m
            };
            let vertical_safety = config
                .packing_vertical_safety_mm
                .unwrap_or(self.cfg_defaults.packing_vertical_safety_mm.unwrap_or(3.0))
                as f64;
            let series_gap = if self.rows_on_page > 0 && row_idx > 0 {
                config.series_row_gap_mm.unwrap_or(0.0).max(0.0) as f64
            } else {
                0.0
            };
            let total_row_height =
                max_row_height + self.row_font_spacing + vertical_safety + series_gap;
            let row_start_es_height = config
                .row_start_es_vspace
                .unwrap_or(self.cfg_defaults.row_start_es_vspace.unwrap_or(2.0))
                as f64;
            let page_entry_row_start_es_height = if self.rows_on_page == 0 {
                row_start_es_height
            } else {
                0.0
            };
            let row_start_total_height = row_start_es_height + page_entry_row_start_es_height;
            let cfg_max_rows = config
                .max_rows_per_page
                .unwrap_or(self.cfg_defaults.max_rows_per_page.unwrap_or(5))
                as i32;

            if self.current_height + row_start_total_height + total_row_height
                > self.effective_usable
                || self.rows_on_page >= cfg_max_rows
            {
                if total_row_height > self.usable_height {
                    let _allow_single = config.allow_single_large_stamp_per_page.unwrap_or(true);
                    let _threshold = config.single_stamp_threshold_pct.unwrap_or(0.6) as f64;
                    if self.rows_on_page != 0 {
                        self.page_counter += 1;
                        let mut pc = self.page_counter;
                        let _ = layout::start_stamp_page(&mut self.output, &mut pc, config);
                        self.page_counter = pc;
                        self.current_height = 0.0;
                        header_written = false;
                        self.rows_on_page = 0;
                    }
                } else if self.rows_on_page != 0 {
                    let _ =
                        layout::start_stamp_page(&mut self.output, &mut self.page_counter, config);
                    self.current_height = 0.0;
                    header_written = false;
                    self.rows_on_page = 0;
                    continue;
                }
            }

            if let Some((pending_lines_ref, v_before, v_after)) = &header_pending {
                let conservative_buffer_cfg = config.page_fit_conservative_buffer_mm.unwrap_or(
                    self.cfg_defaults
                        .page_fit_conservative_buffer_mm
                        .unwrap_or(2.0),
                ) as f64;
                let header_block_height: f64 = pending_lines_ref.iter().map(|(_, h)| *h).sum();
                let needed_if_emitted = v_before
                    + header_block_height
                    + v_after
                    + row_start_total_height
                    + total_row_height
                    + conservative_buffer_cfg;
                if needed_if_emitted > self.usable_height {
                    if self.rows_on_page != 0 {
                        let _ = layout::start_stamp_page(
                            &mut self.output,
                            &mut self.page_counter,
                            config,
                        );
                        self.current_height = 0.0;
                        header_written = false;
                        self.rows_on_page = 0;
                    }
                } else if (self.rows_on_page > 0 || self.current_height > 0.0)
                    && self.current_height + needed_if_emitted > self.usable_height
                {
                    let _ =
                        layout::start_stamp_page(&mut self.output, &mut self.page_counter, config);
                    self.current_height = 0.0;
                    header_written = false;
                    self.rows_on_page = 0;
                    continue;
                }
            }

            if let Some((pending_lines, v_before, v_after)) = header_pending.take() {
                match layout::write_header_block(
                    &mut self.output,
                    &pending_lines,
                    v_before,
                    v_after,
                    config,
                ) {
                    Ok(h) => self.current_height += h,
                    Err(e) => log::error!("Failed to write header block: {}", e),
                }
                header_written = true;
            }

            self.emit_row_meta_diagnostics(stamps_in_row, config);

            if series_gap > 0.0
                && let Err(error) = layout::write_page_vspace(&mut self.output, series_gap)
            {
                log::error!("Failed to write series row spacing: {}", error);
            }
            if let Err(error) = writeln!(
                self.output,
                "# ROW_HEIGHT mm={:.4}",
                total_row_height + row_start_total_height - series_gap
            ) {
                log::error!("Failed to write row height measurement: {}", error);
            }
            let row_mode = if config.row_start_es_enabled.unwrap_or(true) {
                RowSpacingMode::ES
            } else {
                RowSpacingMode::FS
            };
            let _ = layout::emit_row_start(&mut self.output, row_mode, config);

            for (si, stamp) in stamps_in_row.iter().enumerate() {
                let prebuilt = prebuilt_in_row.get(si).and_then(|(delta, text)| {
                    if *delta == 0.0
                        && stamp.est_width_mm.is_some()
                        && stamp.est_height_mm.is_some()
                    {
                        Some(text)
                    } else {
                        None
                    }
                });
                self.emit_single_stamp(
                    series,
                    stamp,
                    stamps_in_row,
                    series_avg,
                    total_row_height,
                    config,
                    prebuilt,
                );
            }

            self.current_height += total_row_height + row_start_total_height;
            self.rows_on_page += 1;
            row_idx += 1;
        }
    }

    fn prepare_series_header(
        &mut self,
        series: &str,
        stamp_rows: &[Vec<Stamp>],
        row_idx: usize,
        prebuilt_in_row: &[(f64, StampText)],
        config: &Config,
    ) -> PendingHeader {
        let series_vis = series_field_visibility(stamp_rows);
        let header_font_h = (config.page_text_centre_size.unwrap_or(10.0) as f64) * 25.4 / 72.0
            + config.page_text_centre_vspace.unwrap_or(1.0) as f64;
        let first_stamp = stamp_rows.first().and_then(|row| row.first());
        let mut header_lines_vec: Vec<(String, f64)> =
            build_series_header_commands(series, first_stamp, config, &series_vis)
                .into_iter()
                .map(|cmd| (cmd, header_font_h))
                .collect();

        for (line, height) in &mut header_lines_vec {
            *height = layout::page_text_height(line, *height);
        }
        let header_block_height: f64 = header_lines_vec.iter().map(|(_, h)| *h).sum();
        let vspace_before_header = config
            .header_vspace_before_mm
            .unwrap_or(self.cfg_defaults.header_vspace_before_mm.unwrap_or(2.0))
            as f64;
        let vspace_after_header = config
            .header_vspace_after_mm
            .unwrap_or(self.cfg_defaults.header_vspace_after_mm.unwrap_or(2.0))
            as f64;

        let stamps_in_row = &stamp_rows[row_idx];
        let extra_width_mm = self.extra_width_mm;
        let extra_height_mm = self.extra_height_mm;
        let stamp_box_adjust = self.stamp_box_adjust;
        let mut max_row_height = 0.0f64;
        for (si, stamp) in stamps_in_row.iter().enumerate() {
            let width = stamp.est_width_mm.unwrap_or(self.reference_width_mm)
                + extra_width_mm
                + stamp_box_adjust;
            let height = stamp.est_height_mm.unwrap_or(self.reference_height_mm)
                + extra_height_mm
                + stamp_box_adjust;
            let h_mm = if prebuilt_in_row
                .get(si)
                .is_some_and(|(delta, _)| *delta == 0.0)
            {
                stamp_content_height_from_text(
                    stamp,
                    config,
                    width,
                    height,
                    &prebuilt_in_row[si].1,
                    self.stamp_text_policy.as_ref(),
                )
            } else {
                let built = build_stamp_text_with_policy(
                    stamp,
                    config,
                    width,
                    height,
                    self.stamp_text_policy.as_ref(),
                );
                stamp_content_height_from_text(
                    stamp,
                    config,
                    width,
                    height,
                    &built,
                    self.stamp_text_policy.as_ref(),
                )
            };
            max_row_height = max_row_height.max(h_mm);
        }
        let vertical_safety = config
            .packing_vertical_safety_mm
            .unwrap_or(self.cfg_defaults.packing_vertical_safety_mm.unwrap_or(3.0))
            as f64;
        let total_header_and_row_height = vspace_before_header
            + header_block_height
            + vspace_after_header
            + max_row_height
            + self.row_font_spacing
            + vertical_safety;
        let conservative_buffer = config.page_fit_conservative_buffer_mm.unwrap_or(
            self.cfg_defaults
                .page_fit_conservative_buffer_mm
                .unwrap_or(2.0),
        ) as f64;
        let conservative_needed = total_header_and_row_height + conservative_buffer;

        let force_new_page = should_force_new_page_before_header(
            self.rows_on_page,
            self.current_height,
            conservative_needed,
            self.usable_height,
        );
        let safe_series = clean_text(series)
            .replace('\n', " ")
            .split_whitespace()
            .collect::<Vec<&str>>()
            .join(" ")
            .replace('"', "'");
        let will_fit = self.current_height + conservative_needed <= self.usable_height;
        let _ = writeln!(
            self.output,
            "# PAGE_FIT series=\"{}\" need=\"{:.2}\" current=\"{:.2}\" usable=\"{:.2}\" will_fit=\"{}\"",
            safe_series, conservative_needed, self.current_height, self.usable_height, will_fit
        );
        if force_new_page {
            let _ = layout::start_stamp_page(&mut self.output, &mut self.page_counter, config);
            self.current_height = 0.0;
            self.rows_on_page = 0;
        }
        (header_lines_vec, vspace_before_header, vspace_after_header)
    }

    fn emit_row_meta_diagnostics(&mut self, stamps_in_row: &[Stamp], config: &Config) {
        if !config.show_stamps_per_row.unwrap_or(false) {
            return;
        }
        let mut row_w = 0.0f64;
        let margin = config.packing_horizontal_safety_mm.unwrap_or(5.0) as f64;
        let stamp_box_adjust_row = config.stamp_box_adjust.unwrap_or(0.0) as f64;
        for s in stamps_in_row {
            let est_w = s.est_width_mm.unwrap_or(self.reference_width_mm);
            let delta = style_box_delta(s);
            let emit_w = est_w + self.extra_width_mm + stamp_box_adjust_row + delta;
            let emit_h = s.est_height_mm.unwrap_or(self.reference_height_mm)
                + self.extra_height_mm
                + stamp_box_adjust_row
                + delta;
            let content_w = stamp_content_width_with_policy(
                s,
                config,
                emit_w,
                emit_h,
                self.stamp_text_policy.as_ref(),
            );
            row_w += content_w.max(emit_w) + margin;
        }
        if !stamps_in_row.is_empty() {
            row_w -= margin;
        }
        let usable_w = self.page_width
            - config.page_left_margin_mm.unwrap_or(10.0) as f64
            - config.page_right_margin_mm.unwrap_or(10.0) as f64
            - config.album_pages_spacing_h.unwrap_or(0.0) as f64
            - self.total_border;
        let extra = usable_w - row_w;
        let left_offset = if extra > 0.0 { extra / 2.0 } else { 0.0 };
        if config.show_stamps_per_row.unwrap_or(false) {
            let _ = writeln!(
                self.output,
                "# ROW_META stamps=\"{}\" row_w=\"{:.2}\" usable=\"{:.2}\" extra=\"{:.2}\" left_offset=\"{:.2}\"",
                stamps_in_row.len(),
                row_w,
                usable_w,
                extra,
                left_offset
            );
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn emit_single_stamp(
        &mut self,
        series: &str,
        stamp: &Stamp,
        stamps_in_row: &[Stamp],
        series_avg: (Option<f64>, Option<f64>),
        total_row_height: f64,
        config: &Config,
        prebuilt_text: Option<&StampText>,
    ) {
        let (series_avg_w_mm, series_avg_h_mm) = series_avg;
        let image_path = stamp.image_path.trim();
        let full_image_path =
            crate::file_utils::resolve_image_path_in_album_dir(&self.album_dir, image_path)
                .to_string_lossy()
                .to_string();

        let physical_width_mm = stamp
            .est_width_mm
            .unwrap_or(series_avg_w_mm.unwrap_or(self.reference_width_mm));
        let physical_height_mm = stamp
            .est_height_mm
            .unwrap_or(series_avg_h_mm.unwrap_or(self.reference_height_mm));
        let clearance_width_mm = self.extra_width_mm + self.stamp_box_adjust;
        let clearance_height_mm = self.extra_height_mm + self.stamp_box_adjust;
        let est_width_mm = physical_width_mm + self.extra_width_mm;
        let est_height_mm = physical_height_mm + self.extra_height_mm;
        let raw_emit_width = est_width_mm + self.stamp_box_adjust;
        let raw_emit_height = est_height_mm + self.stamp_box_adjust;
        let emit_width = raw_emit_width.max(0.1);
        let emit_height = raw_emit_height.max(0.1);
        let owned_text;
        let text: &StampText = if let Some(cached) = prebuilt_text
            && raw_emit_width >= 0.1
            && raw_emit_height >= 0.1
        {
            cached
        } else {
            owned_text = build_stamp_text_with_policy(
                stamp,
                config,
                emit_width,
                emit_height,
                self.stamp_text_policy.as_ref(),
            );
            &owned_text
        };

        let sgnum = if let Some(catalog_number) = stamp.attrs.get("catalog_number") {
            clean_text(catalog_number)
        } else if let Some(scott) = stamp.attrs.get("scott_number") {
            clean_text(scott)
        } else {
            clean_text(
                stamp
                    .attrs
                    .get("sg_number")
                    .map(|v| v.as_str())
                    .unwrap_or(""),
            )
        };

        let heading_catalog_code =
            self.resolve_heading_catalog_code(series, stamp, image_path, config);
        let stamp_vis = field_visibility_for_stamp(stamp);
        let show_stamp_catalog_numbers = resolve_vis(
            &stamp_vis,
            "catalog_numbers",
            config.include_catalog_numbers.unwrap_or(true),
        );
        let show_stamp_perforation = resolve_vis(
            &stamp_vis,
            "perforation",
            config.include_perforation.unwrap_or(true),
        );
        let hide_heading_colnect_name = !resolve_vis(&stamp_vis, "stamp_name", true);
        let heading_label = if show_stamp_catalog_numbers {
            resolve_stamp_heading_label(config, Some(heading_catalog_code.as_str()))
        } else {
            String::new()
        };

        let _ = writeln!(
            self.output,
            "# HEADING_DIAG sg=\"{}\" catalog_code=\"{}\" label=\"{}\" series=\"{}\"",
            sgnum.replace('"', "'"),
            heading_catalog_code.replace('"', "'"),
            heading_label.replace('"', "'"),
            clean_text(series).replace('"', "'")
        );

        let is_stale_placeholder = if image_path.starts_with("images/no_image_") {
            let year_str = stamp.attrs.get("year").map(String::as_str).unwrap_or("");
            let year_clean = clean_text(year_str);
            let prepass_catalog = stamp
                .attrs
                .get("scott_number")
                .or_else(|| stamp.attrs.get("sg_number"))
                .map(String::as_str)
                .unwrap_or("");
            let expected_from_sgnum =
                crate::placeholder_image::placeholder_rel_path(&sgnum, &year_clean);
            let expected_from_prepass =
                crate::placeholder_image::placeholder_rel_path(prepass_catalog, year_str);
            image_path != expected_from_sgnum && image_path != expected_from_prepass
        } else {
            false
        };

        if !image_path.is_empty() && !is_stale_placeholder && Path::new(&full_image_path).exists() {
            if self.is_us1847 {
                self.emit_us1847_stamp(emit_width, emit_height, image_path, &sgnum, text);
            } else {
                self.emit_standard_stamp(
                    config,
                    &StandardEmitParams {
                        stamp,
                        is_image: true,
                        image_path,
                        emit_width,
                        emit_height,
                        physical_width_mm,
                        physical_height_mm,
                        clearance_width_mm,
                        clearance_height_mm,
                        text,
                        heading_label: &heading_label,
                        sgnum: &sgnum,
                        show_stamp_perforation,
                        hide_heading_colnect_name,
                    },
                );
            }
        } else {
            let should_generate = image_path.is_empty()
                || !Path::new(&full_image_path).exists()
                || image_path.starts_with("images/no_image");
            let emitted_placeholder = if should_generate {
                self.try_generate_row_placeholder(series, stamp, stamps_in_row, &sgnum)
            } else {
                None
            };

            if let Some(img_rel) = emitted_placeholder {
                self.emit_standard_stamp(
                    config,
                    &StandardEmitParams {
                        stamp,
                        is_image: true,
                        image_path: &img_rel,
                        emit_width,
                        emit_height,
                        physical_width_mm,
                        physical_height_mm,
                        clearance_width_mm,
                        clearance_height_mm,
                        text,
                        heading_label: &heading_label,
                        sgnum: &sgnum,
                        show_stamp_perforation,
                        hide_heading_colnect_name,
                    },
                );
            } else {
                self.emit_standard_stamp(
                    config,
                    &StandardEmitParams {
                        stamp,
                        is_image: false,
                        image_path: "Image\\nNot\\nAvailable",
                        emit_width,
                        emit_height,
                        physical_width_mm,
                        physical_height_mm,
                        clearance_width_mm,
                        clearance_height_mm,
                        text,
                        heading_label: &heading_label,
                        sgnum: &sgnum,
                        show_stamp_perforation,
                        hide_heading_colnect_name,
                    },
                );
                let _ = writeln!(
                    self.output,
                    "# PAGE_FIT_STATE step=\"stamp_emitted\" series=\"{}\" img=\"{}\" emit_h=\"{:.2}\" current=\"{:.2}\"",
                    clean_text(series).replace('\n', " ").replace('"', "'"),
                    image_path,
                    emit_height,
                    self.current_height + total_row_height
                );
            }
        }
    }

    fn resolve_heading_catalog_code(
        &self,
        series: &str,
        stamp: &Stamp,
        image_path: &str,
        config: &Config,
    ) -> String {
        let default_code =
            crate::catalog::normalize_catalog_type(&config.effective_default_catalog_code());
        let explicit_code = stamp
            .attrs
            .get("catalog_code")
            .map(|v| crate::catalog::normalize_catalog_type(v))
            .filter(|v| !v.trim().is_empty());

        let db_catalog_code = if stamp.attrs.get("_db_catalog_code_loaded").is_some() {
            stamp
                .attrs
                .get("db_catalog_code")
                .map(|v| crate::catalog::normalize_catalog_type(v))
                .filter(|v| !v.trim().is_empty())
        } else {
            stamp
                .attrs
                .get("year")
                .and_then(|v| v.trim().parse::<i32>().ok())
                .and_then(|year| {
                    let sg_db = stamp.attrs.get("sg_number").map(|v| v.trim()).unwrap_or("");
                    if sg_db.is_empty() {
                        return None;
                    }
                    self.conn
                        .query_row(
                            "SELECT COALESCE(catalog_code, '')
                             FROM stamps
                             WHERE series = ?1
                               AND year = ?2
                               AND sg_number = ?3
                             ORDER BY CASE WHEN image_path = ?4 THEN 0 ELSE 1 END, rowid DESC
                             LIMIT 1",
                            [series, &year.to_string(), sg_db, image_path],
                            |row| row.get::<_, String>(0),
                        )
                        .ok()
                        .map(|v| crate::catalog::normalize_catalog_type(&v))
                        .filter(|v| !v.trim().is_empty())
                })
        };

        db_catalog_code.or(explicit_code).unwrap_or(default_code)
    }

    fn emit_us1847_stamp(
        &mut self,
        emit_width: f64,
        emit_height: f64,
        image_path: &str,
        sgnum: &str,
        text: &StampText,
    ) {
        let line = format!(
            "STAMP_ADD_IMG ({:.1} {:.1} \"{}\" \"\" \"\" \"\")",
            emit_width, emit_height, image_path
        );
        let _ = writeln!(
            self.output,
            "{}",
            line.replace('\r', "").replace('\n', "\\n")
        );
        let line = format!(
            "STAMP_ADD ({:.1} {:.1} \"{}\" \"HN\" \"12\" \"black\")",
            emit_width, 15.0, sgnum
        );
        let _ = writeln!(
            self.output,
            "{}",
            line.replace('\r', "").replace('\n', "\\n")
        );
        let info = format!(
            "Denomination: {}\\nDescription: {}\\nColor: {}\\nIssued: {}",
            text.raw_left, text.wrapped_desc, text.raw_color, text.raw_stamps_issued
        );
        let line = format!(
            "STAMP_ADD ({:.1} {:.1} \"{}\" \"HN\" \"8\" \"black\")",
            100.0,
            40.0,
            info.replace('\n', "\\n").replace('"', "'")
        );
        let _ = writeln!(
            self.output,
            "{}",
            line.replace('\r', "").replace('\n', "\\n")
        );
    }

    fn emit_standard_stamp(&mut self, config: &Config, params: &StandardEmitParams<'_>) {
        let sh_font = config
            .stamp_heading_font
            .clone()
            .unwrap_or_else(|| "HN".to_string());
        let sh_size = config.stamp_heading_size.unwrap_or(10.0) as i32;
        let stamp_name = if params.hide_heading_colnect_name {
            None
        } else {
            params.stamp.attrs.get("colnect_name").map(|s| s.as_str())
        };
        let heading_perforation = params
            .stamp
            .attrs
            .get("colnect_perforation")
            .or_else(|| params.stamp.attrs.get("perforation"))
            .map(|s| s.as_str());
        let ctx = EmitContext {
            emit_width: params.emit_width,
            emit_height: params.emit_height,
            image_path: params.image_path,
            left: &params.text.left,
            centre: &params.text.centre,
            right: &params.text.right,
            sh_font: &sh_font,
            sh_size,
            sh_label: params.heading_label,
            sgnum: params.sgnum,
            stamp_name,
            perforation: heading_perforation,
            include_perforation: params.show_stamp_perforation,
        };
        if let Some(style_json) = params
            .stamp
            .attrs
            .get("native_style_json")
            .filter(|v| !v.trim().is_empty())
        {
            let _ = writeln!(
                self.output,
                "{}{:.2} {:.2} {:.2} {:.2}",
                NATIVE_STAMP_PHYSICAL_DIMS_MARKER,
                params.physical_width_mm,
                params.physical_height_mm,
                params.clearance_width_mm,
                params.clearance_height_mm
            );
            let _ = writeln!(
                self.output,
                "{}{}",
                NATIVE_STAMP_STYLE_MARKER,
                style_json.trim().replace('\r', "").replace('\n', " ")
            );
        }
        let _ = emit_stamp_with_policy(
            &mut self.output,
            params.is_image,
            &ctx,
            self.stamp_text_policy.as_ref(),
        );
    }

    fn try_generate_row_placeholder(
        &mut self,
        series: &str,
        stamp: &Stamp,
        stamps_in_row: &[Stamp],
        sgnum: &str,
    ) -> Option<String> {
        let year_attr = stamp.attrs.get("year").map(|v| v.as_str()).unwrap_or("");
        let year_clean = clean_text(year_attr);
        let mut target_w_mm = stamp.est_width_mm.unwrap_or(self.reference_width_mm);
        let mut target_h_mm = stamp.est_height_mm.unwrap_or(self.reference_height_mm);

        if stamp.image_width_px.is_none() && stamp.image_height_px.is_none() {
            let self_sg = stamp
                .attrs
                .get("sg_number")
                .map(|v| v.as_str())
                .unwrap_or("");
            let mut neigh_w_sum = 0.0f64;
            let mut neigh_h_sum = 0.0f64;
            let mut neigh_count = 0u32;

            for neigh in stamps_in_row {
                let neigh_sg = neigh
                    .attrs
                    .get("sg_number")
                    .map(|v| v.as_str())
                    .unwrap_or("");
                if neigh_sg == self_sg {
                    continue;
                }
                if let (Some(nw_px), Some(nh_px)) = (neigh.image_width_px, neigh.image_height_px) {
                    let mut nh = (nh_px as f64) * (self.mm_per_pixel_h as f64);
                    if self.fit_box && nh > self.target_stamp_height_mm {
                        nh = self.target_stamp_height_mm;
                    }
                    let nw = (nw_px as f64) * (self.mm_per_pixel_w as f64);
                    neigh_w_sum += nw;
                    neigh_h_sum += nh;
                    neigh_count += 1;
                } else {
                    let neigh_img = neigh.image_path.trim();
                    let neigh_full = crate::file_utils::resolve_image_path_in_album_dir(
                        &self.album_dir,
                        neigh_img,
                    )
                    .to_string_lossy()
                    .to_string();
                    if let Some((wmm, hmm)) = estimate_real_dimensions(
                        &neigh_full,
                        self.mm_per_pixel_w,
                        self.mm_per_pixel_h,
                    ) {
                        let mut nh = hmm as f64;
                        if self.fit_box && nh > self.target_stamp_height_mm {
                            nh = self.target_stamp_height_mm;
                        }
                        neigh_w_sum += wmm as f64;
                        neigh_h_sum += nh;
                        neigh_count += 1;
                    }
                }
            }
            if neigh_count > 0 {
                target_w_mm = neigh_w_sum / (neigh_count as f64);
                target_h_mm = neigh_h_sum / (neigh_count as f64);
            }
        }

        let ph_call_opts = PlaceholderCallOptions {
            album_name: self.album_name,
            series_name: Some(series),
            catalog_number: sgnum,
            year: &year_clean,
            target_w_mm: Some(target_w_mm),
            target_h_mm: Some(target_h_mm),
            mm_per_pixel_w: Some(self.mm_per_pixel_w),
            mm_per_pixel_h: Some(self.mm_per_pixel_h),
        };
        let always_overwrite = self.config.placeholder_always_overwrite.unwrap_or(false);
        ensure_placeholder_for_stamp_deferred(
            &ph_call_opts,
            Some(&mut self.output),
            always_overwrite,
        )
        .map(|(rel_path, px_w, px_h)| {
            if px_w > 0 && px_h > 0 {
                self.pending_image_dim_updates.push((
                    series.to_string(),
                    sgnum.to_string(),
                    px_w,
                    px_h,
                ));
            }
            rel_path
        })
    }
}
