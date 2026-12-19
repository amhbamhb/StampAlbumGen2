//! # File Utilities Module
//!
//! This module provides file system utilities for the StampAlbumGen2 application,
//! including path management, file operations, and configuration loading.

use crate::types::ALBUM_DB_PATH;
use log::debug;
use std::path::{Path, PathBuf};

pub fn resolve_runtime_albums_root() -> PathBuf {
    if let Ok(from_env) = std::env::var("STAMP_ALBUMS_ROOT") {
        let trimmed = from_env.trim();
        if !trimmed.is_empty() {
            return PathBuf::from(trimmed);
        }
    }

    if let Some(from_cfg) =
        crate::config::load_config("config.toml").effective_bootstrap_albums_root_path()
    {
        let trimmed = from_cfg.trim();
        if !trimmed.is_empty() {
            return PathBuf::from(trimmed);
        }
    }

    PathBuf::from("Albums")
}

pub fn resolve_album_dir(album_name: &str) -> PathBuf {
    resolve_runtime_albums_root().join(album_name.replace(' ', "-"))
}

pub fn resolve_image_path_in_album_dir(album_dir: &Path, image_path: &str) -> PathBuf {
    let clean_image_path = image_path.strip_prefix("images/").unwrap_or(image_path);
    // Sanitize any path traversal segments (.. or absolute root prefixes)
    let sanitized_rel: PathBuf = Path::new(clean_image_path)
        .components()
        .filter_map(|comp| match comp {
            std::path::Component::Normal(p) => Some(p),
            _ => None,
        })
        .collect();

    album_dir.join("images").join(sanitized_rel)
}

pub fn resolve_album_image_path(album_name: &str, image_path: &str) -> PathBuf {
    resolve_image_path_in_album_dir(&resolve_album_dir(album_name), image_path)
}

/// Sets the database path from CLI arguments
pub fn set_db_path_from_cli(path: &str) {
    *ALBUM_DB_PATH.lock().expect("ALBUM_DB_PATH lock poisoned") = path.to_string();
}

/// Gets the database path from CLI arguments
pub fn get_db_path_from_cli() -> String {
    ALBUM_DB_PATH
        .lock()
        .expect("ALBUM_DB_PATH lock poisoned")
        .clone()
}

/// Finds the configuration file path
pub fn find_config_path() -> String {
    use std::env;
    use std::path::PathBuf;

    // Try current directory first
    let current_dir = env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    let config_path = current_dir.join("config.toml");

    if config_path.exists() {
        return config_path.to_string_lossy().to_string();
    }

    // Try parent directories
    let mut current = current_dir;
    for _ in 0..5 {
        current = current.parent().unwrap_or(&current).to_path_buf();
        let config_path = current.join("config.toml");
        if config_path.exists() {
            return config_path.to_string_lossy().to_string();
        }
    }

    // Default fallback
    "config.toml".to_string()
}

/// Checks if an image file exists for the given album and image path
pub fn image_exists(album_name: &str, image_path: &str) -> bool {
    // Strip "images/" prefix if present
    let clean_image_path = image_path.strip_prefix("images/").unwrap_or(image_path);

    // Construct the full path to the image
    let image_full_path = resolve_album_image_path(album_name, clean_image_path);

    image_full_path.exists()
}

/// Set the overwrite-album flag (typically from CLI)
pub fn set_overwrite_album_from_cli(flag: bool) {
    use crate::types::OVERWRITE_ALBUM;
    *OVERWRITE_ALBUM
        .lock()
        .expect("OVERWRITE_ALBUM lock poisoned") = flag;
}

/// Get the overwrite-album flag
pub fn get_overwrite_album_from_cli() -> bool {
    use crate::types::OVERWRITE_ALBUM;
    *OVERWRITE_ALBUM
        .lock()
        .expect("OVERWRITE_ALBUM lock poisoned")
}

/// Creates a timestamped sibling backup (`<stem>.created-<YYYYMMDD-HHMMSS>[.<ext>]`)
/// when `path` already exists on disk.
///
/// If a backup with the exact same second already exists, appends `-1`, `-2`, ...
/// before the extension so earlier backups from the same second are preserved.
/// Returns `Ok(Some(backup_path))` when a backup was written, or `Ok(None)` when
/// `path` does not exist.
pub fn backup_existing_file_timestamped(path: &Path) -> std::io::Result<Option<PathBuf>> {
    if !path.exists() {
        return Ok(None);
    }
    let Some(stem) = path.file_stem().and_then(|s| s.to_str()) else {
        return Ok(None);
    };
    let ts = crate::time_utils::formatted_now("%Y%m%d-%H%M%S");
    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("");
    let make_candidate = |suffix: Option<usize>| {
        let name = match (ext.is_empty(), suffix) {
            (true, None) => format!("{stem}.created-{ts}"),
            (false, None) => format!("{stem}.created-{ts}.{ext}"),
            (true, Some(n)) => format!("{stem}.created-{ts}-{n}"),
            (false, Some(n)) => format!("{stem}.created-{ts}-{n}.{ext}"),
        };
        path.with_file_name(name)
    };
    let mut backup_path = make_candidate(None);
    let mut counter = 1usize;
    while backup_path.exists() {
        backup_path = make_candidate(Some(counter));
        counter += 1;
    }
    std::fs::copy(path, &backup_path)?;
    Ok(Some(backup_path))
}

/// Gets the appropriate image path, using placeholder if the original doesn't exist
pub fn get_image_path_or_placeholder(album_name: &str, image_path: &str) -> String {
    if image_path.is_empty() {
        return "images/no_image_placeholder.png".to_string();
    }

    if image_exists(album_name, image_path) {
        image_path.to_string()
    } else {
        debug!("Image {} not found, using placeholder", image_path);
        "images/no_image_placeholder.png".to_string()
    }
}

#[cfg(test)]
#[path = "file_utils_tests.rs"]
mod tests;
