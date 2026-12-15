use super::*;
use std::io::Write;
use tempfile::tempdir;

#[test]
fn test_try_rasterize_svg_to_png_roundtrip() {
    // Create a minimal SVG file and a target PNG path in a temp dir.
    let dir = tempdir().expect("tempdir");
    let svg_path = dir.path().join("test_coa.svg");
    let png_path = dir.path().join("test_coa.png");

    let svg_content = r#"<?xml version='1.0' encoding='UTF-8'?>
<svg xmlns='http://www.w3.org/2000/svg' width='200' height='160'>
<rect width='200' height='160' fill='#ffffff'/>
<circle cx='100' cy='80' r='60' fill='#008000' />
<text x='100' y='85' font-size='24' text-anchor='middle' fill='#ffffff'>CA</text>
</svg>"#;

    let mut f = std::fs::File::create(&svg_path).expect("create svg");
    f.write_all(svg_content.as_bytes()).expect("write svg");

    // Ensure the function returns Ok(true) and the PNG is created.
    let res = try_rasterize_svg_to_png(&svg_path, &png_path).expect("rasterize result");
    assert!(res, "rasterizer should return true");
    assert!(png_path.exists(), "png output should exist");

    // Basic sanity: image crate can open it and has non-zero dimensions
    let img = image::open(&png_path).expect("open png");
    let (w, h) = img.dimensions();
    assert!(w > 0 && h > 0, "output image has non-zero dimensions");
}

#[test]
fn nexperts_asset_extraction_handles_multibyte_utf8_near_window_boundaries() {
    // Place multi-byte UTF-8 characters across the 64-byte lookbehind and 8-byte lookahead boundaries.
    let prefix = "é".repeat(40); // 80 bytes, no double-quote before /coa/fr.png
    let suffix = "ü".repeat(20);
    let html = format!("{prefix}https://countries.nexperts.nl/coa/fr.png{suffix}");
    let coa = nexperts::extract_coa_from_nexperts_html(&html, "fr");
    assert_eq!(
        coa.as_deref(),
        Some("https://countries.nexperts.nl/coa/fr.png")
    );
}
