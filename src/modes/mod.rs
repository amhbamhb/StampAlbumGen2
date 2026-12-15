mod colnect_inbox;
mod database;
mod scraping;

pub use database::{run_database_mode, run_stampworld_file_import};
pub use scraping::run_scraping_mode;

fn canonical_album_dir_name(name: &str) -> String {
    name.trim().replace(' ', "-")
}

fn resolve_runtime_albums_root() -> std::path::PathBuf {
    if let Ok(from_env) = std::env::var("STAMP_ALBUMS_ROOT") {
        let trimmed = from_env.trim();
        if !trimmed.is_empty() {
            return std::path::PathBuf::from(trimmed);
        }
    }

    if let Some(from_cfg) =
        crate::config::load_config("config.toml").effective_bootstrap_albums_root_path()
    {
        let trimmed = from_cfg.trim();
        if !trimmed.is_empty() {
            return std::path::PathBuf::from(trimmed);
        }
    }

    std::path::PathBuf::from("Albums")
}

fn has_downloaded_images(images_dir: &std::path::Path) -> bool {
    let Ok(entries) = std::fs::read_dir(images_dir) else {
        return false;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let Some(file_name) = path.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        if file_name.starts_with("no_image") {
            continue;
        }
        let ext = path
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        if matches!(ext.as_str(), "jpg" | "jpeg" | "png" | "webp") {
            return true;
        }
    }
    false
}
