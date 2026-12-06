use super::*;

#[test]
fn native_snapshot_captures_options_and_style_per_item() -> Result<()> {
    let source = include_str!(
        "../../tests/fixtures/albumeasy/stamp-settings-save-restore-v1/album.stampalbum"
    );
    let album = NativeAlbum::parse(source, Path::new("."))?;
    assert_eq!(album.items.len(), 12);
    for (first, restored) in album.items[..2].iter().zip(&album.items[4..6]) {
        assert_eq!(first.options, restored.options);
        assert_eq!(
            first
                .frame_style
                .ok_or("Missing baseline frame style")?
                .background
                .map(NamedColour::rgb),
            restored
                .frame_style
                .ok_or("Missing restored frame style")?
                .background
                .map(NamedColour::rgb)
        );
    }
    assert!(album.items[0].options.grayscale);
    assert!(!album.items[2].options.grayscale);
    assert!(!album.items[6].options.visible);
    assert!(album.items[8].options.visible);
    assert!(!album.items[10].options.visible);
    assert!(
        !album.items[6]
            .frame_style
            .ok_or("Missing hidden outline")?
            .outline
    );
    assert!(
        album.items[8]
            .frame_style
            .ok_or("Missing temporary outline")?
            .outline
    );
    assert!(
        !album.items[10]
            .frame_style
            .ok_or("Missing restored outline")?
            .outline
    );
    Ok(())
}

#[test]
fn native_album_derives_rotation_fill_from_captured_frame_background() -> Result<()> {
    let temp = tempfile::tempdir().map_err(|e| e.to_string())?;
    let images_dir = temp.path().join("images");
    std::fs::create_dir_all(&images_dir).map_err(|e| e.to_string())?;
    image::RgbImage::from_pixel(60, 40, image::Rgb([30, 100, 180]))
        .save(images_dir.join("stamp.png"))
        .map_err(|e| e.to_string())?;

    let source = concat!(
        "STAMPALBUM 1\n",
        "ALBUM_PAGES_SIZE (215.9 279.4)\n",
        "ALBUM_PAGES_MARGINS (15.0 15.0 15.0 15.0)\n",
        "ALBUM_PAGES_SPACING (4.0 4.0)\n",
        "ALBUM_PAGES_BORDER (0.5 0.1 0.0 1.0)\n",
        "COLOUR_ALBUM_BORDER (black)\n",
        "NATIVE_ROW_ALIGNMENT (center)\n",
        "NATIVE_STAMP_FRAME (0.2 black 6)\n",
        "NATIVE_STAMP_TEXT_POLICY (wrap_to_frame percent 100 0 0 1.5)\n",
        "NATIVE_STAMP_SETTINGS_SAVE ()\n",
        "NATIVE_STAMP_BACKGROUND (black)\n",
        "NATIVE_STAMP_IMAGE_ROTATE (45)\n",
        "STAMP_IMAGE (\"images/stamp.png\" 40.0 40.0 0.25)\n",
        "NATIVE_STAMP_BACKGROUND (ivory)\n",
        "STAMP_IMAGE (\"images/stamp.png\" 40.0 40.0 0.25)\n",
        "NATIVE_STAMP_SETTINGS_RESTORE ()\n",
        "NATIVE_STAMP_IMAGE_ROTATE (45)\n",
        "STAMP_IMAGE (\"images/stamp.png\" 40.0 40.0 0.25)\n",
    );

    let album = NativeAlbum::parse(source, temp.path())?;
    assert_eq!(album.items.len(), 3);
    assert_eq!(album.items[0].options.rotation_fill_rgb, Some([0, 0, 0]));
    assert_eq!(
        album.items[1].options.rotation_fill_rgb,
        Some([255, 255, 240])
    );
    assert_eq!(album.items[2].options.rotation_fill_rgb, None);

    let pdf_out = temp.path().join("canonical_rotation_fill.pdf");
    let pages = album.write_pdf(&pdf_out)?;
    assert_eq!(pages.len(), 1);
    assert!(pdf_out.exists());
    Ok(())
}
