use super::super::*;
use super::shared::{
    handle_common_pre_routes, handle_common_status_routes, handle_country_url, respond_html_secure,
    respond_secure,
};
use crate::review_ui::db_query::best_effort_prepare_images_for_pdf;
use crate::review_ui::ui_state::BootstrapHandlersState;

pub(in crate::review_ui) fn serve_bootstrap_requests(
    server: &Server,
    html: &str,
) -> BootstrapHandlersState {
    let mut selected: Option<(String, String)> = None;
    let mut logout_requested = false;
    let reload_requested = false;

    for request in server.incoming_requests() {
        let Some(request) = handle_common_pre_routes(request, server, None) else {
            continue;
        };
        let Some(request) = external_album_api::handle(request) else {
            continue;
        };
        let Some(request) = handle_country_url(request) else {
            continue;
        };
        let Some(mut request) = handle_common_status_routes(request, "bootstrap") else {
            continue;
        };
        let method = request.method().clone();
        let req_url = request.url().to_string();

        if method == Method::Get && req_url == "/" {
            let mut resp = Response::from_string(html.to_string());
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

        if method == Method::Get && req_url == "/bootstrap-state" {
            let state = BootstrapStateResponse {
                countries: scan_bootstrap_countries(),
                albums_root: current_bootstrap_albums_root(),
            };
            let mut resp = Response::from_string(
                serde_json::to_string(&state).unwrap_or_else(|_| "{\"countries\":[]}".to_string()),
            );
            if let Ok(h) = Header::from_bytes(&b"Content-Type"[..], &b"application/json"[..]) {
                resp = resp.with_header(h);
            }
            let _ = respond_secure(request, resp);
            continue;
        }

        if method == Method::Post
            && (req_url == "/api/create-country" || req_url == "/create-country")
        {
            let mut body = String::new();
            if request.as_reader().read_to_string(&mut body).is_err() {
                let _ = respond_secure(request, Response::empty(StatusCode(400)));
                continue;
            }

            let parsed: Result<BootstrapCreateCountryRequest, _> = serde_json::from_str(&body);
            let response = match parsed {
                Ok(req) => match create_bootstrap_country_or_theme(&req) {
                    Ok(resp) => resp,
                    Err(error) => BootstrapCreateCountryResponse {
                        ok: false,
                        message: error,
                        country: None,
                        db_path: None,
                    },
                },
                Err(error) => BootstrapCreateCountryResponse {
                    ok: false,
                    message: format!("invalid request: {}", error),
                    country: None,
                    db_path: None,
                },
            };

            let mut resp = Response::from_string(
                serde_json::to_string(&response).unwrap_or_else(|_| {
                    "{\"ok\":false,\"message\":\"serialization failed\",\"country\":null,\"db_path\":null}".to_string()
                }),
            );
            if let Ok(h) = Header::from_bytes(&b"Content-Type"[..], &b"application/json"[..]) {
                resp = resp.with_header(h);
            }
            let _ = respond_secure(request, resp);
            continue;
        }

        if method == Method::Post && req_url == "/bootstrap-set-albums-root" {
            let mut body = String::new();
            if request.as_reader().read_to_string(&mut body).is_err() {
                let _ = respond_secure(request, Response::empty(StatusCode(400)));
                continue;
            }

            let parsed: Result<BootstrapSetAlbumsRootRequest, _> = serde_json::from_str(&body);
            let response = match parsed {
                Ok(req) => match set_bootstrap_albums_root_override(&req.path) {
                    Ok(albums_root) => {
                        let countries_count = scan_bootstrap_countries().len();
                        BootstrapSetAlbumsRootResponse {
                            ok: true,
                            message: if req.path.trim().is_empty() {
                                "Albums root override cleared; using auto-detection".to_string()
                            } else {
                                "Albums root updated".to_string()
                            },
                            albums_root,
                            countries_count,
                        }
                    }
                    Err(error) => BootstrapSetAlbumsRootResponse {
                        ok: false,
                        message: error,
                        albums_root: current_bootstrap_albums_root(),
                        countries_count: scan_bootstrap_countries().len(),
                    },
                },
                Err(error) => BootstrapSetAlbumsRootResponse {
                    ok: false,
                    message: format!("invalid request: {}", error),
                    albums_root: current_bootstrap_albums_root(),
                    countries_count: scan_bootstrap_countries().len(),
                },
            };

            let mut resp = Response::from_string(
                serde_json::to_string(&response).unwrap_or_else(|_| {
                    "{\"ok\":false,\"message\":\"serialization failed\",\"albums_root\":null,\"countries_count\":0}".to_string()
                }),
            );
            if let Ok(h) = Header::from_bytes(&b"Content-Type"[..], &b"application/json"[..]) {
                resp = resp.with_header(h);
            }
            let _ = respond_secure(request, resp);
            continue;
        }

        if method == Method::Post && req_url == "/bootstrap-pick-albums-root" {
            log_runtime_event("Opening Albums Root folder picker...");
            std::thread::spawn(move || {
                let response = match pick_bootstrap_albums_root_via_dialog() {
                    Ok(Some(path)) => match set_bootstrap_albums_root_override(&path) {
                        Ok(albums_root) => BootstrapPickAlbumsRootResponse {
                            ok: true,
                            picked: true,
                            message: "Albums root selected".to_string(),
                            albums_root,
                            countries_count: scan_bootstrap_countries().len(),
                        },
                        Err(error) => BootstrapPickAlbumsRootResponse {
                            ok: false,
                            picked: true,
                            message: error,
                            albums_root: current_bootstrap_albums_root(),
                            countries_count: scan_bootstrap_countries().len(),
                        },
                    },
                    Ok(None) => BootstrapPickAlbumsRootResponse {
                        ok: true,
                        picked: false,
                        message: "Folder selection canceled".to_string(),
                        albums_root: current_bootstrap_albums_root(),
                        countries_count: scan_bootstrap_countries().len(),
                    },
                    Err(error) => BootstrapPickAlbumsRootResponse {
                        ok: false,
                        picked: false,
                        message: error,
                        albums_root: current_bootstrap_albums_root(),
                        countries_count: scan_bootstrap_countries().len(),
                    },
                };
                log_runtime_event(&format!("Albums Root picker: {}", response.message));
                let mut resp = Response::from_string(
                    serde_json::to_string(&response).unwrap_or_else(|_| {
                        "{\"ok\":false,\"picked\":false,\"message\":\"serialization failed\",\"albums_root\":null,\"countries_count\":0}".to_string()
                    }),
                );
                if let Ok(h) = Header::from_bytes(&b"Content-Type"[..], &b"application/json"[..]) {
                    resp = resp.with_header(h);
                }
                let _ = respond_secure(request, resp);
            });
            continue;
        }

        if method == Method::Get && req_url == "/api/albumeasy-status" {
            let cfg = crate::config::load_config("config.toml");
            let pdf_renderer = cfg.effective_pdf_renderer().as_str().to_string();
            let cli_path = cfg.effective_albumeasy_cli_path().map(str::to_owned);
            let path_exists = cli_path
                .as_deref()
                .map(|p| Path::new(p).exists())
                .unwrap_or(false);
            let configured = cli_path
                .as_deref()
                .map(|p| !p.trim().is_empty())
                .unwrap_or(false);

            let message = if cfg.uses_native_pdf() {
                "Using built-in Native PDF renderer (AlbumEasy CLI is not required).".to_string()
            } else if configured && path_exists {
                "AlbumEasy CLI is configured and path exists.".to_string()
            } else if configured {
                "AlbumEasy CLI path is set but file was not found.".to_string()
            } else {
                "AlbumEasy CLI is not configured.".to_string()
            };

            let response = BootstrapAlbumEasyStatusResponse {
                ok: true,
                configured,
                cli_path,
                path_exists,
                message,
                download_url: "https://www.thestampweb.com/albumeasy/download".to_string(),
                pdf_renderer,
            };

            let mut resp = Response::from_string(
                serde_json::to_string(&response).unwrap_or_else(|_| {
                    "{\"ok\":false,\"configured\":false,\"cli_path\":null,\"path_exists\":false,\"message\":\"serialization failed\",\"download_url\":\"https://www.thestampweb.com/albumeasy/download\"}".to_string()
                }),
            );
            if let Ok(h) = Header::from_bytes(&b"Content-Type"[..], &b"application/json"[..]) {
                resp = resp.with_header(h);
            }
            let _ = respond_secure(request, resp);
            continue;
        }

        if method == Method::Post && req_url == "/api/albumeasy-set-path" {
            let mut body = String::new();
            if request.as_reader().read_to_string(&mut body).is_err() {
                let _ = respond_secure(request, Response::empty(StatusCode(400)));
                continue;
            }

            let parsed: Result<BootstrapAlbumEasySetPathRequest, _> = serde_json::from_str(&body);
            let response = match parsed {
                Ok(req) => match save_runtime_albumeasy_cli_path(&req.cli_path) {
                    Ok(_) => BootstrapAlbumEasySetPathResponse {
                        ok: true,
                        message: "Saved runtime.albumeasy_cli_path in config.toml".to_string(),
                    },
                    Err(error) => BootstrapAlbumEasySetPathResponse {
                        ok: false,
                        message: error,
                    },
                },
                Err(error) => BootstrapAlbumEasySetPathResponse {
                    ok: false,
                    message: format!("invalid request: {}", error),
                },
            };

            let mut resp =
                Response::from_string(serde_json::to_string(&response).unwrap_or_else(|_| {
                    "{\"ok\":false,\"message\":\"serialization failed\"}".to_string()
                }));
            if let Ok(h) = Header::from_bytes(&b"Content-Type"[..], &b"application/json"[..]) {
                resp = resp.with_header(h);
            }
            let _ = respond_secure(request, resp);
            continue;
        }

        if method == Method::Post && req_url == "/api/albumeasy-pick-path" {
            let mut body = String::new();
            if request.as_reader().read_to_string(&mut body).is_err() {
                let _ = respond_secure(request, Response::empty(StatusCode(400)));
                continue;
            }

            let parsed: Result<BootstrapAlbumEasyPickPathRequest, _> = serde_json::from_str(&body);
            match parsed {
                Ok(req) => {
                    log_runtime_event("Opening AlbumEasy executable picker...");
                    std::thread::spawn(move || {
                        let response =
                            match pick_albumeasy_cli_path_via_dialog(req.current_path.as_deref()) {
                                Ok(Some(path)) => match save_runtime_albumeasy_cli_path(&path) {
                                    Ok(_) => BootstrapAlbumEasyPickPathResponse {
                                        ok: true,
                                        picked: true,
                                        message: "AlbumEasy path selected and saved to config.toml"
                                            .to_string(),
                                        cli_path: Some(path),
                                    },
                                    Err(error) => BootstrapAlbumEasyPickPathResponse {
                                        ok: false,
                                        picked: true,
                                        message: error,
                                        cli_path: Some(path),
                                    },
                                },
                                Ok(None) => BootstrapAlbumEasyPickPathResponse {
                                    ok: true,
                                    picked: false,
                                    message: "Cancelled".to_string(),
                                    cli_path: None,
                                },
                                Err(error) => BootstrapAlbumEasyPickPathResponse {
                                    ok: false,
                                    picked: false,
                                    message: error,
                                    cli_path: None,
                                },
                            };
                        log_runtime_event(&format!("AlbumEasy picker: {}", response.message));
                        let mut resp = Response::from_string(
                            serde_json::to_string(&response).unwrap_or_else(|_| {
                                "{\"ok\":false,\"picked\":false,\"message\":\"serialization failed\",\"cli_path\":null}".to_string()
                            }),
                        );
                        if let Ok(h) =
                            Header::from_bytes(&b"Content-Type"[..], &b"application/json"[..])
                        {
                            resp = resp.with_header(h);
                        }
                        let _ = respond_secure(request, resp);
                    });
                }
                Err(error) => {
                    let response = BootstrapAlbumEasyPickPathResponse {
                        ok: false,
                        picked: false,
                        message: format!("invalid request: {}", error),
                        cli_path: None,
                    };
                    let mut resp = Response::from_string(
                        serde_json::to_string(&response).unwrap_or_else(|_| {
                            "{\"ok\":false,\"picked\":false,\"message\":\"serialization failed\",\"cli_path\":null}".to_string()
                        }),
                    );
                    if let Ok(h) =
                        Header::from_bytes(&b"Content-Type"[..], &b"application/json"[..])
                    {
                        resp = resp.with_header(h);
                    }
                    let _ = respond_secure(request, resp);
                }
            }
            continue;
        }

        if method == Method::Get && req_url == "/api/config-editor" {
            let resp_json = match build_config_editor_data(
                "config.toml",
                "config_template.toml",
                "StampAlbumGenerator2HelpManual.pdf",
            ) {
                Ok(sections) => serde_json::to_string(&ConfigEditorDataResponse {
                    ok: true,
                    message: "Config editor data loaded".to_string(),
                    sections,
                    album_name: String::new(),
                    has_album_override: false,
                })
                .unwrap_or_else(|_| {
                    "{\"ok\":false,\"message\":\"serialization failed\",\"sections\":[],\"album_name\":\"\",\"has_album_override\":false}".to_string()
                }),
                Err(error) => serde_json::to_string(&ConfigEditorDataResponse {
                    ok: false,
                    message: format!("Failed to load config editor data: {}", error),
                    sections: Vec::new(),
                    album_name: String::new(),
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
                            "config.toml updated. New startup actions will use the saved values immediately."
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

        if method == Method::Post && req_url == "/start-review" {
            let mut body = String::new();
            if request.as_reader().read_to_string(&mut body).is_err() {
                let _ = respond_secure(request, Response::empty(StatusCode(400)));
                continue;
            }

            let parsed: Result<BootstrapStartRequest, _> = serde_json::from_str(&body);
            let response = match parsed {
                Ok(req) => {
                    let countries = scan_bootstrap_countries();
                    let found = countries
                        .into_iter()
                        .find(|c| c.country.eq_ignore_ascii_case(req.country.trim()));
                    match found {
                        Some(c) => {
                            log_runtime_event(&format!(
                                "Review UI: country selected '{}'; preparing compare view from {}",
                                c.country, c.db_path
                            ));
                            selected = Some((c.db_path.clone(), c.country.clone()));
                            BootstrapStartResponse {
                                ok: true,
                                message: format!(
                                    "Selected {}. Preparing Review UI now...",
                                    c.country
                                ),
                                country: Some(c.country),
                                db_path: Some(c.db_path),
                            }
                        }
                        None => BootstrapStartResponse {
                            ok: false,
                            message: "Selected country not found or missing DB".to_string(),
                            country: None,
                            db_path: None,
                        },
                    }
                }
                Err(e) => BootstrapStartResponse {
                    ok: false,
                    message: format!("invalid request: {}", e),
                    country: None,
                    db_path: None,
                },
            };

            let mut resp = Response::from_string(
                serde_json::to_string(&response).unwrap_or_else(|_| {
                    "{\"ok\":false,\"message\":\"serialization failed\",\"country\":null,\"db_path\":null}"
                        .to_string()
                }),
            );
            if let Ok(h) = Header::from_bytes(&b"Content-Type"[..], &b"application/json"[..]) {
                resp = resp.with_header(h);
            }
            let _ = respond_secure(request, resp);

            if selected.is_some() {
                break;
            }
            continue;
        }

        if method == Method::Post && req_url == "/logout" {
            let response = serde_json::json!({
                "ok": true,
                "message": "Review UI startup closed"
            });
            let mut resp = Response::from_string(response.to_string());
            if let Ok(h) = Header::from_bytes(&b"Content-Type"[..], &b"application/json"[..]) {
                resp = resp.with_header(h);
            }
            let _ = respond_secure(request, resp);
            logout_requested = true;
            break;
        }

        if method == Method::Post && req_url == "/api/generate-pdf-now" {
            let mut body = String::new();
            if request.as_reader().read_to_string(&mut body).is_err() {
                let _ = respond_secure(request, Response::empty(StatusCode(400)));
                continue;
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
                    album_format_status: None,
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
                continue;
            };

            let parsed: Result<BootstrapGeneratePdfRequest, _> = serde_json::from_str(&body);
            let resp_json = match parsed {
                Ok(req) => {
                    let countries = scan_bootstrap_countries();
                    let found = countries
                        .into_iter()
                        .find(|c| c.country.eq_ignore_ascii_case(req.country.trim()));
                    match found {
                        Some(c) => {
                            let t_total = std::time::Instant::now();
                            let t_init_db_start = std::time::Instant::now();
                            match crate::db_utils::init_db(&c.db_path) {
                                Ok(conn) => {
                                    let init_db_ms = t_init_db_start.elapsed().as_millis();
                                    let log_start = runtime_log_seq();
                                    log_runtime_event(&format!(
                                        "[PDF] Starting generation for '{}' (years: {:?}..={:?})",
                                        c.country, req.start_year, req.end_year
                                    ));
                                    let (real_image_rows, local_real_files) =
                                        tokio::task::block_in_place(|| {
                                            tokio::runtime::Handle::current().block_on(
                                                best_effort_prepare_images_for_pdf(
                                                    &conn, &c.country,
                                                ),
                                            )
                                        });
                                    // Normalize images (strip ICC / rewrite) before PDF generation
                                    let t_norm_start = std::time::Instant::now();
                                    let _ = crate::image_downloader::normalize_album_images_for_pdf(&c.country);
                                    let normalize_images_ms = t_norm_start.elapsed().as_millis();
                                    let t_preflight_start = std::time::Instant::now();
                                    let album_dir = album_dir_for_ui(&c.db_path, &c.country);
                                    let stampalbum_only =
                                        super::inspect_album_format_status(&album_dir, &c.country)
                                            .using_stampalbum;
                                    let preflight_status_ms = t_preflight_start.elapsed().as_millis();
                                    let t_gen_start = std::time::Instant::now();
                                    let artifacts = tokio::task::block_in_place(|| {
                                        tokio::runtime::Handle::current().block_on(
                                            crate::config::with_album_config_override_async(
                                                &album_dir,
                                                || {
                                                    crate::album_globals::generate_album_output_conn_with_pdf_override_and_format(
                                                        &conn,
                                                        &c.country,
                                                        None::<fn(usize)>,
                                                        req.start_year,
                                                        req.end_year,
                                                        Some(true),
                                                        stampalbum_only,
                                                    )
                                                },
                                            ),
                                        )
                                    });
                                    let generate_and_render_ms = t_gen_start.elapsed().as_millis();
                                    if let Some(pdf_path) = artifacts.generated_pdf_path.as_ref() {
                                        log_runtime_event(&format!(
                                            "[PDF] Opening generated PDF: {}",
                                            pdf_path.display()
                                        ));
                                        let _ = open_local_path(pdf_path);
                                    }

                                    let gen_msg = if artifacts.generated_pdf_path.is_none() {
                                        if let Some(reason) = artifacts.pdf_failure_reason.as_deref() {
                                            format!(
                                                "Generated album text for {}, but no PDF was produced. Reason: {}",
                                                c.country, reason
                                            )
                                        } else {
                                            format!(
                                                "Generated album text for {}, but no PDF was produced.",
                                                c.country
                                            )
                                        }
                                    } else if real_image_rows > 0 && local_real_files == 0 {
                                        format!(
                                            "Generated album output and PDF for {}. Warning: no local real stamp images were found, so placeholders may dominate output.",
                                            c.country
                                        )
                                    } else {
                                        format!("Generated album output and PDF for {}", c.country)
                                    };
                                    let t_post_status_start = std::time::Instant::now();
                                    let known_valid_sa = if artifacts.generated_pdf_path.is_some()
                                        && artifacts
                                            .output_txt_path
                                            .extension()
                                            .and_then(|e| e.to_str())
                                            .is_some_and(|e| e.eq_ignore_ascii_case("stampalbum"))
                                    {
                                        Some(artifacts.output_txt_path.as_path())
                                    } else {
                                        None
                                    };
                                    let format_status =
                                        super::pdf_convert::inspect_album_format_status_with_known_valid(
                                            &album_dir,
                                            &c.country,
                                            known_valid_sa,
                                        );
                                    let post_status_ms = t_post_status_start.elapsed().as_millis();
                                    let total_ms = t_total.elapsed().as_millis();
                                    let timing_line = format!(
                                        "[PDF][Timing] bootstrap total={total_ms}ms (init_db={init_db_ms}ms, normalize_images={normalize_images_ms}ms, preflight_status={preflight_status_ms}ms, generate_and_render={generate_and_render_ms}ms, post_status={post_status_ms}ms)"
                                    );
                                    log::info!("{timing_line}");
                                    log_runtime_event(&timing_line);
                                    serde_json::to_string(&BootstrapGeneratePdfResponse {
                                        ok: true,
                                        message: gen_msg,
                                        generated_output_path: Some(artifacts.output_txt_path.display().to_string()),
                                        generated_pdf_path: artifacts
                                            .generated_pdf_path
                                            .as_ref()
                                            .map(|p| p.display().to_string()),
                                        action_log: get_runtime_log_since(log_start),
                                        album_format_status: Some(format_status),
                                    })
                                    .unwrap_or_else(|_| {
                                        "{\"ok\":false,\"message\":\"serialization failed\",\"generated_output_path\":null,\"generated_pdf_path\":null}"
                                            .to_string()
                                    })
                                }
                                Err(e) => serde_json::to_string(&BootstrapGeneratePdfResponse {
                                    ok: false,
                                    message: format!("failed to open DB {}: {}", c.db_path, e),
                                    generated_output_path: None,
                                    generated_pdf_path: None,
                                    action_log: Vec::new(),
                                    album_format_status: None,
                                })
                                .unwrap_or_else(|_| {
                                    "{\"ok\":false,\"message\":\"failed to open DB\",\"generated_output_path\":null,\"generated_pdf_path\":null}"
                                        .to_string()
                                }),
                            }
                        }
                        None => serde_json::to_string(&BootstrapGeneratePdfResponse {
                            ok: false,
                            message: "Selected country not found or missing DB".to_string(),
                            generated_output_path: None,
                            generated_pdf_path: None,
                            action_log: Vec::new(),
                            album_format_status: None,
                        })
                        .unwrap_or_else(|_| {
                            "{\"ok\":false,\"message\":\"selected country not found\",\"generated_output_path\":null,\"generated_pdf_path\":null}"
                                .to_string()
                        }),
                    }
                }
                Err(e) => serde_json::to_string(&BootstrapGeneratePdfResponse {
                    ok: false,
                    message: format!("invalid request: {}", e),
                    generated_output_path: None,
                    generated_pdf_path: None,
                    action_log: Vec::new(),
                    album_format_status: None,
                })
                .unwrap_or_else(|_| {
                    "{\"ok\":false,\"message\":\"invalid request\",\"generated_output_path\":null,\"generated_pdf_path\":null}"
                        .to_string()
                }),
            };

            let mut resp = Response::from_string(resp_json);
            if let Ok(h) = Header::from_bytes(&b"Content-Type"[..], &b"application/json"[..]) {
                resp = resp.with_header(h);
            }
            let _ = respond_secure(request, resp);
            continue;
        }

        if method == Method::Post && req_url == "/api/colnect-import" {
            let mut body = String::new();
            if request.as_reader().read_to_string(&mut body).is_err() {
                let _ = respond_secure(request, Response::empty(StatusCode(400)));
                continue;
            }

            let parsed: Result<ColnectImportRequest, _> = serde_json::from_str(&body);
            let resp_json = match parsed {
                Ok(req) => {
                    let requested_country = req.country.as_deref().unwrap_or("").trim();
                    if requested_country.is_empty() {
                        serde_json::to_string(&ColnectImportResponse {
                            ok: false,
                            message: "Select a country first, then use Import Colnect - user defined files.".to_string(),
                            files_processed: 0,
                            stamps_imported: 0,
                            stamps_skipped: 0,
                            errors: vec!["No country selected for bootstrap Colnect - user defined files import".to_string()],
                        })
                        .unwrap_or_else(|_| {
                            "{\"ok\":false,\"message\":\"serialization failed\",\"files_processed\":0,\"stamps_imported\":0,\"stamps_skipped\":0,\"errors\":[]}"
                                .to_string()
                        })
                    } else {
                        let found = scan_bootstrap_countries()
                            .into_iter()
                            .find(|c| c.country.eq_ignore_ascii_case(requested_country));
                        match found {
                            Some(c) => match crate::db_utils::init_db(&c.db_path) {
                                Ok(conn) => serde_json::to_string(&colnect_import_data(
                                    &conn,
                                    req,
                                    &c.db_path,
                                    &c.country,
                                ))
                                .unwrap_or_else(|_| {
                                    "{\"ok\":false,\"message\":\"serialization failed\",\"files_processed\":0,\"stamps_imported\":0,\"stamps_skipped\":0,\"errors\":[]}"
                                        .to_string()
                                }),
                                Err(e) => serde_json::to_string(&ColnectImportResponse {
                                    ok: false,
                                    message: format!("failed to open DB {}: {}", c.db_path, e),
                                    files_processed: 0,
                                    stamps_imported: 0,
                                    stamps_skipped: 0,
                                    errors: vec![format!("failed to open DB {}: {}", c.db_path, e)],
                                })
                                .unwrap_or_else(|_| {
                                    "{\"ok\":false,\"message\":\"failed to open DB\",\"files_processed\":0,\"stamps_imported\":0,\"stamps_skipped\":0,\"errors\":[]}"
                                        .to_string()
                                }),
                            },
                            None => serde_json::to_string(&ColnectImportResponse {
                                ok: false,
                                message: format!("Selected country '{}' not found.", requested_country),
                                files_processed: 0,
                                stamps_imported: 0,
                                stamps_skipped: 0,
                                errors: vec![format!("Selected country '{}' not found.", requested_country)],
                            })
                            .unwrap_or_else(|_| {
                                "{\"ok\":false,\"message\":\"selected country not found\",\"files_processed\":0,\"stamps_imported\":0,\"stamps_skipped\":0,\"errors\":[]}"
                                    .to_string()
                            }),
                        }
                    }
                }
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
            continue;
        }

        if method == Method::Post && req_url == "/api/bootstrap-pick-stampworld-file" {
            let mut body = String::new();
            let _ = request.as_reader().read_to_string(&mut body);
            match serde_json::from_str::<BootstrapPickColnectFileRequest>(&body) {
                Ok(req) => {
                    log_runtime_event(&format!(
                        "Opening StampWorld file picker for {}...",
                        req.country
                    ));
                    std::thread::spawn(move || {
                        let result = pick_and_copy_stampworld_file_via_dialog(&req.country);
                        log_runtime_event(&format!("StampWorld picker: {}", result.message));
                        let resp_json = serde_json::to_string(&result).unwrap_or_else(|_| {
                            "{\"ok\":false,\"picked\":false,\"message\":\"serialization error\"}"
                                .to_string()
                        });
                        let mut resp = Response::from_string(resp_json);
                        if let Ok(h) =
                            Header::from_bytes(&b"Content-Type"[..], &b"application/json"[..])
                        {
                            resp = resp.with_header(h);
                        }
                        let _ = respond_secure(request, resp);
                    });
                }
                Err(e) => {
                    let resp_json = serde_json::json!({
                        "ok": false,
                        "picked": false,
                        "message": format!("invalid request: {}", e)
                    })
                    .to_string();
                    let mut resp = Response::from_string(resp_json);
                    if let Ok(h) =
                        Header::from_bytes(&b"Content-Type"[..], &b"application/json"[..])
                    {
                        resp = resp.with_header(h);
                    }
                    let _ = respond_secure(request, resp);
                }
            }
            continue;
        }

        if method == Method::Post && req_url == "/api/bootstrap-pick-colnect-file" {
            let mut body = String::new();
            let _ = request.as_reader().read_to_string(&mut body);
            match serde_json::from_str::<BootstrapPickColnectFileRequest>(&body) {
                Ok(req) => {
                    log_runtime_event(&format!(
                        "Opening Colnect CSV file picker for {}...",
                        req.country
                    ));
                    std::thread::spawn(move || {
                        let result = pick_and_copy_colnect_file_via_dialog(&req.country);
                        log_runtime_event(&format!("Colnect CSV picker: {}", result.message));
                        let resp_json = serde_json::to_string(&result).unwrap_or_else(|_| {
                            "{\"ok\":false,\"picked\":false,\"message\":\"serialization error\"}"
                                .to_string()
                        });
                        let mut resp = Response::from_string(resp_json);
                        if let Ok(h) =
                            Header::from_bytes(&b"Content-Type"[..], &b"application/json"[..])
                        {
                            resp = resp.with_header(h);
                        }
                        let _ = respond_secure(request, resp);
                    });
                }
                Err(e) => {
                    let resp_json = serde_json::json!({
                        "ok": false,
                        "picked": false,
                        "message": format!("invalid request: {}", e)
                    })
                    .to_string();
                    let mut resp = Response::from_string(resp_json);
                    if let Ok(h) =
                        Header::from_bytes(&b"Content-Type"[..], &b"application/json"[..])
                    {
                        resp = resp.with_header(h);
                    }
                    let _ = respond_secure(request, resp);
                }
            }
            continue;
        }

        let _ = respond_secure(request, Response::empty(StatusCode(404)));
    }

    BootstrapHandlersState {
        selected,
        logout_requested,
        reload_requested,
    }
}
