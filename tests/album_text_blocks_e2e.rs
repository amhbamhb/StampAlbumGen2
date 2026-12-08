//! End-to-end tests for Phase 2 (`album_text_blocks` opt-in SQLite table,
//! `.txt` AlbumEasy fallback emission, `.txt` -> `.stampalbum` native upgrade,
//! and Native PDF rendering).

use std::fs;

use oxidize_pdf::parser::PdfDocument;
use rusqlite::Connection;
use stamp_album_gen2::db_utils::init::init_db;
use stamp_album_gen2::db_utils::migrations::{
    apply_optional_db_upgrades_with_backup_and_restore, inspect_db_upgrade_status,
};
use stamp_album_gen2::db_utils::text_blocks::{
    AlbumTextBlock, TextBlockStyleConfig, album_text_blocks_table_exists,
    emit_text_block_for_album, list_enabled_text_blocks, save_text_block,
};
use stamp_album_gen2::native_pdf::albumeasy::{convert_txt_to_stampalbum, render};

#[test]
fn new_db_includes_album_text_blocks_while_legacy_db_gates_behind_optional_upgrade_6() {
    let dir = tempfile::tempdir().expect("tempdir");

    // 1. Brand-new database gets album_text_blocks immediately
    let fresh_path = dir.path().join("FreshCountry.db");
    let fresh_conn = init_db(fresh_path.to_str().expect("utf8")).expect("init fresh db");
    assert!(album_text_blocks_table_exists(&fresh_conn));
    let fresh_status = inspect_db_upgrade_status(&fresh_conn, fresh_path.to_str().expect("utf8"));
    assert!(
        !fresh_status.needs_upgrade,
        "fresh db should not report pending optional upgrades: {:?}",
        fresh_status.upgrades
    );

    // 2. Existing legacy database (already has native_style_json #5, missing #6)
    let legacy_path = dir.path().join("LegacyCountry.db");
    {
        let conn = Connection::open(&legacy_path).expect("create legacy db");
        conn.execute_batch(
            "CREATE TABLE stamps (
                id INTEGER PRIMARY KEY,
                country TEXT,
                series TEXT,
                year INTEGER,
                sg_number TEXT,
                native_style_json TEXT DEFAULT ''
            );
            INSERT INTO stamps (country, series, year, sg_number) VALUES ('Switzerland', '1850 Rayon', 1850, '5');",
        )
        .expect("seed legacy db");
    }

    // Opening via init_db must NOT silently create album_text_blocks on existing DB
    let mut legacy_conn = init_db(legacy_path.to_str().expect("utf8")).expect("open legacy db");
    assert!(
        !album_text_blocks_table_exists(&legacy_conn),
        "init_db must never silently add album_text_blocks to an existing user DB"
    );

    let status = inspect_db_upgrade_status(&legacy_conn, legacy_path.to_str().expect("utf8"));
    assert!(status.needs_upgrade);
    assert_eq!(status.upgrades.len(), 1);
    assert_eq!(status.upgrades[0].id, "album_text_blocks_table");
    assert_eq!(status.upgrades[0].version, 6);
    assert!(status.upgrades[0].optional);

    // Applying optional upgrade creates backup and enables album_text_blocks safely
    let outcome = apply_optional_db_upgrades_with_backup_and_restore(
        &mut legacy_conn,
        legacy_path.to_str().expect("utf8"),
    );
    assert!(outcome.ok, "upgrade #6 failed: {}", outcome.message);
    assert!(outcome.backup_path.is_some());
    assert!(album_text_blocks_table_exists(&legacy_conn));
    assert_eq!(outcome.stamp_count_before, 1);
    assert_eq!(outcome.stamp_count_after, 1);

    // Second inspection is clean
    let after = inspect_db_upgrade_status(&legacy_conn, legacy_path.to_str().expect("utf8"));
    assert!(!after.needs_upgrade);
}

#[test]
fn text_blocks_emit_compatible_txt_and_upgrade_cleanly_to_native_stampalbum_pdf() {
    let dir = tempfile::tempdir().expect("tempdir");
    let db_path = dir.path().join("Switzerland.db");
    let conn = init_db(db_path.to_str().expect("utf8")).expect("init db");

    let intro_style = TextBlockStyleConfig {
        align: "JUSTIFIED".to_string(),
        columns: "2".to_string(),
        column_flow: "balanced".to_string(),
        column_rule_mm: 0.15,
        title_span: true,
        ..Default::default()
    };

    save_text_block(
        &conn,
        &AlbumTextBlock {
            id: None,
            country: "Switzerland".to_string(),
            title: "Postal History of Switzerland".to_string(),
            anchor_type: "country_intro".to_string(),
            anchor_key: String::new(),
            sort_order: 0,
            enabled: true,
            page_break_before: true,
            page_break_after: true,
            body_markdown: "# Postal History of Switzerland\n\nBefore **1849**, each Swiss canton issued its own stamps, including the *Zürich 4 & 6 Rappen* (1843) and the **Basel Dove** (1845).\n\n## Federal Unification\n- **1849**: Federal postal administration established.\n- **1850**: First federal issues (*Orts-Post*, *Poste Locale*, and *Rayon*).\n\n> Collector note: Early Rayon stamps exist with and without framed crosses.".to_string(),
            style: intro_style,
            source: "wikipedia".to_string(),
            created_at: String::new(),
            updated_at: String::new(),
        },
    )
    .expect("save intro block");

    let callout_style = TextBlockStyleConfig {
        size_pt: 9.5,
        align: "JUSTIFIED".to_string(),
        box_border_mm: 0.25,
        box_border_color: "navy".to_string(),
        box_fill: "#F4F7FB".to_string(),
        box_pad_mm: 3.5,
        ..Default::default()
    };

    save_text_block(
        &conn,
        &AlbumTextBlock {
            id: None,
            country: "Switzerland".to_string(),
            title: "1850 Rayon Notes".to_string(),
            anchor_type: "series_above".to_string(),
            anchor_key: "1850 Rayon".to_string(),
            sort_order: 1,
            enabled: true,
            page_break_before: false,
            page_break_after: false,
            body_markdown: "## 1850 Rayon Federal Issues\nPrinted by **lithography** at Durheim (Bern) on unwatermarked wove paper.".to_string(),
            style: callout_style,
            source: "manual".to_string(),
            created_at: String::new(),
            updated_at: String::new(),
        },
    )
    .expect("save series_above block");

    let blocks = list_enabled_text_blocks(&conn, Some("Switzerland")).expect("list enabled");
    assert_eq!(blocks.len(), 2);

    // Build a full AlbumEasy .txt document containing both blocks and a stamp row
    let mut txt_buf = Vec::new();
    use std::io::Write;
    writeln!(txt_buf, "ALBUM_PAGES_SIZE (215.9 279.4)").expect("write");
    writeln!(txt_buf, "ALBUM_PAGES_MARGINS (15.0 15.0 15.0 15.0)").expect("write");
    writeln!(txt_buf, "ALBUM_PAGES_BORDER (0.5 0.1 0.0 1.0)").expect("write");
    writeln!(txt_buf, "ALBUM_PAGES_SPACING (3.0 3.0)").expect("write");
    writeln!(
        txt_buf,
        "ALBUM_PAGES_FOOTER_NUMBER (HN 8 C 1 \"Page \" \" of $PAGES$\")"
    )
    .expect("write");
    emit_text_block_for_album(&mut txt_buf, &blocks[0], true).expect("emit intro");
    writeln!(txt_buf, "PAGE_START").expect("write");
    emit_text_block_for_album(&mut txt_buf, &blocks[1], false).expect("emit series_above");
    writeln!(txt_buf, "ROW_START_FS (HN 7 0.2 5.0)").expect("write");
    writeln!(
        txt_buf,
        "STAMP_ADD (28.0 32.0 \"5 Rp.\\nRayon I\" \"Blue\" \"\" \"Mi 5\")"
    )
    .expect("write");

    let txt_path = dir.path().join("Switzerland.txt");
    let stampalbum_path = dir.path().join("Switzerland.stampalbum");
    let txt_pdf = dir.path().join("Switzerland-txt.pdf");
    let native_pdf = dir.path().join("Switzerland-native.pdf");

    let txt_str = String::from_utf8(txt_buf).expect("utf8");
    fs::write(&txt_path, &txt_str).expect("write txt");

    // 1. Legacy .txt itself renders cleanly (100% AlbumEasy 4.5.0 compatible fallback!)
    let txt_pages = render(&txt_str, dir.path(), &txt_pdf).expect("render compatible .txt");
    assert_eq!(txt_pages, 2);

    // 2. Converting .txt -> .stampalbum upgrades markers into full NATIVE_TEXT_BLOCK_START/END
    let report = convert_txt_to_stampalbum(&txt_path, &stampalbum_path).expect("convert");
    assert!(
        report.unsupported_commands.is_empty(),
        "unexpected unsupported commands: {:?}",
        report.unsupported_commands
    );
    let stampalbum_str = fs::read_to_string(&stampalbum_path).expect("read stampalbum");
    assert!(stampalbum_str.contains("NATIVE_TEXT_BLOCK_START ("));
    assert!(stampalbum_str.contains("# Postal History of Switzerland"));
    assert!(stampalbum_str.contains("columns=2"));
    assert!(stampalbum_str.contains("box_fill=#F4F7FB"));
    assert!(stampalbum_str.contains("NATIVE_TEXT_BLOCK_END"));
    assert!(
        !stampalbum_str.contains("PAGE_COLUMN_START"),
        "fallback PAGE_COLUMN_START should be replaced by unified NATIVE_TEXT_BLOCK_START in .stampalbum"
    );

    // 3. Upgraded .stampalbum renders cleanly into a valid 2-page PDF
    let native_pages =
        render(&stampalbum_str, dir.path(), &native_pdf).expect("render upgraded .stampalbum");
    assert_eq!(native_pages, 2);
    let parsed = PdfDocument::open(&native_pdf).expect("open native pdf");
    assert_eq!(parsed.page_count().expect("page count"), 2);
}
