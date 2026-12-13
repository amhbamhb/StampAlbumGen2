use super::*;
use rusqlite::{Connection, params};

pub(in crate::review_ui) fn save_stamp_native_style(
    conn: &Connection,
    req: SaveStampStyleRequest,
) -> SaveStampStyleResponse {
    let err_resp = |message: String, upgrade_required: bool| SaveStampStyleResponse {
        ok: false,
        message,
        updated_count: 0,
        native_style_json: String::new(),
        affected_rowids: Vec::new(),
        updated_styles: Vec::new(),
        upgrade_required,
    };
    if !crate::db_utils::migrations::table_has_column(conn, "stamps", "native_style_json") {
        return err_resp(
            "Your database needs a one-time optional update (with automatic backup & restore) before saving per-stamp Native PDF styles. Click 'Optional DB Update' to back up and update safely.".to_string(),
            true,
        );
    }
    if let Err(err_msg) = req.style.validate() {
        return err_resp(err_msg, false);
    }
    let tx = match conn.unchecked_transaction() {
        Ok(tx) => tx,
        Err(e) => {
            return err_resp(format!("Failed to start style transaction: {}", e), false);
        }
    };
    let build_merged_for_row = |rowid: i64| -> Result<String, String> {
        let existing: String = tx
            .query_row(
                "SELECT COALESCE(native_style_json, '') FROM stamps WHERE rowid = ?1",
                params![rowid],
                |r| r.get(0),
            )
            .map_err(|e| format!("Stamp rowid={} not found: {}", rowid, e))?;
        let mut merged_style = req.style.clone();
        if merged_style.field_visibility.is_empty() {
            merged_style.field_visibility =
                crate::native_pdf::stamp_style::field_visibility_from_json(&existing);
        }
        Ok(merged_style.to_json_string())
    };
    let visual_is_empty = req.style.to_json_string().is_empty();
    if req.apply_to_series {
        let lookup: Result<(String, i64), _> = tx.query_row(
            "SELECT COALESCE(series, ''), COALESCE(year, 0) FROM stamps WHERE rowid = ?1 LIMIT 1",
            params![req.rowid],
            |r| Ok((r.get(0)?, r.get(1)?)),
        );
        let (series, year) = match lookup {
            Ok(v) => v,
            Err(e) => {
                return err_resp(format!("Stamp rowid={} not found: {}", req.rowid, e), false);
            }
        };
        if series.trim().is_empty() {
            return err_resp(
                "Cannot apply style to series: this stamp has no series name.".to_string(),
                false,
            );
        }
        let affected_rowids: Vec<i64> = match tx.prepare(
            "SELECT rowid FROM stamps WHERE COALESCE(series, '') = ?1 AND COALESCE(year, 0) = ?2",
        ) {
            Ok(mut stmt) => match stmt.query_map(params![series, year], |r| r.get::<_, i64>(0)) {
                Ok(rows) => rows.flatten().collect(),
                Err(e) => {
                    return err_resp(format!("Failed to list series stamps: {}", e), false);
                }
            },
            Err(e) => {
                return err_resp(format!("Failed to query series stamps: {}", e), false);
            }
        };
        let mut updated = 0usize;
        let mut primary_json = String::new();
        let mut updated_styles = Vec::with_capacity(affected_rowids.len());
        for &rid in &affected_rowids {
            let merged_json = match build_merged_for_row(rid) {
                Ok(v) => v,
                Err(msg) => return err_resp(msg, false),
            };
            if rid == req.rowid {
                primary_json = merged_json.clone();
            }
            match tx.execute(
                "UPDATE stamps SET native_style_json = ?1 WHERE rowid = ?2",
                params![merged_json, rid],
            ) {
                Ok(0) => {
                    return err_resp(format!("Stamp rowid={} not found.", rid), false);
                }
                Ok(n) => {
                    updated += n;
                    updated_styles.push((rid, merged_json));
                }
                Err(e) => {
                    return err_resp(
                        format!("Failed to save series style to SQLite DB: {}", e),
                        false,
                    );
                }
            }
        }
        if let Err(e) = tx.commit() {
            return err_resp(format!("Failed to commit series style: {}", e), false);
        }
        SaveStampStyleResponse {
            ok: true,
            message: if visual_is_empty {
                format!(
                    "Cleared custom Native PDF style for {} stamp(s) in series.",
                    updated
                )
            } else {
                format!("Saved Native PDF style for {} stamp(s) in series.", updated)
            },
            updated_count: updated,
            native_style_json: primary_json,
            affected_rowids,
            updated_styles,
            upgrade_required: false,
        }
    } else {
        let json_str = match build_merged_for_row(req.rowid) {
            Ok(v) => v,
            Err(msg) => return err_resp(msg, false),
        };
        match tx.execute(
            "UPDATE stamps SET native_style_json = ?1 WHERE rowid = ?2",
            params![json_str, req.rowid],
        ) {
            Ok(0) => err_resp(format!("Stamp rowid={} not found.", req.rowid), false),
            Ok(updated) => {
                if let Err(e) = tx.commit() {
                    return err_resp(format!("Failed to commit stamp style: {}", e), false);
                }
                SaveStampStyleResponse {
                    ok: true,
                    message: if visual_is_empty {
                        format!(
                            "Reset Native PDF style to album defaults for rowid={}.",
                            req.rowid
                        )
                    } else {
                        format!(
                            "Saved Native PDF style to SQLite DB for rowid={}.",
                            req.rowid
                        )
                    },
                    updated_count: updated,
                    native_style_json: json_str.clone(),
                    affected_rowids: vec![req.rowid],
                    updated_styles: vec![(req.rowid, json_str)],
                    upgrade_required: false,
                }
            }
            Err(e) => err_resp(
                format!("Failed to save stamp style to SQLite DB: {}", e),
                false,
            ),
        }
    }
}

pub(in crate::review_ui) fn save_stamp_field_visibility(
    conn: &Connection,
    req: SaveFieldVisibilityRequest,
) -> SaveFieldVisibilityResponse {
    let err_resp = |message: String, upgrade_required: bool| SaveFieldVisibilityResponse {
        ok: false,
        message,
        updated_count: 0,
        affected_rowids: Vec::new(),
        updated_styles: Vec::new(),
        upgrade_required,
    };
    if !crate::db_utils::migrations::table_has_column(conn, "stamps", "native_style_json") {
        return err_resp(
            "Your database needs a one-time optional update (with automatic backup & restore) before saving per-stamp print field toggles. Click 'Optional DB Update' to back up and update safely.".to_string(),
            true,
        );
    }
    let tx = match conn.unchecked_transaction() {
        Ok(tx) => tx,
        Err(e) => {
            return err_resp(
                format!("Failed to start print field toggles transaction: {}", e),
                false,
            );
        }
    };
    let norm_vis =
        crate::native_pdf::stamp_style::normalize_field_visibility_map(&req.field_visibility);
    let target_rowids: Vec<i64> = if req.apply_to_series {
        let lookup: Result<(String, i64), _> = tx.query_row(
            "SELECT COALESCE(series, ''), COALESCE(year, 0) FROM stamps WHERE rowid = ?1 LIMIT 1",
            params![req.rowid],
            |r| Ok((r.get(0)?, r.get(1)?)),
        );
        let (series, year) = match lookup {
            Ok(v) => v,
            Err(e) => {
                return err_resp(format!("Stamp rowid={} not found: {}", req.rowid, e), false);
            }
        };
        if series.trim().is_empty() {
            return err_resp(
                "Cannot apply print toggles to series: this stamp has no series name.".to_string(),
                false,
            );
        }
        match tx.prepare(
            "SELECT rowid FROM stamps WHERE COALESCE(series, '') = ?1 AND COALESCE(year, 0) = ?2",
        ) {
            Ok(mut stmt) => match stmt.query_map(params![series, year], |r| r.get::<_, i64>(0)) {
                Ok(rows) => rows.flatten().collect(),
                Err(e) => {
                    return err_resp(format!("Failed to list series stamps: {}", e), false);
                }
            },
            Err(e) => {
                return err_resp(format!("Failed to query series stamps: {}", e), false);
            }
        }
    } else {
        vec![req.rowid]
    };

    let mut updated = 0usize;
    let mut updated_styles = Vec::with_capacity(target_rowids.len());
    for &rid in &target_rowids {
        let existing: String = match tx.query_row(
            "SELECT COALESCE(native_style_json, '') FROM stamps WHERE rowid = ?1",
            params![rid],
            |r| r.get(0),
        ) {
            Ok(v) => v,
            Err(e) => {
                return err_resp(format!("Stamp rowid={} not found: {}", rid, e), false);
            }
        };
        let merged =
            crate::native_pdf::stamp_style::merge_field_visibility_into_json(&existing, &norm_vis);
        match tx.execute(
            "UPDATE stamps SET native_style_json = ?1 WHERE rowid = ?2",
            params![merged, rid],
        ) {
            Ok(0) => {
                return err_resp(format!("Stamp rowid={} not found.", rid), false);
            }
            Ok(n) => {
                updated += n;
                updated_styles.push((rid, merged));
            }
            Err(e) => {
                return err_resp(format!("Failed saving print field toggles: {}", e), false);
            }
        }
    }

    if let Err(e) = tx.commit() {
        return err_resp(
            format!("Failed committing print field toggles: {}", e),
            false,
        );
    }

    let message = if req.apply_to_series {
        if norm_vis.is_empty() {
            format!(
                "Reset print field toggles to config.toml defaults for {} stamp(s) in series.",
                updated
            )
        } else {
            format!(
                "Applied {} print field toggle override(s) to {} stamp(s) in series.",
                norm_vis.len(),
                updated
            )
        }
    } else if norm_vis.is_empty() {
        format!(
            "Reset print field toggles to config.toml defaults for rowid={}.",
            req.rowid
        )
    } else {
        format!(
            "Saved {} print field toggle override(s) for rowid={}.",
            norm_vis.len(),
            req.rowid
        )
    };
    SaveFieldVisibilityResponse {
        ok: true,
        message,
        updated_count: updated,
        affected_rowids: target_rowids,
        updated_styles,
        upgrade_required: false,
    }
}
