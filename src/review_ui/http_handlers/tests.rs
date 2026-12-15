use super::{REVIEW_UI_HTML_CSP, find_latest_album_txt_for_conversion, serve_bootstrap_requests};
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
