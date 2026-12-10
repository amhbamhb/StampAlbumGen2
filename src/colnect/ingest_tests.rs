use super::ingest_colnect_data_with_mode;
use crate::colnect::parser::ColnectStamp;
use rusqlite::params;

fn make_colnect_stamp(col_code: &str, name: &str, series: &str) -> ColnectStamp {
    ColnectStamp {
        name: name.to_string(),
        country: "Netherlands".to_string(),
        series: series.to_string(),
        catalog_codes: format!("Col:{}, Mi:NL 100", col_code),
        issued_on: "1975-05-01".to_string(),
        expiry_date: None,
        width: Some("25".to_string()),
        height: Some("36".to_string()),
        watermark: None,
        format: Some("Stamp".to_string()),
        emission: Some("Commemorative".to_string()),
        perforation: None,
        printing: None,
        paper: None,
        gum: None,
        ord_mi: None,
        ord_sn: None,
        ord_yt: None,
        ord_sg: None,
        currency: Some("c".to_string()),
        face_value: Some("40".to_string()),
        print_run: None,
        colors: None,
        designers: None,
        printers: None,
        themes: None,
        description: None,
        link: format!("https://colnect.com/en/stamps/stamp/{}", col_code),
        parent_item: None,
        variant: None,
        overprint_variant: None,
        score: None,
        accuracy: None,
        list: None,
        quantity: None,
        condition: None,
        public_note: None,
        private_note: None,
    }
}

#[test]
fn ingest_preserves_uploaded_candidate_image_path_across_reimports() {
    let dir = tempfile::tempdir().expect("tempdir");
    let db_path = dir.path().join("Netherlands.db");
    let conn = crate::db_utils::init::init_db(&db_path.to_string_lossy()).expect("init db");

    let initial = vec![make_colnect_stamp("NL-1143", "Tulip v1", "Flowers")];
    ingest_colnect_data_with_mode(&conn, &initial, "mi", true).expect("initial ingest");

    // Simulate a collector dragging an image onto the Colnect candidate in Review UI.
    conn.execute(
        "UPDATE colnect_stamps SET image_path = ?1 WHERE colnect_id = ?2",
        params!["images/colnect_nl_1143_saved.png", "NL-1143"],
    )
    .expect("save candidate image_path");

    // Incremental re-import (clear_existing = false) updating metadata for the same Colnect ID
    let updated_inc = vec![make_colnect_stamp("NL-1143", "Tulip v2", "Flowers")];
    ingest_colnect_data_with_mode(&conn, &updated_inc, "mi", false).expect("incremental ingest");

    let (name_inc, img_inc): (String, String) = conn
        .query_row(
            "SELECT COALESCE(name, ''), COALESCE(image_path, '') FROM colnect_stamps WHERE colnect_id = 'NL-1143'",
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .expect("query after incremental ingest");
    assert_eq!(name_inc, "Tulip v2");
    assert_eq!(
        img_inc, "images/colnect_nl_1143_saved.png",
        "incremental Colnect CSV import must preserve saved candidate image_path"
    );

    // Full re-import (clear_existing = true) for the same Colnect ID
    let updated_full = vec![
        make_colnect_stamp("NL-1143", "Tulip v3", "Flowers"),
        make_colnect_stamp("NL-1144", "Windmill", "Landmarks"),
    ];
    ingest_colnect_data_with_mode(&conn, &updated_full, "mi", true).expect("full ingest");

    let (name_full, img_full): (String, String) = conn
        .query_row(
            "SELECT COALESCE(name, ''), COALESCE(image_path, '') FROM colnect_stamps WHERE colnect_id = 'NL-1143'",
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .expect("query after full ingest");
    assert_eq!(name_full, "Tulip v3");
    assert_eq!(
        img_full, "images/colnect_nl_1143_saved.png",
        "full Colnect CSV re-import must preserve saved candidate image_path"
    );

    let img_new: String = conn
        .query_row(
            "SELECT COALESCE(image_path, '') FROM colnect_stamps WHERE colnect_id = 'NL-1144'",
            [],
            |r| r.get(0),
        )
        .expect("query new candidate");
    assert_eq!(img_new, "");
}
