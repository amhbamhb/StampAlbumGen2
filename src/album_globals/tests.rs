use super::wait_for_generated_pdf_with_timing;
use std::fs;
use std::time::{Duration, SystemTime};

#[test]
fn albumeasy_errors_are_detected_in_both_output_streams() {
    let output = super::albumeasy_diagnostics(
        b"Generating the Album ...\n",
        b"Error in line 74: images/coat_of_arms.png was not found.\n",
    );
    assert!(output.contains("Generating the Album"));
    assert!(super::albumeasy_reported_error(&output));
    assert!(super::albumeasy_reported_error(" ERROR: Invalid album"));
    assert!(!super::albumeasy_reported_error("Generated successfully"));
}

#[cfg(unix)]
#[test]
fn albumeasy_success_exit_with_render_error_fails_without_pdf_timeout() {
    use std::os::unix::fs::PermissionsExt;
    let dir = tempfile::tempdir().expect("renderer test directory");
    let launcher = dir.path().join("AlbumEasytest.sh");
    fs::write(
        &launcher,
        include_str!("../../tests/fixtures/albumeasy_render_error.sh"),
    )
    .expect("write test launcher");
    fs::set_permissions(&launcher, fs::Permissions::from_mode(0o755))
        .expect("launcher permissions");
    let txt = dir.path().join("album.txt");
    fs::write(&txt, b"").expect("test album");
    let started = std::time::Instant::now();
    let (pdf, failure) = super::maybe_generate_album_pdf_with_settings(
        &txt,
        true,
        crate::config::PdfRenderer::AlbumEasy,
        launcher.to_str(),
        Duration::from_secs(30),
        None,
        false,
    );
    assert!(pdf.is_none());
    let reason = failure.expect("render error");
    assert!(reason.contains("Error in line 74"));
    assert!(reason.contains("images/coat_of_arms.png"));
    assert!(started.elapsed() < Duration::from_secs(5));
    assert!(!reason.contains("within 30 seconds"));
}

#[cfg(unix)]
#[test]
fn albumeasy_captured_output_preserves_successful_pdf_generation() {
    use std::os::unix::fs::PermissionsExt;
    let dir = tempfile::tempdir().expect("renderer test directory");
    let launcher = dir.path().join("AlbumEasy success.sh");
    fs::write(
        &launcher,
        include_str!("../../tests/fixtures/albumeasy_render_success.sh"),
    )
    .expect("write test launcher");
    fs::set_permissions(&launcher, fs::Permissions::from_mode(0o755))
        .expect("launcher permissions");
    let txt = dir.path().join("album with spaces.txt");
    fs::write(&txt, b"").expect("test album");
    let (pdf, failure) = super::maybe_generate_album_pdf_with_settings(
        &txt,
        true,
        crate::config::PdfRenderer::AlbumEasy,
        launcher.to_str(),
        Duration::from_secs(1),
        None,
        false,
    );
    assert_eq!(pdf, Some(txt.with_extension("pdf")));
    assert_eq!(failure, None);
}

#[test]
fn native_pdf_renderer_generates_pdf_without_albumeasy_cli() {
    let dir = tempfile::tempdir().expect("native pdf test directory");
    let txt = dir.path().join("native_test.txt");
    fs::write(
        &txt,
        "ALBUM_PAGES_SIZE (215.9 279.4)\nALBUM_PAGES_MARGINS (15.0 15.0 15.0 15.0)\nALBUM_PAGES_SPACING (6.0 6.0)\nPAGE_START\nPAGE_TEXT_CENTRE (HB 14 \"Native Dispatch Test\")\n",
    )
    .expect("write test album");
    let (pdf, failure) = super::maybe_generate_album_pdf_with_settings(
        &txt,
        true,
        crate::config::PdfRenderer::NativePdf,
        None,
        Duration::from_secs(10),
        None,
        true,
    );
    assert_eq!(failure, None);
    let pdf_path = pdf.expect("expected generated native pdf");
    assert!(pdf_path.exists());
    let bytes = fs::read(&pdf_path).expect("read generated pdf");
    assert!(bytes.starts_with(b"%PDF-"));
}

#[test]
fn native_pdf_ignores_stale_stampalbum_when_conversion_did_not_succeed() {
    let dir = tempfile::tempdir().expect("stale stampalbum test directory");
    let txt = dir.path().join("fresh.txt");
    let stale_stampalbum = dir.path().join("fresh.stampalbum");
    fs::write(
        &txt,
        "ALBUM_PAGES_SIZE (215.9 279.4)\nALBUM_PAGES_MARGINS (15.0 15.0 15.0 15.0)\nALBUM_PAGES_SPACING (6.0 6.0)\nPAGE_START\nPAGE_TEXT_CENTRE (HB 14 \"Fresh TXT Content\")\n",
    )
    .expect("write fresh txt");
    fs::write(
        &stale_stampalbum,
        "STAMPALBUM 1\nNATIVE_UNKNOWN_BROKEN_COMMAND (invalid)\n",
    )
    .expect("write broken stale stampalbum");

    let (pdf, failure) = super::maybe_generate_album_pdf_with_settings(
        &txt,
        true,
        crate::config::PdfRenderer::NativePdf,
        None,
        Duration::from_secs(10),
        None,
        false,
    );
    assert_eq!(failure, None);
    let pdf_path = pdf.expect("expected generated native pdf from fresh txt");
    assert!(pdf_path.exists());
    let bytes = fs::read(&pdf_path).expect("read generated pdf");
    assert!(bytes.starts_with(b"%PDF-"));
}

#[test]
fn albumeasy_renderer_without_cli_returns_clear_error() {
    let dir = tempfile::tempdir().expect("albumeasy missing cli test directory");
    let txt = dir.path().join("missing_cli.txt");
    fs::write(&txt, "PAGE_START\n").expect("write test album");
    let (pdf, failure) = super::maybe_generate_album_pdf_with_settings(
        &txt,
        true,
        crate::config::PdfRenderer::AlbumEasy,
        None,
        Duration::from_secs(1),
        None,
        false,
    );
    assert!(pdf.is_none());
    let reason = failure.expect("expected missing cli error");
    assert!(reason.contains("AlbumEasy CLI is not configured"));
    assert!(reason.contains("native_pdf"));
}

#[test]
fn wait_for_generated_pdf_rejects_missing_empty_and_stale_files() {
    let dir = tempfile::tempdir().expect("PDF test directory");
    let path = dir.path().join("album.pdf");
    let timeout = Duration::from_millis(30);
    let poll = Duration::from_millis(100);
    assert!(!wait_for_generated_pdf_with_timing(
        &path, None, timeout, poll
    ));
    fs::write(&path, b"").expect("empty PDF");
    assert!(!wait_for_generated_pdf_with_timing(
        &path, None, timeout, poll
    ));
    fs::write(&path, b"old PDF").expect("stale PDF");
    let modified = fs::metadata(&path)
        .expect("metadata")
        .modified()
        .expect("mtime");
    assert!(!wait_for_generated_pdf_with_timing(
        &path,
        Some(modified),
        timeout,
        poll
    ));
    assert!(wait_for_generated_pdf_with_timing(
        &path, None, timeout, poll
    ));
}

// #[cfg(unix)]
// #[test]
// fn albumeasy_pdf_timeout_failure_reports_actual_wait() {
//     use std::os::unix::fs::PermissionsExt;
//     let dir = tempfile::tempdir().expect("launcher test directory");
//     let launcher = dir.path().join("AlbumEasytest.sh");
//     fs::write(
//         &launcher,
//         include_str!("../../tests/fixtures/albumeasy_success.sh"),
//     )
//     .expect("write test launcher");
//     fs::set_permissions(&launcher, fs::Permissions::from_mode(0o755))
//         .expect("launcher permissions");
//     let txt = dir.path().join("album.txt");
//     fs::write(&txt, b"").expect("test album");
//     let (pdf, failure) = super::maybe_generate_album_pdf_with_settings(
//         &txt,
//         true,
//         launcher.to_str(),
//         Duration::from_secs(1),
//     );
//     assert!(pdf.is_none());
//     assert_eq!(
//         failure,
//         Some(format!(
//             "AlbumEasy ran but no PDF appeared at '{}' within 1 seconds",
//             txt.with_extension("pdf").display(),
//         ))
//     );
// }

#[test]
fn wait_for_generated_pdf_detects_delayed_new_write() {
    let temp_dir = tempfile::tempdir().expect("tempdir should be created");
    let pdf_path = temp_dir.path().join("album.pdf");

    fs::write(&pdf_path, b"old").expect("seed file should be written");
    let previous_modified = fs::metadata(&pdf_path)
        .ok()
        .and_then(|m| m.modified().ok())
        .or(Some(SystemTime::now()));

    std::thread::sleep(Duration::from_millis(150));
    let delayed_path = pdf_path.clone();
    let writer = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(250));
        fs::write(delayed_path, b"new-content").expect("delayed file write should succeed");
    });

    let observed = wait_for_generated_pdf_with_timing(
        &pdf_path,
        previous_modified,
        Duration::from_secs(2),
        Duration::from_millis(50),
    );

    writer.join().expect("delayed writer thread should finish");
    assert!(
        observed,
        "expected delayed PDF write to be detected within timeout"
    );
}

#[test]
fn direct_stampalbum_artifact_renders_native_pdf_without_creating_txt() {
    let dir = tempfile::tempdir().expect("tempdir");
    let sa_path = dir.path().join("DirectOnly.stampalbum");
    fs::write(
        &sa_path,
        "STAMPALBUM 1\nNATIVE_PAGE_SIZE (215.9 279.4)\nNATIVE_PAGE_MARGINS (15.0 15.0 15.0 15.0)\nNATIVE_PAGE_SPACING (6.0 6.0)\nNATIVE_PAGE_START\nPAGE_TEXT_CENTRE (HB 14 \"Direct StampAlbum Test\")\n",
    )
    .expect("write stampalbum");

    let artifacts = super::pdf_runner::generated_artifacts_from_path(sa_path.clone(), Some(true));
    assert_eq!(artifacts.output_txt_path, sa_path);
    assert_eq!(artifacts.pdf_failure_reason, None);
    let pdf_path = artifacts
        .generated_pdf_path
        .expect("expected PDF from direct .stampalbum");
    assert!(pdf_path.exists());
    let bytes = fs::read(&pdf_path).expect("read pdf");
    assert!(bytes.starts_with(b"%PDF-"));
    assert!(
        !dir.path().join("DirectOnly.txt").exists(),
        "direct .stampalbum rendering must not create a .txt file"
    );
}
