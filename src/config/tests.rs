use super::{Config, detect_duplicate_keys};

#[test]
fn albumeasy_pdf_timeout_defaults_and_positive_overrides() {
    assert_eq!(Config::with_defaults().albumeasy_pdf_timeout_secs(), 300);
    let legacy: Config = toml::from_str("").expect("legacy config");
    assert_eq!(legacy.albumeasy_pdf_timeout_secs(), 300);
    let custom: Config =
        toml::from_str("albumeasy_pdf_timeout_secs = 600").expect("custom PDF timeout");
    assert_eq!(custom.albumeasy_pdf_timeout_secs(), 600);
    let roundtrip: Config = toml::from_str(&toml::to_string(&custom).expect("serialize timeout"))
        .expect("deserialize timeout");
    assert_eq!(roundtrip.albumeasy_pdf_timeout_secs(), 600);
    for invalid in ["0", "-1", "1.5", "\"600\""] {
        assert!(
            toml::from_str::<Config>(&format!("albumeasy_pdf_timeout_secs = {invalid}")).is_err(),
            "invalid timeout accepted: {invalid}"
        );
    }
}

#[test]
fn albumeasy_pdf_timeout_album_runtime_override_wins() {
    let dir = tempfile::tempdir().expect("album config directory");
    std::fs::write(
        dir.path().join("config.toml"),
        "[runtime]\nalbumeasy_pdf_timeout_secs = 600\n",
    )
    .expect("write album config");
    let global = dir.path().join("global.toml");
    std::fs::write(
        &global,
        toml::to_string(&Config::with_defaults()).expect("serialize global config"),
    )
    .expect("write global config");
    let merged =
        super::load_config_with_override(global.to_str().expect("global path"), dir.path());
    assert_eq!(merged.albumeasy_pdf_timeout_secs(), 600);
}

#[test]
fn colnect_fields_boolean_toggles_are_parsed() {
    let cfg_toml = r#"
[colnect]
include_details = true
detail_fields = "catalog_codes,themes,printing,perforation"

[colnect.fields]
catalog_codes = true
themes = true
perforation = true
issued_on = true
face_value = true
print_run = true
"#;

    let cfg: Config = toml::from_str(cfg_toml).expect("config should parse");
    let fields = cfg.effective_colnect_detail_field_set();

    assert!(fields.contains("catalog_codes"));
    assert!(fields.contains("themes"));
    assert!(fields.contains("perforation"));
    assert!(fields.contains("issued_on"));
    assert!(fields.contains("face_value"));
    assert!(fields.contains("print_run"));
    assert!(!fields.contains("printing"));
}

#[test]
fn colnect_printing_type_alias_is_supported() {
    let cfg_toml = r#"
[colnect]
detail_fields = "themes"

[colnect.fields]
printing_type = true
"#;

    let cfg: Config = toml::from_str(cfg_toml).expect("config should parse");
    let fields = cfg.effective_colnect_detail_field_set();
    assert!(fields.contains("printing_type"));
}

#[test]
fn colnect_all_false_toggles_override_detail_fields_to_empty() {
    let cfg_toml = r#"
[colnect]
detail_fields = "print_run,printing"

[colnect.fields]
print_run = false
printing = false
"#;

    let cfg: Config = toml::from_str(cfg_toml).expect("config should parse");
    let fields = cfg.effective_colnect_detail_field_set();
    assert!(fields.is_empty());
}

#[test]
fn colnect_false_override_disables_global_true_field() {
    let base_toml = r#"
[colnect]
detail_fields = "print_run,printing"

[colnect.fields]
catalog_codes = true
issued_on = true
expiry_date = true
face_value = true
print_run = true
score = true
description = true
"#;

    let override_toml = r#"
[colnect.fields]
expiry_date = false
face_value = false
score = false
"#;

    let base_val: toml::Value = toml::from_str(base_toml).expect("base parse should succeed");
    let override_val: toml::Value =
        toml::from_str(override_toml).expect("override parse should succeed");
    let merged = super::deep_merge_toml_values(base_val, override_val);
    let cfg: Config = toml::from_str(&toml::to_string(&merged).expect("serialize merged config"))
        .expect("merged config should parse");

    let fields = cfg.effective_colnect_detail_field_set();
    assert!(fields.contains("catalog_codes"));
    assert!(fields.contains("issued_on"));
    assert!(fields.contains("print_run"));
    assert!(fields.contains("description"));
    assert!(!fields.contains("expiry_date"));
    assert!(!fields.contains("face_value"));
    assert!(!fields.contains("score"));
}

#[test]
fn duplicate_detection_ignores_same_key_in_different_sections() {
    let cfg_toml = r#"
[stamps]
description = "A"

[review_ui]
description = "B"
"#;

    let duplicates = detect_duplicate_keys(cfg_toml);
    assert!(
        duplicates.is_none(),
        "same key name in different sections must not be treated as duplicate"
    );
}

#[test]
fn duplicate_detection_finds_duplicates_in_same_section() {
    let cfg_toml = r#"
[runtime]
albumeasy_auto_generate_pdf = false
albumeasy_auto_generate_pdf = true
"#;

    let duplicates = detect_duplicate_keys(cfg_toml).unwrap_or_default();
    assert!(duplicates.contains(&"runtime.albumeasy_auto_generate_pdf".to_string()));
}

#[test]
fn album_override_section_value_wins_over_root_for_stamp_visibility_keys() {
    use std::fs;
    use std::time::{SystemTime, UNIX_EPOCH};

    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("clock before unix epoch")
        .as_nanos();
    let root = std::env::temp_dir().join(format!("stamp_cfg_override_test_{}", nonce));
    let album_dir = root.join("Albums").join("Testland");
    fs::create_dir_all(&album_dir).expect("create temp album dir");

    let global_path = root.join("config.toml");
    fs::write(
        &global_path,
        r#"
include_denomination = true
[stamps]
include_denomination = true
"#,
    )
    .expect("write global config");

    fs::write(
        album_dir.join("config.toml"),
        r#"
include_denomination = true
[stamps]
include_denomination = false
"#,
    )
    .expect("write album override config");

    let cfg = super::load_config_with_override(
        global_path.to_str().expect("global path utf8"),
        &album_dir,
    );
    assert_eq!(cfg.include_denomination, Some(false));

    let _ = fs::remove_dir_all(&root);
}

#[test]
fn scoped_album_override_applies_stamp_visibility_keys_in_effective_config() {
    use std::fs;
    use std::time::{SystemTime, UNIX_EPOCH};

    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("clock before unix epoch")
        .as_nanos();
    let root = std::env::temp_dir().join(format!("stamp_cfg_scope_test_{}", nonce));
    let album_dir = root.join("Albums").join("Testland");
    fs::create_dir_all(&album_dir).expect("create temp album dir");

    let global_path = root.join("config.toml");
    fs::write(
        &global_path,
        r#"
[stamps]
include_denomination = true
include_stamps_issued = true
include_description = true
include_color = true
include_mint_unused = true
include_used = true
"#,
    )
    .expect("write global config");

    fs::write(
        album_dir.join("config.toml"),
        r#"
[stamps]
include_denomination = false
include_stamps_issued = false
include_description = false
include_color = false
include_mint_unused = false
include_used = false
"#,
    )
    .expect("write album override config");

    let previous_dir = std::env::current_dir().expect("current dir");
    std::env::set_current_dir(&root).expect("set current dir to temp root");

    let cfg = super::with_album_config_override(&album_dir, || {
        super::load_effective_config("config.toml")
    });

    std::env::set_current_dir(previous_dir).expect("restore current dir");
    let _ = fs::remove_dir_all(&root);

    assert_eq!(cfg.include_denomination, Some(false));
    assert_eq!(cfg.include_stamps_issued, Some(false));
    assert_eq!(cfg.include_description, Some(false));
    assert_eq!(cfg.include_color, Some(false));
    assert_eq!(cfg.include_mint_unused, Some(false));
    assert_eq!(cfg.include_used, Some(false));
}

#[test]
fn review_ui_show_imageless_left_rows_defaults_to_true() {
    let default_cfg = super::Config::default();
    assert!(default_cfg.review_ui_show_imageless_left_rows_default());

    let toml_empty: super::Config = toml::from_str("").expect("parse empty toml");
    assert!(toml_empty.review_ui_show_imageless_left_rows_default());

    let toml_explicit_false: super::Config = toml::from_str(
        r#"[review_ui]
default_show_imageless_left_rows = false
"#,
    )
    .expect("parse explicit false");
    assert!(!toml_explicit_false.review_ui_show_imageless_left_rows_default());

    let toml_alias_false: super::Config = toml::from_str(
        r#"[review_ui]
show_imageless_left_rows = false
"#,
    )
    .expect("parse alias false");
    assert!(!toml_alias_false.review_ui_show_imageless_left_rows_default());
}

#[test]
fn pdf_renderer_defaults_to_native_pdf_and_switches_cleanly() {
    let default_cfg = super::Config::with_defaults();
    assert_eq!(
        default_cfg.effective_pdf_renderer(),
        super::PdfRenderer::NativePdf
    );
    assert!(default_cfg.uses_native_pdf());

    assert_eq!(
        super::PdfRenderer::parse("albumeasy"),
        Some(super::PdfRenderer::AlbumEasy)
    );
    assert_eq!(
        super::PdfRenderer::parse("AlbumEasy"),
        Some(super::PdfRenderer::AlbumEasy)
    );
    assert_eq!(
        super::PdfRenderer::parse("native_pdf"),
        Some(super::PdfRenderer::NativePdf)
    );
    assert_eq!(
        super::PdfRenderer::parse("native-pdf"),
        Some(super::PdfRenderer::NativePdf)
    );
    assert_eq!(super::PdfRenderer::parse("unknown_value"), None);

    let dir = tempfile::tempdir().expect("config renderer tempdir");
    let cfg_path = dir.path().join("config.toml");
    std::fs::write(
        &cfg_path,
        r#"[runtime]
pdf_renderer = "albumeasy"
"#,
    )
    .expect("write runtime config");
    let toml_ae = super::load_config(cfg_path.to_str().expect("utf8 cfg path"));
    assert_eq!(
        toml_ae.effective_pdf_renderer(),
        super::PdfRenderer::AlbumEasy
    );
    assert!(!toml_ae.uses_native_pdf());
}

#[test]
fn load_effective_native_pdf_config_merges_user_and_album_overrides() {
    let dir = tempfile::tempdir().expect("native cfg tempdir");
    let global_cfg = dir.path().join("config.toml");
    let album_dir = dir.path().join("album");
    std::fs::create_dir_all(&album_dir).expect("create album dir");

    std::fs::write(
        &global_cfg,
        r#"[native_pdf.crop_marks]
enabled = true
length_mm = 5.0

[native_pdf.border_colours]
outer = "navy"
"#,
    )
    .expect("write global config");

    std::fs::write(
        album_dir.join("config.toml"),
        r#"[native_pdf.header_date]
enabled = true
format = "YMD"
"#,
    )
    .expect("write album override config");

    let effective = super::with_album_config_override(&album_dir, || {
        super::load_effective_native_pdf_config(
            global_cfg.to_str().expect("utf8 global config path"),
        )
    })
    .expect("load merged native pdf config");

    assert!(effective.apply_border_colors);
    assert!(effective.config.page_settings.crop_marks().is_some());
    assert!(
        effective
            .config
            .page_settings
            .capture_generation_date()
            .is_some()
    );
}

#[test]
fn load_effective_native_pdf_config_auto_repairs_comment_polluted_album_overrides() {
    let dir = tempfile::tempdir().expect("polluted cfg tempdir");
    let global_cfg = dir.path().join("config.toml");
    let album_dir = dir.path().join("Great-Britain");
    std::fs::create_dir_all(&album_dir).expect("create album dir");
    std::fs::write(&global_cfg, "").expect("write empty global");
    std::fs::write(
        album_dir.join("config.toml"),
        r#"[native_pdf.footer]
enabled = false
font = "HN"
minimum_height_mm = "0.0 # Automatic; positive enlarges reservation above the text."
padding_mm = "0.0 # Positive moves down, away from the bottom border; negative moves closer."
position = '"C" # L, C, R, LR (odd-left/even-right) or RL.'
size_pt = 8.0
text = "Stamp Album Footer"

[native_pdf.proof]
guide_colour = '"black" # Opaque SVG named colour, independent of album border colour.'
guide_enabled = true
guide_width_mm = 0.1
page_count = 3
"#,
    )
    .expect("write polluted album config");

    let effective = super::with_album_config_override(&album_dir, || {
        super::load_effective_native_pdf_config(
            global_cfg.to_str().expect("utf8 global config path"),
        )
    })
    .expect("should auto-repair comment-polluted values");
    assert!(!effective.apply_border_colors);
}
