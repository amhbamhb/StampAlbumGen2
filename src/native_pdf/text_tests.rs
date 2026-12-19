use super::*;
use crate::native_pdf::config::NativePdfConfig;

#[test]
fn line_collisions_ignore_blank_lines_hints_and_touching_edges() -> Result<()> {
    let a = vec![PositionedTextLine {
        text: "A".into(),
        left_mm: 0.0,
        baseline_mm: 10.0,
        width_mm: 5.0,
    }];
    let bounds = Bounds {
        left: 0.0,
        right: 5.0,
        bottom: 9.0,
        top: 12.0,
    };
    let b = vec![PositionedTextLine {
        left_mm: 5.0,
        ..a[0].clone()
    }];
    assert!(!text_lines_overlap(&a, bounds, &b, bounds)?);
    let b = vec![PositionedTextLine {
        left_mm: 4.0,
        ..a[0].clone()
    }];
    assert!(text_lines_overlap(&a, bounds, &b, bounds)?);
    let b = vec![PositionedTextLine {
        baseline_mm: 13.0,
        ..a[0].clone()
    }];
    let upper = Bounds {
        bottom: 12.0,
        top: 15.0,
        ..bounds
    };
    assert!(!text_lines_overlap(&a, bounds, &b, upper)?);
    let b = vec![PositionedTextLine {
        text: " ".into(),
        ..a[0].clone()
    }];
    assert!(!text_lines_overlap(&a, bounds, &b, bounds)?);
    let b = vec![
        PositionedTextLine {
            text: " ".into(),
            baseline_mm: 15.0,
            ..a[0].clone()
        },
        PositionedTextLine {
            text: "B".into(),
            baseline_mm: 5.0,
            ..a[0].clone()
        },
    ];
    assert!(!text_lines_overlap(
        &a,
        bounds,
        &b,
        Bounds {
            bottom: 4.0,
            top: 17.0,
            ..bounds
        }
    )?);
    Ok(())
}

#[test]
fn measured_text_errors_are_plain_english_and_redacted() {
    let ctx = TextFieldContext {
        label: "Page header",
        font_section: "native_pdf.header",
        font_key: "font",
        size_section: "native_pdf.header",
        size_key: "size_pt",
        text_section: "native_pdf.header",
        text_key: "text",
        empty_hint: "Enter header text or set enabled = false in [native_pdf.header]",
    };

    let blank = MeasuredText::new_for_setting("HN", 8.0, "   ", ctx)
        .err()
        .unwrap_or_default();
    assert!(blank.contains("[native_pdf.header] -> text"), "{blank}");
    assert!(blank.contains("cannot be blank"), "{blank}");
    assert!(blank.contains("enabled = false"), "{blank}");
    assert!(blank.contains("Config Editor"), "{blank}");
    assert!(!blank.contains("WinAnsi"), "{blank}");

    let tab = MeasuredText::new_for_setting("HN", 8.0, "Netherlands\t1900", ctx)
        .err()
        .unwrap_or_default();
    assert!(tab.contains("[native_pdf.header] -> text"), "{tab}");
    assert!(
        tab.contains("tab or unsupported control character"),
        "{tab}"
    );
    assert!(!tab.contains("Netherlands"), "{tab}");

    let unsupported = MeasuredText::new_for_setting("HN", 8.0, "Secret ★ 漢字", ctx)
        .err()
        .unwrap_or_default();
    assert!(
        unsupported.contains("[native_pdf.header] -> text"),
        "{unsupported}"
    );
    assert!(unsupported.contains("U+2605"), "{unsupported}");
    assert!(unsupported.contains("U+6F22"), "{unsupported}");
    assert!(unsupported.contains("U+5B57"), "{unsupported}");
    assert!(!unsupported.contains("Secret"), "{unsupported}");
    assert!(!unsupported.contains('★'), "{unsupported}");

    let bad_font = MeasuredText::new_for_setting("Arial", 8.0, "Netherlands", ctx)
        .err()
        .unwrap_or_default();
    assert!(
        bad_font.contains("[native_pdf.header] -> font"),
        "{bad_font}"
    );
    assert!(bad_font.contains("HN, HB"), "{bad_font}");
    assert!(!bad_font.contains("Arial"), "{bad_font}");

    let bad_size = MeasuredText::new_for_setting("HN", 0.0, "Netherlands", ctx)
        .err()
        .unwrap_or_default();
    assert!(
        bad_size.contains("[native_pdf.header] -> size_pt"),
        "{bad_size}"
    );
    assert!(bad_size.contains("positive font size"), "{bad_size}");
}

#[test]
fn disabled_header_footer_and_title_allow_blank_text_while_enabled_reports_actionable_error()
-> Result<()> {
    let base = r#"
[page]
album_page_width_mm = 215.9
album_page_height_mm = 279.4
page_left_margin_mm = 15
page_right_margin_mm = 15
page_top_margin_mm = 15
page_bottom_margin_mm = 15
album_pages_spacing_h = 3
album_pages_spacing_v = 4
page_border_outer = 0.2
page_border_inner1 = 0
page_border_inner2 = 0
page_border_spacing = 0
[header]
album_pages_title_font = "HN"
album_pages_title_size = 10
album_pages_header_position = "C"
[colors]
color_album_border = "black"
color_album_header = "black"
color_album_footer = "black"
color_album_title = "black"
[native_pdf.proof]
page_count = 1
guide_enabled = false
guide_width_mm = 0.1
guide_colour = "green"
[native_pdf.header]
enabled = false
font = "HN"
size_pt = 8
position = "C"
text = ""
padding_mm = 0
minimum_height_mm = 0
[native_pdf.footer]
enabled = false
font = "HN"
size_pt = 8
position = "C"
text = ""
padding_mm = 0
minimum_height_mm = 0
[native_pdf.title]
enabled = false
text = ""
vspace_after_mm = 0
minimum_height_mm = 0
"#;
    let disabled = NativePdfConfig::from_toml(base)?;
    let page = disabled.page_settings.resolve(1)?;
    assert!(page.header.is_none());
    assert!(page.footer.is_none());
    assert!(page.title.is_none());

    let enabled_header = base.replace(
        "[native_pdf.header]\nenabled = false",
        "[native_pdf.header]\nenabled = true",
    );
    let err = NativePdfConfig::from_toml(&enabled_header)
        .err()
        .ok_or("enabled blank header must fail")?;
    assert!(err.contains("[native_pdf.header] -> text"), "{err}");
    assert!(err.contains("cannot be blank"), "{err}");
    assert!(err.contains("Config Editor"), "{err}");

    let enabled_footer = base.replace(
        "[native_pdf.footer]\nenabled = false",
        "[native_pdf.footer]\nenabled = true",
    );
    let err = NativePdfConfig::from_toml(&enabled_footer)
        .err()
        .ok_or("enabled blank footer must fail")?;
    assert!(err.contains("[native_pdf.footer] -> text"), "{err}");
    assert!(err.contains("cannot be blank"), "{err}");
    assert!(err.contains("Config Editor"), "{err}");
    Ok(())
}

#[test]
fn wrapped_to_width_preserves_explicit_breaks_overlong_words_and_exact_widths() -> Result<()> {
    let text = MeasuredText::new(
        "HN",
        8.0,
        "First  paragraph with   several words to wrap cleanly\n\nSupercalifragilisticexpialidocious end",
    )?;
    let wrapped = text.wrapped_to_width(25.0)?;
    // Blank line from explicit `\n\n` is preserved.
    assert!(
        wrapped
            .lines
            .iter()
            .any(|l| l.text.is_empty() && l.width_mm == 0.0),
        "expected preserved blank line in {:?}",
        wrapped.lines
    );
    // Every wrapped line must fit within 25.0 mm and match exact fresh measurement.
    for line in &wrapped.lines {
        assert!(
            line.width_mm <= 25.0 + 1e-9,
            "line {:?} exceeded 25mm: {}",
            line.text,
            line.width_mm
        );
        if !line.text.is_empty() {
            let fresh = text.with_text(&line.text)?;
            assert!(
                (fresh.lines[0].width_mm - line.width_mm).abs() < 1e-9,
                "width mismatch for {:?}: {} vs {}",
                line.text,
                line.width_mm,
                fresh.lines[0].width_mm
            );
        }
    }
    // Reconstructed text contains all original words without loss.
    let joined: String = wrapped
        .lines
        .iter()
        .map(|l| l.text.as_str())
        .collect::<Vec<_>>()
        .join(" ");
    assert!(joined.contains("First"));
    assert!(joined.contains("cleanly"));
    assert!(joined.contains("end"));

    // Width narrower than a single glyph still returns a clear error.
    let too_narrow = MeasuredText::new("HN", 12.0, "W")?.wrapped_to_width(0.1);
    assert!(
        too_narrow
            .err()
            .is_some_and(|e| e.contains("narrower than a single glyph"))
    );
    Ok(())
}
