#[test]
fn cover_references_require_existing_files_and_keep_relative_paths() {
    let dir = tempfile::tempdir().expect("cover test directory");
    let path = dir.path().join("coat_of_arms.png");
    assert_eq!(super::cover_image_reference(&path), None);
    assert_eq!(super::cover_image_reference(dir.path()), None);
    std::fs::write(&path, b"image fixture").expect("cover fixture");
    assert_eq!(
        super::cover_image_reference(&path),
        Some("images/coat_of_arms.png".to_string()),
    );
}
