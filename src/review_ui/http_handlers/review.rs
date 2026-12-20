use super::super::*;
use super::ReviewHandlersStateRequests;
use super::db_admin::handle_db_admin_request;
use super::matcher::handle_matcher_request;
use super::pdf_convert::handle_pdf_convert_request;
use super::shared::{
    handle_common_pre_routes, handle_common_status_routes, handle_country_url, respond_html_secure,
    respond_secure,
};
use crate::review_ui::db_query::best_effort_prepare_images_for_pdf;
use crate::review_ui::ui_state::ReviewHandlersState;

pub(in crate::review_ui) fn serve_review_requests(
    server: &Server,
    mut input: ReviewHandlersStateRequests,
) -> ReviewHandlersState {
    let reload_requested = false;
    let mut return_to_start_requested = false;

    for request in server.incoming_requests() {
        let Some(request) = handle_common_pre_routes(
            request,
            server,
            Some((&input.conn, &input.album_name, &input.db_path)),
        ) else {
            continue;
        };
        let Some(request) = handle_country_url(request) else {
            continue;
        };
        let Some(request) = text_blocks_api::handle_text_blocks_request(
            request,
            &input.conn,
            &input.album_name,
            &input.db_path,
        ) else {
            continue;
        };
        let Some(request) = handle_common_status_routes(request, "review") else {
            continue;
        };
        let Some(request) = handle_matcher_request(request, &mut input) else {
            continue;
        };
        let Some(request) = handle_db_admin_request(request, &mut input) else {
            continue;
        };
        let Some(mut request) = handle_pdf_convert_request(request, &mut input) else {
            continue;
        };
        let method = request.method().clone();
        let req_url = request.url().to_string();

        if method == Method::Post && req_url == "/api/review-client-log" {
            let mut body = String::new();
            if request.as_reader().read_to_string(&mut body).is_err() {
                let _ = respond_secure(request, Response::empty(StatusCode(400)));
                continue;
            }

            let message = serde_json::from_str::<serde_json::Value>(&body)
                .ok()
                .and_then(|v| {
                    v.get("message")
                        .and_then(|m| m.as_str())
                        .map(|s| s.trim().to_string())
                })
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| body.trim().to_string());

            if !message.is_empty() {
                log_runtime_event(&format!("Review client: {}", message));
            }

            let mut resp = Response::from_string("{\"ok\":true}".to_string());
            if let Ok(h) = Header::from_bytes(&b"Content-Type"[..], &b"application/json"[..]) {
                resp = resp.with_header(h);
            }
            let _ = respond_secure(request, resp);
            continue;
        }

        if method == Method::Get && req_url == "/compare-ready" {
            let mut resp = Response::from_string("{\"ready\":true}".to_string());
            if let Ok(h) = Header::from_bytes(&b"Content-Type"[..], &b"application/json"[..]) {
                resp = resp.with_header(h);
            }
            let _ = respond_secure(request, resp);
            continue;
        }

        if method == Method::Get && req_url == "/api/config-editor" {
            let album_dir = album_dir_for_ui(&input.db_path, &input.album_name);
            let resp_json = match build_config_editor_data_for_album(
                "config.toml",
                "config_template.toml",
                "StampAlbumGenerator2HelpManual.pdf",
                &album_dir,
            ) {
                Ok((sections, has_override)) => serde_json::to_string(&ConfigEditorDataResponse {
                    ok: true,
                    message: "Config editor data loaded".to_string(),
                    sections,
                    album_name: input.album_name.to_string(),
                    has_album_override: has_override,
                })
                .unwrap_or_else(|_| {
                    "{\"ok\":false,\"message\":\"serialization failed\",\"sections\":[],\"album_name\":\"\",\"has_album_override\":false}".to_string()
                }),
                Err(error) => serde_json::to_string(&ConfigEditorDataResponse {
                    ok: false,
                    message: format!("Failed to load config editor data: {}", error),
                    sections: Vec::new(),
                    album_name: input.album_name.to_string(),
                    has_album_override: false,
                })
                .unwrap_or_else(|_| {
                    "{\"ok\":false,\"message\":\"failed to load config editor data\",\"sections\":[],\"album_name\":\"\",\"has_album_override\":false}".to_string()
                }),
            };

            let mut resp = Response::from_string(resp_json);
            if let Ok(h) = Header::from_bytes(&b"Content-Type"[..], &b"application/json"[..]) {
                resp = resp.with_header(h);
            }
            let _ = respond_secure(request, resp);
            continue;
        }

        if method == Method::Get && (req_url == "/" || req_url.starts_with("/?")) {
            let show_imageless_left_rows = parse_query_flag_with_default(
                &req_url,
                "show_no_image",
                input.show_imageless_left_rows_default,
            );
            // Always rebuild from SQLite on page load/refresh so newly imported
            // StampWorld/Colnect rows and backfilled images appear immediately
            // without exiting and re-entering the country.
            let html = match build_matcher_payload(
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
                    albumeasy_auto_generate_pdf_default: input.albumeasy_auto_generate_pdf_default,
                    albumeasy_cli_configured: input.albumeasy_cli_configured,
                    pdf_renderer: &input.pdf_renderer,
                    catalog_family_options: &input.catalog_family_options,
                },
                show_imageless_left_rows,
            ) {
                Ok(payload) => {
                    input.right_map = payload
                        .right
                        .iter()
                        .map(|c| (c.colnect_id.clone(), c.clone()))
                        .collect();
                    render_html(&payload)
                }
                Err(error) => {
                    log_runtime_event(&format!(
                        "Review UI: failed to reload compare payload from database: {}",
                        error
                    ));
                    input.html.clone()
                }
            };

            let mut resp = Response::from_string(html);
            if let Ok(h) =
                Header::from_bytes(&b"Content-Type"[..], &b"text/html; charset=utf-8"[..])
            {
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
            if let Ok(h) = Header::from_bytes(&b"Expires"[..], &b"0"[..]) {
                resp = resp.with_header(h);
            }
            let _ = respond_html_secure(request, resp);
            continue;
        }

        if method == Method::Post && req_url == "/api/default-catalog-config" {
            let mut body = String::new();
            if request.as_reader().read_to_string(&mut body).is_err() {
                let _ = respond_secure(request, Response::empty(StatusCode(400)));
                continue;
            }

            let parsed: Result<UpdateDefaultCatalogRequest, _> = serde_json::from_str(&body);
            let album_dir = album_dir_for_ui(&input.db_path, &input.album_name);
            let resp_json = match parsed {
                Ok(req) => {
                    match update_default_catalog_code_for_album(
                        &album_dir,
                        &input.album_name,
                        "config.toml",
                        "config_template.toml",
                        "StampAlbumGenerator2HelpManual.pdf",
                        &req.default_catalog_code,
                    ) {
                        Ok(saved) => serde_json::to_string(&UpdateDefaultCatalogResponse {
                            ok: true,
                            message: format!("Updated album default_catalog_code to '{}'", saved),
                        })
                        .unwrap_or_else(|_| {
                            "{\"ok\":false,\"message\":\"serialization failed\"}".to_string()
                        }),
                        Err(e) => serde_json::to_string(&UpdateDefaultCatalogResponse {
                            ok: false,
                            message: format!("Failed to update config: {}", e),
                        })
                        .unwrap_or_else(|_| {
                            "{\"ok\":false,\"message\":\"failed to update config\"}".to_string()
                        }),
                    }
                }
                Err(e) => serde_json::to_string(&UpdateDefaultCatalogResponse {
                    ok: false,
                    message: format!("invalid request: {}", e),
                })
                .unwrap_or_else(|_| "{\"ok\":false,\"message\":\"invalid request\"}".to_string()),
            };

            let mut resp = Response::from_string(resp_json);
            if let Ok(h) = Header::from_bytes(&b"Content-Type"[..], &b"application/json"[..]) {
                resp = resp.with_header(h);
            }
            let _ = respond_secure(request, resp);
            continue;
        }

        if method == Method::Post && req_url == "/api/config-editor-save-album" {
            let mut body = String::new();
            if request.as_reader().read_to_string(&mut body).is_err() {
                let _ = respond_secure(request, Response::empty(StatusCode(400)));
                continue;
            }
            let parsed: Result<SaveConfigEditorRequest, _> = serde_json::from_str(&body);
            let album_dir = album_dir_for_ui(&input.db_path, &input.album_name);
            let response = match parsed {
                Ok(req) => match save_album_config_diff(
                    &album_dir,
                    &input.album_name,
                    "config.toml",
                    "StampAlbumGenerator2HelpManual.pdf",
                    "config_template.toml",
                    &req.values,
                ) {
                    Ok(n) => SaveConfigEditorResponse {
                        ok: true,
                        message: format!(
                            "Album override saved ({} changed field{}) for {}. New generation actions will use it immediately.",
                            n,
                            if n == 1 { "" } else { "s" },
                            input.album_name
                        ),
                        reload_required: false,
                    },
                    Err(error) => SaveConfigEditorResponse {
                        ok: false,
                        message: format!("Failed to save album config override: {}", error),
                        reload_required: false,
                    },
                },
                Err(error) => SaveConfigEditorResponse {
                    ok: false,
                    message: format!("invalid request: {}", error),
                    reload_required: false,
                },
            };
            let mut resp =
                Response::from_string(serde_json::to_string(&response).unwrap_or_else(|_| {
                    "{\"ok\":false,\"message\":\"serialization failed\",\"reload_required\":false}"
                        .to_string()
                }));
            if let Ok(h) = Header::from_bytes(&b"Content-Type"[..], &b"application/json"[..]) {
                resp = resp.with_header(h);
            }
            let _ = respond_secure(request, resp);
            if reload_requested {
                break;
            }
            continue;
        }

        if method == Method::Post && req_url == "/api/config-editor-delete-album-override" {
            let album_dir = album_dir_for_ui(&input.db_path, &input.album_name);
            let override_path = album_dir.join("config.toml");
            let response = if override_path.exists() {
                match fs::remove_file(&override_path) {
                    Ok(_) => SaveConfigEditorResponse {
                        ok: true,
                        message: format!(
                            "Album config override for {} deleted. Refresh the page if you want to reload the current view.",
                            input.album_name
                        ),
                        reload_required: false,
                    },
                    Err(e) => SaveConfigEditorResponse {
                        ok: false,
                        message: format!("Failed to delete album override: {}", e),
                        reload_required: false,
                    },
                }
            } else {
                SaveConfigEditorResponse {
                    ok: false,
                    message: format!("No album config override found for {}.", input.album_name),
                    reload_required: false,
                }
            };
            let mut resp =
                Response::from_string(serde_json::to_string(&response).unwrap_or_else(|_| {
                    "{\"ok\":false,\"message\":\"serialization failed\",\"reload_required\":false}"
                        .to_string()
                }));
            if let Ok(h) = Header::from_bytes(&b"Content-Type"[..], &b"application/json"[..]) {
                resp = resp.with_header(h);
            }
            let _ = respond_secure(request, resp);
            if reload_requested {
                break;
            }
            continue;
        }

        if method == Method::Post && req_url == "/api/config-editor-save" {
            let mut body = String::new();
            if request.as_reader().read_to_string(&mut body).is_err() {
                let _ = respond_secure(request, Response::empty(StatusCode(400)));
                continue;
            }

            let parsed: Result<SaveConfigEditorRequest, _> = serde_json::from_str(&body);
            let response = match parsed {
                Ok(req) => match save_full_config_values(
                    "config.toml",
                    "config_template.toml",
                    "StampAlbumGenerator2HelpManual.pdf",
                    &req.values,
                ) {
                    Ok(_) => SaveConfigEditorResponse {
                        ok: true,
                        message:
                            "config.toml updated. New generation actions will use the saved values immediately."
                                .to_string(),
                        reload_required: false,
                    },
                    Err(error) => SaveConfigEditorResponse {
                        ok: false,
                        message: format!("Failed to save config.toml: {}", error),
                        reload_required: false,
                    },
                },
                Err(error) => SaveConfigEditorResponse {
                    ok: false,
                    message: format!("invalid request: {}", error),
                    reload_required: false,
                },
            };

            let mut resp =
                Response::from_string(serde_json::to_string(&response).unwrap_or_else(|_| {
                    "{\"ok\":false,\"message\":\"serialization failed\",\"reload_required\":false}"
                        .to_string()
                }));
            if let Ok(h) = Header::from_bytes(&b"Content-Type"[..], &b"application/json"[..]) {
                resp = resp.with_header(h);
            }
            let _ = respond_secure(request, resp);
            if reload_requested {
                break;
            }
            continue;
        }

        if method == Method::Post && req_url == "/return-to-start" {
            let stampworld_running = stampworld_job_state()
                .lock()
                .ok()
                .map(|state| matches!(&*state, StampWorldJobState::Running { .. }))
                .unwrap_or(false);

            if stampworld_running {
                log_runtime_event(
                    "Review UI: blocked return-to-start request because StampWorld pull is still running.",
                );
                let mut resp = Response::from_string(
                    "{\"ok\":false,\"message\":\"Cannot return to country selection while StampWorld pull is running.\"}".to_string(),
                )
                .with_status_code(StatusCode(409));
                if let Ok(h) = Header::from_bytes(&b"Content-Type"[..], &b"application/json"[..]) {
                    resp = resp.with_header(h);
                }
                let _ = respond_secure(request, resp);
                continue;
            }

            log_runtime_event("Review UI: processing return-to-start request from compare view.");
            return_to_start_requested = true;
            let mut resp = Response::from_string(
                "{\"ok\":true,\"message\":\"Returning to Start Review page...\"}".to_string(),
            );
            if let Ok(h) = Header::from_bytes(&b"Content-Type"[..], &b"application/json"[..]) {
                resp = resp.with_header(h);
            }
            let _ = respond_secure(request, resp);
            break;
        }

        if method == Method::Post && req_url == "/shutdown" {
            let mut body = String::new();
            if request.as_reader().read_to_string(&mut body).is_err() {
                let _ = respond_secure(request, Response::empty(StatusCode(400)));
                continue;
            }

            let parsed: Result<ShutdownRequest, _> = serde_json::from_str(&body);
            let mut generated_output_path = None;
            let mut generated_pdf_path = None;
            let message = match parsed {
                Ok(req) => {
                    if req.generate_album {
                        let (real_image_rows, local_real_files) =
                            tokio::task::block_in_place(|| {
                                tokio::runtime::Handle::current().block_on(
                                    best_effort_prepare_images_for_pdf(
                                        &input.conn,
                                        &input.album_name,
                                    ),
                                )
                            });
                        let album_dir = album_dir_for_ui(&input.db_path, &input.album_name);
                        let stampalbum_only =
                            super::inspect_album_format_status(&album_dir, &input.album_name)
                                .using_stampalbum;
                        let generated = std::panic::catch_unwind(std::panic::AssertUnwindSafe(
                            || {
                                tokio::task::block_in_place(|| {
                                    tokio::runtime::Handle::current().block_on(
                                        crate::config::with_album_config_override_async(&album_dir, || {
                                            crate::album_globals::generate_album_output_conn_with_pdf_override_and_format(
                                                &input.conn,
                                                &input.album_name,
                                                None::<fn(usize)>,
                                                req.start_year,
                                                req.end_year,
                                                Some(req.generate_pdf),
                                                stampalbum_only,
                                            )
                                        }),
                                    )
                                })
                            },
                        ));
                        match generated {
                            Ok(artifacts) => {
                                generated_output_path =
                                    Some(artifacts.output_txt_path.display().to_string());
                                if let Some(pdf_path) = artifacts.generated_pdf_path {
                                    let _ = open_local_path(&pdf_path);
                                    generated_pdf_path = Some(pdf_path.display().to_string());
                                }
                                if real_image_rows > 0 && local_real_files == 0 {
                                    "Review UI closed. Album/PDF generation completed, but no local real stamp images were found; placeholders may dominate output.".to_string()
                                } else {
                                    match (req.generate_pdf, generated_pdf_path.is_some()) {
                                    (true, true) => {
                                        "Review UI closed. Album text and PDF generation completed."
                                            .to_string()
                                    }
                                    (true, false) => {
                                        let base = "Review UI closed. Album text generation completed, but no PDF was produced.";
                                        if let Some(reason) = artifacts.pdf_failure_reason {
                                            format!("{} Reason: {}", base, reason)
                                        } else {
                                            format!("{} Check PDF renderer configuration or logs.", base)
                                        }
                                    }
                                    (false, _) => {
                                        "Review UI closed. Album text generation completed without PDF generation."
                                            .to_string()
                                    }
                                }
                                }
                            }
                            Err(_) => {
                                "Review UI closed. Album generation failed unexpectedly (panic)."
                                    .to_string()
                            }
                        }
                    } else {
                        "Review UI closed without album generation.".to_string()
                    }
                }
                Err(e) => format!("Review UI closed (invalid shutdown payload: {}).", e),
            };

            let resp_json = serde_json::to_string(&ShutdownResponse {
                ok: true,
                message,
                generated_output_path,
                generated_pdf_path,
            })
            .unwrap_or_else(|_| {
                "{\"ok\":true,\"message\":\"Review UI closed\",\"generated_output_path\":null,\"generated_pdf_path\":null}"
                    .to_string()
            });

            let mut resp = Response::from_string(resp_json);
            if let Ok(h) = Header::from_bytes(&b"Content-Type"[..], &b"application/json"[..]) {
                resp = resp.with_header(h);
            }
            let _ = respond_secure(request, resp);
            break;
        }

        let _ = respond_secure(request, Response::empty(StatusCode(404)));
    }

    ReviewHandlersState {
        reload_requested,
        return_to_start_requested,
    }
}
