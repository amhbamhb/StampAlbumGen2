//! SQLite persistence helpers for StampWorld scraped stamps and placeholders.

use log::{debug, error, info};
use rusqlite::{Connection, params};
use std::collections::HashSet;
use std::path::{Path, PathBuf};

/// Resolves the album-scoped SQLite database path from `images_directory`,
/// preferring `<images_parent>/<album_basename>.db` with fallback to `site_name`.
pub(super) fn resolve_collector_db_path(images_directory: &str, site_name: &str) -> String {
    let images_parent = Path::new(images_directory)
        .parent()
        .map(Path::to_path_buf)
        .unwrap_or_else(|| PathBuf::from(images_directory));
    let country_db_name = site_name.replace('/', "-");
    let album_basename = images_parent
        .file_name()
        .and_then(|s| s.to_str())
        .map(|s| s.to_string())
        .unwrap_or(country_db_name);
    images_parent
        .join(format!("{}.db", album_basename))
        .to_string_lossy()
        .to_string()
}

/// Ensures newly inserted StampWorld rows carry `catalog_code = 'sw'` when
/// `catalog_code` is currently blank or NULL.
pub(super) fn ensure_sw_catalog_code(
    conn: &Connection,
    site_name: &str,
    series: &str,
    year: i32,
    sg_number: &str,
) {
    let _ = conn.execute(
        "UPDATE stamps
         SET catalog_code = 'sw'
         WHERE country = ?1
           AND series = ?2
           AND year = ?3
           AND sg_number = ?4
           AND TRIM(COALESCE(catalog_code, '')) = ''",
        params![site_name, series, year, sg_number],
    );
}

/// Inserts a placeholder stamp row, stamps `catalog_code = 'sw'`, updates
/// in-run dedupe/counter state, and appends a compact `STAMP;...;PLACEHOLDER;`
/// line when a new row was created.
#[allow(clippy::too_many_arguments)]
pub(super) fn insert_placeholder_and_record(
    conn: &Connection,
    site_name: &str,
    series_desc: &str,
    stamp_year: i32,
    sg_number: &str,
    emit_row_diag: bool,
    diag_context: &str,
    seen_stamps: &mut HashSet<String>,
    new_stamps_this_page: &mut i32,
    all_stamp_data: &mut Vec<String>,
) {
    match crate::db_utils::insert_stamp_placeholder(
        conn,
        site_name,
        series_desc,
        stamp_year,
        sg_number,
    ) {
        Ok(true) => {
            ensure_sw_catalog_code(conn, site_name, series_desc, stamp_year, sg_number);
            if emit_row_diag && !diag_context.is_empty() {
                info!(
                    "Inserted placeholder for {} {} ({})",
                    series_desc, sg_number, diag_context
                );
            } else if emit_row_diag {
                info!("Inserted placeholder for {} {}", series_desc, sg_number);
            }
            seen_stamps.insert(format!("{}||{}||{}", site_name, series_desc, sg_number));
            *new_stamps_this_page += 1;
            all_stamp_data.push(format!(
                "STAMP;{};{};{};{};{};{};{}",
                stamp_year, "", "", series_desc, sg_number, "PLACEHOLDER", ""
            ));
        }
        Ok(false) => {
            if emit_row_diag && diag_context.is_empty() {
                info!(
                    "Placeholder skipped, already exists: {} {}",
                    series_desc, sg_number
                );
            }
        }
        Err(e) => {
            if diag_context.is_empty() {
                error!("Placeholder helper failed for {}: {}", sg_number, e);
            } else {
                error!(
                    "Placeholder helper failed ({}) for {}: {}",
                    diag_context, sg_number, e
                );
            }
        }
    }
}

/// Raw (un-normalized) row strings kept for `STAMP;...` emission and
/// conditional `--overwrite-images` updates.
pub(super) struct RawRowDisplayFields<'a> {
    pub stamps_issued: &'a str,
    pub mint_condition: &'a str,
    pub unused: &'a str,
    pub used: &'a str,
    pub letter_fdc: &'a str,
    pub currency: &'a str,
}

/// Inserts a scraped stamp row, or updates/backfills it if it already exists.
#[allow(clippy::too_many_arguments)]
pub(super) fn persist_stamp_row(
    conn: &Connection,
    si: &crate::db_utils::StampInsert,
    raw: &RawRowDisplayFields<'_>,
    key: &str,
    overwrite_images: bool,
    seen_stamps: &mut HashSet<String>,
    new_stamps_this_page: &mut i32,
    all_stamp_data: &mut Vec<String>,
) {
    info!(
        "DB insert: country='{}' series='{}' sg='{}' year={} local_image='{}' remote='{}'",
        si.country, si.series, si.sg_number, si.year, si.image_path, si.remote_image_url
    );
    let res = crate::db_utils::insert_stamp_from_struct(conn, si);
    info!(
        "db_utils::insert_stamp result for {}|{}|{} => {:?}",
        si.country, si.series, si.sg_number, res
    );

    match res {
        Ok(true) => {
            ensure_sw_catalog_code(conn, &si.country, &si.series, si.year, &si.sg_number);
            *new_stamps_this_page += 1;
            seen_stamps.insert(key.to_string());
            let stamp_line = format!(
                "STAMP;{};{};{};{};{};{};{};{};{};{};{};{};{};{};{};{};{};{};{};{};{};{};{}",
                si.year,
                si.month,
                si.day,
                si.series,
                si.sg_number,
                si.type_,
                si.denomination,
                si.color,
                si.description,
                raw.stamps_issued,
                "",
                "",
                "",
                "",
                "",
                si.image_path,
                si.remote_image_url,
                si.original_image_url,
                "",
                "",
                "",
                "",
                si.context
            );
            all_stamp_data.push(stamp_line);
            persist_dimensions_if_local(
                conn,
                &si.country,
                &si.series,
                &si.sg_number,
                &si.image_path,
            );
        }
        Ok(false) if overwrite_images => {
            apply_overwrite_images_update(
                conn,
                si,
                raw,
                key,
                seen_stamps,
                new_stamps_this_page,
                all_stamp_data,
            );
        }
        Ok(false) => {
            backfill_missing_image_dimensions(
                conn,
                &si.country,
                &si.series,
                &si.sg_number,
                &si.image_path,
            );
        }
        Err(e) => {
            error!(
                "DB insert error for {} {} {}: {}",
                si.country, si.series, si.sg_number, e
            );
        }
    }
}

fn persist_dimensions_if_local(
    conn: &Connection,
    site_name: &str,
    series_name: &str,
    sg_number: &str,
    local_image_path: &str,
) {
    if !local_image_path.is_empty()
        && let Err(e) = crate::db_utils::persist_image_dimensions_from_file(
            conn,
            site_name,
            series_name,
            sg_number,
            local_image_path,
        )
    {
        error!(
            "Failed to persist image dimensions for {} {} {}: {}",
            site_name, series_name, sg_number, e
        );
    }
}

fn apply_overwrite_images_update(
    conn: &Connection,
    si: &crate::db_utils::StampInsert,
    raw: &RawRowDisplayFields<'_>,
    key: &str,
    seen_stamps: &mut HashSet<String>,
    new_stamps_this_page: &mut i32,
    all_stamp_data: &mut Vec<String>,
) {
    let update_sql = "UPDATE stamps SET
        image_path = CASE WHEN (?1 != '') THEN ?1 ELSE image_path END,
        remote_image_url = CASE WHEN (?2 != '') THEN ?2 ELSE remote_image_url END,
        original_image_url = CASE WHEN (?3 != '') THEN ?3 ELSE original_image_url END,
        description = CASE WHEN (description IS NULL OR description = '') AND (?4 != '') THEN ?4 ELSE description END,
        stamps_issued = CASE WHEN (stamps_issued IS NULL OR stamps_issued = '') AND (?5 != '') THEN ?5 ELSE stamps_issued END,
        mint_condition = CASE WHEN (mint_condition IS NULL OR mint_condition = '') AND (?6 != '') THEN ?6 ELSE mint_condition END,
        unused = CASE WHEN (unused IS NULL OR unused = '') AND (?7 != '') THEN ?7 ELSE unused END,
        used = CASE WHEN (used IS NULL OR used = '') AND (?8 != '') THEN ?8 ELSE used END,
        letter_fdc = CASE WHEN (letter_fdc IS NULL OR letter_fdc = '') AND (?9 != '') THEN ?9 ELSE letter_fdc END,
        currency = CASE WHEN (currency IS NULL OR currency = '') AND (?10 != '') THEN ?10 ELSE currency END,
        watermark = CASE WHEN (watermark IS NULL OR watermark = '') AND (?11 != '') THEN ?11 ELSE watermark END,
        design = CASE WHEN (design IS NULL OR design = '') AND (?12 != '') THEN ?12 ELSE design END,
        engraving = CASE WHEN (engraving IS NULL OR engraving = '') AND (?13 != '') THEN ?13 ELSE engraving END,
        perforation = CASE WHEN (perforation IS NULL OR perforation = '') AND (?14 != '') THEN ?14 ELSE perforation END,
        catalog_code = CASE WHEN (catalog_code IS NULL OR catalog_code = '') THEN 'sw' ELSE catalog_code END
        WHERE country = ?15 AND series = ?16 AND sg_number = ?17";
    let params_vec = params![
        si.image_path,
        si.remote_image_url,
        si.original_image_url,
        si.description,
        raw.stamps_issued,
        raw.mint_condition,
        raw.unused,
        raw.used,
        raw.letter_fdc,
        raw.currency,
        si.watermark,
        si.design,
        si.engraving,
        si.perforation,
        si.country,
        si.series,
        si.sg_number
    ];
    match conn.execute(update_sql, params_vec) {
        Ok(rows) if rows > 0 => {
            *new_stamps_this_page += 1;
            seen_stamps.insert(key.to_string());
            let stamp_line = format!(
                "STAMP;{};{};{};{};{};{};{};{};{};{};{};{};{};{};{};{};{};{};{};{};{};{};{}",
                si.year,
                si.month,
                si.day,
                si.series,
                si.sg_number,
                si.type_,
                si.denomination,
                si.color,
                si.description,
                raw.stamps_issued,
                raw.mint_condition,
                raw.unused,
                raw.used,
                raw.letter_fdc,
                raw.currency,
                si.image_path,
                si.remote_image_url,
                si.original_image_url,
                si.watermark,
                si.design,
                si.engraving,
                si.perforation,
                si.context
            );
            all_stamp_data.push(stamp_line);
            persist_dimensions_if_local(
                conn,
                &si.country,
                &si.series,
                &si.sg_number,
                &si.image_path,
            );
        }
        Ok(_) => {
            debug!(
                "--overwrite-images set but no DB row matched for update: {} | {} | {}",
                si.country, si.series, si.sg_number
            );
        }
        Err(e) => {
            error!(
                "DB update error for {} {} {}: {}",
                si.country, si.series, si.sg_number, e
            );
        }
    }
}

fn backfill_missing_image_dimensions(
    conn: &Connection,
    site_name: &str,
    series_name: &str,
    sg_number: &str,
    local_image_path: &str,
) {
    if local_image_path.is_empty() {
        return;
    }

    match conn.query_row(
        "SELECT image_width_px, image_height_px FROM stamps WHERE country = ?1 AND series = ?2 AND sg_number = ?3",
        params![site_name, series_name, sg_number],
        |r| Ok((r.get::<_, Option<i32>>(0)?, r.get::<_, Option<i32>>(1)?)),
    ) {
        Ok((maybe_w, maybe_h)) => {
            if maybe_w.is_none() || maybe_h.is_none() {
                if let Err(e) = crate::db_utils::persist_image_dimensions_from_file(
                    conn,
                    site_name,
                    series_name,
                    sg_number,
                    local_image_path,
                ) {
                    error!(
                        "Failed to persist backfilled image dimensions for {} {} {}: {}",
                        site_name, series_name, sg_number, e
                    );
                } else if let Some((w_px, h_px)) =
                    crate::image_utils::get_image_dimensions(local_image_path)
                {
                    debug!(
                        "Backfilled image dimensions for {} {} {} -> {}x{}",
                        site_name, series_name, sg_number, w_px, h_px
                    );
                }
            }
        }
        Err(e) => {
            error!(
                "Failed to read existing dimensions for {} {} {}: {}",
                site_name, series_name, sg_number, e
            );
        }
    }
}
