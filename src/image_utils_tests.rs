use super::{calc_mm_per_pixel_embedded, get_image_dimensions};

#[test]
fn get_image_dimensions_reads_png_jpeg_and_misnamed_extensions_via_header() {
    let dir = tempfile::tempdir().expect("tempdir");

    let png_path = dir.path().join("stamp.png");
    image::RgbaImage::from_pixel(123, 87, image::Rgba([10, 20, 30, 255]))
        .save(&png_path)
        .expect("save png");
    assert_eq!(get_image_dimensions(&png_path), Some((123, 87)));

    // JPEG bytes saved with a .png extension must still resolve via magic-byte sniffing.
    let jpg_path = dir.path().join("real.jpg");
    image::RgbImage::from_pixel(64, 96, image::Rgb([100, 150, 200]))
        .save(&jpg_path)
        .expect("save jpg");
    let misnamed_path = dir.path().join("misnamed.png");
    std::fs::copy(&jpg_path, &misnamed_path).expect("copy jpg as .png");
    assert_eq!(get_image_dimensions(&misnamed_path), Some((64, 96)));

    // Corrupt file returns None cleanly.
    let corrupt_path = dir.path().join("corrupt.png");
    std::fs::write(&corrupt_path, b"not an image").expect("write corrupt");
    assert_eq!(get_image_dimensions(&corrupt_path), None);
}

#[test]
fn calc_mm_per_pixel_embedded_returns_consistent_positive_ratios() {
    let first = calc_mm_per_pixel_embedded(25.0, 30.0).expect("embedded reference dims");
    let second = calc_mm_per_pixel_embedded(25.0, 30.0).expect("cached embedded reference dims");
    assert_eq!(first, second);
    assert!(first.0 > 0.0 && first.1 > 0.0);
}
