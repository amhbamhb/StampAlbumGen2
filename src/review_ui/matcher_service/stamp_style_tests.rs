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
        own_image_path: String::new(),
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
        sort_sg_text: crate::catalog::sort_sg_text("468i"),
        sort_issue_day: 0,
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
    let trailing_segment = updated_uk.rsplit('|').next().unwrap_or("");
    assert!(
        uuid::Uuid::parse_str(trailing_segment).is_ok(),
        "trailing uniq_key segment should be a valid UUID (len={})",
        trailing_segment.len()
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
    let edited_trailing_segment = edited_uk.rsplit('|').next().unwrap_or("");
    assert!(
        uuid::Uuid::parse_str(edited_trailing_segment).is_ok(),
        "save_left_stamp uniq_key should retain a valid UUID suffix (len={})",
        edited_trailing_segment.len()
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

#[test]
fn series_updates_reject_empty_series_roll_back_on_error_and_return_per_row_styles() {
    let dir = tempfile::tempdir().expect("tempdir");
    let db_path = dir.path().join("series_tx_test.db");
    let db_str = db_path.to_string_lossy().to_string();
    let conn = crate::db_utils::init_db(&db_str).expect("init db");

    // Two unnamed stamps in the same year must NOT be treated as one series
    conn.execute(
        "INSERT INTO stamps (country, series, year, sg_number, description, image_path, native_style_json, uniq_key)
         VALUES ('Berlin', '', 1950, 'U1', 'Unnamed 1', 'images/u1.jpg', '', 'be|1950|u1')",
        [],
    )
    .expect("insert unnamed 1");
    let unnamed1 = conn.last_insert_rowid();
    conn.execute(
        "INSERT INTO stamps (country, series, year, sg_number, description, image_path, native_style_json, uniq_key)
         VALUES ('Berlin', '', 1950, 'U2', 'Unnamed 2', 'images/u2.jpg', '', 'be|1950|u2')",
        [],
    )
    .expect("insert unnamed 2");
    let unnamed2 = conn.last_insert_rowid();

    let mut vis = std::collections::BTreeMap::new();
    vis.insert("description".to_string(), false);
    let rej_vis = save_stamp_field_visibility(
        &conn,
        SaveFieldVisibilityRequest {
            rowid: unnamed1,
            field_visibility: vis.clone(),
            apply_to_series: true,
        },
    );
    assert!(!rej_vis.ok, "empty series visibility update must fail");
    let rej_style = save_stamp_native_style(
        &conn,
        SaveStampStyleRequest {
            rowid: unnamed1,
            style: crate::native_pdf::stamp_style::StampNativeStyle {
                border_color: "#112233".to_string(),
                ..Default::default()
            },
            apply_to_series: true,
        },
    );
    assert!(!rej_style.ok, "empty series style update must fail");
    let u2_json: String = conn
        .query_row(
            "SELECT COALESCE(native_style_json, '') FROM stamps WHERE rowid = ?1",
            [unnamed2],
            |r| r.get(0),
        )
        .expect("query unnamed2");
    assert!(
        u2_json.is_empty(),
        "unrelated unnamed stamp must remain untouched"
    );

    // Two named series stamps with distinct per-stamp field_visibility overrides
    conn.execute(
        r#"INSERT INTO stamps (country, series, year, sg_number, description, image_path, native_style_json, uniq_key)
         VALUES ('Berlin', 'Named Series', 1952, 'N1', 'First', 'images/n1.jpg', '{"field_visibility":{"description":false}}', 'be|1952|n1')"#,
        [],
    )
    .expect("insert n1");
    let n1 = conn.last_insert_rowid();
    conn.execute(
        r#"INSERT INTO stamps (country, series, year, sg_number, description, image_path, native_style_json, uniq_key)
         VALUES ('Berlin', 'Named Series', 1952, 'N2', 'Second', 'images/n2.jpg', '{"field_visibility":{"colnect.paper":false}}', 'be|1952|n2')"#,
        [],
    )
    .expect("insert n2");
    let n2 = conn.last_insert_rowid();

    // Series style save must return per-row updated_styles preserving each stamp's own toggles
    let style_resp = save_stamp_native_style(
        &conn,
        SaveStampStyleRequest {
            rowid: n1,
            style: crate::native_pdf::stamp_style::StampNativeStyle {
                border_color: "#0f766e".to_string(),
                ..Default::default()
            },
            apply_to_series: true,
        },
    );
    assert!(
        style_resp.ok,
        "series style save failed: {}",
        style_resp.message
    );
    assert_eq!(style_resp.updated_styles.len(), 2);
    let n1_ret = style_resp
        .updated_styles
        .iter()
        .find(|(id, _)| *id == n1)
        .map(|(_, j)| j.as_str())
        .expect("n1 updated_styles");
    let n2_ret = style_resp
        .updated_styles
        .iter()
        .find(|(id, _)| *id == n2)
        .map(|(_, j)| j.as_str())
        .expect("n2 updated_styles");
    let n1_parsed =
        crate::native_pdf::stamp_style::StampNativeStyle::from_json_str(n1_ret).expect("parse n1");
    let n2_parsed =
        crate::native_pdf::stamp_style::StampNativeStyle::from_json_str(n2_ret).expect("parse n2");
    assert_eq!(n1_parsed.field_visibility.get("description"), Some(&false));
    assert_eq!(n1_parsed.field_visibility.get("colnect.paper"), None);
    assert_eq!(
        n2_parsed.field_visibility.get("colnect.paper"),
        Some(&false)
    );
    assert_eq!(n2_parsed.field_visibility.get("description"), None);

    // Inject a trigger that fails updates on n2 to prove transactional rollback of n1
    conn.execute(
        &format!(
            "CREATE TRIGGER fail_n2_style BEFORE UPDATE OF native_style_json ON stamps
             WHEN NEW.rowid = {} BEGIN SELECT RAISE(ABORT, 'simulated write failure'); END;",
            n2
        ),
        [],
    )
    .expect("create fail trigger");

    let failed_style = save_stamp_native_style(
        &conn,
        SaveStampStyleRequest {
            rowid: n1,
            style: crate::native_pdf::stamp_style::StampNativeStyle {
                border_color: "#ff0000".to_string(),
                ..Default::default()
            },
            apply_to_series: true,
        },
    );
    assert!(!failed_style.ok, "series style must fail when row 2 fails");
    let n1_after_style_fail: String = conn
        .query_row(
            "SELECT COALESCE(native_style_json, '') FROM stamps WHERE rowid = ?1",
            [n1],
            |r| r.get(0),
        )
        .expect("query n1");
    assert_eq!(
        n1_after_style_fail, n1_ret,
        "row 1 must be rolled back when row 2 fails in series style update"
    );

    let failed_vis = save_stamp_field_visibility(
        &conn,
        SaveFieldVisibilityRequest {
            rowid: n1,
            field_visibility: vis,
            apply_to_series: true,
        },
    );
    assert!(
        !failed_vis.ok,
        "series visibility must fail when row 2 fails"
    );
    let n1_after_vis_fail: String = conn
        .query_row(
            "SELECT COALESCE(native_style_json, '') FROM stamps WHERE rowid = ?1",
            [n1],
            |r| r.get(0),
        )
        .expect("query n1");
    assert_eq!(
        n1_after_vis_fail, n1_ret,
        "row 1 must be rolled back when row 2 fails in series visibility update"
    );
}

#[test]
fn add_and_save_left_stamp_roll_back_on_visibility_failure_and_warn_without_column() {
    // 1. Database without optional native_style_json column warns when adding with visibility overrides
    let dir_old = tempfile::tempdir().expect("tempdir old");
    let db_old = dir_old.path().join("legacy_no_style.db");
    let db_old_str = db_old.to_string_lossy().to_string();
    let conn_old = Connection::open(&db_old_str).expect("open legacy db");
    conn_old
        .execute_batch(
            "CREATE TABLE stamps (
                country TEXT, series TEXT, year INTEGER, month TEXT, month_num INTEGER, day TEXT,
                sg_number TEXT, catalog_code TEXT, uniq_key TEXT, type TEXT, denomination TEXT,
                color TEXT, description TEXT, stamps_issued TEXT, issue_location TEXT,
                quantity_printed TEXT, mint_condition TEXT, unused TEXT, used TEXT, letter_fdc TEXT,
                currency TEXT, image_path TEXT, remote_image_url TEXT, original_image_url TEXT,
                image_width_px INTEGER, image_height_px INTEGER, watermark TEXT, design TEXT,
                engraving TEXT, perforation TEXT, context TEXT,
                colnect_page_url TEXT, colnect_image_url TEXT, colnect_id TEXT, colnect_name TEXT,
                colnect_catalog_codes TEXT, colnect_country TEXT, colnect_width TEXT, colnect_height TEXT,
                colnect_format TEXT, colnect_emission TEXT, colnect_printing TEXT, colnect_paper TEXT,
                colnect_gum TEXT, colnect_ord_mi TEXT, colnect_ord_sn TEXT, colnect_ord_yt TEXT,
                colnect_face_value TEXT, colnect_currency TEXT, colnect_ord_sg TEXT, colnect_expiry_date TEXT,
                colnect_print_run TEXT, colnect_colors TEXT, colnect_parent_item TEXT, colnect_variant TEXT,
                colnect_overprint_variant TEXT, colnect_score TEXT, colnect_accuracy TEXT, colnect_list TEXT,
                colnect_quantity TEXT, colnect_condition TEXT, colnect_public_note TEXT, colnect_private_note TEXT
            );",
        )
        .expect("create legacy schema");
    let mut vis = std::collections::BTreeMap::new();
    vis.insert("description".to_string(), false);
    let add_legacy = add_left_stamp(
        &conn_old,
        &db_old_str,
        "Legacy",
        AddLeftStampRequest {
            source_rowid: None,
            sg_number: "L1".to_string(),
            catalog_code: "sg".to_string(),
            year: 1950,
            series: "Legacy Series".to_string(),
            description: "Desc".to_string(),
            watermark: String::new(),
            design: String::new(),
            engraving: String::new(),
            perforation: String::new(),
            context: String::new(),
            width: String::new(),
            height: String::new(),
            image_mode: Some("keep".to_string()),
            upload_filename: None,
            upload_data_url: None,
            colnect_page_url: String::new(),
            colnect_image_url: String::new(),
            colnect_id: String::new(),
            colnect_name: String::new(),
            colnect_catalog_codes: String::new(),
            colnect_country: String::new(),
            colnect_width: String::new(),
            colnect_height: String::new(),
            colnect_format: String::new(),
            colnect_emission: String::new(),
            colnect_printing: String::new(),
            colnect_paper: String::new(),
            colnect_gum: String::new(),
            colnect_ord_mi: String::new(),
            colnect_ord_sn: String::new(),
            colnect_ord_yt: String::new(),
            colnect_face_value: String::new(),
            colnect_currency: String::new(),
            colnect_ord_sg: String::new(),
            colnect_expiry_date: String::new(),
            colnect_print_run: String::new(),
            colnect_colors: String::new(),
            colnect_parent_item: String::new(),
            colnect_variant: String::new(),
            colnect_overprint_variant: String::new(),
            colnect_score: String::new(),
            colnect_accuracy: String::new(),
            colnect_list: String::new(),
            colnect_quantity: String::new(),
            colnect_condition: String::new(),
            colnect_public_note: String::new(),
            colnect_private_note: String::new(),
            field_visibility: Some(vis.clone()),
        },
    );
    assert!(
        add_legacy.ok,
        "legacy add should succeed: {}",
        add_legacy.message
    );
    assert!(
        add_legacy.message.contains("Optional DB Update"),
        "expected Optional DB Update warning, got: {}",
        add_legacy.message
    );

    // 2. Database with native_style_json column rolls back INSERT/UPDATE if visibility UPDATE fails
    let dir = tempfile::tempdir().expect("tempdir tx");
    let db_path = dir.path().join("vis_tx_fail.db");
    let db_str = db_path.to_string_lossy().to_string();
    let conn = crate::db_utils::init_db(&db_str).expect("init db");
    conn.execute(
        "INSERT INTO stamps (country, series, year, sg_number, description, image_path, uniq_key)
         VALUES ('Berlin', 'Series A', 1950, '10', 'Orig Desc', '', 'be|1950|10')",
        [],
    )
    .expect("insert existing");
    let existing_rowid = conn.last_insert_rowid();
    conn.execute(
        "CREATE TRIGGER fail_vis_update BEFORE UPDATE OF native_style_json ON stamps
         BEGIN SELECT RAISE(ABORT, 'vis write failed'); END;",
        [],
    )
    .expect("create fail_vis_update trigger");

    let add_fail = add_left_stamp(
        &conn,
        &db_str,
        "Berlin",
        AddLeftStampRequest {
            source_rowid: None,
            sg_number: "99".to_string(),
            catalog_code: "sg".to_string(),
            year: 1950,
            series: "Series A".to_string(),
            description: "Should rollback".to_string(),
            watermark: String::new(),
            design: String::new(),
            engraving: String::new(),
            perforation: String::new(),
            context: String::new(),
            width: String::new(),
            height: String::new(),
            image_mode: Some("keep".to_string()),
            upload_filename: None,
            upload_data_url: None,
            colnect_page_url: String::new(),
            colnect_image_url: String::new(),
            colnect_id: String::new(),
            colnect_name: String::new(),
            colnect_catalog_codes: String::new(),
            colnect_country: String::new(),
            colnect_width: String::new(),
            colnect_height: String::new(),
            colnect_format: String::new(),
            colnect_emission: String::new(),
            colnect_printing: String::new(),
            colnect_paper: String::new(),
            colnect_gum: String::new(),
            colnect_ord_mi: String::new(),
            colnect_ord_sn: String::new(),
            colnect_ord_yt: String::new(),
            colnect_face_value: String::new(),
            colnect_currency: String::new(),
            colnect_ord_sg: String::new(),
            colnect_expiry_date: String::new(),
            colnect_print_run: String::new(),
            colnect_colors: String::new(),
            colnect_parent_item: String::new(),
            colnect_variant: String::new(),
            colnect_overprint_variant: String::new(),
            colnect_score: String::new(),
            colnect_accuracy: String::new(),
            colnect_list: String::new(),
            colnect_quantity: String::new(),
            colnect_condition: String::new(),
            colnect_public_note: String::new(),
            colnect_private_note: String::new(),
            field_visibility: Some(vis.clone()),
        },
    );
    assert!(!add_fail.ok, "add_left_stamp must fail on visibility error");
    let count_99: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM stamps WHERE sg_number = '99'",
            [],
            |r| r.get(0),
        )
        .expect("count 99");
    assert_eq!(count_99, 0, "failed add_left_stamp must roll back INSERT");

    let save_fail = save_left_stamp(
        &conn,
        &db_str,
        "Berlin",
        SaveLeftStampRequest {
            rowid: existing_rowid,
            sg_number: "10".to_string(),
            catalog_code: "sg".to_string(),
            year: 1950,
            series: "Series A".to_string(),
            description: "Mutated Desc".to_string(),
            watermark: String::new(),
            design: String::new(),
            engraving: String::new(),
            perforation: String::new(),
            context: String::new(),
            width: String::new(),
            height: String::new(),
            image_mode: Some("keep".to_string()),
            upload_filename: None,
            upload_data_url: None,
            colnect_page_url: String::new(),
            colnect_image_url: String::new(),
            colnect_id: String::new(),
            colnect_name: String::new(),
            colnect_catalog_codes: String::new(),
            colnect_country: String::new(),
            colnect_width: String::new(),
            colnect_height: String::new(),
            colnect_format: String::new(),
            colnect_emission: String::new(),
            colnect_printing: String::new(),
            colnect_paper: String::new(),
            colnect_gum: String::new(),
            colnect_ord_mi: String::new(),
            colnect_ord_sn: String::new(),
            colnect_ord_yt: String::new(),
            colnect_face_value: String::new(),
            colnect_currency: String::new(),
            colnect_ord_sg: String::new(),
            colnect_expiry_date: String::new(),
            colnect_print_run: String::new(),
            colnect_colors: String::new(),
            colnect_parent_item: String::new(),
            colnect_variant: String::new(),
            colnect_overprint_variant: String::new(),
            colnect_score: String::new(),
            colnect_accuracy: String::new(),
            colnect_list: String::new(),
            colnect_quantity: String::new(),
            colnect_condition: String::new(),
            colnect_public_note: String::new(),
            colnect_private_note: String::new(),
            field_visibility: Some(vis),
        },
    );
    assert!(
        !save_fail.ok,
        "save_left_stamp must fail on visibility error"
    );
    let desc_after: String = conn
        .query_row(
            "SELECT description FROM stamps WHERE rowid = ?1",
            [existing_rowid],
            |r| r.get(0),
        )
        .expect("query desc");
    assert_eq!(
        desc_after, "Orig Desc",
        "failed save_left_stamp must roll back metadata UPDATE"
    );
}

#[test]
fn save_style_and_field_visibility_reject_missing_and_zero_rowids() {
    let dir = tempfile::tempdir().expect("tempdir missing rowid");
    let db_path = dir.path().join("missing_rowid.db");
    let conn = crate::db_utils::init_db(&db_path.to_string_lossy()).expect("init db");

    for bad_rowid in [0i64, 99_999i64] {
        let mut vis = std::collections::BTreeMap::new();
        vis.insert("description".to_string(), false);
        let vis_resp = save_stamp_field_visibility(
            &conn,
            SaveFieldVisibilityRequest {
                rowid: bad_rowid,
                field_visibility: vis,
                apply_to_series: false,
            },
        );
        assert!(
            !vis_resp.ok,
            "save_stamp_field_visibility must fail for missing rowid={}",
            bad_rowid
        );
        assert_eq!(vis_resp.updated_count, 0);
        assert!(vis_resp.updated_styles.is_empty());

        let style_resp = save_stamp_native_style(
            &conn,
            SaveStampStyleRequest {
                rowid: bad_rowid,
                style: crate::native_pdf::stamp_style::StampNativeStyle {
                    box_size_adjust_mm: Some(2.0),
                    ..Default::default()
                },
                apply_to_series: false,
            },
        );
        assert!(
            !style_resp.ok,
            "save_stamp_native_style must fail for missing rowid={}",
            bad_rowid
        );
        assert_eq!(style_resp.updated_count, 0);
        assert!(style_resp.updated_styles.is_empty());
    }
}

fn make_test_png_data_url(width: u32, height: u32) -> String {
    let img = image::RgbaImage::from_pixel(width, height, image::Rgba([40, 110, 200, 255]));
    let mut buf = std::io::Cursor::new(Vec::new());
    image::DynamicImage::ImageRgba8(img)
        .write_to(&mut buf, image::ImageFormat::Png)
        .expect("encode png");
    let b64 = base64::engine::general_purpose::STANDARD.encode(buf.into_inner());
    format!("data:image/png;base64,{}", b64)
}

#[test]
fn upload_left_image_saves_png_updates_db_and_dimensions() {
    let dir = tempfile::tempdir().expect("tempdir");
    let db_file = dir.path().join("TestCountry.db");
    let db_str = db_file.to_string_lossy().to_string();
    let conn = crate::db_utils::init::init_db(&db_str).expect("init db");

    conn.execute(
        "INSERT INTO stamps (country, series, year, sg_number, image_path) VALUES (?1, ?2, ?3, ?4, ?5)",
        params!["TestCountry", "Classic", 1950, "42", ""],
    )
    .expect("insert stamp");
    let rowid = conn.last_insert_rowid();

    let resp = upload_left_image(
        &conn,
        &db_str,
        "TestCountry",
        UploadLeftImageRequest {
            rowid,
            upload_data_url: Some(make_test_png_data_url(6, 9)),
            upload_filename: Some("dropped_stamp.png".to_string()),
            image_url: None,
            source_image_path: None,
        },
    );
    assert!(resp.ok, "upload_left_image failed: {}", resp.message);
    let updated = resp.updated_left.expect("updated_left should be returned");
    assert!(updated.image_path.starts_with("images/left_42_"));
    assert!(updated.image_path.ends_with(".png"));
    assert!(std::path::Path::new(&updated.image_abs).is_file());

    let (w, h): (i64, i64) = conn
        .query_row(
            "SELECT COALESCE(image_width_px, 0), COALESCE(image_height_px, 0) FROM stamps WHERE rowid = ?1",
            params![rowid],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .expect("read dimensions");
    assert_eq!((w, h), (6, 9));
}

#[test]
fn upload_right_image_persists_carries_over_on_add_and_match_without_overwriting_existing() {
    let dir = tempfile::tempdir().expect("tempdir");
    let db_file = dir.path().join("TestCountry.db");
    let db_str = db_file.to_string_lossy().to_string();
    let conn = crate::db_utils::init::init_db(&db_str).expect("init db");

    // Two base stamps: row 1 has no image, row 2 already has a real image
    conn.execute(
        "INSERT INTO stamps (country, series, year, sg_number, image_path, uniq_key) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params!["TestCountry", "Birds", 1961, "10", "", "testcountry|birds|10"],
    )
    .expect("insert imageless stamp");
    let imageless_rowid = conn.last_insert_rowid();

    conn.execute(
        "INSERT INTO stamps (country, series, year, sg_number, image_path, uniq_key) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params!["TestCountry", "Birds", 1961, "11", "images/existing_base.png", "testcountry|birds|11"],
    )
    .expect("insert stamp with image");
    let imaged_rowid = conn.last_insert_rowid();

    // Three Colnect candidates
    for (cid, sg) in [("C100", "10"), ("C101", "11"), ("C102", "12")] {
        conn.execute(
            "INSERT INTO colnect_stamps (colnect_id, sg_number, issued_on, series, name, country)
             VALUES (?1, ?2, '1961-05-01', 'Birds', 'Robin', 'TestCountry')",
            params![cid, sg],
        )
        .expect("insert candidate");
    }

    let loaded = load_right_candidates(&conn, &db_str, "TestCountry").expect("load candidates");
    let mut right_map: HashMap<String, RightCandidate> = loaded
        .into_iter()
        .map(|c| (c.colnect_id.clone(), c))
        .collect();

    // Upload dropped image to all 3 candidates
    for cid in ["C100", "C101", "C102"] {
        let up = upload_right_image(
            &conn,
            &db_str,
            "TestCountry",
            UploadRightImageRequest {
                colnect_id: cid.to_string(),
                upload_data_url: Some(make_test_png_data_url(4, 5)),
                upload_filename: Some("cand.png".to_string()),
                image_url: None,
                source_image_path: None,
            },
            &mut right_map,
        );
        assert!(up.ok, "upload_right_image({}) failed: {}", cid, up.message);
        assert!(up.image_path.starts_with("images/colnect_"));
        assert!(std::path::Path::new(&up.image_abs).is_file());
    }

    // Verify reload from DB preserves own_image_path and prioritizes it over stamps fallback
    let reloaded = load_right_candidates(&conn, &db_str, "TestCountry").expect("reload candidates");
    let c101 = reloaded
        .iter()
        .find(|c| c.colnect_id == "C101")
        .expect("C101 present");
    assert!(
        c101.own_image_path.starts_with("images/colnect_c101_"),
        "expected own_image_path on C101, got {}",
        c101.own_image_path
    );
    assert_eq!(c101.image_path, c101.own_image_path);

    // apply_matches: C100 -> imageless_rowid SHOULD carry over image; C101 -> imaged_rowid MUST keep existing base image
    let c100_path = right_map.get("C100").expect("C100").own_image_path.clone();
    let applied = apply_matches(
        &conn,
        &db_str,
        "TestCountry",
        vec![
            SelectedMatch {
                left_rowid: imageless_rowid,
                colnect_id: "C100".to_string(),
                selected_catalog_code: None,
                selected_catalog_type: None,
                width: None,
                height: None,
            },
            SelectedMatch {
                left_rowid: imaged_rowid,
                colnect_id: "C101".to_string(),
                selected_catalog_code: None,
                selected_catalog_type: None,
                width: None,
                height: None,
            },
        ],
        FieldSelection {
            update_colnect_metadata: true,
            ..Default::default()
        },
        &right_map,
    );
    assert_eq!(applied.updated_rows, 2);
    assert!(applied.errors.is_empty());

    let row1_img: String = conn
        .query_row(
            "SELECT COALESCE(image_path, '') FROM stamps WHERE rowid = ?1",
            params![imageless_rowid],
            |r| r.get(0),
        )
        .expect("read row1 img");
    assert_eq!(row1_img, c100_path);

    let row2_img: String = conn
        .query_row(
            "SELECT COALESCE(image_path, '') FROM stamps WHERE rowid = ?1",
            params![imaged_rowid],
            |r| r.get(0),
        )
        .expect("read row2 img");
    assert_eq!(row2_img, "images/existing_base.png");

    // add_colnect_stamp with candidate_image mode carries over C102's dropped image
    let c102_path = right_map.get("C102").expect("C102").own_image_path.clone();
    let added = add_colnect_stamp_to_stamps(
        &conn,
        &db_str,
        "TestCountry",
        AddColnectStampRequest {
            colnect_id: "C102".to_string(),
            source_left_rowid: Some(imaged_rowid),
            target_sg_number: Some("12".to_string()),
            target_year: Some(1961),
            target_series: Some("Birds".to_string()),
            associate_image: true,
            image_mode: Some("candidate_image".to_string()),
            upload_data_url: None,
            upload_filename: None,
        },
    );
    assert!(added.ok, "add_colnect_stamp failed: {}", added.message);
    let added_left = added.added_left.expect("added_left returned");
    assert_eq!(added_left.image_path, c102_path);
}

#[test]
fn upload_image_cross_panel_reuse_and_security_guards() {
    let dir = tempfile::tempdir().expect("tempdir");
    let db_file = dir.path().join("TestCountry.db");
    let db_str = db_file.to_string_lossy().to_string();
    let conn = crate::db_utils::init::init_db(&db_str).expect("init db");

    conn.execute(
        "INSERT INTO stamps (country, series, year, sg_number, image_path) VALUES (?1, ?2, ?3, ?4, ?5)",
        params!["TestCountry", "Ships", 1970, "7", ""],
    )
    .expect("insert stamp");
    let rowid = conn.last_insert_rowid();

    conn.execute(
        "INSERT INTO colnect_stamps (colnect_id, sg_number, issued_on, series, name, country)
         VALUES ('C777', '7', '1970-01-01', 'Ships', 'Sloop', 'TestCountry')",
        [],
    )
    .expect("insert candidate");

    // Seed an uploaded image on Left first
    let left_up = upload_left_image(
        &conn,
        &db_str,
        "TestCountry",
        UploadLeftImageRequest {
            rowid,
            upload_data_url: Some(make_test_png_data_url(3, 3)),
            upload_filename: Some("sloop.png".to_string()),
            image_url: None,
            source_image_path: None,
        },
    );
    assert!(left_up.ok);
    let rel = left_up.updated_left.expect("updated_left").image_path;

    // Reuse Left's image on Right via source_image_path (cross-panel drag)
    let mut right_map = HashMap::new();
    let right_copy = upload_right_image(
        &conn,
        &db_str,
        "TestCountry",
        UploadRightImageRequest {
            colnect_id: "C777".to_string(),
            upload_data_url: None,
            upload_filename: None,
            image_url: None,
            source_image_path: Some(rel.clone()),
        },
        &mut right_map,
    );
    assert!(
        right_copy.ok,
        "cross-panel reuse failed: {}",
        right_copy.message
    );
    assert_eq!(right_copy.image_path, rel);

    // Reject path traversal in source_image_path
    let bad_path = upload_left_image(
        &conn,
        &db_str,
        "TestCountry",
        UploadLeftImageRequest {
            rowid,
            upload_data_url: None,
            upload_filename: None,
            image_url: None,
            source_image_path: Some("images/../../config.toml".to_string()),
        },
    );
    assert!(!bad_path.ok, "path traversal must be rejected");

    // Reject SSRF / unsafe URL schemes
    for bad_url in [
        "file:///etc/passwd",
        "http://localhost/stamp.png",
        "http://127.0.0.1:8080/stamp.png",
        "http://192.168.1.10/stamp.png",
        "http://169.254.169.254/latest/meta-data/",
        "http://[::1]/stamp.png",
        "javascript:alert(1)",
    ] {
        assert!(
            validate_remote_image_url(bad_url).is_err(),
            "expected unsafe URL to be rejected: {}",
            bad_url
        );
    }
    assert!(validate_remote_image_url("https://i.colnect.net/b/1234/5678.jpg").is_ok());
}

#[tokio::test]
async fn fetch_remote_image_on_worker_thread_does_not_panic_inside_tokio_runtime() {
    // Regression test: previously reqwest::blocking::Client dropped a nested
    // Tokio runtime inside an async context and panicked on shutdown.
    // Using a blocked loopback URL verifies the worker thread builds, rejects
    // the private destination before connecting, and tears down cleanly inside #[tokio::test].
    let res = fetch_remote_image_bytes_on_worker_thread("http://127.0.0.1:1/test.png".to_string());
    assert!(
        res.is_err(),
        "blocked local URL should return Err cleanly without panicking"
    );
    let mapped_res =
        fetch_remote_image_bytes_on_worker_thread("http://[::ffff:127.0.0.1]/test.png".to_string());
    assert!(
        mapped_res.is_err(),
        "IPv4-mapped IPv6 loopback URL should be rejected cleanly without panicking"
    );
}

#[test]
fn ssrf_guards_reject_ipv4_mapped_ipv6_and_private_resolved_addresses() {
    use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};

    // IPv4-mapped IPv6 and IPv4-compatible IPv6 loopback/private/link-local addresses must be rejected
    for addr_str in [
        "::ffff:127.0.0.1",
        "::ffff:10.0.0.1",
        "::ffff:192.168.1.10",
        "::ffff:169.254.169.254",
        "::ffff:100.64.0.1",
        "::ffff:198.18.0.1",
        "::1",
        "::",
        "0.0.0.1",
        "::ffff:0.0.0.1",
        "::127.0.0.1",
        "2001:db8::1",
        "fe80::1",
        "fc00::1",
    ] {
        let ip: IpAddr = addr_str.parse().expect("valid ip literal");
        assert!(
            is_disallowed_ip(ip),
            "expected IP to be disallowed: {}",
            addr_str
        );
    }

    // Public IPv4 / IPv6 addresses should be allowed
    assert!(!is_disallowed_ip(IpAddr::V4(Ipv4Addr::new(
        93, 184, 216, 34
    ))));
    assert!(!is_disallowed_ip(IpAddr::V6(
        "2606:2800:220:1:248:1893:25c8:1946"
            .parse::<Ipv6Addr>()
            .expect("valid public v6")
    )));

    // URL validation must reject IPv4-mapped IPv6 URLs immediately
    for bad_url in [
        "http://[::ffff:127.0.0.1]/stamp.png",
        "http://[::ffff:10.0.0.1]/stamp.png",
        "http://[::ffff:169.254.169.254]/latest/meta-data/",
        "http://[::127.0.0.1]/stamp.png",
    ] {
        assert!(
            validate_remote_image_url(bad_url).is_err(),
            "expected IPv4-mapped IPv6 URL to be rejected: {}",
            bad_url
        );
    }

    // Resolved DNS address list validation must reject empty lists or any private/mapped IP
    let public_addr = SocketAddr::new(IpAddr::V4(Ipv4Addr::new(93, 184, 216, 34)), 443);
    let loopback_addr = SocketAddr::new(IpAddr::V4(Ipv4Addr::new(127, 0, 0, 1)), 443);
    let mapped_loopback = SocketAddr::new(
        IpAddr::V6("::ffff:127.0.0.1".parse::<Ipv6Addr>().expect("v6")),
        443,
    );
    assert!(validate_resolved_remote_addrs(&[]).is_err());
    assert!(validate_resolved_remote_addrs(&[public_addr, loopback_addr]).is_err());
    assert!(validate_resolved_remote_addrs(&[public_addr, mapped_loopback]).is_err());
    assert!(validate_resolved_remote_addrs(&[public_addr]).is_ok());
}

#[test]
fn store_uploaded_image_converts_gif_bmp_and_webp_to_png_for_native_pdf() {
    let dir = tempfile::tempdir().expect("tempdir");
    let db_file = dir.path().join("TestCountry.db");
    let db_str = db_file.to_string_lossy().to_string();

    let img = image::DynamicImage::ImageRgba8(image::RgbaImage::from_pixel(
        8,
        10,
        image::Rgba([30, 120, 210, 255]),
    ));

    for (fmt, name) in [
        (image::ImageFormat::Gif, "sample.gif"),
        (image::ImageFormat::Bmp, "sample.bmp"),
        (image::ImageFormat::WebP, "sample.webp"),
    ] {
        let mut buf = std::io::Cursor::new(Vec::new());
        img.write_to(&mut buf, fmt)
            .unwrap_or_else(|e| panic!("encode {:?} failed: {}", fmt, e));
        let raw_bytes = buf.into_inner();
        let stored = store_uploaded_image_bytes(
            &db_str,
            "TestCountry",
            "left",
            "conv",
            &raw_bytes,
            Some(name),
        )
        .unwrap_or_else(|e| panic!("store {:?} failed: {}", fmt, e));

        assert!(
            stored.rel_path.ends_with(".png"),
            "expected {:?} to be converted to .png for Native PDF, got {}",
            fmt,
            stored.rel_path
        );
        assert_eq!((stored.width_px, stored.height_px), (8, 10));

        let saved_abs = album_dir_for_ui(&db_str, "TestCountry").join(&stored.rel_path);
        let saved_bytes = std::fs::read(&saved_abs).expect("read converted png");
        assert_eq!(
            image::guess_format(&saved_bytes).expect("guess converted format"),
            image::ImageFormat::Png,
            "saved file for {:?} must be valid PNG bytes",
            fmt
        );
    }
}

#[test]
fn apply_matches_refreshes_cached_dimensions_when_adopting_candidate_image() {
    let dir = tempfile::tempdir().expect("tempdir");
    let db_file = dir.path().join("TestCountry.db");
    let db_str = db_file.to_string_lossy().to_string();
    let conn = crate::db_utils::init::init_db(&db_str).expect("init db");

    // Base stamp 1 has placeholder image with stale cached dimensions (999 x 888)
    conn.execute(
        "INSERT INTO stamps (country, series, year, sg_number, image_path, image_width_px, image_height_px, uniq_key)
         VALUES ('TestCountry', 'Flowers', 1972, '100', 'images/no_image.png', 999, 888, 'tc|flowers|100')",
        [],
    )
    .expect("insert stamp 1");
    let row_placeholder = conn.last_insert_rowid();

    // Base stamp 2 also has placeholder image with stale dimensions, matched to candidate whose image file is missing on disk
    conn.execute(
        "INSERT INTO stamps (country, series, year, sg_number, image_path, image_width_px, image_height_px, uniq_key)
         VALUES ('TestCountry', 'Flowers', 1972, '101', 'images/no_image.png', 777, 666, 'tc|flowers|101')",
        [],
    )
    .expect("insert stamp 2");
    let row_missing_img = conn.last_insert_rowid();

    // Base stamp 3 already has a real image and dimensions — must NOT be overwritten
    conn.execute(
        "INSERT INTO stamps (country, series, year, sg_number, image_path, image_width_px, image_height_px, uniq_key)
         VALUES ('TestCountry', 'Flowers', 1972, '102', 'images/real_base.png', 320, 480, 'tc|flowers|102')",
        [],
    )
    .expect("insert stamp 3");
    let row_real_img = conn.last_insert_rowid();

    for (cid, sg) in [("C200", "100"), ("C201", "101"), ("C202", "102")] {
        conn.execute(
            "INSERT INTO colnect_stamps (colnect_id, sg_number, issued_on, series, name, country)
             VALUES (?1, ?2, '1972-04-01', 'Flowers', 'Tulip', 'TestCountry')",
            params![cid, sg],
        )
        .expect("insert colnect candidate");
    }

    let loaded = load_right_candidates(&conn, &db_str, "TestCountry").expect("load candidates");
    let mut right_map: HashMap<String, RightCandidate> = loaded
        .into_iter()
        .map(|c| (c.colnect_id.clone(), c))
        .collect();

    // Upload a real 12x18 PNG onto C200 and C202
    for cid in ["C200", "C202"] {
        let up = upload_right_image(
            &conn,
            &db_str,
            "TestCountry",
            UploadRightImageRequest {
                colnect_id: cid.to_string(),
                upload_data_url: Some(make_test_png_data_url(12, 18)),
                upload_filename: Some("tulip.png".to_string()),
                image_url: None,
                source_image_path: None,
            },
            &mut right_map,
        );
        assert!(up.ok, "upload {} failed: {}", cid, up.message);
    }

    // Give C201 a non-existent image path to verify stale dimensions get cleared to NULL
    if let Some(c201) = right_map.get_mut("C201") {
        c201.own_image_path = "images/missing_candidate.png".to_string();
        c201.image_path = "images/missing_candidate.png".to_string();
    }

    let applied = apply_matches(
        &conn,
        &db_str,
        "TestCountry",
        vec![
            SelectedMatch {
                left_rowid: row_placeholder,
                colnect_id: "C200".to_string(),
                selected_catalog_code: None,
                selected_catalog_type: None,
                width: None,
                height: None,
            },
            SelectedMatch {
                left_rowid: row_missing_img,
                colnect_id: "C201".to_string(),
                selected_catalog_code: None,
                selected_catalog_type: None,
                width: None,
                height: None,
            },
            SelectedMatch {
                left_rowid: row_real_img,
                colnect_id: "C202".to_string(),
                selected_catalog_code: None,
                selected_catalog_type: None,
                width: None,
                height: None,
            },
        ],
        FieldSelection {
            update_colnect_metadata: true,
            ..Default::default()
        },
        &right_map,
    );
    assert_eq!(applied.updated_rows, 3);
    assert!(applied.errors.is_empty(), "errors: {:?}", applied.errors);

    // Row 1 adopted C200's 12x18 PNG -> cached dimensions must be refreshed to (12, 18)
    let (w1, h1): (Option<i64>, Option<i64>) = conn
        .query_row(
            "SELECT image_width_px, image_height_px FROM stamps WHERE rowid = ?1",
            params![row_placeholder],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .expect("query row 1 dims");
    assert_eq!((w1, h1), (Some(12), Some(18)));

    // Row 2 adopted missing file -> stale (777, 666) must be cleared to (NULL, NULL)
    let (w2, h2): (Option<i64>, Option<i64>) = conn
        .query_row(
            "SELECT image_width_px, image_height_px FROM stamps WHERE rowid = ?1",
            params![row_missing_img],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .expect("query row 2 dims");
    assert_eq!((w2, h2), (None, None));

    // Row 3 kept its existing real base image -> original (320, 480) preserved
    let (w3, h3): (Option<i64>, Option<i64>) = conn
        .query_row(
            "SELECT image_width_px, image_height_px FROM stamps WHERE rowid = ?1",
            params![row_real_img],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .expect("query row 3 dims");
    assert_eq!((w3, h3), (Some(320), Some(480)));
}

#[test]
fn async_remote_image_upload_rejects_private_url_immediately_and_handles_missing_job() {
    let dir = tempfile::tempdir().expect("tempdir");
    let db_file = dir.path().join("TestCountry.db");
    let db_str = db_file.to_string_lossy().to_string();
    let conn = crate::db_utils::init::init_db(&db_str).expect("init db");

    conn.execute(
        "INSERT INTO stamps (country, series, year, sg_number, image_path) VALUES ('TestCountry', 'S', 1980, '5', '')",
        [],
    )
    .expect("insert stamp");
    let rowid = conn.last_insert_rowid();

    let left_resp = upload_left_image_async_aware(
        &conn,
        &db_str,
        "TestCountry",
        UploadLeftImageRequest {
            rowid,
            upload_data_url: None,
            upload_filename: None,
            image_url: Some("http://[::ffff:127.0.0.1]/bad.png".to_string()),
            source_image_path: None,
        },
    );
    assert!(!left_resp.ok);
    assert!(left_resp.pending.is_none());
    assert!(left_resp.job_id.is_none());

    let mut right_map = HashMap::new();
    let missing_poll = poll_image_upload_status(
        &conn,
        &db_str,
        "TestCountry",
        "nonexistent-job-id",
        &mut right_map,
    );
    assert!(!missing_poll.ok);
    assert!(!missing_poll.pending);
}

#[test]
fn remote_image_job_binds_to_album_finalizes_server_side_and_rejects_superseded_completions() {
    let dir = tempfile::tempdir().expect("tempdir");
    let db_a_file = dir.path().join("AlbumA.db");
    let db_b_file = dir.path().join("AlbumB.db");
    let db_a = db_a_file.to_string_lossy().to_string();
    let db_b = db_b_file.to_string_lossy().to_string();
    let conn_a = crate::db_utils::init::init_db(&db_a).expect("init db A");
    let conn_b = crate::db_utils::init::init_db(&db_b).expect("init db B");

    conn_a
        .execute(
            "INSERT INTO stamps (country, series, year, sg_number, image_path) VALUES ('AlbumA', 'S', 1970, '1', '')",
            [],
        )
        .expect("insert A1");
    let row_a = conn_a.last_insert_rowid();

    conn_b
        .execute(
            "INSERT INTO stamps (country, series, year, sg_number, image_path) VALUES ('AlbumB', 'S', 1970, '1', 'images/keep_b.png')",
            [],
        )
        .expect("insert B1");
    let row_b = conn_b.last_insert_rowid();

    // 1. Server-side finalization: register job for AlbumA and finalize WITHOUT polling first
    let job_a = register_remote_image_upload_job(
        RemoteImageUploadTarget::Left {
            rowid: row_a,
            sg_token: "1".to_string(),
        },
        &db_a,
        "AlbumA",
    )
    .expect("register job_a");

    let stored_a = store_uploaded_image_from_data_url_with_dims(
        &db_a,
        "AlbumA",
        "left",
        "1",
        &make_test_png_data_url(10, 14),
        Some("remote_a.png"),
    )
    .expect("store remote_a");
    finalize_remote_image_job_result(&job_a, Ok(stored_a.clone()));

    // Before any poll occurs, AlbumA's DB row MUST already be attached!
    let (img_before_poll, w_before, h_before): (String, Option<i64>, Option<i64>) = conn_a
        .query_row(
            "SELECT COALESCE(image_path, ''), image_width_px, image_height_px FROM stamps WHERE rowid = ?1",
            params![row_a],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .expect("read AlbumA before poll");
    assert_eq!(img_before_poll, stored_a.rel_path);
    assert_eq!((w_before, h_before), (Some(10), Some(14)));

    // 2. Cross-album poll MUST be rejected and MUST NOT consume job_a or touch AlbumB
    let mut right_map_b = HashMap::new();
    let mismatch = poll_image_upload_status(&conn_b, &db_b, "AlbumB", &job_a, &mut right_map_b);
    assert!(!mismatch.ok);
    assert!(!mismatch.pending);
    assert!(
        mismatch.message.contains("different album"),
        "expected album mismatch error, got: {}",
        mismatch.message
    );
    let img_b: String = conn_b
        .query_row(
            "SELECT COALESCE(image_path, '') FROM stamps WHERE rowid = ?1",
            params![row_b],
            |r| r.get(0),
        )
        .expect("read AlbumB");
    assert_eq!(img_b, "images/keep_b.png");

    // Polling from the originating AlbumA still succeeds cleanly
    let mut right_map_a = HashMap::new();
    let ok_poll = poll_image_upload_status(&conn_a, &db_a, "AlbumA", &job_a, &mut right_map_a);
    assert!(
        ok_poll.ok,
        "originating album poll failed: {}",
        ok_poll.message
    );
    assert!(!ok_poll.pending);
    assert_eq!(
        ok_poll.updated_left.expect("updated_left").image_path,
        stored_a.rel_path
    );

    // 3. Supersession guard: start a slow remote job, then drop a newer local upload before the remote job finishes
    let stale_job = register_remote_image_upload_job(
        RemoteImageUploadTarget::Left {
            rowid: row_a,
            sg_token: "1".to_string(),
        },
        &db_a,
        "AlbumA",
    )
    .expect("register stale_job");

    let newer_sync = upload_left_image(
        &conn_a,
        &db_a,
        "AlbumA",
        UploadLeftImageRequest {
            rowid: row_a,
            upload_data_url: Some(make_test_png_data_url(20, 24)),
            upload_filename: Some("newer_local.png".to_string()),
            image_url: None,
            source_image_path: None,
        },
    );
    assert!(newer_sync.ok);
    let newer_path = newer_sync.updated_left.expect("newer_left").image_path;

    // Now the older remote job finishes with an older file -> must NOT overwrite newer_path and must delete its stale file
    let stale_stored = store_uploaded_image_from_data_url_with_dims(
        &db_a,
        "AlbumA",
        "left",
        "1",
        &make_test_png_data_url(5, 5),
        Some("stale_remote.png"),
    )
    .expect("store stale_remote");
    let stale_abs = album_dir_for_ui(&db_a, "AlbumA").join(&stale_stored.rel_path);
    assert!(stale_abs.is_file());
    finalize_remote_image_job_result(&stale_job, Ok(stale_stored));

    assert!(
        !stale_abs.exists(),
        "superseded remote image file should be cleaned up"
    );
    let (final_img, final_w, final_h): (String, Option<i64>, Option<i64>) = conn_a
        .query_row(
            "SELECT COALESCE(image_path, ''), image_width_px, image_height_px FROM stamps WHERE rowid = ?1",
            params![row_a],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .expect("read final AlbumA");
    assert_eq!(final_img, newer_path);
    assert_eq!((final_w, final_h), (Some(20), Some(24)));

    let stale_poll =
        poll_image_upload_status(&conn_a, &db_a, "AlbumA", &stale_job, &mut right_map_a);
    assert!(!stale_poll.ok);
    assert!(
        stale_poll
            .message
            .to_ascii_lowercase()
            .contains("superseded"),
        "expected superseded message, got: {}",
        stale_poll.message
    );
}
