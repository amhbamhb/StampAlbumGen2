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
