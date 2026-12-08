//! Integration tests for unified `NATIVE_TEXT_BLOCK_START/END`, `COLOR_PAGE_TEXT` /
//! `COLOUR_PAGE_TEXT`, upgraded `PAGE_TEXT_PARAGRAPH_START`, and `text-block-v1` fixtures.

use stamp_album_gen2::native_pdf::albumeasy;
use std::fs;
use std::path::Path;

fn fixture_dir() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/albumeasy/text-block-v1")
}

#[test]
fn all_text_block_v1_fixtures_render_valid_pdfs() -> Result<(), String> {
    let dir = fixture_dir();
    let expected_cases = [
        ("basic-markdown", 1usize),
        ("justified-and-colours", 1),
        ("two-column-balanced", 1),
        ("three-column-newsletter", 1),
        ("manual-split-callout-box", 1),
        ("multipage-overflow", 2),
        ("all-in-one-compare", 7),
    ];

    for (stem, expected_pages) in expected_cases {
        let input = dir.join(format!("{stem}.stampalbum"));
        assert!(input.exists(), "Missing fixture file {}", input.display());
        let out_pdf = dir.join(format!("{stem}-native.pdf"));
        let pages = albumeasy::render_file(&input, &out_pdf)?;
        assert_eq!(
            pages, expected_pages,
            "{stem}.stampalbum: expected {expected_pages} page(s), got {pages}"
        );
        let doc = oxidize_pdf::parser::PdfDocument::open(&out_pdf)
            .map_err(|e| format!("{stem}-native.pdf: cannot open rendered PDF: {e}"))?;
        let parsed_pages = doc
            .page_count()
            .map_err(|e| format!("{stem}-native.pdf: cannot count PDF pages: {e}"))?
            as usize;
        assert_eq!(
            parsed_pages, expected_pages,
            "{stem}-native.pdf: PDF page_count mismatch"
        );
        // Verify commented_test_source recognizes every command with zero unsupported lines
        let src = fs::read_to_string(&input).map_err(|e| e.to_string())?;
        let (_, unsupported) = albumeasy::commented_test_source(&src)?;
        assert!(
            unsupported.is_empty(),
            "{stem}.stampalbum: unexpected unsupported commands: {unsupported:?}"
        );
    }
    Ok(())
}

#[test]
fn color_page_text_and_colour_page_text_affect_rendering_and_are_case_insensitive()
-> Result<(), String> {
    let temp = tempfile::tempdir().map_err(|e| e.to_string())?;
    let base = r#"STAMPALBUM 1
NATIVE_PAGE_SIZE (215.9 279.4)
NATIVE_PAGE_MARGINS (15.0 15.0 15.0 15.0)
NATIVE_PAGE_SPACING (6.0 6.0)
NATIVE_PAGE_START
PAGE_TEXT (HN 11 "Default Black Text" 3.0)
NATIVE_TEXT_BLOCK_START (font=TN size=11)
Paragraph inheriting page text colour.
NATIVE_TEXT_BLOCK_END
"#;
    let colored_us = r#"STAMPALBUM 1
NATIVE_PAGE_SIZE (215.9 279.4)
NATIVE_PAGE_MARGINS (15.0 15.0 15.0 15.0)
NATIVE_PAGE_SPACING (6.0 6.0)
NATIVE_PAGE_START
COLOR_PAGE_TEXT (#1E4A7A)
PAGE_TEXT (HN 11 "Default Black Text" 3.0)
NATIVE_TEXT_BLOCK_START (font=TN size=11)
Paragraph inheriting page text colour.
NATIVE_TEXT_BLOCK_END
"#;
    let colored_uk_mixed = colored_us.replace("COLOR_PAGE_TEXT", "CoLoUr_PaGe_TeXt");

    let pdf_base = temp.path().join("base.pdf");
    let pdf_us = temp.path().join("us.pdf");
    let pdf_uk = temp.path().join("uk.pdf");

    albumeasy::render(base, temp.path(), &pdf_base)?;
    albumeasy::render(colored_us, temp.path(), &pdf_us)?;
    albumeasy::render(&colored_uk_mixed, temp.path(), &pdf_uk)?;

    let b_base = fs::read(&pdf_base).map_err(|e| e.to_string())?;
    let b_us = fs::read(&pdf_us).map_err(|e| e.to_string())?;
    let b_uk = fs::read(&pdf_uk).map_err(|e| e.to_string())?;
    assert_ne!(b_base, b_us, "COLOR_PAGE_TEXT must change rendered PDF");
    assert_eq!(
        b_us.len(),
        b_uk.len(),
        "COLOUR_PAGE_TEXT mixed-case alias must match COLOR_PAGE_TEXT output"
    );
    Ok(())
}

#[test]
fn legacy_page_text_paragraph_auto_paginates_and_updates_page_total() -> Result<(), String> {
    let temp = tempfile::tempdir().map_err(|e| e.to_string())?;
    let body = (0..150)
        .map(|i| {
            format!(
                "Historical postal sentence number {i} describing classic Swiss and European philatelic milestones."
            )
        })
        .collect::<Vec<_>>()
        .join(" ");
    let source = format!(
        "ALBUM_PAGES_SIZE (215.9 279.4)\n\
         ALBUM_PAGES_MARGINS (15.0 15.0 15.0 15.0)\n\
         ALBUM_PAGES_SPACING (6.0 6.0)\n\
         ALBUM_PAGES_FOOTER_NUMBER (HN 8 C 1 \"Page \" \" of $PAGES$\")\n\
         PAGE_START\n\
         PAGE_TEXT_PARAGRAPH_START (TN 11 JUSTIFIED 5.0 3.0 5.0)\n\
         {body}\n\
         PAGE_TEXT_PARAGRAPH_END\n"
    );
    let out_pdf = temp.path().join("legacy_para_overflow.pdf");
    let pages = albumeasy::render(&source, temp.path(), &out_pdf)?;
    assert!(
        pages >= 2,
        "Long PAGE_TEXT_PARAGRAPH_START should auto-paginate across >=2 pages, got {pages}"
    );
    Ok(())
}

#[test]
fn text_block_errors_on_unclosed_unmatched_or_invalid_options() -> Result<(), String> {
    let temp = tempfile::tempdir().map_err(|e| e.to_string())?;
    let pdf = temp.path().join("err.pdf");

    let unclosed = "\
STAMPALBUM 1
NATIVE_PAGE_SIZE (215.9 279.4)
NATIVE_PAGE_MARGINS (15.0 15.0 15.0 15.0)
NATIVE_PAGE_SPACING (6.0 6.0)
NATIVE_PAGE_START
NATIVE_TEXT_BLOCK_START (font=TN size=11)
Missing end delimiter
";
    let err = albumeasy::render(unclosed, temp.path(), &pdf)
        .expect_err("Unclosed NATIVE_TEXT_BLOCK_START must error");
    assert!(err.contains("Unclosed NATIVE_TEXT_BLOCK_START"), "{err}");

    let unmatched_end = "\
STAMPALBUM 1
NATIVE_PAGE_SIZE (215.9 279.4)
NATIVE_PAGE_MARGINS (15.0 15.0 15.0 15.0)
NATIVE_PAGE_SPACING (6.0 6.0)
NATIVE_PAGE_START
NATIVE_TEXT_BLOCK_END
";
    let err = albumeasy::render(unmatched_end, temp.path(), &pdf)
        .expect_err("Unmatched NATIVE_TEXT_BLOCK_END must error");
    assert!(
        err.contains("without matching NATIVE_TEXT_BLOCK_START"),
        "{err}"
    );

    let bad_option = "\
STAMPALBUM 1
NATIVE_PAGE_SIZE (215.9 279.4)
NATIVE_PAGE_MARGINS (15.0 15.0 15.0 15.0)
NATIVE_PAGE_SPACING (6.0 6.0)
NATIVE_PAGE_START
NATIVE_TEXT_BLOCK_START (columns=70:40)
Invalid column ratio sum
NATIVE_TEXT_BLOCK_END
";
    let err = albumeasy::render(bad_option, temp.path(), &pdf)
        .expect_err("Invalid column ratios must error");
    assert!(err.contains("sum to 100"), "{err}");

    Ok(())
}

#[test]
fn escaped_end_marker_inside_text_block_body_renders_as_literal_text() -> Result<(), String> {
    let temp = tempfile::tempdir().map_err(|e| e.to_string())?;
    let pdf = temp.path().join("escaped.pdf");
    let source = r#"STAMPALBUM 1
NATIVE_PAGE_SIZE (215.9 279.4)
NATIVE_PAGE_MARGINS (15.0 15.0 15.0 15.0)
NATIVE_PAGE_SPACING (6.0 6.0)
NATIVE_PAGE_START
NATIVE_TEXT_BLOCK_START (font=TN size=11)
How to close a block:
\NATIVE_TEXT_BLOCK_END
And how to write a literal column break:
\:::column
NATIVE_TEXT_BLOCK_END
"#;
    let pages = albumeasy::render(source, temp.path(), &pdf)?;
    assert_eq!(pages, 1);
    assert!(pdf.exists());
    Ok(())
}

#[test]
fn convert_txt_to_stampalbum_preserves_native_text_block_markdown_headings() -> Result<(), String> {
    let temp = tempfile::tempdir().map_err(|e| e.to_string())?;
    let input = temp.path().join("input.stampalbum");
    let output = temp.path().join("output.stampalbum");
    let source = r#"STAMPALBUM 1
NATIVE_PAGE_SIZE (215.9 279.4)
NATIVE_PAGE_MARGINS (15.0 15.0 15.0 15.0)
NATIVE_PAGE_SPACING (6.0 6.0)
NATIVE_PAGE_START
NATIVE_TEXT_BLOCK_START (font=TN size=11 columns=2 title_span=true)
# Swiss Postal History
Body text with **bold** and *italic*.
NATIVE_TEXT_BLOCK_END
"#;
    fs::write(&input, source).map_err(|e| e.to_string())?;
    let report = albumeasy::convert_txt_to_stampalbum(&input, &output)?;
    assert!(report.unsupported_commands.is_empty());
    let converted = fs::read_to_string(&output).map_err(|e| e.to_string())?;
    assert!(converted.contains("# Swiss Postal History"));
    assert!(converted.contains("NATIVE_TEXT_BLOCK_END"));
    Ok(())
}
