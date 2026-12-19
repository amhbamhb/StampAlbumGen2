//! Physical size estimation and placeholder image generation for stamps without pixel dimensions.

use crate::album_globals::structs::Stamp;
use crate::db_utils::update_image_dimensions;
use crate::image_utils::estimate_real_dimensions;
use rusqlite::Connection;
use std::io::Write;

/// Options used when generating placeholders for a series of stamps.
pub struct PlaceholderOptions<'a> {
    pub album_name: &'a str,
    pub series_name: Option<&'a str>,
    pub mm_per_pixel_w: f32,
    pub mm_per_pixel_h: f32,
    pub fit_box: bool,
    pub target_stamp_height_mm: f64,
    pub reference_width_mm: f64,
    pub reference_height_mm: f64,
}

/// Call-specific options for a single placeholder creation invocation.
pub struct PlaceholderCallOptions<'a> {
    pub album_name: &'a str,
    pub series_name: Option<&'a str>,
    pub catalog_number: &'a str,
    pub year: &'a str,
    pub target_w_mm: Option<f64>,
    pub target_h_mm: Option<f64>,
    pub mm_per_pixel_w: Option<f32>,
    pub mm_per_pixel_h: Option<f32>,
}

/// Estimate physical sizes for the stamps in `stamps` and ensure placeholders
/// exist for stamps without pixel dimensions. This mirrors the pre-pass logic
/// in the original generator so layout can rely on finalized `est_*` fields.
pub fn estimate_and_ensure_placeholders(
    conn: &Connection,
    opts: &PlaceholderOptions<'_>,
    stamps: &mut [Stamp],
) -> Result<(), Box<dyn std::error::Error>> {
    // Compute series averages from available images
    let album_dir = crate::file_utils::resolve_album_dir(opts.album_name);
    let mut series_widths_mm: Vec<f64> = Vec::new();
    let mut series_heights_mm: Vec<f64> = Vec::new();
    for stamp in stamps.iter() {
        let image_path = stamp.image_path.trim();
        let full_image_path =
            crate::file_utils::resolve_image_path_in_album_dir(&album_dir, image_path)
                .to_string_lossy()
                .to_string();
        if let (Some(w_px), Some(h_px)) = (stamp.image_width_px, stamp.image_height_px) {
            series_widths_mm.push((w_px as f64) * (opts.mm_per_pixel_w as f64));
            series_heights_mm.push((h_px as f64) * (opts.mm_per_pixel_h as f64));
        } else if let Some((w_mm, h_mm)) =
            estimate_real_dimensions(&full_image_path, opts.mm_per_pixel_w, opts.mm_per_pixel_h)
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

    // Get Colnect dimension adjustments from config (default 2.0mm if not set)
    // (No per-source adjustments; extra_width_mm/extra_height_mm are applied at emission)

    for s in stamps.iter_mut() {
        // First priority: Use Colnect dimensions if available (already in mm)
        let colnect_w = s
            .attrs
            .get("colnect_width_mm")
            .and_then(|w| w.parse::<f64>().ok());
        let colnect_h = s
            .attrs
            .get("colnect_height_mm")
            .and_then(|h| h.parse::<f64>().ok());

        if let (Some(w_mm), Some(h_mm)) = (colnect_w, colnect_h) {
            // Use Colnect real-world dimensions directly (no per-source adjustments)
            s.est_width_mm = Some(w_mm);
            s.est_height_mm = Some(h_mm);
        } else {
            // Fall back to existing logic for image-based or default dimensions
            let image_path = s.image_path.trim();
            let full_image_path =
                crate::file_utils::resolve_image_path_in_album_dir(&album_dir, image_path)
                    .to_string_lossy()
                    .to_string();
            if let (Some(w_px), Some(h_px)) = (s.image_width_px, s.image_height_px) {
                let w_mm = (w_px as f64) * (opts.mm_per_pixel_w as f64);
                let h_mm = (h_px as f64) * (opts.mm_per_pixel_h as f64);
                s.est_width_mm = Some(w_mm);
                s.est_height_mm = Some(h_mm);
            } else if let Some((w_mm, h_mm)) =
                estimate_real_dimensions(&full_image_path, opts.mm_per_pixel_w, opts.mm_per_pixel_h)
            {
                let mut w = w_mm as f64;
                let mut h = h_mm as f64;
                if opts.fit_box && h > opts.target_stamp_height_mm {
                    let sc = opts.target_stamp_height_mm / h;
                    w *= sc;
                    h *= sc;
                }
                s.est_width_mm = Some(w);
                s.est_height_mm = Some(h);

                // We found the real image and got dimensions!
                // Update the stamp object and DB so we don't generate a placeholder.
                let px_w = (w_mm as f64 / (opts.mm_per_pixel_w as f64)).round() as i32;
                let px_h = (h_mm as f64 / (opts.mm_per_pixel_h as f64)).round() as i32;
                s.image_width_px = Some(px_w);
                s.image_height_px = Some(px_h);

                if px_w > 0 && px_h > 0 {
                    let sg_str = s.attrs.get("sg_number").map(|v| v.as_str()).unwrap_or("");
                    if let Err(e) = update_image_dimensions(
                        conn,
                        opts.album_name,
                        opts.series_name.unwrap_or(""),
                        sg_str,
                        Some(px_w),
                        Some(px_h),
                    ) {
                        log::error!(
                            "Failed to update DB image dims for {} sg {}: {}",
                            opts.album_name,
                            sg_str,
                            e
                        );
                    }
                }
            } else if let (Some(avg_w), Some(avg_h)) = (series_avg_w_mm, series_avg_h_mm) {
                s.est_width_mm = Some(avg_w);
                s.est_height_mm = Some(avg_h);
            } else {
                s.est_width_mm = Some(opts.reference_width_mm);
                s.est_height_mm = Some(opts.reference_height_mm);
            }
        }

        // If the stamp lacks pixel dims, generate a placeholder sized to the
        // image-only mm size so layout later sees consistent pixel sizes.
        if s.image_width_px.is_none() {
            let base_w = s.est_width_mm.unwrap_or(opts.reference_width_mm);
            let base_h = s.est_height_mm.unwrap_or(opts.reference_height_mm);
            let target_w_mm = base_w;
            let target_h_mm = base_h;
            // Use Scott number if available, fall back to SG number for placeholder filename
            let catalog_num = s
                .attrs
                .get("catalog_number")
                .or_else(|| s.attrs.get("scott_number"))
                .or_else(|| s.attrs.get("sg_number"))
                .map(|v| v.as_str())
                .unwrap_or("");
            let ph_opts = PlaceholderCallOptions {
                album_name: opts.album_name,
                series_name: opts.series_name,
                catalog_number: catalog_num,
                year: s.attrs.get("year").map(|v| v.as_str()).unwrap_or(""),
                target_w_mm: Some(target_w_mm),
                target_h_mm: Some(target_h_mm),
                mm_per_pixel_w: Some(opts.mm_per_pixel_w),
                mm_per_pixel_h: Some(opts.mm_per_pixel_h),
            };
            let ph_image_opts = crate::placeholder_image::PlaceholderImageOptions {
                album_name: ph_opts.album_name,
                catalog_number: ph_opts.catalog_number,
                year: ph_opts.year,
                series_hint: ph_opts.series_name,
                stamp_bg_color: None,
                target_mm_w: ph_opts.target_w_mm,
                target_mm_h: ph_opts.target_h_mm,
                mm_per_px_w: ph_opts.mm_per_pixel_w,
                mm_per_px_h: ph_opts.mm_per_pixel_h,
            };
            match crate::placeholder_image::ensure_placeholder_image_for_stamp_with_hint(
                &ph_image_opts,
            ) {
                Ok(rel) => {
                    s.image_path = rel;
                    let px_w = (target_w_mm / (opts.mm_per_pixel_w as f64)).round() as i32;
                    let px_h = (target_h_mm / (opts.mm_per_pixel_h as f64)).round() as i32;
                    s.image_width_px = Some(px_w);
                    s.image_height_px = Some(px_h);
                    if px_w > 0 && px_h > 0 {
                        let sg_str = s.attrs.get("sg_number").map(|v| v.as_str()).unwrap_or("");
                        if let Err(e) = update_image_dimensions(
                            conn,
                            opts.album_name,
                            opts.series_name.unwrap_or(""),
                            sg_str,
                            Some(px_w),
                            Some(px_h),
                        ) {
                            log::error!(
                                "Failed to update DB image dims for {} sg {}: {}",
                                opts.album_name,
                                sg_str,
                                e
                            );
                        }
                    }
                }
                Err(e) => {
                    log::error!(
                        "Failed to create placeholder for {} sg {}: {}",
                        opts.album_name,
                        s.attrs.get("sg_number").unwrap_or(&"".to_string()),
                        e
                    );
                }
            }
        }
    }

    Ok(())
}

/// Ensure a placeholder image exists for a single stamp WITHOUT issuing an
/// immediate per-stamp SQLite `UPDATE` (callers batch dimension updates into
/// a single transaction). Emits the `# STAMP_DIAG_PLACEHOLDER` line when
/// `writer` is provided.
pub(crate) fn ensure_placeholder_for_stamp_deferred(
    opts: &PlaceholderCallOptions,
    mut writer: Option<&mut dyn Write>,
    always_overwrite: bool,
) -> Option<(String, i32, i32)> {
    let ph_image_opts = crate::placeholder_image::PlaceholderImageOptions {
        album_name: opts.album_name,
        catalog_number: opts.catalog_number,
        year: opts.year,
        series_hint: opts.series_name,
        stamp_bg_color: None,
        target_mm_w: opts.target_w_mm,
        target_mm_h: opts.target_h_mm,
        mm_per_px_w: opts.mm_per_pixel_w,
        mm_per_px_h: opts.mm_per_pixel_h,
    };
    match crate::placeholder_image::ensure_placeholder_image_for_stamp_with_hint_opts(
        &ph_image_opts,
        always_overwrite,
    ) {
        Ok(rel) => {
            let px_w = (opts.target_w_mm.unwrap_or(0.0)
                / (opts.mm_per_pixel_w.unwrap_or(1.0) as f64))
                .round() as i32;
            let px_h = (opts.target_h_mm.unwrap_or(0.0)
                / (opts.mm_per_pixel_h.unwrap_or(1.0) as f64))
                .round() as i32;
            if let Some(ref mut w) = writer.as_mut() {
                let ph_sg = opts.catalog_number.replace('"', "'");
                let ph_img = rel.replace('"', "'");
                let _ = writeln!(
                    w,
                    "# STAMP_DIAG_PLACEHOLDER sg=\"{}\" px=\"{}x{}\" img=\"{}\" target_mm=\"{:.2}x{:.2}\" source=\"placeholder_helper\"",
                    ph_sg,
                    px_w,
                    px_h,
                    ph_img,
                    opts.target_w_mm.unwrap_or(0.0),
                    opts.target_h_mm.unwrap_or(0.0)
                );
            }
            Some((rel, px_w, px_h))
        }
        Err(e) => {
            log::error!(
                "Failed to create placeholder for {} sg {}: {}",
                opts.album_name,
                opts.catalog_number,
                e
            );
            None
        }
    }
}

/// Ensure a placeholder image exists for a single stamp and persist its
/// pixel dimensions to the DB. Returns `Some((rel_path, px_w, px_h))` when
/// a placeholder was created (or already exists and was returned by the
/// placeholder generator); otherwise `None`.
pub fn ensure_placeholder_for_stamp_and_update_db(
    conn: &Connection,
    opts: &PlaceholderCallOptions,
    writer: Option<&mut dyn Write>,
) -> Option<(String, i32, i32)> {
    let (rel, px_w, px_h) = ensure_placeholder_for_stamp_deferred(opts, writer, false)?;
    if px_w > 0
        && px_h > 0
        && let Err(e) = update_image_dimensions(
            conn,
            opts.album_name,
            opts.series_name.unwrap_or(""),
            opts.catalog_number,
            Some(px_w),
            Some(px_h),
        )
    {
        log::error!(
            "Failed to update DB image dims for {} sg {}: {}",
            opts.album_name,
            opts.catalog_number,
            e
        );
    }
    Some((rel, px_w, px_h))
}
