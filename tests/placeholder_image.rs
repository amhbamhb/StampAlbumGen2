use stamp_album_gen2::placeholder_image::{
    PlaceholderImageOptions, ensure_placeholder_image_for_stamp_with_hint_opts,
    generate_placeholder_image,
};
use std::path::Path;

#[test]
fn test_generate_placeholder_image() {
    let test_path = Path::new("test_placeholder.png");
    let result = generate_placeholder_image(100, 75, test_path);
    assert!(result.is_ok());

    assert!(test_path.exists());

    std::fs::remove_file(test_path).unwrap();
}

#[test]
fn placeholder_reuses_matching_dimensions_unless_always_overwrite_or_size_changed() {
    let dir = tempfile::tempdir().expect("tempdir");
    let albums_root = dir.path().to_string_lossy().to_string();
    temp_env::with_var("STAMP_ALBUMS_ROOT", Some(&albums_root), || {
        let mm_per_px = 25.4_f32 / 96.0_f32;
        let opts = PlaceholderImageOptions {
            album_name: "ReuseTest",
            catalog_number: "99",
            year: "1985",
            series_hint: None,
            stamp_bg_color: None,
            target_mm_w: Some(30.0),
            target_mm_h: Some(40.0),
            mm_per_px_w: Some(mm_per_px),
            mm_per_px_h: Some(mm_per_px),
        };
        let rel = ensure_placeholder_image_for_stamp_with_hint_opts(&opts, false)
            .expect("create initial placeholder");
        let full_path = dir.path().join("ReuseTest").join(&rel);
        assert!(full_path.exists());

        // Overwrite with a distinct valid PNG of the exact same dimensions so we can
        // verify whether the second call skips rewriting the file.
        let (w, h) = stamp_album_gen2::image_utils::get_image_dimensions(&full_path)
            .expect("read initial placeholder dims");
        let sentinel = image::RgbImage::from_pixel(w, h, image::Rgb([12, 34, 56]));
        sentinel.save(&full_path).expect("write sentinel png");
        let sentinel_bytes = std::fs::read(&full_path).expect("read sentinel bytes");

        // Matching dimensions + always_overwrite=false -> must reuse existing PNG untouched.
        ensure_placeholder_image_for_stamp_with_hint_opts(&opts, false)
            .expect("reuse matching placeholder");
        assert_eq!(
            std::fs::read(&full_path).expect("read after reuse"),
            sentinel_bytes,
            "existing placeholder with matching dimensions should not be rewritten"
        );

        // always_overwrite=true -> must recreate PNG.
        ensure_placeholder_image_for_stamp_with_hint_opts(&opts, true)
            .expect("force overwrite placeholder");
        assert_ne!(
            std::fs::read(&full_path).expect("read after overwrite"),
            sentinel_bytes,
            "always_overwrite=true must recreate the placeholder PNG"
        );

        // Different target dimensions -> must recreate at new pixel size.
        let bigger_opts = PlaceholderImageOptions {
            target_mm_w: Some(45.0),
            target_mm_h: Some(50.0),
            ..opts
        };
        ensure_placeholder_image_for_stamp_with_hint_opts(&bigger_opts, false)
            .expect("resize placeholder");
        let (w2, h2) = stamp_album_gen2::image_utils::get_image_dimensions(&full_path)
            .expect("read resized dims");
        assert!(
            w2 > w && h2 > h,
            "expected resized placeholder dims > {w}x{h}, got {w2}x{h2}"
        );
    });
}
