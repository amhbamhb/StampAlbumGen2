use super::*;
use rusqlite::{Connection, params};

fn has_nonempty_opt(v: &Option<String>) -> bool {
    v.as_deref().is_some_and(|s| !s.trim().is_empty())
}

fn apply_stored_left_image(
    conn: &Connection,
    db_path: &str,
    album_name: &str,
    rowid: i64,
    stored: StoredUploadedImage,
) -> UploadLeftImageResponse {
    let target = RemoteImageUploadTarget::Left {
        rowid,
        sg_token: String::new(),
    };
    if let Err(message) = commit_sync_uploaded_image(conn, db_path, album_name, &target, &stored) {
        return UploadLeftImageResponse {
            ok: false,
            message,
            updated_left: None,
            pending: None,
            job_id: None,
        };
    }

    let updated_left = load_left_stamp_by_rowid(conn, db_path, album_name, rowid)
        .ok()
        .flatten();
    UploadLeftImageResponse {
        ok: true,
        message: format!("Saved base stamp image ({})", stored.rel_path),
        updated_left,
        pending: None,
        job_id: None,
    }
}

fn apply_stored_right_image(
    conn: &Connection,
    db_path: &str,
    album_name: &str,
    colnect_id: String,
    stored: StoredUploadedImage,
    right_map: &mut HashMap<String, RightCandidate>,
) -> UploadRightImageResponse {
    let target = RemoteImageUploadTarget::Right {
        colnect_id: colnect_id.clone(),
    };
    if let Err(message) = commit_sync_uploaded_image(conn, db_path, album_name, &target, &stored) {
        return UploadRightImageResponse {
            ok: false,
            message,
            colnect_id,
            image_path: String::new(),
            image_abs: String::new(),
            pending: None,
            job_id: None,
        };
    }

    let image_abs = resolve_image_abs(db_path, album_name, &stored.rel_path);
    if let Some(candidate) = right_map.get_mut(&colnect_id) {
        candidate.image_path = stored.rel_path.clone();
        candidate.own_image_path = stored.rel_path.clone();
        candidate.image_abs = image_abs.clone();
    }

    UploadRightImageResponse {
        ok: true,
        message: format!("Saved Colnect candidate image ({})", stored.rel_path),
        colnect_id,
        image_path: stored.rel_path,
        image_abs,
        pending: None,
        job_id: None,
    }
}

fn lookup_left_sg_token(conn: &Connection, rowid: i64) -> Result<String, String> {
    if rowid <= 0 {
        return Err("rowid is required".to_string());
    }
    conn.query_row(
        "SELECT COALESCE(sg_number, '') FROM stamps WHERE rowid = ?1",
        params![rowid],
        |row| row.get::<_, String>(0),
    )
    .map(|v| {
        if v.trim().is_empty() {
            format!("row_{}", rowid)
        } else {
            v
        }
    })
    .map_err(|e| format!("base stamp row {} not found: {}", rowid, e))
}

fn validate_right_candidate_for_upload(conn: &Connection, colnect_id: &str) -> Result<(), String> {
    if colnect_id.is_empty() {
        return Err("colnect_id is required".to_string());
    }
    let exists: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM colnect_stamps WHERE COALESCE(colnect_id, '') = ?1",
            params![colnect_id],
            |row| row.get(0),
        )
        .unwrap_or(0);
    if exists <= 0 {
        return Err(format!("Colnect candidate {} not found", colnect_id));
    }
    if !crate::db_utils::migrations::table_has_column(conn, "colnect_stamps", "image_path") {
        conn.execute(
            "ALTER TABLE colnect_stamps ADD COLUMN image_path TEXT DEFAULT ''",
            [],
        )
        .map_err(|e| format!("failed adding image_path column to colnect_stamps: {}", e))?;
    }
    Ok(())
}

pub(in crate::review_ui) fn upload_left_image_async_aware(
    conn: &Connection,
    db_path: &str,
    album_name: &str,
    req: UploadLeftImageRequest,
) -> UploadLeftImageResponse {
    if !has_nonempty_opt(&req.source_image_path)
        && !has_nonempty_opt(&req.upload_data_url)
        && let Some(url) = req
            .image_url
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
    {
        let sg_token = match lookup_left_sg_token(conn, req.rowid) {
            Ok(v) => v,
            Err(message) => {
                return UploadLeftImageResponse {
                    ok: false,
                    message,
                    updated_left: None,
                    pending: None,
                    job_id: None,
                };
            }
        };
        return match start_remote_image_upload_job(
            RemoteImageUploadTarget::Left {
                rowid: req.rowid,
                sg_token,
            },
            db_path,
            album_name,
            url,
        ) {
            Ok(job_id) => UploadLeftImageResponse {
                ok: true,
                message: "Downloading image from browser link...".to_string(),
                updated_left: None,
                pending: Some(true),
                job_id: Some(job_id),
            },
            Err(message) => UploadLeftImageResponse {
                ok: false,
                message,
                updated_left: None,
                pending: None,
                job_id: None,
            },
        };
    }

    upload_left_image(conn, db_path, album_name, req)
}

pub(in crate::review_ui) fn upload_right_image_async_aware(
    conn: &Connection,
    db_path: &str,
    album_name: &str,
    req: UploadRightImageRequest,
    right_map: &mut HashMap<String, RightCandidate>,
) -> UploadRightImageResponse {
    if !has_nonempty_opt(&req.source_image_path)
        && !has_nonempty_opt(&req.upload_data_url)
        && let Some(url) = req
            .image_url
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
    {
        let colnect_id = req.colnect_id.trim().to_string();
        if let Err(message) = validate_right_candidate_for_upload(conn, &colnect_id) {
            return UploadRightImageResponse {
                ok: false,
                message,
                colnect_id,
                image_path: String::new(),
                image_abs: String::new(),
                pending: None,
                job_id: None,
            };
        }
        return match start_remote_image_upload_job(
            RemoteImageUploadTarget::Right {
                colnect_id: colnect_id.clone(),
            },
            db_path,
            album_name,
            url,
        ) {
            Ok(job_id) => UploadRightImageResponse {
                ok: true,
                message: "Downloading image from browser link...".to_string(),
                colnect_id,
                image_path: String::new(),
                image_abs: String::new(),
                pending: Some(true),
                job_id: Some(job_id),
            },
            Err(message) => UploadRightImageResponse {
                ok: false,
                message,
                colnect_id,
                image_path: String::new(),
                image_abs: String::new(),
                pending: None,
                job_id: None,
            },
        };
    }

    upload_right_image(conn, db_path, album_name, req, right_map)
}

pub(in crate::review_ui) fn poll_image_upload_status(
    conn: &Connection,
    db_path: &str,
    album_name: &str,
    job_id: &str,
    right_map: &mut HashMap<String, RightCandidate>,
) -> ImageUploadStatusResponse {
    match poll_remote_image_upload_job(job_id, db_path, album_name) {
        RemoteImageJobPoll::Pending { side } => ImageUploadStatusResponse {
            ok: true,
            pending: true,
            side: side.to_string(),
            message: "Downloading image...".to_string(),
            updated_left: None,
            colnect_id: None,
            image_path: None,
            image_abs: None,
        },
        RemoteImageJobPoll::AlbumMismatch => ImageUploadStatusResponse {
            ok: false,
            pending: false,
            side: String::new(),
            message: "Image upload job belongs to a different album or database".to_string(),
            updated_left: None,
            colnect_id: None,
            image_path: None,
            image_abs: None,
        },
        RemoteImageJobPoll::NotFound => ImageUploadStatusResponse {
            ok: false,
            pending: false,
            side: String::new(),
            message: "Image upload job not found or expired".to_string(),
            updated_left: None,
            colnect_id: None,
            image_path: None,
            image_abs: None,
        },
        RemoteImageJobPoll::Completed { target, result } => match (target, result) {
            (RemoteImageUploadTarget::Left { rowid, .. }, Ok(stored)) => {
                let updated_left = load_left_stamp_by_rowid(conn, db_path, album_name, rowid)
                    .ok()
                    .flatten();
                ImageUploadStatusResponse {
                    ok: true,
                    pending: false,
                    side: "left".to_string(),
                    message: format!("Saved base stamp image ({})", stored.rel_path),
                    updated_left,
                    colnect_id: None,
                    image_path: None,
                    image_abs: None,
                }
            }
            (RemoteImageUploadTarget::Left { .. }, Err(message)) => ImageUploadStatusResponse {
                ok: false,
                pending: false,
                side: "left".to_string(),
                message,
                updated_left: None,
                colnect_id: None,
                image_path: None,
                image_abs: None,
            },
            (RemoteImageUploadTarget::Right { colnect_id }, Ok(stored)) => {
                let image_abs = resolve_image_abs(db_path, album_name, &stored.rel_path);
                if let Some(candidate) = right_map.get_mut(&colnect_id) {
                    candidate.image_path = stored.rel_path.clone();
                    candidate.own_image_path = stored.rel_path.clone();
                    candidate.image_abs = image_abs.clone();
                }
                ImageUploadStatusResponse {
                    ok: true,
                    pending: false,
                    side: "right".to_string(),
                    message: format!("Saved Colnect candidate image ({})", stored.rel_path),
                    updated_left: None,
                    colnect_id: Some(colnect_id),
                    image_path: Some(stored.rel_path),
                    image_abs: Some(image_abs),
                }
            }
            (RemoteImageUploadTarget::Right { colnect_id }, Err(message)) => {
                ImageUploadStatusResponse {
                    ok: false,
                    pending: false,
                    side: "right".to_string(),
                    message,
                    updated_left: None,
                    colnect_id: Some(colnect_id),
                    image_path: None,
                    image_abs: None,
                }
            }
        },
    }
}

pub(in crate::review_ui) fn upload_left_image(
    conn: &Connection,
    db_path: &str,
    album_name: &str,
    req: UploadLeftImageRequest,
) -> UploadLeftImageResponse {
    let sg_token = match lookup_left_sg_token(conn, req.rowid) {
        Ok(v) => v,
        Err(message) => {
            return UploadLeftImageResponse {
                ok: false,
                message,
                updated_left: None,
                pending: None,
                job_id: None,
            };
        }
    };

    let stored = match ingest_dropped_image(DroppedImageInput {
        db_path,
        album_name,
        prefix: "left",
        token: &sg_token,
        upload_data_url: req.upload_data_url.as_deref(),
        upload_filename: req.upload_filename.as_deref(),
        image_url: req.image_url.as_deref(),
        source_image_path: req.source_image_path.as_deref(),
    }) {
        Ok(v) => v,
        Err(message) => {
            return UploadLeftImageResponse {
                ok: false,
                message,
                updated_left: None,
                pending: None,
                job_id: None,
            };
        }
    };

    apply_stored_left_image(conn, db_path, album_name, req.rowid, stored)
}

pub(in crate::review_ui) fn upload_right_image(
    conn: &Connection,
    db_path: &str,
    album_name: &str,
    req: UploadRightImageRequest,
    right_map: &mut HashMap<String, RightCandidate>,
) -> UploadRightImageResponse {
    let colnect_id = req.colnect_id.trim().to_string();
    if let Err(message) = validate_right_candidate_for_upload(conn, &colnect_id) {
        return UploadRightImageResponse {
            ok: false,
            message,
            colnect_id,
            image_path: String::new(),
            image_abs: String::new(),
            pending: None,
            job_id: None,
        };
    }

    let stored = match ingest_dropped_image(DroppedImageInput {
        db_path,
        album_name,
        prefix: "colnect",
        token: &colnect_id,
        upload_data_url: req.upload_data_url.as_deref(),
        upload_filename: req.upload_filename.as_deref(),
        image_url: req.image_url.as_deref(),
        source_image_path: req.source_image_path.as_deref(),
    }) {
        Ok(v) => v,
        Err(message) => {
            return UploadRightImageResponse {
                ok: false,
                message,
                colnect_id,
                image_path: String::new(),
                image_abs: String::new(),
                pending: None,
                job_id: None,
            };
        }
    };

    apply_stored_right_image(conn, db_path, album_name, colnect_id, stored, right_map)
}
