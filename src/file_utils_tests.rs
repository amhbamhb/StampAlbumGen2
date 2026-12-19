use super::resolve_image_path_in_album_dir;
use std::path::Path;

#[test]
fn resolve_image_path_in_album_dir_strips_images_prefix_and_blocks_traversal() {
    let album_dir = Path::new("/tmp/test-albums/Netherlands");

    assert_eq!(
        resolve_image_path_in_album_dir(album_dir, "images/123.jpg"),
        album_dir.join("images").join("123.jpg")
    );
    assert_eq!(
        resolve_image_path_in_album_dir(album_dir, "123.jpg"),
        album_dir.join("images").join("123.jpg")
    );
    // Parent directory traversals and absolute root prefixes must be stripped safely.
    assert_eq!(
        resolve_image_path_in_album_dir(album_dir, "../../etc/passwd"),
        album_dir.join("images").join("etc").join("passwd")
    );
    assert_eq!(
        resolve_image_path_in_album_dir(album_dir, "/abs/path/stamp.png"),
        album_dir
            .join("images")
            .join("abs")
            .join("path")
            .join("stamp.png")
    );
}
