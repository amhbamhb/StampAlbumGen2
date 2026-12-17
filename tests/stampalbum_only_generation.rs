use lazy_static::lazy_static;
use tokio::sync::Mutex;

lazy_static! {
    static ref TEST_CWD_MUTEX: Mutex<()> = Mutex::new(());
}

fn insert_minimal_stamp(conn: &rusqlite::Connection, year: i32, sg_number: &str) {
    let uniq_key = format!("stampalbum_only|S|{}", sg_number);
    conn.execute(
        "INSERT INTO stamps (
            country, series, year, month, month_num, day, sg_number, catalog_code,
            type, denomination, color, description, stamps_issued, mint_condition,
            unused, used, letter_fdc, currency, image_path, remote_image_url,
            original_image_url, watermark, design, engraving, perforation, context,
            uniq_key
        ) VALUES (
            ?1, ?2, ?3, '', 0, '', ?4, 'sg', '', '10c', 'blue', 'Test Stamp', '', '', '', '', '', '', '', '', '', '', '', '', '', '', ?5
        )",
        rusqlite::params!["NewTheme", "Starter Series", year, sg_number, uniq_key],
    )
    .expect("insert minimal stamp");
}

#[tokio::test]
async fn stampalbum_only_generation_writes_stampalbum_and_pdf_without_txt() {
    let _lock = TEST_CWD_MUTEX.lock().await;
    let tmp = tempfile::tempdir().expect("tempdir");
    let cwd = tmp.path();
    let orig_dir = std::env::current_dir().expect("orig cwd");

    let db_path = cwd.join("NewTheme.db");
    let conn = stamp_album_gen2::db_utils::init_db(&db_path.to_string_lossy()).expect("init db");
    insert_minimal_stamp(&conn, 1984, "1");

    std::env::set_current_dir(cwd).expect("set cwd");
    let artifacts =
        stamp_album_gen2::album_globals::generate_album_output_conn_with_pdf_override_and_format(
            &conn,
            "NewTheme",
            None::<fn(usize)>,
            None,
            None,
            Some(true),
            true,
        )
        .await;
    std::env::set_current_dir(orig_dir).expect("restore cwd");

    let full_sa_path = cwd.join(&artifacts.output_txt_path);
    assert_eq!(
        artifacts
            .output_txt_path
            .file_name()
            .and_then(|s| s.to_str()),
        Some("NewTheme-1984-1984.stampalbum")
    );
    assert!(full_sa_path.exists());
    let sa_contents = std::fs::read_to_string(&full_sa_path).expect("read .stampalbum");
    assert!(sa_contents.starts_with("STAMPALBUM 1\n# Format: .stampalbum (Native PDF)\n"));
    assert!(
        !sa_contents.contains(".stampalbum.tmp"),
        "direct .stampalbum header should not reference a staging .tmp file:\n{sa_contents}"
    );

    // Must not create a .txt file in .stampalbum-only mode.
    let txt_sibling = full_sa_path.with_extension("txt");
    assert!(
        !txt_sibling.exists(),
        "stampalbum-only generation must not write a .txt file"
    );

    // Native PDF should be rendered directly from the .stampalbum file.
    assert_eq!(artifacts.pdf_failure_reason, None);
    let pdf_path = cwd.join(
        artifacts
            .generated_pdf_path
            .expect("expected generated PDF path"),
    );
    assert!(pdf_path.exists());
    let pdf_bytes = std::fs::read(&pdf_path).expect("read pdf");
    assert!(pdf_bytes.starts_with(b"%PDF-"));

    // Exporting a legacy .txt copy from the .stampalbum succeeds without modifying .stampalbum.
    let export_report = stamp_album_gen2::native_pdf::albumeasy::export_stampalbum_to_txt(
        &full_sa_path,
        &txt_sibling,
    )
    .expect("export legacy txt");
    assert!(txt_sibling.exists());
    assert!(stamp_album_gen2::native_pdf::albumeasy::is_exported_legacy_txt_file(&txt_sibling));
    assert!(export_report.omitted_native_commands >= 1);
    assert_eq!(
        std::fs::read_to_string(&full_sa_path).expect("re-read .stampalbum"),
        sa_contents
    );
}
