use super::super::*;
use super::ReviewHandlersStateRequests;
use super::shared::respond_secure;
use crate::review_ui::db_query::best_effort_prepare_images_for_pdf;
use crate::review_ui::pdf_generation::review_pdf_error;

pub(super) fn find_latest_album_txt_for_conversion(
    album_dir: &Path,
    album_name: &str,
) -> Option<PathBuf> {
    let primary_names = [
        format!("{album_name}.txt").to_ascii_lowercase(),
        format!("{}.txt", album_name.replace(' ', "_")).to_ascii_lowercase(),
    ];
    if let Ok(entries) = std::fs::read_dir(album_dir) {
        let mut txt_files: Vec<(std::time::SystemTime, bool, PathBuf)> = entries
            .filter_map(|e| e.ok())
            .map(|e| e.path())
            .filter(|p| {
                p.is_file()
                    && p.extension()
                        .and_then(|ext| ext.to_str())
                        .is_some_and(|ext| ext.eq_ignore_ascii_case("txt"))
            })
            .map(|p| {
                let mtime = std::fs::metadata(&p)
                    .and_then(|m| m.modified())
                    .unwrap_or(std::time::SystemTime::UNIX_EPOCH);
                let is_primary = p
                    .file_name()
                    .and_then(|n| n.to_str())
                    .is_some_and(|n| primary_names.contains(&n.to_ascii_lowercase()));
                (mtime, is_primary, p)
            })
            .collect();
        // Prefer the most recently generated .txt (e.g. Canada-1967-1967.txt over stale Canada.txt),
        // breaking equal timestamps in favor of the primary <AlbumName>.txt file.
        txt_files.sort_by(|a, b| {
            b.0.cmp(&a.0)
                .then_with(|| b.1.cmp(&a.1))
                .then_with(|| a.2.cmp(&b.2))
        });
        if let Some((_, _, newest)) = txt_files.into_iter().next() {
            return Some(newest);
        }
    }
    [
        album_dir.join(format!("{album_name}.txt")),
        album_dir.join(format!("{}.txt", album_name.replace(' ', "_"))),
    ]
    .into_iter()
    .find(|p| p.is_file())
}

pub(super) fn handle_pdf_convert_request(
    mut request: tiny_http::Request,
    input: &ReviewHandlersStateRequests,
) -> Option<tiny_http::Request> {
    let method = request.method().clone();
    let req_url = request.url().to_string();

    if method == Method::Post && req_url == "/generate-pdf-now" {
        let mut body = String::new();
        if request.as_reader().read_to_string(&mut body).is_err() {
            let _ = respond_secure(
                request,
                review_pdf_error("Failed to read PDF generation request.", 400),
            );
            return None;
        }

        let Some(_pdf_generation_guard) = PdfGenerationGuard::try_acquire() else {
            let resp_json = serde_json::to_string(&BootstrapGeneratePdfResponse {
                ok: false,
                message:
                    "PDF generation already in progress. Please wait for it to complete."
                        .to_string(),
                generated_output_path: None,
                generated_pdf_path: None,
                action_log: Vec::new(),
            })
            .unwrap_or_else(|_| {
                "{\"ok\":false,\"message\":\"PDF generation already in progress\",\"generated_output_path\":null,\"generated_pdf_path\":null}"
                    .to_string()
            });

            let mut resp = Response::from_string(resp_json).with_status_code(StatusCode(409));
            if let Ok(h) = Header::from_bytes(&b"Content-Type"[..], &b"application/json"[..]) {
                resp = resp.with_header(h);
            }
            let _ = respond_secure(request, resp);
            return None;
        };

        let req = match serde_json::from_str::<ReviewGeneratePdfRequest>(&body) {
            Ok(req) => req,
            Err(error) => {
                let _ = respond_secure(
                    request,
                    review_pdf_error(&format!("Invalid PDF request: {error}"), 400),
                );
                return None;
            }
        };
        if let Err(error) = req.validate() {
            let _ = respond_secure(request, review_pdf_error(&error, 400));
            return None;
        }
        let log_start = runtime_log_seq();
        let req_start_year = req.start_year;
        let req_end_year = req.end_year;
        let req_open_pdf = req.open_pdf;
        log_runtime_event(&format!(
            "[PDF] Starting PDF generation for '{}' (years: {:?}..={:?}, sort: {})",
            input.album_name,
            req_start_year,
            req_end_year,
            req.sort_mode.as_deref().unwrap_or("default")
        ));
        let prepared = if req.filters.is_all() {
            None
        } else {
            log_runtime_event("[PDF] Applying emission/format metadata filters...");
            match crate::album_globals::selection::prepare_pdf_stamps(
                &input.conn,
                &req.filters,
                req_start_year,
                req_end_year,
            ) {
                Ok(stamps) => {
                    log_runtime_event(&format!(
                        "[PDF] Selected {} filtered stamp(s)",
                        stamps.len()
                    ));
                    Some(stamps)
                }
                Err(error) => {
                    let _ = respond_secure(request, review_pdf_error(&error, 422));
                    return None;
                }
            }
        };

        log_runtime_event("[PDF] Checking local stamp images...");
        let (real_image_rows, local_real_files) = tokio::task::block_in_place(|| {
            tokio::runtime::Handle::current().block_on(best_effort_prepare_images_for_pdf(
                &input.conn,
                &input.album_name,
            ))
        });
        log_runtime_event(&format!(
            "[PDF] Image check complete: {} local image file(s) found for {} DB image row(s)",
            local_real_files, real_image_rows
        ));
        log_runtime_event("[PDF] Generating album layout (.txt / .stampalbum)...");
        let mut generated_output_path = None;
        let mut generated_pdf_path = None;
        let message = match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let album_dir = album_dir_for_ui(&input.db_path, &input.album_name);
            tokio::task::block_in_place(|| {
                tokio::runtime::Handle::current().block_on(
                    crate::config::with_sort_order_override_async(req.sort_mode.clone(), || {
                        crate::config::with_album_config_override_async(&album_dir, || async {
                            if let Some(stamps) = prepared {
                                crate::album_globals::generate_album_output_conn_with_prepared_pdf(
                                    &input.conn,
                                    &input.album_name,
                                    req_start_year,
                                    req_end_year,
                                    Some(true),
                                    stamps,
                                )
                                .await
                            } else {
                                crate::album_globals::generate_album_output_conn_with_pdf_override(
                                    &input.conn,
                                    &input.album_name,
                                    None::<fn(usize)>,
                                    req_start_year,
                                    req_end_year,
                                    Some(true),
                                )
                                .await
                            }
                        })
                    }),
                )
            })
        })) {
            Ok(artifacts) => {
                generated_output_path = Some(artifacts.output_txt_path.display().to_string());
                if let Some(pdf_path) = artifacts.generated_pdf_path {
                    let opened_pdf = if req_open_pdf {
                        open_local_path(&pdf_path)
                    } else {
                        false
                    };
                    generated_pdf_path = Some(pdf_path.display().to_string());
                    if real_image_rows > 0 && local_real_files == 0 {
                        "Album text and PDF generation completed. Warning: no local real stamp images were found, so placeholders may dominate output.".to_string()
                    } else if req_open_pdf && opened_pdf {
                        "Album text and PDF generation completed; opened PDF preview.".to_string()
                    } else if req_open_pdf {
                        "Album text and PDF generation completed, but opening PDF preview failed."
                            .to_string()
                    } else {
                        "Album text and PDF generation completed.".to_string()
                    }
                } else {
                    let base = "Album text generated, but no PDF was produced.";
                    if let Some(reason) = artifacts.pdf_failure_reason {
                        format!("{} Reason: {}", base, reason)
                    } else {
                        format!("{} Check PDF renderer configuration/logs.", base)
                    }
                }
            }
            Err(_) => "Album/PDF generation failed unexpectedly (panic).".to_string(),
        };

        let resp_json = serde_json::to_string(&BootstrapGeneratePdfResponse {
            ok: generated_output_path.is_some(),
            message,
            generated_output_path,
            generated_pdf_path,
            action_log: get_runtime_log_since(log_start),
        })
        .unwrap_or_else(|_| {
            "{\"ok\":false,\"message\":\"serialization failed\",\"generated_output_path\":null,\"generated_pdf_path\":null}"
                .to_string()
        });

        let mut resp = Response::from_string(resp_json);
        if let Ok(h) = Header::from_bytes(&b"Content-Type"[..], &b"application/json"[..]) {
            resp = resp.with_header(h);
        }
        let _ = respond_secure(request, resp);
        return None;
    }

    if method == Method::Post && req_url == "/convert-to-stampalbum" {
        let log_start = runtime_log_seq();
        let album_dir = album_dir_for_ui(&input.db_path, &input.album_name);
        log_runtime_event(&format!(
            "[Convert] Looking for album .txt file in '{}'",
            album_dir.display()
        ));
        let source_path = find_latest_album_txt_for_conversion(&album_dir, &input.album_name);

        let response = match source_path {
            Some(src) => {
                let output_path = src.with_extension("stampalbum");
                match crate::native_pdf::albumeasy::convert_txt_to_stampalbum(&src, &output_path) {
                    Ok(report) => {
                        let mut issues = report.issues;
                        let mut validated_pages = None;
                        log_runtime_event("[Convert] Running dry-run Native PDF validation...");
                        let native_cfg_res =
                            crate::config::with_album_config_override(&album_dir, || {
                                crate::config::load_effective_native_pdf_config("config.toml")
                            });
                        match native_cfg_res {
                            Ok(native_cfg) => {
                                match crate::native_pdf::albumeasy::validate_file_with_config(
                                    &output_path,
                                    Some(&native_cfg),
                                ) {
                                    Ok(pages) => {
                                        validated_pages = Some(pages);
                                        log_runtime_event(&format!(
                                            "[Convert] Dry-run Native PDF check passed: {} page(s) ready.",
                                            pages
                                        ));
                                    }
                                    Err(val_err) => {
                                        log_runtime_event(&format!(
                                            "[Convert] Dry-run Native PDF check found an issue: {}",
                                            val_err
                                        ));
                                        issues.push(
                                            crate::native_pdf::albumeasy::suggest_for_validation_error(
                                                &val_err,
                                            ),
                                        );
                                    }
                                }
                            }
                            Err(cfg_err) => {
                                log_runtime_event(&format!(
                                    "[Convert] Config validation issue: {}",
                                    cfg_err
                                ));
                                issues.push(
                                    crate::native_pdf::albumeasy::suggest_for_validation_error(
                                        &cfg_err,
                                    ),
                                );
                            }
                        }

                        let src_name = src
                            .file_name()
                            .map(|n| n.to_string_lossy().into_owned())
                            .unwrap_or_else(|| src.display().to_string());
                        let out_name = output_path
                            .file_name()
                            .map(|n| n.to_string_lossy().into_owned())
                            .unwrap_or_else(|| output_path.display().to_string());
                        let error_count = issues
                            .iter()
                            .filter(|i| i.severity.eq_ignore_ascii_case("error"))
                            .count();
                        let msg = if error_count > 0 {
                            format!(
                                "Converted {src_name} -> {out_name} ({} commands; {} validation issue(s) found — see suggestions). Original .txt preserved.",
                                report.supported_commands, error_count
                            )
                        } else if let Some(pages) = validated_pages {
                            if report.unsupported_commands.is_empty() {
                                format!(
                                    "Converted {src_name} -> {out_name} ({} commands ready; {} page(s) validated; 0 issues). Original .txt preserved.",
                                    report.supported_commands, pages
                                )
                            } else {
                                format!(
                                    "Converted {src_name} -> {out_name} ({} commands ready; {} page(s) validated; {} unsupported commented with # NATIVE-TODO). Original .txt preserved.",
                                    report.supported_commands,
                                    pages,
                                    report.unsupported_commands.len()
                                )
                            }
                        } else {
                            format!(
                                "Converted {src_name} -> {out_name} ({} commands ready; {} unsupported). Original .txt preserved.",
                                report.supported_commands,
                                report.unsupported_commands.len()
                            )
                        };
                        log_runtime_event(&format!("Review UI: {}", msg));
                        ReviewConvertStampalbumResponse {
                            ok: true,
                            message: msg,
                            source_path: Some(src.display().to_string()),
                            output_path: Some(output_path.display().to_string()),
                            total_lines: report.total_lines,
                            supported_commands: report.supported_commands,
                            unsupported_commands: report.unsupported_commands,
                            validated_pages,
                            changes: report.changes,
                            issues,
                            action_log: get_runtime_log_since(log_start),
                        }
                    }
                    Err(err) => {
                        log_runtime_event(&format!(
                            "[Convert] Failed to convert '{}': {}",
                            src.display(),
                            err
                        ));
                        ReviewConvertStampalbumResponse {
                            ok: false,
                            message: format!("Conversion to .stampalbum failed: {err}"),
                            source_path: Some(src.display().to_string()),
                            output_path: Some(output_path.display().to_string()),
                            total_lines: 0,
                            supported_commands: 0,
                            unsupported_commands: Vec::new(),
                            validated_pages: None,
                            changes: Vec::new(),
                            issues: vec![
                                crate::native_pdf::albumeasy::suggest_for_validation_error(&err),
                            ],
                            action_log: get_runtime_log_since(log_start),
                        }
                    }
                }
            }
            None => {
                log_runtime_event(&format!(
                    "[Convert] No .txt file found in '{}'",
                    album_dir.display()
                ));
                ReviewConvertStampalbumResponse {
                    ok: false,
                    message: format!(
                        "No album .txt file found in '{}'.",
                        album_dir.display()
                    ),
                    source_path: None,
                    output_path: None,
                    total_lines: 0,
                    supported_commands: 0,
                    unsupported_commands: Vec::new(),
                    validated_pages: None,
                    changes: Vec::new(),
                    issues: vec![crate::native_pdf::albumeasy::ConversionIssue {
                        severity: "error".to_string(),
                        line: None,
                        command: None,
                        message: format!(
                            "No album .txt file was found in '{}'.",
                            album_dir.display()
                        ),
                        suggestion: "Click 'Generate PDF Now' first to generate the album file for this country, or place an existing AlbumEasy .txt file in the album folder and try again."
                            .to_string(),
                    }],
                    action_log: get_runtime_log_since(log_start),
                }
            }
        };

        let resp_json = serde_json::to_string(&response).unwrap_or_else(|_| {
            "{\"ok\":false,\"message\":\"serialization failed\",\"source_path\":null,\"output_path\":null,\"total_lines\":0,\"supported_commands\":0,\"unsupported_commands\":[],\"validated_pages\":null,\"changes\":[],\"issues\":[],\"action_log\":[]}"
                .to_string()
        });
        let mut resp = Response::from_string(resp_json);
        if let Ok(h) = Header::from_bytes(&b"Content-Type"[..], &b"application/json"[..]) {
            resp = resp.with_header(h);
        }
        let _ = respond_secure(request, resp);
        return None;
    }

    if method == Method::Post && req_url == "/open-local-path" {
        let mut body = String::new();
        if request.as_reader().read_to_string(&mut body).is_err() {
            let _ = respond_secure(request, Response::empty(StatusCode(400)));
            return None;
        }

        let parsed_body: Result<serde_json::Value, _> = serde_json::from_str(&body);
        let path_str = parsed_body
            .as_ref()
            .ok()
            .and_then(|v| v.get("path"))
            .and_then(|v| v.as_str())
            .map(|s| s.trim().to_string())
            .unwrap_or_default();

        let (status_code, response_json) = if path_str.is_empty() {
            (
                StatusCode(400),
                serde_json::json!({ "ok": false, "message": "Missing PDF path." }).to_string(),
            )
        } else {
            let path = std::path::Path::new(&path_str);
            let is_pdf = path
                .extension()
                .and_then(|ext| ext.to_str())
                .map(|ext| ext.eq_ignore_ascii_case("pdf"))
                .unwrap_or(false);

            if !is_pdf {
                (
                    StatusCode(400),
                    serde_json::json!({ "ok": false, "message": "Preview only supports PDF files." }).to_string(),
                )
            } else if !path.exists() || !path.is_file() {
                (
                    StatusCode(404),
                    serde_json::json!({ "ok": false, "message": "PDF file not found." })
                        .to_string(),
                )
            } else {
                if open_local_path(path) {
                    (
                        StatusCode(200),
                        serde_json::json!({ "ok": true, "message": "Opened PDF preview." })
                            .to_string(),
                    )
                } else {
                    (
                        StatusCode(500),
                        serde_json::json!({ "ok": false, "message": "Failed to open PDF in the default viewer/browser." })
                            .to_string(),
                    )
                }
            }
        };

        let mut resp = Response::from_string(response_json).with_status_code(status_code);
        if let Ok(h) = Header::from_bytes(&b"Content-Type"[..], &b"application/json"[..]) {
            resp = resp.with_header(h);
        }
        let _ = respond_secure(request, resp);
        return None;
    }

    if method == Method::Post && req_url == "/api/open-country-folder" {
        let folder = album_dir_for_ui(&input.db_path, &input.album_name);
        let folder_str = folder.to_string_lossy().to_string();
        let opened = open_folder_in_file_manager(&folder_str);
        let resp_json = if opened {
            serde_json::json!({ "ok": true, "path": folder_str }).to_string()
        } else {
            serde_json::json!({
                "ok": false,
                "message": "could not open folder",
                "path": folder_str
            })
            .to_string()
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
