//! Per-series processing on `PageGenerationContext`: sorting, size pre-pass,
//! commemorative routing, deduplication, row partitioning, and anchored text blocks.

use super::PageGenerationContext;
use crate::album_globals::commemorative_generator;
use crate::album_globals::generator::{
    commemorative_layout,
    dedupe::{is_real_image_path, json_escape, stamp_date_key, stamp_dedupe_fingerprints},
    helpers::{
        PlaceholderCallOptions, StampDiag, emit_stamp_diag,
        ensure_placeholder_for_stamp_and_update_db,
    },
    layout,
    sorting::sort_stamps_by_mode,
    stamp_text::{stamp_content_height_with_policy, stamp_content_width_with_policy},
};
use crate::album_globals::structs::Stamp;
use crate::config::Config;
use crate::db_utils::text_blocks::{
    AlbumTextBlock, emit_text_block_for_album, estimate_inline_text_block_height_mm,
};
use crate::image_utils::estimate_real_dimensions;
use std::path::Path;

pub(super) fn style_box_delta(s: &Stamp) -> f64 {
    s.attrs
        .get("native_style_json")
        .map(|j| crate::native_pdf::stamp_style::box_size_adjust_from_json(j).max(0.0))
        .unwrap_or(0.0)
}

fn is_auto_expand(s: &Stamp) -> bool {
    s.attrs
        .get("native_style_json")
        .is_some_and(|j| crate::native_pdf::stamp_style::auto_expand_from_json(j))
}

impl PageGenerationContext<'_> {
    pub(super) fn process_series(&mut self, series: &str, mut stamps_vec: Vec<Stamp>) {
        // Re-sort stamps according to configured or requested sort order.
        let effective_sort_mode = self
            .config
            .stamp_sort_order
            .as_deref()
            .or(self
                .config
                .review_ui
                .as_ref()
                .and_then(|r| r.default_sort_mode.as_deref()))
            .unwrap_or("year_series_date_catalog");
        sort_stamps_by_mode(&mut stamps_vec, effective_sort_mode);

        let series_avg = self.prepass_estimate_and_placeholders(series, &mut stamps_vec);

        // COMMEMORATIVE SEPARATION: Check if this series has commemoratives and route accordingly
        let (commemorative_stamps, regular_stamps): (Vec<Stamp>, Vec<Stamp>) =
            stamps_vec.into_iter().partition(|stamp| {
                commemorative_layout::is_commemorative(stamp, self.passed_start_year)
            });

        if !commemorative_stamps.is_empty() {
            self.emit_commemorative_subset(commemorative_stamps);
            if regular_stamps.is_empty() {
                return;
            }
        }

        let deduped_regular_stamps = self.dedupe_regular_stamps(series, regular_stamps);
        let (series_config, stamp_rows) =
            self.partition_and_widen_series_rows(&deduped_regular_stamps);

        let series_first_year = stamp_rows
            .first()
            .and_then(|r| r.first())
            .and_then(|s| s.attrs.get("year"))
            .and_then(|y| y.trim().parse::<i32>().ok());
        self.emit_year_anchored_standalone_blocks(series_first_year, &series_config);

        if !stamp_rows.is_empty() {
            self.emit_series_anchored_blocks(series, true, &series_config);
        }

        self.emit_series_rows(series, &stamp_rows, series_avg, &series_config);

        if !stamp_rows.is_empty() {
            self.emit_series_anchored_blocks(series, false, &series_config);
        }
    }

    fn prepass_estimate_and_placeholders(
        &mut self,
        series: &str,
        stamps_vec: &mut [Stamp],
    ) -> (Option<f64>, Option<f64>) {
        let mut series_widths_mm: Vec<f64> = Vec::new();
        let mut series_heights_mm: Vec<f64> = Vec::new();
        for stamp in stamps_vec.iter() {
            let image_path = stamp.image_path.trim();
            let full_image_path =
                crate::file_utils::resolve_image_path_in_album_dir(&self.album_dir, image_path)
                    .to_string_lossy()
                    .to_string();
            if let (Some(w_px), Some(h_px)) = (stamp.image_width_px, stamp.image_height_px) {
                series_widths_mm.push((w_px as f64) * (self.mm_per_pixel_w as f64));
                series_heights_mm.push((h_px as f64) * (self.mm_per_pixel_h as f64));
            } else if let Some((w_mm, h_mm)) =
                estimate_real_dimensions(&full_image_path, self.mm_per_pixel_w, self.mm_per_pixel_h)
            {
                series_widths_mm.push(w_mm as f64);
                series_heights_mm.push(h_mm as f64);
            }
        }
        let series_avg_w_mm = if !series_widths_mm.is_empty() {
            Some(series_widths_mm.iter().sum::<f64>() / series_widths_mm.len() as f64)
        } else {
            None
        };
        let series_avg_h_mm = if !series_heights_mm.is_empty() {
            Some(series_heights_mm.iter().sum::<f64>() / series_heights_mm.len() as f64)
        } else {
            None
        };

        for s in stamps_vec.iter_mut() {
            let colnect_w = s
                .attrs
                .get("colnect_width_mm")
                .and_then(|w| w.parse::<f64>().ok());
            let colnect_h = s
                .attrs
                .get("colnect_height_mm")
                .and_then(|h| h.parse::<f64>().ok());

            let est_source: &str;
            if let (Some(w_mm), Some(h_mm)) = (colnect_w, colnect_h) {
                s.est_width_mm = Some(w_mm);
                s.est_height_mm = Some(h_mm);
                est_source = "colnect";
            } else {
                let image_path = s.image_path.trim();
                let full_image_path =
                    crate::file_utils::resolve_image_path_in_album_dir(&self.album_dir, image_path)
                        .to_string_lossy()
                        .to_string();
                if let (Some(w_px), Some(h_px)) = (s.image_width_px, s.image_height_px) {
                    let mut w_mm = (w_px as f64) * (self.mm_per_pixel_w as f64);
                    let mut h_mm = (h_px as f64) * (self.mm_per_pixel_h as f64);
                    if self.fit_box && h_mm > self.target_stamp_height_mm {
                        let scale = self.target_stamp_height_mm / h_mm;
                        w_mm *= scale;
                        h_mm *= scale;
                    }
                    s.est_width_mm = Some(w_mm);
                    s.est_height_mm = Some(h_mm);
                    est_source = "db_pixels";
                } else if let Some((w_mm, h_mm)) = estimate_real_dimensions(
                    &full_image_path,
                    self.mm_per_pixel_w,
                    self.mm_per_pixel_h,
                ) {
                    let mut w = w_mm as f64;
                    let mut h = h_mm as f64;
                    if self.fit_box && h > self.target_stamp_height_mm {
                        let scale = self.target_stamp_height_mm / h;
                        w *= scale;
                        h *= scale;
                    }
                    s.est_width_mm = Some(w);
                    s.est_height_mm = Some(h);
                    est_source = "image_estimate";
                } else if let (Some(avg_w), Some(avg_h)) = (series_avg_w_mm, series_avg_h_mm) {
                    s.est_width_mm = Some(avg_w);
                    s.est_height_mm = Some(avg_h);
                    est_source = "series_average";
                } else {
                    s.est_width_mm = Some(self.reference_width_mm);
                    s.est_height_mm = Some(self.reference_height_mm);
                    est_source = "reference";
                }
            }

            let diag_sg = s
                .attrs
                .get("sg_number")
                .map(|v| v.as_str())
                .unwrap_or("")
                .replace('"', "'");
            let diag_img_path = s.image_path.replace('"', "'");
            let diag_w_mm = s.est_width_mm.unwrap_or(self.reference_width_mm);
            let diag_h_mm = s.est_height_mm.unwrap_or(self.reference_height_mm);
            let diag_px_w = s.image_width_px.unwrap_or(0);
            let diag_px_h = s.image_height_px.unwrap_or(0);
            let _ = emit_stamp_diag(
                &mut self.output,
                &StampDiag {
                    sg: &diag_sg,
                    source: est_source,
                    est_w_mm: diag_w_mm,
                    est_h_mm: diag_h_mm,
                    px_w: diag_px_w,
                    px_h: diag_px_h,
                    img: &diag_img_path,
                },
            );

            let image_path = s.image_path.trim();
            let full_image_path =
                crate::file_utils::resolve_image_path_in_album_dir(&self.album_dir, image_path)
                    .to_string_lossy()
                    .to_string();
            if s.image_width_px.is_none()
                && (image_path.is_empty() || !Path::new(&full_image_path).exists())
            {
                let base_w = s.est_width_mm.unwrap_or(self.reference_width_mm);
                let base_h = s.est_height_mm.unwrap_or(self.reference_height_mm);
                let catalog_num = s
                    .attrs
                    .get("scott_number")
                    .or_else(|| s.attrs.get("sg_number"))
                    .map(|v| v.as_str())
                    .unwrap_or("");
                let year_str = s.attrs.get("year").map(|v| v.as_str()).unwrap_or("");
                let ph_opts = PlaceholderCallOptions {
                    album_name: self.album_name,
                    series_name: Some(series),
                    catalog_number: catalog_num,
                    year: year_str,
                    target_w_mm: Some(base_w),
                    target_h_mm: Some(base_h),
                    mm_per_pixel_w: Some(self.mm_per_pixel_w),
                    mm_per_pixel_h: Some(self.mm_per_pixel_h),
                };
                if let Some((rel, px_w, px_h)) = ensure_placeholder_for_stamp_and_update_db(
                    self.conn,
                    &ph_opts,
                    Some(&mut self.output),
                ) {
                    s.image_path = rel;
                    s.image_width_px = Some(px_w);
                    s.image_height_px = Some(px_h);
                }
            }
        }

        (series_avg_w_mm, series_avg_h_mm)
    }

    fn emit_commemorative_subset(&mut self, commemorative_stamps: Vec<Stamp>) {
        let year = self.passed_start_year.unwrap_or_else(|| {
            commemorative_stamps
                .first()
                .and_then(|s| s.attrs.get("year").and_then(|y| y.parse::<i32>().ok()))
                .unwrap_or(1955)
        });
        let (special_stamps, regular_commemoratives): (Vec<Stamp>, Vec<Stamp>) =
            commemorative_stamps
                .into_iter()
                .partition(commemorative_generator::is_special_stamp);

        let has_commemoratives = !regular_commemoratives.is_empty() || !special_stamps.is_empty();
        if !regular_commemoratives.is_empty() {
            let _ = commemorative_generator::emit_commemorative_pages(
                &mut self.output,
                &regular_commemoratives,
            );
            self.page_counter += 1;
        }
        if !special_stamps.is_empty() {
            let _ = commemorative_generator::emit_special_stamps_page(
                &mut self.output,
                &special_stamps,
            );
            self.page_counter += 1;
        }
        if has_commemoratives && self.allow_legacy_us_commemorative_summary {
            let all_commemoratives: Vec<Stamp> = [regular_commemoratives, special_stamps].concat();
            let _ = commemorative_generator::emit_summary_page(
                &mut self.output,
                year,
                &all_commemoratives,
            );
            self.page_counter += 1;
        }
    }

    fn dedupe_regular_stamps(&mut self, series: &str, regular_stamps: Vec<Stamp>) -> Vec<Stamp> {
        let mut deduped: Vec<Stamp> = Vec::new();
        for stamp in regular_stamps {
            let fps = stamp_dedupe_fingerprints(&stamp);
            let has_real_image = is_real_image_path(&stamp.image_path);
            let mut matched_fp: Option<String> = None;
            let mut seen_had_real = false;

            for fp in fps.iter() {
                if let Some(prev_has_real) = self.seen_stamp_fingerprints.get(fp) {
                    matched_fp = Some(fp.clone());
                    seen_had_real = *prev_has_real;
                    break;
                }
            }

            let drop_duplicate = if matched_fp.is_some() {
                (seen_had_real && !has_real_image) || (!seen_had_real && !has_real_image)
            } else {
                false
            };

            if drop_duplicate {
                self.dedupe_dropped += 1;
                let sg = stamp
                    .attrs
                    .get("sg_number")
                    .map(|s| s.as_str())
                    .unwrap_or("");
                let den = stamp
                    .attrs
                    .get("denomination")
                    .map(|s| s.as_str())
                    .unwrap_or("");
                let iss = stamp
                    .attrs
                    .get("stamps_issued")
                    .map(|s| s.as_str())
                    .unwrap_or("");
                let date = stamp_date_key(&stamp);
                let fp = matched_fp.unwrap_or_default();
                self.dedupe_audit.push(format!(
                    "{{\"event\":\"dedupe_drop\",\"series\":\"{}\",\"sg\":\"{}\",\"denomination\":\"{}\",\"stamps_issued\":\"{}\",\"date\":\"{}\",\"fingerprint\":\"{}\",\"reason\":\"duplicate_no_image\",\"image_path\":\"{}\"}}",
                    json_escape(series),
                    json_escape(sg),
                    json_escape(den),
                    json_escape(iss),
                    json_escape(&date),
                    json_escape(&fp),
                    json_escape(&stamp.image_path)
                ));
                continue;
            }

            for fp in fps {
                self.seen_stamp_fingerprints
                    .entry(fp)
                    .and_modify(|v| *v = *v || has_real_image)
                    .or_insert(has_real_image);
            }
            deduped.push(stamp);
        }
        deduped
    }

    fn effective_max_stamps_per_row(&self) -> usize {
        let detail_layout = self
            .config
            .stamp_detail_layout
            .as_deref()
            .unwrap_or("inline");
        let configured_max = self.config.max_stamps_per_row.unwrap_or(5) as usize;
        let field_count = if self.config.colnect_details_enabled() {
            self.config.effective_colnect_detail_field_set().len()
        } else {
            0
        };
        if detail_layout == "inline" {
            if field_count >= 12 {
                configured_max.min(2)
            } else if field_count >= 8 {
                configured_max.min(3)
            } else {
                configured_max.min(4)
            }
        } else {
            configured_max
        }
    }

    fn partition_into_rows(
        &self,
        stamps: &[Stamp],
        cfg: &Config,
        max_stamps_per_row: usize,
        margin: f64,
        usable_width: f64,
    ) -> (Vec<Vec<Stamp>>, bool) {
        let mut rows: Vec<Vec<Stamp>> = Vec::new();
        let mut cur_row: Vec<Stamp> = Vec::new();
        for stamp in stamps {
            if is_auto_expand(stamp) {
                if !cur_row.is_empty() {
                    rows.push(cur_row);
                    cur_row = Vec::new();
                }
                rows.push(vec![stamp.clone()]);
                continue;
            }
            let est_width_mm = stamp.est_width_mm.unwrap_or(self.reference_width_mm);
            let row_width: f64 = cur_row
                .iter()
                .map(|s| {
                    let est_w = s.est_width_mm.unwrap_or(self.reference_width_mm);
                    let delta = style_box_delta(s);
                    let emit_w = est_w + self.extra_width_mm + self.stamp_box_adjust + delta;
                    let emit_h = s.est_height_mm.unwrap_or(self.reference_height_mm)
                        + self.extra_height_mm
                        + self.stamp_box_adjust
                        + delta;
                    let content_w = stamp_content_width_with_policy(
                        s,
                        cfg,
                        emit_w,
                        emit_h,
                        self.stamp_text_policy.as_ref(),
                    );
                    content_w.max(emit_w) + margin
                })
                .sum();
            let delta = style_box_delta(stamp);
            let emit_w = est_width_mm + self.extra_width_mm + self.stamp_box_adjust + delta;
            let emit_h = stamp.est_height_mm.unwrap_or(self.reference_height_mm)
                + self.extra_height_mm
                + self.stamp_box_adjust
                + delta;
            let content_w = stamp_content_width_with_policy(
                stamp,
                cfg,
                emit_w,
                emit_h,
                self.stamp_text_policy.as_ref(),
            );
            let new_stamp_footprint = content_w.max(emit_w);
            let new_stamp_total = new_stamp_footprint + margin;
            if cur_row.len() >= max_stamps_per_row
                || (!cur_row.is_empty() && (row_width + new_stamp_total - margin > usable_width))
            {
                if !cur_row.is_empty() {
                    rows.push(cur_row);
                }
                cur_row = Vec::new();
            }
            cur_row.push(stamp.clone());
        }
        if !cur_row.is_empty() {
            rows.push(cur_row);
        }
        let mut all_fit = true;
        for r in &rows {
            let mut rw = 0.0;
            for s in r {
                let delta = style_box_delta(s);
                let emit_w = s.est_width_mm.unwrap_or(self.reference_width_mm)
                    + self.extra_width_mm
                    + self.stamp_box_adjust
                    + delta;
                let emit_h = s.est_height_mm.unwrap_or(self.reference_height_mm)
                    + self.extra_height_mm
                    + self.stamp_box_adjust
                    + delta;
                let cw = stamp_content_width_with_policy(
                    s,
                    cfg,
                    emit_w,
                    emit_h,
                    self.stamp_text_policy.as_ref(),
                );
                rw += cw.max(emit_w) + margin;
            }
            if rw - margin > usable_width {
                all_fit = false;
            }
        }
        (rows, all_fit)
    }

    fn calc_series_total_h(&self, rows: &[Vec<Stamp>], cfg: &Config) -> f64 {
        let mut total_h = 25.0;
        let vertical_safety = cfg
            .packing_vertical_safety_mm
            .unwrap_or(self.cfg_defaults.packing_vertical_safety_mm.unwrap_or(3.0))
            as f64;
        let row_start_es_h =
            cfg.row_start_es_vspace
                .unwrap_or(self.cfg_defaults.row_start_es_vspace.unwrap_or(2.0)) as f64;
        for (idx, r) in rows.iter().enumerate() {
            let mut max_rh = 0.0f64;
            for s in r {
                let delta = style_box_delta(s);
                let w = s.est_width_mm.unwrap_or(self.reference_width_mm)
                    + self.extra_width_mm
                    + self.stamp_box_adjust
                    + delta;
                let h = s.est_height_mm.unwrap_or(self.reference_height_mm)
                    + self.extra_height_mm
                    + self.stamp_box_adjust
                    + delta;
                max_rh = max_rh.max(stamp_content_height_with_policy(
                    s,
                    cfg,
                    w,
                    h,
                    self.stamp_text_policy.as_ref(),
                ));
            }
            let gap = if idx > 0 {
                cfg.series_row_gap_mm.unwrap_or(0.0).max(0.0) as f64
            } else {
                0.0
            };
            total_h += max_rh + self.row_font_spacing + vertical_safety + gap + row_start_es_h;
        }
        total_h
    }

    fn partition_and_widen_series_rows(&self, stamps: &[Stamp]) -> (Config, Vec<Vec<Stamp>>) {
        let mut series_config = self.config.clone();
        let keep_together = series_config
            .keep_series_together_widen_captions
            .unwrap_or(true);
        let max_stamps_per_row = self.effective_max_stamps_per_row();
        let margin = series_config.packing_horizontal_safety_mm.unwrap_or(5.0) as f64;
        let page_width = series_config.album_page_width_mm.unwrap_or(216.0) as f64;
        let left_margin = series_config.page_left_margin_mm.unwrap_or(10.0) as f64;
        let right_margin = series_config.page_right_margin_mm.unwrap_or(10.0) as f64;
        let pages_spacing_h = series_config.album_pages_spacing_h.unwrap_or(0.0) as f64;
        let usable_width =
            page_width - left_margin - right_margin - pages_spacing_h - self.total_border;

        let (mut stamp_rows, _) = self.partition_into_rows(
            stamps,
            &series_config,
            max_stamps_per_row,
            margin,
            usable_width,
        );
        if keep_together && self.stamp_text_policy.is_none() && stamp_rows.len() > 1 {
            let initial_h = self.calc_series_total_h(&stamp_rows, &series_config);
            if initial_h > self.effective_usable {
                let base_w = series_config.stamp_caption_max_width_mm.unwrap_or(45.0) as f64;
                for candidate_w in [50.0, 55.0, 60.0, 65.0, 70.0] {
                    if candidate_w <= base_w {
                        continue;
                    }
                    let mut trial_cfg = series_config.clone();
                    trial_cfg.stamp_caption_max_width_mm = Some(candidate_w as f32);
                    let (widened_rows, fits_width) = self.partition_into_rows(
                        stamps,
                        &trial_cfg,
                        max_stamps_per_row,
                        margin,
                        usable_width,
                    );
                    if fits_width && widened_rows.len() <= stamp_rows.len() {
                        let widened_h = self.calc_series_total_h(&widened_rows, &trial_cfg);
                        if widened_h <= self.effective_usable {
                            series_config.stamp_caption_max_width_mm = Some(candidate_w as f32);
                            stamp_rows = widened_rows;
                            break;
                        }
                    }
                }
            }
        }
        (series_config, stamp_rows)
    }

    fn emit_year_anchored_standalone_blocks(
        &mut self,
        series_first_year: Option<i32>,
        series_cfg: &Config,
    ) {
        let Some(sy) = series_first_year else {
            return;
        };
        for (target_yr, block, emitted) in &mut self.text_blocks.standalone_by_year {
            if !*emitted && target_yr.is_some_and(|ty| ty <= sy) {
                let needs_break = self.rows_on_page > 0 || self.current_height > 0.0;
                if emit_text_block_for_album(&mut self.output, block, needs_break).is_ok() {
                    if needs_break {
                        self.page_counter += 1;
                    }
                    *emitted = true;
                    if block.page_break_after {
                        let _ = layout::start_stamp_page(
                            &mut self.output,
                            &mut self.page_counter,
                            series_cfg,
                        );
                        self.current_height = 0.0;
                        self.rows_on_page = 0;
                    } else {
                        self.current_height += estimate_inline_text_block_height_mm(block);
                    }
                }
            }
        }
    }

    fn emit_series_anchored_blocks(&mut self, series: &str, is_above: bool, series_cfg: &Config) {
        let matching: Vec<AlbumTextBlock> = if is_above {
            &self.text_blocks.series_above_blocks
        } else {
            &self.text_blocks.series_below_blocks
        }
        .iter()
        .filter(|b| b.anchor_key.trim().eq_ignore_ascii_case(series.trim()))
        .cloned()
        .collect();

        for block in &matching {
            if block.page_break_before && (self.rows_on_page > 0 || self.current_height > 0.0) {
                let _ =
                    layout::start_stamp_page(&mut self.output, &mut self.page_counter, series_cfg);
                self.current_height = 0.0;
                self.rows_on_page = 0;
            }
            if emit_text_block_for_album(&mut self.output, block, false).is_ok() {
                if block.page_break_after {
                    let _ = layout::start_stamp_page(
                        &mut self.output,
                        &mut self.page_counter,
                        series_cfg,
                    );
                    self.current_height = 0.0;
                    self.rows_on_page = 0;
                } else {
                    self.current_height += estimate_inline_text_block_height_mm(block);
                }
            }
        }
    }
}
