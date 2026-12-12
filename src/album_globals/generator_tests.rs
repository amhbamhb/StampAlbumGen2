use super::*;
use crate::album_globals::structs::GenericAttrs;

fn rich_stamp() -> Stamp {
    let mut attrs = GenericAttrs::new();
    for (key, value) in [
        ("sg_number", "9"),
        ("catalog_code", "sg"),
        ("denomination", "5R"),
        ("stamps_issued", "42323"),
        (
            "description",
            "Portrait of Isabel II, (facing right) in dark coloured oval within oval banner with wording FRANCO SEIS CUARTOS CORREOS 1851",
        ),
        ("color", "rose"),
        ("mint_condition", "2247"),
        ("used", "280"),
        ("colnect_name", "Queen Isabel II"),
        ("colnect_printing", "Typography"),
        ("colnect_format", "Stamp"),
        ("colnect_emission", "Definitive"),
        ("colnect_paper", "Normal paper"),
        ("colnect_colors", "Black"),
        ("colnect_watermark", "No Watermark"),
        ("colnect_issued_on", "1851-01-01"),
        ("colnect_perforation", "Imperforate"),
    ] {
        attrs.set(key, value);
    }
    Stamp {
        attrs,
        image_path: String::new(),
        image_width_px: None,
        image_height_px: None,
        est_width_mm: Some(21.0),
        est_height_mm: Some(26.0),
    }
}

fn rich_config() -> crate::config::Config {
    toml::from_str(
        r#"
stamp_detail_layout = "separate_rows"
stamp_heading_size = 6.0
text_line_height_mm = 2.6
row_start_es_size = 6.0
row_start_es_spacing = 0.1
image_spacing_mm = 5.0
[colnect]
include_details = true
[colnect.fields]
description = false
printing_type = true
format = true
emission = true
paper = true
colors = true
watermark = true
issued_on = true
"#,
    )
    .expect("test configuration")
}

#[test]
fn colnect_height_uses_the_exact_emitted_text_for_every_layout() {
    let stamp = rich_stamp();
    let mut config = rich_config();
    for mode in ["inline", "separate_rows"] {
        config.stamp_detail_layout = Some(mode.to_string());
        let text = build_stamp_text(&stamp, &config, 24.0, 29.0);
        assert_eq!(text.left, "5R");
        assert_eq!(text.raw_stamps_issued, "42,323");
        assert_eq!(count_albumeasy_text_lines(&text.centre), 15);
        assert!(
            text.centre
                .contains("Printing type: Typography;\\nFormat: Stamp;")
        );
        assert!(text.centre.contains("Paper: Normal paper;"));
        let height = stamp_content_height(&stamp, &config, 24.0, 29.0);
        assert!(
            height > 75.0 && height < 85.0,
            "measured row content: {height}"
        );
        // Spain's 253.7mm usable area accommodates both rich rows, including
        // repeated row-start space, the series header, and a footer buffer.
        assert!(height * 2.0 + 18.0 + 4.0 * 3.83 + 3.0 + 2.0 + 2.2 < 253.7);
    }
    config.stamp_detail_layout = Some("minimal".to_string());
    let minimal = build_stamp_text(&stamp, &config, 24.0, 29.0);
    assert!(!minimal.centre.contains("Typography"));
    assert!(stamp_content_height(&stamp, &config, 24.0, 29.0) < 55.0);
}

#[test]
fn colnect_measurement_respects_hidden_fields_fonts_and_legacy_flags() {
    let mut stamp = rich_stamp();
    let mut config = rich_config();
    let original = stamp_content_height(&stamp, &config, 24.0, 29.0);
    config.include_description = Some(false);
    config.include_color = Some(false);
    config.include_catalog_numbers = Some(false);
    config.include_stamps_issued = Some(false);
    config.include_denomination = Some(false);
    config.include_used = Some(false);
    config.include_mint_unused = Some(false);
    let hidden = build_stamp_text(&stamp, &config, 24.0, 29.0);
    assert!(hidden.left.is_empty());
    assert!(!hidden.centre.contains("Portrait"));
    assert!(!hidden.centre.contains("rose"));
    let compact = stamp_content_height(&stamp, &config, 24.0, 29.0);
    assert!(compact < original);
    for enabled in [false, true] {
        config.stamp_heading_in_row_height = Some(enabled);
        config.pages_vspace_in_row_height = Some(enabled);
        assert_eq!(stamp_content_height(&stamp, &config, 24.0, 29.0), compact);
    }
    config.row_start_es_size = Some(16.0);
    assert!(stamp_content_height(&stamp, &config, 24.0, 29.0) > compact);
    stamp.attrs.set(
        "colnect_paper",
        &"Long metadata with several words ".repeat(30),
    );
    assert!(stamp_content_height(&stamp, &config, 18.0, 100.0) > original);
}

#[test]
fn colnect_description_with_colon_wraps_first_line_evenly() {
    let mut stamp = rich_stamp();
    stamp.attrs.set(
        "colnect_description",
        "These Penny Blues were printed using the same die as the Penny Black (Die I),              but on bluish paper watermarked with a small crown. The four shades came from              two plates: Plate 3 was put to press on 27/2/1841 and finally withdrawn on              December 1849.",
    );
    let config: crate::config::Config = toml::from_str(
        r#"
stamp_detail_layout = "inline"
[colnect]
include_details = true
[colnect.fields]
description = true
printing_type = true
"#,
    )
    .expect("test configuration");
    let text = build_stamp_text(&stamp, &config, 24.0, 29.0);
    let max_line_len = text
        .centre
        .split("\\n")
        .map(|line| line.chars().count())
        .max()
        .unwrap_or(0);
    assert!(
        max_line_len <= 40,
        "Description containing a colon should wrap evenly instead of producing a giant first line; got max {max_line_len} chars in:
{}",
        text.centre
    );
    assert!(text.centre.contains("two plates:"));
    assert!(text.centre.contains("Printing type: Typography"));
}

#[test]
fn preview_stamp_text_for_rowid_matches_config_heading_and_multiline_caption() {
    let dir = tempfile::tempdir().expect("tempdir");
    let db_path = dir.path().join("preview_test.db");
    let conn = crate::db_utils::init_db(&db_path.to_string_lossy()).expect("init db");
    conn.execute(
        "INSERT INTO stamps (
            year, series, sg_number, type, denomination, color, description,
            stamps_issued, mint_condition, unused, image_path, catalog_code,
            colnect_name, colnect_width, colnect_height, colnect_printing, colnect_format,
            colnect_emission, colnect_paper, colnect_colors, watermark
        ) VALUES (
            1970, '1970 New Civil Law', '1104', 'Stamp', '25C', 'multicoloured',
            'Professor E. M. Meijers (author of Burgerlijk Wetboek).',
            '30334500', '0.29', '0.29', 'images/934.jpg', 'SG',
            'Professor E. M. Meijers', '36', '25', 'Photogravure', 'Stamp',
            'Commemorative', 'phosphorescent paper', 'Multicolor', 'No Watermark'
        )",
        [],
    )
    .expect("insert stamp");
    let rowid = conn.last_insert_rowid();
    let cfg = rich_config();
    let preview = preview_stamp_text_for_rowid_with_config(&conn, rowid, "Netherlands", &cfg)
        .expect("preview should succeed");
    assert_eq!(preview.left, "25C");
    assert!(preview.right.contains("0.29"));
    assert!(preview.centre.contains("30,334,500"));
    assert!(preview.centre.contains("Printing type: Photogravure;"));
    assert!(preview.centre.contains("Paper: phosphorescent paper;"));
    assert!(preview.centre.contains("multicoloured"));
    assert!(preview.heading.contains("1104"));
    assert!((preview.est_width_mm - 36.0).abs() < 1e-6);
    assert!((preview.est_height_mm - 25.0).abs() < 1e-6);
    assert!(preview.usable_page_width_mm > 150.0);
    assert!(preview.usable_page_height_mm > 200.0);
}

#[test]
fn oversized_rotated_stamp_on_fresh_page_never_forces_blank_page() {
    // Reproduces Berlin 1950 rotated Definitives: each rotated pane needs 262.08 mm > 253.70 mm
    // usable height; when the current page is empty, we must NOT insert an extra blank page.
    assert!(!should_force_new_page_before_header(0, 0.0, 262.08, 253.70));
    // Once a page already has a row or consumed height, overflowing SHOULD start a new page.
    assert!(should_force_new_page_before_header(
        1, 150.0, 262.08, 253.70
    ));
    assert!(should_force_new_page_before_header(1, 200.0, 80.0, 253.70));
    // Fitting cleanly on a partially filled page stays on the same page.
    assert!(!should_force_new_page_before_header(1, 100.0, 80.0, 253.70));
}

#[test]
fn preview_stamp_draft_with_config_applies_per_stamp_field_visibility_overrides() {
    let dir = tempfile::tempdir().expect("tempdir");
    let db_path = dir.path().join("draft_preview_test.db");
    let conn = crate::db_utils::init_db(&db_path.to_string_lossy()).expect("init db");
    let cfg = rich_config();

    let mut req = StampDraftPreviewRequest {
        sg_number: "1104".to_string(),
        catalog_code: "sg".to_string(),
        year: 1970,
        series: "New Civil Law".to_string(),
        description: "Professor E. M. Meijers".to_string(),
        watermark: "Crown".to_string(),
        perforation: "14x13.5".to_string(),
        colnect_name: "Meijers Portrait".to_string(),
        colnect_paper: "phosphorescent paper".to_string(),
        colnect_printing: "Photogravure".to_string(),
        colnect_print_run: "30334500".to_string(),
        colnect_width: "36".to_string(),
        colnect_height: "25".to_string(),
        ..Default::default()
    };

    let base_preview =
        preview_stamp_draft_with_config(&conn, "Netherlands", &cfg, &req).expect("base preview");
    assert!(
        base_preview
            .series_header_lines
            .iter()
            .any(|l| l.contains("New Civil Law"))
    );
    assert!(
        base_preview
            .series_header_lines
            .iter()
            .any(|l| l.contains("Watermark: Crown"))
    );
    assert!(base_preview.heading.contains("1104"));
    assert!(base_preview.centre.contains("Paper: phosphorescent paper"));
    assert!(base_preview.centre.contains("30,334,500"));
    assert_eq!(base_preview.override_count, 0);

    // Now disable series title, watermark, catalog_numbers, paper, and stamps_issued for this stamp
    req.field_visibility.insert("series".to_string(), false);
    req.field_visibility.insert("watermark".to_string(), false);
    req.field_visibility
        .insert("catalog_numbers".to_string(), false);
    req.field_visibility
        .insert("colnect.paper".to_string(), false);
    req.field_visibility
        .insert("stamps_issued".to_string(), false);

    let hidden_preview =
        preview_stamp_draft_with_config(&conn, "Netherlands", &cfg, &req).expect("hidden preview");
    assert!(
        !hidden_preview
            .series_header_lines
            .iter()
            .any(|l| l.contains("New Civil Law"))
    );
    assert!(
        !hidden_preview
            .series_header_lines
            .iter()
            .any(|l| l.contains("Watermark:"))
    );
    assert!(!hidden_preview.heading.contains("1104"));
    assert!(!hidden_preview.centre.contains("phosphorescent paper"));
    assert!(!hidden_preview.centre.contains("30,334,500"));
    assert!(
        hidden_preview
            .centre
            .contains("Printing type: Photogravure")
    );
    assert_eq!(hidden_preview.override_count, 5);
}

#[test]
fn minimal_layout_honors_explicitly_enabled_colnect_fields() {
    let mut cfg = rich_config();
    cfg.stamp_detail_layout = Some("minimal".to_string());
    let mut stamp = rich_stamp();
    // Without per-stamp override, minimal layout keeps centre empty of Colnect details
    let base = build_stamp_text(&stamp, &cfg, 40.0, 30.0);
    assert!(
        !base.centre.contains("Paper:"),
        "minimal layout without overrides should omit Colnect details: {}",
        base.centre
    );
    // Explicitly enabling colnect.paper via field_visibility MUST print Paper even in minimal layout
    stamp.attrs.set(
        "native_style_json",
        r#"{"field_visibility":{"colnect.paper":true}}"#,
    );
    let overridden = build_stamp_text(&stamp, &cfg, 40.0, 30.0);
    assert!(
        overridden.centre.contains("Paper: Normal paper"),
        "explicitly enabled Colnect field must appear in minimal layout, got: {}",
        overridden.centre
    );
    assert!(
        !overridden.centre.contains("Printing type:"),
        "non-overridden Colnect fields must remain suppressed in minimal layout"
    );
}

#[test]
fn draft_preview_matches_saved_field_precedence_rotation_series_header_and_stamp_name_toggle() {
    let dir = tempfile::tempdir().expect("tempdir");
    let db_path = dir.path().join("draft_parity_test.db");
    let conn = crate::db_utils::init_db(&db_path.to_string_lossy()).expect("init db");
    let cfg = rich_config();

    // Seed Colnect reference table row
    conn.execute(
        "INSERT INTO colnect_stamps (colnect_id, sg_number, paper, themes, country, colnect_link, is_deleted, is_processed)
         VALUES ('cid-2', '200', 'Chalky Ref Paper', 'Ref Theme', 'Ref Country', 'https://colnect.example/2', 0, 0)",
        [],
    )
    .expect("insert colnect ref");

    // Stamp 1 (first in series): sets series watermark and hides series title via visibility override
    conn.execute(
        r#"INSERT INTO stamps (year, series, sg_number, watermark, description, image_path, native_style_json, uniq_key)
         VALUES (1960, 'Shared Series', '100', 'First Watermark', 'Stamp 1', 'images/100.jpg', '{"field_visibility":{"series":false}}', 'nl|1960|100')"#,
        [],
    )
    .expect("insert stamp 1");

    // Stamp 2 (second in series): rotated 90 deg (tall narrow 20x60 -> wide 60x20) + box_size_adjust +10mm
    conn.execute(
        r#"INSERT INTO stamps (year, series, sg_number, watermark, description, image_path, colnect_id, colnect_name, colnect_paper, colnect_width, colnect_height, native_style_json, uniq_key)
         VALUES (1960, 'Shared Series', '200', 'Second Watermark', 'Stamp 2', 'images/200.jpg', 'cid-2', 'Long Commemorative Heading Name For Wrapping Check', 'Stored Paper', '20', '60', '{"image_rotation_deg":90,"box_size_adjust_mm":10}', 'nl|1960|200')"#,
        [],
    )
    .expect("insert stamp 2");
    let row2 = conn.last_insert_rowid();

    // Draft edits stamp 2: clears colnect_paper (should restore from colnect_stamps ref!),
    // types context="Draft Unread Theme" (loader does not read context as colnect_themes, so Ref Theme wins),
    // and keeps series title enabled on stamp 2 (but stamp 1 has series=false + First Watermark!).
    let mut req = StampDraftPreviewRequest {
        rowid: Some(row2),
        sg_number: "200".to_string(),
        catalog_code: "sg".to_string(),
        year: 1960,
        series: "Shared Series".to_string(),
        description: "Stamp 2".to_string(),
        watermark: "Edited Second Watermark".to_string(),
        context: "Draft Unread Theme".to_string(),
        colnect_id: Some("cid-2".to_string()),
        colnect_name: "Long Commemorative Heading Name For Wrapping Check".to_string(),
        colnect_paper: String::new(),
        colnect_width: "20".to_string(),
        colnect_height: "60".to_string(),
        ..Default::default()
    };

    let pv = preview_stamp_draft_with_config(&conn, "Netherlands", &cfg, &req).expect("preview");
    // 1. Saved-field precedence: blank colnect_paper is restored from colnect_stamps ref table
    assert!(
        pv.centre.contains("Paper: Chalky Ref Paper"),
        "clearing colnect_paper should fall back to Colnect ref table, got: {}",
        pv.centre
    );
    assert!(
        !pv.centre.contains("Draft Unread Theme"),
        "draft context should not bypass saved-field loader rules, got: {}",
        pv.centre
    );
    // 2. Series-header rules: uses Stamp 1 watermark and Stamp 1 series=false override
    assert!(
        pv.series_header_lines
            .iter()
            .any(|l| l.contains("Watermark: First Watermark")),
        "series header should use first stamp watermark, got: {:?}",
        pv.series_header_lines
    );
    assert!(
        !pv.series_header_lines
            .iter()
            .any(|l| l.contains("Shared Series")),
        "series header should merge first stamp series=false override, got: {:?}",
        pv.series_header_lines
    );
    // 3. Rotation + box adjust widening (20x60 rotated -> 60w + 10mm = 70mm+ vs 20mm unrotated) produces fewer heading line breaks
    let rotated_lines = pv.heading.lines().count();
    conn.execute(
        "UPDATE stamps SET native_style_json = '' WHERE rowid = ?1",
        [row2],
    )
    .expect("clear style");
    let unrotated_pv = preview_stamp_draft_with_config(&conn, "Netherlands", &cfg, &req)
        .expect("unrotated preview");
    assert!(
        rotated_lines < unrotated_pv.heading.lines().count(),
        "rotated+expanded preview ({} lines) should wrap wider than narrow unrotated ({} lines)",
        rotated_lines,
        unrotated_pv.heading.lines().count()
    );

    // 4. Separate stamp_name toggle hides heading name cleanly even when colnect.name defaults to false
    assert!(
        unrotated_pv.heading.contains("Commemorative"),
        "stamp_name defaults true so heading includes colnect_name"
    );
    assert_eq!(unrotated_pv.config_defaults.get("stamp_name"), Some(&true));
    req.field_visibility.insert("stamp_name".to_string(), false);
    let hidden_name_pv = preview_stamp_draft_with_config(&conn, "Netherlands", &cfg, &req)
        .expect("hidden name preview");
    assert!(
        !hidden_name_pv.heading.contains("Commemorative"),
        "setting stamp_name=false must hide colnect_name in heading, got: {}",
        hidden_name_pv.heading
    );
}

#[test]
fn draft_preview_sorts_series_stamps_before_selecting_header_metadata() {
    let dir = tempfile::tempdir().expect("tempdir");
    let db_path = dir.path().join("draft_sort_order_test.db");
    let conn = crate::db_utils::init_db(&db_path.to_string_lossy()).expect("init db");
    let mut cfg = rich_config();
    cfg.stamp_sort_order = Some("year_series_catalog".to_string());

    // Insert higher catalog number FIRST in SQLite row order
    conn.execute(
        r#"INSERT INTO stamps (year, series, sg_number, watermark, description, image_path, native_style_json, uniq_key)
         VALUES (1965, 'Out Of Order Series', '20', 'Late Stamp Watermark', 'Stamp 20', 'images/20.jpg', '', 'nl|1965|20')"#,
        [],
    )
    .expect("insert stamp 20");
    let row_20 = conn.last_insert_rowid();

    // Insert lower catalog number SECOND in SQLite row order (should sort FIRST!)
    conn.execute(
        r#"INSERT INTO stamps (year, series, sg_number, watermark, description, image_path, native_style_json, uniq_key)
         VALUES (1965, 'Out Of Order Series', '5', 'First Sorted Watermark', 'Stamp 5', 'images/5.jpg', '{"field_visibility":{"date":false}}', 'nl|1965|5')"#,
        [],
    )
    .expect("insert stamp 5");

    let req = StampDraftPreviewRequest {
        rowid: Some(row_20),
        sg_number: "20".to_string(),
        catalog_code: "sg".to_string(),
        year: 1965,
        series: "Out Of Order Series".to_string(),
        description: "Stamp 20 edited".to_string(),
        watermark: "Late Stamp Watermark".to_string(),
        ..Default::default()
    };

    let pv = preview_stamp_draft_with_config(&conn, "Netherlands", &cfg, &req).expect("preview");
    assert!(
        pv.series_header_lines
            .iter()
            .any(|l| l.contains("Watermark: First Sorted Watermark")),
        "sorted-first stamp (SG 5) watermark must drive series header, got: {:?}",
        pv.series_header_lines
    );
    assert!(
        !pv.series_header_lines
            .iter()
            .any(|l| l.contains("Late Stamp Watermark")),
        "later catalog stamp (SG 20) watermark must not win over sorted-first SG 5, got: {:?}",
        pv.series_header_lines
    );
    assert!(
        !pv.series_header_lines.iter().any(|l| l.contains("1965")),
        "series header visibility from SG 5 (date=false) must apply, got: {:?}",
        pv.series_header_lines
    );
}

#[test]
fn score_caption_respects_accuracy_visibility_toggle() {
    let cfg: crate::config::Config = toml::from_str(
        r#"
stamp_detail_layout = "separate_rows"
[colnect]
include_details = true
[colnect.fields]
score = true
accuracy = true
"#,
    )
    .expect("score/accuracy test config");
    let mut stamp = rich_stamp();
    stamp.attrs.set("colnect_score", "88.5");
    stamp.attrs.set("colnect_accuracy", "Very High");

    let both_on = build_stamp_text(&stamp, &cfg, 40.0, 30.0);
    assert!(
        both_on.centre.contains("Score: 88.5 (Accuracy: Very High)"),
        "Score should include Accuracy when both are enabled, got: {}",
        both_on.centre
    );

    stamp.attrs.set(
        "native_style_json",
        r#"{"field_visibility":{"colnect.accuracy":false}}"#,
    );
    let accuracy_hidden = build_stamp_text(&stamp, &cfg, 40.0, 30.0);
    assert!(
        accuracy_hidden.centre.contains("Score: 88.5"),
        "Score should still print when only Accuracy is hidden, got: {}",
        accuracy_hidden.centre
    );
    assert!(
        !accuracy_hidden.centre.contains("Accuracy"),
        "Hiding colnect.accuracy must omit Accuracy from Score caption too, got: {}",
        accuracy_hidden.centre
    );
}

#[test]
fn minimal_layout_honors_explicit_description_and_color_overrides() {
    let mut cfg = rich_config();
    cfg.stamp_detail_layout = Some("minimal".to_string());
    let minimal_defaults = crate::native_pdf::stamp_style::config_field_visibility_defaults(&cfg);
    assert_eq!(minimal_defaults.get("description"), Some(&false));
    assert_eq!(minimal_defaults.get("color"), Some(&false));
    let mut stamp = rich_stamp();

    let base = build_stamp_text(&stamp, &cfg, 40.0, 30.0);
    assert!(
        !base.centre.contains("Isabel II") && !base.centre.contains("rose"),
        "minimal layout without explicit overrides must suppress description and color, got: {}",
        base.centre
    );

    stamp.attrs.set(
        "native_style_json",
        r#"{"field_visibility":{"description":true,"color":true}}"#,
    );
    let overridden = build_stamp_text(&stamp, &cfg, 40.0, 30.0);
    assert!(
        overridden.centre.contains("Isabel II"),
        "explicit description=true override must print in minimal layout, got: {}",
        overridden.centre
    );
    assert!(
        overridden.centre.contains("rose"),
        "explicit color=true override must print in minimal layout, got: {}",
        overridden.centre
    );
}

#[test]
fn face_value_caption_respects_currency_visibility_toggle() {
    let cfg: crate::config::Config = toml::from_str(
        r#"
stamp_detail_layout = "separate_rows"
[colnect]
include_details = true
[colnect.fields]
face_value = true
currency = true
"#,
    )
    .expect("face_value/currency test config");
    let mut stamp = rich_stamp();
    stamp.attrs.set("colnect_face_value", "50");
    stamp.attrs.set("colnect_currency", "Pfennig");

    let both_on = build_stamp_text(&stamp, &cfg, 40.0, 30.0);
    assert!(
        both_on.centre.contains("Face value: 50 Pfennig"),
        "Face value should include currency when both are enabled, got: {}",
        both_on.centre
    );

    stamp.attrs.set(
        "native_style_json",
        r#"{"field_visibility":{"colnect.currency":false}}"#,
    );
    let currency_hidden = build_stamp_text(&stamp, &cfg, 40.0, 30.0);
    assert!(
        currency_hidden.centre.contains("Face value: 50"),
        "Face value should still print when only currency is hidden, got: {}",
        currency_hidden.centre
    );
    assert!(
        !currency_hidden.centre.contains("Pfennig"),
        "Hiding colnect.currency must omit currency from Face value caption too, got: {}",
        currency_hidden.centre
    );
}

#[test]
fn draft_preview_applies_series_header_template_and_keeps_heading_fields_without_catalog_number() {
    let dir = tempfile::tempdir().expect("tempdir");
    let db_path = dir.path().join("template_and_heading.db");
    let conn = crate::db_utils::init_db(&db_path.to_string_lossy()).expect("init db");
    let cfg: crate::config::Config = toml::from_str(
        r#"
stamp_detail_layout = "separate_rows"
series_page_text_centre_format_enabled = true
series_page_text_centre_format = 'PAGE_TEXT_CENTRE (HB 9 "Series: {}" 1.0)'
"#,
    )
    .expect("template test config");

    let mut req = StampDraftPreviewRequest {
        sg_number: "10".to_string(),
        catalog_code: "sg".to_string(),
        year: 1970,
        series: "Royal Issue".to_string(),
        perforation: "14 x 13.5".to_string(),
        colnect_name: "Crown Portrait".to_string(),
        ..Default::default()
    };
    req.field_visibility
        .insert("catalog_numbers".to_string(), false);

    let pv = preview_stamp_draft_with_config(&conn, "Netherlands", &cfg, &req).expect("preview");
    assert!(
        pv.series_header_lines
            .iter()
            .any(|l| l == "Series: Royal Issue"),
        "preview must apply configured series header template, got: {:?}",
        pv.series_header_lines
    );
    assert!(
        !pv.heading.contains("10"),
        "catalog_numbers=false must suppress catalog number line, got: {}",
        pv.heading
    );
    assert!(
        pv.heading.contains("Crown Portrait"),
        "stamp_name must remain visible when catalog_numbers=false, got: {}",
        pv.heading
    );
    let heading_flat = pv.heading.split_whitespace().collect::<Vec<_>>().join(" ");
    assert!(
        heading_flat.contains("Perforation: 14 x 13.5"),
        "perforation must remain visible when catalog_numbers=false, got: {}",
        pv.heading
    );

    // Also verify emit_stamp emits STAMP_HEADING_VA when sh_label is empty but stamp_name/perforation are present
    let mut emitted = Vec::new();
    let ctx = crate::album_globals::generator_new::emit::EmitContext {
        emit_width: 35.0,
        emit_height: 40.0,
        image_path: "images/10.jpg",
        left: "",
        centre: "",
        right: "",
        sh_font: "HN",
        sh_size: 6,
        sh_label: "",
        sgnum: "10",
        stamp_name: Some("Crown Portrait"),
        perforation: Some("14 x 13.5"),
        include_perforation: true,
    };
    crate::album_globals::generator_new::emit::emit_stamp(&mut emitted, true, &ctx)
        .expect("emit stamp");
    let emitted_str = String::from_utf8(emitted).expect("utf8");
    let emitted_flat = emitted_str
        .replace("\\n", " ")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    assert!(
        emitted_str.contains("STAMP_HEADING_VA")
            && emitted_flat.contains("Crown Portrait")
            && emitted_flat.contains("Perforation: 14 x 13.5"),
        "emit_stamp must still emit heading for stamp_name and perforation when catalog label is suppressed: {}",
        emitted_str
    );
}

#[test]
fn native_stamp_text_policy_defers_wrapping_and_measures_expanded_width() {
    use crate::native_pdf::stamp_text::{ExpandedWidthLimit, StampTextPolicy, TextWidthPolicy};

    let mut attrs = GenericAttrs::new();
    for (k, v) in [
        ("sg_number", "989R"),
        ("catalog_code", "sw"),
        ("stamps_issued", "16500000"),
        ("color", "blue/black"),
        ("mint_condition", "0.29"),
        ("used", "0.29"),
        ("colnect_name", "Quotation of Thorbecke, J.R. - Coil"),
        ("colnect_catalog_codes", "Mi: NL 989R | NVP: NL 1009R"),
        (
            "colnect_page_url",
            "https://colnect.com/stamps/stamp/496634",
        ),
        (
            "colnect_description",
            "Black number on the back. Note that the control number may not remain on used stamps after soaking.",
        ),
        ("colnect_printing", "Photogravure"),
    ] {
        attrs.set(k, v);
    }
    let stamp = Stamp {
        attrs,
        image_path: "images/989.jpg".to_string(),
        image_width_px: None,
        image_height_px: None,
        est_width_mm: Some(36.0),
        est_height_mm: Some(25.0),
    };
    let config: crate::config::Config = toml::from_str(
        r#"
row_start_es_font = "HN"
row_start_es_size = 6.0
stamp_heading_font = "HN"
stamp_heading_size = 6.0
stamp_caption_max_width_mm = 45.0
include_denomination = false
[colnect]
include_details = true
[colnect.fields]
name = true
catalog_codes = true
colnect_link = true
description = true
printing_type = true
"#,
    )
    .expect("thorbecke config");

    let policy_100 = StampTextPolicy::new(
        TextWidthPolicy::WrapToFrame,
        ExpandedWidthLimit::new("percent", 100.0).expect("100%"),
        0.0,
        0.0,
        3.0,
    )
    .expect("wrap policy");
    let policy_140 = StampTextPolicy::new(
        TextWidthPolicy::ExpandFootprint,
        ExpandedWidthLimit::new("percent", 140.0).expect("140%"),
        0.0,
        0.0,
        3.0,
    )
    .expect("expand policy");

    // Emitted caption under StampTextPolicy keeps each logical field unbroken so Native PDF
    // wraps using exact AFM metrics against policy.wrap_width_mm(emit_width).
    let emitted = build_stamp_text_with_policy(&stamp, &config, 39.0, 28.0, Some(&policy_140));
    assert!(
        emitted
            .centre
            .contains("Name: Quotation of Thorbecke, J.R. - Coil;"),
        "Name line must not be prematurely split under StampTextPolicy:\n{}",
        emitted.centre
    );
    assert!(
        emitted
            .centre
            .contains("Catalog: Mi: NL 989R | NVP: NL 1009R;"),
        "Catalog line must not be prematurely split under StampTextPolicy:\n{}",
        emitted.centre
    );
    assert!(
        emitted.centre.contains(
            "Black number on the back. Note that the control number may not remain on used stamps after soaking.;"
        ),
        "Prose description must stay unbroken for Native PDF wrapping:\n{}",
        emitted.centre
    );

    // Height & width estimators must reflect the real wrapped dimensions of each policy.
    let h_100 = stamp_content_height_with_policy(&stamp, &config, 39.0, 28.0, Some(&policy_100));
    let h_140 = stamp_content_height_with_policy(&stamp, &config, 39.0, 28.0, Some(&policy_140));
    assert!(
        h_140 < h_100,
        "140% expanded text height ({h_140:.2}) should be shorter than 100% wrap_to_frame ({h_100:.2})"
    );

    let w_100 = stamp_content_width_with_policy(&stamp, &config, 39.0, 28.0, Some(&policy_100));
    let w_140 = stamp_content_width_with_policy(&stamp, &config, 39.0, 28.0, Some(&policy_140));
    assert!(
        w_140 > w_100,
        "140% expanded footprint width ({w_140:.2}) should exceed 100% wrap_to_frame ({w_100:.2})"
    );
    assert!(
        w_140 <= 39.0 * 1.40 + 0.5,
        "140% expanded footprint width ({w_140:.2}) should stay within 140% cap"
    );

    // Preview with StampTextPolicy must mirror the exact Native PDF wrapped output.
    let dir = tempfile::tempdir().expect("tempdir");
    let db_path = dir.path().join("thorbecke_preview.db");
    let conn = crate::db_utils::init_db(&db_path.to_string_lossy()).expect("init db");
    conn.execute(
        "INSERT INTO colnect_stamps (
            colnect_id, sg_number, name, catalog_codes, colnect_link, description,
            printing, width, height, is_deleted, is_processed
        ) VALUES (
            '496634', '989R', 'Quotation of Thorbecke, J.R. - Coil',
            'Mi: NL 989R | NVP: NL 1009R', 'https://colnect.com/stamps/stamp/496634',
            'Black number on the back. Note that the control number may not remain on used stamps after soaking.',
            'Photogravure', '36', '25', 0, 0
        )",
        [],
    )
    .expect("insert colnect thorbecke");
    conn.execute(
        "INSERT INTO stamps (
            year, series, sg_number, type, color, stamps_issued, mint_condition, used,
            image_path, catalog_code, colnect_id, colnect_name, colnect_catalog_codes,
            colnect_printing, colnect_width, colnect_height
        ) VALUES (
            1972, 'Thorbecke', '989R', 'Stamp', 'blue/black', '16500000', '0.29', '0.29',
            'images/989.jpg', 'sw', '496634', 'Quotation of Thorbecke, J.R. - Coil',
            'Mi: NL 989R | NVP: NL 1009R',
            'Photogravure', '36', '25'
        )",
        [],
    )
    .expect("insert thorbecke");
    let rowid = conn.last_insert_rowid();
    let preview = preview_stamp_text_for_rowid_with_policy(
        &conn,
        rowid,
        "Netherlands",
        &config,
        Some(&policy_140),
    )
    .expect("preview with policy");
    assert!(
        preview
            .heading
            .lines()
            .any(|l| l == "Quotation of Thorbecke, J.R. - Coil"),
        "heading should stay on a single line at 140%, got:\n{}",
        preview.heading
    );
    assert!(
        preview
            .centre
            .lines()
            .any(|l| l == "Name: Quotation of Thorbecke, J.R. - Coil;"),
        "Name line should stay on a single line at 140%, got:\n{}",
        preview.centre
    );
    let desc_lines: Vec<&str> = preview
        .centre
        .lines()
        .filter(|l| {
            l.contains("Black number") || l.contains("control number") || l.contains("soaking")
        })
        .collect();
    assert_eq!(
        desc_lines.len(),
        2,
        "prose description should wrap across 2 full-width lines at 140%, got: {desc_lines:?}"
    );
}

#[test]
fn legacy_caption_wrapping_uses_font_metrics_for_6pt_text() {
    let mut attrs = GenericAttrs::new();
    for (k, v) in [
        ("sg_number", "989R"),
        ("colnect_name", "Quotation of Thorbecke, J.R. - Coil"),
        ("colnect_catalog_codes", "Mi: NL 989R | NVP: NL 1009R"),
        (
            "colnect_description",
            "Black number on the back. Note that the control number may not remain on used stamps after soaking.",
        ),
    ] {
        attrs.set(k, v);
    }
    let stamp = Stamp {
        attrs,
        image_path: String::new(),
        image_width_px: None,
        image_height_px: None,
        est_width_mm: Some(36.0),
        est_height_mm: Some(25.0),
    };
    let mut config: crate::config::Config = toml::from_str(
        r#"
row_start_es_font = "HN"
row_start_es_size = 6.0
stamp_caption_max_width_mm = 45.0
[colnect]
include_details = true
[colnect.fields]
name = true
catalog_codes = true
description = true
"#,
    )
    .expect("legacy config");

    let text_45 = build_stamp_text(&stamp, &config, 39.0, 28.0);
    assert!(
        text_45
            .centre
            .contains("Catalog: Mi: NL 989R | NVP: NL 1009R;"),
        "Catalog should fit on one line within 45mm column at 6pt HN, got:\n{}",
        text_45.centre
    );
    let desc_lines_45: Vec<&str> = text_45
        .centre
        .split("\\n")
        .filter(|l| {
            l.contains("Black number") || l.contains("control number") || l.contains("soaking")
        })
        .collect();
    assert_eq!(
        desc_lines_45.len(),
        3,
        "prose description at 6pt HN inside 45mm column should use 3 lines (not 4), got: {desc_lines_45:?}"
    );
    let lines_45 = count_albumeasy_text_lines(&text_45.centre);

    // Widening stamp_caption_max_width_mm to 60mm keeps Name on 1 line and wraps into fewer lines.
    config.stamp_caption_max_width_mm = Some(60.0);
    let text_60 = build_stamp_text(&stamp, &config, 39.0, 28.0);
    assert!(
        text_60
            .centre
            .contains("Name: Quotation of Thorbecke, J.R. - Coil;"),
        "Name should fit on one line within 60mm column at 6pt HN, got:\n{}",
        text_60.centre
    );
    let lines_60 = count_albumeasy_text_lines(&text_60.centre);
    assert!(
        lines_60 < lines_45,
        "widening stamp_caption_max_width_mm from 45mm ({lines_45} lines) to 60mm ({lines_60} lines) should reduce wrapped lines"
    );
}

#[test]
fn wide_booklet_policy_wrap_clamps_to_usable_page_content_width() {
    use crate::native_pdf::stamp_text::{ExpandedWidthLimit, StampTextPolicy, TextWidthPolicy};

    let mut attrs = GenericAttrs::new();
    for (k, v) in [
        ("sg_number", "MH11yb"),
        ("catalog_code", "mi"),
        (
            "colnect_name",
            "Queen Juliana, Type 'En Profile' and Numerals",
        ),
        ("colnect_catalog_codes", "Mi:NL MH11yb, NVP:NL PB11bf"),
        (
            "colnect_description",
            "Text: : 30c brief tot en met 20 g - 25c briefkaart - 20c drukwerk tot en met 20 g - op het postkantoor ligt voor u een volledige tarievenlijst.' Watermark is horizontal over the entire booklet. So individual 30c Queen Juliana from this booklet has vertical watermark.",
        ),
    ] {
        attrs.set(k, v);
    }
    let stamp = Stamp {
        attrs,
        image_path: "images/mh11yb.jpg".to_string(),
        image_width_px: None,
        image_height_px: None,
        est_width_mm: Some(157.0),
        est_height_mm: Some(44.0),
    };

    let config: crate::config::Config = toml::from_str(
        r#"
album_page_width_mm = 215.9
page_left_margin_mm = 10.0
page_right_margin_mm = 10.0
page_border_outer = 0.1
page_border_inner1 = 0.5
page_border_inner2 = 0.1
page_border_spacing = 1.0
album_pages_spacing_h = 3.0
row_start_es_font = "HN"
row_start_es_size = 6.0
stamp_heading_font = "HN"
stamp_heading_size = 6.0
include_denomination = false
[colnect]
include_details = true
[colnect.fields]
name = true
catalog_codes = true
description = true
"#,
    )
    .expect("booklet config");

    let usable_w = usable_page_content_width_mm(&config);
    assert!(
        (usable_w - 184.5).abs() < 0.05,
        "expected usable page content width 184.50mm, got {usable_w:.2}mm"
    );

    let policy_140 = StampTextPolicy::new(
        TextWidthPolicy::ExpandFootprint,
        ExpandedWidthLimit::new("percent", 140.0).expect("140%"),
        0.0,
        0.0,
        3.0,
    )
    .expect("expand policy");

    // Unclamped 160 * 1.40 = 224.0mm > US Letter width; clamped estimator must stay <= 184.5mm.
    let measured_w =
        stamp_content_width_with_policy(&stamp, &config, 160.0, 47.0, Some(&policy_140));
    assert!(
        measured_w <= usable_w + 0.05,
        "stamp_content_width_with_policy ({measured_w:.2}mm) must not exceed usable page width ({usable_w:.2}mm)"
    );

    // Verify Review UI preview wraps the booklet description to stay inside usable_w.
    let dir = tempfile::tempdir().expect("tempdir");
    let db_path = dir.path().join("booklet_preview.db");
    let conn = crate::db_utils::init_db(&db_path.to_string_lossy()).expect("init db");
    conn.execute(
        "INSERT INTO colnect_stamps (
            colnect_id, sg_number, name, catalog_codes, description, width, height, is_deleted, is_processed
        ) VALUES (
            '276135', 'MH11yb', ?1, ?2, ?3, '157', '44', 0, 0
        )",
        rusqlite::params![
            "Queen Juliana, Type 'En Profile' and Numerals",
            "Mi:NL MH11yb, NVP:NL PB11bf",
            "Text: : 30c brief tot en met 20 g - 25c briefkaart - 20c drukwerk tot en met 20 g - op het postkantoor ligt voor u een volledige tarievenlijst.' Watermark is horizontal over the entire booklet. So individual 30c Queen Juliana from this booklet has vertical watermark."
        ],
    )
    .expect("insert colnect");
    conn.execute(
        "INSERT INTO stamps (
            year, series, sg_number, type, image_path, catalog_code, colnect_id,
            colnect_name, colnect_catalog_codes, colnect_width, colnect_height
        ) VALUES (
            1972, 'Booklet', 'MH11yb', 'Booklet', 'images/mh11yb.jpg', 'mi', '276135',
            ?1, ?2, '157', '44'
        )",
        rusqlite::params![
            "Queen Juliana, Type 'En Profile' and Numerals",
            "Mi:NL MH11yb, NVP:NL PB11bf"
        ],
    )
    .expect("insert stamp");
    let rowid = conn.last_insert_rowid();

    let pv = preview_stamp_text_for_rowid_with_policy(
        &conn,
        rowid,
        "Netherlands",
        &config,
        Some(&policy_140),
    )
    .expect("preview");
    for line in pv.centre.lines() {
        if line.trim().is_empty() {
            continue;
        }
        let m = crate::native_pdf::text::MeasuredText::new("HN", 6.0, line).expect("measure");
        let w = m.lines[0].width_mm;
        assert!(
            w <= usable_w + 0.05,
            "preview line '{}' width ({w:.2}mm) exceeded usable page width ({usable_w:.2}mm)",
            line
        );
    }
}
