use super::super::*;
use super::ReviewHandlersStateRequests;
use super::shared::respond_secure;

pub(super) fn handle_db_admin_request(
    mut request: tiny_http::Request,
    input: &mut ReviewHandlersStateRequests,
) -> Option<tiny_http::Request> {
    let method = request.method().clone();
    let req_url = request.url().to_string();

    if method == Method::Get && req_url == "/api/db-upgrade-status" {
        let status =
            crate::db_utils::migrations::inspect_db_upgrade_status(&input.conn, &input.db_path);
        let resp_json = serde_json::json!({
            "needs_upgrade": status.needs_upgrade,
            "db_path": status.db_path,
            "album_name": input.album_name,
            "stamp_count": status.stamp_count,
            "upgrades": status.upgrades,
        })
        .to_string();
        let mut resp = Response::from_string(resp_json);
        if let Ok(h) = Header::from_bytes(&b"Content-Type"[..], &b"application/json"[..]) {
            resp = resp.with_header(h);
        }
        let _ = respond_secure(request, resp);
        return None;
    }

    if method == Method::Post && req_url == "/api/db-upgrade" {
        let outcome =
            crate::db_utils::migrations::apply_optional_db_upgrades_with_backup_and_restore(
                &mut input.conn,
                &input.db_path,
            );
        let resp_json = serde_json::to_string(&outcome).unwrap_or_else(|_| {
            "{\"ok\":false,\"message\":\"serialization failed\",\"backup_path\":null,\"restored_from_backup\":false,\"stamp_count_before\":0,\"stamp_count_after\":0,\"applied_upgrades\":[]}".to_string()
        });
        let mut resp = Response::from_string(resp_json);
        if let Ok(h) = Header::from_bytes(&b"Content-Type"[..], &b"application/json"[..]) {
            resp = resp.with_header(h);
        }
        let _ = respond_secure(request, resp);
        return None;
    }

    if method == Method::Get && req_url == "/api/db-backups" {
        let db_path_ref = Path::new(&input.db_path);
        let backups_dir = crate::db_utils::migrations::db_backups_dir_for_db(db_path_ref);
        let backups = crate::db_utils::migrations::list_db_backups(db_path_ref);
        let resp_json = serde_json::json!({
            "ok": true,
            "album_name": input.album_name,
            "db_path": input.db_path,
            "backups_dir": backups_dir.to_string_lossy().to_string(),
            "backups": backups,
        })
        .to_string();
        let mut resp = Response::from_string(resp_json);
        if let Ok(h) = Header::from_bytes(&b"Content-Type"[..], &b"application/json"[..]) {
            resp = resp.with_header(h);
        }
        let _ = respond_secure(request, resp);
        return None;
    }

    if method == Method::Post && req_url == "/api/db-backup-now" {
        let db_path_ref = Path::new(&input.db_path);
        let backups_dir = crate::db_utils::migrations::db_backups_dir_for_db(db_path_ref);
        let resp_json = match crate::db_utils::migrations::create_timestamped_db_backup_with_reason(
            &input.conn,
            db_path_ref,
            Some("manual"),
        ) {
            Ok(backup_path) => {
                let file_name = backup_path
                    .file_name()
                    .and_then(|s| s.to_str())
                    .unwrap_or_default()
                    .to_string();
                let size_bytes = std::fs::metadata(&backup_path)
                    .map(|m| m.len())
                    .unwrap_or(0);
                log_runtime_event(&format!(
                    "Review UI: manual database backup created for '{}' at {}",
                    input.album_name,
                    backup_path.display()
                ));
                let backups = crate::db_utils::migrations::list_db_backups(db_path_ref);
                serde_json::json!({
                    "ok": true,
                    "message": format!("Verified database backup saved: {}", file_name),
                    "backup_path": backup_path.to_string_lossy().to_string(),
                    "file_name": file_name,
                    "size_bytes": size_bytes,
                    "backups_dir": backups_dir.to_string_lossy().to_string(),
                    "backups": backups,
                })
                .to_string()
            }
            Err(err) => {
                log_runtime_event(&format!(
                    "Review UI: manual database backup failed for '{}': {}",
                    input.album_name, err
                ));
                let backups = crate::db_utils::migrations::list_db_backups(db_path_ref);
                serde_json::json!({
                    "ok": false,
                    "message": err,
                    "backups_dir": backups_dir.to_string_lossy().to_string(),
                    "backups": backups,
                })
                .to_string()
            }
        };
        let mut resp = Response::from_string(resp_json);
        if let Ok(h) = Header::from_bytes(&b"Content-Type"[..], &b"application/json"[..]) {
            resp = resp.with_header(h);
        }
        let _ = respond_secure(request, resp);
        return None;
    }

    if method == Method::Post && req_url == "/api/open-db-backups-folder" {
        let db_path_ref = Path::new(&input.db_path);
        let backups_dir = crate::db_utils::migrations::db_backups_dir_for_db(db_path_ref);
        let _ = std::fs::create_dir_all(&backups_dir);
        let dir_str = backups_dir.to_string_lossy().to_string();
        let opened = open_folder_in_file_manager(&dir_str);
        let resp_json = serde_json::json!({
            "ok": opened,
            "path": dir_str,
            "message": if opened {
                "Opened database backups folder."
            } else {
                "Could not open database backups folder in your file manager."
            }
        })
        .to_string();
        let mut resp = Response::from_string(resp_json);
        if let Ok(h) = Header::from_bytes(&b"Content-Type"[..], &b"application/json"[..]) {
            resp = resp.with_header(h);
        }
        let _ = respond_secure(request, resp);
        return None;
    }

    if method == Method::Post && req_url == "/api/db-restore-backup" {
        let mut body = String::new();
        if request.as_reader().read_to_string(&mut body).is_err() {
            let _ = respond_secure(request, Response::empty(StatusCode(400)));
            return None;
        }
        let requested_path = serde_json::from_str::<serde_json::Value>(&body)
            .ok()
            .and_then(|v| {
                v.get("backup_path")
                    .and_then(|p| p.as_str())
                    .map(|s| s.to_string())
            })
            .unwrap_or_default();

        let db_path_ref = Path::new(&input.db_path);
        let backups_dir = crate::db_utils::migrations::db_backups_dir_for_db(db_path_ref);
        let resp_json = match crate::db_utils::migrations::restore_db_from_verified_backup_live(
            &mut input.conn,
            &input.db_path,
            &requested_path,
        ) {
            Ok(outcome) => {
                log_runtime_event(&format!(
                    "Review UI: restored database for '{}' from '{}' (safety backup: {:?})",
                    input.album_name, requested_path, outcome.safety_backup_path
                ));
                // Rebuild cached compare HTML & candidate map so a page reload reflects the restored DB immediately.
                if let Ok(payload) = build_matcher_payload(
                    &input.conn,
                    &input.db_path,
                    &input.album_name,
                    &MatcherPayloadOptions {
                        default_catalog_code: &input.default_catalog_code,
                        default_sort_mode: &input.default_sort_mode,
                        odd_row_color: &input.odd_row_color,
                        even_row_color: &input.even_row_color,
                        first_column_color: &input.first_column_color,
                        second_column_color: &input.second_column_color,
                        series_default_checked: input.series_default_checked,
                        description_default_checked: input.description_default_checked,
                        watermark_default_checked: input.watermark_default_checked,
                        design_default_checked: input.design_default_checked,
                        engraving_default_checked: input.engraving_default_checked,
                        perforation_default_checked: input.perforation_default_checked,
                        context_default_checked: input.context_default_checked,
                        colnect_links_default_checked: input.colnect_links_default_checked,
                        colnect_image_url_default_checked: input.colnect_image_url_default_checked,
                        colnect_metadata_default_checked: input.colnect_metadata_default_checked,
                        replace_sg_number_default_checked: input.replace_sg_number_default_checked,
                        right_unmatched_only_default_checked: input
                            .right_unmatched_only_default_checked,
                        show_imageless_left_rows_default: input.show_imageless_left_rows_default,
                        albumeasy_auto_generate_pdf_default: input
                            .albumeasy_auto_generate_pdf_default,
                        albumeasy_cli_configured: input.albumeasy_cli_configured,
                        pdf_renderer: &input.pdf_renderer,
                        catalog_family_options: &input.catalog_family_options,
                    },
                    input.show_imageless_left_rows_default,
                ) {
                    input.right_map = payload
                        .right
                        .iter()
                        .cloned()
                        .map(|c| (c.colnect_id.clone(), c))
                        .collect();
                    input.html = render_html(&payload);
                }
                let backups = crate::db_utils::migrations::list_db_backups(db_path_ref);
                serde_json::json!({
                    "ok": true,
                    "message": outcome.message,
                    "restored_from": outcome.restored_from,
                    "safety_backup_path": outcome.safety_backup_path,
                    "stamp_count_after": outcome.stamp_count_after,
                    "backups_dir": backups_dir.to_string_lossy().to_string(),
                    "backups": backups,
                })
                .to_string()
            }
            Err(err) => {
                log_runtime_event(&format!(
                    "Review UI: database restore failed for '{}': {}",
                    input.album_name, err
                ));
                let backups = crate::db_utils::migrations::list_db_backups(db_path_ref);
                serde_json::json!({
                    "ok": false,
                    "message": err,
                    "backups_dir": backups_dir.to_string_lossy().to_string(),
                    "backups": backups,
                })
                .to_string()
            }
        };
        let mut resp = Response::from_string(resp_json);
        if let Ok(h) = Header::from_bytes(&b"Content-Type"[..], &b"application/json"[..]) {
            resp = resp.with_header(h);
        }
        let _ = respond_secure(request, resp);
        return None;
    }

    Some(request)
}
