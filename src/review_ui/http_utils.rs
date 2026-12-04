/// Path validation, image checking, and PDF detection utilities for the Review UI.
use std::path::Path;

/// Checks if an image file exists for the given album and image path
// pub fn local_image_file_exists(album_name: &str, image_path: &str) -> bool {
//     use crate::file_utils::resolve_album_image_path;
//     resolve_album_image_path(album_name, image_path).exists()
// }
#[allow(dead_code)]
/// Validates that a file is a PDF by checking extension (case-insensitive)
pub fn is_pdf<P: AsRef<Path>>(path: P) -> bool {
    path.as_ref()
        .extension()
        .and_then(|ext| ext.to_str())
        .map(|s| s.eq_ignore_ascii_case("pdf"))
        .unwrap_or(false)
}

/// Opens a local file with the default viewer/browser (platform-specific)
#[allow(dead_code)]
pub fn open_local_path<P: AsRef<Path>>(path: P) -> bool {
    let path = path.as_ref();
    // Platform-specific implementation for opening files
    if path.is_file() {
        #[cfg(target_family = "unix")]
        {
            return std::process::Command::new("xdg-open")
                .arg(path)
                .spawn()
                .is_ok();
        }
        #[cfg(target_family = "windows")]
        {
            return std::process::Command::new("start")
                .arg(path)
                .spawn()
                .is_ok();
        }
    }
    false
}

// /// Opens a folder in the file manager (platform-specific)
// pub fn open_folder_in_file_manager<P: AsRef<Path>>(folder_path: P) -> bool {
//     #[allow(dead_code)]
//     let path = folder_path.as_ref();
//     if path.is_dir() {
//         #[cfg(target_family = "unix")]
//         {
//             return std::process::Command::new("xdg-open")
//                 .arg(path)
//                 .spawn()
//                 .is_ok();
//         }
//         #[cfg(target_family = "windows")]
//         {
//             return std::process::Command::new("start")
//                 .arg(path)
//                 .spawn()
//                 .is_ok();
//         }
//     }
//     false
// }

#[cfg(test)]
#[path = "http_utils_tests.rs"]
mod tests;
