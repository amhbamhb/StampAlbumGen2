use super::*;

#[test]
fn editor_hides_and_preserves_sensitive_values_in_global_and_album_configs() {
    let temp = tempfile::tempdir().expect("temporary config directory");
    let global = temp.path().join("config.toml");
    let template = temp.path().join("template.toml");
    let pdf = temp.path().join("manual.pdf");
    let album = temp.path().join("album");
    fs::create_dir(&album).expect("album directory");
    let defaults = "[stampworld]\nusername = \"\"\npassword = \"\"\n[colnect]\npassword = \"\"\n[runtime]\nname = \"\"\n";
    fs::write(&template, defaults).expect("template");
    fs::write(&pdf, "").expect("pdf");
    fs::write(&global, "[stampworld]\nusername = \"user\"\npassword = \"global-one\"\n[colnect]\npassword = \"global-two\"\n[runtime]\nname = \"original\"\n[extra]\napi_key = \"extra-secret\"\n").expect("global");
    fs::write(
        album.join("config.toml"),
        "[stampworld]\npassword = \"album-secret\"\n[colnect]\npassword = \"global-two\"\n[runtime]\nname = \"album\"\n",
    )
    .expect("album override");
    let global_path = global.to_str().expect("global path");
    let template_path = template.to_str().expect("template path");
    let pdf_path = pdf.to_str().expect("pdf path");
    let sections = build_config_editor_data(global_path, template_path, pdf_path).expect("editor");
    let serialized = serde_json::to_string(&sections).expect("serialize");
    for secret in ["global-one", "global-two", "extra-secret"] {
        assert!(!serialized.contains(secret));
    }
    let (sections, _) =
        build_config_editor_data_for_album(global_path, template_path, pdf_path, &album)
            .expect("album editor");
    assert!(
        !serde_json::to_string(&sections)
            .expect("serialize")
            .contains("album-secret")
    );
    let mut values: HashMap<String, String> = sections
        .iter()
        .flat_map(|section| section.fields.iter())
        .map(|field| (field.id.clone(), field.current_value.clone()))
        .collect();
    values.insert("runtime.name".to_string(), "\"changed\"".to_string());
    save_full_config_values(global_path, template_path, pdf_path, &values).expect("save global");
    let saved = load_current_config_values(global_path).expect("saved config");
    assert_eq!(saved["stampworld.password"], "\"global-one\"");
    assert_eq!(saved["colnect.password"], "\"global-two\"");
    assert_eq!(saved["extra.api_key"], "\"extra-secret\"");
    save_album_config_diff(
        &album,
        "Test",
        global_path,
        template_path,
        pdf_path,
        &values,
    )
    .expect("save album");
    let saved = load_current_config_values(album.join("config.toml").to_str().expect("album path"))
        .expect("saved album");
    assert_eq!(saved["stampworld.password"], "\"album-secret\"");
    assert_eq!(saved["colnect.password"], "\"global-two\"");
    let injected = HashMap::from([("stampworld.password".to_string(), "\"replace\"".to_string())]);
    assert!(save_full_config_values(global_path, template_path, pdf_path, &injected).is_err());
}

#[test]
fn native_row_alignment_help_reaches_editor_and_matches_example() {
    let template = parse_template_config_sections(include_str!("../../config_template.toml"));
    let example = parse_template_config_sections(include_str!("../../config_full_example.toml"));
    let field = |sections: Vec<ConfigEditorSection>| {
        sections
            .into_iter()
            .find(|s| s.id == "native_pdf.rows")
            .expect("rows section")
            .fields
            .into_iter()
            .find(|f| f.key == "alignment")
            .expect("alignment field")
    };
    let a = field(template);
    let b = field(example);
    assert_eq!(a.comments, b.comments);
    assert_eq!(a.template_value, b.template_value);
    for required in [
        "recommended default",
        "center",
        "left",
        "justified",
        "Single-stamp rows are always centered",
    ] {
        assert!(
            a.comments.iter().any(|c| c.contains(required)),
            "missing help: {required}"
        );
    }
}

#[test]
fn native_stamp_text_template_help_reaches_each_editor_field() {
    let sections = parse_template_config_sections(include_str!("../../config_template.toml"));
    let section = sections
        .iter()
        .find(|section| section.id == "native_pdf.stamp_text")
        .expect("native stamp text section");
    for (key, required) in [
        ("enabled", "stamp text wrapping"),
        ("width_policy", "wrap_to_frame"),
        ("width_policy", "expand_footprint"),
        ("expanded_width_limit", "percentage"),
        ("expanded_width_value", "physical stamp box"),
        ("horizontal_padding_mm", "horizontal breathing room"),
        ("vertical_padding_mm", "vertical breathing room"),
        ("text_gap_mm", "stamp box edge"),
    ] {
        let field = section
            .fields
            .iter()
            .find(|field| field.key == key)
            .expect("field");
        assert!(
            field
                .comments
                .iter()
                .any(|comment| comment.contains(required)),
            "missing help for {key}: {required}"
        );
    }
    let example = parse_template_config_sections(include_str!("../../config_full_example.toml"));
    let example = example
        .iter()
        .find(|section| section.id == "native_pdf.stamp_text")
        .expect("example section");
    for field in &section.fields {
        let other = example
            .fields
            .iter()
            .find(|other| other.key == field.key)
            .expect("example field");
        assert_eq!(field.comments, other.comments);
        assert_eq!(field.template_value, other.template_value);
    }
}

#[test]
fn normalizes_windows_paths_and_preserves_valid_toml_strings() {
    let template = "\"\"".to_string();
    let windows = r"C:\Program Files (x86)\AlbumEasy\AlbumEasy.exe";
    for (input, expected) in [
        (windows.to_string(), windows),
        (format!("\"{windows}\""), windows),
        (format!("'{windows}'"), windows),
        (
            r#""C:\\Program Files (x86)\\AlbumEasy\\AlbumEasy.exe""#.to_string(),
            windows,
        ),
        (
            r#""\\server\share\AlbumEasy.exe""#.to_string(),
            r"\\server\share\AlbumEasy.exe",
        ),
        (
            "/opt/Album Easy/AlbumEasy".to_string(),
            "/opt/Album Easy/AlbumEasy",
        ),
        ("line\nwith\ttabs".to_string(), "line\nwith\ttabs"),
    ] {
        let normalized = normalize_value_for_template(Some(&template), &input);
        let parsed: toml::Value = toml::from_str(&format!("value = {normalized}"))
            .expect("normalized string must be valid TOML");
        assert_eq!(parsed["value"].as_str(), Some(expected), "{input}");
        assert_eq!(
            normalize_value_for_template(Some(&template), &normalized),
            normalized,
            "reloading and saving must not double-escape"
        );
    }
}

#[test]
fn renders_global_and_saves_album_config_with_quoted_windows_path() {
    let temp = tempfile::tempdir().expect("temporary config directory");
    let global = temp.path().join("config.toml");
    let template = temp.path().join("template.toml");
    let pdf = temp.path().join("manual.pdf");
    let album = temp.path().join("album");
    let defaults = "[runtime]\nalbumeasy_cli_path = \"\"\n";
    fs::write(&global, defaults).expect("global config");
    fs::write(&template, defaults).expect("template config");
    fs::write(&pdf, "").expect("pdf config");
    let windows = r"C:\Program Files (x86)\AlbumEasy\AlbumEasy.exe";
    let values = HashMap::from([(
        "runtime.albumeasy_cli_path".to_string(),
        format!("\"{windows}\""),
    )]);

    assert_eq!(
        save_album_config_diff(
            &album,
            "Test",
            global.to_str().expect("global path"),
            template.to_str().expect("template path"),
            pdf.to_str().expect("pdf path"),
            &values,
        )
        .expect("save album config"),
        1
    );
    let normalized = values
        .iter()
        .map(|(key, value)| {
            (
                key.clone(),
                normalize_value_for_template(Some(&"\"\"".to_string()), value),
            )
        })
        .collect();
    let global_content = render_config_from_template_values(defaults, &normalized);
    let album_content = fs::read_to_string(album.join("config.toml")).expect("saved album config");
    for content in [global_content, album_content] {
        let parsed: toml::Value = toml::from_str(&content).expect("valid saved TOML");
        assert_eq!(
            parsed["runtime"]["albumeasy_cli_path"].as_str(),
            Some(windows)
        );
    }
}

#[test]
fn test_upgrade_global_config_file() {
    let temp = tempfile::tempdir().expect("temp dir");
    let global = temp.path().join("config.toml");
    let template = temp.path().join("config_template.toml");
    let pdf = temp.path().join("manual.pdf");

    let user_content = "[core]\nalbums_root = \"CustomAlbums\"\n";

    fs::write(&global, user_content).expect("global write");
    fs::write(&pdf, "").expect("pdf write");

    let global_str = global.to_str().expect("global str");
    let template_str = template.to_str().expect("template str");
    let pdf_str = pdf.to_str().expect("pdf str");

    let backup_path = upgrade_global_config_file(global_str, template_str, pdf_str)
        .expect("upgrade should succeed");

    assert!(
        std::path::Path::new(&backup_path).exists(),
        "Backup file must exist"
    );
    let backup_content = fs::read_to_string(&backup_path).expect("backup read");
    assert_eq!(backup_content, user_content);

    let upgraded_content = fs::read_to_string(global_str).expect("upgraded read");
    assert!(
        upgraded_content.contains("CustomAlbums"),
        "Customized value must be preserved"
    );
    assert!(
        upgraded_content.contains("guide_colour"),
        "New template option must be added"
    );
    assert!(
        upgraded_content.contains("definition_file"),
        "New template option must be added"
    );

    // Verify that the upgraded content is no longer stale
    let missing_after = config::check_config_staleness(&upgraded_content);
    assert!(
        missing_after.is_empty(),
        "Upgraded config should have zero missing options, found: {:?}",
        missing_after
    );
}

#[test]
fn parse_config_key_value_line_strips_inline_comments_but_keeps_hex_colors() {
    assert_eq!(
        parse_config_key_value_line(r#"position = "C" # L, C, R, LR (odd-left/even-right) or RL."#),
        Some(("position".to_string(), r#""C""#.to_string()))
    );
    assert_eq!(
        parse_config_key_value_line("padding_mm = 0.0 # Positive moves down."),
        Some(("padding_mm".to_string(), "0.0".to_string()))
    );
    assert_eq!(
        parse_config_key_value_line(r##"odd_row_color = "#ffffff" # White background"##),
        Some(("odd_row_color".to_string(), r##""#ffffff""##.to_string()))
    );
}

#[test]
fn all_native_pdf_template_fields_have_collector_help_comments() {
    let sections = parse_template_config_sections(include_str!("../../config_template.toml"));
    let native_sections: Vec<_> = sections
        .iter()
        .filter(|s| s.id.starts_with("native_pdf."))
        .collect();
    assert!(
        native_sections.len() >= 14,
        "expected at least 14 [native_pdf.*] sections, found {}",
        native_sections.len()
    );
    for section in native_sections {
        for field in &section.fields {
            assert!(
                !field.comments.is_empty(),
                "missing collector help comment for {}",
                field.id
            );
            assert!(
                !field.template_value.contains(" # "),
                "inline comment leaked into template_value for {}: {}",
                field.id,
                field.template_value
            );
        }
    }
}

#[test]
fn all_native_pdf_header_and_footer_defaults_coexist_on_one_line() {
    let mut source = include_str!("../../config_template.toml").replace("\r\n", "\n");
    for section in [
        "title",
        "header",
        "header_number",
        "header_date",
        "footer",
        "footer_number",
        "footer_date",
        "crop_marks",
    ] {
        let from = format!("[native_pdf.{section}]\nenabled = false");
        let to = format!("[native_pdf.{section}]\nenabled = true");
        assert!(source.contains(&from), "missing {from}");
        source = source.replace(&from, &to);
    }
    let cfg = crate::native_pdf::config::NativePdfConfig::from_toml(&source)
        .expect("enabling all native_pdf header/footer/title/crop defaults must succeed");
    let date = chrono::NaiveDate::from_ymd_opt(2026, 12, 1).expect("valid date");
    let page = cfg
        .page_settings
        .resolve_with_context(1, 3, Some(date))
        .expect("header L/C/R and footer L/C/R must coexist without overlap");
    let h_date = page.header_date.expect("header_date");
    let h_text = page.header.expect("header");
    let h_num = page.header_number.expect("header_number");
    assert!(h_date.lines[0].left_mm < h_text.lines[0].left_mm);
    assert!(h_text.lines[0].left_mm < h_num.lines[0].left_mm);

    let f_date = page.footer_date.expect("footer_date");
    let f_text = page.footer.expect("footer");
    let f_num = page.footer_number.expect("footer_number");
    assert!(f_date.lines[0].left_mm < f_text.lines[0].left_mm);
    assert!(f_text.lines[0].left_mm < f_num.lines[0].left_mm);
}

#[test]
fn config_template_and_full_example_have_exact_parity_without_dead_mirrors() {
    let tpl_raw = include_str!("../../config_template.toml");
    let full_raw = include_str!("../../config_full_example.toml");

    toml::from_str::<toml::Value>(tpl_raw).expect("config_template.toml must be valid TOML");
    toml::from_str::<toml::Value>(full_raw).expect("config_full_example.toml must be valid TOML");

    let tpl_sections = parse_template_config_sections(tpl_raw);
    let full_sections = parse_template_config_sections(full_raw);

    let tpl_ids: Vec<String> = tpl_sections
        .iter()
        .flat_map(|s| s.fields.iter().map(|f| f.id.clone()))
        .collect();
    let full_ids: Vec<String> = full_sections
        .iter()
        .flat_map(|s| s.fields.iter().map(|f| f.id.clone()))
        .collect();

    assert_eq!(
        tpl_ids, full_ids,
        "config_template.toml and config_full_example.toml must stay 1:1 in sync"
    );
    assert!(
        !tpl_sections
            .iter()
            .any(|s| s.id == "colnect.fields.layout" || s.id == "colnect.fields.runtime"),
        "dead colnect.fields.layout / colnect.fields.runtime mirror sections must not exist"
    );
    for expected in [
        "stamps.stamp_sort_order",
        "stamps.stamp_heading_padding",
        "stamps.stamp_caption_max_width_mm",
        "stamps.keep_series_together_widen_captions",
        "layout.page_vertical_alignment",
        "layout.page_vertical_equal_spacing",
        "review_ui.default_show_imageless_left_rows",
    ] {
        assert!(
            tpl_ids.iter().any(|id| id == expected),
            "expected active setting {} in config_template.toml",
            expected
        );
    }
}

#[test]
fn update_default_catalog_preserves_template_toml_and_help_manual_pdf() {
    let temp = tempfile::tempdir().expect("temp dir");
    let global = temp.path().join("config.toml");
    let template = temp.path().join("config_template.toml");
    let pdf = temp.path().join("StampAlbumGenerator2HelpManual.pdf");
    let album = temp.path().join("France");
    fs::create_dir(&album).expect("album dir");
    fs::write(&global, config::embedded_config_template()).expect("global");
    fs::write(&template, config::embedded_config_template()).expect("template");
    fs::write(&pdf, config::embedded_pdf_help()).expect("pdf");

    let saved = update_default_catalog_code_for_album(
        &album,
        "France",
        global.to_str().expect("global"),
        template.to_str().expect("template"),
        pdf.to_str().expect("pdf"),
        "sw",
    )
    .expect("update default catalog");
    assert_eq!(saved, "sw");

    let pdf_bytes = fs::read(&pdf).expect("read pdf");
    assert!(
        pdf_bytes.starts_with(b"%PDF-"),
        "Help Manual PDF must remain a valid PDF after updating local default catalog"
    );
    let tpl_text = fs::read_to_string(&template).expect("template must stay UTF-8 TOML");
    assert!(tpl_text.contains("[page]"));

    // Guard must refuse accidentally swapped (template, pdf) arguments
    let swapped = config::ensure_config_and_template_files(
        global.to_str().expect("global"),
        pdf.to_str().expect("pdf"),
        template.to_str().expect("template"),
    );
    assert!(
        swapped.is_err(),
        "ensure_config_and_template_files must reject swapped .pdf/.toml paths"
    );
}
