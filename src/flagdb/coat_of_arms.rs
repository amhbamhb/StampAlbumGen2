use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

use crate::stampworld::fetch::{Fetcher, ReqwestFetcher};

use super::nexperts::{cache_country_info, extract_coa_from_nexperts_html};
use super::svg_raster::{try_rasterize_svg_to_png, write_placeholder_png};
use super::{country_to_code, normalize_country_input};

/// Ensure coat of arms SVG exists for the given alpha2 code in flags/coats_of_arms/, download
/// from restcountries.com if missing. Returns path to downloaded file on success.
pub async fn ensure_coat_of_arms(alpha2: &str) -> Result<String, Box<dyn std::error::Error>> {
    let fetcher = ReqwestFetcher::new_for_api();
    ensure_coat_of_arms_with_fetcher(alpha2, &fetcher).await
}

fn is_valid_cached_raster_header(path: &Path) -> bool {
    image::ImageReader::open(path)
        .ok()
        .and_then(|r| r.with_guessed_format().ok())
        .and_then(|r| r.into_dimensions().ok())
        .is_some_and(|(w, h)| w > 0 && h > 0)
}

pub async fn ensure_coat_of_arms_with_fetcher(
    alpha2: &str,
    fetcher: &dyn Fetcher,
) -> Result<String, Box<dyn std::error::Error>> {
    let alpha = alpha2.to_lowercase();
    let svg_filename = format!("{}.svg", alpha);
    let png_filename = format!("{}.png", alpha);

    // Honor overwrite config up front so cached local PNGs/SVGs are skipped only when
    // overwrite is explicitly requested.
    let cfg = crate::config::load_effective_config("config.toml");
    let overwrite_coa = cfg.flag_cover_overwrite_coa.unwrap_or(false);

    // Candidate directories to look for an existing coat of arms image.
    let mut candidates: Vec<PathBuf> = Vec::new();
    // Environment override: accept either STAMP_FLAGS_DIR as the flags
    // directory itself or as the parent containing a `flags/` directory.
    if let Ok(p) = std::env::var("STAMP_FLAGS_DIR") {
        let pbuf = PathBuf::from(&p);
        // Direct `coats_of_arms` under the provided dir
        candidates.push(pbuf.join("coats_of_arms"));
        // Or the common layout where the provided dir is the parent and
        // the actual flags live in a `flags/` subdirectory.
        candidates.push(pbuf.join("flags").join("coats_of_arms"));
    }
    // Current working directory 'flags/coats_of_arms'
    candidates.push(PathBuf::from("flags").join("coats_of_arms"));
    // Executable parent 'flags/coats_of_arms'
    if let Ok(exe) = std::env::current_exe()
        && let Some(parent) = exe.parent()
    {
        candidates.push(parent.join("flags").join("coats_of_arms"));
    }
    // Parent of cwd 'flags/coats_of_arms'
    if let Ok(cwd) = std::env::current_dir()
        && let Some(parent) = cwd.parent()
    {
        candidates.push(parent.join("flags").join("coats_of_arms"));
    }
    // Build-time manifest 'flags/coats_of_arms' (source tree)
    candidates.push(
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("flags")
            .join("coats_of_arms"),
    );

    if !overwrite_coa {
        for dir in candidates.iter() {
            // Check cached PNG directly first so PNGs fetched from neXperts (which have
            // no .svg sibling) hit local cache immediately with zero network requests.
            let png_candidate = dir.join(&png_filename);
            if png_candidate.is_file() && is_valid_cached_raster_header(&png_candidate) {
                return Ok(png_candidate.to_string_lossy().to_string());
            }

            let svg_candidate = dir.join(&svg_filename);
            if svg_candidate.is_file() {
                if try_rasterize_svg_to_png(&svg_candidate, &png_candidate).unwrap_or(false) {
                    return Ok(png_candidate.to_string_lossy().to_string());
                }
                return Ok(svg_candidate.to_string_lossy().to_string());
            }
        }
    }

    // Not found locally: pick a writeable target directory to store downloaded coats of arms.
    let mut target_dir = PathBuf::from("flags").join("coats_of_arms");
    if let Ok(p) = std::env::var("STAMP_FLAGS_DIR") {
        let cand = PathBuf::from(p).join("coats_of_arms");
        if fs::create_dir_all(&cand).is_ok() {
            target_dir = cand;
        }
    }
    if !target_dir.exists()
        && fs::create_dir_all(&target_dir).is_err()
        && let Ok(exe) = std::env::current_exe()
        && let Some(parent) = exe.parent()
    {
        let alt = parent.join("flags").join("coats_of_arms");
        if fs::create_dir_all(&alt).is_ok() {
            target_dir = alt;
        }
    }

    let filepath = target_dir.join(&svg_filename);
    let png_target = target_dir.join(&png_filename);

    // If overwrite is disabled and a valid file already exists in target_dir, return it.
    if !overwrite_coa {
        if png_target.is_file() && is_valid_cached_raster_header(&png_target) {
            return Ok(png_target.to_string_lossy().to_string());
        }
        if filepath.is_file() {
            return Ok(filepath.to_string_lossy().to_string());
        }
    }

    // First try neXperts countries API for coat (preferred source): PNG then SVG.
    // This provides a predictable, high-quality asset set.
    if overwrite_coa || !filepath.exists() {
        let nex_png = format!("https://countries.nexperts.nl/coa/{}.png", alpha);
        if let Ok((_s, _h, bytes)) = fetcher.fetch_bytes(&nex_png).await {
            let target_dir_coa = PathBuf::from("flags").join("coats_of_arms");
            let _ = std::fs::create_dir_all(&target_dir_coa);
            let out_path = target_dir_coa.join(format!("{}.png", alpha));
            let mut f = std::fs::File::create(&out_path)?;
            f.write_all(&bytes)?;
            // copy into target filepath location if different
            if out_path != filepath.with_extension("png") {
                let _ = std::fs::create_dir_all(filepath.parent().unwrap_or(&target_dir_coa));
                let _ = std::fs::copy(&out_path, filepath.with_extension("png"))?;
                return Ok(filepath.with_extension("png").to_string_lossy().to_string());
            }
            return Ok(out_path.to_string_lossy().to_string());
        }

        // Try neXperts SVG
        let nex_svg = format!("https://countries.nexperts.nl/coa/{}.svg", alpha);
        if let Ok((_s, _h, bytes)) = fetcher.fetch_bytes(&nex_svg).await {
            let target_dir_coa = PathBuf::from("flags").join("coats_of_arms");
            let _ = std::fs::create_dir_all(&target_dir_coa);
            let out_path = target_dir_coa.join(format!("{}.svg", alpha));
            let mut f = std::fs::File::create(&out_path)?;
            f.write_all(&bytes)?;
            let png_path = out_path.with_extension("png");
            if try_rasterize_svg_to_png(&out_path, &png_path).unwrap_or(false) {
                return Ok(png_path.to_string_lossy().to_string());
            }
            return Ok(out_path.to_string_lossy().to_string());
        }
    }

    // Query restcountries API for coatOfArms URL. Try v5 first, then v3 as fallback.
    // Prefer minimal-field v5 endpoint, fall back to other shapes
    let candidates = [
        format!(
            "https://restcountries.com/v5.1/alpha/{}?fields=coatOfArms",
            alpha
        ),
        format!(
            "https://restcountries.com/v5.1/alpha?codes={}&fields=coatOfArms",
            alpha
        ),
        format!(
            "https://restcountries.com/v3.1/alpha/{}?fields=coatOfArms",
            alpha
        ),
        format!(
            "https://restcountries.com/v3.1/alpha?codes={}&fields=coatOfArms",
            alpha
        ),
    ];

    let mut body: Option<String> = None;
    let mut last_err: Option<String> = None;
    for url in candidates.iter() {
        match fetcher.fetch_text(url).await {
            Ok((_s, b)) => {
                body = Some(b);
                break;
            }
            Err(e) => {
                // remember the last error but continue to next candidate
                last_err = Some(format!("fetch {} failed: {}", url, e));
            }
        }
    }

    // If restcountries did not provide usable coat, try neXperts countries API (provides /coa/{code}.svg/png)
    if body.is_none()
        || body
            .as_ref()
            .map(|s| s.contains("deprecated"))
            .unwrap_or(false)
    {
        // try neXperts country full info first
        let nex_info_url = format!("https://countries.nexperts.nl/{alpha}");
        if let Ok((_s, b)) = fetcher.fetch_text(&nex_info_url).await {
            // save a copy into a small sqlite cache for future
            let _ = cache_country_info(&alpha, &b);
            // try to parse links to coa or flag from the returned content (it's HTML)
            if let Some(coa_url) = extract_coa_from_nexperts_html(&b, &alpha) {
                // download bytes
                if let Ok((_st, _headers, bytes)) = fetcher.fetch_bytes(&coa_url).await {
                    let ext = if coa_url.to_lowercase().ends_with(".png") {
                        "png"
                    } else {
                        "svg"
                    };
                    let final_path = target_dir.join(format!("{}.{}", alpha, ext));
                    let mut out = std::fs::File::create(&final_path)?;
                    out.write_all(&bytes)?;
                    if ext == "png" {
                        return Ok(final_path.to_string_lossy().to_string());
                    }
                    let png_path = final_path.with_extension("png");
                    if try_rasterize_svg_to_png(&final_path, &png_path).unwrap_or(false) {
                        return Ok(png_path.to_string_lossy().to_string());
                    }
                }
            }
        }
    }

    let body = match body {
        Some(b) => b,
        None => {
            if let Some(e) = last_err {
                return Err(e.into());
            }
            return Err("Failed to fetch country data from restcountries API".into());
        }
    };

    // Parse JSON and try to extract coatOfArms.svg or coatOfArms.png from a variety
    // of possible response shapes (array, single object, nested 'data' responses).
    let v: serde_json::Value = serde_json::from_str(&body)?;

    // Helper to inspect a JSON value for coat urls
    fn extract_from_obj(o: &serde_json::Value) -> Option<String> {
        if let Some(coa) = o.get("coatOfArms") {
            if let Some(s) = coa.get("svg").and_then(|x| x.as_str())
                && !s.trim().is_empty()
            {
                return Some(s.to_string());
            }
            if let Some(s) = coa.get("png").and_then(|x| x.as_str())
                && !s.trim().is_empty()
            {
                return Some(s.to_string());
            }
        }
        None
    }

    // If the API responded with an error structure, create a placeholder PNG
    // so album generation can continue (the absence of a coat should not
    // abort the whole run). Surface the message to logs for diagnosis.
    if let Some(errors) = v.get("errors")
        && let Some(first) = errors.get(0)
        && let Some(msg) = first.get("message").and_then(|m| m.as_str())
    {
        log::warn!("restcountries API error: {}", msg);
        let png_path = filepath.with_extension("png");
        if let Some(parent) = png_path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        write_placeholder_png(&png_path, 320, 240);
        return Ok(png_path.to_string_lossy().to_string());
    }

    // Try a few shapes: array of objects, single object, or nested data->... structures.
    let mut coa_url_opt: Option<String> = None;
    if let Some(items) = v.as_array() {
        for item in items {
            if let Some(s) = extract_from_obj(item) {
                coa_url_opt = Some(s);
                break;
            }
        }
    } else if v.is_object() {
        // Direct object
        if let Some(s) = extract_from_obj(&v) {
            coa_url_opt = Some(s);
        } else if let Some(data) = v.get("data") {
            if let Some(items) = data.as_array() {
                for item in items {
                    if let Some(s) = extract_from_obj(item) {
                        coa_url_opt = Some(s);
                        break;
                    }
                }
            } else if data.is_object()
                && let Some(s) = extract_from_obj(data)
            {
                coa_url_opt = Some(s);
            }
        }
    }

    if let Some(coa_url) = coa_url_opt {
        if coa_url.trim().is_empty() {
            return Err("No coatOfArms URL provided by API".into());
        }

        // Download the bytes and inspect headers to decide extension
        let (_s, headers, bytes) = fetcher.fetch_bytes(&coa_url).await?;

        // Decide on extension: prefer Content-Type header, fall back to URL suffix
        let mut ext = None::<&str>;
        if let Some(ct) = headers.get(reqwest::header::CONTENT_TYPE)
            && let Ok(cts) = ct.to_str()
        {
            if cts.contains("svg") {
                ext = Some("svg");
            } else if cts.contains("png") {
                ext = Some("png");
            }
        }
        if ext.is_none() {
            if coa_url.to_lowercase().ends_with(".png") {
                ext = Some("png");
            } else if coa_url.to_lowercase().ends_with(".svg") {
                ext = Some("svg");
            }
        }
        let ext = ext.unwrap_or("svg");

        let final_path = target_dir.join(format!("{}.{}", alpha, ext));
        let mut out = fs::File::create(&final_path)?;
        out.write_all(&bytes)?;

        // If the downloaded asset is already a PNG, return it directly
        if ext.eq_ignore_ascii_case("png") {
            return Ok(final_path.to_string_lossy().to_string());
        }

        // If we have an SVG, attempt to rasterize to PNG for printing support.
        let png_path = final_path.with_extension("png");
        if try_rasterize_svg_to_png(&final_path, &png_path).unwrap_or(false) {
            return Ok(png_path.to_string_lossy().to_string());
        }

        // As a last resort, return the SVG path (caller may still use it),
        // but note the application can't print SVG directly — higher layers
        // should detect this and prefer a PNG. We still return the SVG so
        // callers can inspect or rerun rasterization later.
        return Ok(final_path.to_string_lossy().to_string());
    }

    Err("Coat of arms not available for this country".into())
}

/// Convenience: try to find a coat of arms for the provided country name and copy it into the given album images dir
pub async fn copy_coa_for_album(
    country: &str,
    album_images_dir: &str,
) -> Result<String, Box<dyn std::error::Error>> {
    // Normalize input to handle hyphens/underscores and casing
    let norm = normalize_country_input(country).await;
    if let Some(code) = country_to_code(&norm).await {
        let downloaded = ensure_coat_of_arms(&code).await?;
        fs::create_dir_all(album_images_dir)?;
        let src_path = Path::new(&downloaded).to_path_buf();
        // If the source is a small PNG, try to find an SVG sibling and
        // re-rasterize it at a larger target size so the album gets a
        // high-quality coat PNG. This covers the case where a previously
        // cached small PNG exists but a higher-quality SVG is present.
        if src_path
            .extension()
            .and_then(|s| s.to_str())
            .is_some_and(|ext| ext.eq_ignore_ascii_case("png"))
        {
            // Check current PNG width via header-only read (avoids full pixel decode).
            let svg_candidate = src_path.with_extension("svg");
            if svg_candidate.exists()
                && let Ok(reader) =
                    image::ImageReader::open(&src_path).and_then(|r| r.with_guessed_format())
                && let Ok((w, _h)) = reader.into_dimensions()
            {
                let target_width: u32 = std::env::var("COAT_TARGET_WIDTH")
                    .ok()
                    .and_then(|s| s.parse::<u32>().ok())
                    .unwrap_or(600);
                if w < target_width {
                    // Attempt rasterization from the SVG into the PNG path.
                    let _ = try_rasterize_svg_to_png(&svg_candidate, &src_path);
                }
            }
        }
        // Choose dest filename by source extension so we copy the rasterized
        // PNG when available, otherwise fall back to SVG.
        let dest_name = match src_path.extension().and_then(|s| s.to_str()) {
            Some("png") | Some("jpg") | Some("jpeg") => "coat_of_arms.png",
            _ => "coat_of_arms.svg",
        };
        let dest = Path::new(album_images_dir).join(dest_name);
        let already_identical = fs::metadata(&dest)
            .ok()
            .zip(fs::metadata(&downloaded).ok())
            .is_some_and(|(d, s)| d.len() == s.len())
            && fs::read(&dest)
                .ok()
                .zip(fs::read(&downloaded).ok())
                .is_some_and(|(d, s)| d == s);
        if !already_identical {
            fs::copy(&downloaded, &dest)?;
        }
        Ok(dest.to_string_lossy().to_string())
    } else {
        Err("No country code match".into())
    }
}
