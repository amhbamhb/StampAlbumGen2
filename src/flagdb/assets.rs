use super::{Fetcher, countries};
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
};

type AssetResult<T> = Result<T, Box<dyn std::error::Error>>;

pub(super) fn flag_directories() -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    if let Some(path) = std::env::var_os("STAMP_FLAGS_DIR") {
        let path = PathBuf::from(path);
        if path.join("flags").is_dir() && !path.join("flag_codes.json").is_file() {
            dirs.push(path.join("flags"));
        }
        dirs.push(path.clone());
        dirs.push(path.join("flags"));
    }
    dirs.push(PathBuf::from("flags"));
    if let Ok(exe) = std::env::current_exe()
        && let Some(parent) = exe.parent()
    {
        dirs.push(parent.join("flags"));
    }
    if let Ok(cwd) = std::env::current_dir()
        && let Some(parent) = cwd.parent()
    {
        dirs.push(parent.join("flags"));
    }
    dirs.push(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("flags"));
    dirs.dedup();
    dirs
}

fn validate(bytes: &[u8], extension: &str) -> AssetResult<()> {
    match extension {
        "png" => {
            image::load_from_memory_with_format(bytes, image::ImageFormat::Png)?;
        }
        "svg" => {
            usvg::Tree::from_data(bytes, &usvg::Options::default())?;
        }
        _ => return Err(format!("Unsupported flag image type: {extension}").into()),
    }
    Ok(())
}

fn valid_file(path: &Path) -> AssetResult<()> {
    let ext = path.extension().and_then(|ext| ext.to_str()).unwrap_or("");
    match ext {
        "png" => {
            // Fast header-only PNG signature + IHDR validation (avoids full pixel decode on cache hits).
            let reader = image::ImageReader::open(path)?.with_guessed_format()?;
            if reader.format() != Some(image::ImageFormat::Png) {
                return Err("Cached flag file is not a valid PNG".into());
            }
            let (w, h) = reader.into_dimensions()?;
            if w == 0 || h == 0 {
                return Err("Cached flag PNG has zero dimensions".into());
            }
            Ok(())
        }
        _ => {
            let bytes = fs::read(path)?;
            validate(&bytes, ext)
        }
    }
}

fn write_atomic(path: &Path, bytes: &[u8]) -> AssetResult<()> {
    let parent = path.parent().ok_or("Flag image path has no parent")?;
    fs::create_dir_all(parent)?;
    let mut file = tempfile::NamedTempFile::new_in(parent)?;
    file.write_all(bytes)?;
    file.as_file().sync_all()?;
    file.persist(path)?;
    Ok(())
}

fn rasterize(bytes: &[u8], size: &str) -> AssetResult<Vec<u8>> {
    let tree = usvg::Tree::from_data(bytes, &usvg::Options::default())?;
    let pixels: u32 = size[1..].parse()?;
    let scale = if size.starts_with('w') {
        pixels as f32 / tree.size().width()
    } else {
        pixels as f32 / tree.size().height()
    };
    let width = (tree.size().width() * scale).ceil() as u32;
    let height = (tree.size().height() * scale).ceil() as u32;
    if width == 0 || height == 0 || width > 4096 || height > 4096 {
        return Err("Flag SVG dimensions exceed the supported range".into());
    }
    let mut pixmap = tiny_skia::Pixmap::new(width, height).ok_or("Cannot allocate flag image")?;
    resvg::render(
        &tree,
        tiny_skia::Transform::from_scale(scale, scale),
        &mut pixmap.as_mut(),
    );
    Ok(pixmap.encode_png()?)
}

pub(super) async fn ensure_flag(
    alpha: &str,
    size: &str,
    fetcher: &dyn Fetcher,
    directories: &[PathBuf],
    overwrite: bool,
) -> AssetResult<String> {
    let alpha = alpha.trim().to_lowercase();
    if !countries::valid_code(&alpha)
        || !matches!(size.as_bytes().first(), Some(b'w' | b'h'))
        || !size.get(1..).is_some_and(|value| {
            !value.is_empty()
                && value.bytes().all(|byte| byte.is_ascii_digit())
                && value
                    .parse::<u32>()
                    .is_ok_and(|pixels| (1..=4096).contains(&pixels))
        })
    {
        return Err("Flag lookup requires an alpha-2 code and size w1..w4096 or h1..h4096".into());
    }
    if !overwrite {
        for dir in directories {
            for name in [
                format!("{alpha}-{size}.png"),
                format!("{alpha}-{size}.svg"),
                format!("{alpha}.png"),
                format!("{alpha}.svg"),
            ] {
                let path = dir.join(name);
                match valid_file(&path) {
                    Ok(()) => {
                        if path.extension().is_some_and(|ext| ext == "svg") {
                            let png = path.with_file_name(format!("{alpha}-{size}.png"));
                            let result = fs::read(&path)
                                .map_err(Into::into)
                                .and_then(|bytes| rasterize(&bytes, size))
                                .and_then(|bytes| write_atomic(&png, &bytes));
                            match result {
                                Ok(()) => return Ok(png.to_string_lossy().to_string()),
                                Err(error) => log::warn!(
                                    "Cannot rasterize cached flag {}: {error}",
                                    path.display()
                                ),
                            }
                        } else {
                            return Ok(path.to_string_lossy().to_string());
                        }
                    }
                    Err(error) => {
                        if !is_missing(error.as_ref()) {
                            log::warn!("Ignoring invalid cached flag {}: {error}", path.display());
                        }
                    }
                }
            }
        }
    }

    let mut target = None;
    for dir in directories {
        match fs::create_dir_all(dir).and_then(|_| tempfile::NamedTempFile::new_in(dir)) {
            Ok(_) => {
                target = Some(dir);
                break;
            }
            Err(error) => log::warn!("Cannot write flag cache {}: {error}", dir.display()),
        }
    }
    let target = target.ok_or("No writable flag cache directory")?;
    let path = target.join(format!("{alpha}-{size}.png"));
    let sources = [
        (
            format!("https://countries.nexperts.nl/flags/{alpha}.png"),
            "png",
        ),
        (
            format!("https://countries.nexperts.nl/flags/{alpha}.svg"),
            "svg",
        ),
        (format!("https://flagcdn.com/{size}/{alpha}.png"), "png"),
    ];
    let mut failures = Vec::new();
    for (url, extension) in sources {
        let attempt = async {
            let (status, _headers, bytes) = fetcher.fetch_bytes(&url).await?;
            if !status.is_success() {
                return Err(format!("HTTP {status}").into());
            }
            validate(&bytes, extension)?;
            let bytes = if extension == "svg" {
                rasterize(&bytes, size)?
            } else {
                bytes
            };
            validate(&bytes, "png")?;
            Ok::<_, Box<dyn std::error::Error>>(bytes)
        }
        .await;
        match attempt {
            Ok(bytes) => {
                write_atomic(&path, &bytes)?;
                return Ok(path.to_string_lossy().to_string());
            }
            Err(error) => {
                log::warn!("Flag source failed {url}: {error}");
                failures.push(format!("{url}: {error}"));
            }
        }
    }
    Err(format!("No valid flag for {alpha}: {}", failures.join("; ")).into())
}

pub(super) fn local_album_flag(dir: &Path) -> Option<PathBuf> {
    for name in ["flag_placeholder.png", "flag_placeholder.svg"] {
        let path = dir.join(name);
        match valid_file(&path) {
            Ok(()) => return Some(path),
            Err(error) => {
                if !is_missing(error.as_ref()) {
                    log::warn!("Invalid album-local flag {}: {error}", path.display());
                }
            }
        }
    }
    None
}

fn is_missing(error: &(dyn std::error::Error + 'static)) -> bool {
    error
        .downcast_ref::<std::io::Error>()
        .is_some_and(|error| error.kind() == std::io::ErrorKind::NotFound)
}

pub(super) fn copy_to_album(source: &Path, dir: &Path) -> AssetResult<String> {
    valid_file(source)?;
    let extension = source
        .extension()
        .and_then(|ext| ext.to_str())
        .ok_or("Flag extension missing")?;
    let path = dir.join(format!("flag_placeholder.{extension}"));
    let src_bytes = fs::read(source)?;
    if fs::read(&path)
        .ok()
        .is_some_and(|existing| existing == src_bytes)
    {
        return Ok(path.to_string_lossy().to_string());
    }
    write_atomic(&path, &src_bytes)?;
    Ok(path.to_string_lossy().to_string())
}

#[cfg(test)]
#[path = "assets_tests.rs"]
mod tests;
