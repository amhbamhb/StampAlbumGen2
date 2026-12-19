use stamp_album_gen2::native_pdf::{
    albumeasy::{convert_txt_to_stampalbum, render, render_file},
    stamp_shape::{StampShape, VALID_STAMP_SHAPES},
    stamp_style::{NATIVE_STAMP_STYLE_MARKER, StampNativeStyle},
};
use std::fs;
use std::path::Path;

#[test]
fn frozen_stamp_shapes_v1_fixture_renders_cleanly_in_native_pdf() {
    let fixture = Path::new("tests/fixtures/albumeasy/stamp-shapes-v1/album.txt");
    assert!(fixture.exists(), "expected frozen stamp-shapes-v1 fixture");

    let out_dir = tempfile::tempdir().expect("tempdir");
    let out_pdf = out_dir.path().join("stamp-shapes-v1-native.pdf");
    let pages = render_file(fixture, &out_pdf).expect("render stamp-shapes-v1 fixture");
    assert_eq!(pages, 2);
    let bytes = fs::read(&out_pdf).expect("read rendered pdf");
    assert!(bytes.starts_with(b"%PDF-"));
    assert!(bytes.len() > 2_000);

    let showcase =
        Path::new("tests/fixtures/albumeasy/stamp-shapes-v1/all-in-one-compare.stampalbum");
    assert!(showcase.exists(), "expected all-in-one-compare.stampalbum");
    let showcase_pdf = out_dir.path().join("all-in-one-compare-native.pdf");
    let showcase_pages = render_file(showcase, &showcase_pdf).expect("render all-in-one showcase");
    assert_eq!(showcase_pages, 3);
    assert!(
        fs::read(&showcase_pdf)
            .expect("read showcase pdf")
            .starts_with(b"%PDF-")
    );

    if std::env::var_os("UPDATE_STAMP_SHAPES_PDFS").is_some() {
        fs::copy(
            &out_pdf,
            Path::new("tests/fixtures/albumeasy/stamp-shapes-v1/album-native.pdf"),
        )
        .expect("update album-native.pdf");
        fs::copy(
            &showcase_pdf,
            Path::new("tests/fixtures/albumeasy/stamp-shapes-v1/all-in-one-compare-native.pdf"),
        )
        .expect("update all-in-one-compare-native.pdf");
    }
}

#[test]
fn all_native_stamp_shapes_render_with_backgrounds_inner_borders_and_clipped_images() {
    let dir = tempfile::tempdir().expect("tempdir");
    let img_path = dir.path().join("sample.png");
    let img = image::RgbaImage::from_pixel(64, 64, image::Rgba([30, 90, 160, 255]));
    img.save(&img_path).expect("save sample png");

    let mut script = String::from(
        "STAMPALBUM 1\n\
         NATIVE_PAGE_SIZE (215.9 279.4)\n\
         NATIVE_PAGE_MARGINS (15.0 15.0 15.0 15.0)\n\
         NATIVE_PAGE_SPACING (5.0 5.0)\n\
         NATIVE_PAGE_BORDER (0.2 0.0 0.0 0.0)\n\
         NATIVE_PAGE_START\n\
         PAGE_TEXT_CENTRE (HB 12 \"All Unusual Stamp Shapes Showcase\" 4.0)\n",
    );

    for chunk in VALID_STAMP_SHAPES.chunks(4) {
        script.push_str("ROW_START_FS (HN 6 0.2 6.0)\n");
        for &token in chunk {
            script.push_str("NATIVE_STAMP_SETTINGS_SAVE\n");
            script.push_str(&format!("NATIVE_STAMP_SHAPE ({token})\n"));
            script.push_str("NATIVE_STAMP_BACKGROUND (#faf6ea)\n");
            script.push_str("COLOR_STAMP_BORDER (#1e3a5f)\n");
            script.push_str("STAMP_INNER_BORDER (1.2 0.15)\n");
            script.push_str(&format!(
                "STAMP_ADD_IMG (32.0 28.0 \"sample.png\" \"\" \"{token}\" \"\")\n"
            ));
            script.push_str("NATIVE_STAMP_SETTINGS_RESTORE\n");
        }
    }

    let pdf_path = dir.path().join("all-shapes.pdf");
    let pages = render(&script, dir.path(), &pdf_path).expect("render all 23 shapes");
    assert!(pages >= 1);
    let bytes = fs::read(&pdf_path).expect("read pdf");
    assert!(bytes.starts_with(b"%PDF-"));
    assert!(bytes.len() > 5_000);
}

#[test]
fn stamp_native_style_emits_and_converts_hexagon_and_trapezoid_shapes() {
    let dir = tempfile::tempdir().expect("tempdir");
    let txt_path = dir.path().join("south-korea.txt");
    let sa_path = dir.path().join("south-korea.stampalbum");
    let pdf_path = dir.path().join("south-korea.pdf");

    let hex_style = StampNativeStyle {
        stamp_shape: "HEXAGON".to_string(),
        background_color: "#f8f4e8".to_string(),
        border_color: "navy".to_string(),
        ..Default::default()
    };
    hex_style.validate().expect("hexagon style valid");
    assert!(
        hex_style
            .emit_pre_commands()
            .contains(&"NATIVE_STAMP_SHAPE (HEXAGON)".to_string())
    );

    let trap_style = StampNativeStyle {
        stamp_shape: "trapezoid".to_string(),
        ..Default::default()
    };
    trap_style.validate().expect("trapezoid style valid");
    assert_eq!(trap_style.normalized().stamp_shape, "TRAPEZOID");
    assert!(
        trap_style
            .emit_pre_commands()
            .contains(&"NATIVE_STAMP_SHAPE (TRAPEZOID)".to_string())
    );

    // Invalid shape must be rejected cleanly.
    let bad_style = StampNativeStyle {
        stamp_shape: "STAR_99".to_string(),
        ..Default::default()
    };
    assert!(bad_style.validate().is_err());
    assert!(StampShape::parse("HEXAGON_SU").is_ok());

    let txt = format!(
        "ALBUM_PAGES_SIZE (215.9 279.4)\n\
         ALBUM_PAGES_MARGINS (15.0 15.0 15.0 15.0)\n\
         ALBUM_PAGES_SPACING (5.0 5.0)\n\
         PAGE_START\n\
         ROW_START_FS (HN 7 0.2 6.0)\n\
         {NATIVE_STAMP_STYLE_MARKER}{}\n\
         STAMP_ADD (32.0 28.0 \"South Korea Hex\" \"\" \"Hexagon\" \"\")\n\
         {NATIVE_STAMP_STYLE_MARKER}{}\n\
         STAMP_ADD (32.0 28.0 \"Trapezoid\" \"\" \"Trapezoid\" \"\")\n",
        hex_style.to_json_string(),
        trap_style.to_json_string()
    );
    fs::write(&txt_path, txt).expect("write txt");

    let report = convert_txt_to_stampalbum(&txt_path, &sa_path).expect("convert");
    assert!(report.unsupported_commands.is_empty());
    let sa = fs::read_to_string(&sa_path).expect("read stampalbum");
    assert!(sa.contains("NATIVE_STAMP_SHAPE (HEXAGON)"));
    assert!(sa.contains("NATIVE_STAMP_SHAPE (TRAPEZOID)"));

    let pages = render_file(&sa_path, &pdf_path).expect("render stampalbum");
    assert_eq!(pages, 1);
    assert!(fs::read(&pdf_path).expect("read pdf").starts_with(b"%PDF-"));
}

#[test]
fn shaped_stamp_commands_honor_trailing_no_frame_argument() {
    let dir = tempfile::tempdir().expect("tempdir");
    let script = "\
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
    let pdf_path = dir.path().join("shaped-no-frame.pdf");
    let pages = render(script, dir.path(), &pdf_path).expect("render shaped NO_FRAME document");
    assert_eq!(pages, 1);
    assert!(fs::read(&pdf_path).expect("read pdf").starts_with(b"%PDF-"));
}
