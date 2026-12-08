//! Integration & conformance tests for AlbumEasy `PAGE_COLUMN_START` / `PAGE_COLUMN_NEXT` /
//! `PAGE_COLUMN_STOP` (and `NATIVE_PAGE_COLUMN_*` aliases) plus `columns-v1` fixtures.

use std::fs;
use std::path::PathBuf;

use oxidize_pdf::parser::PdfDocument;
use stamp_album_gen2::native_pdf::albumeasy::{convert_txt_to_stampalbum, render};

fn fixture_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("fixtures")
        .join("albumeasy")
        .join("columns-v1")
}

#[test]
fn render_all_columns_v1_fixtures_and_validate_pdfs() {
    let dir = fixture_dir();
    let cases = [
        ("equal-text-columns", 1usize),
        ("asymmetric-60-40-columns", 1usize),
        ("mixed-stamps-and-text", 1usize),
        ("native-column-aliases-and-blocks", 1usize),
        ("all-in-one-compare", 4usize),
    ];

    for (stem, expected_pages) in cases {
        let src_path = dir.join(format!("{stem}.stampalbum"));
        let pdf_path = dir.join(format!("{stem}-native.pdf"));
        let source = fs::read_to_string(&src_path)
            .unwrap_or_else(|e| panic!("failed to read {}: {e}", src_path.display()));
        let rendered = render(&source, &dir, &pdf_path)
            .unwrap_or_else(|e| panic!("failed to render {}: {e}", src_path.display()));
        assert_eq!(
            rendered, expected_pages,
            "{stem} rendered unexpected page count"
        );
        let parsed = PdfDocument::open(&pdf_path)
            .unwrap_or_else(|e| panic!("failed to parse {}: {e}", pdf_path.display()));
        let actual_pages = parsed
            .page_count()
            .unwrap_or_else(|e| panic!("failed to count pages in {}: {e}", pdf_path.display()))
            as usize;
        assert_eq!(
            actual_pages, expected_pages,
            "{stem}-native.pdf page count mismatch"
        );
    }
}

#[test]
fn official_albumeasy_columns_txt_sample_renders_verbatim() {
    let sample_path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("docs")
        .join("easy")
        .join("Columns.txt");
    let source = fs::read_to_string(&sample_path)
        .unwrap_or_else(|e| panic!("failed to read {}: {e}", sample_path.display()));
    let dir = tempfile::tempdir().expect("tempdir");
    let pdf = dir.path().join("albumeasy-columns-verbatim.pdf");

    let rendered = render(&source, dir.path(), &pdf)
        .unwrap_or_else(|e| panic!("docs/easy/Columns.txt failed to render verbatim: {e}"));
    assert_eq!(
        rendered, 2,
        "docs/easy/Columns.txt should render cleanly onto 2 US Letter pages"
    );

    let parsed = PdfDocument::open(&pdf).expect("open rendered Columns.txt PDF");
    assert_eq!(parsed.page_count().expect("page count"), 2);
}

#[test]
fn column_validation_rejects_misuse_and_invalid_parameters() {
    let dir = tempfile::tempdir().expect("tempdir");
    let pdf = dir.path().join("invalid.pdf");
    let base = "ALBUM_PAGES_SIZE (215.9 279.4)\nALBUM_PAGES_MARGINS (15.0 15.0 15.0 15.0)\nALBUM_PAGES_SPACING (3.0 3.0)\nPAGE_START\n";

    let err = render(&format!("{base}PAGE_COLUMN_NEXT\n"), dir.path(), &pdf)
        .expect_err("PAGE_COLUMN_NEXT without start must fail");
    assert!(err.contains("PAGE_COLUMN_START"), "unexpected err: {err}");

    let err = render(&format!("{base}PAGE_COLUMN_STOP\n"), dir.path(), &pdf)
        .expect_err("PAGE_COLUMN_STOP without start must fail");
    assert!(err.contains("PAGE_COLUMN_START"), "unexpected err: {err}");

    let err = render(
        &format!("{base}PAGE_COLUMN_START (50)\nPAGE_COLUMN_START (50)\nPAGE_COLUMN_STOP\n"),
        dir.path(),
        &pdf,
    )
    .expect_err("nested PAGE_COLUMN_START must fail");
    assert!(err.contains("Nested"), "unexpected err: {err}");

    let err = render(
        &format!(
            "{base}PAGE_COLUMN_START (50)\nPAGE_COLUMN_NEXT\nPAGE_COLUMN_NEXT\nPAGE_COLUMN_STOP\n"
        ),
        dir.path(),
        &pdf,
    )
    .expect_err("second PAGE_COLUMN_NEXT must fail");
    assert!(err.contains("already called"), "unexpected err: {err}");

    let err = render(
        &format!("{base}PAGE_COLUMN_START (98.0 0 0 0 0)\n"),
        dir.path(),
        &pdf,
    )
    .expect_err("98% left column width must fail");
    assert!(err.contains("between 5 and 95"), "unexpected err: {err}");

    let err = render(
        &format!("{base}PAGE_COLUMN_START (50.0 95.0 5.0 5.0 5.0)\n"),
        dir.path(),
        &pdf,
    )
    .expect_err("excessive padding leaving <=2mm must fail");
    assert!(
        err.contains("no usable column width"),
        "unexpected err: {err}"
    );
}

#[test]
fn convert_txt_to_stampalbum_keeps_page_column_commands_as_supported() {
    let dir = tempfile::tempdir().expect("tempdir");
    let src = dir.path().join("cols.txt");
    let dst = dir.path().join("cols.stampalbum");
    let content = "\
ALBUM_PAGES_SIZE (215.9 279.4)
ALBUM_PAGES_MARGINS (15.0 15.0 15.0 15.0)
ALBUM_PAGES_SPACING (3.0 3.0)
PAGE_START
PAGE_COLUMN_START (50.0 4.0 2.0 2.0 4.0)
PAGE_TEXT (HN 9 \"Left\")
PAGE_COLUMN_NEXT
PAGE_TEXT (HN 9 \"Right\")
PAGE_COLUMN_STOP
";
    fs::write(&src, content).expect("write txt");
    let report = convert_txt_to_stampalbum(&src, &dst).expect("convert");
    assert!(
        report.unsupported_commands.is_empty(),
        "PAGE_COLUMN_* must be fully supported, got {:?}",
        report.unsupported_commands
    );
}
