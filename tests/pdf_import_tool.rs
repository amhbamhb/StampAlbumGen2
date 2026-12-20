use stamp_album_gen2::review_ui::db_query::process_pdf_records;
use stamp_album_gen2::review_ui::pdf_parser::{import_stampworld_file, types::PdfStampRecord};
use std::path::{Path, PathBuf};

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("download-pdf")
        .join(name)
}

fn sample_record(number: &str) -> PdfStampRecord {
    PdfStampRecord {
        catalog_number: number.to_string(),
        stamp_type: "MC".to_string(),
        description: "Sir James Clark Ross".to_string(),
        color: "multicoloured".to_string(),
        denomination: "3P".to_string(),
        year: "1972".to_string(),
        series: "1972 British Polar Explorers".to_string(),
        designer: "Marjorie Saynor".to_string(),
        engraver: "Harrison & Sons Ltd".to_string(),
        perforation: "14¼ x 14¾".to_string(),
        watermark: "None".to_string(),
        currency: "USD".to_string(),
        stamps_issued: "53,630,000".to_string(),
        mint_price: "0.28".to_string(),
        used_price: "0.28".to_string(),
        ..Default::default()
    }
}

#[test]
fn test_manual_import_single_record() {
    let conn = stamp_album_gen2::db_utils::init_db(":memory:").expect("initialize schema");
    let summary = process_pdf_records(&conn, vec![sample_record("571")], "Great Britain")
        .expect("import record");
    assert_eq!((summary.imported, summary.skipped), (1, 0));
    let metadata: (String, String, String) = conn
        .query_row(
            "SELECT design, engraving, perforation FROM stamps WHERE sg_number='571'",
            [],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .expect("persisted metadata");
    assert_eq!(
        metadata,
        (
            "Marjorie Saynor".into(),
            "Harrison & Sons Ltd".into(),
            "14¼ x 14¾".into()
        )
    );
}

#[test]
fn imports_real_pdfs_into_disk_database_and_skips_reimports() {
    let temp = tempfile::tempdir().expect("isolated output");
    let db = temp.path().join("album.db");
    let conn =
        stamp_album_gen2::db_utils::init_db(&db.to_string_lossy()).expect("initialize schema");
    for (country, name, count) in [
        (
            "Great Britain",
            "Great Britain - Postage stamps (1970 - 1979).pdf",
            22,
        ),
        (
            "United States",
            "United States - Postage stamps (1970 - 1979).pdf",
            27,
        ),
    ] {
        let path = fixture(name);
        let first =
            import_stampworld_file(&conn, &path, country, "1840", "9999").expect("first import");
        assert_eq!(
            (first.total_found, first.imported, first.skipped),
            (count, count, 0)
        );
        let second =
            import_stampworld_file(&conn, &path, country, "1840", "9999").expect("repeat import");
        assert_eq!(
            (second.total_found, second.imported, second.skipped),
            (count, 0, count)
        );
        println!(
            "{country}: DB={}, schema=compatible, imported={count}, repeat_duplicates={count}, failed=0",
            db.display()
        );
    }
    drop(conn);
    let reopened = rusqlite::Connection::open(db).expect("reopen DB");
    assert_eq!(
        reopened
            .query_row("SELECT COUNT(*) FROM stamps", [], |r| r.get::<_, i64>(0))
            .expect("persisted count"),
        49
    );
}

#[test]
#[ignore = "requires the six local, untracked Denmark PDFs in download-pdf"]
fn imports_denmark_pages_and_skips_all_266_on_second_pass() {
    let temp = tempfile::tempdir().expect("isolated output");
    let db = temp.path().join("Denmark.db");
    let conn =
        stamp_album_gen2::db_utils::init_db(&db.to_string_lossy()).expect("initialize schema");
    for pass in 0..2 {
        let mut imported = 0;
        let mut skipped = 0;
        for page in 1..=6 {
            let path = fixture(&format!(
                "Denmark - Postage stamps (1980 - 1989) - Page {page}.pdf"
            ));
            if pass == 1 {
                let records =
                    stamp_album_gen2::review_ui::pdf_parser::extraction::parse_stampworld_pdf(
                        &path, "DK", "1980", "1989",
                    )
                    .expect("repeat parse");
                for record in records {
                    let stored: String = conn
                        .query_row(
                            "SELECT series FROM stamps WHERE country='Denmark' AND sg_number=?1",
                            [&record.catalog_number],
                            |r| r.get(0),
                        )
                        .expect("stored stamp");
                    assert_eq!(
                        stored, record.series,
                        "repeat parse stamp {}",
                        record.catalog_number
                    );
                }
            }
            let summary = import_stampworld_file(&conn, &path, "Denmark", "1980", "1989")
                .expect("Denmark page import");
            imported += summary.imported;
            skipped += summary.skipped;
        }
        assert_eq!(
            (imported, skipped),
            if pass == 0 { (266, 0) } else { (0, 266) }
        );
        println!(
            "Denmark: pass={pass}, DB={}, schema=compatible, imported={imported}, skipped_duplicates={skipped}, failed=0",
            db.display()
        );
    }
}

#[test]
fn duplicates_are_country_scoped_and_do_not_overwrite_existing_metadata() {
    let conn = stamp_album_gen2::db_utils::init_db(":memory:").expect("initialize schema");
    process_pdf_records(&conn, vec![sample_record("571")], "Great Britain").expect("first country");
    process_pdf_records(&conn, vec![sample_record("571")], "Other Country")
        .expect("second country");
    let mut changed = sample_record("571");
    changed.description = "Do not overwrite".to_string();
    let summary = process_pdf_records(&conn, vec![changed], "Great Britain").expect("duplicate");
    assert_eq!((summary.imported, summary.skipped), (0, 1));
    assert_eq!(
        conn.query_row(
            "SELECT COUNT(*) FROM stamps WHERE description='Sir James Clark Ross'",
            [],
            |r| r.get::<_, i64>(0)
        )
        .expect("original rows"),
        2
    );
}

#[test]
fn insert_errors_roll_back_the_entire_file_and_are_not_counted_as_duplicates() {
    let conn = stamp_album_gen2::db_utils::init_db(":memory:").expect("initialize schema");
    conn.execute_batch(
        "CREATE TRIGGER reject_second BEFORE INSERT ON stamps
        WHEN NEW.sg_number = '572' BEGIN SELECT RAISE(ABORT, 'fixture insert rejected'); END;",
    )
    .expect("failure trigger");
    let error = process_pdf_records(
        &conn,
        vec![sample_record("571"), sample_record("572")],
        "Great Britain",
    )
    .expect_err("must fail, not report skipped");
    assert!(error.contains("fixture insert rejected"), "{error}");
    assert_eq!(
        conn.query_row("SELECT COUNT(*) FROM stamps", [], |r| r.get::<_, i64>(0))
            .expect("rollback count"),
        0
    );
}

#[test]
fn real_pdf_import_matches_images_copies_to_album_dir_keeps_backup_and_backfills_existing() {
    let temp = tempfile::tempdir().expect("isolated album dir");
    let sw_dir = temp.path().join("stampworld");
    std::fs::create_dir_all(&sw_dir).expect("stampworld dir");
    let pdf_src = fixture("Great Britain - Postage stamps (1970 - 1979).pdf");
    let pdf_copy = sw_dir.join("Great Britain - Postage stamps (1970 - 1979).pdf");
    std::fs::copy(&pdf_src, &pdf_copy).expect("copy fixture pdf");

    let db_path = temp.path().join("Great Britain.db");
    let conn =
        stamp_album_gen2::db_utils::init_db(&db_path.to_string_lossy()).expect("initialize schema");

    // First import: should insert records, match images, copy into images/, keep backup in stampworld/<stem>/
    let first = import_stampworld_file(&conn, &pdf_copy, "Great Britain", "1840", "9999")
        .expect("first import");
    println!(
        "GB first import: found={}, imported={}, extracted={}, matched={}, backfilled={}, exact={}, first_row={}, unmatched={}",
        first.total_found,
        first.imported,
        first.images_extracted,
        first.images_matched,
        first.images_backfilled,
        first.series_matched_exact,
        first.series_matched_first_only,
        first.series_unmatched
    );
    assert_eq!(first.imported, 22);
    assert!(first.images_extracted > 0, "expected extracted PDF images");
    assert!(first.images_matched > 0, "expected matched PDF images");
    assert_eq!(first.images_backfilled, 0);

    // Backup folder must still contain extracted images
    let backup_dir = sw_dir.join("Great Britain - Postage stamps (1970 - 1979)");
    let backup_count = std::fs::read_dir(&backup_dir)
        .expect("backup dir exists")
        .count();
    assert_eq!(backup_count, first.images_extracted);

    // Album images/ folder must contain copied images and DB rows must link to them
    let linked_rows: Vec<(String, String, Option<i64>, Option<i64>)> = {
        let mut stmt = conn
            .prepare("SELECT sg_number, image_path, image_width_px, image_height_px FROM stamps WHERE TRIM(COALESCE(image_path, '')) != '' ORDER BY id")
            .expect("prepare");
        stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))
            .expect("query")
            .collect::<Result<Vec<_>, _>>()
            .expect("collect")
    };
    assert_eq!(linked_rows.len(), first.images_matched);
    for (sg, rel_path, w, h) in &linked_rows {
        assert!(
            rel_path.starts_with("images/"),
            "expected relative images/ path for {sg}, got {rel_path}"
        );
        assert!(
            temp.path().join(rel_path).exists(),
            "copied image missing on disk for {sg}: {rel_path}"
        );
        assert!(w.unwrap_or(0) >= 20 && h.unwrap_or(0) >= 20);
    }

    // Second import with images already populated -> 0 backfilled
    let second = import_stampworld_file(&conn, &pdf_copy, "Great Britain", "1840", "9999")
        .expect("repeat import");
    assert_eq!(second.imported, 0);
    assert_eq!(second.skipped, 22);
    assert_eq!(second.images_backfilled, 0);

    // Simulate an already-imported DB where one stamp has a custom image and the rest are imageless
    let first_sg = linked_rows[0].0.clone();
    conn.execute(
        "UPDATE stamps SET image_path = '', image_width_px = NULL, image_height_px = NULL",
        [],
    )
    .expect("clear images");
    conn.execute(
        "UPDATE stamps SET image_path = 'images/custom_keep.jpg' WHERE sg_number = ?1",
        [&first_sg],
    )
    .expect("set custom image");

    let backfill = import_stampworld_file(&conn, &pdf_copy, "Great Britain", "1840", "9999")
        .expect("backfill import");
    assert_eq!(backfill.imported, 0);
    assert_eq!(backfill.skipped, 22);
    assert_eq!(
        backfill.images_backfilled,
        first.images_matched - 1,
        "should backfill all imageless matched rows without touching custom image"
    );
    let kept: String = conn
        .query_row(
            "SELECT image_path FROM stamps WHERE sg_number = ?1",
            [&first_sg],
            |r| r.get(0),
        )
        .expect("query kept custom image");
    assert_eq!(kept, "images/custom_keep.jpg");
}

#[test]
#[ignore = "inspects local user France PDFs in /home/ray/Documents/StampAlbumGen2/Albums/France"]
fn inspect_local_france_pdfs_image_matching() {
    let france_sw = Path::new("/home/ray/Documents/StampAlbumGen2/Albums/France/stampworld");
    let temp = tempfile::tempdir().expect("temp france album");
    let sw_dir = temp.path().join("stampworld");
    std::fs::create_dir_all(&sw_dir).expect("mkdir");
    let db_path = temp.path().join("France.db");
    let conn =
        stamp_album_gen2::db_utils::init_db(&db_path.to_string_lossy()).expect("init france db");

    for page in 1..=3 {
        let name = format!("France - Postage stamps _1849 - 2026_ - Page {page}.pdf");
        let src = france_sw.join(&name);
        if !src.exists() {
            println!("Skipping missing {}", src.display());
            continue;
        }
        let dst = sw_dir.join(&name);
        std::fs::copy(&src, &dst).expect("copy france pdf");
        let summary = import_stampworld_file(&conn, &dst, "France", "1840", "9999")
            .expect("import france pdf");
        println!(
            "France Page {page}: found={}, imported={}, extracted={}, linked={}, exact_series={}, first_row_series={}, unmatched_series={}",
            summary.total_found,
            summary.imported,
            summary.images_extracted,
            summary.images_matched,
            summary.series_matched_exact,
            summary.series_matched_first_only,
            summary.series_unmatched
        );
    }

    let mut stmt = conn
        .prepare("SELECT series, COUNT(*), SUM(CASE WHEN TRIM(COALESCE(image_path,'')) != '' THEN 1 ELSE 0 END) FROM stamps GROUP BY series ORDER BY MIN(id)")
        .expect("prepare");
    let rows = stmt
        .query_map([], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, i64>(1)?,
                r.get::<_, i64>(2)?,
            ))
        })
        .expect("query");
    for row in rows {
        let (series, total, with_img) = row.expect("row");
        println!("  [{with_img}/{total}] {series}");
    }
}

// #[test]
// fn filters_years_imports_html_and_reports_invalid_inputs() {
//     let conn = stamp_album_gen2::db_utils::init_db(":memory:").expect("initialize schema");
//     let path = fixture("Great Britain - Postage stamps (1970 - 1979).pdf");
//     let summary =
//         import_stampworld_file(&conn, &path, "Great Britain", "1973", "1974").expect("filter");
//     assert_eq!(
//         (summary.total_found, summary.imported, summary.skipped),
//         (22, 0, 22)
//     );
//     let temp = tempfile::tempdir().expect("isolated HTML");
//     let html = temp.path().join("stampworld.html");
//     std::fs::copy(
//         Path::new(env!("CARGO_MANIFEST_DIR")).join("Example-Stampworldwebpage.txt"),
//         &html,
//     )
//     .expect("HTML fixture");
//     let summary =
//         import_stampworld_file(&conn, &html, "Switzerland", "1840", "9999").expect("HTML import");
//     assert_eq!((summary.imported, summary.skipped), (4, 0));
//     assert!(import_stampworld_file(&conn, &path, "", "1840", "9999").is_err());
//     assert!(import_stampworld_file(&conn, &path, "GB", "1974", "1973").is_err());
//     assert!(
//         import_stampworld_file(&conn, Path::new("not-a-pdf.csv"), "GB", "1840", "9999").is_err()
//     );
//     let invalid = temp.path().join("broken.pdf");
//     std::fs::write(&invalid, b"not a PDF").expect("invalid fixture");
//     assert!(import_stampworld_file(&conn, &invalid, "GB", "1840", "9999").is_err());
// }
