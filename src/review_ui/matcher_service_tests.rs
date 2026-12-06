use super::*;
use crate::native_pdf::stamp_style::{StampLabelStyle, StampNativeStyle};

#[test]
fn save_stamp_native_style_requires_opt_in_upgrade_then_updates_single_and_series() {
    let dir = tempfile::tempdir().expect("tempdir");
    let db_file = dir.path().join("TestCountry.db");
    let db_str = db_file.to_string_lossy().to_string();
    let mut conn = Connection::open(&db_file).expect("open sqlite");
    // Simulate a legacy DB that does NOT have native_style_json yet
    conn.execute_batch(
        "CREATE TABLE stamps (
            sg_number TEXT,
            year INTEGER,
            series TEXT
        );
        INSERT INTO stamps (sg_number, year, series) VALUES ('1', 1856, 'Queen Victoria');
        INSERT INTO stamps (sg_number, year, series) VALUES ('2', 1856, 'Queen Victoria');
        INSERT INTO stamps (sg_number, year, series) VALUES ('3', 1860, 'Later Issue');",
    )
    .expect("seed legacy stamps");

    let style = StampNativeStyle {
        background_color: "ivory".to_string(),
        label_left: StampLabelStyle {
            text: "Perf 14".to_string(),
            font: "HN".to_string(),
            size_pt: Some(5.0),
            color: "navy".to_string(),
        },
        grayscale: Some(true),
        ..Default::default()
    };

    // 0. Before opt-in DB upgrade, saving MUST NOT silently alter the DB
    let blocked = save_stamp_native_style(
        &conn,
        SaveStampStyleRequest {
            rowid: 1,
            style: style.clone(),
            apply_to_series: false,
        },
    );
    assert!(!blocked.ok);
    assert!(blocked.upgrade_required);
    assert!(
        !crate::db_utils::migrations::table_has_column(&conn, "stamps", "native_style_json"),
        "must not silently alter DB before user opts in"
    );

    // 1. User opts in: safe backup + verified upgrade runs cleanly
    let upg = crate::db_utils::migrations::apply_optional_db_upgrades_with_backup_and_restore(
        &mut conn, &db_str,
    );
    assert!(upg.ok, "upgrade should succeed: {}", upg.message);
    assert!(upg.backup_path.is_some());

    // 2. Single stamp update updates only rowid=1
    let single_res = save_stamp_native_style(
        &conn,
        SaveStampStyleRequest {
            rowid: 1,
            style: style.clone(),
            apply_to_series: false,
        },
    );
    assert!(single_res.ok, "single save ok: {}", single_res.message);
    assert!(!single_res.upgrade_required);
    assert_eq!(single_res.updated_count, 1);
    assert_eq!(single_res.affected_rowids, vec![1]);
    assert!(!single_res.native_style_json.is_empty());

    let row2_before: String = conn
        .query_row(
            "SELECT COALESCE(native_style_json, '') FROM stamps WHERE rowid = 2",
            [],
            |r| r.get(0),
        )
        .expect("row2");
    assert!(row2_before.is_empty());

    // 3. Apply to entire series updates rowid 1 & 2, leaving rowid 3 untouched
    let series_res = save_stamp_native_style(
        &conn,
        SaveStampStyleRequest {
            rowid: 1,
            style: style.clone(),
            apply_to_series: true,
        },
    );
    assert!(series_res.ok, "series save ok: {}", series_res.message);
    assert_eq!(series_res.updated_count, 2);
    assert_eq!(series_res.affected_rowids, vec![1, 2]);

    let row2_after: String = conn
        .query_row(
            "SELECT COALESCE(native_style_json, '') FROM stamps WHERE rowid = 2",
            [],
            |r| r.get(0),
        )
        .expect("row2 after");
    let row3_after: String = conn
        .query_row(
            "SELECT COALESCE(native_style_json, '') FROM stamps WHERE rowid = 3",
            [],
            |r| r.get(0),
        )
        .expect("row3 after");
    assert_eq!(row2_after, series_res.native_style_json);
    assert!(row3_after.is_empty());

    // 4. Resetting to default style clears the JSON column cleanly
    let reset_res = save_stamp_native_style(
        &conn,
        SaveStampStyleRequest {
            rowid: 1,
            style: StampNativeStyle::default(),
            apply_to_series: false,
        },
    );
    assert!(reset_res.ok);
    assert!(reset_res.native_style_json.is_empty());
    let row1_cleared: String = conn
        .query_row(
            "SELECT COALESCE(native_style_json, '') FROM stamps WHERE rowid = 1",
            [],
            |r| r.get(0),
        )
        .expect("row1 cleared");
    assert!(row1_cleared.is_empty());
}

#[test]
fn apply_matches_and_save_left_stamp_use_uuid_uniq_key_without_collision() {
    let dir = tempfile::tempdir().expect("tempdir");
    let db_file = dir.path().join("Canada.db");
    let db_str = db_file.to_string_lossy().to_string();
    let conn = crate::db_utils::init_db(&db_str).expect("init db");

    // Ensure the unique index on stamps.uniq_key exists (matches real user DBs)
    conn.execute(
        "CREATE UNIQUE INDEX IF NOT EXISTS stamps_unique_uniq_key ON stamps(uniq_key)",
        [],
    )
    .expect("unique index");

    // Existing row 143-like stamp already holding the legacy 3-part uniq_key for 468i
    conn.execute(
        "INSERT INTO stamps (country, series, year, sg_number, catalog_code, colnect_id, uniq_key)
         VALUES ('Canada', 'Centennial Definitives 1967-73 - Coil stamps', 1967, '468i', '', '',
                 'canada|Centennial Definitives 1967-73 - Coil stamps|468i')",
        [],
    )
    .expect("insert existing 468i");

    // Target row 23-like base stamp being linked to Colnect candidate 468i
    conn.execute(
        "INSERT INTO stamps (country, series, year, sg_number, catalog_code, colnect_id, uniq_key)
         VALUES ('Canada', 'Centennial Definitives 1967-73 - Low Values', 0,
                 'https://colnect.com/stamps/stamp/1195293', 'sn', '',
                 'canada|Centennial Definitives 1967-73 - Low Values|https://colnect.com/stamps/stamp/1195293')",
        [],
    )
    .expect("insert target row");
    let target_rowid = conn.last_insert_rowid();

    let candidate_id = "https://colnect.com/stamps/stamp/1195483".to_string();
    let candidate = RightCandidate {
        colnect_id: candidate_id.clone(),
        sg_number: "468i".to_string(),
        year: 1967,
        series: "Centennial Definitives 1967-73 - Coil stamps".to_string(),
        page_url: candidate_id.clone(),
        image_url: String::new(),
        image_path: String::new(),
        image_abs: String::new(),
        description: "Coil stamp".to_string(),
        watermark: String::new(),
        design: String::new(),
        engraving: String::new(),
        perforation: String::new(),
        context: String::new(),
        name: "Centennial Coil".to_string(),
        catalog_codes_text: "Sn:CA 468i".to_string(),
        country: "Canada".to_string(),
        width: "20".to_string(),
        height: "24".to_string(),
        format: "Stamp".to_string(),
        emission: "Definitive".to_string(),
        printing: String::new(),
        paper: String::new(),
        gum: String::new(),
        ord_mi: String::new(),
        ord_sn: String::new(),
        ord_yt: String::new(),
        ord_sg: String::new(),
        expiry_date: String::new(),
        print_run: String::new(),
        face_value: String::new(),
        currency: String::new(),
        colors: String::new(),
        parent_item: String::new(),
        variant: String::new(),
        overprint_variant: String::new(),
        score: String::new(),
        accuracy: String::new(),
        list: String::new(),
        quantity: String::new(),
        condition: String::new(),
        public_note: String::new(),
        private_note: String::new(),
        issued_on: "1967-02".to_string(),
        themes: "Queens,Women,Royalty".to_string(),
        catalog_code_pairs: Vec::new(),
    };
    let mut right_map = HashMap::new();
    right_map.insert(candidate_id.clone(), candidate);

    let resp = apply_matches(
        &conn,
        &db_str,
        "Canada",
        vec![SelectedMatch {
            left_rowid: target_rowid,
            colnect_id: candidate_id.clone(),
            selected_catalog_code: Some("468i".to_string()),
            selected_catalog_type: Some("sn".to_string()),
            width: None,
            height: None,
        }],
        FieldSelection {
            update_series: true,
            update_description: true,
            update_colnect_metadata: true,
            replace_sg_number: true,
            ..Default::default()
        },
        &right_map,
    );
    assert!(
        resp.errors.is_empty(),
        "unexpected errors: {:?}",
        resp.errors
    );
    assert_eq!(resp.updated_rows, 1);

    let updated_uk: String = conn
        .query_row(
            "SELECT uniq_key FROM stamps WHERE rowid = ?1",
            params![target_rowid],
            |r| r.get(0),
        )
        .expect("read uniq_key");
    assert!(
        updated_uk.starts_with("canada|Centennial Definitives 1967-73 - Coil stamps|468i|"),
        "expected UUID-suffixed uniq_key, got: {updated_uk}"
    );
    let uuid_part = updated_uk.rsplit('|').next().unwrap_or("");
    assert!(
        uuid::Uuid::parse_str(uuid_part).is_ok(),
        "trailing uniq_key segment should be a valid UUID, got: {uuid_part}"
    );

    // Also verify save_left_stamp does not collide when editing onto matching series + sg_number
    let edit_req: SaveLeftStampRequest = serde_json::from_value(serde_json::json!({
        "rowid": target_rowid,
        "sg_number": "468i",
        "catalog_code": "sn",
        "year": 1967,
        "series": "Centennial Definitives 1967-73 - Coil stamps",
        "description": "Updated coil stamp"
    }))
    .expect("deserialize SaveLeftStampRequest");
    let edit_resp = save_left_stamp(&conn, &db_str, "Canada", edit_req);
    assert!(
        edit_resp.ok,
        "save_left_stamp failed: {}",
        edit_resp.message
    );
    let edited_uk: String = conn
        .query_row(
            "SELECT uniq_key FROM stamps WHERE rowid = ?1",
            params![target_rowid],
            |r| r.get(0),
        )
        .expect("read edited uniq_key");
    let edited_uuid_part = edited_uk.rsplit('|').next().unwrap_or("");
    assert!(
        uuid::Uuid::parse_str(edited_uuid_part).is_ok(),
        "save_left_stamp uniq_key should retain a UUID suffix, got: {edited_uk}"
    );
}

#[test]
fn load_left_stamps_and_apply_matches_populate_themes_issued_on_and_base_fields() {
    let dir = tempfile::tempdir().expect("tempdir");
    let db_file = dir.path().join("Canada.db");
    let db_str = db_file.to_string_lossy().to_string();
    let conn = crate::db_utils::init_db(&db_str).expect("init db");

    // Linked Colnect stamp whose themes & issued_on live in colnect_stamps
    conn.execute(
        "INSERT INTO colnect_stamps (colnect_id, sg_number, issued_on, themes, series, country, is_deleted, is_processed)
         VALUES ('https://colnect.com/stamps/stamp/1195293', '454', '1967-02', 'Queens,Royalty,Dogs', 'Centennial', 'Canada', 0, 1)",
        [],
    )
    .expect("insert linked colnect");

    // Linked base stamp with empty context and year=0 (mirrors real Canada rowid=23)
    conn.execute(
        "INSERT INTO stamps (country, series, year, month, month_num, day, sg_number, type, denomination, color, stamps_issued, currency, context, colnect_id, uniq_key)
         VALUES ('Canada', 'Centennial', 0, '', 0, '', '454', 'Definitive', '5*1', 'Brown', '50,000,000', 'c', '', 'https://colnect.com/stamps/stamp/1195293', 'canada|centennial|454|u1')",
        [],
    )
    .expect("insert linked left stamp");
    let linked_rowid = conn.last_insert_rowid();

    // Unlinked StampWorld base stamp with local date + StampWorld base fields + context fallback
    conn.execute(
        "INSERT INTO stamps (country, series, year, month, month_num, day, sg_number, type, denomination, color, stamps_issued, currency, context, colnect_id, uniq_key)
         VALUES ('Canada', '1868 Queen Victoria', 1868, 'April', 4, '1', '4A*', 'Regular', '2c', 'Green', '1,200,000', 'c', 'Monarchs', '', 'canada|qv|4a|u2')",
        [],
    )
    .expect("insert unlinked left stamp");
    let unlinked_rowid = conn.last_insert_rowid();

    let loaded = load_left_stamps(&conn, &db_str, "Canada", true).expect("load_left_stamps");
    let linked = loaded
        .iter()
        .find(|s| s.rowid == linked_rowid)
        .expect("linked row present");
    assert_eq!(linked.themes, "Queens,Royalty,Dogs");
    assert_eq!(linked.issued_on, "1967-02");
    assert_eq!(linked.country, "Canada");
    assert_eq!(linked.stamp_type, "Definitive");
    assert_eq!(linked.denomination, "5*1");
    assert_eq!(linked.stamp_color, "Brown");
    assert_eq!(linked.stamps_issued, "50,000,000");
    assert_eq!(linked.currency, "c");

    let unlinked = load_left_stamp_by_rowid(&conn, &db_str, "Canada", unlinked_rowid)
        .expect("load_left_stamp_by_rowid")
        .expect("unlinked row present");
    assert_eq!(unlinked.themes, "Monarchs");
    assert_eq!(unlinked.issued_on, "1868-04-01");
    assert_eq!(unlinked.stamp_type, "Regular");
    assert_eq!(unlinked.denomination, "2c");
    assert_eq!(unlinked.stamp_color, "Green");
    assert_eq!(unlinked.stamps_issued, "1,200,000");

    // Verify apply_matches populates empty context with themes AND fills missing year=0
    let candidate_id = "https://colnect.com/stamps/stamp/1195483".to_string();
    conn.execute(
        "INSERT INTO colnect_stamps (colnect_id, sg_number, issued_on, themes, series, country, is_deleted, is_processed)
         VALUES (?1, '468i', '1967-08-31', 'Ships,Locks,Queens', 'Centennial Coil', 'Canada', 0, 0)",
        params![candidate_id],
    )
    .expect("insert candidate colnect");
    let loaded_right =
        load_right_candidates(&conn, &db_str, "Canada").expect("load_right_candidates");
    let cand = loaded_right
        .iter()
        .find(|c| c.colnect_id == candidate_id)
        .expect("candidate loaded");
    assert_eq!(cand.issued_on, "1967-08-31");
    assert_eq!(cand.themes, "Ships,Locks,Queens");

    let mut right_map = HashMap::new();
    right_map.insert(candidate_id.clone(), cand.clone());

    let resp = apply_matches(
        &conn,
        &db_str,
        "Canada",
        vec![SelectedMatch {
            left_rowid: linked_rowid,
            colnect_id: candidate_id.clone(),
            selected_catalog_code: Some("468i".to_string()),
            selected_catalog_type: Some("sn".to_string()),
            width: None,
            height: None,
        }],
        FieldSelection {
            update_colnect_metadata: true,
            replace_sg_number: true,
            ..Default::default()
        },
        &right_map,
    );
    assert!(resp.errors.is_empty(), "errors: {:?}", resp.errors);
    assert_eq!(resp.updated_rows, 1);

    let after = load_left_stamp_by_rowid(&conn, &db_str, "Canada", linked_rowid)
        .expect("reload")
        .expect("row exists");
    assert_eq!(after.year, 1967);
    assert_eq!(after.context, "Ships,Locks,Queens");
    assert_eq!(after.themes, "Ships,Locks,Queens");
    assert_eq!(after.issued_on, "1967-08-31");
}

#[test]
fn field_visibility_and_native_style_updates_preserve_each_other_and_apply_to_series() {
    let dir = tempfile::tempdir().expect("tempdir");
    let db_path = dir.path().join("field_vis_series.db");
    let db_str = db_path.to_string_lossy().to_string();
    let conn = crate::db_utils::init_db(&db_str).expect("init db");

    conn.execute(
        r##"INSERT INTO stamps (country, series, year, sg_number, description, image_path, native_style_json, uniq_key)
         VALUES ('Berlin', 'Berlin Buildings', 1950, '1', '1 Pf', 'images/1.jpg', '{"background_color":"#f5efe6"}', 'be|1950|1')"##,
        [],
    )
    .expect("insert stamp 1");
    let row1 = conn.last_insert_rowid();

    conn.execute(
        r#"INSERT INTO stamps (country, series, year, sg_number, description, image_path, native_style_json, uniq_key)
         VALUES ('Berlin', 'Berlin Buildings', 1950, '2', '2 Pf', 'images/2.jpg', '{"image_rotation_deg":90}', 'be|1950|2')"#,
        [],
    )
    .expect("insert stamp 2");
    let row2 = conn.last_insert_rowid();

    conn.execute(
        "INSERT INTO stamps (country, series, year, sg_number, description, image_path, native_style_json, uniq_key)
         VALUES ('Berlin', 'Other Series', 1951, '3', '3 Pf', 'images/3.jpg', '', 'be|1951|3')",
        [],
    )
    .expect("insert stamp 3");
    let row3 = conn.last_insert_rowid();

    // Apply print visibility overrides across the 1950 Berlin Buildings series
    let mut vis = std::collections::BTreeMap::new();
    vis.insert("description".to_string(), false);
    vis.insert("colnect.paper".to_string(), false);
    let vis_resp = save_stamp_field_visibility(
        &conn,
        SaveFieldVisibilityRequest {
            rowid: row1,
            field_visibility: vis.clone(),
            apply_to_series: true,
        },
    );
    assert!(vis_resp.ok, "unexpected error: {}", vis_resp.message);
    assert_eq!(vis_resp.updated_count, 2);
    assert_eq!(vis_resp.affected_rowids.len(), 2);

    // Stamp 1 preserved background_color + got field_visibility; Stamp 2 preserved rotation + got field_visibility; Stamp 3 untouched
    let style1_raw: String = conn
        .query_row(
            "SELECT COALESCE(native_style_json, '') FROM stamps WHERE rowid = ?1",
            [row1],
            |r| r.get(0),
        )
        .expect("query row1");
    let style2_raw: String = conn
        .query_row(
            "SELECT COALESCE(native_style_json, '') FROM stamps WHERE rowid = ?1",
            [row2],
            |r| r.get(0),
        )
        .expect("query row2");
    let style3_raw: String = conn
        .query_row(
            "SELECT COALESCE(native_style_json, '') FROM stamps WHERE rowid = ?1",
            [row3],
            |r| r.get(0),
        )
        .expect("query row3");

    let s1 = crate::native_pdf::stamp_style::StampNativeStyle::from_json_str(&style1_raw)
        .expect("parse s1");
    let s2 = crate::native_pdf::stamp_style::StampNativeStyle::from_json_str(&style2_raw)
        .expect("parse s2");
    assert_eq!(s1.background_color, "#f5efe6");
    assert_eq!(s1.field_visibility, vis);
    assert_eq!(s2.image_rotation_deg, Some(90.0));
    assert_eq!(s2.field_visibility, vis);
    assert!(style3_raw.is_empty());

    // Now update visual style on Stamp 1 via save_stamp_native_style — must preserve field_visibility!
    let new_visual = crate::native_pdf::stamp_style::StampNativeStyle {
        border_color: "#1d4ed8".to_string(),
        ..Default::default()
    };
    let style_resp = save_stamp_native_style(
        &conn,
        SaveStampStyleRequest {
            rowid: row1,
            style: new_visual,
            apply_to_series: false,
        },
    );
    assert!(
        style_resp.ok,
        "unexpected style error: {}",
        style_resp.message
    );
    let style1_after: String = conn
        .query_row(
            "SELECT COALESCE(native_style_json, '') FROM stamps WHERE rowid = ?1",
            [row1],
            |r| r.get(0),
        )
        .expect("query row1 after");
    let parsed_after =
        crate::native_pdf::stamp_style::StampNativeStyle::from_json_str(&style1_after)
            .expect("parse after");
    assert_eq!(parsed_after.border_color, "#1d4ed8");
    assert_eq!(parsed_after.field_visibility, vis);
}
