use super::*;
use rusqlite::Connection;

fn setup_memory_db_with_table() -> Connection {
    let conn = Connection::open_in_memory().expect("open memory db");
    conn.execute_batch(CREATE_ALBUM_TEXT_BLOCKS_SQL)
        .expect("create album_text_blocks table");
    conn
}

#[test]
fn graceful_empty_when_optional_table_absent() {
    let conn = Connection::open_in_memory().expect("open memory db");
    assert!(!album_text_blocks_table_exists(&conn));
    assert!(
        list_text_blocks(&conn, Some("Switzerland"))
            .expect("list")
            .is_empty()
    );
    assert!(
        list_enabled_text_blocks(&conn, None)
            .expect("enabled")
            .is_empty()
    );
    assert!(get_text_block(&conn, 1).expect("get").is_none());

    let draft = AlbumTextBlock {
        id: None,
        country: "Switzerland".to_string(),
        title: "Postal History".to_string(),
        anchor_type: "country_intro".to_string(),
        anchor_key: String::new(),
        sort_order: 0,
        enabled: true,
        page_break_before: true,
        page_break_after: true,
        body_markdown: "# History\nBody text.".to_string(),
        style: TextBlockStyleConfig::default(),
        source: "manual".to_string(),
        created_at: String::new(),
        updated_at: String::new(),
    };
    let err = save_text_block(&conn, &draft).expect_err("save must reject missing opt-in table");
    assert!(err.contains("album_text_blocks"), "unexpected err: {err}");
}

#[test]
fn crud_roundtrip_reorder_and_validation() {
    let conn = setup_memory_db_with_table();
    assert!(album_text_blocks_table_exists(&conn));

    let style = TextBlockStyleConfig {
        align: "JUSTIFIED".to_string(),
        columns: "60:40".to_string(),
        column_flow: "manual".to_string(),
        box_border_mm: 0.25,
        box_fill: "#F8FAFC".to_string(),
        title_span: true,
        ..Default::default()
    };

    let b1 = save_text_block(
        &conn,
        &AlbumTextBlock {
            id: None,
            country: "Switzerland".to_string(),
            title: "Postal History".to_string(),
            anchor_type: "country_intro".to_string(),
            anchor_key: String::new(),
            sort_order: 0,
            enabled: true,
            page_break_before: true,
            page_break_after: true,
            body_markdown: "# Postal History\nLeft\n:::column\nRight".to_string(),
            style: style.clone(),
            source: "wikipedia".to_string(),
            created_at: String::new(),
            updated_at: String::new(),
        },
    )
    .expect("insert b1");
    let id1 = b1.id.expect("id1");
    assert_eq!(b1.style.columns, "60:40");
    assert_eq!(b1.style.box_fill, "#F8FAFC");
    assert!(b1.style.title_span);

    let b2 = save_text_block(
        &conn,
        &AlbumTextBlock {
            id: None,
            country: "Switzerland".to_string(),
            title: "Rayon Series Note".to_string(),
            anchor_type: "series_above".to_string(),
            anchor_key: "1850 Rayon".to_string(),
            sort_order: 1,
            enabled: false,
            page_break_before: false,
            page_break_after: false,
            body_markdown: "Issued 1 January 1850.".to_string(),
            style: TextBlockStyleConfig::default(),
            source: "manual".to_string(),
            created_at: String::new(),
            updated_at: String::new(),
        },
    )
    .expect("insert b2");
    let id2 = b2.id.expect("id2");

    assert_eq!(
        list_text_blocks(&conn, Some("Switzerland"))
            .expect("list")
            .len(),
        2
    );
    assert_eq!(
        list_enabled_text_blocks(&conn, Some("Switzerland"))
            .expect("enabled")
            .len(),
        1
    );

    // Reorder [id2, id1]
    reorder_text_blocks(&conn, &[id2, id1]).expect("reorder");
    let ordered = list_text_blocks(&conn, Some("Switzerland")).expect("reordered");
    assert_eq!(ordered[0].id, Some(id2));
    assert_eq!(ordered[1].id, Some(id1));

    // Update b2 to enabled
    let mut b2_edit = ordered[0].clone();
    b2_edit.enabled = true;
    let saved2 = save_text_block(&conn, &b2_edit).expect("update b2");
    assert!(saved2.enabled);

    // Validation rejections
    let mut bad_anchor = b2_edit.clone();
    bad_anchor.anchor_type = "bogus_anchor".to_string();
    assert!(save_text_block(&conn, &bad_anchor).is_err());

    let mut missing_series = b2_edit.clone();
    missing_series.anchor_key = "   ".to_string();
    assert!(save_text_block(&conn, &missing_series).is_err());

    let mut bad_style = b2_edit.clone();
    bad_style.style.columns = "99:5".to_string();
    assert!(save_text_block(&conn, &bad_style).is_err());

    // Delete
    assert_eq!(delete_text_block(&conn, id1).expect("delete"), 1);
    assert_eq!(
        list_text_blocks(&conn, None).expect("after delete").len(),
        1
    );
}

#[test]
fn emit_text_block_produces_valid_albumeasy_fallback_and_native_marker() {
    let style = TextBlockStyleConfig {
        align: "JUSTIFIED".to_string(),
        columns: "60:40".to_string(),
        column_flow: "manual".to_string(),
        box_border_mm: 0.25,
        box_fill: "#F8FAFC".to_string(),
        title_span: true,
        ..Default::default()
    };

    let block = AlbumTextBlock {
        id: Some(1),
        country: "Switzerland".to_string(),
        title: "Cantonal Overview".to_string(),
        anchor_type: "country_intro".to_string(),
        anchor_key: String::new(),
        sort_order: 0,
        enabled: true,
        page_break_before: true,
        page_break_after: true,
        body_markdown: "# Cantonal Overview\n\nBefore **1849**, cantons issued stamps.\n:::column\n- **1843**: Zurich\n- **1845**: Basel".to_string(),
        style,
        source: "manual".to_string(),
        created_at: String::new(),
        updated_at: String::new(),
    };

    let mut out = Vec::new();
    emit_text_block_for_album(&mut out, &block, true).expect("emit");
    let emitted = String::from_utf8(out).expect("utf8");

    assert!(emitted.contains("PAGE_START\n"));
    assert!(emitted.contains(NATIVE_TEXT_BLOCK_BEGIN_MARKER));
    assert!(emitted.contains(NATIVE_TEXT_BLOCK_END_MARKER));
    assert!(emitted.contains("PAGE_COLUMN_START (60.0 "));
    assert!(emitted.contains("PAGE_COLUMN_NEXT\n"));
    assert!(emitted.contains("PAGE_COLUMN_STOP\n"));
    assert!(emitted.contains("PAGE_TEXT (TB 16 \"Cantonal Overview\" 3.0)"));
}
