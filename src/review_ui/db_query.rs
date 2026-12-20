use crate::db_utils::{StampInsert, insert_stamp_from_struct};
use crate::review_ui::pdf_parser::types::{ImportSummary, PdfStampRecord};
use rusqlite::{Connection, OptionalExtension, params};
use std::fs;
use std::path::{Path, PathBuf};

pub async fn best_effort_prepare_images_for_pdf(
    _conn: &Connection,
    _album_name: &str,
) -> (usize, usize) {
    (0, 0)
}

pub fn is_duplicate(conn: &Connection, record: &PdfStampRecord) -> rusqlite::Result<bool> {
    let sql = "SELECT 1 FROM stamps WHERE sg_number = ?1 AND year = ?2 AND description = ?3 AND color = ?4 LIMIT 1";
    let mut stmt = conn.prepare(sql)?;
    stmt.exists(params![
        record.catalog_number,
        record.year,
        record.description,
        record.color,
    ])
}

fn is_missing_or_placeholder_image(image_path: &str) -> bool {
    let trimmed = image_path.trim();
    trimmed.is_empty() || trimmed.to_ascii_lowercase().starts_with("images/no_image")
}

fn copy_matched_image_into_album(
    source: &Path,
    sg_number: &str,
    images_dir: &Path,
    created_files: &mut Vec<PathBuf>,
) -> Result<String, String> {
    fs::create_dir_all(images_dir).map_err(|e| {
        format!(
            "Failed to create album images directory {}: {}",
            images_dir.display(),
            e
        )
    })?;
    let sanitized_sg =
        crate::album_utils::sanitize_filename(&sg_number.replace(['\u{2011}', '\u{2013}'], "-"));
    let src_name = source
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("stamp.jpg");
    let expected_prefix = format!("{sanitized_sg}-");
    let target_name = if !sanitized_sg.is_empty() && !src_name.starts_with(&expected_prefix) {
        format!("{expected_prefix}{src_name}")
    } else {
        src_name.to_string()
    };
    let target_path = images_dir.join(&target_name);
    let existed_before = target_path.exists();
    if source != target_path {
        fs::copy(source, &target_path).map_err(|e| {
            format!(
                "Failed to copy matched image {} to {}: {}",
                source.display(),
                target_path.display(),
                e
            )
        })?;
        if !existed_before {
            created_files.push(target_path);
        }
    }
    Ok(format!("images/{target_name}"))
}

fn cleanup_created_files(files: &[PathBuf]) {
    for path in files {
        let _ = fs::remove_file(path);
    }
}

pub fn process_pdf_records(
    conn: &Connection,
    records: Vec<PdfStampRecord>,
    country: &str,
) -> Result<ImportSummary, String> {
    process_pdf_records_with_images(conn, records, country, None)
}

pub fn process_pdf_records_with_images(
    conn: &Connection,
    records: Vec<PdfStampRecord>,
    country: &str,
    images_dir: Option<&Path>,
) -> Result<ImportSummary, String> {
    let transaction = conn.unchecked_transaction().map_err(|e| e.to_string())?;
    let mut imported = 0usize;
    let mut skipped = 0usize;
    let mut images_matched = 0usize;
    let mut images_backfilled = 0usize;
    let mut created_files: Vec<PathBuf> = Vec::new();

    let result: Result<(), String> = (|| {
        for record in records {
            let existing: Option<(i64, String)> = transaction
                .query_row(
                    "SELECT id, COALESCE(image_path, '') FROM stamps WHERE country = ?1 AND series = ?2 AND sg_number = ?3 LIMIT 1",
                    params![country, record.series, record.catalog_number],
                    |row| Ok((row.get(0)?, row.get(1)?)),
                )
                .optional()
                .map_err(|e| format!("Duplicate check failed: {}", e))?;

            if let Some((existing_id, existing_image_path)) = existing {
                skipped += 1;
                if is_missing_or_placeholder_image(&existing_image_path) {
                    let backfill_rel = match (&record.matched_source_image, images_dir) {
                        (Some(src), Some(dir)) if src.exists() => {
                            Some(copy_matched_image_into_album(
                                src,
                                &record.catalog_number,
                                dir,
                                &mut created_files,
                            )?)
                        }
                        _ => record
                            .local_image_path
                            .as_deref()
                            .filter(|p| !is_missing_or_placeholder_image(p))
                            .map(str::to_string),
                    };
                    if let Some(rel_path) = backfill_rel {
                        transaction
                            .execute(
                                "UPDATE stamps
                                 SET image_path = ?1,
                                     image_width_px = COALESCE(?2, image_width_px),
                                     image_height_px = COALESCE(?3, image_height_px)
                                 WHERE id = ?4",
                                params![
                                    rel_path,
                                    record.image_width_px,
                                    record.image_height_px,
                                    existing_id
                                ],
                            )
                            .map_err(|e| {
                                format!(
                                    "Failed to backfill image for stamp {}: {}",
                                    record.catalog_number, e
                                )
                            })?;
                        images_backfilled += 1;
                        images_matched += 1;
                    }
                }
            } else {
                let resolved_image_path = match (&record.matched_source_image, images_dir) {
                    (Some(src), Some(dir)) if src.exists() => copy_matched_image_into_album(
                        src,
                        &record.catalog_number,
                        dir,
                        &mut created_files,
                    )?,
                    _ => record.local_image_path.unwrap_or_default(),
                };
                let has_image = !is_missing_or_placeholder_image(&resolved_image_path);
                let img_w = record.image_width_px;
                let img_h = record.image_height_px;
                let si = StampInsert {
                    country: country.to_string(),
                    series: record.series,
                    year: record
                        .year
                        .parse()
                        .map_err(|_| format!("Invalid year for stamp {}", record.catalog_number))?,
                    month: "".to_string(),
                    month_num: "".to_string(),
                    day: "".to_string(),
                    sg_number: record.catalog_number,
                    type_: record.stamp_type,
                    denomination: record.denomination,
                    color: record.color,
                    description: record.description,
                    stamps_issued: record.stamps_issued,
                    mint_condition: record.mint_price,
                    unused: record.unused_price,
                    used: record.used_price,
                    letter_fdc: record.fdc_price,
                    currency: record.currency,
                    image_path: resolved_image_path,
                    remote_image_url: "".to_string(),
                    original_image_url: "".to_string(),
                    watermark: record.watermark,
                    design: record.designer,
                    engraving: record.engraver,
                    perforation: record.perforation,
                    context: "".to_string(),
                };

                match insert_stamp_from_struct(&transaction, &si).map_err(|e| {
                    format!("Database insert failed for stamp {}: {}", si.sg_number, e)
                })? {
                    true => {
                        imported += 1;
                        if has_image {
                            images_matched += 1;
                            if img_w.is_some() || img_h.is_some() {
                                let _ = transaction.execute(
                                    "UPDATE stamps
                                     SET image_width_px = COALESCE(?1, image_width_px),
                                         image_height_px = COALESCE(?2, image_height_px)
                                     WHERE country = ?3 AND series = ?4 AND sg_number = ?5",
                                    params![img_w, img_h, si.country, si.series, si.sg_number],
                                );
                            }
                        }
                    }
                    false => skipped += 1,
                }
            }
        }
        Ok(())
    })();

    if let Err(err) = result {
        cleanup_created_files(&created_files);
        return Err(err);
    }

    if let Err(err) = transaction.commit() {
        cleanup_created_files(&created_files);
        return Err(format!("Import commit failed: {}", err));
    }

    Ok(ImportSummary {
        total_found: imported + skipped,
        imported,
        skipped,
        images_matched,
        images_backfilled,
        ..Default::default()
    })
}
