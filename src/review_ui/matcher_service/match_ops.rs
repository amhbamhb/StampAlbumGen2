use super::*;
use rusqlite::{Connection, params};

pub(in crate::review_ui) fn sync_processed_colnect_candidates(
    conn: &Connection,
) -> Result<(), Box<dyn std::error::Error>> {
    conn.execute(
        "UPDATE colnect_stamps
         SET is_processed = CASE
             WHEN TRIM(COALESCE(colnect_id, '')) != ''
              AND EXISTS (
                  SELECT 1
                  FROM stamps s
                  WHERE TRIM(COALESCE(s.colnect_id, '')) = TRIM(COALESCE(colnect_stamps.colnect_id, ''))
                    AND TRIM(COALESCE(s.colnect_id, '')) != ''
              ) THEN 1
             ELSE 0
         END",
        [],
    )?;
    Ok(())
}

pub(in crate::review_ui) fn mark_colnect_candidate_processed(
    conn: &Connection,
    colnect_id: &str,
) -> rusqlite::Result<usize> {
    if colnect_id.trim().is_empty() {
        return Ok(0);
    }

    conn.execute(
        "UPDATE colnect_stamps
         SET is_processed = 1
         WHERE TRIM(COALESCE(colnect_id, '')) = TRIM(?1)",
        params![colnect_id],
    )
}

pub(in crate::review_ui) fn apply_matches(
    conn: &Connection,
    db_path: &str,
    album_name: &str,
    matches: Vec<SelectedMatch>,
    fields: FieldSelection,
    right_map: &HashMap<String, RightCandidate>,
) -> ApplyMatchesResponse {
    let default_catalog_code =
        load_album_config(db_path, album_name).effective_default_catalog_code();
    let mut updated_rows = 0usize;
    let mut skipped_rows = 0usize;
    let mut skipped_details = Vec::new();
    let mut processed_colnect_ids = Vec::new();
    let mut errors = Vec::new();

    for m in matches {
        // The UI can re-queue candidates during a running session (for example after clearing
        // a linked Colnect record). Fall back to a live DB lookup when the startup snapshot map
        // does not contain the assigned candidate id.
        let c = if let Some(existing) = right_map.get(&m.colnect_id) {
            existing.clone()
        } else {
            match load_right_candidate_by_colnect_id(conn, db_path, album_name, &m.colnect_id) {
                Ok(Some(candidate)) => candidate,
                Ok(None) => {
                    skipped_rows += 1;
                    skipped_details.push(format!(
                        "skipped rowid={} colnect_id={}: candidate not found in current review session",
                        m.left_rowid, m.colnect_id
                    ));
                    continue;
                }
                Err(e) => {
                    errors.push(format!(
                        "failed to load colnect_id={} for rowid={}: {}",
                        m.colnect_id, m.left_rowid, e
                    ));
                    continue;
                }
            }
        };

        let selected_catalog_code =
            crate::catalog::normalize_catalog_number(&m.selected_catalog_code.unwrap_or_default());
        let selected_catalog_type = m
            .selected_catalog_type
            .as_deref()
            .map(crate::catalog::normalize_catalog_type)
            .unwrap_or_else(|| {
                crate::catalog::infer_catalog_type_for_number(
                    &c.catalog_codes_text,
                    &selected_catalog_code,
                    &default_catalog_code,
                )
            });
        let selected_width = m.width.as_deref().unwrap_or(c.width.as_str());
        let selected_height = m.height.as_deref().unwrap_or(c.height.as_str());
        let match_uuid = uuid::Uuid::new_v4().to_string();
        let candidate_themes = if !c.themes.trim().is_empty() {
            c.themes.clone()
        } else {
            c.context.clone()
        };
        let (adopted_image_w, adopted_image_h): (Option<i64>, Option<i64>) =
            if !c.own_image_path.trim().is_empty() {
                let abs = album_dir_for_ui(db_path, album_name).join(c.own_image_path.trim());
                match image::image_dimensions(&abs) {
                    Ok((w, h)) if w > 0 && h > 0 => (Some(w as i64), Some(h as i64)),
                    _ => (None, None),
                }
            } else {
                (None, None)
            };

        let res = conn.execute(
            "UPDATE stamps
             SET sg_number = CASE WHEN ?1 = 1 AND TRIM(?2) != '' THEN ?2 ELSE sg_number END,
                 catalog_code = CASE WHEN ?1 = 1 AND TRIM(?2) != '' THEN ?3 ELSE catalog_code END,
                      year = CASE WHEN COALESCE(year, 0) = 0 AND ?55 > 0 THEN ?55 ELSE year END,
                      series = CASE WHEN ?4 = 1 AND ?5 != '' THEN ?5 ELSE series END,
                 uniq_key = lower(coalesce(country,'')) || '|' ||
                                     CASE WHEN ?4 = 1 AND ?5 != '' THEN ?5 ELSE coalesce(series,'') END || '|' ||
                            CASE WHEN ?1 = 1 AND TRIM(?2) != '' THEN ?2 ELSE coalesce(sg_number,'') END || '|' || ?54,
                      description = CASE WHEN ?6 = 1 AND ?7 != '' THEN ?7 ELSE description END,
                      watermark = CASE WHEN ?8 = 1 AND ?9 != '' THEN ?9 ELSE watermark END,
                      design = CASE WHEN ?10 = 1 AND ?11 != '' THEN ?11 ELSE design END,
                      engraving = CASE WHEN ?12 = 1 AND ?13 != '' THEN ?13 ELSE engraving END,
                      perforation = CASE WHEN ?14 = 1 AND ?15 != '' THEN ?15 ELSE perforation END,
                      context = CASE WHEN (?16 = 1 OR (?22 = 1 AND TRIM(COALESCE(context, '')) = '')) AND ?17 != '' THEN ?17 ELSE context END,
                      colnect_page_url = CASE WHEN ?18 = 1 AND ?19 != '' THEN ?19 ELSE colnect_page_url END,
                      original_image_url = CASE WHEN ?18 = 1 AND ?19 != '' THEN ?19 ELSE original_image_url END,
                      colnect_image_url = CASE WHEN ?20 = 1 AND ?21 != '' THEN ?21 ELSE colnect_image_url END,
                 remote_image_url = CASE
                          WHEN (?20 = 1) AND (?21 != '') AND (TRIM(COALESCE(remote_image_url, '')) = '' OR remote_image_url LIKE '%colnect.com/stamps/stamp/%') THEN ?21
                    ELSE remote_image_url
                 END,
                      colnect_id = CASE WHEN ?22 = 1 THEN ?23 ELSE colnect_id END,
                      colnect_name = CASE WHEN ?22 = 1 THEN ?24 ELSE colnect_name END,
                      colnect_catalog_codes = CASE WHEN ?22 = 1 THEN ?25 ELSE colnect_catalog_codes END,
                      colnect_country = CASE WHEN ?22 = 1 THEN ?26 ELSE colnect_country END,
                      colnect_width = CASE WHEN ?22 = 1 THEN ?27 ELSE colnect_width END,
                      colnect_height = CASE WHEN ?22 = 1 THEN ?28 ELSE colnect_height END,
                      colnect_format = CASE WHEN ?22 = 1 THEN ?29 ELSE colnect_format END,
                      colnect_emission = CASE WHEN ?22 = 1 THEN ?30 ELSE colnect_emission END,
                      colnect_printing = CASE WHEN ?22 = 1 THEN ?31 ELSE colnect_printing END,
                      colnect_paper = CASE WHEN ?22 = 1 THEN ?32 ELSE colnect_paper END,
                      colnect_gum = CASE WHEN ?22 = 1 THEN ?33 ELSE colnect_gum END,
                      colnect_ord_mi = CASE WHEN ?22 = 1 THEN ?34 ELSE colnect_ord_mi END,
                      colnect_ord_sn = CASE WHEN ?22 = 1 THEN ?35 ELSE colnect_ord_sn END,
                      colnect_ord_yt = CASE WHEN ?22 = 1 THEN ?36 ELSE colnect_ord_yt END,
                      colnect_ord_sg = CASE WHEN ?22 = 1 THEN ?37 ELSE colnect_ord_sg END,
                      colnect_expiry_date = CASE WHEN ?22 = 1 THEN ?38 ELSE colnect_expiry_date END,
                      colnect_print_run = CASE WHEN ?22 = 1 THEN ?39 ELSE colnect_print_run END,
                      colnect_face_value = CASE WHEN ?22 = 1 THEN ?40 ELSE colnect_face_value END,
                      colnect_currency = CASE WHEN ?22 = 1 THEN ?41 ELSE colnect_currency END,
                      colnect_colors = CASE WHEN ?22 = 1 THEN ?42 ELSE colnect_colors END,
                      colnect_parent_item = CASE WHEN ?22 = 1 THEN ?43 ELSE colnect_parent_item END,
                      colnect_variant = CASE WHEN ?22 = 1 THEN ?44 ELSE colnect_variant END,
                      colnect_overprint_variant = CASE WHEN ?22 = 1 THEN ?45 ELSE colnect_overprint_variant END,
                      colnect_score = CASE WHEN ?22 = 1 THEN ?46 ELSE colnect_score END,
                      colnect_accuracy = CASE WHEN ?22 = 1 THEN ?47 ELSE colnect_accuracy END,
                      colnect_list = CASE WHEN ?22 = 1 THEN ?48 ELSE colnect_list END,
                      colnect_quantity = CASE WHEN ?22 = 1 THEN ?49 ELSE colnect_quantity END,
                      colnect_condition = CASE WHEN ?22 = 1 THEN ?50 ELSE colnect_condition END,
                      colnect_public_note = CASE WHEN ?22 = 1 THEN ?51 ELSE colnect_public_note END,
                      colnect_private_note = CASE WHEN ?22 = 1 THEN ?52 ELSE colnect_private_note END,
                      image_width_px = CASE
                          WHEN TRIM(?56) != ''
                           AND (TRIM(COALESCE(image_path, '')) = '' OR LOWER(COALESCE(image_path, '')) LIKE 'images/no_image%')
                          THEN ?57
                          ELSE image_width_px
                      END,
                      image_height_px = CASE
                          WHEN TRIM(?56) != ''
                           AND (TRIM(COALESCE(image_path, '')) = '' OR LOWER(COALESCE(image_path, '')) LIKE 'images/no_image%')
                          THEN ?58
                          ELSE image_height_px
                      END,
                      image_path = CASE
                          WHEN TRIM(?56) != ''
                           AND (TRIM(COALESCE(image_path, '')) = '' OR LOWER(COALESCE(image_path, '')) LIKE 'images/no_image%')
                          THEN ?56
                          ELSE image_path
                      END
                 WHERE rowid = ?53",
            params![
                if fields.replace_sg_number { 1 } else { 0 },
                selected_catalog_code,
                selected_catalog_type,
                if fields.update_series { 1 } else { 0 },
                c.series,
                if fields.update_description { 1 } else { 0 },
                c.description,
                if fields.update_watermark { 1 } else { 0 },
                c.watermark,
                if fields.update_design { 1 } else { 0 },
                c.design,
                if fields.update_engraving { 1 } else { 0 },
                c.engraving,
                if fields.update_perforation { 1 } else { 0 },
                c.perforation,
                if fields.update_context { 1 } else { 0 },
                candidate_themes,
                if fields.update_colnect_links { 1 } else { 0 },
                c.page_url,
                if fields.update_colnect_image_url { 1 } else { 0 },
                c.image_url,
                if fields.update_colnect_metadata { 1 } else { 0 },
                c.colnect_id,
                c.name,
                c.catalog_codes_text,
                c.country,
                selected_width,
                selected_height,
                c.format,
                c.emission,
                c.printing,
                c.paper,
                c.gum,
                c.ord_mi,
                c.ord_sn,
                c.ord_yt,
                c.ord_sg,
                c.expiry_date,
                c.print_run,
                c.face_value,
                c.currency,
                c.colors,
                c.parent_item,
                c.variant,
                c.overprint_variant,
                c.score,
                c.accuracy,
                c.list,
                c.quantity,
                c.condition,
                c.public_note,
                c.private_note,
                m.left_rowid,
                match_uuid,
                c.year,
                c.own_image_path,
                adopted_image_w,
                adopted_image_h,
            ],
        );

        match res {
            Ok(n) if n > 0 => {
                updated_rows += 1;
                match mark_colnect_candidate_processed(conn, &m.colnect_id) {
                    Ok(_) => processed_colnect_ids.push(m.colnect_id.clone()),
                    Err(e) => errors.push(format!(
                        "updated rowid={} but failed to mark colnect_id={} processed: {}",
                        m.left_rowid, m.colnect_id, e
                    )),
                }
            }
            Ok(_) => {
                skipped_rows += 1;
                skipped_details.push(format!(
                    "skipped rowid={} colnect_id={}: no DB changes applied (selected fields may already match, or catalog number replace was not enabled)",
                    m.left_rowid, m.colnect_id
                ));
            }
            Err(e) => errors.push(format!(
                "failed to apply colnect_id={} to rowid={}: {}",
                m.colnect_id, m.left_rowid, e
            )),
        }
    }

    ApplyMatchesResponse {
        updated_rows,
        skipped_rows,
        skipped_details,
        processed_colnect_ids,
        errors,
    }
}

pub(in crate::review_ui) fn clear_left_colnect_link(
    conn: &Connection,
    db_path: &str,
    album_name: &str,
    req: ClearLeftColnectLinkRequest,
) -> ClearLeftColnectLinkResponse {
    if req.rowid <= 0 {
        return ClearLeftColnectLinkResponse {
            ok: false,
            message: "rowid is required".to_string(),
            updated_left: None,
            restored_colnect_id: None,
        };
    }

    let linked_colnect_id = conn
        .query_row(
            "SELECT COALESCE(colnect_id, '') FROM stamps WHERE rowid = ?1",
            params![req.rowid],
            |row| row.get::<_, String>(0),
        )
        .unwrap_or_default();

    let update_res = conn.execute(
        "UPDATE stamps
         SET colnect_page_url = '',
             colnect_image_url = '',
             colnect_id = '',
             colnect_name = '',
             colnect_catalog_codes = '',
             colnect_country = '',
             colnect_width = '',
             colnect_height = '',
             colnect_format = '',
             colnect_emission = '',
             colnect_printing = '',
             colnect_paper = '',
             colnect_gum = '',
             colnect_ord_mi = '',
             colnect_ord_sn = '',
             colnect_ord_yt = '',
             colnect_face_value = '',
             colnect_currency = '',
             colnect_ord_sg = '',
             colnect_expiry_date = '',
             colnect_print_run = '',
             colnect_colors = '',
             colnect_parent_item = '',
             colnect_variant = '',
             colnect_overprint_variant = '',
             colnect_score = '',
             colnect_accuracy = '',
             colnect_list = '',
             colnect_quantity = '',
             colnect_condition = '',
             colnect_public_note = '',
             colnect_private_note = ''
         WHERE rowid = ?1",
        params![req.rowid],
    );

    match update_res {
        Ok(0) => ClearLeftColnectLinkResponse {
            ok: false,
            message: format!("no stamp row found for rowid={}", req.rowid),
            updated_left: None,
            restored_colnect_id: None,
        },
        Ok(_) => {
            let restored_colnect_id = if linked_colnect_id.trim().is_empty() {
                None
            } else {
                let _ = restore_colnect_candidate_to_queue(conn, &linked_colnect_id);
                Some(linked_colnect_id.clone())
            };
            ClearLeftColnectLinkResponse {
                ok: true,
                message: if let Some(colnect_id) = restored_colnect_id.as_ref() {
                    format!(
                        "cleared linked Colnect data from rowid={} and returned {} to the candidate list",
                        req.rowid, colnect_id
                    )
                } else {
                    format!("rowid={} had no linked Colnect data to clear", req.rowid)
                },
                updated_left: load_left_stamp_by_rowid(conn, db_path, album_name, req.rowid)
                    .ok()
                    .flatten(),
                restored_colnect_id,
            }
        }
        Err(e) => ClearLeftColnectLinkResponse {
            ok: false,
            message: format!(
                "failed clearing Colnect data for rowid={}: {}",
                req.rowid, e
            ),
            updated_left: None,
            restored_colnect_id: None,
        },
    }
}
