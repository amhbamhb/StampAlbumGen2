use super::*;
use rusqlite::{Connection, params};

pub(in crate::review_ui) fn query_stamp_image_path(
    conn: &Connection,
    rowid: i64,
) -> Result<String, String> {
    conn.query_row(
        "SELECT COALESCE(image_path, '') FROM stamps WHERE rowid = ?1",
        params![rowid],
        |row| row.get::<_, String>(0),
    )
    .map_err(|e| format!("failed to read image path from row {}: {}", rowid, e))
}

impl<'a> LeftEditorImageInput<'a> {
    fn for_save(req: &'a SaveLeftStampRequest, existing_image_path: &'a str) -> Self {
        Self {
            image_mode: req.image_mode.as_deref(),
            source_rowid: Some(req.rowid),
            current_image_path: Some(existing_image_path),
            upload_data_url: req.upload_data_url.as_deref(),
            upload_filename: req.upload_filename.as_deref(),
            file_token: &req.sg_number,
        }
    }

    fn for_add(req: &'a AddLeftStampRequest) -> Self {
        Self {
            image_mode: req.image_mode.as_deref(),
            source_rowid: req.source_rowid,
            current_image_path: None,
            upload_data_url: req.upload_data_url.as_deref(),
            upload_filename: req.upload_filename.as_deref(),
            file_token: &req.sg_number,
        }
    }
}

struct LeftEditorImageInput<'a> {
    image_mode: Option<&'a str>,
    source_rowid: Option<i64>,
    current_image_path: Option<&'a str>,
    upload_data_url: Option<&'a str>,
    upload_filename: Option<&'a str>,
    file_token: &'a str,
}

fn resolve_left_editor_image_path(
    conn: &Connection,
    db_path: &str,
    album_name: &str,
    input: LeftEditorImageInput<'_>,
) -> Result<String, String> {
    let mode = input
        .image_mode
        .unwrap_or(if input.current_image_path.is_some() {
            "keep"
        } else {
            "current_left"
        })
        .trim()
        .to_ascii_lowercase();

    match mode.as_str() {
        "keep" => Ok(input.current_image_path.unwrap_or("").trim().to_string()),
        "current_left" => {
            let Some(rowid) = input.source_rowid else {
                return Err("current-left image mode requires a source row".to_string());
            };
            let image_path = query_stamp_image_path(conn, rowid)?;
            if image_path.trim().is_empty() {
                return Err(format!("source row {} has no image to reuse", rowid));
            }
            Ok(image_path)
        }
        "upload" => {
            let Some(data_url) = input.upload_data_url else {
                return Err("upload image mode requires an uploaded file".to_string());
            };
            store_uploaded_image_from_data_url(
                db_path,
                album_name,
                input.file_token,
                data_url,
                input.upload_filename,
            )
        }
        other => Err(format!("unsupported image mode: {}", other)),
    }
}

pub(in crate::review_ui) fn save_left_stamp(
    conn: &Connection,
    db_path: &str,
    album_name: &str,
    req: SaveLeftStampRequest,
) -> SaveLeftStampResponse {
    if req.rowid <= 0 {
        return SaveLeftStampResponse {
            ok: false,
            message: "rowid is required".to_string(),
            updated_left: None,
        };
    }
    if req.sg_number.trim().is_empty() {
        return SaveLeftStampResponse {
            ok: false,
            message: "Catalog number / reference code is required".to_string(),
            updated_left: None,
        };
    }

    let existing_image_path = match query_stamp_image_path(conn, req.rowid) {
        Ok(value) => value,
        Err(message) => {
            return SaveLeftStampResponse {
                ok: false,
                message,
                updated_left: None,
            };
        }
    };

    // save_left_stamp
    let image_path = match resolve_left_editor_image_path(
        conn,
        db_path,
        album_name,
        LeftEditorImageInput::for_save(&req, existing_image_path.as_str()),
    ) {
        Ok(value) => value,
        Err(message) => {
            return SaveLeftStampResponse {
                ok: false,
                message,
                updated_left: None,
            };
        }
    };

    let resolved_colnect_width = if req.colnect_width.trim().is_empty() {
        req.width.trim().to_string()
    } else {
        req.colnect_width.trim().to_string()
    };
    let resolved_colnect_height = if req.colnect_height.trim().is_empty() {
        req.height.trim().to_string()
    } else {
        req.colnect_height.trim().to_string()
    };

    let edit_uuid = uuid::Uuid::new_v4().to_string();
    let tx = match conn.unchecked_transaction() {
        Ok(tx) => tx,
        Err(e) => {
            return SaveLeftStampResponse {
                ok: false,
                message: format!("failed to start transaction for rowid={}: {}", req.rowid, e),
                updated_left: None,
            };
        }
    };
    let update_res = tx.execute(
        "UPDATE stamps
         SET sg_number = ?1,
             catalog_code = ?2,
             year = ?3,
             series = ?4,
             description = ?5,
             watermark = ?6,
             design = ?7,
             engraving = ?8,
             perforation = ?9,
             context = ?10,
             image_path = ?11,
             colnect_page_url = ?12,
             colnect_image_url = ?13,
             colnect_id = ?14,
             colnect_name = ?15,
             colnect_catalog_codes = ?16,
             colnect_country = ?17,
             colnect_width = ?18,
             colnect_height = ?19,
             colnect_format = ?20,
             colnect_emission = ?21,
             colnect_printing = ?22,
             colnect_paper = ?23,
             colnect_gum = ?24,
             colnect_ord_mi = ?25,
             colnect_ord_sn = ?26,
             colnect_ord_yt = ?27,
             colnect_face_value = ?28,
             colnect_currency = ?29,
             colnect_ord_sg = ?30,
             colnect_expiry_date = ?31,
             colnect_print_run = ?32,
             colnect_colors = ?33,
             colnect_parent_item = ?34,
             colnect_variant = ?35,
             colnect_overprint_variant = ?36,
             colnect_score = ?37,
             colnect_accuracy = ?38,
             colnect_list = ?39,
             colnect_quantity = ?40,
             colnect_condition = ?41,
             colnect_public_note = ?42,
             colnect_private_note = ?43,
             uniq_key = lower(coalesce(country, '')) || '|' || ?4 || '|' || ?1 || '|' || ?45
         WHERE rowid = ?44",
        params![
            req.sg_number.trim(),
            crate::catalog::normalize_catalog_type(&req.catalog_code),
            req.year,
            req.series.trim(),
            req.description.trim(),
            req.watermark.trim(),
            req.design.trim(),
            req.engraving.trim(),
            req.perforation.trim(),
            req.context.trim(),
            image_path,
            req.colnect_page_url.trim(),
            req.colnect_image_url.trim(),
            req.colnect_id.trim(),
            req.colnect_name.trim(),
            req.colnect_catalog_codes.trim(),
            req.colnect_country.trim(),
            resolved_colnect_width,
            resolved_colnect_height,
            req.colnect_format.trim(),
            req.colnect_emission.trim(),
            req.colnect_printing.trim(),
            req.colnect_paper.trim(),
            req.colnect_gum.trim(),
            req.colnect_ord_mi.trim(),
            req.colnect_ord_sn.trim(),
            req.colnect_ord_yt.trim(),
            req.colnect_face_value.trim(),
            req.colnect_currency.trim(),
            req.colnect_ord_sg.trim(),
            req.colnect_expiry_date.trim(),
            req.colnect_print_run.trim(),
            req.colnect_colors.trim(),
            req.colnect_parent_item.trim(),
            req.colnect_variant.trim(),
            req.colnect_overprint_variant.trim(),
            req.colnect_score.trim(),
            req.colnect_accuracy.trim(),
            req.colnect_list.trim(),
            req.colnect_quantity.trim(),
            req.colnect_condition.trim(),
            req.colnect_public_note.trim(),
            req.colnect_private_note.trim(),
            req.rowid,
            edit_uuid,
        ],
    );

    match update_res {
        Ok(0) => SaveLeftStampResponse {
            ok: false,
            message: format!("no stamp row found for rowid={}", req.rowid),
            updated_left: None,
        },
        Ok(_) => {
            let mut msg = format!("updated base stamp rowid={}", req.rowid);
            if let Some(ref vis) = req.field_visibility {
                if crate::db_utils::migrations::table_has_column(&tx, "stamps", "native_style_json")
                {
                    let existing: String = tx
                        .query_row(
                            "SELECT COALESCE(native_style_json, '') FROM stamps WHERE rowid = ?1",
                            params![req.rowid],
                            |r| r.get(0),
                        )
                        .unwrap_or_default();
                    let merged = crate::native_pdf::stamp_style::merge_field_visibility_into_json(
                        &existing, vis,
                    );
                    if let Err(e) = tx.execute(
                        "UPDATE stamps SET native_style_json = ?1 WHERE rowid = ?2",
                        params![merged, req.rowid],
                    ) {
                        return SaveLeftStampResponse {
                            ok: false,
                            message: format!(
                                "failed to save print field toggles for rowid={}: {}",
                                req.rowid, e
                            ),
                            updated_left: None,
                        };
                    }
                } else if !vis.is_empty() {
                    msg = format!(
                        "updated base stamp rowid={} (run Optional DB Update to save print field toggles)",
                        req.rowid
                    );
                }
            }
            if let Err(e) = tx.commit() {
                return SaveLeftStampResponse {
                    ok: false,
                    message: format!("failed to commit update for rowid={}: {}", req.rowid, e),
                    updated_left: None,
                };
            }
            if image_path != existing_image_path {
                bump_image_upload_generation_for_left(db_path, album_name, req.rowid);
            }
            SaveLeftStampResponse {
                ok: true,
                message: msg,
                updated_left: load_left_stamp_by_rowid(conn, db_path, album_name, req.rowid)
                    .ok()
                    .flatten(),
            }
        }
        Err(e) => SaveLeftStampResponse {
            ok: false,
            message: format!("failed to update rowid={}: {}", req.rowid, e),
            updated_left: None,
        },
    }
}

pub(in crate::review_ui) fn add_left_stamp(
    conn: &Connection,
    db_path: &str,
    album_name: &str,
    req: AddLeftStampRequest,
) -> AddLeftStampResponse {
    if req.sg_number.trim().is_empty() {
        return AddLeftStampResponse {
            ok: false,
            message: "Catalog number / reference code is required".to_string(),
            added_left: None,
        };
    }

    let country = req
        .source_rowid
        .and_then(|rowid| {
            conn.query_row(
                "SELECT COALESCE(country, '') FROM stamps WHERE rowid = ?1",
                params![rowid],
                |row| row.get::<_, String>(0),
            )
            .ok()
        })
        .filter(|value| !value.trim().is_empty())
        .unwrap_or_else(|| album_name.to_string());

    // add_left_stamp
    let image_path = match resolve_left_editor_image_path(
        conn,
        db_path,
        album_name,
        LeftEditorImageInput::for_add(&req),
    ) {
        Ok(value) => value,
        Err(message) => {
            return AddLeftStampResponse {
                ok: false,
                message,
                added_left: None,
            };
        }
    };

    let catalog_code = {
        let requested = crate::catalog::normalize_catalog_type(&req.catalog_code);
        if requested.is_empty() {
            load_album_config(db_path, album_name).effective_default_catalog_code()
        } else {
            requested
        }
    };
    let series = req.series.trim().to_string();
    let sg_number = req.sg_number.trim().to_string();
    let random_id = uuid::Uuid::new_v4().to_string();
    let uniq_key = format!(
        "{}|{}|{}|{}",
        country.trim().to_ascii_lowercase(),
        series,
        sg_number,
        random_id
    );

    let resolved_colnect_width = if req.colnect_width.trim().is_empty() {
        req.width.trim().to_string()
    } else {
        req.colnect_width.trim().to_string()
    };
    let resolved_colnect_height = if req.colnect_height.trim().is_empty() {
        req.height.trim().to_string()
    } else {
        req.colnect_height.trim().to_string()
    };

    let tx = match conn.unchecked_transaction() {
        Ok(tx) => tx,
        Err(e) => {
            return AddLeftStampResponse {
                ok: false,
                message: format!("failed to start transaction: {}", e),
                added_left: None,
            };
        }
    };
    let insert_res = tx.execute(
        "INSERT INTO stamps (
            country, series, year, sg_number, catalog_code, uniq_key,
            description, image_path, watermark, design, engraving, perforation, context,
            colnect_page_url, colnect_image_url, colnect_id, colnect_name,
            colnect_catalog_codes, colnect_country, colnect_width, colnect_height,
            colnect_format, colnect_emission, colnect_printing, colnect_paper,
            colnect_gum, colnect_ord_mi, colnect_ord_sn, colnect_ord_yt,
            colnect_face_value, colnect_currency, colnect_ord_sg, colnect_expiry_date,
            colnect_print_run, colnect_colors, colnect_parent_item, colnect_variant,
            colnect_overprint_variant, colnect_score, colnect_accuracy, colnect_list,
            colnect_quantity, colnect_condition, colnect_public_note, colnect_private_note
         ) VALUES (
            ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13,
            ?14, ?15, ?16, ?17, ?18, ?19, ?20, ?21,
            ?22, ?23, ?24, ?25, ?26, ?27, ?28, ?29,
            ?30, ?31, ?32, ?33, ?34, ?35, ?36, ?37,
                ?38, ?39, ?40, ?41, ?42, ?43, ?44, ?45
         )",
        params![
            country,
            series,
            req.year,
            sg_number,
            catalog_code,
            uniq_key,
            req.description.trim(),
            image_path,
            req.watermark.trim(),
            req.design.trim(),
            req.engraving.trim(),
            req.perforation.trim(),
            req.context.trim(),
            req.colnect_page_url.trim(),
            req.colnect_image_url.trim(),
            req.colnect_id.trim(),
            req.colnect_name.trim(),
            req.colnect_catalog_codes.trim(),
            req.colnect_country.trim(),
            resolved_colnect_width,
            resolved_colnect_height,
            req.colnect_format.trim(),
            req.colnect_emission.trim(),
            req.colnect_printing.trim(),
            req.colnect_paper.trim(),
            req.colnect_gum.trim(),
            req.colnect_ord_mi.trim(),
            req.colnect_ord_sn.trim(),
            req.colnect_ord_yt.trim(),
            req.colnect_face_value.trim(),
            req.colnect_currency.trim(),
            req.colnect_ord_sg.trim(),
            req.colnect_expiry_date.trim(),
            req.colnect_print_run.trim(),
            req.colnect_colors.trim(),
            req.colnect_parent_item.trim(),
            req.colnect_variant.trim(),
            req.colnect_overprint_variant.trim(),
            req.colnect_score.trim(),
            req.colnect_accuracy.trim(),
            req.colnect_list.trim(),
            req.colnect_quantity.trim(),
            req.colnect_condition.trim(),
            req.colnect_public_note.trim(),
            req.colnect_private_note.trim(),
        ],
    );

    match insert_res {
        Ok(_) => {
            let rowid = tx.last_insert_rowid();
            let mut msg = format!("added base/reference item rowid={}", rowid);
            if let Some(ref vis) = req.field_visibility
                && !vis.is_empty()
            {
                if crate::db_utils::migrations::table_has_column(&tx, "stamps", "native_style_json")
                {
                    let merged =
                        crate::native_pdf::stamp_style::merge_field_visibility_into_json("", vis);
                    if let Err(e) = tx.execute(
                        "UPDATE stamps SET native_style_json = ?1 WHERE rowid = ?2",
                        params![merged, rowid],
                    ) {
                        return AddLeftStampResponse {
                            ok: false,
                            message: format!(
                                "failed to save print field toggles for new item: {}",
                                e
                            ),
                            added_left: None,
                        };
                    }
                } else {
                    msg = format!(
                        "added base/reference item rowid={} (run Optional DB Update to save print field toggles)",
                        rowid
                    );
                }
            }
            if let Err(e) = tx.commit() {
                return AddLeftStampResponse {
                    ok: false,
                    message: format!("failed to commit new base/reference item: {}", e),
                    added_left: None,
                };
            }
            AddLeftStampResponse {
                ok: true,
                message: msg,
                added_left: load_left_stamp_by_rowid(conn, db_path, album_name, rowid)
                    .ok()
                    .flatten(),
            }
        }
        Err(e) => AddLeftStampResponse {
            ok: false,
            message: format!("failed to add base/reference item: {}", e),
            added_left: None,
        },
    }
}

pub(in crate::review_ui) fn delete_left_stamp(
    conn: &Connection,
    req: DeleteLeftStampRequest,
) -> DeleteLeftStampResponse {
    if req.rowid <= 0 {
        return DeleteLeftStampResponse {
            ok: false,
            message: "rowid is required".to_string(),
            deleted_rowid: None,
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

    match conn.execute("DELETE FROM stamps WHERE rowid = ?1", params![req.rowid]) {
        Ok(0) => DeleteLeftStampResponse {
            ok: false,
            message: format!("no stamp row found for rowid={}", req.rowid),
            deleted_rowid: None,
            restored_colnect_id: None,
        },
        Ok(_) => {
            let restored_colnect_id = if linked_colnect_id.trim().is_empty() {
                None
            } else {
                let _ = restore_colnect_candidate_to_queue(conn, &linked_colnect_id);
                Some(linked_colnect_id.clone())
            };
            DeleteLeftStampResponse {
                ok: true,
                message: format!("deleted base stamp rowid={}", req.rowid),
                deleted_rowid: Some(req.rowid),
                restored_colnect_id,
            }
        }
        Err(e) => DeleteLeftStampResponse {
            ok: false,
            message: format!("failed to delete rowid={}: {}", req.rowid, e),
            deleted_rowid: None,
            restored_colnect_id: None,
        },
    }
}
