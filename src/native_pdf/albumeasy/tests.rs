use super::*;

#[test]
fn page_start_placeholders_preserve_quotes_and_are_expanded_once() -> Result<()> {
    let (_, args) = parse_command(
        r#"PAGE_START ("United States" 1959 "$$1" four five six seven eight "ninth \"value\"")"#,
    )?;
    let result = expand_group_line(r#"PAGE_TEXT_CENTRE (HN 9 $$1 5)"#, &args)?;
    assert_eq!(text(&command(&result, 1)?, 2)?, "United States");
    let result = expand_group_line(r#"PAGE_TEXT_CENTRE (HN 9 $$3)"#, &args)?;
    assert_eq!(text(&command(&result, 1)?, 2)?, "$$1");
    let result = expand_group_line(r#"PAGE_TEXT_CENTRE (HN 9 $$9)"#, &args)?;
    assert_eq!(text(&command(&result, 1)?, 2)?, "ninth \"value\"");
    let result = expand_group_line(
        r#"PAGE_TEXT_CENTRE (HN 9 "$$2 $$4 $$5 $$6 $$7 $$8 / $$2")"#,
        &args,
    )?;
    assert_eq!(
        text(&command(&result, 1)?, 2)?,
        "1959 four five six seven eight / 1959"
    );
    Ok(())
}

#[test]
fn group_syntax_and_argument_limits_fail_with_source_locations() {
    for source in [
        "PAGE_START_GROUP_BEGIN (1)",
        "PAGE_START_GROUP_BEGIN\nPAGE_START_GROUP_END (1)",
        "PAGE_START_GROUP_BEGIN\nPAGE_START_GROUP_END\nPAGE_START_GROUP_BEGIN",
        "PAGE_START_GROUP_BEGIN\nPAGE_START_GROUP_END\nPAGE_START (1 2 3 4 5 6 7 8 9 10)",
    ] {
        let error = input_commands(source).expect_err(source);
        assert!(error.contains("Line "), "{error}");
    }
}

fn parse_overload(source: &str) -> Result<StampImageOverload> {
    stamp_image_overload(&command(source, 1)?)
}

fn close(actual: f64, expected: f64) {
    assert!((actual - expected).abs() < 0.0001, "{actual} != {expected}");
}

#[test]
fn stamp_image_overloads_accept_documented_optional_argument_combinations() -> Result<()> {
    let cases = [
        (
            r#"STAMP_ADD_IMG (42 34 "a.png" "" "" "")"#,
            false,
            false,
            0.0,
            0.0,
        ),
        (
            r#"STAMP_ADD_IMG (42 34 "a.png" "" "" "" NO_FRAME)"#,
            false,
            true,
            0.0,
            0.0,
        ),
        (
            r#"STAMP_ADD_IMG (42 34 "a.png" "" "" "" "inside" -4 3)"#,
            true,
            false,
            0.0,
            0.0,
        ),
        (
            r#"STAMP_ADD_IMG (42 34 "a.png" "" "" "" "inside" -4 3 NO_FRAME)"#,
            true,
            true,
            0.0,
            0.0,
        ),
        (
            r#"STAMP_ADD_IMG (42 34 "a.png" "" "" "" "inside" -4 3 -2 5)"#,
            true,
            false,
            -2.0,
            5.0,
        ),
        (
            r#"STAMP_ADD_IMG (42 34 "a.png" "" "" "" "inside" -4 3 -2 5 NO_FRAME)"#,
            true,
            true,
            -2.0,
            5.0,
        ),
    ];
    for (source, combined, no_frame, image_x, text_x) in cases {
        let parsed = parse_overload(source)?;
        assert_eq!(parsed.inside_text.is_some(), combined, "{source}");
        assert_eq!(parsed.no_frame, no_frame, "{source}");
        close(parsed.image_horizontal_offset_mm, image_x);
        close(parsed.text_horizontal_offset_mm, text_x);
    }
    Ok(())
}

#[test]
fn stamp_image_overloads_reject_incomplete_or_misplaced_optional_arguments() {
    for source in [
        r#"STAMP_ADD_IMG (42 34 "a.png" "" "" "" "inside" -4)"#,
        r#"STAMP_ADD_IMG (42 34 "a.png" "" "" "" "inside" -4 3 -2)"#,
        r#"STAMP_ADD_IMG (42 34 "a.png" "" "" "" "inside" -4 3 "NO_FRAME")"#,
        r#"STAMP_ADD_IMG (42 34 "a.png" "" "" "" "inside" -4 3 -2 5 "NO_FRAME")"#,
    ] {
        assert!(parse_overload(source).is_err(), "{source}");
    }
}

#[test]
fn inside_text_offsets_and_multiline_alignment_follow_the_reference_rules() -> Result<()> {
    let frame = Bounds {
        left: 10.0,
        bottom: 20.0,
        right: 50.0,
        top: 60.0,
    };
    let text = MeasuredText::new("HN", 8.0, "LONG\nx")?;
    let centred =
        position_inside_text(text.clone(), frame, 0.0, 0.0, NamedColour::parse("black")?)?;
    close(
        centred.lines[0].left_mm + centred.lines[0].width_mm / 2.0,
        30.0,
    );
    close(
        centred.lines[1].left_mm + centred.lines[1].width_mm / 2.0,
        30.0,
    );
    let offset = position_inside_text(text, frame, 3.0, 2.5, NamedColour::parse("black")?)?;
    close(
        offset.lines[0].left_mm + offset.lines[0].width_mm / 2.0,
        33.0,
    );
    close(offset.lines[1].left_mm, offset.lines[0].left_mm);
    close(
        offset.lines[0].baseline_mm,
        frame.top - 2.5 - offset.measured.ascent_mm,
    );
    Ok(())
}

#[test]
fn renders_paragraph_rule_stamp_add_and_row_start_js() -> Result<()> {
    let dir = tempfile::tempdir().map_err(|e| e.to_string())?;
    let pdf = dir.path().join("commands.pdf");
    let source = r#"
ALBUM_PAGES_SIZE (215.9 279.4)
ALBUM_PAGES_MARGINS (15.0 15.0 15.0 15.0)
ALBUM_PAGES_BORDER (0.5 0.1 0.0 1.0)
ALBUM_PAGES_SPACING (6.0 6.0)
PAGE_START
PAGE_TEXT_CENTRE (HB 14 "Command Coverage Page")
PAGE_RULE_H (0.4 5.0 4.0)
PAGE_TEXT_PARAGRAPH_START (HN 10 JUSTIFIED 5.0 3.0 5.0)
The history of philately includes commemorative stamps issued across Europe — including café and Zürich (IPA: /ˈzʏrɪç/).
Second line of the paragraph tests wrapping and WinAnsi sanitization cleanly.
PAGE_TEXT_PARAGRAPH_END
ROW_START_JS (HN 7 0.1)
STAMP_ADD (28 34 "5c" "1901" "Blue" "SG 1")
STAMP_HEADING (HN 6 "First Issue")
STAMP_ADD (30 34 "10c" "HN" "10" "darkblue")
STAMP_ADD (28 34 "20c" "1902" "Red" "SG 3" NO_FRAME)
"#;
    let rendered = render(source, dir.path(), &pdf)?;
    assert_eq!(rendered, 1);
    assert!(pdf.exists());
    let bytes = fs::read(&pdf).map_err(|e| e.to_string())?;
    assert!(bytes.starts_with(b"%PDF-"));
    Ok(())
}

#[test]
fn render_with_config_applies_native_pdf_settings_overrides() -> Result<()> {
    let dir = tempfile::tempdir().map_err(|e| e.to_string())?;
    let pdf = dir.path().join("native_overrides.pdf");
    let source = r#"
ALBUM_PAGES_SIZE (215.9 279.4)
ALBUM_PAGES_MARGINS (15.0 15.0 15.0 15.0)
ALBUM_PAGES_BORDER (0.5 0.1 0.0 1.0)
ALBUM_PAGES_SPACING (6.0 6.0)
PAGE_START
PAGE_TEXT_CENTRE (HB 14 "Native Override Test")
ROW_START_ES (HN 7 0.1)
STAMP_ADD (30 35 "1c" "Long caption that should wrap cleanly when stamp_text is enabled" "" "")
"#;
    let cfg_file = dir.path().join("native_test_config.toml");
    fs::write(
        &cfg_file,
        r#"
[native_pdf.crop_marks]
enabled = true
length_mm = 4.0

[native_pdf.header_date]
enabled = true
format = "YMD"
position = "R"

[native_pdf.border_colours]
outer = "navy"
inner1 = "darkred"

[native_pdf.stamp_text]
enabled = true
width_policy = "wrap_to_frame"
"#,
    )
    .map_err(|e| e.to_string())?;
    let native_cfg = crate::config::load_effective_native_pdf_config(
        cfg_file.to_str().ok_or("non-utf8 config path")?,
    )?;
    let rendered = render_with_config(source, dir.path(), &pdf, Some(&native_cfg))?;
    assert_eq!(rendered, 1);
    assert!(pdf.exists());
    let bytes = fs::read(&pdf).map_err(|e| e.to_string())?;
    assert!(bytes.starts_with(b"%PDF-"));
    Ok(())
}

#[test]
fn convert_txt_to_stampalbum_preserves_txt_and_reports_unsupported_commands() -> Result<()> {
    let dir = tempfile::tempdir().map_err(|e| e.to_string())?;
    let input = dir.path().join("sample.txt");
    let output = dir.path().join("sample.stampalbum");
    let original = r#"ALBUM_PAGES_SIZE (215.9 279.4)
ALBUM_PAGES_MARGINS (15.0 15.0 15.0 15.0)
ALBUM_PAGES_SPACING (4.0 4.0)
PAGE_START
PAGE_TEXT_PARAGRAPH_START (HN 10 LEFT 4.0 2.0 4.0)
Paragraph body line that looks like FREEFORM TEXT without parentheses
PAGE_TEXT_PARAGRAPH_END
CUSTOM_UNSUPPORTED_CMD (1 2 3)
ROW_START_JS (HN 7 0.1)
STAMP_ADD (25 30 "1c" "A" "B" "C")
"#;
    fs::write(&input, original).map_err(|e| e.to_string())?;
    let report = convert_txt_to_stampalbum(&input, &output)?;
    assert_eq!(report.supported_commands, 8);
    assert_eq!(
        report.unsupported_commands,
        vec!["Line 8: CUSTOM_UNSUPPORTED_CMD".to_string()]
    );
    // Original .txt must remain untouched
    assert_eq!(
        fs::read_to_string(&input).map_err(|e| e.to_string())?,
        original
    );
    let converted = fs::read_to_string(&output).map_err(|e| e.to_string())?;
    assert!(converted.starts_with("STAMPALBUM 1\n"));
    assert!(converted.contains("# Generated: UTC:"));
    assert!(converted.contains("# User:"));
    assert!(converted.contains("# OS:"));
    assert!(converted.contains("# Architecture:"));
    assert!(converted.contains("# Working Directory:"));
    assert!(converted.contains("# Command Line:"));
    assert!(converted.contains("NATIVE_PAGE_SIZE (215.9 279.4)"));
    assert!(converted.contains("NATIVE_PAGE_MARGINS (15.0 15.0 15.0 15.0)"));
    assert!(converted.contains("NATIVE_PAGE_SPACING (4.0 4.0)"));
    assert!(converted.contains("NATIVE_PAGE_START\n"));
    assert!(converted.contains("# NATIVE-TODO: CUSTOM_UNSUPPORTED_CMD (1 2 3)"));
    assert!(converted.contains("Paragraph body line that looks like FREEFORM TEXT"));
    assert_eq!(report.changes[0].kind, "header_added");
    assert_eq!(report.changes[0].after, "STAMPALBUM 1");
    assert!(
        report
            .changes
            .iter()
            .any(|c| c.kind == "upgraded_to_native" && c.after.starts_with("NATIVE_PAGE_SIZE"))
    );
    assert!(
        report
            .changes
            .iter()
            .any(|c| c.kind == "commented_unsupported" && c.line == 8)
    );
    assert_eq!(report.issues.len(), 1);
    assert_eq!(report.issues[0].severity, "warning");
    assert_eq!(report.issues[0].line, Some(8));
    assert!(!report.issues[0].suggestion.is_empty());
    // Dry-run validation on the converted .stampalbum (with STAMPALBUM 1 + NATIVE_* commands) should succeed with 1 page
    let pages = validate_file_with_config(&output, None)?;
    assert_eq!(pages, 1);
    Ok(())
}

#[test]
fn suggest_for_validation_error_extracts_line_command_and_guidance() {
    let issue =
        suggest_for_validation_error("Line 42 (STAMP_ADD): STAMP_ADD exceeds content width");
    assert_eq!(issue.severity, "error");
    assert_eq!(issue.line, Some(42));
    assert_eq!(issue.command.as_deref(), Some("STAMP_ADD"));
    assert!(issue.suggestion.contains("printable page area"));

    let cfg_issue = suggest_for_validation_error(
        "Invalid [native_pdf.*] configuration: native_pdf.footer.position must be L, C, R, LR or RL",
    );
    assert_eq!(cfg_issue.line, None);
    assert!(cfg_issue.suggestion.contains("Config Editor"));
}

#[test]
fn convert_txt_to_stampalbum_tags_legacy_comments_losslessly_and_idempotently() -> Result<()> {
    let dir = tempfile::tempdir().map_err(|e| e.to_string())?;
    let input = dir.path().join("legacy.txt");
    let output = dir.path().join("legacy.stampalbum");
    let output2 = dir.path().join("legacy_reconverted.stampalbum");
    let original = r#"################################################################################
# Great Britain
################################################################################
# Generated: UTC: 2026-12-01 17:48:15 localtime : 2026-12-01 11:48:15
# User: ray@localhost
# OS: linux
# Architecture: x86_64
# Working Directory: /tmp/example
# Command Line: No arguments
# Config: active_setting=true
ALBUM_PAGES_SIZE (215.9 279.4)
ALBUM_PAGES_MARGINS (15.0 15.0 15.0 15.0)
ALBUM_PAGES_SPACING (4.0 4.0)
# The stamp boxes in this album are sized approximately
# 4mm larger than the actual stamps giving a 2mm border
#STAMP_BOXES_SIZE_ADJUST(-4.0)
STAMP_BOXES_SIZE_ADJUST (0.0)
################################################################################
### Page 1 ###
### Great Britain Flag ###
PAGE_START
# Cover flag image for album
PAGE_VSPACE (20)
################################################################################
### Page 2 - Stamps ###
PAGE_START
# PAGE_CENTERING
PAGE_VSPACE (10)
ROW_START_JS (HN 7 0.1)
# HEADING_DIAG sg="1" catalog_code="sg" label="Stanley Gibbons" series="Queen Victoria - Line Engraved"
STAMP_ADD (25 30 "1c" "A" "B" "C")
"#;
    fs::write(&input, original).map_err(|e| e.to_string())?;
    let report = convert_txt_to_stampalbum(&input, &output)?;
    let converted = fs::read_to_string(&output).map_err(|e| e.to_string())?;
    // Auto-generated album metadata header stays clean and untagged
    assert!(converted.contains("\n################################################################################\n# Great Britain\n################################################################################\n"));
    assert!(
        converted
            .contains("\n# Generated: UTC: 2026-12-01 17:48:15 localtime : 2026-12-01 11:48:15\n")
    );
    assert!(converted.contains("\n# User: ray@localhost\n"));
    assert!(converted.contains("\n# OS: linux\n"));
    assert!(converted.contains("\n# Architecture: x86_64\n"));
    assert!(converted.contains("\n# Working Directory: /tmp/example\n"));
    assert!(converted.contains("\n# Command Line: No arguments\n"));
    assert!(!converted.contains("[LEGACY_INFO] Great Britain"));
    assert!(!converted.contains("[LEGACY_INFO] Generated:"));
    // # Config: stays untagged
    assert!(converted.contains("\n# Config: active_setting=true\n"));
    // Legacy comment block is wrapped cleanly with [LEGACY_INFO]
    assert!(converted.contains("# === [LEGACY_INFO — carried over from old AlbumEasy .txt; may not apply to .stampalbum] ==="));
    assert!(
        converted.contains("# [LEGACY_INFO] The stamp boxes in this album are sized approximately")
    );
    assert!(
        converted.contains("# [LEGACY_INFO] 4mm larger than the actual stamps giving a 2mm border")
    );
    assert!(converted.contains("# [LEGACY_INFO] STAMP_BOXES_SIZE_ADJUST(-4.0)"));
    assert!(converted.contains("# === [END LEGACY_INFO] ==="));
    assert!(
        report
            .changes
            .iter()
            .any(|c| c.kind == "tagged_legacy_comment")
    );
    // Page banners & internal layout markers stay clean (never wrapped in [LEGACY_INFO])
    assert!(converted.contains("### Page 1 ###\n### Great Britain Flag ###\nNATIVE_PAGE_START"));
    assert!(
        converted.contains("### Page 2 - Queen Victoria - Line Engraved ###\nNATIVE_PAGE_START")
    );
    assert!(!converted.contains("[LEGACY_INFO] ## Page"));
    assert!(!converted.contains("[LEGACY_INFO] PAGE_CENTERING"));
    assert!(!converted.contains("[LEGACY_INFO] HEADING_DIAG"));
    assert_eq!(validate_file_with_config(&output, None)?, 2);

    // Re-converting the generated .stampalbum must be idempotent (no double-tagging)
    let report2 = convert_txt_to_stampalbum(&output, &output2)?;
    let converted2 = fs::read_to_string(&output2).map_err(|e| e.to_string())?;
    assert_eq!(converted2, converted);
    assert!(report2.changes.is_empty());
    Ok(())
}

#[test]
fn convert_txt_expands_native_stamp_style_marker_and_renders_pdf() -> Result<()> {
    use super::super::stamp_style::{NATIVE_STAMP_STYLE_MARKER, StampLabelStyle, StampNativeStyle};
    let dir = tempfile::tempdir().map_err(|e| e.to_string())?;
    let input = dir.path().join("styled.txt");
    let output = dir.path().join("styled.stampalbum");
    let pdf_out = dir.path().join("styled.pdf");

    let style = StampNativeStyle {
        background_color: "ivory".to_string(),
        border_color: "#1E4A7A".to_string(),
        border_style: "DASHED".to_string(),
        inner_border_enabled: true,
        inner_border_offset_mm: Some(1.0),
        inner_border_width_mm: Some(0.2),
        inner_border_style: "SOLID".to_string(),
        inner_border_color: "navy".to_string(),
        label_above: StampLabelStyle {
            text: "Die I".to_string(),
            font: "HB".to_string(),
            size_pt: Some(5.5),
            color: "darkblue".to_string(),
        },
        label_left: StampLabelStyle {
            text: "Perf 14".to_string(),
            font: "HN".to_string(),
            size_pt: Some(4.5),
            color: "black".to_string(),
        },
        side_label_wrap_width_mm: Some(14.0),
        side_label_max_lines: Some(3),
        grayscale: Some(true),
        ..Default::default()
    };
    let marker_line = format!("{NATIVE_STAMP_STYLE_MARKER}{}", style.to_json_string());

    let original = format!(
        "ALBUM_PAGES_SIZE (215.9 279.4)\n\
         ALBUM_PAGES_MARGINS (15.0 15.0 15.0 15.0)\n\
         ALBUM_PAGES_BORDER (0.5 0.1 0.0 1.0)\n\
         ALBUM_PAGES_SPACING (4.0 4.0)\n\
         PAGE_START\n\
         ROW_START_ES (HN 7 0.1)\n\
         {marker_line}\n\
         STAMP_ADD (25 30 \"1d\" \"Queen Victoria\" \"1856\" \"SG 15\")\n\
         STAMP_ADD (25 30 \"2d\" \"Next Stamp\" \"1856\" \"SG 16\")\n"
    );
    fs::write(&input, original).map_err(|e| e.to_string())?;

    let report = convert_txt_to_stampalbum(&input, &output)?;
    let converted = fs::read_to_string(&output).map_err(|e| e.to_string())?;
    assert!(converted.contains("NATIVE_STAMP_SETTINGS_SAVE"));
    assert!(converted.contains("NATIVE_STAMP_BACKGROUND (ivory)"));
    assert!(converted.contains("COLOR_STAMP_BORDER (#1E4A7A)"));
    assert!(converted.contains("NATIVE_STAMP_BORDER_STYLE (DASHED)"));
    assert!(converted.contains("STAMP_INNER_BORDER (1.00 0.20)"));
    assert!(converted.contains("NATIVE_STAMP_IMAGE_POLICY ("));
    assert!(converted.contains("NATIVE_STAMP_IMAGE_LABEL (HB 5.5 darkblue \"Die I\" \"\")"));
    assert!(
        converted.contains("NATIVE_STAMP_IMAGE_SIDE_LABEL (HN 4.5 black 14.0 3 \"Perf 14\" \"\")")
    );
    assert!(converted.contains("NATIVE_STAMP_SETTINGS_RESTORE"));
    assert!(!converted.contains(NATIVE_STAMP_STYLE_MARKER));
    assert!(
        report
            .changes
            .iter()
            .any(|c| c.kind == "expanded_stamp_style")
    );

    let pages = render_file_with_config(&output, &pdf_out, None)?;
    assert_eq!(pages, 1);
    let pdf_bytes = fs::read(&pdf_out).map_err(|e| e.to_string())?;
    assert!(pdf_bytes.starts_with(b"%PDF-"));
    Ok(())
}

#[test]
fn legacy_external_commands_and_long_page_text_wrap_render_cleanly() -> Result<()> {
    let dir = tempfile::tempdir().map_err(|e| e.to_string())?;
    let pdf_bottom = dir.path().join("legacy_bottom.pdf");
    let source_bottom = r#"ALBUM_PAGES_SIZE (215.9 279.4)
ALBUM_PAGES_MARGINS (15.0 15.0 15.0 15.0)
ALBUM_PAGES_SPACING (4.0 4.0)
ALBUM_PAGES_NUMBER (HN 9 BL 1 "Page " "")
ALBUM_STAMP_IMG_SETTING (2.0 2.0 false)
PAGE_START
PAGE_TEXT_CENTRE (HB 12 "This is an intentionally very long centered album heading that exceeds a single US Letter content line and should wrap smoothly onto multiple lines without failing PDF rendering")
PAGE_TEXT (HN 10 "This left-aligned description line is also long enough to exceed the content width so we verify automatic line wrapping for PAGE_TEXT as well.")
PAGE_TEXT_RIGHT (HN 10 "Right-aligned long explanatory line that also exceeds the printable width and wraps cleanly inside the page margins.")
ROW_START_ES (HN 7 0.1)
STAMP_ADD (25 30 "1c" "First" "1900" "SG 1")
STAMP_ADD_BLANK (25 30)
STAMP_ADD_BLANK_IMG (25 30)
STAMP_ADD (25 30 "2c" "Last" "1900" "SG 2")
"#;
    let pages = render(source_bottom, dir.path(), &pdf_bottom)?;
    assert_eq!(pages, 1);
    assert!(
        fs::read(&pdf_bottom)
            .map_err(|e| e.to_string())?
            .starts_with(b"%PDF-")
    );

    // Also verify top-aligned legacy ALBUM_PAGES_NUMBER (TL/TC/TR) routes to header numbering.
    let pdf_top = dir.path().join("legacy_top.pdf");
    let source_top = source_bottom.replace(
        "ALBUM_PAGES_NUMBER (HN 9 BL 1",
        "ALBUM_PAGES_NUMBER (HN 9 TR 5",
    );
    let pages_top = render(&source_top, dir.path(), &pdf_top)?;
    assert_eq!(pages_top, 1);
    assert!(
        fs::read(&pdf_top)
            .map_err(|e| e.to_string())?
            .starts_with(b"%PDF-")
    );
    Ok(())
}

#[test]
fn oversized_single_stamp_booklet_scales_proportionally_to_fit_page_width() -> Result<()> {
    let dir = tempfile::tempdir().map_err(|e| e.to_string())?;
    let pdf_out = dir.path().join("oversized_booklet.pdf");
    let source = r#"STAMPALBUM 1
ALBUM_PAGES_SIZE (215.9 279.4)
ALBUM_PAGES_MARGINS (12.0 12.0 12.0 12.0)
ALBUM_PAGES_SPACING (4.0 4.0)
NATIVE_PAGE_START
PAGE_TEXT_CENTRE (HN 8 "Queen Juliana and Numeral - 1964-1972 - Booklet" 1.0)
ROW_START_ES (HN 6 0.1)
STAMP_ADD (232.0 47.0 "1" "Unfolded booklet 229 x 44 mm" "" "")
PAGE_VSPACE (6.0)
ROW_START_FS (HN 6 0.1 6.0)
STAMP_ADD (232.0 47.0 "1" "Fixed-space oversized single booklet" "" "")
"#;
    let pages = render(source, dir.path(), &pdf_out)?;
    assert_eq!(pages, 1);
    assert!(
        fs::read(&pdf_out)
            .map_err(|e| e.to_string())?
            .starts_with(b"%PDF-")
    );
    Ok(())
}

#[test]
fn row_align_immediately_after_row_start_applies_to_open_row() -> Result<()> {
    let dir = tempfile::tempdir().map_err(|e| e.to_string())?;
    let pdf_out = dir.path().join("row_align_open.pdf");
    let source = r#"STAMPALBUM 1
ALBUM_PAGES_SIZE (215.9 279.4)
ALBUM_PAGES_MARGINS (12.0 12.0 12.0 12.0)
ALBUM_PAGES_SPACING (4.0 4.0)
NATIVE_PAGE_START
ROW_START_ES (HN 6 0.2)
COLOR_STAMP_BORDER (black)
NATIVE_STAMP_BACKGROUND (white)
ROW_ALIGN_TOP
STAMP_ADD (25.0 30.0 "55C" "Perf 10.5 x 11" "" "")
STAMP_HEADING_VA (HB 9 "Scott 1064")
"#;
    let pages = render(source, dir.path(), &pdf_out)?;
    assert_eq!(pages, 1);
    assert!(
        fs::read(&pdf_out)
            .map_err(|e| e.to_string())?
            .starts_with(b"%PDF-")
    );
    Ok(())
}

#[test]
fn native_stamp_box_size_adjust_delta_adds_relative_to_global_adjust_and_restores() -> Result<()> {
    let dir = tempfile::tempdir().map_err(|e| e.to_string())?;
    let source = r#"STAMPALBUM 1
ALBUM_PAGES_SIZE (215.9 279.4)
ALBUM_PAGES_MARGINS (12.0 12.0 12.0 12.0)
ALBUM_PAGES_SPACING (4.0 4.0)
STAMP_BOXES_SIZE_ADJUST (2.0)
NATIVE_PAGE_START
ROW_START_ES (HN 6 0.2)
NATIVE_STAMP_SETTINGS_SAVE
NATIVE_STAMP_BOX_SIZE_ADJUST_DELTA (4.0)
STAMP_ADD (30.0 20.0 "1" "Enlarged stamp" "" "")
NATIVE_STAMP_SETTINGS_RESTORE
STAMP_ADD (30.0 20.0 "2" "Normal stamp" "" "")
"#;
    let (_, pages) = build_pages_with_config(source, dir.path(), None)?;
    assert_eq!(pages.len(), 1);
    assert_eq!(pages[0].frames.len(), 2);
    let (first_bounds, _, _) = pages[0].frames[0];
    let (second_bounds, _, _) = pages[0].frames[1];
    // First stamp: 30 + 2 (global) + 4 (delta) = 36 mm wide, 20 + 2 + 4 = 26 mm tall
    assert!(((first_bounds.right - first_bounds.left) - 36.0).abs() < 0.01);
    assert!(((first_bounds.top - first_bounds.bottom) - 26.0).abs() < 0.01);
    // Second stamp restored to global adjust: 30 + 2 = 32 mm wide, 20 + 2 = 22 mm tall
    assert!(((second_bounds.right - second_bounds.left) - 32.0).abs() < 0.01);
    assert!(((second_bounds.top - second_bounds.bottom) - 22.0).abs() < 0.01);
    Ok(())
}

#[test]
fn native_stamp_image_policy_inherit_preserves_album_padding_and_grayscale() -> Result<()> {
    let dir = tempfile::tempdir().map_err(|e| e.to_string())?;
    let img = dir.path().join("stamp.png");
    image::RgbImage::from_pixel(60, 40, image::Rgb([100, 140, 180]))
        .save(&img)
        .map_err(|e| e.to_string())?;
    let source = r#"STAMPALBUM 1
ALBUM_PAGES_SIZE (215.9 279.4)
ALBUM_PAGES_MARGINS (12.0 12.0 12.0 12.0)
ALBUM_PAGES_SPACING (4.0 4.0)
ALBUM_STAMP_IMG_NEW_SETTING (3.0 3.0 true)
ALBUM_STAMP_IMG_ASPECT_RATIO (true)
ALBUM_STAMP_IMG_GREYSCALE_ON
NATIVE_PAGE_START
ROW_START_ES (HN 6 0.2)
NATIVE_STAMP_SETTINGS_SAVE
NATIVE_STAMP_IMAGE_POLICY (INHERIT INHERIT INHERIT NO_STRETCH INHERIT INHERIT INHERIT)
STAMP_ADD_IMG (36.0 28.0 "stamp.png" "25c" "" "")
NATIVE_STAMP_SETTINGS_RESTORE
"#;
    let (_, pages) = build_pages_with_config(source, dir.path(), None)?;
    assert_eq!(pages[0].images.len(), 1);
    let opts = pages[0].images[0].options;
    assert_eq!(opts.padding_unit, ImagePaddingUnit::Millimetres);
    assert!((opts.padding_horizontal - 3.0).abs() < 0.01);
    assert!((opts.padding_vertical - 3.0).abs() < 0.01);
    assert!(!opts.stretch_small, "explicit NO_STRETCH must take effect");
    assert_eq!(opts.aspect_ratio, ImageAspectRatio::Preserve);
    assert!(
        opts.grayscale,
        "album GREYSCALE_ON must be preserved via INHERIT"
    );
    assert!(opts.visible);
    Ok(())
}

#[test]
fn imageless_stamp_add_renders_inside_and_side_labels() -> Result<()> {
    let dir = tempfile::tempdir().map_err(|e| e.to_string())?;
    let pdf_out = dir.path().join("imageless_labels.pdf");
    let source = r#"STAMPALBUM 1
ALBUM_PAGES_SIZE (215.9 279.4)
ALBUM_PAGES_MARGINS (12.0 12.0 12.0 12.0)
ALBUM_PAGES_SPACING (4.0 4.0)
NATIVE_PAGE_START
ROW_START_ES (HN 6 0.2)
STAMP_ADD (40.0 32.0 "25c" "No image yet" "" "")
NATIVE_STAMP_IMAGE_LABEL (HN 7.0 black "Top Inside" "Bottom Inside")
NATIVE_STAMP_IMAGE_SIDE_LABEL (HN 4.0 black 14 2 "Perf 14 x 13.5 comb perforation" "Wmk Crown")
"#;
    let (_, pages) = build_pages_with_config(source, dir.path(), None)?;
    let texts: Vec<String> = pages[0]
        .text
        .iter()
        .flat_map(|t| t.lines.iter().map(|l| l.text.clone()))
        .collect();
    assert!(texts.iter().any(|t| t.contains("Top Inside")));
    assert!(texts.iter().any(|t| t.contains("Bottom Inside")));
    assert!(texts.iter().any(|t| t.contains("Perf 14")));
    assert!(texts.iter().any(|t| t.contains("Wmk Crown")));
    let pages = render(source, dir.path(), &pdf_out)?;
    assert_eq!(pages, 1);
    Ok(())
}

#[test]
fn auto_expand_renders_long_article_labels_within_us_letter_margins_and_preserves_image_size()
-> Result<()> {
    let temp = tempfile::tempdir().map_err(|e| e.to_string())?;
    let img_dir = temp.path().join("images");
    fs::create_dir_all(&img_dir).map_err(|e| e.to_string())?;
    let img_path = img_dir.join("sg1104.png");
    image::RgbImage::from_pixel(360, 250, image::Rgb([45, 95, 165]))
        .save(&img_path)
        .map_err(|e| e.to_string())?;

    let above_txt = "This is a dedicated showcase article above the stamp explaining the 1970 New Civil Law commemorative issue designed by Jurriaan Schrofer.";
    let below_txt = "Printed by Joh. Enschede in multicolor photogravure on phosphorescent paper with comb perforation and issued on January 13, 1970 in the Netherlands.";
    let left_txt = "Left side margin note describing perforation 14 and variety details for collectors studying this issue.";
    let right_txt = "Right side margin note describing paper type, watermark status, and catalog cross-references across catalogs.";

    let source = format!(
        concat!(
            "STAMPALBUM 1\n",
            "ALBUM_PAGES_SIZE (215.9 279.4)\n",
            "ALBUM_PAGES_MARGINS (15.0 15.0 15.0 15.0)\n",
            "ALBUM_PAGES_SPACING (4.0 4.0)\n",
            "ALBUM_PAGES_BORDER (0.5 0.1 0.0 1.0)\n",
            "ALBUM_STAMP_IMG_ASPECT_RATIO (false)\n",
            "ALBUM_STAMP_IMG_NEW_SETTING (4.4 5.4 false)\n",
            "STAMP_BOXES_SIZE_ADJUST (3.0)\n",
            "PAGE_START\n",
            "ROW_START_ES (HN 6 0.2)\n",
            "NATIVE_STAMP_SETTINGS_SAVE\n",
            "NATIVE_STAMP_BACKGROUND (#5c6bc0)\n",
            "STAMP_INNER_BORDER (1.0 0.2)\n",
            "NATIVE_STAMP_BOX_SIZE_ADJUST_DELTA (4.0)\n",
            "NATIVE_STAMP_AUTO_EXPAND (ON)\n",
            "STAMP_ADD_IMG (36.0 25.0 \"images/sg1104.png\" \"25C\" \"30,334,500\" \"0.29\")\n",
            "STAMP_HEADING (HN 7 \"SG : 1104\")\n",
            "NATIVE_STAMP_IMAGE_LABEL (TS 10.0 black \"{above}\" \"{below}\")\n",
            "NATIVE_STAMP_IMAGE_SIDE_LABEL (TS 10.0 black 18.0 10 \"{left}\" \"{right}\")\n",
            "NATIVE_STAMP_SETTINGS_RESTORE\n",
        ),
        above = above_txt,
        below = below_txt,
        left = left_txt,
        right = right_txt,
    );

    let (_settings, pages) = build_pages_with_config(&source, temp.path(), None)?;
    assert_eq!(pages.len(), 1);
    let page = &pages[0];
    assert_eq!(page.images.len(), 1);
    let frame = page.images[0].box_bounds;
    let frame_w = frame.right - frame.left;
    let frame_h = frame.top - frame.bottom;
    assert!(
        frame_w > 60.0,
        "expected expanded frame width > 60mm, got {frame_w}"
    );
    assert!(
        frame_h > 32.0,
        "expected expanded frame height > 32mm original, got {frame_h}"
    );
    assert!(frame.left >= page.layout.content_bounds.left - 1e-4);
    assert!(frame.right <= page.layout.content_bounds.right + 1e-4);
    let prepared = page.images[0].prepare(&page.layout)?;
    assert_eq!(prepared.labels.len(), 4);
    let img_w = prepared.image_bounds.right - prepared.image_bounds.left;
    let img_h = prepared.image_bounds.top - prepared.image_bounds.bottom;
    assert!(
        img_w <= 35.0,
        "stamp image should stay near physical size, got {img_w}"
    );
    assert!(
        img_h <= 22.0,
        "stamp image should stay near physical size, got {img_h}"
    );
    Ok(())
}

#[test]
fn auto_expand_moves_to_fresh_page_when_remaining_space_is_insufficient() -> Result<()> {
    let temp = tempfile::tempdir().map_err(|e| e.to_string())?;
    let img_dir = temp.path().join("images");
    fs::create_dir_all(&img_dir).map_err(|e| e.to_string())?;
    let img_path = img_dir.join("sg.png");
    image::RgbImage::from_pixel(200, 140, image::Rgb([45, 95, 165]))
        .save(&img_path)
        .map_err(|e| e.to_string())?;

    let long_para = "Detailed collector monograph explaining plate varieties, gum types, watermarks, printing history, postal usage, and archival provenance for this stamp. ".repeat(3);
    let source = format!(
        concat!(
            "STAMPALBUM 1\n",
            "ALBUM_PAGES_SIZE (215.9 279.4)\n",
            "ALBUM_PAGES_MARGINS (15.0 15.0 15.0 15.0)\n",
            "ALBUM_PAGES_SPACING (4.0 4.0)\n",
            "ALBUM_PAGES_BORDER (0.5 0.1 0.0 1.0)\n",
            "PAGE_START\n",
            "PAGE_VSPACE (210.0)\n",
            "ROW_START_ES (HN 6 0.2)\n",
            "NATIVE_STAMP_SETTINGS_SAVE\n",
            "NATIVE_STAMP_AUTO_EXPAND (ON)\n",
            "STAMP_ADD_IMG (36.0 25.0 \"images/sg.png\" \"25C\" \"Desc\" \"\")\n",
            "NATIVE_STAMP_IMAGE_LABEL (TS 10.0 black \"{p}\" \"{p}\")\n",
            "NATIVE_STAMP_SETTINGS_RESTORE\n",
        ),
        p = long_para.trim(),
    );

    let (_settings, pages) = build_pages_with_config(&source, temp.path(), None)?;
    assert_eq!(
        pages.len(),
        2,
        "auto-expanded showcase should move cleanly to a fresh page"
    );
    assert_eq!(pages[1].images.len(), 1);
    let prepared = pages[1].images[0].prepare(&pages[1].layout)?;
    assert_eq!(prepared.labels.len(), 2);
    Ok(())
}

#[test]
fn oversized_labels_auto_assemble_without_explicit_flag_and_split_row_cleanly() -> Result<()> {
    let dir = tempfile::tempdir().map_err(|e| e.to_string())?;
    let img_path = dir.path().join("stamp_auto.png");
    image::RgbImage::from_pixel(360, 250, image::Rgb([70, 110, 180]))
        .save(&img_path)
        .map_err(|e| e.to_string())?;

    let long_above = "Professor E. M. Meijers (1880-1954), author of the Dutch New Civil Code, commemorated in 1970 with photogravure multicolor printing by Joh. Enschede.";
    let long_below = "Issued 13 January 1970, 25c face value, phosphorescent paper, perforation 14, total print run 30,334,500 stamps designed by Jurriaan Schrofer.";
    let long_left = "Catalog references: Mi NL 934, Sn NL 480, Sg NL 1104, Yt NL 906, AFA NL 934.";
    let long_right = "Themes: Law, Famous People, Dutch History, Commemorative Emission.";

    let input = dir.path().join("auto_assemble.stampalbum");
    let source = format!(
        concat!(
            "STAMPALBUM 1\n",
            "ALBUM_PAGES_SIZE (215.9 279.4)\n",
            "ALBUM_PAGES_MARGINS (15.0 15.0 15.0 15.0)\n",
            "ALBUM_PAGES_SPACING (4.0 6.0)\n",
            "ALBUM_PAGES_BORDER (0.5 0.1 0.0 1.0)\n",
            "PAGE_START\n",
            "ROW_START_FS (HN 6 0.2 4.0)\n",
            "STAMP_ADD (30 30 \"Before\" \"\" \"\" \"\")\n",
            "NATIVE_STAMP_SETTINGS_SAVE\n",
            "STAMP_ADD_IMG (40 30 \"stamp_auto.png\" \"25c\" \"\" \"SG 1104\")\n",
            "NATIVE_STAMP_IMAGE_LABEL (HB 9 black \"{above}\" \"{below}\")\n",
            "NATIVE_STAMP_IMAGE_SIDE_LABEL (HN 8 black 30 6 \"{left}\" \"{right}\")\n",
            "NATIVE_STAMP_SETTINGS_RESTORE\n",
            "STAMP_ADD (30 30 \"After\" \"\" \"\" \"\")\n",
        ),
        above = long_above,
        below = long_below,
        left = long_left,
        right = long_right,
    );
    std::fs::write(&input, &source).map_err(|e| e.to_string())?;

    let (_, pages) = build_pages_with_config(&source, dir.path(), None)?;
    assert_eq!(pages.len(), 1);
    let page = &pages[0];
    assert_eq!(page.frames.len(), 3, "all 3 stamps must be rendered");
    // The middle customized stamp is placed on its own row between Before and After
    let before_frame = page.frames[0].0;
    let featured_frame = page.frames[1].0;
    let after_frame = page.frames[2].0;
    assert!(
        featured_frame.top < before_frame.bottom,
        "auto-assembled stamp should be placed cleanly on its own row below preceding neighbor"
    );
    assert!(
        after_frame.top < featured_frame.bottom,
        "following neighbor should be placed cleanly on its own row below auto-assembled stamp"
    );
    let feat_w = featured_frame.right - featured_frame.left;
    let feat_h = featured_frame.top - featured_frame.bottom;
    assert!(
        feat_w > 40.0,
        "expected frame width to auto-expand beyond 40 mm, got {feat_w:.1}"
    );
    assert!(
        feat_h > 30.0,
        "expected frame height to auto-expand beyond 30 mm, got {feat_h:.1}"
    );
    assert!(featured_frame.left >= page.layout.content_bounds.left - 0.01);
    assert!(featured_frame.right <= page.layout.content_bounds.right + 0.01);

    let prepared_img = page.images[0].prepare(&page.layout)?;
    let img_w = prepared_img.image_bounds.right - prepared_img.image_bounds.left;
    let img_h = prepared_img.image_bounds.top - prepared_img.image_bounds.bottom;
    assert!(
        img_w <= 40.0 + 0.1 && img_h <= 30.0 + 0.1,
        "image must stay capped at physical size, got {img_w:.1}x{img_h:.1}"
    );
    Ok(())
}

#[test]
fn overflow_page_before_subsequent_native_page_start_succeeds_and_updates_page_totals() -> Result<()>
{
    let temp = tempfile::tempdir().map_err(|e| e.to_string())?;
    let images_dir = temp.path().join("images");
    std::fs::create_dir_all(&images_dir).map_err(|e| e.to_string())?;
    image::RgbImage::from_pixel(160, 40, image::Rgb([70, 110, 180]))
        .save(images_dir.join("pane.png"))
        .map_err(|e| e.to_string())?;

    let source = concat!(
        "STAMPALBUM 1\n",
        "NATIVE_PAGE_SIZE (216.0 279.4)\n",
        "NATIVE_PAGE_MARGINS (10.0 10.0 10.0 10.0)\n",
        "NATIVE_PAGE_BORDER (0.10 0.50 0.10 1.00)\n",
        "NATIVE_PAGE_SPACING (3.0 3.0)\n",
        "ALBUM_PAGES_FOOTER_NUMBER (HN 8 C 1 \"Page \" \" of $PAGES$\")\n",
        "NATIVE_PAGE_START\n",
        "PAGE_TEXT_CENTRE (HN 8 \"Berlin buildings\" 1.0)\n",
        "PAGE_VSPACE (120.0)\n",
        "ROW_START_ES (HN 6 0.1)\n",
        "NATIVE_STAMP_SETTINGS_SAVE\n",
        "NATIVE_STAMP_BOX_SIZE_ADJUST_DELTA (40.00)\n",
        "NATIVE_STAMP_AUTO_EXPAND (ON)\n",
        "STAMP_ADD_IMG (163.0 43.0 \"images/pane.png\" \"10 DM\" \"First pane\" \"\")\n",
        "NATIVE_STAMP_SETTINGS_RESTORE\n",
        "ROW_START_ES (HN 6 0.1)\n",
        "NATIVE_STAMP_SETTINGS_SAVE\n",
        "NATIVE_STAMP_BOX_SIZE_ADJUST_DELTA (40.00)\n",
        "NATIVE_STAMP_AUTO_EXPAND (ON)\n",
        "STAMP_ADD_IMG (163.0 43.0 \"images/pane.png\" \"10 DM\" \"Second pane overflows\" \"\")\n",
        "NATIVE_STAMP_SETTINGS_RESTORE\n",
        "NATIVE_PAGE_START\n",
        "NATIVE_PAGE_SIZE (216.0 279.4)\n",
        "PAGE_TEXT_CENTRE (HN 8 \"Berlin buildings (continued)\" 1.0)\n",
        "ROW_START_ES (HN 6 0.1)\n",
        "NATIVE_STAMP_SETTINGS_SAVE\n",
        "NATIVE_STAMP_BOX_SIZE_ADJUST_DELTA (40.00)\n",
        "NATIVE_STAMP_AUTO_EXPAND (ON)\n",
        "STAMP_ADD_IMG (163.0 43.0 \"images/pane.png\" \"10 DM\" \"Third pane\" \"\")\n",
        "NATIVE_STAMP_SETTINGS_RESTORE\n",
    );

    let (_settings, pages) = build_pages_with_config(source, temp.path(), None)?;
    assert_eq!(
        pages.len(),
        3,
        "2 explicit NATIVE_PAGE_START pages plus 1 auto-expanded overflow page must yield 3 pages"
    );
    for (idx, page) in pages.iter().enumerate() {
        let footer = page
            .layout
            .footer_number
            .as_ref()
            .ok_or("expected footer_number on every page")?;
        let expected = format!("Page {} of 3", idx + 1);
        let actual: String = footer
            .lines
            .iter()
            .map(|l| l.text.as_str())
            .collect::<Vec<_>>()
            .join(" ");
        assert_eq!(
            actual,
            expected,
            "page {} footer must reflect final post-overflow total page count",
            idx + 1
        );
    }

    let pdf_out = temp.path().join("overflow_total.pdf");
    let count = render(source, temp.path(), &pdf_out)?;
    assert_eq!(count, 3);
    assert!(pdf_out.exists());
    Ok(())
}

#[test]
fn native_stamp_image_rotate_applies_per_stamp_survives_image_policy_and_restores_cleanly()
-> Result<()> {
    let temp = tempfile::tempdir().map_err(|e| e.to_string())?;
    let images_dir = temp.path().join("images");
    std::fs::create_dir_all(&images_dir).map_err(|e| e.to_string())?;
    image::RgbImage::from_pixel(120, 40, image::Rgb([30, 90, 160]))
        .save(images_dir.join("sheet.png"))
        .map_err(|e| e.to_string())?;

    let source = concat!(
        "STAMPALBUM 1\n",
        "NATIVE_PAGE_SIZE (215.9 279.4)\n",
        "NATIVE_PAGE_MARGINS (15.0 15.0 15.0 15.0)\n",
        "NATIVE_PAGE_BORDER (0.5 0.1 0.0 1.0)\n",
        "NATIVE_PAGE_SPACING (4.0 4.0)\n",
        "NATIVE_PAGE_START\n",
        "ROW_START_ES (HN 6 0.2)\n",
        "NATIVE_STAMP_SETTINGS_SAVE\n",
        "NATIVE_STAMP_BACKGROUND (black)\n",
        "NATIVE_STAMP_IMAGE_ROTATE (90)\n",
        "NATIVE_STAMP_IMAGE_POLICY (INHERIT INHERIT INHERIT INHERIT INHERIT GRAYSCALE INHERIT)\n",
        "STAMP_ADD_IMG (20.0 50.0 \"images/sheet.png\" \"10c\" \"Rotated 90\" \"\")\n",
        "NATIVE_STAMP_SETTINGS_RESTORE\n",
        "NATIVE_STAMP_SETTINGS_SAVE\n",
        "NATIVE_STAMP_BACKGROUND (ivory)\n",
        "NATIVE_STAMP_IMAGE_ROTATE (45)\n",
        "STAMP_ADD_IMG (50.0 50.0 \"images/sheet.png\" \"20c\" \"Rotated 45\" \"\")\n",
        "NATIVE_STAMP_SETTINGS_RESTORE\n",
        "STAMP_ADD_IMG (50.0 20.0 \"images/sheet.png\" \"30c\" \"Restored 0\" \"\")\n",
    );

    let (_settings, pages) = build_pages_with_config(source, temp.path(), None)?;
    assert_eq!(pages.len(), 1);
    let page = &pages[0];
    assert_eq!(page.images.len(), 3);

    // Stamp 1: 90° rotation survived NATIVE_STAMP_IMAGE_POLICY and picked up black background fill
    assert!((page.images[0].options.rotation_deg - 90.0).abs() < 1e-6);
    assert!(page.images[0].options.grayscale);
    assert_eq!(page.images[0].options.rotation_fill_rgb, Some([0, 0, 0]));
    let prep0 = page.images[0].prepare(&page.layout)?;
    let img0 = prep0.image.as_ref().ok_or("expected rotated 90 image")?;
    assert_eq!((img0.width(), img0.height()), (40, 120));

    // Stamp 2: 45° rotation with ivory background fill
    assert!((page.images[1].options.rotation_deg - 45.0).abs() < 1e-6);
    assert!(!page.images[1].options.grayscale);
    assert_eq!(
        page.images[1].options.rotation_fill_rgb,
        Some([255, 255, 240])
    );
    let prep1 = page.images[1].prepare(&page.layout)?;
    let img1 = prep1.image.as_ref().ok_or("expected rotated 45 image")?;
    assert_eq!(img1.width(), img1.height());

    // Stamp 3: restored cleanly to 0° landscape
    assert!((page.images[2].options.rotation_deg - 0.0).abs() < 1e-6);
    let prep2 = page.images[2].prepare(&page.layout)?;
    let img2 = prep2.image.as_ref().ok_or("expected restored 0 image")?;
    assert_eq!((img2.width(), img2.height()), (120, 40));

    let pdf_out = temp.path().join("rotated_stamps.pdf");
    let count = render(source, temp.path(), &pdf_out)?;
    assert_eq!(count, 1);
    assert!(pdf_out.exists());
    Ok(())
}

#[test]
fn tall_rotated_stamp_with_large_box_adjust_and_long_caption_auto_fits_page_height() -> Result<()> {
    let temp = tempfile::tempdir().map_err(|e| e.to_string())?;
    let images_dir = temp.path().join("images");
    std::fs::create_dir_all(&images_dir).map_err(|e| e.to_string())?;
    image::RgbImage::from_pixel(160, 40, image::Rgb([60, 90, 150]))
        .save(images_dir.join("berlin_pane.png"))
        .map_err(|e| e.to_string())?;

    // Reproduces Berlin 1950 DE-BE MHB1B.3: 160x40 pane rotated 90° -> 43x163 + 40mm adjust = 203mm box,
    // plus a 23mm series header and a 20-line Colnect caption that previously exceeded US Letter height.
    let long_caption = r"\n\n\nwith Michel Nr.\n5xHB1/5xHB2/10xHB3/10xHB4\nB=all ridges not\nperforated HAN:16032.50\nCatalog: Mi:DE-BE MHB1B.3;\nThemes: Gates,Monuments,Horses,City Halls,Schools,Education,Parks,Buildings;\nPrinting type: Typography;\nFormat: Full Pane;\nEmission: Definitive;\nDesigners: Alfred Goldammer;\nPrinters: Bundesdruckerei Berlin;\nColors: Red,Black,Yellowish green,Bright\nyellow brown,Lilac black;\nWatermark: DEUTSCHE POST\nDiagonal Multiple [SR];\nIssued: 1950;\nSize: 160 x 40 mm;\nFace value: 10 DM - German\nmark;\nScore: 77.5 (Accuracy: Very\nLow)";
    let source = format!(
        concat!(
            "STAMPALBUM 1\n",
            "NATIVE_PAGE_SIZE (216.0 279.4)\n",
            "NATIVE_PAGE_MARGINS (10.0 10.0 10.0 10.0)\n",
            "NATIVE_PAGE_BORDER (0.10 0.50 0.10 1.00)\n",
            "NATIVE_PAGE_SPACING (3.0 3.0)\n",
            "NATIVE_PAGE_START\n",
            "PAGE_VSPACE (1)\n",
            "PAGE_TEXT_CENTRE (HN 8 \"Berlin buildings\" 1.0)\n",
            "PAGE_TEXT_CENTRE (TN 8 \"1950\" 1.0)\n",
            "PAGE_TEXT_CENTRE (TN 8 \"Watermark: DEUTSCHE POST\" 1.0)\n",
            "PAGE_TEXT_CENTRE (TN 8 \"Perforation: 14\" 1.0)\n",
            "PAGE_TEXT_CENTRE (TN 8 \"Engraving: Bundesdruckerei Berlin\" 1.0)\n",
            "PAGE_TEXT_CENTRE (TN 8 \"Design: Alfred Goldammer\" 1.0)\n",
            "PAGE_VSPACE (2)\n",
            "ROW_START_ES (HN 6 0.1)\n",
            "NATIVE_STAMP_SETTINGS_SAVE\n",
            "NATIVE_STAMP_BOX_SIZE_ADJUST_DELTA (40.00)\n",
            "NATIVE_STAMP_AUTO_EXPAND (ON)\n",
            "NATIVE_STAMP_IMAGE_ROTATE (90)\n",
            "STAMP_ADD_IMG (43.0 163.0 \"images/berlin_pane.png\" \"10 DM\" \"{cap}\" \"\")\n",
            "STAMP_HEADING_VA (HN 6 \"Michel : DE-BE MHB1B.3 \\n Berlin Buildings \\n Perforation: 14\")\n",
            "NATIVE_STAMP_SETTINGS_RESTORE\n",
            "NATIVE_PAGE_START\n",
            "PAGE_TEXT_CENTRE (HN 8 \"Berlin buildings (no auto-expand)\" 1.0)\n",
            "ROW_START_ES (HN 6 0.1)\n",
            "NATIVE_STAMP_SETTINGS_SAVE\n",
            "NATIVE_STAMP_BOX_SIZE_ADJUST_DELTA (40.00)\n",
            "NATIVE_STAMP_IMAGE_ROTATE (90)\n",
            "STAMP_ADD_IMG (43.0 163.0 \"images/berlin_pane.png\" \"10 DM\" \"{cap}\" \"\")\n",
            "STAMP_HEADING_VA (HN 6 \"Michel : DE-BE MHB1B.3 \\n Berlin Buildings \\n Perforation: 14\")\n",
            "NATIVE_STAMP_SETTINGS_RESTORE\n",
        ),
        cap = long_caption,
    );

    let (_settings, pages) = build_pages_with_config(&source, temp.path(), None)?;
    assert_eq!(
        pages.len(),
        2,
        "both tall 90-degree rotated panes should fit cleanly under their series headers without orphaned pages or height errors"
    );
    for (idx, page) in pages.iter().enumerate() {
        assert_eq!(
            page.frames.len(),
            1,
            "page {} should contain its rotated frame",
            idx + 1
        );
        let frame = page.frames[0].0;
        assert!(frame.bottom >= page.layout.content_bounds.bottom - 0.01);
        assert!(frame.top <= page.layout.content_bounds.top + 0.01);
    }

    let pdf_out = temp.path().join("berlin_rotated_tall.pdf");
    let count = render(&source, temp.path(), &pdf_out)?;
    assert_eq!(count, 2);
    assert!(pdf_out.exists());
    Ok(())
}

#[test]
fn convert_txt_to_stampalbum_rotates_native_dimensions_while_txt_stays_unrotated() -> Result<()> {
    let temp = tempfile::tempdir().map_err(|e| e.to_string())?;
    let images_dir = temp.path().join("images");
    std::fs::create_dir_all(&images_dir).map_err(|e| e.to_string())?;
    image::RgbImage::from_pixel(160, 40, image::Rgb([40, 90, 150]))
        .save(images_dir.join("sheet.png"))
        .map_err(|e| e.to_string())?;

    // Classic AlbumEasy .txt keeps unrotated (160.0 x 40.0) dimensions on every stamp,
    // while # NATIVE_STAMP_STYLE carries rotation metadata for .stampalbum conversion.
    let txt_source = concat!(
        "ALBUM_PAGES_SIZE (215.9 279.4)\n",
        "ALBUM_PAGES_MARGINS (15.0 15.0 15.0 15.0)\n",
        "ALBUM_PAGES_BORDER (0.5 0.1 0.0 1.0)\n",
        "ALBUM_PAGES_SPACING (4.0 4.0)\n",
        "PAGE_START\n",
        "ROW_START_ES (HN 6 0.2)\n",
        "# NATIVE_STAMP_STYLE {\"image_rotation_deg\":90.0,\"rotation_adjust_dimensions\":true}\n",
        "STAMP_ADD_IMG (160.0 40.0 \"images/sheet.png\" \"10c\" \"Swap 90\" \"\")\n",
        "# NATIVE_STAMP_STYLE {\"image_rotation_deg\":45.0,\"rotation_adjust_dimensions\":true}\n",
        "STAMP_ADD_IMG (40.0 30.0 \"images/sheet.png\" \"20c\" \"Diag 45\" \"\")\n",
        "# NATIVE_STAMP_STYLE {\"image_rotation_deg\":90.0,\"rotation_adjust_dimensions\":false}\n",
        "STAMP_ADD_IMG (60.0 30.0 \"images/sheet.png\" \"30c\" \"Keep Box\" \"\")\n",
        "ROW_START_ES (HN 6 0.2)\n",
        "STAMP_ADD_IMG (30.0 120.0 \"images/sheet.png\" \"A\" \"\" \"\")\n",
        "# NATIVE_STAMP_STYLE {\"image_rotation_deg\":90.0,\"rotation_adjust_dimensions\":true}\n",
        "STAMP_ADD_IMG (30.0 120.0 \"images/sheet.png\" \"B\" \"\" \"\")\n",
        "STAMP_ADD_IMG (30.0 120.0 \"images/sheet.png\" \"C\" \"\" \"\")\n",
        "STAMP_ADD_IMG (30.0 120.0 \"images/sheet.png\" \"D\" \"\" \"\")\n",
    );
    let txt_path = temp.path().join("classic.txt");
    let stampalbum_path = temp.path().join("native.stampalbum");
    std::fs::write(&txt_path, txt_source).map_err(|e| e.to_string())?;

    let _report = convert_txt_to_stampalbum(&txt_path, &stampalbum_path)?;
    let converted = std::fs::read_to_string(&stampalbum_path).map_err(|e| e.to_string())?;

    // Classic .txt was never mutated.
    assert!(txt_source.contains("STAMP_ADD_IMG (160.0 40.0 \"images/sheet.png\""));
    // .stampalbum rotated 90° swapped 160.0 40.0 -> 40.0 160.0
    assert!(
        converted.contains("STAMP_ADD_IMG (40.0 160.0 \"images/sheet.png\" \"10c\" \"Swap 90\""),
        "expected 90-degree rotated box in .stampalbum:\n{converted}"
    );
    // .stampalbum rotated 45° expanded 40.0 30.0 -> 49.5 49.5
    assert!(
        converted.contains("STAMP_ADD_IMG (49.5 49.5 \"images/sheet.png\" \"20c\" \"Diag 45\""),
        "expected 45-degree rotated bounding box in .stampalbum:\n{converted}"
    );
    // rotation_adjust_dimensions = false left 60.0 30.0 untouched
    assert!(
        converted.contains("STAMP_ADD_IMG (60.0 30.0 \"images/sheet.png\" \"30c\" \"Keep Box\""),
        "expected unadjusted box when rotation_adjust_dimensions=false:\n{converted}"
    );
    // Multi-stamp row that widened past page width after rotating stamp B must split and render cleanly.
    let pdf_out = temp.path().join("converted_rotated.pdf");
    let count = render(&converted, temp.path(), &pdf_out)?;
    assert!(count >= 1);
    assert!(pdf_out.exists());
    Ok(())
}

#[test]
fn width_only_overflow_scales_frame_width_and_height_proportionally() -> Result<()> {
    let temp = tempfile::tempdir().map_err(|e| e.to_string())?;
    let images_dir = temp.path().join("images");
    std::fs::create_dir_all(&images_dir).map_err(|e| e.to_string())?;
    image::RgbImage::from_pixel(300, 40, image::Rgb([50, 110, 170]))
        .save(images_dir.join("wide_strip.png"))
        .map_err(|e| e.to_string())?;

    // Rotated 300x40 mm frame (aspect ratio 7.5:1) overflows usable US Letter width (~185.9 mm)
    // while easily fitting page height. Both width and height must scale proportionally.
    let source = concat!(
        "STAMPALBUM 1\n",
        "NATIVE_PAGE_SIZE (215.9 279.4)\n",
        "NATIVE_PAGE_MARGINS (15.0 15.0 15.0 15.0)\n",
        "NATIVE_PAGE_BORDER (0.5 0.1 0.0 1.0)\n",
        "NATIVE_PAGE_SPACING (4.0 4.0)\n",
        "ALBUM_STAMP_IMG_ASPECT_RATIO (FALSE)\n",
        "NATIVE_PAGE_START\n",
        "ROW_START_ES (HN 6 0.2)\n",
        "NATIVE_STAMP_SETTINGS_SAVE\n",
        "NATIVE_STAMP_IMAGE_ROTATE (180)\n",
        "STAMP_ADD_IMG (300.0 40.0 \"images/wide_strip.png\" \"\" \"\" \"\")\n",
        "NATIVE_STAMP_SETTINGS_RESTORE\n",
    );

    let (_settings, pages) = build_pages_with_config(source, temp.path(), None)?;
    assert_eq!(pages.len(), 1);
    assert_eq!(pages[0].frames.len(), 1);
    let frame = pages[0].frames[0].0;
    let w = frame.right - frame.left;
    let h = frame.top - frame.bottom;
    let usable_w = pages[0].layout.content_bounds.right - pages[0].layout.content_bounds.left;
    assert!(
        w <= usable_w + 1e-4,
        "frame width {w} must fit usable width {usable_w}"
    );
    let expected_ratio = 300.0 / 40.0;
    let actual_ratio = w / h;
    assert!(
        (actual_ratio - expected_ratio).abs() < 0.05,
        "expected proportional scaling preserving {expected_ratio:.2}:1 aspect ratio, got {w:.2}x{h:.2} ({actual_ratio:.2}:1)"
    );
    Ok(())
}

#[test]
fn rotated_row_preflight_accounts_for_shared_va_heading_height() -> Result<()> {
    let temp = tempfile::tempdir().map_err(|e| e.to_string())?;
    let images_dir = temp.path().join("images");
    std::fs::create_dir_all(&images_dir).map_err(|e| e.to_string())?;
    image::RgbImage::from_pixel(60, 150, image::Rgb([70, 120, 90]))
        .save(images_dir.join("tall.png"))
        .map_err(|e| e.to_string())?;

    // Page usable height on US Letter (279.4 - 30 margins - ~3.2 border - ~8 spacing) ≈ 238 mm.
    // First row consumes ~80 mm so ~158 mm remains.
    // Second row has a 150 mm rotated frame with NO heading beside a 30 mm frame with a tall
    // multi-line STAMP_HEADING_VA (~20 mm). Because STAMP_HEADING_VA reserves shared max_above
    // for all frames in the row, total vertical span is ~170 mm > 158 mm remaining, so preflight
    // must advance to page 2 rather than failing inside stamp_heading::layout_row.
    let source = concat!(
        "STAMPALBUM 1\n",
        "NATIVE_PAGE_SIZE (215.9 279.4)\n",
        "NATIVE_PAGE_MARGINS (15.0 15.0 15.0 15.0)\n",
        "NATIVE_PAGE_BORDER (0.5 0.1 0.0 1.0)\n",
        "NATIVE_PAGE_SPACING (4.0 4.0)\n",
        "NATIVE_PAGE_START\n",
        "ROW_START_ES (HN 6 0.2)\n",
        "STAMP_ADD (40.0 78.0 \"\" \"\" \"\" \"\")\n",
        "ROW_START_ES (HN 6 0.2)\n",
        "NATIVE_STAMP_SETTINGS_SAVE\n",
        "NATIVE_STAMP_IMAGE_ROTATE (180)\n",
        "STAMP_ADD_IMG (60.0 150.0 \"images/tall.png\" \"\" \"\" \"\")\n",
        "NATIVE_STAMP_SETTINGS_RESTORE\n",
        "STAMP_ADD (30.0 30.0 \"\" \"\" \"\" \"\")\n",
        "STAMP_HEADING_VA (HN 10 \"Line 1\\nLine 2\\nLine 3\\nLine 4\\nLine 5\")\n",
    );

    let (_settings, pages) = build_pages_with_config(source, temp.path(), None)?;
    assert_eq!(
        pages.len(),
        2,
        "mixed STAMP_HEADING_VA rotated row (150mm + ~20mm shared heading > ~158mm remaining) should advance cleanly to page 2"
    );
    assert_eq!(pages[0].frames.len(), 1);
    assert_eq!(pages[1].frames.len(), 2);

    let pdf_out = temp.path().join("va_heading_preflight.pdf");
    let count = render(source, temp.path(), &pdf_out)?;
    assert_eq!(count, 2);
    assert!(pdf_out.exists());
    Ok(())
}

#[test]
fn rotated_rows_with_page_centering_and_trailing_vspace_paginate_cleanly() -> Result<()> {
    let temp = tempfile::tempdir().map_err(|e| e.to_string())?;
    let images_dir = temp.path().join("images");
    std::fs::create_dir_all(&images_dir).map_err(|e| e.to_string())?;
    image::RgbImage::from_pixel(160, 40, image::Rgb([60, 90, 150]))
        .save(images_dir.join("pane.png"))
        .map_err(|e| e.to_string())?;

    // Reproduces Berlin-1950-2026.txt: classic .txt packed two unrotated 163x43 panes
    // onto Page 1 with # PAGE_CENTERING / PAGE_VSPACE (8.7) between them, and a third
    // pane on Page 2 with # PAGE_CENTERING / PAGE_VSPACE (60).
    let txt_source = concat!(
        "ALBUM_PAGES_SIZE (216.0 279.4)\n",
        "ALBUM_PAGES_MARGINS (10.0 10.0 10.0 10.0)\n",
        "ALBUM_PAGES_BORDER (0.10 0.50 0.10 1.00)\n",
        "ALBUM_PAGES_SPACING (3.0 3.0)\n",
        "PAGE_START\n",
        "# PAGE_CENTERING\n",
        "PAGE_VSPACE (8.7)\n",
        "PAGE_TEXT_CENTRE (HN 8 \"Berlin buildings\" 1.0)\n",
        "PAGE_VSPACE (2)\n",
        "ROW_START_ES (HN 6 0.1)\n",
        "# NATIVE_STAMP_STYLE {\"box_size_adjust_mm\":40.0,\"feature_box_auto_expand\":true,\"image_rotation_deg\":270.0,\"rotation_adjust_dimensions\":true}\n",
        "STAMP_ADD_IMG (163.0 43.0 \"images/pane.png\" \"10 DM\" \"Line 1\\nLine 2\\nLine 3\\nLine 4\\nLine 5\\nLine 6\\nLine 7\\nLine 8\" \"\")\n",
        "STAMP_HEADING_VA (HN 6 \"Michel : DE-BE MHB1B.3\")\n",
        "# PAGE_CENTERING\n",
        "PAGE_VSPACE (8.7)\n",
        "ROW_START_ES (HN 6 0.1)\n",
        "# NATIVE_STAMP_STYLE {\"box_size_adjust_mm\":40.0,\"feature_box_auto_expand\":true,\"image_rotation_deg\":270.0,\"rotation_adjust_dimensions\":true}\n",
        "STAMP_ADD_IMG (163.0 43.0 \"images/pane.png\" \"10 DM\" \"Line 1\\nLine 2\\nLine 3\\nLine 4\\nLine 5\\nLine 6\\nLine 7\\nLine 8\" \"\")\n",
        "STAMP_HEADING_VA (HN 6 \"Michel : DE-BE MHB1B.4\")\n",
        "PAGE_START\n",
        "# PAGE_CENTERING\n",
        "PAGE_VSPACE (60)\n",
        "PAGE_TEXT_CENTRE (HN 8 \"Berlin buildings\" 1.0)\n",
        "PAGE_VSPACE (2)\n",
        "ROW_START_ES (HN 6 0.1)\n",
        "# NATIVE_STAMP_STYLE {\"box_size_adjust_mm\":40.0,\"feature_box_auto_expand\":true,\"image_rotation_deg\":270.0,\"rotation_adjust_dimensions\":true}\n",
        "STAMP_ADD_IMG (163.0 43.0 \"images/pane.png\" \"10 DM\" \"Line 1\\nLine 2\\nLine 3\\nLine 4\\nLine 5\\nLine 6\\nLine 7\\nLine 8\" \"\")\n",
        "STAMP_HEADING_VA (HN 6 \"Michel : DE-BE MHB1B.5\")\n",
    );
    let txt_path = temp.path().join("berlin.txt");
    let stampalbum_path = temp.path().join("berlin.stampalbum");
    std::fs::write(&txt_path, txt_source).map_err(|e| e.to_string())?;

    let _report = convert_txt_to_stampalbum(&txt_path, &stampalbum_path)?;
    let converted = std::fs::read_to_string(&stampalbum_path).map_err(|e| e.to_string())?;
    assert!(
        !converted.contains("PAGE_VSPACE (60)"),
        "stale PAGE_CENTERING spacer should be stripped from rotated page:\n{converted}"
    );
    assert!(
        !converted.contains("PAGE_VSPACE (8.7)"),
        "stale PAGE_CENTERING spacer should be stripped from rotated page:\n{converted}"
    );

    let (_settings, pages) = build_pages_with_config(&converted, temp.path(), None)?;
    assert_eq!(
        pages.len(),
        3,
        "each tall rotated pane should get its own page with no blank pages"
    );
    for (idx, page) in pages.iter().enumerate() {
        assert_eq!(
            page.frames.len(),
            1,
            "page {} should contain 1 rotated frame",
            idx + 1
        );
    }

    // Even if an existing .stampalbum retains explicit PAGE_VSPACE (8.7) and a following
    // PAGE_TEXT_CENTRE / unrotated row right after a full-page rotated stamp, rendering
    // must clamp the trailing spacer and paginate cleanly instead of failing.
    let direct_source = concat!(
        "STAMPALBUM 1\n",
        "NATIVE_PAGE_SIZE (216.0 279.4)\n",
        "NATIVE_PAGE_MARGINS (10.0 10.0 10.0 10.0)\n",
        "NATIVE_PAGE_BORDER (0.10 0.50 0.10 1.00)\n",
        "NATIVE_PAGE_SPACING (3.0 3.0)\n",
        "NATIVE_PAGE_START\n",
        "PAGE_TEXT_CENTRE (HN 8 \"Berlin buildings\" 1.0)\n",
        "PAGE_VSPACE (2)\n",
        "ROW_START_ES (HN 6 0.1)\n",
        "NATIVE_STAMP_SETTINGS_SAVE\n",
        "NATIVE_STAMP_BOX_SIZE_ADJUST_DELTA (40.00)\n",
        "NATIVE_STAMP_AUTO_EXPAND (ON)\n",
        "NATIVE_STAMP_IMAGE_ROTATE (270)\n",
        "STAMP_ADD_IMG (43.0 163.0 \"images/pane.png\" \"10 DM\" \"Line 1\\nLine 2\\nLine 3\\nLine 4\\nLine 5\\nLine 6\\nLine 7\\nLine 8\\nLine 9\\nLine 10\" \"\")\n",
        "STAMP_HEADING_VA (HN 6 \"Michel : DE-BE MHB1B.3\")\n",
        "NATIVE_STAMP_SETTINGS_RESTORE\n",
        "PAGE_VSPACE (8.7)\n",
        "PAGE_TEXT_CENTRE (HN 8 \"Next Series\" 1.0)\n",
        "ROW_START_ES (HN 6 0.1)\n",
        "STAMP_ADD (30.0 30.0 \"\" \"\" \"\" \"\")\n",
    );
    let (_settings2, pages2) = build_pages_with_config(direct_source, temp.path(), None)?;
    assert_eq!(pages2.len(), 2);
    assert_eq!(pages2[0].frames.len(), 1);
    assert_eq!(pages2[1].frames.len(), 1);
    Ok(())
}

#[test]
fn page_centering_preserved_when_native_overrides_are_inactive_or_zero() -> Result<()> {
    let temp = tempfile::tempdir().map_err(|e| e.to_string())?;
    let txt_source = concat!(
        "ALBUM_PAGES_SIZE (215.9 279.4)\n",
        "ALBUM_PAGES_MARGINS (15.0 15.0 15.0 15.0)\n",
        "ALBUM_PAGES_BORDER (0.5 0.1 0.0 1.0)\n",
        "ALBUM_PAGES_SPACING (4.0 4.0)\n",
        "PAGE_START\n",
        "# PAGE_CENTERING\n",
        "PAGE_VSPACE (12.5)\n",
        "ROW_START_ES (HN 6 0.2)\n",
        "NATIVE_STAMP_SETTINGS_SAVE\n",
        "NATIVE_STAMP_AUTO_EXPAND (OFF)\n",
        "NATIVE_STAMP_IMAGE_ROTATE (0)\n",
        "STAMP_ADD (40.0 30.0 \"\" \"\" \"\" \"\")\n",
        "NATIVE_STAMP_SETTINGS_RESTORE\n",
        "PAGE_START\n",
        "# PAGE_CENTERING\n",
        "PAGE_VSPACE (18.0)\n",
        "ROW_START_ES (HN 6 0.2)\n",
        "NATIVE_STAMP_SETTINGS_SAVE\n",
        "NATIVE_STAMP_IMAGE_ROTATE (90)\n",
        "NATIVE_STAMP_IMAGE_ROTATE (0)\n",
        "STAMP_ADD (40.0 30.0 \"\" \"\" \"\" \"\")\n",
        "NATIVE_STAMP_SETTINGS_RESTORE\n",
    );
    let txt_path = temp.path().join("inactive_overrides.txt");
    let out_path = temp.path().join("inactive_overrides.stampalbum");
    std::fs::write(&txt_path, txt_source).map_err(|e| e.to_string())?;

    let _report = convert_txt_to_stampalbum(&txt_path, &out_path)?;
    let converted = std::fs::read_to_string(&out_path).map_err(|e| e.to_string())?;
    assert!(
        converted.contains("PAGE_VSPACE (12.5)"),
        "OFF/0 native commands must preserve PAGE_CENTERING spacer:\n{converted}"
    );
    assert!(
        converted.contains("PAGE_VSPACE (18.0)"),
        "rotation reset to 0 before STAMP_ADD must preserve PAGE_CENTERING spacer:\n{converted}"
    );
    Ok(())
}

#[test]
fn paragraph_body_preserves_page_centering_vspace_and_native_override_text() -> Result<()> {
    let temp = tempfile::tempdir().map_err(|e| e.to_string())?;
    let txt_source = concat!(
        "ALBUM_PAGES_SIZE (215.9 279.4)\n",
        "ALBUM_PAGES_MARGINS (15.0 15.0 15.0 15.0)\n",
        "ALBUM_PAGES_BORDER (0.5 0.1 0.0 1.0)\n",
        "ALBUM_PAGES_SPACING (4.0 4.0)\n",
        "PAGE_START\n",
        "# PAGE_CENTERING\n",
        "PAGE_VSPACE (15.0)\n",
        "PAGE_TEXT_PARAGRAPH_START (HN 8 LEFT 0.0 1.0)\n",
        "Documentation note mentioning NATIVE_STAMP_IMAGE_ROTATE (90)\n",
        "NATIVE_STAMP_AUTO_EXPAND (ON)\n",
        "PAGE_TEXT_PARAGRAPH_END\n",
        "ROW_START_ES (HN 6 0.2)\n",
        "STAMP_ADD (40.0 30.0 \"\" \"\" \"\" \"\")\n",
        "PAGE_START\n",
        "# PAGE_CENTERING\n",
        "PAGE_VSPACE (25.0)\n",
        "PAGE_TEXT_PARAGRAPH_START (HN 8 LEFT 0.0 1.0)\n",
        "# PAGE_CENTERING\n",
        "PAGE_VSPACE (10.0)\n",
        "PAGE_TEXT_PARAGRAPH_END\n",
        "ROW_START_ES (HN 6 0.2)\n",
        "# NATIVE_STAMP_STYLE {\"image_rotation_deg\":90.0,\"rotation_adjust_dimensions\":true}\n",
        "STAMP_ADD (40.0 30.0 \"\" \"\" \"\" \"\")\n",
    );
    let txt_path = temp.path().join("paragraph_directives.txt");
    let out_path = temp.path().join("paragraph_directives.stampalbum");
    std::fs::write(&txt_path, txt_source).map_err(|e| e.to_string())?;

    let _report = convert_txt_to_stampalbum(&txt_path, &out_path)?;
    let converted = std::fs::read_to_string(&out_path).map_err(|e| e.to_string())?;
    assert!(
        converted.contains("PAGE_VSPACE (15.0)"),
        "override text inside paragraph body must not trigger PAGE_CENTERING stripping:\n{converted}"
    );
    assert!(
        !converted.contains("PAGE_VSPACE (25.0)"),
        "real top-of-page PAGE_CENTERING spacer on rotated page should still be stripped:\n{converted}"
    );
    assert!(
        converted.contains("# PAGE_CENTERING\nPAGE_VSPACE (10.0)\nPAGE_TEXT_PARAGRAPH_END"),
        "literal # PAGE_CENTERING and PAGE_VSPACE inside paragraph text must be preserved:\n{converted}"
    );
    Ok(())
}

#[test]
fn physical_dims_marker_rotates_only_physical_stamp_before_reapplying_clearance() -> Result<()> {
    let temp = tempfile::tempdir().map_err(|e| e.to_string())?;
    let txt_source = concat!(
        "ALBUM_PAGES_SIZE (215.9 279.4)\n",
        "ALBUM_PAGES_MARGINS (15.0 15.0 15.0 15.0)\n",
        "ALBUM_PAGES_BORDER (0.5 0.1 0.0 1.0)\n",
        "ALBUM_PAGES_SPACING (4.0 4.0)\n",
        "PAGE_START\n",
        "ROW_START_ES (HN 6 0.2)\n",
        "# NATIVE_STAMP_PHYSICAL_DIMS 40.00 30.00 6.00 2.00\n",
        "# NATIVE_STAMP_STYLE {\"image_rotation_deg\":90.0,\"rotation_adjust_dimensions\":true}\n",
        "STAMP_ADD_IMG (46.0 32.0 \"images/s1.png\" \"10c\" \"90 deg\" \"\")\n",
        "# NATIVE_STAMP_PHYSICAL_DIMS 40.00 30.00 6.00 2.00\n",
        "# NATIVE_STAMP_STYLE {\"image_rotation_deg\":45.0,\"rotation_adjust_dimensions\":true}\n",
        "STAMP_ADD_IMG (46.0 32.0 \"images/s2.png\" \"20c\" \"45 deg\" \"\")\n",
    );
    let txt_path = temp.path().join("physical_dims.txt");
    let out_path = temp.path().join("physical_dims.stampalbum");
    std::fs::write(&txt_path, txt_source).map_err(|e| e.to_string())?;

    let _report = convert_txt_to_stampalbum(&txt_path, &out_path)?;
    let converted = std::fs::read_to_string(&out_path).map_err(|e| e.to_string())?;
    assert!(
        !converted.contains("# NATIVE_STAMP_PHYSICAL_DIMS"),
        "internal physical dims marker should be consumed during conversion:\n{converted}"
    );
    assert!(
        converted.contains("STAMP_ADD_IMG (36.0 42.0 \"images/s1.png\""),
        "90 deg rotation of 40x30 physical stamp with 6/2 clearance must yield 36.0 x 42.0 (not 32.0 x 46.0):\n{converted}"
    );
    // 45 deg: 40*cos(45)+30*sin(45) = 49.4975 -> +6.0 = 55.5, +2.0 = 51.5
    assert!(
        converted.contains("STAMP_ADD_IMG (55.5 51.5 \"images/s2.png\""),
        "45 deg rotation of 40x30 physical stamp with 6/2 clearance must yield 55.5 x 51.5:\n{converted}"
    );
    Ok(())
}

#[test]
fn page_column_mode_scopes_left_and_right_bounds_and_resumes_below_taller_column() -> Result<()> {
    let dir = tempfile::tempdir().map_err(|e| e.to_string())?;
    let source = r#"
ALBUM_PAGES_SIZE (215.9 279.4)
ALBUM_PAGES_MARGINS (15.0 15.0 15.0 15.0)
ALBUM_PAGES_SPACING (3.0 3.0)
PAGE_START
PAGE_COLUMN_START (60.0 4.0 3.0 3.0 4.0)
ROW_START_FS (HN 7 0.2 4.0)
STAMP_ADD (26.0 30.0 "Left" "" "1" "")
PAGE_COLUMN_NEXT
ROW_START_FS (HN 7 0.2 4.0)
STAMP_ADD (26.0 60.0 "Tall Right" "" "2" "")
PAGE_COLUMN_STOP
PAGE_RULE_H (0.2 0.0 2.0)
"#;
    let (_settings, parsed_pages) = build_pages_with_config(source, dir.path(), None)?;
    assert_eq!(parsed_pages.len(), 1);
    let page = &parsed_pages[0];
    let cb = page.layout.content_bounds;
    let h_space = page.settings.spacing().horizontal_mm();
    let col_ref_left = (cb.left - h_space).max(page.layout.margin_bounds.left);
    let col_ref_right = (cb.right + h_space).min(page.layout.margin_bounds.right);
    let split_x = col_ref_left + (col_ref_right - col_ref_left) * 0.60;

    assert_eq!(page.frames.len(), 2);
    let left_frame = page.frames[0].0;
    let right_frame = page.frames[1].0;

    assert!(
        left_frame.left >= col_ref_left + 4.0 - 0.01 && left_frame.right <= split_x - 3.0 + 0.01,
        "left stamp frame {:?} should sit inside left 60% column [{}, {}]",
        left_frame,
        col_ref_left + 4.0,
        split_x - 3.0
    );
    assert!(
        right_frame.left >= split_x + 3.0 - 0.01 && right_frame.right <= col_ref_right - 4.0 + 0.01,
        "right stamp frame {:?} should sit inside right 40% column [{}, {}]",
        right_frame,
        split_x + 3.0,
        col_ref_right - 4.0
    );
    assert!(
        (left_frame.top - right_frame.top).abs() < 0.01,
        "left and right columns should start at identical top Y"
    );

    assert_eq!(page.rules.len(), 1);
    let ((rule_left, rule_y), (rule_right, _), _, _) = page.rules[0];
    assert!(
        (rule_left - cb.left).abs() < 0.01 && (rule_right - cb.right).abs() < 0.01,
        "rule after PAGE_COLUMN_STOP should span full content width"
    );
    assert!(
        rule_y < right_frame.bottom,
        "rule after PAGE_COLUMN_STOP (y={rule_y}) must sit below the taller right column bottom ({})",
        right_frame.bottom
    );
    Ok(())
}

#[test]
fn stamp_text_expand_footprint_renders_wider_lines_than_wrap_to_frame() -> Result<()> {
    let dir = tempfile::tempdir().map_err(|e| e.to_string())?;
    let source = r#"
ALBUM_PAGES_SIZE (215.9 279.4)
ALBUM_PAGES_MARGINS (15.0 15.0 15.0 15.0)
ALBUM_PAGES_BORDER (0.5 0.1 0.0 1.0)
ALBUM_PAGES_SPACING (6.0 6.0)
PAGE_START
ROW_START_ES (HN 6 0.1)
STAMP_ADD (39.0 28.0 "30c" "" "Name: Quotation of Thorbecke, J.R. - Coil;\nCatalog: Mi: NL 989R | NVP: NL 1009R;\nColnect link: https://colnect.com/stamps/stamp/496634;\nBlack number on the back. Note that the control number may not remain on used stamps after soaking." "0.29\n0.29")
STAMP_HEADING_VA (HN 6 "StampWorld : 989R \n Quotation of Thorbecke, J.R. - Coil")
"#;

    let write_cfg = |name: &str,
                     policy: &str,
                     pct: f64|
     -> Result<crate::config::EffectiveNativePdfConfig> {
        let cfg_file = dir.path().join(name);
        fs::write(
            &cfg_file,
            format!(
                "[native_pdf.stamp_text]\nenabled = true\nwidth_policy = \"{policy}\"\nexpanded_width_limit = \"percent\"\nexpanded_width_value = {pct}\n"
            ),
        )
        .map_err(|e| e.to_string())?;
        crate::config::load_effective_native_pdf_config(
            cfg_file.to_str().ok_or("non-utf8 config path")?,
        )
    };

    let cfg_100 = write_cfg("wrap100.toml", "wrap_to_frame", 100.0)?;
    let cfg_140 = write_cfg("expand140.toml", "expand_footprint", 140.0)?;

    let (_s1, pages_100) = build_pages_with_config(source, dir.path(), Some(&cfg_100))?;
    let (_s2, pages_140) = build_pages_with_config(source, dir.path(), Some(&cfg_140))?;

    let caption_lines = |pages: &[ImportedPdfPage]| -> Vec<(String, f64)> {
        pages[0]
            .text
            .iter()
            .find(|block| block.lines.iter().any(|l| l.text.contains("Black number")))
            .map(|block| {
                block
                    .lines
                    .iter()
                    .map(|l| (l.text.clone(), l.width_mm))
                    .collect()
            })
            .unwrap_or_default()
    };

    let lines_100 = caption_lines(&pages_100);
    let lines_140 = caption_lines(&pages_140);
    assert!(
        lines_140.len() < lines_100.len(),
        "expand_footprint 140% ({} lines) should produce fewer wrapped caption lines than wrap_to_frame ({} lines):\n140%: {:?}\n100%: {:?}",
        lines_140.len(),
        lines_100.len(),
        lines_140,
        lines_100
    );

    let max_w_100 = lines_100.iter().map(|(_, w)| *w).fold(0.0, f64::max);
    let max_w_140 = lines_140.iter().map(|(_, w)| *w).fold(0.0, f64::max);
    assert!(
        max_w_100 <= 39.01,
        "wrap_to_frame caption lines must fit within 39mm frame, got {max_w_100:.2}mm"
    );
    assert!(
        max_w_140 > 45.0 && max_w_140 <= 39.0 * 1.40 + 0.05,
        "expand_footprint 140% should use the expanded width up to 54.6mm, got {max_w_140:.2}mm"
    );

    let desc_lines_140: Vec<&String> = lines_140
        .iter()
        .filter(|(t, _)| {
            t.contains("Black number") || t.contains("control number") || t.contains("soaking")
        })
        .map(|(t, _)| t)
        .collect();
    assert_eq!(
        desc_lines_140.len(),
        2,
        "description under 140% expand_footprint should wrap into 2 wide lines, got: {desc_lines_140:?}"
    );
    Ok(())
}

#[test]
fn stamp_text_expand_footprint_clamps_wide_booklet_to_page_and_column_bounds() -> Result<()> {
    let dir = tempfile::tempdir().map_err(|e| e.to_string())?;
    let cfg_file = dir.path().join("expand140.toml");
    fs::write(
        &cfg_file,
        "[native_pdf.stamp_text]\nenabled = true\nwidth_policy = \"expand_footprint\"\nexpanded_width_limit = \"percent\"\nexpanded_width_value = 140.0\n",
    )
    .map_err(|e| e.to_string())?;
    let cfg_140 = crate::config::load_effective_native_pdf_config(
        cfg_file.to_str().ok_or("non-utf8 config path")?,
    )?;

    // Exact Netherlands 1972 booklet geometry (MH11yb: 160x47mm -> 140% would be 224mm > US Letter 215.9mm).
    let booklet_source = r#"
ALBUM_PAGES_SIZE (215.9 279.4)
ALBUM_PAGES_MARGINS (10.0 10.0 10.0 10.0)
NATIVE_PAGE_BORDER (0.1 0.5 0.1 1.0)
ALBUM_PAGES_SPACING (3.0 3.0)
PAGE_START
ROW_START_ES (HN 6 0.1)
STAMP_ADD (160.0 47.0 "Booklet" "" "Text: : 30c brief tot en met 20 g - 25c briefkaart - 20c drukwerk tot en met 20 g - op het postkantoor ligt voor u een volledige tarievenlijst.' Watermark is horizontal over the entire booklet. So individual 30c Queen Juliana from this booklet has vertical watermark.\nName: Queen Juliana, Type 'En Profile' and Numerals;" "")
STAMP_HEADING_VA (HN 6 "Michel : MH11yb \n Queen Juliana, Type 'En Profile' and Numerals — Extra Long Booklet Heading That Would Exceed Page Borders If Unclamped At 140 Percent Width")
ROW_START_JS (HN 6 0.1)
STAMP_ADD (70.0 30.0 "Left" "" "Justified left-edge wide stamp caption that must stay strictly inside the left page border even when expand_footprint is set to 140 percent." "")
STAMP_ADD (70.0 30.0 "Right" "" "Justified right-edge wide stamp caption that must stay strictly inside the right page border even when expand_footprint is set to 140 percent." "")
"#;

    let (_s, pages) = build_pages_with_config(booklet_source, dir.path(), Some(&cfg_140))?;
    let page = &pages[0];
    let cb = page.layout.content_bounds;
    let content_w = cb.right - cb.left;
    assert!(
        (content_w - 184.5).abs() < 0.1,
        "expected content_bounds width ~184.5mm, got {content_w:.2}mm"
    );

    for block in &page.text {
        for line in &block.lines {
            assert!(
                line.left_mm >= cb.left - 0.05 && line.left_mm + line.width_mm <= cb.right + 0.05,
                "text line '{}' [{:.2}..{:.2}] (w={:.2}mm) escaped content_bounds [{:.2}..{:.2}]",
                line.text,
                line.left_mm,
                line.left_mm + line.width_mm,
                line.width_mm,
                cb.left,
                cb.right
            );
        }
    }

    let booklet_caption = page
        .text
        .iter()
        .find(|b| b.lines.iter().any(|l| l.text.contains("30c brief")))
        .ok_or("missing booklet caption block")?;
    let desc_lines = booklet_caption
        .lines
        .iter()
        .filter(|l| !l.text.starts_with("Name:"))
        .count();
    assert!(
        desc_lines >= 2,
        "booklet description should wrap into >= 2 lines inside content_bounds, got {desc_lines}: {:?}",
        booklet_caption.lines
    );

    // Also verify clamping inside a 2-column PAGE_COLUMN_START layout.
    let col_source = r#"
ALBUM_PAGES_SIZE (215.9 279.4)
ALBUM_PAGES_MARGINS (10.0 10.0 10.0 10.0)
NATIVE_PAGE_BORDER (0.1 0.5 0.1 1.0)
ALBUM_PAGES_SPACING (3.0 3.0)
PAGE_START
PAGE_COLUMN_START (50 3 3 3 3)
ROW_START_ES (HN 6 0.1)
STAMP_ADD (78.0 30.0 "Col" "" "Wide booklet caption inside a half-page column that would expand to 109mm at 140 percent and overflow into the neighboring column if not clamped to column bounds." "")
PAGE_COLUMN_STOP
"#;
    let (_s2, col_pages) = build_pages_with_config(col_source, dir.path(), Some(&cfg_140))?;
    let col_page = &col_pages[0];
    let col_cb = col_page.layout.content_bounds;
    let mid_x = (col_cb.left + col_cb.right) / 2.0;
    let col_caption = col_page
        .text
        .iter()
        .find(|b| b.lines.iter().any(|l| l.text.contains("half-page column")))
        .ok_or("missing column caption block")?;
    for line in &col_caption.lines {
        assert!(
            line.left_mm >= col_cb.left - 0.05 && line.left_mm + line.width_mm <= mid_x + 0.05,
            "column caption line '{}' [{:.2}..{:.2}] overflowed left column [{:.2}..{:.2}]",
            line.text,
            line.left_mm,
            line.left_mm + line.width_mm,
            col_cb.left,
            mid_x
        );
    }

    Ok(())
}

#[test]
fn convert_txt_to_stampalbum_backs_up_existing_stampalbum_before_overwrite() -> Result<()> {
    let dir = tempfile::tempdir().map_err(|e| e.to_string())?;
    let txt_path = dir.path().join("Netherlands.txt");
    let out_path = dir.path().join("Netherlands.stampalbum");

    let make_src = |title: &str| {
        format!(
            "ALBUM_PAGES_SIZE (215.9 279.4)\n             ALBUM_PAGES_MARGINS (15.0 15.0 15.0 15.0)\n             PAGE_START\n             PAGE_TEXT (HB 12 \"{title}\")\n"
        )
    };

    // First conversion: no prior .stampalbum, so no backup should be created.
    std::fs::write(&txt_path, make_src("Version One")).map_err(|e| e.to_string())?;
    convert_txt_to_stampalbum(&txt_path, &out_path)?;
    let backups_after_first: Vec<String> = std::fs::read_dir(dir.path())
        .map_err(|e| e.to_string())?
        .filter_map(|e| e.ok())
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|name| name.contains(".created-") && name.ends_with(".stampalbum"))
        .collect();
    assert!(
        backups_after_first.is_empty(),
        "first write should not create a backup, found: {backups_after_first:?}"
    );
    let first_content = std::fs::read_to_string(&out_path).map_err(|e| e.to_string())?;
    assert!(first_content.contains("Version One"));

    // Second conversion: existing .stampalbum must be copied to a timestamped backup.
    std::fs::write(&txt_path, make_src("Version Two")).map_err(|e| e.to_string())?;
    convert_txt_to_stampalbum(&txt_path, &out_path)?;
    let backups_after_second: Vec<std::path::PathBuf> = std::fs::read_dir(dir.path())
        .map_err(|e| e.to_string())?
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .filter(|p| {
            p.file_name().and_then(|n| n.to_str()).is_some_and(|n| {
                n.starts_with("Netherlands.created-") && n.ends_with(".stampalbum")
            })
        })
        .collect();
    assert_eq!(
        backups_after_second.len(),
        1,
        "second write should create 1 timestamped .stampalbum backup: {backups_after_second:?}"
    );
    let backup_1_content =
        std::fs::read_to_string(&backups_after_second[0]).map_err(|e| e.to_string())?;
    assert_eq!(
        backup_1_content, first_content,
        "backup must preserve the exact prior .stampalbum content"
    );
    let second_content = std::fs::read_to_string(&out_path).map_err(|e| e.to_string())?;
    assert!(second_content.contains("Version Two"));

    // Third conversion (potentially same second): must keep a second distinct backup.
    std::fs::write(&txt_path, make_src("Version Three")).map_err(|e| e.to_string())?;
    convert_txt_to_stampalbum(&txt_path, &out_path)?;
    let backups_after_third: Vec<std::path::PathBuf> = std::fs::read_dir(dir.path())
        .map_err(|e| e.to_string())?
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .filter(|p| {
            p.file_name().and_then(|n| n.to_str()).is_some_and(|n| {
                n.starts_with("Netherlands.created-") && n.ends_with(".stampalbum")
            })
        })
        .collect();
    assert_eq!(
        backups_after_third.len(),
        2,
        "third write should preserve both backups even within the same second: {backups_after_third:?}"
    );
    let third_content = std::fs::read_to_string(&out_path).map_err(|e| e.to_string())?;
    assert!(third_content.contains("Version Three"));

    Ok(())
}

#[test]
fn shaped_stamp_commands_honor_trailing_no_frame_argument() -> Result<()> {
    let dir = tempfile::tempdir().map_err(|e| e.to_string())?;
    let source = "\
STAMPALBUM 1
NATIVE_PAGE_SIZE (215.9 279.4)
NATIVE_PAGE_MARGINS (15.0 15.0 15.0 15.0)
NATIVE_PAGE_SPACING (5.0 5.0)
NATIVE_PAGE_START
ROW_START_FS (HN 6 0.2 6.0)
STAMP_ADD_DIAMOND (28 20 \"\" \"\" \"Framed\" \"\")
STAMP_ADD_DIAMOND (28 20 \"\" \"\" \"Frameless\" \"\" NO_FRAME)
STAMP_ADD_TRIANGLE (28 24 \"\" \"\" \"TriNoFrame\" \"\" NO_FRAME)
STAMP_ADD_TRIANGLE (28 24 \"\" \"\" \"FlatNoFrame\" \"\" 4.0 NO_FRAME)
";
    let (_settings, pages) = build_pages_with_config(source, dir.path(), None)?;
    assert_eq!(pages.len(), 1);
    // Only the first (framed) STAMP_ADD_DIAMOND should emit a shaped outer border path;
    // the three NO_FRAME shaped stamps must suppress their outer frames.
    assert_eq!(
        pages[0].inner_borders.len(),
        1,
        "expected only 1 outer shaped border when 3 of 4 shaped stamps pass NO_FRAME"
    );
    assert!(pages[0].frames.is_empty());
    Ok(())
}
