//! Album page generation orchestration (`PageGenerationContext`).
//!
//! Coordinates global header writing, collector text-block placement, per-series
//! layout and emission (`series`, `row_emit`), vertical centering post-processing,
//! atomic temp-file promotion, and deduplication audit persistence.

mod row_emit;
mod series;

use super::dedupe::json_escape;
use super::stamp_text::load_effective_stamp_text_policy;
use crate::album_globals::globals::{compute_usable_height, write_globals};
use crate::album_globals::selection::PreparedPdfStamps;
use crate::config::{Config, load_effective_config};
use crate::db_utils::text_blocks::{
    AlbumTextBlock, emit_text_block_for_album, list_enabled_text_blocks,
};
use crate::image_utils::calc_mm_per_pixel_embedded;
use crate::native_pdf::stamp_text::StampTextPolicy;
use chrono::Datelike;
use log::{error, info, warn};
use rusqlite::Connection;
use std::collections::HashMap;
use std::fs::{self, File};
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};

/// Buffered header: (lines with heights, vspace_before, vspace_after).
pub(super) type PendingHeader = (Vec<(String, f64)>, f64, f64);

pub(super) struct TextBlockBuckets {
    pub(super) standalone_before_stamps: Vec<AlbumTextBlock>,
    pub(super) standalone_by_year: Vec<(Option<i32>, AlbumTextBlock, bool)>,
    pub(super) series_above_blocks: Vec<AlbumTextBlock>,
    pub(super) series_below_blocks: Vec<AlbumTextBlock>,
    pub(super) appendix_blocks: Vec<AlbumTextBlock>,
}

impl TextBlockBuckets {
    fn load(conn: &Connection) -> Self {
        let enabled = list_enabled_text_blocks(conn, None).unwrap_or_default();
        let mut standalone_before_stamps = Vec::new();
        let mut standalone_by_year = Vec::new();
        let mut series_above_blocks = Vec::new();
        let mut series_below_blocks = Vec::new();
        let mut appendix_blocks = Vec::new();
        for tb in enabled {
            match tb.anchor_type.trim() {
                "standalone_page" => {
                    let key = tb.anchor_key.trim();
                    if key.is_empty() {
                        standalone_before_stamps.push(tb);
                    } else {
                        let parsed_yr = key.parse::<i32>().ok();
                        standalone_by_year.push((parsed_yr, tb, false));
                    }
                }
                "series_above" => series_above_blocks.push(tb),
                "series_below" => series_below_blocks.push(tb),
                "appendix" => appendix_blocks.push(tb),
                _ => {}
            }
        }
        Self {
            standalone_before_stamps,
            standalone_by_year,
            series_above_blocks,
            series_below_blocks,
            appendix_blocks,
        }
    }
}

/// Encapsulates all state and configuration shared across series/row generation.
pub(super) struct PageGenerationContext<'a> {
    pub(super) conn: &'a Connection,
    pub(super) album_name: &'a str,
    pub(super) album_dir: PathBuf,
    pub(super) passed_start_year: Option<i32>,
    pub(super) config: Config,
    pub(super) cfg_defaults: Config,
    pub(super) stamp_text_policy: Option<StampTextPolicy>,
    pub(super) is_us1847: bool,
    pub(super) allow_legacy_us_commemorative_summary: bool,

    pub(super) target_stamp_height_mm: f64,
    pub(super) row_font_spacing: f64,
    pub(super) reference_width_mm: f64,
    pub(super) reference_height_mm: f64,
    pub(super) mm_per_pixel_w: f32,
    pub(super) mm_per_pixel_h: f32,
    pub(super) fit_box: bool,

    pub(super) usable_height: f64,
    pub(super) effective_usable: f64,
    pub(super) page_width: f64,
    pub(super) total_border: f64,
    pub(super) extra_width_mm: f64,
    pub(super) extra_height_mm: f64,
    pub(super) stamp_box_adjust: f64,

    pub(super) output: BufWriter<File>,
    pub(super) page_counter: usize,
    pub(super) current_height: f64,
    pub(super) rows_on_page: i32,
    pub(super) seen_stamp_fingerprints: HashMap<String, bool>,
    pub(super) dedupe_audit: Vec<String>,
    pub(super) dedupe_dropped: usize,
    pub(super) pending_image_dim_updates: Vec<(String, String, i32, i32)>,
    pub(super) text_blocks: TextBlockBuckets,
}

pub(super) fn should_force_new_page_before_header(
    rows_on_page: i32,
    current_height: f64,
    conservative_needed: f64,
    usable_height: f64,
) -> bool {
    (rows_on_page > 0 || current_height > 0.0)
        && (current_height + conservative_needed > usable_height)
}

fn detect_us_album_flags(conn: &Connection, album_name: &str) -> (bool, bool) {
    let is_us1847 = conn
        .query_row(
            "SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name='us1847_series'",
            [],
            |r| r.get::<_, i64>(0),
        )
        .unwrap_or(0)
        > 0
        && conn
            .query_row("SELECT COUNT(*) FROM us1847_series", [], |r| {
                r.get::<_, i64>(0)
            })
            .unwrap_or(0)
            > 0;

    // The commemorative summary page includes US-specific collecting notes.
    // Keep it limited to US albums so non-US albums (for example Switzerland)
    // do not get legacy US summary content injected.
    let normalized_album_name = album_name
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .collect::<String>()
        .to_ascii_lowercase();
    let album_name_suggests_us = matches!(
        normalized_album_name.as_str(),
        "us" | "usa" | "unitedstates" | "unitedstatesofamerica"
    );
    let country_hint_suggests_us = conn
        .query_row(
            "SELECT LOWER(TRIM(country)) FROM stamps WHERE TRIM(COALESCE(country, '')) != '' LIMIT 1",
            [],
            |r| r.get::<_, String>(0),
        )
        .map(|country| country == "us" || country == "usa" || country.contains("united states"))
        .unwrap_or(false);
    (
        is_us1847,
        album_name_suggests_us || country_hint_suggests_us,
    )
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum AlbumOutputFormat {
    LegacyTxt,
    StampAlbumOnly,
}

fn resolve_output_paths(
    conn: &Connection,
    album_name: &str,
    passed_start_year: Option<i32>,
    passed_end_year: Option<i32>,
    output_format: AlbumOutputFormat,
) -> (PathBuf, PathBuf, PathBuf) {
    let album_dir = crate::file_utils::resolve_album_dir(album_name);
    if let Err(e) = fs::create_dir_all(&album_dir) {
        warn!(
            "Failed to create album directory {}: {}",
            album_dir.display(),
            e
        );
    }
    let db_min_year = conn
        .query_row("SELECT MIN(year) FROM stamps", [], |r| {
            r.get::<_, Option<i32>>(0)
        })
        .ok()
        .flatten();
    let db_max_year = conn
        .query_row("SELECT MAX(year) FROM stamps", [], |r| {
            r.get::<_, Option<i32>>(0)
        })
        .ok()
        .flatten();
    let current_year = chrono::Utc::now().year();

    let effective_start: Option<i32> = if let Some(s) = passed_start_year {
        if s > 0 { Some(s) } else { None }
    } else {
        db_min_year
    };
    let effective_end: Option<i32> = if let Some(e) = passed_end_year {
        if e < 9999 { Some(e) } else { None }
    } else {
        db_max_year
    };

    let final_start = match (effective_start, effective_end) {
        (Some(s), Some(e)) => Some((s, e)),
        (Some(s), None) => Some((s, db_max_year.unwrap_or(current_year))),
        (None, Some(e)) => Some((db_min_year.unwrap_or(current_year), e)),
        (None, None) => None,
    };

    let ext = match output_format {
        AlbumOutputFormat::LegacyTxt => "txt",
        AlbumOutputFormat::StampAlbumOnly => "stampalbum",
    };
    let filename = if let Some((s, e)) = final_start {
        if s > 0 && e < 9999 && s <= e {
            format!("{}-{}-{}.{}", album_name.replace(' ', "-"), s, e, ext)
        } else {
            format!("{}.{}", album_name.replace(' ', "-"), ext)
        }
    } else {
        format!("{}.{}", album_name.replace(' ', "-"), ext)
    };
    let output_path = album_dir.join(filename);
    let tmp_name = format!(
        "{}.tmp",
        output_path
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("out")
    );
    let tmp_path = output_path.with_file_name(tmp_name);
    (album_dir, output_path, tmp_path)
}

#[allow(clippy::too_many_arguments)]
fn write_computed_values_advisory(
    conn: &Connection,
    album_dir: &Path,
    config: &Config,
    cfg_defaults: &Config,
    page_width: f64,
    total_border: f64,
    mm_per_pixel_w: f32,
    reference_width_mm: f64,
    extra_width_mm: f64,
    stamp_box_adjust: f64,
) {
    let left_margin = config
        .page_left_margin_mm
        .unwrap_or(cfg_defaults.page_left_margin_mm.unwrap_or(10.0)) as f64;
    let right_margin = config
        .page_right_margin_mm
        .unwrap_or(cfg_defaults.page_right_margin_mm.unwrap_or(10.0)) as f64;
    let pages_spacing_h = config
        .album_pages_spacing_h
        .unwrap_or(cfg_defaults.album_pages_spacing_h.unwrap_or(0.0))
        as f64;
    let usable_width_global =
        page_width - left_margin - right_margin - pages_spacing_h - total_border;
    let avg_w_mm: f64 = match conn.query_row("SELECT AVG(image_width_px) FROM stamps", [], |r| {
        r.get::<_, Option<f64>>(0)
    }) {
        Ok(opt_px) => opt_px
            .map(|px| px * (mm_per_pixel_w as f64))
            .unwrap_or(reference_width_mm),
        Err(_) => reference_width_mm,
    };
    let avg_emit_w_mm = avg_w_mm + extra_width_mm + stamp_box_adjust;
    let packing_h = config
        .packing_horizontal_safety_mm
        .unwrap_or(cfg_defaults.packing_horizontal_safety_mm.unwrap_or(5.0))
        as f64;
    let mut computed_stamps = (usable_width_global / (avg_emit_w_mm + packing_h)).floor() as i32;
    if computed_stamps < 1 {
        computed_stamps = 1;
    }
    if let Some(cap) = config.max_stamps_per_row {
        let cap_i = cap as i32;
        if computed_stamps > cap_i {
            computed_stamps = cap_i;
        }
    }
    if fs::create_dir_all(album_dir).is_ok() {
        let computed_path = album_dir.join("computed_values.toml");
        let computed_txt = format!(
            "# Auto-generated computed values for album\ncomputed_stamps_per_row = {}\naverage_emit_width_mm = {:.2}\n# usable_width_mm = {:.2}\n",
            computed_stamps, avg_emit_w_mm, usable_width_global
        );
        if let Err(e) = fs::write(&computed_path, computed_txt) {
            warn!(
                "Failed to write computed values to {}: {}",
                computed_path.display(),
                e
            );
        } else {
            info!("Wrote computed values to {}", computed_path.display());
        }
    }
}

fn flush_pending_image_dim_updates(
    conn: &Connection,
    album_name: &str,
    updates: &[(String, String, i32, i32)],
) {
    if updates.is_empty() {
        return;
    }
    let in_sp = conn
        .execute_batch("SAVEPOINT batch_placeholder_dims")
        .is_ok();
    for (series, catalog_num, px_w, px_h) in updates {
        if let Err(e) = crate::db_utils::update_image_dimensions(
            conn,
            album_name,
            series,
            catalog_num,
            Some(*px_w),
            Some(*px_h),
        ) {
            error!(
                "Failed to update DB image dims for {} sg {}: {}",
                album_name, catalog_num, e
            );
        }
    }
    if in_sp {
        let _ = conn.execute_batch("RELEASE SAVEPOINT batch_placeholder_dims");
    }
}

fn finalize_output_file(
    output: &mut BufWriter<File>,
    tmp_path: &Path,
    output_path: &Path,
    album_name: &str,
    config: &Config,
    effective_usable: f64,
    output_format: AlbumOutputFormat,
) -> Result<(), String> {
    if let Err(e) = output.flush() {
        let msg = format!(
            "Failed to flush staged album output {}: {} (staging file retained)",
            tmp_path.display(),
            e
        );
        error!("{}", msg);
        return Err(msg);
    }
    let raw_contents = match fs::read_to_string(tmp_path) {
        Ok(c) => c,
        Err(e) => {
            let msg = format!(
                "Failed to read generated temp file {}: {}",
                tmp_path.display(),
                e
            );
            error!("{}", msg);
            return Err(msg);
        }
    };
    let contents =
        super::postprocess::center_pages_in_memory(&raw_contents, config, effective_usable);
    let stamp_count = contents.lines().filter(|l| l.starts_with("STAMP")).count();
    if stamp_count == 0 {
        if crate::file_utils::get_overwrite_album_from_cli() {
            match crate::file_utils::backup_existing_file_timestamped(output_path) {
                Ok(Some(backup_path)) => info!(
                    "Created backup of existing file at {} (requested overwrite)",
                    backup_path.display()
                ),
                Ok(None) => {}
                Err(e) => {
                    let msg = format!(
                        "Failed to create backup before overwrite (requested) for {}: {}",
                        output_path.display(),
                        e
                    );
                    error!("{}", msg);
                    return Err(msg);
                }
            }
        }
        info!(
            "No stamp lines produced for {} ({}). Leaving existing file intact.",
            album_name,
            output_path.display()
        );
        let _ = fs::remove_file(tmp_path);
        Ok(())
    } else if output_format == AlbumOutputFormat::StampAlbumOnly {
        match crate::native_pdf::albumeasy::convert_txt_str_to_stampalbum(
            tmp_path,
            &contents,
            output_path,
        ) {
            Ok(report) => {
                info!(
                    "Successfully wrote native .stampalbum output to {} ({} stamps, {} commands)",
                    output_path.display(),
                    stamp_count,
                    report.supported_commands
                );
                let _ = fs::remove_file(tmp_path);
                Ok(())
            }
            Err(e) => {
                let _ = fs::write(tmp_path, &contents);
                let msg = format!(
                    "Failed to finalize native .stampalbum output at {}: {} (staging output retained at {})",
                    output_path.display(),
                    e,
                    tmp_path.display()
                );
                error!("{}", msg);
                Err(msg)
            }
        }
    } else {
        if let Err(e) = fs::write(tmp_path, &contents) {
            warn!("Page-centering write to staging file failed: {}", e);
        }
        match crate::file_utils::backup_existing_file_timestamped(output_path) {
            Ok(Some(backup_path)) => info!(
                "Created backup of existing file at {}",
                backup_path.display()
            ),
            Ok(None) => {}
            Err(e) => {
                let msg = format!(
                    "Failed to create backup before overwriting {}: {} (staging output retained at {})",
                    output_path.display(),
                    e,
                    tmp_path.display()
                );
                error!("{}", msg);
                return Err(msg);
            }
        }
        match fs::rename(tmp_path, output_path) {
            Ok(_) => {
                info!(
                    "Successfully wrote album output to {} ({} stamps)",
                    output_path.display(),
                    stamp_count
                );
                Ok(())
            }
            Err(e) => {
                let msg = format!(
                    "Failed to move temp output {} into place at {}: {}",
                    tmp_path.display(),
                    output_path.display(),
                    e
                );
                error!("{}", msg);
                Err(msg)
            }
        }
    }
}

fn write_dedupe_audit(
    album_dir: &Path,
    album_name: &str,
    dedupe_dropped: usize,
    seen_count: usize,
    dedupe_audit: Vec<String>,
) {
    let audit_path = album_dir.join("merge_dedupe_audit.jsonl");
    let mut audit_lines: Vec<String> = Vec::new();
    audit_lines.push(format!(
        "{{\"event\":\"summary\",\"album\":\"{}\",\"dropped\":{},\"seen_fingerprints\":{}}}",
        json_escape(album_name),
        dedupe_dropped,
        seen_count
    ));
    audit_lines.extend(dedupe_audit);
    if let Err(e) = fs::write(&audit_path, audit_lines.join("\n") + "\n") {
        warn!(
            "Failed to write dedupe audit file {}: {}",
            audit_path.display(),
            e
        );
    } else {
        info!("Wrote dedupe audit file {}", audit_path.display());
    }
}

pub(crate) async fn generate_album_output_conn_prepared<F>(
    conn: &Connection,
    album_name: &str,
    page_callback: Option<F>,
    start_year: Option<i32>,
    end_year: Option<i32>,
    prepared: Option<PreparedPdfStamps>,
) -> PathBuf
where
    F: FnMut(usize),
{
    generate_album_output_conn_prepared_with_format(
        conn,
        album_name,
        page_callback,
        start_year,
        end_year,
        prepared,
        AlbumOutputFormat::LegacyTxt,
    )
    .await
    .unwrap_or_default()
}

pub(crate) async fn generate_album_output_conn_prepared_with_format<F>(
    conn: &Connection,
    album_name: &str,
    mut page_callback: Option<F>,
    start_year: Option<i32>,
    end_year: Option<i32>,
    prepared: Option<PreparedPdfStamps>,
    output_format: AlbumOutputFormat,
) -> Result<PathBuf, String>
where
    F: FnMut(usize),
{
    let t_page_gen = std::time::Instant::now();
    let passed_start_year = start_year;
    let passed_end_year = end_year;
    let config = load_effective_config("config.toml");
    let stamp_text_policy = load_effective_stamp_text_policy(&config, None);
    let (is_us1847, allow_legacy_us_commemorative_summary) =
        detect_us_album_flags(conn, album_name);
    let cfg_defaults = Config::with_defaults();

    let target_stamp_height_mm = config
        .target_stamp_height_mm
        .unwrap_or(cfg_defaults.target_stamp_height_mm.unwrap_or(30.0))
        as f64;
    let row_font_spacing = config
        .row_font_spacing
        .unwrap_or(cfg_defaults.row_font_spacing.unwrap_or(4.0)) as f64;
    let reference_width_mm = config
        .reference_width_mm
        .unwrap_or(cfg_defaults.reference_width_mm.unwrap_or(24.0))
        as f64;
    let reference_height_mm = config
        .reference_height_mm
        .unwrap_or(cfg_defaults.reference_height_mm.unwrap_or(28.0))
        as f64;

    let (ref_w_mm, ref_h_mm) = if reference_width_mm < 10.0 || reference_height_mm < 10.0 {
        warn!(
            "Configured reference size {:.1}x{:.1}mm looks too small, falling back to 25x30mm",
            reference_width_mm, reference_height_mm
        );
        (25.0_f64, 30.0_f64)
    } else {
        (reference_width_mm, reference_height_mm)
    };
    let (mm_per_pixel_w, mm_per_pixel_h) = if let Some(dpi) = config.force_dpi {
        let mmpp = 25.4_f32 / dpi;
        (mmpp, mmpp)
    } else {
        match calc_mm_per_pixel_embedded(ref_w_mm as f32, ref_h_mm as f32) {
            Some(ratio) => ratio,
            None => {
                warn!("Embedded reference image failed to load. Using default ratio (1.0, 1.0)");
                (1.0, 1.0)
            }
        }
    };
    let fit_box = config.sizing_mode.as_deref().unwrap_or("real_world") != "real_world";

    let (album_dir, output_path, tmp_path) = resolve_output_paths(
        conn,
        album_name,
        passed_start_year,
        passed_end_year,
        output_format,
    );
    let mut output = BufWriter::new(
        File::create(&tmp_path)
            .unwrap_or_else(|e| panic!("Failed to create temp output file: {}", e)),
    );

    let setup_ms = t_page_gen.elapsed().as_millis();
    let t_cover_start = std::time::Instant::now();
    let pages_from_globals = write_globals(
        &mut output,
        album_name,
        Some(conn),
        passed_start_year,
        passed_end_year,
    )
    .await;
    let cover_globals_ms = t_cover_start.elapsed().as_millis();

    let text_blocks = TextBlockBuckets::load(conn);
    let mut starting_page_number = pages_from_globals + 1;
    for block in &text_blocks.standalone_before_stamps {
        if emit_text_block_for_album(&mut output, block, true).is_ok() {
            starting_page_number += 1;
        }
    }

    let _ = super::layout::write_stamp_page_header(&mut output, starting_page_number, &config);

    let usable_height = compute_usable_height(&config);
    let conservative_buffer = config
        .page_fit_conservative_buffer_mm
        .unwrap_or(cfg_defaults.page_fit_conservative_buffer_mm.unwrap_or(2.0))
        as f64;
    let effective_usable = usable_height - conservative_buffer;

    let border_outer = config.page_border_outer.unwrap_or(0.5) as f64;
    let border_inner1 = config.page_border_inner1.unwrap_or(0.1) as f64;
    let border_inner2 = config.page_border_inner2.unwrap_or(0.0) as f64;
    let border_spacing = config.page_border_spacing.unwrap_or(3.0) as f64;
    let total_border = border_outer + border_inner1 + border_inner2 + border_spacing;

    let page_width = config
        .album_page_width_mm
        .unwrap_or(cfg_defaults.album_page_width_mm.unwrap_or(215.9)) as f64;
    let extra_width_mm = config
        .extra_width_mm
        .unwrap_or(cfg_defaults.extra_width_mm.unwrap_or(6.0)) as f64;
    let extra_height_mm = config
        .extra_height_mm
        .unwrap_or(cfg_defaults.extra_height_mm.unwrap_or(6.0)) as f64;
    let stamp_box_adjust = config
        .stamp_box_adjust
        .unwrap_or(cfg_defaults.stamp_box_adjust.unwrap_or(0.0)) as f64;

    write_computed_values_advisory(
        conn,
        &album_dir,
        &config,
        &cfg_defaults,
        page_width,
        total_border,
        mm_per_pixel_w,
        reference_width_mm,
        extra_width_mm,
        stamp_box_adjust,
    );

    let series_order = config.series_order.clone().map(|s| s.as_str().to_string());
    let series_order_slice = series_order.as_deref();

    let default_catalog_code = config.effective_default_catalog_code();
    let mut ctx = PageGenerationContext {
        conn,
        album_name,
        album_dir: album_dir.clone(),
        passed_start_year,
        config,
        cfg_defaults,
        stamp_text_policy,
        is_us1847,
        allow_legacy_us_commemorative_summary,
        target_stamp_height_mm,
        row_font_spacing,
        reference_width_mm,
        reference_height_mm,
        mm_per_pixel_w,
        mm_per_pixel_h,
        fit_box,
        usable_height,
        effective_usable,
        page_width,
        total_border,
        extra_width_mm,
        extra_height_mm,
        stamp_box_adjust,
        output,
        page_counter: starting_page_number,
        current_height: 0.0,
        rows_on_page: 0,
        seen_stamp_fingerprints: HashMap::new(),
        dedupe_audit: Vec::new(),
        dedupe_dropped: 0,
        pending_image_dim_updates: Vec::new(),
        text_blocks,
    };

    let t_series_loop = std::time::Instant::now();
    let t_bulk_fetch = std::time::Instant::now();
    let mut bulk_stamps = if prepared.is_none() {
        Some(
            super::helpers::fetch_all_stamps_grouped_by_series(
                conn,
                passed_start_year,
                passed_end_year,
                &default_catalog_code,
                false,
            )
            .expect("Failed to load album stamps"),
        )
    } else {
        None
    };
    let mut db_fetch_elapsed = t_bulk_fetch.elapsed();
    let mut layout_emit_elapsed = std::time::Duration::ZERO;
    super::for_each_series(conn, series_order_slice, |_series_idx, series| {
        if let Some(cb) = page_callback.as_mut() {
            cb(ctx.page_counter);
        }
        let t_fetch = std::time::Instant::now();
        let stamps_vec = if let Some(selected) = prepared.as_ref() {
            selected.get(series).cloned().unwrap_or_default()
        } else if let Some(grouped) = bulk_stamps.as_mut() {
            grouped.remove(series).unwrap_or_default()
        } else {
            Vec::new()
        };
        db_fetch_elapsed += t_fetch.elapsed();
        if prepared.is_some() && stamps_vec.is_empty() {
            return;
        }
        let t_emit = std::time::Instant::now();
        ctx.process_series(series, stamps_vec);
        layout_emit_elapsed += t_emit.elapsed();
    })
    .expect("for_each_series failed");
    flush_pending_image_dim_updates(conn, album_name, &ctx.pending_image_dim_updates);
    let series_loop_ms = t_series_loop.elapsed().as_millis();

    // Emit any remaining standalone_page blocks (non-numeric or post-final-year) and appendix blocks
    for (_, block, emitted) in &ctx.text_blocks.standalone_by_year {
        if !*emitted {
            let _ = emit_text_block_for_album(&mut ctx.output, block, true);
        }
    }
    for (idx, block) in ctx.text_blocks.appendix_blocks.iter().enumerate() {
        let emit_break = idx == 0 || block.page_break_before;
        let _ = emit_text_block_for_album(&mut ctx.output, block, emit_break);
    }

    let t_finalize = std::time::Instant::now();
    finalize_output_file(
        &mut ctx.output,
        &tmp_path,
        &output_path,
        album_name,
        &ctx.config,
        ctx.effective_usable,
        output_format,
    )?;
    write_dedupe_audit(
        &album_dir,
        album_name,
        ctx.dedupe_dropped,
        ctx.seen_stamp_fingerprints.len(),
        ctx.dedupe_audit,
    );
    let finalize_ms = t_finalize.elapsed().as_millis();
    let total_ms = t_page_gen.elapsed().as_millis();
    info!(
        "[PDF][Timing] page_gen total={}ms (setup={}ms, cover_globals={}ms, series_loop={}ms [db_fetch={}ms, layout_emit={}ms], finalize={}ms)",
        total_ms,
        setup_ms,
        cover_globals_ms,
        series_loop_ms,
        db_fetch_elapsed.as_millis(),
        layout_emit_elapsed.as_millis(),
        finalize_ms
    );

    Ok(output_path)
}
