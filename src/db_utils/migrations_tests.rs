use super::{ensure_schema_migrations_table, run_pending_schema_migrations};
use rusqlite::Connection;

fn column_names(conn: &Connection, table_name: &str) -> Vec<String> {
    let pragma = format!("PRAGMA table_info({})", table_name);
    let mut stmt = conn.prepare(&pragma).expect("prepare pragma");
    stmt.query_map([], |row| row.get::<_, String>(1))
        .expect("query table info")
        .collect::<std::result::Result<Vec<_>, _>>()
        .expect("collect columns")
}

#[test]
fn run_pending_schema_migrations_adds_missing_columns_and_records_versions() {
    let conn = Connection::open_in_memory().expect("in-memory db");
    conn.execute(
        "CREATE TABLE stamps (
            id INTEGER PRIMARY KEY,
            country TEXT,
            series TEXT,
            year INTEGER,
            sg_number TEXT,
            image_path TEXT,
            stampworld_image_url TEXT
        )",
        [],
    )
    .expect("create legacy stamps");
    conn.execute(
        "CREATE TABLE colnect_stamps (
            id INTEGER PRIMARY KEY,
            sg_number TEXT,
            colnect_id TEXT UNIQUE
        )",
        [],
    )
    .expect("create legacy colnect_stamps");
    conn.execute("CREATE TABLE us1847_series (id INTEGER PRIMARY KEY)", [])
        .expect("create legacy us1847_series");
    conn.execute("CREATE TABLE us1847_stamps (id INTEGER PRIMARY KEY)", [])
        .expect("create legacy us1847_stamps");

    ensure_schema_migrations_table(&conn).expect("create schema migrations table");
    run_pending_schema_migrations(&conn).expect("run migrations");

    let versions: i64 = conn
        .query_row("SELECT COUNT(*) FROM schema_migrations", [], |row| {
            row.get(0)
        })
        .expect("count migrations");
    assert_eq!(versions, 4);

    let stamps_columns = column_names(&conn, "stamps");
    assert!(stamps_columns.iter().any(|name| name == "uniq_key"));
    assert!(stamps_columns.iter().any(|name| name == "issue_location"));
    assert!(stamps_columns.iter().any(|name| name == "quantity_printed"));

    let colnect_columns = column_names(&conn, "colnect_stamps");
    assert!(colnect_columns.iter().any(|name| name == "series"));
    assert!(colnect_columns.iter().any(|name| name == "is_processed"));

    let us1847_series_columns = column_names(&conn, "us1847_series");
    assert!(
        us1847_series_columns
            .iter()
            .any(|name| name == "design_size_portrait")
    );

    let us1847_stamp_columns = column_names(&conn, "us1847_stamps");
    assert!(us1847_stamp_columns.iter().any(|name| name == "color"));
}

#[test]
fn run_pending_schema_migrations_rebuilds_unexpected_stamps_schema() {
    let conn = Connection::open_in_memory().expect("in-memory db");
    conn.execute(
        "CREATE TABLE stamps (
            id INTEGER PRIMARY KEY,
            country TEXT,
            series TEXT,
            year INTEGER,
            sg_number TEXT,
            odd_legacy_column TEXT
        )",
        [],
    )
    .expect("create divergent stamps");
    conn.execute(
        "CREATE TABLE colnect_stamps (
            id INTEGER PRIMARY KEY,
            sg_number TEXT,
            colnect_id TEXT UNIQUE
        )",
        [],
    )
    .expect("create legacy colnect_stamps");
    conn.execute("CREATE TABLE us1847_series (id INTEGER PRIMARY KEY)", [])
        .expect("create legacy us1847_series");
    conn.execute("CREATE TABLE us1847_stamps (id INTEGER PRIMARY KEY)", [])
        .expect("create legacy us1847_stamps");

    ensure_schema_migrations_table(&conn).expect("create schema migrations table");
    run_pending_schema_migrations(&conn).expect("run migrations");

    let stamps_columns = column_names(&conn, "stamps");
    assert!(
        !stamps_columns
            .iter()
            .any(|name| name == "odd_legacy_column")
    );
    assert!(stamps_columns.iter().any(|name| name == "quantity_printed"));
    assert!(stamps_columns.iter().any(|name| name == "uniq_key"));
}

#[test]
fn run_pending_schema_migrations_repairs_preapplied_but_drifted_schema() {
    let conn = Connection::open_in_memory().expect("in-memory db");
    conn.execute(
        "CREATE TABLE stamps (
            id INTEGER PRIMARY KEY,
            country TEXT,
            series TEXT,
            year INTEGER,
            sg_number TEXT,
            image_path TEXT
        )",
        [],
    )
    .expect("create legacy stamps");
    conn.execute(
        "CREATE TABLE colnect_stamps (
            id INTEGER PRIMARY KEY,
            sg_number TEXT,
            colnect_id TEXT UNIQUE
        )",
        [],
    )
    .expect("create legacy colnect_stamps");
    conn.execute("CREATE TABLE us1847_series (id INTEGER PRIMARY KEY)", [])
        .expect("create legacy us1847_series");
    conn.execute("CREATE TABLE us1847_stamps (id INTEGER PRIMARY KEY)", [])
        .expect("create legacy us1847_stamps");

    ensure_schema_migrations_table(&conn).expect("create schema migrations table");
    conn.execute(
        "INSERT INTO schema_migrations(version, name) VALUES
            (1, 'stamps_schema_alignment'),
            (2, 'stamps_uniq_key_and_indexes'),
            (3, 'colnect_schema_alignment'),
            (4, 'us1847_compat_columns')",
        [],
    )
    .expect("seed schema versions");

    run_pending_schema_migrations(&conn).expect("run migrations with pre-applied versions");

    let stamps_columns = column_names(&conn, "stamps");
    assert!(stamps_columns.iter().any(|name| name == "catalog_code"));
    assert!(stamps_columns.iter().any(|name| name == "uniq_key"));

    let colnect_columns = column_names(&conn, "colnect_stamps");
    assert!(colnect_columns.iter().any(|name| name == "series"));

    let us1847_stamp_columns = column_names(&conn, "us1847_stamps");
    assert!(us1847_stamp_columns.iter().any(|name| name == "color"));
}

#[test]
fn optional_db_upgrade_creates_verified_backup_and_preserves_all_stamps() {
    let dir = tempfile::tempdir().expect("tempdir");
    let db_file = dir.path().join("Canada.db");
    let db_str = db_file.to_string_lossy().to_string();

    let mut conn = Connection::open(&db_file).expect("open db");
    conn.execute_batch(
        "CREATE TABLE stamps (
            id INTEGER PRIMARY KEY,
            country TEXT,
            series TEXT,
            year INTEGER,
            sg_number TEXT
        );
        INSERT INTO stamps (country, series, year, sg_number) VALUES ('Canada', 'Centennial', 1967, '454');
        INSERT INTO stamps (country, series, year, sg_number) VALUES ('Canada', 'Centennial', 1967, '455');",
    )
    .expect("seed db");

    let before = super::inspect_db_upgrade_status(&conn, &db_str);
    assert!(before.needs_upgrade);
    assert_eq!(before.stamp_count, 2);
    assert_eq!(before.upgrades.len(), 2);
    assert!(before.upgrades.iter().all(|u| u.optional));
    // Inspection must remain strictly read-only
    assert!(!super::table_has_column(
        &conn,
        "stamps",
        "native_style_json"
    ));

    let outcome = super::apply_optional_db_upgrades_with_backup_and_restore(&mut conn, &db_str);
    assert!(outcome.ok, "upgrade should succeed: {}", outcome.message);
    assert!(!outcome.restored_from_backup);
    assert_eq!(outcome.stamp_count_before, 2);
    assert_eq!(outcome.stamp_count_after, 2);
    let bak_path = outcome.backup_path.expect("backup path created");
    assert!(std::path::Path::new(&bak_path).exists());
    assert!(super::table_has_column(
        &conn,
        "stamps",
        "native_style_json"
    ));
    assert!(crate::db_utils::text_blocks::album_text_blocks_table_exists(&conn));

    // Backup file should preserve original pre-upgrade rows intact
    let bak_conn = Connection::open(&bak_path).expect("open backup");
    let bak_count: i64 = bak_conn
        .query_row("SELECT COUNT(*) FROM stamps", [], |r| r.get(0))
        .expect("backup row count");
    assert_eq!(bak_count, 2);
    assert!(!super::table_has_column(
        &bak_conn,
        "stamps",
        "native_style_json"
    ));

    // Second inspection reports up-to-date
    let after = super::inspect_db_upgrade_status(&conn, &db_str);
    assert!(!after.needs_upgrade);
}

#[test]
fn optional_db_upgrade_auto_restores_from_backup_on_failure() {
    let dir = tempfile::tempdir().expect("tempdir");
    let db_file = dir.path().join("GreatBritain.db");
    let db_str = db_file.to_string_lossy().to_string();

    let mut conn = Connection::open(&db_file).expect("open db");
    conn.execute_batch(
        "CREATE TABLE stamps (
            id INTEGER PRIMARY KEY,
            country TEXT,
            series TEXT,
            year INTEGER,
            sg_number TEXT
        );
        INSERT INTO stamps (country, series, year, sg_number) VALUES ('Great Britain', 'Penny Black', 1840, '1');",
    )
    .expect("seed db");

    fn simulate_failure(_conn: &Connection) -> std::result::Result<(), String> {
        Err("simulated mid-upgrade disk/schema error".to_string())
    }

    let outcome =
        super::apply_optional_db_upgrades_inner(&mut conn, &db_str, Some(simulate_failure));
    assert!(!outcome.ok);
    assert!(outcome.restored_from_backup);
    assert!(outcome.backup_path.is_some());
    assert_eq!(outcome.stamp_count_before, 1);
    assert_eq!(outcome.stamp_count_after, 1);
    assert!(
        outcome
            .message
            .contains("automatically restored from backup")
    );

    // Database must be cleanly restored to its exact pre-upgrade state with zero data loss
    assert!(!super::table_has_column(
        &conn,
        "stamps",
        "native_style_json"
    ));
    assert!(!crate::db_utils::text_blocks::album_text_blocks_table_exists(&conn));
    assert!(super::check_sqlite_integrity(&conn).expect("integrity"));
    let sg: String = conn
        .query_row("SELECT sg_number FROM stamps WHERE id = 1", [], |r| {
            r.get(0)
        })
        .expect("restored row");
    assert_eq!(sg, "1");
}

#[test]
fn manual_backup_uses_db_backups_folder_and_lists_legacy_siblings() {
    let dir = tempfile::tempdir().expect("tempdir");
    let db_file = dir.path().join("Canada.db");
    let conn = Connection::open(&db_file).expect("open db");
    conn.execute_batch(
        "CREATE TABLE stamps (id INTEGER PRIMARY KEY, country TEXT);
         INSERT INTO stamps (country) VALUES ('Canada');",
    )
    .expect("seed");

    // Simulate a legacy sibling backup created by an earlier app version
    let legacy = dir.path().join("Canada.db.bak.20260101000000");
    std::fs::copy(&db_file, &legacy).expect("copy legacy");

    let manual = super::create_timestamped_db_backup_with_reason(&conn, &db_file, Some("manual"))
        .expect("manual backup");
    assert!(manual.exists());
    assert_eq!(
        manual
            .parent()
            .and_then(|p| p.file_name())
            .and_then(|s| s.to_str()),
        Some(super::DB_BACKUPS_DIR_NAME)
    );
    assert!(
        manual
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("")
            .ends_with(".manual")
    );

    let listed = super::list_db_backups(&db_file);
    assert_eq!(listed.len(), 2);
    assert!(
        listed
            .iter()
            .any(|b| !b.is_legacy_location && b.reason_label == "Manual backup")
    );
    assert!(listed.iter().any(|b| b.is_legacy_location));
}

#[test]
fn restore_live_backup_creates_pre_restore_safety_backup_and_blocks_traversal() {
    let dir = tempfile::tempdir().expect("tempdir");
    let db_file = dir.path().join("Norway.db");
    let db_str = db_file.to_string_lossy().to_string();
    let mut conn = Connection::open(&db_file).expect("open db");
    conn.execute_batch(
        "CREATE TABLE stamps (id INTEGER PRIMARY KEY, sg_number TEXT);
         INSERT INTO stamps (sg_number) VALUES ('1');",
    )
    .expect("seed v1");

    let snapshot = super::create_timestamped_db_backup_with_reason(&conn, &db_file, Some("manual"))
        .expect("snapshot");

    // Mutate live DB after snapshot
    conn.execute("INSERT INTO stamps (sg_number) VALUES ('2')", [])
        .expect("insert v2");

    // Path traversal / foreign file must be rejected
    let rogue = dir.path().join("other.db");
    std::fs::write(&rogue, b"not a backup").expect("rogue");
    let rogue_res =
        super::restore_db_from_verified_backup_live(&mut conn, &db_str, &rogue.to_string_lossy());
    assert!(rogue_res.is_err());

    // Restore verified snapshot
    let outcome = super::restore_db_from_verified_backup_live(
        &mut conn,
        &db_str,
        &snapshot.to_string_lossy(),
    )
    .expect("restore ok");
    assert!(outcome.ok);
    assert_eq!(outcome.stamp_count_after, 1);
    let safety = outcome.safety_backup_path.expect("safety backup path");
    assert!(std::path::Path::new(&safety).exists());

    // Live connection now sees 1 stamp, while safety backup preserved 2 stamps
    let live_count: i64 = conn
        .query_row("SELECT COUNT(*) FROM stamps", [], |r| r.get(0))
        .expect("live count");
    assert_eq!(live_count, 1);
    let safety_conn = Connection::open(&safety).expect("open safety");
    let safety_count: i64 = safety_conn
        .query_row("SELECT COUNT(*) FROM stamps", [], |r| r.get(0))
        .expect("safety count");
    assert_eq!(safety_count, 2);
}

#[test]
fn bulk_pre_update_backup_backs_up_all_country_databases() {
    let dir = tempfile::tempdir().expect("tempdir");
    for country in ["Canada", "Netherlands"] {
        let cdir = dir.path().join(country);
        std::fs::create_dir_all(&cdir).expect("mkdir");
        let db_file = cdir.join(format!("{country}.db"));
        let conn = Connection::open(&db_file).expect("open");
        conn.execute_batch(
            "CREATE TABLE stamps (id INTEGER PRIMARY KEY);
             INSERT INTO stamps DEFAULT VALUES;",
        )
        .expect("seed");
    }

    let summary = super::backup_all_country_databases_for_update(dir.path(), "1.16.0");
    assert_eq!(summary.backed_up.len(), 2);
    assert!(summary.failed.is_empty());
    for bak in &summary.backed_up {
        assert!(bak.exists());
        assert_eq!(
            bak.parent()
                .and_then(|p| p.file_name())
                .and_then(|s| s.to_str()),
            Some(super::DB_BACKUPS_DIR_NAME)
        );
        assert!(
            bak.file_name()
                .and_then(|s| s.to_str())
                .unwrap_or("")
                .contains("pre-update-v1.16.0")
        );
    }
}

fn snapshot_sqlite_master(conn: &Connection) -> Vec<(String, String, String, Option<String>)> {
    let mut stmt = conn
        .prepare("SELECT type, name, tbl_name, sql FROM sqlite_master ORDER BY type, name")
        .expect("prepare sqlite_master snapshot");
    stmt.query_map([], |row| {
        Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?))
    })
    .expect("query sqlite_master")
    .collect::<Result<Vec<_>, _>>()
    .expect("collect sqlite_master")
}

#[test]
fn init_db_aborts_without_modifying_legacy_db_when_safety_backup_fails() {
    let dir = tempfile::tempdir().expect("tempdir");
    let db_path = dir.path().join("Legacy.db");
    {
        // Create an older legacy stamps table missing required migration columns.
        let conn = Connection::open(&db_path).expect("open legacy db");
        conn.execute_batch(
            "CREATE TABLE stamps (id INTEGER PRIMARY KEY, sg_number TEXT);
             INSERT INTO stamps (sg_number) VALUES ('SG-1');",
        )
        .expect("seed legacy db");
    }

    let before_schema = {
        let snap_conn = Connection::open(&db_path).expect("snapshot before");
        snapshot_sqlite_master(&snap_conn)
    };

    // Block db_backups/ creation by placing a regular file where the folder must be created.
    std::fs::write(dir.path().join(super::DB_BACKUPS_DIR_NAME), b"blocker")
        .expect("create db_backups file blocker");

    let res = crate::db_utils::init::init_db(db_path.to_str().expect("utf8 path"));
    assert!(
        res.is_err(),
        "init_db must abort when a required pre-migration backup cannot be created"
    );

    // Verify the ENTIRE sqlite_master schema is completely unchanged (no CREATE TABLE/INDEX ran).
    let verify_conn = Connection::open(&db_path).expect("reopen legacy db");
    let after_schema = snapshot_sqlite_master(&verify_conn);
    assert_eq!(
        after_schema, before_schema,
        "legacy database schema must remain completely unmodified after aborting on failed safety backup"
    );
}

#[test]
fn collect_dir_paths_records_iterator_errors_for_parent_directory() {
    let mut summary = super::BulkBackupSummary::default();
    let parent = std::path::Path::new("Albums/Switzerland");
    let items: Vec<std::io::Result<std::path::PathBuf>> = vec![
        Ok(parent.join("Switzerland.db")),
        Err(std::io::Error::new(
            std::io::ErrorKind::PermissionDenied,
            "simulated directory iteration failure",
        )),
    ];

    let ok_paths =
        super::collect_dir_paths_recording_errors(items, parent, "country directory", &mut summary);
    assert_eq!(ok_paths, vec![parent.join("Switzerland.db")]);
    assert_eq!(summary.failed.len(), 1);
    assert_eq!(summary.failed[0].0, parent);
    assert!(
        summary.failed[0]
            .1
            .contains("simulated directory iteration failure")
    );
}
