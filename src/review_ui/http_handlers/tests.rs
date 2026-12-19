use super::{
    REVIEW_UI_HTML_CSP, ReviewHandlersStateRequests, find_latest_album_stampalbum,
    find_latest_album_txt_for_conversion, inspect_album_format_status, serve_bootstrap_requests,
    serve_review_requests,
};
use std::collections::HashMap;
use std::fs;
use std::sync::Arc;
use std::thread;
use std::time::Duration;
use tiny_http::Server;

#[test]
fn find_latest_album_txt_prefers_newer_year_range_over_stale_country_txt() {
    let dir = tempfile::tempdir().expect("tempdir");
    let stale = dir.path().join("Canada.txt");
    fs::write(&stale, "PAGE_START\n").expect("write stale");
    thread::sleep(Duration::from_millis(25));
    let newer = dir.path().join("Canada-1967-1967.txt");
    fs::write(&newer, "PAGE_START\n").expect("write newer");

    let chosen = find_latest_album_txt_for_conversion(dir.path(), "Canada")
        .expect("should select a txt file");
    assert_eq!(chosen, newer);
}

#[test]
fn review_ui_responses_emit_security_headers_and_html_csp() {
    let server = Arc::new(Server::http("127.0.0.1:0").expect("bind test server"));
    let addr = server.server_addr().to_ip().expect("server tcp addr");
    let worker_server = Arc::clone(&server);
    let worker = thread::spawn(move || {
        serve_bootstrap_requests(
            &worker_server,
            "<!doctype html><html><body>ok</body></html>",
        );
    });

    let client = reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(10))
        .build()
        .expect("http client");

    // 1. Bootstrap HTML page must include CSP + baseline security headers
    let html_resp = client.get(format!("http://{addr}/")).send().expect("GET /");
    assert_eq!(html_resp.status().as_u16(), 200);
    assert_eq!(
        html_resp
            .headers()
            .get("x-content-type-options")
            .and_then(|v| v.to_str().ok()),
        Some("nosniff")
    );
    assert_eq!(
        html_resp
            .headers()
            .get("x-frame-options")
            .and_then(|v| v.to_str().ok()),
        Some("DENY")
    );
    assert_eq!(
        html_resp
            .headers()
            .get("referrer-policy")
            .and_then(|v| v.to_str().ok()),
        Some("no-referrer")
    );
    assert_eq!(
        html_resp
            .headers()
            .get("content-security-policy")
            .and_then(|v| v.to_str().ok()),
        Some(REVIEW_UI_HTML_CSP)
    );
    assert!(REVIEW_UI_HTML_CSP.contains("default-src 'self'"));
    assert!(REVIEW_UI_HTML_CSP.contains("object-src 'none'"));
    assert!(REVIEW_UI_HTML_CSP.contains("frame-ancestors 'none'"));

    // 2. Release notes HTML endpoint must also include CSP + baseline headers
    let rn_resp = client
        .get(format!("http://{addr}/release-notes"))
        .send()
        .expect("GET /release-notes");
    assert_eq!(rn_resp.status().as_u16(), 200);
    assert_eq!(
        rn_resp
            .headers()
            .get("content-security-policy")
            .and_then(|v| v.to_str().ok()),
        Some(REVIEW_UI_HTML_CSP)
    );
    assert_eq!(
        rn_resp
            .headers()
            .get("x-frame-options")
            .and_then(|v| v.to_str().ok()),
        Some("DENY")
    );

    // 3. JSON API endpoints & 404 responses must include baseline security headers
    for (path, expected_status) in [
        ("/health", 200u16),
        ("/api/ping", 200),
        ("/no-such-route", 404),
    ] {
        let resp = client
            .get(format!("http://{addr}{path}"))
            .send()
            .expect("GET api route");
        assert_eq!(resp.status().as_u16(), expected_status);
        assert_eq!(
            resp.headers()
                .get("x-content-type-options")
                .and_then(|v| v.to_str().ok()),
            Some("nosniff")
        );
        assert_eq!(
            resp.headers()
                .get("x-frame-options")
                .and_then(|v| v.to_str().ok()),
            Some("DENY")
        );
        assert_eq!(
            resp.headers()
                .get("referrer-policy")
                .and_then(|v| v.to_str().ok()),
            Some("no-referrer")
        );
    }

    server.unblock();
    worker.join().expect("server thread finished");
}

#[test]
fn album_format_status_new_country_starts_stampalbum_only() {
    let dir = tempfile::tempdir().expect("tempdir");
    let status = inspect_album_format_status(dir.path(), "NewTheme");
    assert!(status.using_stampalbum);
    assert!(!status.can_convert_to_stampalbum);
    assert!(!status.can_export_txt);
    assert!(status.is_new_stampalbum_only);
    assert_eq!(status.status_label, "Using .stampalbum");
}

#[test]
fn album_format_status_legacy_txt_transitions_one_way_to_stampalbum() {
    let dir = tempfile::tempdir().expect("tempdir");
    let txt_path = dir.path().join("France.txt");
    fs::write(
        &txt_path,
        "ALBUM_PAGES_SIZE (215.9 279.4)\nALBUM_PAGES_MARGINS (15.0 15.0 15.0 15.0)\nALBUM_PAGES_SPACING (5.0 5.0)\nPAGE_START\nPAGE_TEXT_CENTRE (HB 14 \"France\")\n",
    )
    .expect("write legacy txt");

    let before = inspect_album_format_status(dir.path(), "France");
    assert!(!before.using_stampalbum);
    assert!(before.can_convert_to_stampalbum);
    assert!(!before.can_export_txt);
    assert!(!before.is_new_stampalbum_only);
    assert_eq!(before.status_label, "Legacy .txt");
    assert_eq!(before.legacy_txt_file.as_deref(), Some("France.txt"));

    let sa_path = dir.path().join("France.stampalbum");
    crate::native_pdf::albumeasy::convert_txt_to_stampalbum(&txt_path, &sa_path)
        .expect("convert txt to stampalbum");

    let after = inspect_album_format_status(dir.path(), "France");
    assert!(after.using_stampalbum);
    assert!(!after.can_convert_to_stampalbum);
    assert!(after.can_export_txt);
    assert!(!after.is_new_stampalbum_only);
    assert_eq!(after.status_label, "Using .stampalbum");
    assert_eq!(after.stampalbum_file.as_deref(), Some("France.stampalbum"));

    // Even if legacy .txt is touched later, country stays on .stampalbum (no re-enabling).
    thread::sleep(Duration::from_millis(25));
    fs::write(&txt_path, "PAGE_START\n# touched\n").expect("touch txt");
    let after_touch = inspect_album_format_status(dir.path(), "France");
    assert!(after_touch.using_stampalbum);
    assert!(!after_touch.can_convert_to_stampalbum);
    assert!(after_touch.can_export_txt);
}

#[test]
fn album_format_status_ignores_backups_and_exported_txt_copies() {
    let dir = tempfile::tempdir().expect("tempdir");
    let backup_txt = dir.path().join("Canada.created-20261216-120000.txt");
    let backup_sa = dir.path().join("Canada.created-20261216-120000.stampalbum");
    let exported_txt = dir.path().join("Canada.txt");
    fs::write(&backup_txt, "PAGE_START\n").expect("write backup txt");
    fs::write(&backup_sa, "STAMPALBUM 1\nNATIVE_PAGE_START\n").expect("write backup sa");
    fs::write(
        &exported_txt,
        format!(
            "{}\nPAGE_START\n",
            crate::native_pdf::albumeasy::EXPORTED_TXT_MARKER
        ),
    )
    .expect("write exported txt");

    assert!(find_latest_album_txt_for_conversion(dir.path(), "Canada").is_none());
    assert!(find_latest_album_stampalbum(dir.path(), "Canada").is_none());

    let status = inspect_album_format_status(dir.path(), "Canada");
    assert!(status.using_stampalbum);
    assert!(!status.can_convert_to_stampalbum);
    assert!(!status.can_export_txt);
}

#[test]
fn review_ui_http_convert_and_export_txt_lifecycle() {
    let dir = tempfile::tempdir().expect("tempdir");
    let db_path = dir.path().join("Testland.db");
    let db_str = db_path.to_string_lossy().to_string();
    let conn = crate::db_utils::init_db(&db_str).expect("init test db");

    let legacy_txt = dir.path().join("Testland.txt");
    fs::write(
        &legacy_txt,
        "ALBUM_PAGES_SIZE (215.9 279.4)\nALBUM_PAGES_MARGINS (15.0 15.0 15.0 15.0)\nALBUM_PAGES_SPACING (5.0 5.0)\nPAGE_START\nPAGE_TEXT_CENTRE (HB 14 \"Testland\")\n",
    )
    .expect("write legacy txt");

    let server = Arc::new(Server::http("127.0.0.1:0").expect("bind test server"));
    let addr = server.server_addr().to_ip().expect("server addr");
    let worker_server = Arc::clone(&server);

    let input = ReviewHandlersStateRequests {
        conn,
        db_path: db_str,
        album_name: "Testland".to_string(),
        html: "<!doctype html><html><body>ok</body></html>".to_string(),
        right_map: HashMap::new(),
        default_catalog_code: "sg".to_string(),
        default_sort_mode: "year_series_date_catalog".to_string(),
        odd_row_color: "#ffffff".to_string(),
        even_row_color: "#f2f2f2".to_string(),
        first_column_color: "#f2f6fb".to_string(),
        second_column_color: "#ffffff".to_string(),
        series_default_checked: true,
        description_default_checked: true,
        watermark_default_checked: true,
        design_default_checked: true,
        engraving_default_checked: true,
        perforation_default_checked: true,
        context_default_checked: true,
        colnect_links_default_checked: true,
        colnect_image_url_default_checked: true,
        colnect_metadata_default_checked: true,
        replace_sg_number_default_checked: false,
        right_unmatched_only_default_checked: false,
        show_imageless_left_rows_default: false,
        albumeasy_auto_generate_pdf_default: false,
        albumeasy_cli_configured: false,
        pdf_renderer: "albumeasy".to_string(),
        catalog_family_options: vec!["sg".to_string()],
    };

    let worker = thread::spawn(move || {
        let rt = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .enable_all()
            .build()
            .expect("tokio test runtime");
        let _guard = rt.enter();
        serve_review_requests(&worker_server, input);
    });

    let client = reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(10))
        .build()
        .expect("http client");

    // 1. Initial status: legacy .txt, convert enabled, export disabled.
    let s1: serde_json::Value = client
        .get(format!("http://{addr}/api/album-format-status"))
        .send()
        .expect("GET status 1")
        .json()
        .expect("status 1 json");
    assert_eq!(s1["using_stampalbum"], false);
    assert_eq!(s1["can_convert_to_stampalbum"], true);
    assert_eq!(s1["can_export_txt"], false);

    // 2. Convert to .stampalbum succeeds and switches country to Using .stampalbum.
    let conv1 = client
        .post(format!("http://{addr}/convert-to-stampalbum"))
        .header("Content-Type", "application/json")
        .body("{}")
        .send()
        .expect("POST convert 1");
    assert_eq!(conv1.status().as_u16(), 200);
    let conv1_json: serde_json::Value = conv1.json().expect("convert 1 json");
    assert_eq!(conv1_json["ok"], true);
    assert_eq!(conv1_json["album_format_status"]["using_stampalbum"], true);
    assert_eq!(
        conv1_json["album_format_status"]["can_convert_to_stampalbum"],
        false
    );
    assert_eq!(conv1_json["album_format_status"]["can_export_txt"], true);
    assert!(dir.path().join("Testland.stampalbum").exists());

    // 3. Re-converting once already on .stampalbum is rejected (409).
    let conv2 = client
        .post(format!("http://{addr}/convert-to-stampalbum"))
        .header("Content-Type", "application/json")
        .body("{}")
        .send()
        .expect("POST convert 2");
    assert_eq!(conv2.status().as_u16(), 409);

    // 4. Export .txt without acknowledgment checkbox is rejected (400).
    let exp_unacked = client
        .post(format!("http://{addr}/export-stampalbum-to-txt"))
        .header("Content-Type", "application/json")
        .body("{\"acknowledged\":false}")
        .send()
        .expect("POST export unacked");
    assert_eq!(exp_unacked.status().as_u16(), 400);

    // 5. Export .txt with acknowledgment succeeds, backs up prior .txt, and stays on .stampalbum.
    let exp_ok = client
        .post(format!("http://{addr}/export-stampalbum-to-txt"))
        .header("Content-Type", "application/json")
        .body("{\"acknowledged\":true}")
        .send()
        .expect("POST export ok");
    assert_eq!(exp_ok.status().as_u16(), 200);
    let exp_json: serde_json::Value = exp_ok.json().expect("export ok json");
    assert_eq!(exp_json["ok"], true);
    assert!(exp_json["backup_path"].as_str().is_some());
    assert_eq!(exp_json["album_format_status"]["using_stampalbum"], true);
    assert_eq!(
        exp_json["album_format_status"]["can_convert_to_stampalbum"],
        false
    );
    assert_eq!(exp_json["album_format_status"]["can_export_txt"], true);
    assert!(crate::native_pdf::albumeasy::is_exported_legacy_txt_file(
        &legacy_txt
    ));

    // 6. Status endpoint still reports Using .stampalbum after export.
    let s2: serde_json::Value = client
        .get(format!("http://{addr}/api/album-format-status"))
        .send()
        .expect("GET status 2")
        .json()
        .expect("status 2 json");
    assert_eq!(s2["using_stampalbum"], true);
    assert_eq!(s2["can_convert_to_stampalbum"], false);
    assert_eq!(s2["can_export_txt"], true);

    server.unblock();
    worker.join().expect("server thread finished");
}

#[test]
fn review_ui_http_inline_source_editor_fixes_validation_error_and_reconverts() {
    let dir = tempfile::tempdir().expect("tempdir");
    let db_path = dir.path().join("Editland.db");
    let db_str = db_path.to_string_lossy().to_string();
    let conn = crate::db_utils::init_db(&db_str).expect("init test db");

    // Line 5 intentionally has a syntax error (ROW_START_FS missing required spacing arg).
    let broken_txt = dir.path().join("Editland.txt");
    fs::write(
        &broken_txt,
        "ALBUM_PAGES_SIZE (215.9 279.4)\nALBUM_PAGES_MARGINS (15.0 15.0 15.0 15.0)\nALBUM_PAGES_SPACING (5.0 5.0)\nPAGE_START\nROW_START_FS (HN 6)\nSTAMP_ADD (25.0 30.0 \"1\" \"\" \"Blue\" \"\")\n",
    )
    .expect("write broken txt");

    let server = Arc::new(Server::http("127.0.0.1:0").expect("bind test server"));
    let addr = server.server_addr().to_ip().expect("server addr");
    let worker_server = Arc::clone(&server);

    let input = ReviewHandlersStateRequests {
        conn,
        db_path: db_str,
        album_name: "Editland".to_string(),
        html: "<!doctype html><html><body>ok</body></html>".to_string(),
        right_map: HashMap::new(),
        default_catalog_code: "sg".to_string(),
        default_sort_mode: "year_series_date_catalog".to_string(),
        odd_row_color: "#ffffff".to_string(),
        even_row_color: "#f2f2f2".to_string(),
        first_column_color: "#f2f6fb".to_string(),
        second_column_color: "#ffffff".to_string(),
        series_default_checked: true,
        description_default_checked: true,
        watermark_default_checked: true,
        design_default_checked: true,
        engraving_default_checked: true,
        perforation_default_checked: true,
        context_default_checked: true,
        colnect_links_default_checked: true,
        colnect_image_url_default_checked: true,
        colnect_metadata_default_checked: true,
        replace_sg_number_default_checked: false,
        right_unmatched_only_default_checked: false,
        show_imageless_left_rows_default: false,
        albumeasy_auto_generate_pdf_default: false,
        albumeasy_cli_configured: false,
        pdf_renderer: "native_pdf".to_string(),
        catalog_family_options: vec!["sg".to_string()],
    };

    let worker = thread::spawn(move || {
        let rt = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .enable_all()
            .build()
            .expect("tokio test runtime");
        let _guard = rt.enter();
        serve_review_requests(&worker_server, input);
    });

    let client = reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(10))
        .build()
        .expect("http client");

    // 1. Initial conversion fails validation and maps error back to line 5 of the .txt file.
    let fail_json: serde_json::Value = client
        .post(format!("http://{addr}/convert-to-stampalbum"))
        .header("Content-Type", "application/json")
        .body("{}")
        .send()
        .expect("POST convert fail")
        .json()
        .expect("fail json");
    assert_eq!(fail_json["ok"], false);
    assert_eq!(fail_json["issues"][0]["line"], 5);
    assert_eq!(fail_json["album_format_status"]["using_stampalbum"], false);

    // 2. Load source .txt via inline editor endpoint.
    let src_json: serde_json::Value = client
        .get(format!("http://{addr}/api/album-convert-source"))
        .send()
        .expect("GET convert source")
        .json()
        .expect("source json");
    assert_eq!(src_json["ok"], true);
    assert_eq!(src_json["file_name"], "Editland.txt");
    let fixed_content = src_json["content"]
        .as_str()
        .expect("content string")
        .replace("ROW_START_FS (HN 6)", "ROW_START_FS (HN 6 0.1 5.0)");

    // 3. Save fixed source .txt (must create timestamped backup).
    let save_json: serde_json::Value = client
        .post(format!("http://{addr}/api/album-convert-source"))
        .header("Content-Type", "application/json")
        .body(serde_json::json!({ "content": fixed_content }).to_string())
        .send()
        .expect("POST save source")
        .json()
        .expect("save json");
    assert_eq!(save_json["ok"], true);
    assert!(save_json["backup_path"].as_str().is_some());

    // 4. Re-running conversion now passes cleanly and activates Using .stampalbum!
    let ok_json: serde_json::Value = client
        .post(format!("http://{addr}/convert-to-stampalbum"))
        .header("Content-Type", "application/json")
        .body("{}")
        .send()
        .expect("POST convert ok")
        .json()
        .expect("ok json");
    assert_eq!(ok_json["ok"], true);
    assert_eq!(ok_json["album_format_status"]["using_stampalbum"], true);
    assert_eq!(
        ok_json["album_format_status"]["can_convert_to_stampalbum"],
        false
    );

    server.unblock();
    worker.join().expect("server thread finished");
}

#[test]
fn album_format_status_allows_repair_when_existing_stampalbum_is_invalid() {
    let dir = tempfile::tempdir().expect("tempdir");
    let txt_path = dir.path().join("Repairland.txt");
    let sa_path = dir.path().join("Repairland.stampalbum");
    fs::write(
        &txt_path,
        "ALBUM_PAGES_SIZE (215.9 279.4)\nALBUM_PAGES_MARGINS (15.0 15.0 15.0 15.0)\nALBUM_PAGES_SPACING (5.0 5.0)\nPAGE_START\nPAGE_TEXT_CENTRE (HB 14 \"Repairland\")\n",
    )
    .expect("write valid txt");
    // Malformed pre-existing .stampalbum (missing required args on ROW_START_FS).
    fs::write(
        &sa_path,
        "STAMPALBUM 1\nNATIVE_PAGE_SIZE (215.9 279.4)\nNATIVE_PAGE_MARGINS (15.0 15.0 15.0 15.0)\nNATIVE_PAGE_SPACING (5.0 5.0)\nNATIVE_PAGE_START\nROW_START_FS (HN 6)\n",
    )
    .expect("write malformed stampalbum");

    let status = inspect_album_format_status(dir.path(), "Repairland");
    assert!(
        !status.using_stampalbum,
        "malformed .stampalbum must NOT lock out legacy repair"
    );
    assert!(
        status.can_convert_to_stampalbum,
        "legacy repair path must remain enabled when .stampalbum fails validation"
    );
    assert!(!status.can_export_txt);
}

#[test]
fn converted_stampalbum_remains_active_during_generate_pdf_now() {
    let dir = tempfile::tempdir().expect("tempdir");
    let db_path = dir.path().join("Customland.db");
    let db_str = db_path.to_string_lossy().to_string();
    let conn = crate::db_utils::init_db(&db_str).expect("init test db");

    let legacy_txt = dir.path().join("Customland.txt");
    let custom_heading = "My Custom Hand-Edited Heading 1899";
    fs::write(
        &legacy_txt,
        format!(
            "ALBUM_PAGES_SIZE (215.9 279.4)\nALBUM_PAGES_MARGINS (15.0 15.0 15.0 15.0)\nALBUM_PAGES_SPACING (5.0 5.0)\nPAGE_START\nPAGE_TEXT_CENTRE (HB 14 \"{custom_heading}\")\n"
        ),
    )
    .expect("write legacy txt");

    let server = Arc::new(Server::http("127.0.0.1:0").expect("bind test server"));
    let addr = server.server_addr().to_ip().expect("server addr");
    let worker_server = Arc::clone(&server);

    let input = ReviewHandlersStateRequests {
        conn,
        db_path: db_str,
        album_name: "Customland".to_string(),
        html: "<!doctype html><html><body>ok</body></html>".to_string(),
        right_map: HashMap::new(),
        default_catalog_code: "sg".to_string(),
        default_sort_mode: "year_series_date_catalog".to_string(),
        odd_row_color: "#ffffff".to_string(),
        even_row_color: "#f2f2f2".to_string(),
        first_column_color: "#f2f6fb".to_string(),
        second_column_color: "#ffffff".to_string(),
        series_default_checked: true,
        description_default_checked: true,
        watermark_default_checked: true,
        design_default_checked: true,
        engraving_default_checked: true,
        perforation_default_checked: true,
        context_default_checked: true,
        colnect_links_default_checked: true,
        colnect_image_url_default_checked: true,
        colnect_metadata_default_checked: true,
        replace_sg_number_default_checked: false,
        right_unmatched_only_default_checked: false,
        show_imageless_left_rows_default: false,
        albumeasy_auto_generate_pdf_default: false,
        albumeasy_cli_configured: false,
        pdf_renderer: "native_pdf".to_string(),
        catalog_family_options: vec!["sg".to_string()],
    };

    let worker = thread::spawn(move || {
        let rt = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .enable_all()
            .build()
            .expect("tokio test runtime");
        let _guard = rt.enter();
        serve_review_requests(&worker_server, input);
    });

    let client = reqwest::blocking::Client::new();
    let conv_json: serde_json::Value = client
        .post(format!("http://{addr}/convert-to-stampalbum"))
        .header("Content-Type", "application/json")
        .body("{}")
        .send()
        .expect("POST convert")
        .json()
        .expect("conv json");
    assert_eq!(conv_json["ok"], true);

    let sa_path = dir.path().join("Customland.stampalbum");
    let before_gen = fs::read_to_string(&sa_path).expect("read converted stampalbum");
    assert!(before_gen.contains(custom_heading));

    let gen_json: serde_json::Value = client
        .post(format!("http://{addr}/generate-pdf-now"))
        .header("Content-Type", "application/json")
        .body(serde_json::json!({ "open_pdf": false }).to_string())
        .send()
        .expect("POST generate-pdf-now")
        .json()
        .expect("gen json");
    assert_eq!(gen_json["ok"], true, "gen response: {gen_json}");
    assert!(
        gen_json["generated_pdf_path"]
            .as_str()
            .is_some_and(|p| p.ends_with("Customland.pdf")),
        "expected Customland.pdf from active converted source: {gen_json}"
    );
    let after_gen = fs::read_to_string(&sa_path).expect("re-read converted stampalbum");
    assert_eq!(
        after_gen, before_gen,
        "Generate PDF Now must preserve the active converted .stampalbum source"
    );

    server.unblock();
    worker.join().expect("server thread finished");
}

#[cfg(unix)]
#[test]
fn save_convert_source_aborts_without_overwrite_when_backup_fails() {
    use std::os::unix::fs::PermissionsExt;

    let dir = tempfile::tempdir().expect("tempdir");
    let db_path = dir.path().join("ReadOnlyDir.db");
    let db_str = db_path.to_string_lossy().to_string();
    let conn = crate::db_utils::init_db(&db_str).expect("init test db");

    let legacy_txt = dir.path().join("ReadOnlyDir.txt");
    let original_body = "PAGE_START\n# original contents must remain intact\n";
    fs::write(&legacy_txt, original_body).expect("write legacy txt");

    let server = Arc::new(Server::http("127.0.0.1:0").expect("bind test server"));
    let addr = server.server_addr().to_ip().expect("server addr");
    let worker_server = Arc::clone(&server);

    let input = ReviewHandlersStateRequests {
        conn,
        db_path: db_str,
        album_name: "ReadOnlyDir".to_string(),
        html: "<!doctype html><html><body>ok</body></html>".to_string(),
        right_map: HashMap::new(),
        default_catalog_code: "sg".to_string(),
        default_sort_mode: "year_series_date_catalog".to_string(),
        odd_row_color: "#ffffff".to_string(),
        even_row_color: "#f2f2f2".to_string(),
        first_column_color: "#f2f6fb".to_string(),
        second_column_color: "#ffffff".to_string(),
        series_default_checked: true,
        description_default_checked: true,
        watermark_default_checked: true,
        design_default_checked: true,
        engraving_default_checked: true,
        perforation_default_checked: true,
        context_default_checked: true,
        colnect_links_default_checked: true,
        colnect_image_url_default_checked: true,
        colnect_metadata_default_checked: true,
        replace_sg_number_default_checked: false,
        right_unmatched_only_default_checked: false,
        show_imageless_left_rows_default: false,
        albumeasy_auto_generate_pdf_default: false,
        albumeasy_cli_configured: false,
        pdf_renderer: "native_pdf".to_string(),
        catalog_family_options: vec!["sg".to_string()],
    };

    let worker = thread::spawn(move || {
        let rt = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .enable_all()
            .build()
            .expect("tokio test runtime");
        let _guard = rt.enter();
        serve_review_requests(&worker_server, input);
    });

    let orig_perms = fs::metadata(dir.path()).expect("meta").permissions();
    let mut ro_perms = orig_perms.clone();
    ro_perms.set_mode(0o555);
    fs::set_permissions(dir.path(), ro_perms).expect("set dir readonly");

    let client = reqwest::blocking::Client::new();
    let resp = client
        .post(format!("http://{addr}/api/album-convert-source"))
        .header("Content-Type", "application/json")
        .body(serde_json::json!({ "content": "PAGE_START\n# overwritten\n" }).to_string())
        .send()
        .expect("POST save source");
    let status = resp.status();
    let body: serde_json::Value = resp.json().expect("save json");

    fs::set_permissions(dir.path(), orig_perms).expect("restore dir perms");

    if status.as_u16() == 500 {
        assert_eq!(body["ok"], false);
        assert_eq!(
            fs::read_to_string(&legacy_txt).expect("re-read legacy txt"),
            original_body,
            "original source .txt must NOT be overwritten when backup fails"
        );
    }

    server.unblock();
    worker.join().expect("server thread finished");
}

#[test]
fn direct_render_shortcut_regenerates_on_year_range_mismatch_or_sort_mode_change() {
    use super::pdf_convert::active_converted_stampalbum_for_direct_render;
    use crate::review_ui::ReviewGeneratePdfRequest;

    let dir = tempfile::tempdir().expect("tempdir");
    let db_path = dir.path().join("RangeSort.db");
    let db_str = db_path.to_string_lossy().to_string();
    let _conn = crate::db_utils::init_db(&db_str).expect("init db");

    let sa_unqualified = dir.path().join("RangeSort.stampalbum");
    fs::write(
        &sa_unqualified,
        "STAMPALBUM 1\n# Converted from RangeSort.txt for native_pdf\nNATIVE_PAGE_SIZE (215.9 279.4)\nNATIVE_PAGE_MARGINS (15.0 15.0 15.0 15.0)\nNATIVE_PAGE_SPACING (5.0 5.0)\nNATIVE_PAGE_START\n",
    )
    .expect("write unqualified stampalbum");

    let make_req = |start_year, end_year, sort_mode: Option<&str>| ReviewGeneratePdfRequest {
        open_pdf: false,
        start_year,
        end_year,
        sort_mode: sort_mode.map(ToString::to_string),
        render_existing_stampalbum: false,
        filters: crate::album_globals::selection::ColnectPdfFilters::default(),
    };
    let base_req = make_req(None, None, None);
    assert!(
        active_converted_stampalbum_for_direct_render(
            dir.path(),
            &db_str,
            "RangeSort",
            "year_series_date_catalog",
            &base_req
        )
        .is_some(),
        "matching default request should reuse converted source"
    );

    let start_only = make_req(Some(1970), None, None);
    assert!(
        active_converted_stampalbum_for_direct_render(
            dir.path(),
            &db_str,
            "RangeSort",
            "year_series_date_catalog",
            &start_only
        )
        .is_none(),
        "start-only year request must bypass direct-render shortcut"
    );

    let full_range = make_req(Some(1970), Some(1980), None);
    assert!(
        active_converted_stampalbum_for_direct_render(
            dir.path(),
            &db_str,
            "RangeSort",
            "year_series_date_catalog",
            &full_range
        )
        .is_none(),
        "unqualified filename must not bypass requested year bounds"
    );

    let changed_sort = make_req(None, None, Some("catalog_number"));
    assert!(
        active_converted_stampalbum_for_direct_render(
            dir.path(),
            &db_str,
            "RangeSort",
            "year_series_date_catalog",
            &changed_sort
        )
        .is_none(),
        "changed sort_mode must bypass direct-render shortcut"
    );

    let same_sort = make_req(None, None, Some("year_series_date_catalog"));
    assert!(
        active_converted_stampalbum_for_direct_render(
            dir.path(),
            &db_str,
            "RangeSort",
            "year_series_date_catalog",
            &same_sort
        )
        .is_some(),
        "matching sort_mode should still reuse converted source"
    );
}

#[test]
fn album_format_status_enables_upgrade_when_native_todo_command_is_now_supported() {
    let dir = tempfile::tempdir().expect("tempdir");
    let txt_path = dir.path().join("UpgradeHex.txt");
    let sa_path = dir.path().join("UpgradeHex.stampalbum");
    fs::write(
        &txt_path,
        "ALBUM_PAGES_SIZE (215.9 279.4)\nALBUM_PAGES_MARGINS (15.0 15.0 15.0 15.0)\nALBUM_PAGES_SPACING (5.0 5.0)\nPAGE_START\nROW_START_FS (HN 6 0.2 5.0)\nSTAMP_ADD_HEXAGON (30 26 \"\" \"\" \"Hex\" \"\")\n",
    )
    .expect("write legacy txt");
    fs::write(
        &sa_path,
        "STAMPALBUM 1\n# Converted from UpgradeHex.txt for native_pdf\nNATIVE_PAGE_SIZE (215.9 279.4)\nNATIVE_PAGE_MARGINS (15.0 15.0 15.0 15.0)\nNATIVE_PAGE_SPACING (5.0 5.0)\nNATIVE_PAGE_START\n# NATIVE-TODO: STAMP_ADD_HEXAGON (30 26 \"\" \"\" \"Hex\" \"\")\n",
    )
    .expect("write older converted stampalbum with TODO");

    let status = inspect_album_format_status(dir.path(), "UpgradeHex");
    assert!(status.using_stampalbum);
    assert!(
        status.can_convert_to_stampalbum,
        "now-supported NATIVE-TODO command must re-enable upgrade conversion: {status:?}"
    );
    assert!(status.can_export_txt);
}

#[test]
fn inspect_album_format_status_short_circuits_validation_when_no_legacy_txt_or_known_valid() {
    use super::pdf_convert::inspect_album_format_status_with_known_valid;

    // 1. No legacy .txt sibling: status must NOT trigger Native PDF validation even if
    //    the .stampalbum would fail validation (repair branch is unreachable without .txt).
    let dir_only = tempfile::tempdir().expect("tempdir");
    let sa_only = dir_only.path().join("NativeOnly.stampalbum");
    fs::write(&sa_only, "STAMPALBUM 1\nROW_START_FS (HN 6)\n").expect("write sa");
    let status_only = inspect_album_format_status(dir_only.path(), "NativeOnly");
    assert!(status_only.using_stampalbum);
    assert!(!status_only.can_convert_to_stampalbum);
    assert!(status_only.can_export_txt);

    // 2. Legacy .txt sibling exists, but caller passes known_valid_stampalbum == sa_path
    //    (e.g., immediately after Native PDF render succeeded): skip redundant re-validation.
    let dir_both = tempfile::tempdir().expect("tempdir");
    let txt_both = dir_both.path().join("Both.txt");
    let sa_both = dir_both.path().join("Both.stampalbum");
    fs::write(&txt_both, "PAGE_START\n").expect("write txt");
    fs::write(&sa_both, "STAMPALBUM 1\nROW_START_FS (HN 6)\n").expect("write sa");

    let status_cached =
        inspect_album_format_status_with_known_valid(dir_both.path(), "Both", Some(&sa_both));
    assert!(status_cached.using_stampalbum);
    assert!(status_cached.can_export_txt);

    // Without known_valid_stampalbum, the repair detector still catches the malformed file.
    let status_uncached = inspect_album_format_status(dir_both.path(), "Both");
    assert!(!status_uncached.using_stampalbum);
    assert!(status_uncached.can_convert_to_stampalbum);
}

#[test]
fn inspect_album_format_status_handles_multibyte_utf8_at_byte_12_without_panicking() {
    let dir = tempfile::tempdir().expect("tempdir");
    let sa_path = dir.path().join("Switzerland.stampalbum");
    // Multi-byte UTF-8 characters (e.g. 'ü' at bytes 11..13) in both non-comment
    // Wikipedia text-block content and comment lines must never panic when scanning
    // for `# NATIVE-TODO:` markers.
    fs::write(
        &sa_path,
        concat!(
            "STAMPALBUM 1\n",
            "NATIVE_PAGE_START\n",
            "NATIVE_TEXT_BLOCK_START ()\n",
            "Canton of Zürich issued famous early stamps.\n",
            "12345678901ü trailing text\n",
            "# 12345678901ü comment with umlaut crossing byte 12\n",
            "##  native-todo: STAMP_ADD_HEXAGON (30 26 \"\" \"\" \"\" \"\")\n",
            "NATIVE_TEXT_BLOCK_END\n",
        ),
    )
    .expect("write utf8 stampalbum");

    let status = inspect_album_format_status(dir.path(), "Switzerland");
    assert!(status.using_stampalbum);
    assert!(status.can_export_txt);
}
