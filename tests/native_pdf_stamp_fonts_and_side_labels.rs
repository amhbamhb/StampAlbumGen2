use stamp_album_gen2::native_pdf::{album::NativeAlbum, albumeasy, config::NativePdfConfig};
use std::{
    error::Error,
    path::{Path, PathBuf},
};

type Result<T> = std::result::Result<T, Box<dyn Error>>;

fn fixture_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/albumeasy/stamp-fonts-and-side-labels-v1")
}

#[test]
fn test_native_fonts_and_sizes_fixture() -> Result<()> {
    let dir = fixture_dir();
    let config = NativePdfConfig::load(&dir.join("native-settings.toml"))?;
    let album = NativeAlbum::load(&dir.join("fonts-and-sizes.stampalbum"))?;
    let pdf = album.write_pdf_with_config(&config, &dir.join("fonts-and-sizes-native.pdf"))?;
    assert_eq!(pdf.len(), 1, "fonts-and-sizes must produce 1 page");
    Ok(())
}

#[test]
fn test_native_font_colors_fixture() -> Result<()> {
    let dir = fixture_dir();
    let config = NativePdfConfig::load(&dir.join("native-settings.toml"))?;
    let album = NativeAlbum::load(&dir.join("font-colors.stampalbum"))?;
    let pdf = album.write_pdf_with_config(&config, &dir.join("font-colors-native.pdf"))?;
    assert_eq!(pdf.len(), 1, "font-colors must produce 1 page");
    Ok(())
}

#[test]
fn test_native_side_labels_variations() -> Result<()> {
    let dir = fixture_dir();
    let config = NativePdfConfig::load(&dir.join("native-settings.toml"))?;

    for name in [
        "side-labels-left",
        "side-labels-right",
        "side-labels-both",
        "side-labels-wrapping-and-limits",
    ] {
        let album = NativeAlbum::load(&dir.join(format!("{name}.stampalbum")))?;
        let pdf = album.write_pdf_with_config(&config, &dir.join(format!("{name}-native.pdf")))?;
        assert_eq!(pdf.len(), 1, "{name} must produce 1 page");
    }
    Ok(())
}

#[test]
fn test_native_all_in_one_showcase_page_count() -> Result<()> {
    let dir = fixture_dir();
    let config = NativePdfConfig::load(&dir.join("native-settings.toml"))?;
    let album = NativeAlbum::load(&dir.join("all-in-one-compare.stampalbum"))?;
    let pdf = album.write_pdf_with_config(&config, &dir.join("all-in-one-compare-native.pdf"))?;
    assert_eq!(
        pdf.len(),
        6,
        "all-in-one-compare must produce exactly 6 comprehensive pages"
    );
    Ok(())
}

#[test]
fn test_raw_albumeasy_variations() -> Result<()> {
    let dir = fixture_dir();
    for name in [
        "fonts-and-sizes",
        "font-colors",
        "side-labels-left",
        "side-labels-right",
        "side-labels-both",
        "side-labels-wrapping-and-limits",
    ] {
        let pages = albumeasy::render_file(
            &dir.join(format!("{name}-raw.stampalbum")),
            &dir.join(format!("{name}-raw-native.pdf")),
        )?;
        assert_eq!(pages, 1, "{name}-raw must render 1 page");
    }

    let all_pages = albumeasy::render_file(
        &dir.join("all-in-one-compare-raw.stampalbum"),
        &dir.join("all-in-one-compare-raw-native.pdf"),
    )?;
    assert_eq!(all_pages, 6, "all-in-one-compare-raw must render 6 pages");
    Ok(())
}
