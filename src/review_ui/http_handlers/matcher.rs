use super::super::*;
use super::ReviewHandlersStateRequests;
use super::shared::respond_secure;
use crate::review_ui::matcher_service::{
    poll_image_upload_status, save_stamp_field_visibility, save_stamp_native_style,
    upload_left_image_async_aware, upload_right_image_async_aware,
};
use crate::review_ui::pdf_generation::review_pdf_error;

pub(super) fn handle_matcher_request(
    mut request: tiny_http::Request,
    input: &mut ReviewHandlersStateRequests,
) -> Option<tiny_http::Request> {
    let method = request.method().clone();
    let req_url = request.url().to_string();

    if method == Method::Get && req_url.starts_with("/image?") {
        let Some(path) = parse_query_param(&req_url, "path") else {
            let _ = respond_secure(request, Response::empty(StatusCode(400)));
            return None;
        };
        let p = PathBuf::from(&path);
        if !is_allowed_image_file(&p) {
            let _ = respond_secure(request, Response::empty(StatusCode(403)));
            return None;
        }
        if !p.exists() || !p.is_file() {
            let _ = respond_secure(request, Response::empty(StatusCode(404)));
            return None;
        }
        if let Ok(canonical) = p.canonicalize()
            && !is_allowed_image_file(&canonical)
        {
            let _ = respond_secure(request, Response::empty(StatusCode(403)));
            return None;
        }
        if let Some(matte_bg_raw) = parse_query_param(&req_url, "matte_bg")
            && !matte_bg_raw.trim().is_empty()
            && let Ok(colour) = crate::native_pdf::colour::NamedColour::parse(&matte_bg_raw)
            && let Ok(decoded) = image::open(&p)
        {
            let grayscale = parse_query_param(&req_url, "grayscale")
                .is_some_and(|v| v == "1" || v.eq_ignore_ascii_case("true"));
            let [rf, gf, bf] = colour.rgb();
            let target_rgb = [
                (rf * 255.0).round().clamp(0.0, 255.0) as u8,
                (gf * 255.0).round().clamp(0.0, 255.0) as u8,
                (bf * 255.0).round().clamp(0.0, 255.0) as u8,
            ];
            let processed = crate::native_pdf::stamp_image::prepare_shaped_matte_and_grayscale(
                decoded, grayscale, target_rgb,
            );
            let mut png_bytes = std::io::Cursor::new(Vec::new());
            if processed
                .write_to(&mut png_bytes, image::ImageFormat::Png)
                .is_ok()
            {
                let mut resp = Response::from_data(png_bytes.into_inner());
                if let Ok(h) = Header::from_bytes(&b"Content-Type"[..], &b"image/png"[..]) {
                    resp = resp.with_header(h);
                }
                let _ = respond_secure(request, resp);
                return None;
            }
        }
        match fs::File::open(&p) {
            Ok(f) => {
                let mut resp = Response::from_file(f);
                if let Ok(h) =
                    Header::from_bytes(&b"Content-Type"[..], mime_from_path(&p).as_bytes())
                {
                    resp = resp.with_header(h);
                }
                let _ = respond_secure(request, resp);
            }
            Err(_) => {
                let _ = respond_secure(request, Response::empty(StatusCode(500)));
            }
        }
        return None;
    }

    if method == Method::Get && req_url.starts_with("/resolve-colnect-image?") {
        let Some(page_url) = parse_query_param(&req_url, "page_url") else {
            let _ = respond_secure(request, Response::empty(StatusCode(400)));
            return None;
        };

        let image_url =
            crate::colnect::image_fetcher::resolve_colnect_image_url(&page_url).unwrap_or_default();
        let resp_json = serde_json::json!({
            "ok": !image_url.trim().is_empty(),
            "image_url": image_url,
        })
        .to_string();

        let mut resp = Response::from_string(resp_json);
        if let Ok(h) = Header::from_bytes(&b"Content-Type"[..], &b"application/json"[..]) {
            resp = resp.with_header(h);
        }
        let _ = respond_secure(request, resp);
        return None;
    }

    if method == Method::Post && req_url == "/apply-matches" {
        let mut body = String::new();
        if request.as_reader().read_to_string(&mut body).is_err() {
            let _ = respond_secure(request, Response::empty(StatusCode(400)));
            return None;
        }

        let parsed: Result<ApplyMatchesEnvelope, _> = serde_json::from_str(&body);
        let resp_json = match parsed {
            Ok(req) => serde_json::to_string(&apply_matches(
                &input.conn,
                &input.db_path,
                &input.album_name,
                req.matches,
                req.fields,
                &input.right_map,
            ))
            .unwrap_or_else(|_| {
                "{\"updated_rows\":0,\"skipped_rows\":0,\"skipped_details\":[],\"processed_colnect_ids\":[],\"errors\":[\"serialization failed\"]}"
                    .to_string()
            }),
            Err(e) => serde_json::to_string(&ApplyMatchesResponse {
                updated_rows: 0,
                skipped_rows: 0,
                skipped_details: Vec::new(),
                processed_colnect_ids: Vec::new(),
                errors: vec![format!("invalid request: {}", e)],
            })
            .unwrap_or_else(|_| {
                "{\"updated_rows\":0,\"skipped_rows\":0,\"skipped_details\":[],\"processed_colnect_ids\":[],\"errors\":[\"invalid request\"]}"
                    .to_string()
            }),
        };

        let mut resp = Response::from_string(resp_json);
        if let Ok(h) = Header::from_bytes(&b"Content-Type"[..], &b"application/json"[..]) {
            resp = resp.with_header(h);
        }
        let _ = respond_secure(request, resp);
        return None;
    }

    if method == Method::Post && req_url == "/save-left-stamp" {
        let mut body = String::new();
        if request.as_reader().read_to_string(&mut body).is_err() {
            let _ = respond_secure(request, Response::empty(StatusCode(400)));
            return None;
        }

        let parsed: Result<SaveLeftStampRequest, _> = serde_json::from_str(&body);
        let resp_json = match parsed {
            Ok(req) => serde_json::to_string(&save_left_stamp(
                &input.conn,
                &input.db_path,
                &input.album_name,
                req,
            ))
            .unwrap_or_else(|_| {
                "{\"ok\":false,\"message\":\"serialization failed\",\"updated_left\":null}"
                    .to_string()
            }),
            Err(e) => serde_json::to_string(&SaveLeftStampResponse {
                ok: false,
                message: format!("invalid request: {}", e),
                updated_left: None,
            })
            .unwrap_or_else(|_| {
                "{\"ok\":false,\"message\":\"invalid request\",\"updated_left\":null}".to_string()
            }),
        };

        let mut resp = Response::from_string(resp_json);
        if let Ok(h) = Header::from_bytes(&b"Content-Type"[..], &b"application/json"[..]) {
            resp = resp.with_header(h);
        }
        let _ = respond_secure(request, resp);
        return None;
    }

    if method == Method::Post && req_url == "/add-left-stamp" {
        let mut body = String::new();
        if request.as_reader().read_to_string(&mut body).is_err() {
            let _ = respond_secure(request, Response::empty(StatusCode(400)));
            return None;
        }

        let parsed: Result<AddLeftStampRequest, _> = serde_json::from_str(&body);
        let resp_json = match parsed {
            Ok(req) => serde_json::to_string(&add_left_stamp(
                &input.conn,
                &input.db_path,
                &input.album_name,
                req,
            ))
            .unwrap_or_else(|_| {
                "{\"ok\":false,\"message\":\"serialization failed\",\"added_left\":null}"
                    .to_string()
            }),
            Err(e) => serde_json::to_string(&AddLeftStampResponse {
                ok: false,
                message: format!("invalid request: {}", e),
                added_left: None,
            })
            .unwrap_or_else(|_| {
                "{\"ok\":false,\"message\":\"invalid request\",\"added_left\":null}".to_string()
            }),
        };

        let mut resp = Response::from_string(resp_json);
        if let Ok(h) = Header::from_bytes(&b"Content-Type"[..], &b"application/json"[..]) {
            resp = resp.with_header(h);
        }
        let _ = respond_secure(request, resp);
        return None;
    }

    if method == Method::Post && req_url == "/api/upload-left-image" {
        let mut body = String::new();
        if request.as_reader().read_to_string(&mut body).is_err() {
            let _ = respond_secure(request, Response::empty(StatusCode(400)));
            return None;
        }

        let parsed: Result<UploadLeftImageRequest, _> = serde_json::from_str(&body);
        let resp_json = match parsed {
            Ok(req) => serde_json::to_string(&upload_left_image_async_aware(
                &input.conn,
                &input.db_path,
                &input.album_name,
                req,
            ))
            .unwrap_or_else(|_| {
                "{\"ok\":false,\"message\":\"serialization failed\",\"updated_left\":null}"
                    .to_string()
            }),
            Err(e) => serde_json::to_string(&UploadLeftImageResponse {
                ok: false,
                message: format!("invalid request: {}", e),
                updated_left: None,
                pending: None,
                job_id: None,
            })
            .unwrap_or_else(|_| {
                "{\"ok\":false,\"message\":\"invalid request\",\"updated_left\":null}".to_string()
            }),
        };

        let mut resp = Response::from_string(resp_json);
        if let Ok(h) = Header::from_bytes(&b"Content-Type"[..], &b"application/json"[..]) {
            resp = resp.with_header(h);
        }
        let _ = respond_secure(request, resp);
        return None;
    }

    if method == Method::Post && req_url == "/api/upload-right-image" {
        let mut body = String::new();
        if request.as_reader().read_to_string(&mut body).is_err() {
            let _ = respond_secure(request, Response::empty(StatusCode(400)));
            return None;
        }

        let parsed: Result<UploadRightImageRequest, _> = serde_json::from_str(&body);
        let resp_json = match parsed {
            Ok(req) => serde_json::to_string(&upload_right_image_async_aware(
                &input.conn,
                &input.db_path,
                &input.album_name,
                req,
                &mut input.right_map,
            ))
            .unwrap_or_else(|_| {
                "{\"ok\":false,\"message\":\"serialization failed\",\"colnect_id\":\"\",\"image_path\":\"\",\"image_abs\":\"\"}"
                    .to_string()
            }),
            Err(e) => serde_json::to_string(&UploadRightImageResponse {
                ok: false,
                message: format!("invalid request: {}", e),
                colnect_id: String::new(),
                image_path: String::new(),
                image_abs: String::new(),
                pending: None,
                job_id: None,
            })
            .unwrap_or_else(|_| {
                "{\"ok\":false,\"message\":\"invalid request\",\"colnect_id\":\"\",\"image_path\":\"\",\"image_abs\":\"\"}"
                    .to_string()
            }),
        };

        let mut resp = Response::from_string(resp_json);
        if let Ok(h) = Header::from_bytes(&b"Content-Type"[..], &b"application/json"[..]) {
            resp = resp.with_header(h);
        }
        let _ = respond_secure(request, resp);
        return None;
    }

    if method == Method::Get
        && (req_url == "/api/image-upload-status"
            || req_url.starts_with("/api/image-upload-status?"))
    {
        let job_id = parse_query_param(&req_url, "job_id").unwrap_or_default();
        let resp_obj = if job_id.trim().is_empty() {
            ImageUploadStatusResponse {
                ok: false,
                pending: false,
                side: String::new(),
                message: "job_id parameter is required".to_string(),
                updated_left: None,
                colnect_id: None,
                image_path: None,
                image_abs: None,
            }
        } else {
            poll_image_upload_status(
                &input.conn,
                &input.db_path,
                &input.album_name,
                job_id.trim(),
                &mut input.right_map,
            )
        };
        let resp_json = serde_json::to_string(&resp_obj).unwrap_or_else(|_| {
            "{\"ok\":false,\"pending\":false,\"side\":\"\",\"message\":\"serialization failed\"}"
                .to_string()
        });

        let mut resp = Response::from_string(resp_json);
        if let Ok(h) = Header::from_bytes(&b"Content-Type"[..], &b"application/json"[..]) {
            resp = resp.with_header(h);
        }
        let _ = respond_secure(request, resp);
        return None;
    }

    if method == Method::Get && req_url.starts_with("/api/stamp-preview-text") {
        let rowid_opt = req_url.split('?').nth(1).and_then(|q| {
            q.split('&').find_map(|pair| {
                let (k, v) = pair.split_once('=')?;
                if k == "rowid" {
                    v.parse::<i64>().ok()
                } else {
                    None
                }
            })
        });
        let resp_json = match rowid_opt {
            Some(rowid) => match crate::album_globals::generator::preview_stamp_text_for_rowid(
                &input.conn,
                rowid,
                &input.album_name,
                &input.db_path,
            ) {
                Ok(preview) => serde_json::json!({ "ok": true, "preview": preview }).to_string(),
                Err(e) => serde_json::json!({ "ok": false, "message": e }).to_string(),
            },
            None => serde_json::json!({
                "ok": false,
                "message": "Missing or invalid rowid parameter"
            })
            .to_string(),
        };
        let mut resp = Response::from_string(resp_json);
        if let Ok(h) = Header::from_bytes(&b"Content-Type"[..], &b"application/json"[..]) {
            resp = resp.with_header(h);
        }
        let _ = respond_secure(request, resp);
        return None;
    }

    if method == Method::Post && req_url == "/api/stamp-live-preview" {
        let mut body = String::new();
        if request.as_reader().read_to_string(&mut body).is_err() {
            let _ = respond_secure(request, Response::empty(StatusCode(400)));
            return None;
        }
        let parsed: Result<crate::album_globals::generator::StampDraftPreviewRequest, _> =
            serde_json::from_str(&body);
        let resp_json = match parsed {
            Ok(req) => match crate::album_globals::generator::preview_stamp_draft_for_edit(
                &input.conn,
                &input.db_path,
                &input.album_name,
                &req,
            ) {
                Ok(preview) => serde_json::json!({ "ok": true, "preview": preview }).to_string(),
                Err(e) => serde_json::json!({ "ok": false, "message": e }).to_string(),
            },
            Err(e) => serde_json::json!({
                "ok": false,
                "message": format!("invalid preview request: {}", e)
            })
            .to_string(),
        };
        let mut resp = Response::from_string(resp_json);
        if let Ok(h) = Header::from_bytes(&b"Content-Type"[..], &b"application/json"[..]) {
            resp = resp.with_header(h);
        }
        let _ = respond_secure(request, resp);
        return None;
    }

    if method == Method::Post && req_url == "/save-stamp-field-visibility" {
        let mut body = String::new();
        if request.as_reader().read_to_string(&mut body).is_err() {
            let _ = respond_secure(request, Response::empty(StatusCode(400)));
            return None;
        }
        let parsed: Result<SaveFieldVisibilityRequest, _> = serde_json::from_str(&body);
        let resp_json = match parsed {
            Ok(req) => serde_json::to_string(&save_stamp_field_visibility(&input.conn, req))
                .unwrap_or_else(|_| {
                    r#"{"ok":false,"message":"serialization failed","updated_count":0,"affected_rowids":[],"updated_styles":[],"upgrade_required":false}"#.to_string()
                }),
            Err(e) => serde_json::to_string(&SaveFieldVisibilityResponse {
                ok: false,
                message: format!("invalid request: {}", e),
                updated_count: 0,
                affected_rowids: Vec::new(),
                updated_styles: Vec::new(),
                upgrade_required: false,
            })
            .unwrap_or_else(|_| {
                r#"{"ok":false,"message":"invalid request","updated_count":0,"affected_rowids":[],"updated_styles":[],"upgrade_required":false}"#.to_string()
            }),
        };
        let mut resp = Response::from_string(resp_json);
        if let Ok(h) = Header::from_bytes(&b"Content-Type"[..], &b"application/json"[..]) {
            resp = resp.with_header(h);
        }
        let _ = respond_secure(request, resp);
        return None;
    }

    if method == Method::Post && req_url == "/save-stamp-style" {
        let mut body = String::new();
        if request.as_reader().read_to_string(&mut body).is_err() {
            let _ = respond_secure(request, Response::empty(StatusCode(400)));
            return None;
        }

        let parsed: Result<SaveStampStyleRequest, _> = serde_json::from_str(&body);
        let resp_json = match parsed {
            Ok(req) => serde_json::to_string(&save_stamp_native_style(&input.conn, req))
                .unwrap_or_else(|_| {
                    "{\"ok\":false,\"message\":\"serialization failed\",\"updated_count\":0,\"native_style_json\":\"\",\"affected_rowids\":[]}".to_string()
                }),
            Err(e) => serde_json::to_string(&SaveStampStyleResponse {
                ok: false,
                message: format!("invalid request: {}", e),
                updated_count: 0,
                native_style_json: String::new(),
                affected_rowids: Vec::new(),
                updated_styles: Vec::new(),
                upgrade_required: false,
            })
            .unwrap_or_else(|_| {
                "{\"ok\":false,\"message\":\"invalid request\",\"updated_count\":0,\"native_style_json\":\"\",\"affected_rowids\":[]}".to_string()
            }),
        };

        let mut resp = Response::from_string(resp_json);
        if let Ok(h) = Header::from_bytes(&b"Content-Type"[..], &b"application/json"[..]) {
            resp = resp.with_header(h);
        }
        let _ = respond_secure(request, resp);
        return None;
    }

    if method == Method::Post && req_url == "/delete-left-stamp" {
        let mut body = String::new();
        if request.as_reader().read_to_string(&mut body).is_err() {
            let _ = respond_secure(request, Response::empty(StatusCode(400)));
            return None;
        }

        let parsed: Result<DeleteLeftStampRequest, _> = serde_json::from_str(&body);
        let resp_json = match parsed {
            Ok(req) => serde_json::to_string(&delete_left_stamp(&input.conn,  req)).unwrap_or_else(|_| {
                "{\"ok\":false,\"message\":\"serialization failed\",\"deleted_rowid\":null,\"restored_colnect_id\":null}".to_string()
            }),
            Err(e) => serde_json::to_string(&DeleteLeftStampResponse {
                ok: false,
                message: format!("invalid request: {}", e),
                deleted_rowid: None,
                restored_colnect_id: None,
            })
            .unwrap_or_else(|_| {
                "{\"ok\":false,\"message\":\"invalid request\",\"deleted_rowid\":null,\"restored_colnect_id\":null}".to_string()
            }),
        };

        let mut resp = Response::from_string(resp_json);
        if let Ok(h) = Header::from_bytes(&b"Content-Type"[..], &b"application/json"[..]) {
            resp = resp.with_header(h);
        }
        let _ = respond_secure(request, resp);
        return None;
    }

    if method == Method::Post && req_url == "/clear-left-colnect-link" {
        let mut body = String::new();
        if request.as_reader().read_to_string(&mut body).is_err() {
            let _ = respond_secure(request, Response::empty(StatusCode(400)));
            return None;
        }

        let parsed: Result<ClearLeftColnectLinkRequest, _> = serde_json::from_str(&body);
        let resp_json = match parsed {
            Ok(req) => serde_json::to_string(&clear_left_colnect_link(
                &input.conn,
                &input.db_path,
                &input.album_name,
                req,
            ))
            .unwrap_or_else(|_| {
                "{\"ok\":false,\"message\":\"serialization failed\",\"updated_left\":null,\"restored_colnect_id\":null}"
                    .to_string()
            }),
            Err(e) => serde_json::to_string(&ClearLeftColnectLinkResponse {
                ok: false,
                message: format!("invalid request: {}", e),
                updated_left: None,
                restored_colnect_id: None,
            })
            .unwrap_or_else(|_| {
                "{\"ok\":false,\"message\":\"invalid request\",\"updated_left\":null,\"restored_colnect_id\":null}"
                    .to_string()
            }),
        };

        let mut resp = Response::from_string(resp_json);
        if let Ok(h) = Header::from_bytes(&b"Content-Type"[..], &b"application/json"[..]) {
            resp = resp.with_header(h);
        }
        let _ = respond_secure(request, resp);
        return None;
    }

    if method == Method::Post && req_url == "/add-colnect-stamp" {
        let mut body = String::new();
        if request.as_reader().read_to_string(&mut body).is_err() {
            let _ = respond_secure(request, Response::empty(StatusCode(400)));
            return None;
        }

        let parsed: Result<AddColnectStampRequest, _> = serde_json::from_str(&body);
        let resp_json = match parsed {
            Ok(req) => serde_json::to_string(&add_colnect_stamp_to_stamps(
                &input.conn,
                &input.db_path,
                &input.album_name,
                req,
            ))
            .unwrap_or_else(|_| {
                "{\"ok\":false,\"message\":\"serialization failed\",\"added_left\":null,\"processed_colnect_id\":null}"
                    .to_string()
            }),
            Err(e) => serde_json::to_string(&AddColnectStampResponse {
                ok: false,
                message: format!("invalid request: {}", e),
                added_left: None,
                processed_colnect_id: None,
            })
            .unwrap_or_else(|_| {
                "{\"ok\":false,\"message\":\"invalid request\",\"added_left\":null,\"processed_colnect_id\":null}".to_string()
            }),
        };

        let mut resp = Response::from_string(resp_json);
        if let Ok(h) = Header::from_bytes(&b"Content-Type"[..], &b"application/json"[..]) {
            resp = resp.with_header(h);
        }
        let _ = respond_secure(request, resp);
        return None;
    }

    if method == Method::Post && req_url == "/delete-colnect-candidate" {
        let mut body = String::new();
        if request.as_reader().read_to_string(&mut body).is_err() {
            let _ = respond_secure(request, Response::empty(StatusCode(400)));
            return None;
        }

        let parsed: Result<DeleteColnectCandidateRequest, _> = serde_json::from_str(&body);
        let resp_json = match parsed {
            Ok(req) => serde_json::to_string(&delete_colnect_candidate(&input.conn,  req)).unwrap_or_else(|_| {
                "{\"ok\":false,\"message\":\"serialization failed\",\"deleted_stamp_rows\":0,\"deleted_code_rows\":0}".to_string()
            }),
            Err(e) => serde_json::to_string(&DeleteColnectCandidateResponse {
                ok: false,
                message: format!("invalid request: {}", e),
                deleted_stamp_rows: 0,
                deleted_code_rows: 0,
            })
            .unwrap_or_else(|_| {
                "{\"ok\":false,\"message\":\"invalid request\",\"deleted_stamp_rows\":0,\"deleted_code_rows\":0}".to_string()
            }),
        };

        let mut resp = Response::from_string(resp_json);
        if let Ok(h) = Header::from_bytes(&b"Content-Type"[..], &b"application/json"[..]) {
            resp = resp.with_header(h);
        }
        let _ = respond_secure(request, resp);
        return None;
    }

    if method == Method::Post && req_url == "/undo-colnect-delete" {
        let mut body = String::new();
        if request.as_reader().read_to_string(&mut body).is_err() {
            let _ = respond_secure(request, Response::empty(StatusCode(400)));
            return None;
        }

        let parsed: Result<UndoColnectDeleteRequest, _> = serde_json::from_str(&body);
        let resp_json = match parsed {
            Ok(req) => serde_json::to_string(&undo_colnect_delete(&input.conn, req))
                .unwrap_or_else(|_| {
                    "{\"ok\":false,\"message\":\"serialization failed\",\"restored_rows\":0}"
                        .to_string()
                }),
            Err(e) => serde_json::to_string(&UndoColnectDeleteResponse {
                ok: false,
                message: format!("invalid request: {}", e),
                restored_rows: 0,
            })
            .unwrap_or_else(|_| {
                "{\"ok\":false,\"message\":\"invalid request\",\"restored_rows\":0}".to_string()
            }),
        };

        let mut resp = Response::from_string(resp_json);
        if let Ok(h) = Header::from_bytes(&b"Content-Type"[..], &b"application/json"[..]) {
            resp = resp.with_header(h);
        }
        let _ = respond_secure(request, resp);
        return None;
    }

    if method == Method::Post && req_url == "/api/colnect-import" {
        let mut body = String::new();
        if request.as_reader().read_to_string(&mut body).is_err() {
            let _ = respond_secure(request, Response::empty(StatusCode(400)));
            return None;
        }

        let parsed: Result<ColnectImportRequest, _> = serde_json::from_str(&body);
        let resp_json = match parsed {
            Ok(req) => serde_json::to_string(&colnect_import_data(
                &input.conn,
                req,
                &input.db_path,
                &input.album_name,
            ))
                .unwrap_or_else(|_| {
                    "{\"ok\":false,\"message\":\"serialization failed\",\"files_processed\":0,\"stamps_imported\":0,\"stamps_skipped\":0,\"errors\":[]}"
                        .to_string()
                }),
            Err(e) => serde_json::to_string(&ColnectImportResponse {
                ok: false,
                message: format!("invalid request: {}", e),
                files_processed: 0,
                stamps_imported: 0,
                stamps_skipped: 0,
                errors: vec![format!("invalid request: {}", e)],
            })
            .unwrap_or_else(|_| {
                "{\"ok\":false,\"message\":\"invalid request\",\"files_processed\":0,\"stamps_imported\":0,\"stamps_skipped\":0,\"errors\":[]}"
                    .to_string()
            }),
        };

        let mut resp = Response::from_string(resp_json);
        if let Ok(h) = Header::from_bytes(&b"Content-Type"[..], &b"application/json"[..]) {
            resp = resp.with_header(h);
        }
        let _ = respond_secure(request, resp);
        return None;
    }

    if method == Method::Get && req_url == "/api/review-pdf-options" {
        let response = match crate::album_globals::selection::colnect_pdf_options(&input.conn) {
            Ok(options) => {
                let mut response = Response::from_string(
                    serde_json::json!({"ok": true, "options": options}).to_string(),
                );
                if let Ok(header) =
                    Header::from_bytes(&b"Content-Type"[..], &b"application/json"[..])
                {
                    response = response.with_header(header);
                }
                response
            }
            Err(error) => review_pdf_error(
                &format!("Failed to load country PDF filter choices: {error}"),
                500,
            ),
        };
        let _ = respond_secure(request, response);
        return None;
    }

    if method == Method::Get && req_url == "/api/fresh-candidates" {
        let resp_json = match load_right_candidates(&input.conn, &input.db_path, &input.album_name)
        {
            Ok(candidates) => {
                input.right_map = candidates
                    .iter()
                    .map(|c| (c.colnect_id.clone(), c.clone()))
                    .collect();
                serde_json::to_string(&candidates).unwrap_or_else(|_| "[]".to_string())
            }
            Err(e) => {
                log_runtime_event(&format!("fresh-candidates: load failed: {}", e));
                "[]".to_string()
            }
        };
        let mut resp = Response::from_string(resp_json);
        if let Ok(h) = Header::from_bytes(&b"Content-Type"[..], &b"application/json"[..]) {
            resp = resp.with_header(h);
        }
        if let Ok(h) = Header::from_bytes(
            &b"Cache-Control"[..],
            &b"no-store, no-cache, must-revalidate, max-age=0"[..],
        ) {
            resp = resp.with_header(h);
        }
        if let Ok(h) = Header::from_bytes(&b"Pragma"[..], &b"no-cache"[..]) {
            resp = resp.with_header(h);
        }
        let _ = respond_secure(request, resp);
        return None;
    }

    if method == Method::Get
        && (req_url == "/api/fresh-left" || req_url.starts_with("/api/fresh-left?"))
    {
        let show_imageless_left_rows = parse_query_flag_with_default(
            &req_url,
            "show_no_image",
            input.show_imageless_left_rows_default,
        );
        let resp_json = match load_left_stamps(
            &input.conn,
            &input.db_path,
            &input.album_name,
            show_imageless_left_rows,
        ) {
            Ok(stamps) => serde_json::to_string(&stamps).unwrap_or_else(|_| "[]".to_string()),
            Err(e) => {
                log_runtime_event(&format!("fresh-left: load failed: {}", e));
                "[]".to_string()
            }
        };
        let mut resp = Response::from_string(resp_json);
        if let Ok(h) = Header::from_bytes(&b"Content-Type"[..], &b"application/json"[..]) {
            resp = resp.with_header(h);
        }
        if let Ok(h) = Header::from_bytes(
            &b"Cache-Control"[..],
            &b"no-store, no-cache, must-revalidate, max-age=0"[..],
        ) {
            resp = resp.with_header(h);
        }
        if let Ok(h) = Header::from_bytes(&b"Pragma"[..], &b"no-cache"[..]) {
            resp = resp.with_header(h);
        }
        let _ = respond_secure(request, resp);
        return None;
    }

    if method == Method::Post && req_url == "/api/review-pick-colnect-file" {
        let db_path = input.db_path.clone();
        log_runtime_event(&format!(
            "Opening Colnect CSV file picker for {}...",
            input.album_name
        ));
        std::thread::spawn(move || {
            let result = pick_and_copy_colnect_file_for_db(&db_path);
            log_runtime_event(&format!("Colnect CSV picker: {}", result.message));
            let mut resp =
                Response::from_string(serde_json::to_string(&result).unwrap_or_else(|_| {
                    "{\"ok\":false,\"picked\":false,\"message\":\"serialization error\"}"
                        .to_string()
                }));
            if let Ok(h) = Header::from_bytes(&b"Content-Type"[..], &b"application/json"[..]) {
                resp = resp.with_header(h);
            }
            let _ = respond_secure(request, resp);
        });
        return None;
    }

    Some(request)
}
