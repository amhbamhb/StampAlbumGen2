use super::*;

#[test]
fn semver_parsing_and_comparison() {
    assert_eq!(parse_semver("1.14.3"), Some((1, 14, 3)));
    assert_eq!(parse_semver("v1.15.0"), Some((1, 15, 0)));
    assert_eq!(parse_semver("v2.0.0-rc1"), Some((2, 0, 0)));
    assert_eq!(parse_semver("invalid"), None);

    assert!(is_newer_version("1.14.3", "1.15.0"));
    assert!(is_newer_version("1.14.3", "v1.14.4"));
    assert!(is_newer_version("1.14.3", "2.0.0"));
    assert!(!is_newer_version("1.15.0", "1.15.0"));
    assert!(!is_newer_version("1.15.0", "1.14.9"));
    assert!(!is_newer_version("2.0.0", "1.99.99"));
}

#[test]
fn target_names_match_platform() {
    let bin = target_binary_name();
    let chk = target_checksum_name();

    if cfg!(target_os = "windows") {
        assert_eq!(bin, "stamp_album_gen2.exe");
        assert_eq!(chk, "stamp_album_gen2.exe.sha256");
    } else {
        assert_eq!(bin, "stamp_album_gen2");
        assert_eq!(chk, "stamp_album_gen2.sha256");
    }
}

#[test]
fn test_strip_verbatim_path_prefix() {
    assert_eq!(
        strip_verbatim_path_prefix(r"\\?\C:\Users\ray1\repo\app.exe"),
        r"C:\Users\ray1\repo\app.exe"
    );
    assert_eq!(
        strip_verbatim_path_prefix(r"\\?\UNC\server\share\app.exe"),
        r"\\server\share\app.exe"
    );
    assert_eq!(
        strip_verbatim_path_prefix(r"C:\Users\ray1\repo\app.exe"),
        r"C:\Users\ray1\repo\app.exe"
    );
    assert_eq!(
        strip_verbatim_path_prefix("/usr/local/bin/stamp_album_gen2"),
        "/usr/local/bin/stamp_album_gen2"
    );
}

#[test]
fn test_build_restart_arguments_defaults_to_review_ui() {
    let args: Vec<String> = vec![];
    let res = build_restart_arguments(args);
    assert_eq!(res, vec!["--review-ui".to_string()]);

    let res_existing = build_restart_arguments(vec!["--review-ui".to_string()]);
    assert_eq!(res_existing, vec!["--review-ui".to_string()]);

    let res_short = build_restart_arguments(vec!["-r".to_string()]);
    assert_eq!(res_short, vec!["-r".to_string()]);
}

#[test]
fn test_build_restart_arguments_preserves_scraping_and_cli() {
    let res = build_restart_arguments(vec![
        "--source".to_string(),
        "stampworld".to_string(),
        "--album-name".to_string(),
        "Malta".to_string(),
    ]);
    assert_eq!(
        res,
        vec![
            "--source".to_string(),
            "stampworld".to_string(),
            "--album-name".to_string(),
            "Malta".to_string(),
        ]
    );

    let res_help = build_restart_arguments(vec!["--help".to_string()]);
    assert_eq!(res_help, vec!["--help".to_string()]);

    let res_update = build_restart_arguments(vec!["--update".to_string()]);
    assert_eq!(res_update, vec!["--update".to_string()]);
}

#[test]
fn test_build_restart_arguments_preserves_custom_db() {
    let res = build_restart_arguments(vec![
        "--db-path".to_string(),
        "Albums/Malta/Malta.db".to_string(),
    ]);
    assert_eq!(
        res,
        vec![
            "--db-path".to_string(),
            "Albums/Malta/Malta.db".to_string(),
            "--review-ui".to_string(),
        ]
    );
}

#[test]
fn test_build_windows_restart_script() {
    let exe = Path::new(r"C:\Program Files\StampAlbum\stamp_album_gen2.exe");
    let args = vec![
        "--review-ui".to_string(),
        "Albums/My Album/My Album.db".to_string(),
    ];
    let script = build_windows_restart_script(exe, &args);

    assert!(script.starts_with("@echo off\r\nping 127.0.0.1 -n 3 >nul\r\n"));
    assert!(script.contains(
        r#"start "" /D "C:\Program Files\StampAlbum" "C:\Program Files\StampAlbum\stamp_album_gen2.exe" --review-ui "Albums/My Album/My Album.db""#
    ));
    assert!(script.ends_with("(goto) 2>nul & del \"%~f0\"\r\n"));
    // Ensure no escaped quotes like \"\" exist
    assert!(!script.contains(r#"\""#));
}

#[test]
fn test_build_unix_restart_script() {
    let exe = Path::new("/usr/local/bin/stamp_album_gen2");
    let args = vec![
        "--review-ui".to_string(),
        "Albums/My Album/My Album.db".to_string(),
    ];
    let (script, sh_args) = build_unix_restart_script(exe, &args);

    assert_eq!(
        script,
        "chmod +x \"$0\" 2>/dev/null; sleep 2; exec \"$0\" \"$1\" \"$2\""
    );
    assert_eq!(
        sh_args,
        vec![
            "/usr/local/bin/stamp_album_gen2".to_string(),
            "--review-ui".to_string(),
            "Albums/My Album/My Album.db".to_string(),
        ]
    );
}

#[test]
fn test_sanitize_executable_path() {
    let normal = Path::new(r"C:\Apps\StampAlbum\stamp_album_gen2.exe");
    assert_eq!(sanitize_executable_path(normal), normal);

    let relocated = Path::new(
        r"C:\Apps\StampAlbum\.stamp_album_gen2.0123456789abcdef0123456789abcdef.__relocated__.exe",
    );
    assert_eq!(
        sanitize_executable_path(relocated),
        PathBuf::from(r"C:\Apps\StampAlbum\stamp_album_gen2.exe")
    );

    let temp = Path::new(
        r"C:\Apps\StampAlbum\.stamp_album_gen2.0123456789abcdef0123456789abcdef.__temp__.exe",
    );
    assert_eq!(
        sanitize_executable_path(temp),
        PathBuf::from(r"C:\Apps\StampAlbum\stamp_album_gen2.exe")
    );

    let unix_relocated = Path::new(
        "/usr/local/bin/.stamp_album_gen2.0123456789abcdef0123456789abcdef.__relocated__.exe",
    );
    assert_eq!(
        sanitize_executable_path(unix_relocated),
        PathBuf::from("/usr/local/bin/stamp_album_gen2.exe")
    );

    let bare = Path::new(".stamp_album_gen2.0123456789abcdef0123456789abcdef.__relocated__.exe");
    assert_eq!(
        sanitize_executable_path(bare),
        PathBuf::from("stamp_album_gen2.exe")
    );
}

#[test]
fn pre_update_backup_check_aborts_and_reports_failed_databases() {
    let ok_summary = crate::db_utils::migrations::BulkBackupSummary {
        backed_up: vec![PathBuf::from("Albums/Canada/db_backups/Canada.db.bak.1")],
        failed: Vec::new(),
    };
    assert!(ensure_pre_update_backups_succeeded(&ok_summary).is_ok());

    let bad_summary = crate::db_utils::migrations::BulkBackupSummary {
        backed_up: vec![PathBuf::from("Albums/Canada/db_backups/Canada.db.bak.1")],
        failed: vec![(
            PathBuf::from("Albums/Switzerland/Switzerland.db"),
            "permission denied".to_string(),
        )],
    };
    let err = ensure_pre_update_backups_succeeded(&bad_summary)
        .expect_err("failed country backups must abort the update");
    assert!(err.contains("Switzerland.db"));
    assert!(err.contains("permission denied"));
    assert!(err.contains("Aborting update"));
}
