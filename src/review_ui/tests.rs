#[test]
fn test_parse_query_flag_with_default() {
    use super::parse_query_flag_with_default;

    assert!(parse_query_flag_with_default("/", "show_no_image", true));
    assert!(!parse_query_flag_with_default("/", "show_no_image", false));

    assert!(parse_query_flag_with_default(
        "/?show_no_image=1",
        "show_no_image",
        false
    ));
    assert!(parse_query_flag_with_default(
        "/?show_no_image=true",
        "show_no_image",
        false
    ));
    assert!(parse_query_flag_with_default(
        "/?show_no_image=yes",
        "show_no_image",
        false
    ));
    assert!(parse_query_flag_with_default(
        "/?show_no_image=on",
        "show_no_image",
        false
    ));
    assert!(parse_query_flag_with_default(
        "/?show_no_image",
        "show_no_image",
        false
    ));

    assert!(!parse_query_flag_with_default(
        "/?show_no_image=0",
        "show_no_image",
        true
    ));
    assert!(!parse_query_flag_with_default(
        "/?show_no_image=false",
        "show_no_image",
        true
    ));
    assert!(!parse_query_flag_with_default(
        "/?show_no_image=no",
        "show_no_image",
        true
    ));
    assert!(!parse_query_flag_with_default(
        "/?show_no_image=off",
        "show_no_image",
        true
    ));
}

#[cfg(unix)]
#[test]
fn linux_folder_picker_distinguishes_selection_cancel_and_failure() {
    use std::os::unix::process::ExitStatusExt;
    let output = |code, stdout: &[u8], stderr: &[u8]| std::process::Output {
        status: std::process::ExitStatus::from_raw(code << 8),
        stdout: stdout.to_vec(),
        stderr: stderr.to_vec(),
    };
    for name in ["zenity", "kdialog"] {
        assert_eq!(
            super::folder_picker_result(name, output(0, b"/tmp/Documents with spaces\n", b""))
                .expect("selected"),
            Some("/tmp/Documents with spaces".to_string())
        );
        assert_eq!(
            super::folder_picker_result(name, output(1, b"", b"")).expect("cancelled"),
            None
        );
        let error = super::folder_picker_result(name, output(2, b"", b"cannot open display"))
            .expect_err("picker failure");
        assert!(error.contains(name));
        assert!(error.contains("cannot open display"));
        assert!(
            super::folder_picker_result(name, output(0, &[0xff], b"")).is_err(),
            "Invalid paths must not be silently changed"
        );
    }
}

#[test]
fn explicit_review_bind_is_loopback_only() {
    for invalid in ["0.0.0.0:0", "[::]:0", "192.0.2.1:7878", "example.com:7878"] {
        assert!(
            super::bind_review_server(Some(invalid)).is_err(),
            "{invalid}"
        );
    }
    for valid in ["127.0.0.1:0", "localhost:0"] {
        let (server, address) = super::bind_review_server(Some(valid)).expect("loopback bind");
        let address: std::net::SocketAddr = address.parse().expect("socket address");
        assert!(address.ip().is_loopback());
        assert_ne!(address.port(), 0);
        drop(server);
    }
    let ipv6: std::net::SocketAddr = "[::1]:0".parse().expect("IPv6");
    if let Ok(probe) = std::net::TcpListener::bind(ipv6) {
        drop(probe);
        assert!(super::bind_review_server(Some("[::1]:0")).is_ok());
    }
}

use super::matcher_service::{mark_colnect_candidate_processed, sync_processed_colnect_candidates};
use rusqlite::Connection;

#[test]
fn stampworld_pull_arguments_preserve_multiword_identity_and_snapshot_the_url() {
    use clap::Parser;
    for (country, slug) in [
        ("South Korea", "South-Korea"),
        (
            "North Korean Occ. South Korea",
            "North-Korean-Occ.-South-Korea",
        ),
        ("British Canada", "British-Canada"),
    ] {
        let url = format!("https://www.stampworld.com/en/stamps/{slug}/");
        let req = super::BootstrapStampWorldRunRequest {
            country: country.into(),
            start_year: 1970,
            end_year: 1980,
            preset: None,
            extra_flags: None,
        };
        let args = super::build_stampworld_args(&req, &url);
        let cli = crate::cli::Cli::try_parse_from(
            std::iter::once("stamp_album_gen2".to_string()).chain(args),
        )
        .expect("valid pull arguments");
        assert_eq!(cli.site_name.as_deref(), Some(country));
        assert_eq!(cli.album_name.as_deref(), Some(country));
        assert_eq!(cli.stampworld_country_url.as_deref(), Some(url.as_str()));
        assert_eq!(
            crate::stampworld::country_url::listing_url_from_country_url(
                cli.stampworld_country_url.as_deref().expect("snapshot URL"),
                cli.start_year,
                cli.end_year,
            )
            .expect("listing"),
            format!("{url}Postage%20stamps/1970-1980?page="),
        );
    }
}

#[test]
fn site_accounts_preserve_saved_passwords_and_unrelated_config() {
    let dir = tempfile::tempdir().expect("temp config directory");
    let path = dir.path().join("config.toml");
    std::fs::write(
        &path,
        "[stampworld]\nusername = 'sw-test'\npassword = 'sw-test-secret'\n\
         [colnect]\nusername = 'col-test'\npassword = 'col-test-secret'\n\
         [runtime]\nbootstrap_albums_root_path = 'Albums'\n",
    )
    .expect("write test config");
    super::save_site_credentials_to_path(&path, Some(" updated "), Some(""), None, None)
        .expect("save without replacing passwords");
    let content = std::fs::read_to_string(&path).expect("read config");
    let table: toml::Table = toml::from_str(&content).expect("parse saved config");
    assert_eq!(table["stampworld"]["username"].as_str(), Some("updated"));
    assert_eq!(
        table["stampworld"]["password"].as_str(),
        Some("sw-test-secret")
    );
    assert_eq!(
        table["colnect"]["password"].as_str(),
        Some("col-test-secret")
    );
    assert_eq!(
        table["runtime"]["bootstrap_albums_root_path"].as_str(),
        Some("Albums")
    );
    super::save_site_credentials_to_path(&path, None, Some("new-secret"), None, Some(""))
        .expect("replace StampWorld password only");
    let cfg: crate::config::Config =
        toml::from_str(&std::fs::read_to_string(&path).expect("read updated config"))
            .expect("parse config");
    assert_eq!(
        cfg.stampworld
            .as_ref()
            .expect("stampworld section")
            .password
            .as_deref(),
        Some("new-secret")
    );
    let status = super::account_auth_status_from_config(&cfg);
    assert!(status.stampworld.configured);
    assert!(status.colnect.configured);
    assert_eq!(
        status.stampworld.username,
        cfg.effective_stampworld_username()
            .expect("effective username")
    );
    let json = serde_json::to_string(&status).expect("serialize account status");
    assert!(!json.contains("new-secret"));
    assert!(!json.contains("col-test-secret"));
}

#[test]
fn site_accounts_reject_invalid_config_without_overwriting_it() {
    let dir = tempfile::tempdir().expect("temp config directory");
    let path = dir.path().join("config.toml");
    for content in ["[stampworld", "stampworld = 'not a table'"] {
        std::fs::write(&path, content).expect("write invalid config");
        assert!(
            super::save_site_credentials_to_path(&path, Some("test"), None, None, None).is_err()
        );
        assert_eq!(
            std::fs::read_to_string(&path).expect("read config"),
            content
        );
    }
}

#[test]
fn sync_processed_colnect_candidates_marks_existing_stamp_links() {
    let conn = Connection::open_in_memory().expect("in-memory db");
    conn.execute("CREATE TABLE stamps (colnect_id TEXT)", [])
        .expect("create stamps");
    conn.execute(
        "CREATE TABLE colnect_stamps (colnect_id TEXT, is_processed INTEGER DEFAULT 0)",
        [],
    )
    .expect("create colnect_stamps");

    conn.execute("INSERT INTO stamps (colnect_id) VALUES ('CID-1')", [])
        .expect("insert stamp");
    conn.execute(
        "INSERT INTO colnect_stamps (colnect_id, is_processed) VALUES ('CID-1', 0), ('CID-2', 1)",
        [],
    )
    .expect("insert candidates");

    sync_processed_colnect_candidates(&conn).expect("sync processed flags");

    let cid1: i64 = conn
        .query_row(
            "SELECT is_processed FROM colnect_stamps WHERE colnect_id = 'CID-1'",
            [],
            |row| row.get(0),
        )
        .expect("cid1 processed state");
    let cid2: i64 = conn
        .query_row(
            "SELECT is_processed FROM colnect_stamps WHERE colnect_id = 'CID-2'",
            [],
            |row| row.get(0),
        )
        .expect("cid2 processed state");

    assert_eq!(cid1, 1);
    assert_eq!(cid2, 0);
}

#[test]
fn mark_colnect_candidate_processed_sets_flag_for_matching_candidate() {
    let conn = Connection::open_in_memory().expect("in-memory db");
    conn.execute(
        "CREATE TABLE colnect_stamps (colnect_id TEXT, is_processed INTEGER DEFAULT 0)",
        [],
    )
    .expect("create colnect_stamps");
    conn.execute(
        "INSERT INTO colnect_stamps (colnect_id, is_processed) VALUES ('CID-9', 0)",
        [],
    )
    .expect("insert candidate");

    let updated = mark_colnect_candidate_processed(&conn, "CID-9").expect("mark processed");
    let processed: i64 = conn
        .query_row(
            "SELECT is_processed FROM colnect_stamps WHERE colnect_id = 'CID-9'",
            [],
            |row| row.get(0),
        )
        .expect("processed state");

    assert_eq!(updated, 1);
    assert_eq!(processed, 1);
}

#[test]
fn test_is_allowed_image_file_security() {
    use super::is_allowed_image_file;
    use std::path::Path;

    // Valid image extensions should pass
    assert!(is_allowed_image_file(Path::new("stamp.png")));
    assert!(is_allowed_image_file(Path::new("images/photo.jpg")));
    assert!(is_allowed_image_file(Path::new(
        "Albums/Switzerland/images/s1.JPEG"
    )));
    assert!(is_allowed_image_file(Path::new("flag.webp")));
    assert!(is_allowed_image_file(Path::new("coa.svg")));
    assert!(is_allowed_image_file(Path::new("icon.ico")));
    assert!(is_allowed_image_file(Path::new("bitmap.bmp")));
    assert!(is_allowed_image_file(Path::new("animation.gif")));

    // Sensitive, executable, or non-image files must be rejected
    assert!(!is_allowed_image_file(Path::new("config.toml")));
    assert!(!is_allowed_image_file(Path::new(
        "Albums/Switzerland/config.toml"
    )));
    assert!(!is_allowed_image_file(Path::new("stamps.db")));
    assert!(!is_allowed_image_file(Path::new(
        "Albums/Switzerland/Switzerland.db"
    )));
    assert!(!is_allowed_image_file(Path::new("/etc/passwd")));
    assert!(!is_allowed_image_file(Path::new("C:/Windows/win.ini")));
    assert!(!is_allowed_image_file(Path::new("secret.env")));
    assert!(!is_allowed_image_file(Path::new(".env")));
    assert!(!is_allowed_image_file(Path::new("id_rsa")));
    assert!(!is_allowed_image_file(Path::new("script.sh")));
    assert!(!is_allowed_image_file(Path::new("app.exe")));

    // Hidden files/directories must be rejected even with image extensions
    assert!(!is_allowed_image_file(Path::new(".git/HEAD.png")));
    assert!(!is_allowed_image_file(Path::new(".ssh/id_rsa.jpg")));
    assert!(!is_allowed_image_file(Path::new(".secret/stamp.png")));
}

#[test]
fn test_create_bootstrap_country_or_theme_security_validation() {
    use super::{BootstrapCreateCountryRequest, create_bootstrap_country_or_theme};

    // Path traversal attempts must be rejected
    let r1 = create_bootstrap_country_or_theme(&BootstrapCreateCountryRequest {
        name: "../bad".to_string(),
    });
    assert!(r1.is_err(), "Must reject ../ traversal");

    let r2 = create_bootstrap_country_or_theme(&BootstrapCreateCountryRequest {
        name: "sub/folder".to_string(),
    });
    assert!(r2.is_err(), "Must reject / separator");

    let r3 = create_bootstrap_country_or_theme(&BootstrapCreateCountryRequest {
        name: "sub\\folder".to_string(),
    });
    assert!(r3.is_err(), "Must reject \\ separator");

    // Invalid Windows filename characters must be rejected
    for bad_char in [':', '*', '?', '"', '<', '>', '|'] {
        let r = create_bootstrap_country_or_theme(&BootstrapCreateCountryRequest {
            name: format!("bad{}name", bad_char),
        });
        assert!(r.is_err(), "Must reject character: {}", bad_char);
    }

    // Windows reserved device names must be rejected
    for reserved in ["CON", "PRN", "AUX", "NUL", "COM1", "LPT1"] {
        let r = create_bootstrap_country_or_theme(&BootstrapCreateCountryRequest {
            name: reserved.to_string(),
        });
        assert!(r.is_err(), "Must reject reserved device name: {}", reserved);
    }
}

#[test]
fn test_resolve_album_image_path_prevents_traversal() {
    let p = crate::file_utils::resolve_album_image_path("Malta", "../../secret.png");
    // Must sanitize traversal components and resolve strictly inside images
    assert!(
        !p.to_string_lossy().contains(".."),
        "Path must not contain '..'"
    );
    assert!(p.ends_with("secret.png"), "Must preserve image filename");
    assert!(
        p.to_string_lossy().contains("images"),
        "Must be placed inside images directory"
    );
}

#[test]
fn test_create_bootstrap_country_seeds_starter_placeholder() {
    use super::{
        BootstrapCreateCountryRequest, create_bootstrap_country_or_theme,
        set_bootstrap_albums_root_override,
    };
    let temp_dir = tempfile::tempdir().expect("tempdir");
    let albums_dir = temp_dir.path().join("Albums");
    std::fs::create_dir_all(&albums_dir).expect("create Albums dir");
    struct CleanupOverride;
    impl Drop for CleanupOverride {
        fn drop(&mut self) {
            let _ = set_bootstrap_albums_root_override("");
        }
    }
    let _cleanup = CleanupOverride;
    set_bootstrap_albums_root_override(&albums_dir.to_string_lossy())
        .expect("set bootstrap override");

    let res = create_bootstrap_country_or_theme(&BootstrapCreateCountryRequest {
        name: "Test Country".to_string(),
    })
    .expect("bootstrap new country");

    assert!(res.ok);
    assert_eq!(res.country.as_deref(), Some("Test Country"));

    let country_dir = albums_dir.join("Test-Country");
    let placeholder_img = country_dir.join("images").join("placeholder.jpg");
    assert!(
        placeholder_img.exists(),
        "Starter placeholder image must exist"
    );
    assert!(
        placeholder_img.metadata().unwrap().len() > 0,
        "Starter placeholder image must not be empty"
    );

    let db_path = country_dir.join("Test-Country.db");
    assert!(db_path.exists(), "Country database must exist");

    let conn = rusqlite::Connection::open(&db_path).expect("open db");
    let stamp_count: i64 = conn
        .query_row("SELECT COUNT(*) FROM stamps", [], |r| r.get(0))
        .expect("count stamps");
    assert_eq!(
        stamp_count, 1,
        "Must seed exactly 1 starter placeholder stamp"
    );

    let (sg, series, desc, img_path): (String, String, String, String) = conn
        .query_row(
            "SELECT sg_number, series, description, image_path FROM stamps LIMIT 1",
            [],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
        )
        .expect("read starter stamp");
    assert_eq!(sg, "1");
    assert_eq!(series, "Starter Placeholder");
    assert!(desc.contains("Starter placeholder"));
    assert_eq!(img_path, "images/placeholder.jpg");

    // Running again must be idempotent and not create duplicate records
    let res2 = create_bootstrap_country_or_theme(&BootstrapCreateCountryRequest {
        name: "Test Country".to_string(),
    })
    .expect("bootstrap existing country");
    assert!(res2.ok);

    let stamp_count_after: i64 = conn
        .query_row("SELECT COUNT(*) FROM stamps", [], |r| r.get(0))
        .expect("count stamps after");
    assert_eq!(stamp_count_after, 1, "Must remain exactly 1 stamp");
}

#[test]
fn save_runtime_string_setting_keeps_empty_string_instead_of_deleting_key() {
    let dir = tempfile::tempdir().expect("temp config directory");
    let path = dir.path().join("config.toml");
    std::fs::write(
        &path,
        "[runtime]\nbootstrap_albums_root_path = 'Albums'\npdf_renderer = 'native_pdf'\n",
    )
    .expect("write test config");

    super::save_runtime_string_setting_to_path(&path, "bootstrap_albums_root_path", None)
        .expect("clear bootstrap_albums_root_path");

    let updated = std::fs::read_to_string(&path).expect("read updated config");
    let table: toml::Table = toml::from_str(&updated).expect("parse updated config");
    assert_eq!(
        table["runtime"]["bootstrap_albums_root_path"].as_str(),
        Some(""),
        "clearing a runtime string setting must write an empty string instead of deleting the key"
    );
    let missing = crate::config::check_config_staleness(&updated);
    assert!(
        !missing.contains(&"bootstrap_albums_root_path".to_string()),
        "check_config_staleness should not re-flag bootstrap_albums_root_path after clearing"
    );
}

#[test]
fn normalize_windows_explorer_path_strips_verbatim_prefixes_and_normalizes_slashes() {
    assert_eq!(
        super::normalize_windows_explorer_path(
            r"\\?\C:\Users\Administrator\Documents\StampAlbumGen2\Albums\Canada"
        ),
        r"C:\Users\Administrator\Documents\StampAlbumGen2\Albums\Canada"
    );
    assert_eq!(
        super::normalize_windows_explorer_path(r"\\?\UNC\server\share\Albums\Canada"),
        r"\\server\share\Albums\Canada"
    );
    assert_eq!(
        super::normalize_windows_explorer_path("C:/Users/Administrator/Documents/Albums/Canada"),
        r"C:\Users\Administrator\Documents\Albums\Canada"
    );
    assert_eq!(
        super::normalize_windows_explorer_path(r"  C:\Albums\Netherlands  "),
        r"C:\Albums\Netherlands"
    );
}

#[test]
fn concurrent_config_writers_preserve_all_updates_without_lost_writes() {
    let dir = tempfile::tempdir().expect("tempdir");
    let config_path = dir.path().join("config.toml");
    std::fs::write(&config_path, "[runtime]\n[stampworld]\n").expect("seed config");

    let p1 = config_path.clone();
    let p2 = config_path.clone();
    let p3 = config_path.clone();

    let t1 = std::thread::spawn(move || {
        for i in 0..25 {
            super::save_runtime_string_setting_to_path(
                &p1,
                "bootstrap_albums_root_path",
                Some(&format!("C:/Albums/Root_{i}")),
            )
            .expect("save albums root");
        }
    });
    let t2 = std::thread::spawn(move || {
        for i in 0..25 {
            super::save_runtime_string_setting_to_path(
                &p2,
                "albumeasy_cli_path",
                Some(&format!("C:/Tools/AlbumEasy_{i}.exe")),
            )
            .expect("save albumeasy path");
        }
    });
    let t3 = std::thread::spawn(move || {
        for i in 0..25 {
            super::save_site_credentials_to_path(
                &p3,
                Some(&format!("collector_{i}")),
                None,
                None,
                None,
            )
            .expect("save site credentials");
        }
    });

    t1.join().expect("thread 1 join");
    t2.join().expect("thread 2 join");
    t3.join().expect("thread 3 join");

    let final_raw = std::fs::read_to_string(&config_path).expect("read final config");
    let parsed: toml::Table = toml::from_str(&final_raw).expect("final config must be valid TOML");
    assert_eq!(
        parsed["runtime"]["bootstrap_albums_root_path"].as_str(),
        Some("C:/Albums/Root_24")
    );
    assert_eq!(
        parsed["runtime"]["albumeasy_cli_path"].as_str(),
        Some("C:/Tools/AlbumEasy_24.exe")
    );
    assert_eq!(
        parsed["stampworld"]["username"].as_str(),
        Some("collector_24")
    );
}
