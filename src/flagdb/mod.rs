use std::collections::HashMap;
use std::fs;
use std::path::Path;
use std::sync::LazyLock;

use crate::stampworld::fetch::{Fetcher, ReqwestFetcher};

mod assets;
mod coat_of_arms;
mod countries;
mod nexperts;
mod svg_raster;

pub use coat_of_arms::{copy_coa_for_album, ensure_coat_of_arms, ensure_coat_of_arms_with_fetcher};

/// Bundled ISO country names/codes plus the application's established aliases.
pub async fn default_flag_map() -> HashMap<String, String> {
    static MAP: LazyLock<Result<HashMap<String, String>, String>> =
        LazyLock::new(countries::bundled_map);
    match &*MAP {
        Ok(map) => map.clone(),
        Err(error) => {
            log::error!("Cannot load bundled ISO country codes: {error}");
            HashMap::new()
        }
    }
}

/// Merge the first valid local name-to-code override file over bundled ISO data.
pub async fn load_flag_map_from_fs() -> HashMap<String, String> {
    let mut map = default_flag_map().await;
    for dir in assets::flag_directories() {
        let path = dir.join("flag_codes.json");
        let result = match fs::read_to_string(&path) {
            Ok(contents) => serde_json::from_str::<HashMap<String, String>>(&contents)
                .map_err(|error| error.to_string())
                .and_then(|overrides| countries::merge_overrides(&mut map, overrides)),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => continue,
            Err(error) => Err(error.to_string()),
        };
        match result {
            Ok(()) => return map,
            Err(error) => log::warn!("Cannot load flag overrides {}: {error}", path.display()),
        }
    }
    map
}

/// Given a country name, attempt to return an alpha-2 code (lowercase) using simple normalization.
pub async fn country_to_code(country: &str) -> Option<String> {
    let map = load_flag_map_from_fs().await;
    let key = countries::normalize(country);
    if let Some(code) = map.get(&key) {
        return Some(code.clone());
    }

    // Fallback: some albums are sub-national regions (provinces/states) like "New Brunswick"
    // Provide a small mapping from common region names to their parent country codes so a
    // sensible flag (e.g. Canada) can be used for the cover page when the album is regional.
    let mut region_map: HashMap<String, String> = HashMap::new();
    // Canadian provinces (common names)
    region_map.insert("new brunswick".to_string(), "ca".to_string());
    region_map.insert("british columbia".to_string(), "ca".to_string());
    region_map.insert("nova scotia".to_string(), "ca".to_string());
    region_map.insert("prince edward island".to_string(), "ca".to_string());
    region_map.insert("ontario".to_string(), "ca".to_string());
    region_map.insert("quebec".to_string(), "ca".to_string());
    region_map.insert("manitoba".to_string(), "ca".to_string());
    region_map.insert("saskatchewan".to_string(), "ca".to_string());
    region_map.insert("newfoundland".to_string(), "ca".to_string());

    // US states (examples) - fallback to 'us' for obvious matches
    region_map.insert("alabama".to_string(), "us".to_string());
    region_map.insert("alaska".to_string(), "us".to_string());
    region_map.insert("california".to_string(), "us".to_string());
    region_map.insert("new york".to_string(), "us".to_string());

    if let Some(code) = region_map.get(&key) {
        return Some(code.clone());
    }

    None
}

/// Normalize free-form country input into a canonical lookup key.
/// Replaces common separators with spaces and lowercases so callers can
/// accept values like "United-States" or "United_States".
pub async fn normalize_country_input(country: &str) -> String {
    countries::normalize(country)
}

/// Ensure flag image exists for the given alpha2 code in flags/, download from FlagCDN if missing.
/// size example: "w80" or "w320". Returns path to downloaded file on success.
pub async fn ensure_flag_image(
    alpha2: &str,
    size: &str,
) -> Result<String, Box<dyn std::error::Error>> {
    // Backwards-compatible wrapper that uses the default ReqwestFetcher.
    let fetcher = ReqwestFetcher::new();
    ensure_flag_image_with_fetcher(alpha2, size, &fetcher).await
}

/// Ensure flag image exists for the given alpha2 code in flags/, download from FlagCDN if missing.
/// size example: "w80" or "w320". Returns path to downloaded file on success.
pub async fn ensure_flag_image_with_fetcher(
    alpha2: &str,
    size: &str,
    fetcher: &dyn Fetcher,
) -> Result<String, Box<dyn std::error::Error>> {
    let cfg = crate::config::load_effective_config("config.toml");
    assets::ensure_flag(
        alpha2,
        size,
        fetcher,
        &assets::flag_directories(),
        cfg.flag_cover_overwrite_flag.unwrap_or(false),
    )
    .await
}

/// Copy a validated flag to the album, retaining a valid local flag on lookup/download failure.
pub async fn copy_flag_for_album(
    country: &str,
    album_images_dir: &str,
    size: &str,
) -> Result<String, Box<dyn std::error::Error>> {
    let result = match country_to_code(country).await {
        Some(code) => ensure_flag_image(&code, size).await.and_then(|downloaded| {
            assets::copy_to_album(Path::new(&downloaded), Path::new(album_images_dir))
        }),
        None => Err(format!("No country code match for {country:?}").into()),
    };
    match result {
        Ok(path) => Ok(path),
        Err(error) => {
            log::warn!("Flag lookup/copy failed for {country:?}: {error}");
            if let Some(local) = assets::local_album_flag(Path::new(album_images_dir)) {
                log::warn!("Using existing album-local flag {}", local.display());
                Ok(local.to_string_lossy().to_string())
            } else {
                Err(error)
            }
        }
    }
}

#[cfg(test)]
use image::GenericImageView;
#[cfg(test)]
use svg_raster::try_rasterize_svg_to_png;

#[cfg(test)]
mod tests;
