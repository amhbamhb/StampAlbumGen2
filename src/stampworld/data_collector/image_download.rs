//! Per-row stamp image downloading and canonical filename normalization.

use crate::types::ImageStatus;
use log::debug;
use std::path::Path;

/// Resolved local and remote image metadata for a scraped stamp row.
#[derive(Default)]
pub(super) struct ResolvedRowImage {
    pub local_image_path: String,
    pub remote_image_url: String,
    pub original_image_url: String,
}

/// Downloads `selected_image_url` using the injected `downloader`, renames or
/// copies it into a deterministic per-row `<sanitized_sg>-<filename>` target
/// when applicable, and returns the resolved DB image fields.
pub(super) fn download_and_canonicalize_image(
    selected_image_url: &str,
    sg_number: &str,
    images_directory: &str,
    overwrite_images: bool,
    downloader: &dyn Fn(&str, &str, bool) -> ImageStatus,
) -> ResolvedRowImage {
    if selected_image_url.is_empty() {
        return ResolvedRowImage::default();
    }

    let sanitized_sg =
        crate::album_utils::sanitize_filename(&sg_number.replace(['\u{2011}', '\u{2013}'], "-"));
    let image_res = downloader(selected_image_url, &sanitized_sg, overwrite_images);
    debug!(
        "Downloader returned: exists={} filename='{}'",
        image_res.exists, image_res.filename
    );

    if !image_res.exists {
        return ResolvedRowImage::default();
    }

    let fallback_filename = selected_image_url
        .rsplit('/')
        .next()
        .and_then(|s| s.split('?').next())
        .unwrap_or("image.jpg")
        .to_string();

    let expected_prefix = format!("{}-", sanitized_sg);
    let target_name =
        if !sanitized_sg.is_empty() && image_res.filename.starts_with(&expected_prefix) {
            image_res.filename.clone()
        } else {
            format!("{}{}", expected_prefix, image_res.filename)
        };
    let images_dir = Path::new(images_directory);
    let downloaded_path = images_dir.join(&image_res.filename);
    let target_path = images_dir.join(&target_name);

    let downloaded_exists = downloaded_path.exists();
    let target_exists = target_path.exists();
    if downloaded_exists && downloaded_path != target_path {
        if target_exists && !overwrite_images {
            // Canonical target already exists and overwrite is disabled; drop duplicate source file.
            let _ = std::fs::remove_file(&downloaded_path);
        } else {
            if target_exists {
                // On Windows `rename` fails if destination exists; remove old target before replacing.
                let _ = std::fs::remove_file(&target_path);
            }
            if let Err(rename_err) = std::fs::rename(&downloaded_path, &target_path) {
                match std::fs::copy(&downloaded_path, &target_path) {
                    Ok(_) => {
                        let _ = std::fs::remove_file(&downloaded_path);
                    }
                    Err(copy_err) => {
                        debug!(
                            "Failed to move {} to {} (rename={}, copy={})",
                            downloaded_path.display(),
                            target_path.display(),
                            rename_err,
                            copy_err
                        );
                    }
                }
            }
        }
    }

    let local_image_path = if target_path.exists() {
        format!("images/{}", target_name)
    } else {
        format!("images/{}", image_res.filename)
    };
    let original_image_url = if image_res.filename.trim().is_empty() {
        fallback_filename
    } else {
        image_res.filename
    };

    ResolvedRowImage {
        local_image_path,
        remote_image_url: selected_image_url.to_string(),
        original_image_url,
    }
}
