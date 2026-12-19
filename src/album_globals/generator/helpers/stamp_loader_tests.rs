use super::*;
use crate::db_utils::init_db;

#[test]
fn bulk_loader_preserves_db_catalog_code_precedence_and_matches_per_series_loader() {
    let conn = init_db(":memory:").expect("init db");

    // Verify new additive Phase 3 indexes exist after init_db.
    for idx_name in ["idx_stamps_series_year_sg", "idx_stamps_year"] {
        let exists: i64 = conn
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type='index' AND name=?1)",
                [idx_name],
                |r| r.get(0),
            )
            .expect("check index");
        assert_eq!(exists, 1, "expected SQLite index {idx_name} to exist");
    }

    conn.execute(
        "INSERT INTO stamps (country, series, year, sg_number, catalog_code, type, image_path, colnect_id, colnect_emission, uniq_key)
         VALUES ('Testland', 'Birds', 1975, '100', 'sw', 'Postage', 'images/100.jpg', 'cid-100', 'Definitive', 'k100')",
        [],
    )
    .expect("insert 100");
    conn.execute(
        "INSERT INTO stamps (country, series, year, sg_number, catalog_code, type, image_path, colnect_id, colnect_emission, uniq_key)
         VALUES ('Testland', 'Birds', 1976, '200', '', 'Postage', 'images/200.jpg', '', '', 'k200')",
        [],
    )
    .expect("insert 200");
    conn.execute(
        "INSERT INTO stamps (country, series, year, sg_number, catalog_code, type, image_path, colnect_id, colnect_emission, uniq_key)
         VALUES ('Testland', 'Ships', 1980, '300', 'mi', 'Postage', 'images/300.jpg', '', 'Commemorative', 'k300')",
        [],
    )
    .expect("insert 300");

    conn.execute(
        "INSERT INTO colnect_stamps (colnect_id, sg_number, emission, format, name)
         VALUES ('cid-100', '100', 'Ignored', 'Stamp', 'Robin')",
        [],
    )
    .expect("colnect 100");
    conn.execute(
        "INSERT INTO colnect_stamps (colnect_id, sg_number, emission, format, name)
         VALUES ('cid-200a', '200a', 'Air Mail', 'Miniature Sheet', 'Eagle')",
        [],
    )
    .expect("colnect 200a variant");
    conn.execute(
        "INSERT INTO colnect_catalog_codes (colnect_id, catalog_type, code)
         VALUES ('cid-100', 'Sn', 'US 100'), ('cid-200a', 'Sg', '200a')",
        [],
    )
    .expect("colnect catalog codes");

    let grouped = fetch_all_stamps_grouped_by_series(&conn, Some(1975), Some(1976), "sg", true)
        .expect("bulk load");
    assert_eq!(grouped.len(), 1, "1980 Ships series must be filtered out");
    let birds_bulk = grouped.get("Birds").expect("Birds series");
    let birds_single =
        fetch_and_filter_stamps_with_catalog(&conn, "Birds", Some(1975), Some(1976), "sg")
            .expect("single series load");

    assert_eq!(birds_bulk.len(), 2);
    assert_eq!(birds_single.len(), 2);
    assert_eq!(
        birds_bulk[0]
            .attrs
            .get("_db_catalog_code_loaded")
            .map(String::as_str),
        Some("1")
    );
    assert_eq!(
        birds_bulk[0]
            .attrs
            .get("db_catalog_code")
            .map(String::as_str),
        Some("sw"),
        "raw stamps.catalog_code must be preserved for heading precedence"
    );
    assert_eq!(
        birds_bulk[0]
            .attrs
            .get("colnect_emission")
            .map(String::as_str),
        Some("Definitive"),
        "stored emission must take precedence over colnect_stamps"
    );
    assert_eq!(
        birds_bulk[1]
            .attrs
            .get("colnect_emission")
            .map(String::as_str),
        Some("Air Mail"),
        "SG variant fallback 200 -> 200a must populate missing emission"
    );
    assert_eq!(
        birds_bulk[1]
            .attrs
            .get("colnect_format")
            .map(String::as_str),
        Some("Miniature Sheet")
    );
    for (b, s) in birds_bulk.iter().zip(birds_single.iter()) {
        assert_eq!(b.attrs.get("sg_number"), s.attrs.get("sg_number"));
        assert_eq!(b.attrs.get("catalog_code"), s.attrs.get("catalog_code"));
        assert_eq!(
            b.attrs.get("db_catalog_code"),
            s.attrs.get("db_catalog_code")
        );
        assert_eq!(b.attrs.get("colnect_name"), s.attrs.get("colnect_name"));
        assert_eq!(
            b.attrs.get("colnect_emission"),
            s.attrs.get("colnect_emission")
        );
    }
}

#[test]
fn bulk_loader_supports_legacy_database_without_native_style_json_column() {
    let conn = Connection::open_in_memory().expect("in-memory sqlite");
    conn.execute(
        "CREATE TABLE stamps (
            id INTEGER PRIMARY KEY,
            country TEXT, series TEXT, year INTEGER, month TEXT, month_num INTEGER, day TEXT,
            sg_number TEXT, catalog_code TEXT DEFAULT '', type TEXT, denomination TEXT, color TEXT,
            description TEXT, stamps_issued TEXT, mint_condition TEXT, unused TEXT, used TEXT,
            letter_fdc TEXT, currency TEXT, image_path TEXT, remote_image_url TEXT,
            original_image_url TEXT, image_width_px INTEGER, image_height_px INTEGER,
            watermark TEXT, design TEXT, engraving TEXT, perforation TEXT, context TEXT,
            issue_location TEXT DEFAULT '', quantity_printed TEXT DEFAULT '',
            colnect_id TEXT DEFAULT '', colnect_name TEXT DEFAULT '',
            colnect_catalog_codes TEXT DEFAULT '', colnect_width TEXT DEFAULT '',
            colnect_height TEXT DEFAULT '', colnect_format TEXT DEFAULT '',
            colnect_emission TEXT DEFAULT '', colnect_printing TEXT DEFAULT '',
            colnect_paper TEXT DEFAULT '', colnect_gum TEXT DEFAULT '',
            colnect_expiry_date TEXT DEFAULT '', colnect_print_run TEXT DEFAULT '',
            colnect_face_value TEXT DEFAULT '', colnect_currency TEXT DEFAULT '',
            colnect_colors TEXT DEFAULT '', colnect_parent_item TEXT DEFAULT '',
            colnect_variant TEXT DEFAULT '', colnect_overprint_variant TEXT DEFAULT '',
            colnect_score TEXT DEFAULT '', colnect_accuracy TEXT DEFAULT '',
            colnect_list TEXT DEFAULT '', colnect_quantity TEXT DEFAULT '',
            colnect_condition TEXT DEFAULT '', colnect_public_note TEXT DEFAULT '',
            colnect_private_note TEXT DEFAULT '', colnect_ord_sg TEXT DEFAULT ''
        )",
        [],
    )
    .expect("create legacy stamps table");
    conn.execute(
        "INSERT INTO stamps (country, series, year, sg_number, catalog_code, type, image_path)
         VALUES ('Legacy', 'Classic', 1950, '42', 'sg', 'Postage', '')",
        [],
    )
    .expect("insert legacy row");

    let grouped = fetch_all_stamps_grouped_by_series(&conn, None, None, "sg", false)
        .expect("bulk load legacy db");
    let classic = grouped.get("Classic").expect("Classic series");
    assert_eq!(classic.len(), 1);
    assert_eq!(
        classic[0].attrs.get("sg_number").map(String::as_str),
        Some("42")
    );
    assert!(classic[0].attrs.get("native_style_json").is_none());
}
