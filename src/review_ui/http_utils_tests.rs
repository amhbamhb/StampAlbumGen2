use super::*;
use crate::album_globals::generator::is_real_image_path;
use std::path::PathBuf;

#[test]
fn test_is_real_image_path() {
    assert!(is_real_image_path("images/stamp.png"));
    assert!(is_real_image_path("./images/another-stamp.jpg"));
    assert!(!is_real_image_path("images/no_image.png"));
    assert!(!is_real_image_path("images/NO_IMAGE.PNG"));
    assert!(!is_real_image_path("no_image.png"));
    assert!(!is_real_image_path(""));
    assert!(!is_real_image_path("   "));
}

#[test]
fn test_is_pdf() {
    let pdf = Path::new("document.pdf");
    assert!(is_pdf(pdf));

    let txt = Path::new("document.txt");
    assert!(!is_pdf(txt));

    let no_ext = Path::new("document");
    assert!(!is_pdf(no_ext));
}

#[test]
fn test_is_pdf_extension_case_insensitive() {
    let pdf = Path::new("document.PDF");
    assert!(is_pdf(pdf));

    let pdf = Path::new("document.Pdf");
    assert!(is_pdf(pdf));

    let pdf = Path::new("Document.pdf");
    assert!(is_pdf(pdf));
}

#[test]
fn test_is_pdf_with_directory_path() {
    let pdf = PathBuf::from("/tmp/test/document.pdf");
    assert!(is_pdf(pdf));
}
