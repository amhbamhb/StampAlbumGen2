use std::path::Path;
use std::process::Command;

/// Write a plain white canvas with a thin grey border as a fallback placeholder PNG.
pub(super) fn write_placeholder_png(path: &Path, width: u32, height: u32) {
    let w = width.max(2);
    let h = height.max(2);
    let mut im = image::RgbaImage::new(w, h);
    for px in im.pixels_mut() {
        *px = image::Rgba([255, 255, 255, 255]);
    }
    for x in 0..w {
        im.put_pixel(x, 0, image::Rgba([200, 200, 200, 255]));
        im.put_pixel(x, h - 1, image::Rgba([200, 200, 200, 255]));
    }
    for y in 0..h {
        im.put_pixel(0, y, image::Rgba([200, 200, 200, 255]));
        im.put_pixel(w - 1, y, image::Rgba([200, 200, 200, 255]));
    }
    let _ = im.save(path);
}

/// Compute `(target_width, target_height, render_width, render_height)` preserving SVG aspect ratio.
fn compute_svg_render_dims(svg_w: f64, svg_h: f64) -> (u32, u32, u32, u32) {
    // Behavior is controlled via environment variables:
    // - COAT_TARGET_WIDTH (px) default 600
    // - COAT_UPSCALE_FACTOR (float) default 4.0 (render at 4x the final size)
    let target_width: u32 = std::env::var("COAT_TARGET_WIDTH")
        .ok()
        .and_then(|s| s.parse::<u32>().ok())
        .unwrap_or(600);
    let upscale: f32 = std::env::var("COAT_UPSCALE_FACTOR")
        .ok()
        .and_then(|s| s.parse::<f32>().ok())
        .unwrap_or(4.0);

    let target_w_f = target_width as f64;
    let target_h_f = (target_w_f * svg_h) / svg_w;
    let target_h = target_h_f.ceil() as u32;

    let cap_dim: u32 = 10000;
    let render_w = std::cmp::min((target_w_f * (upscale as f64)).ceil() as u32, cap_dim);
    let render_h = std::cmp::min((target_h_f * (upscale as f64)).ceil() as u32, cap_dim);

    (target_width, target_h, render_w, render_h)
}

/// Try to rasterize an SVG file to PNG using pure-Rust `resvg` first, then external tools,
/// falling back to a plain placeholder PNG when no rasterizer succeeds.
pub(super) fn try_rasterize_svg_to_png(
    svg: &Path,
    png: &Path,
) -> Result<bool, Box<dyn std::error::Error>> {
    // First try a pure-Rust SVG rasterizer (resvg + usvg + tiny-skia). This
    // keeps the build self-contained and deterministic in CI. If this path
    // fails for any reason, fall back to external command-line tools, and
    // finally to a simple placeholder PNG.
    if let Ok(svg_bytes) = std::fs::read(svg) {
        match (|| -> Result<bool, Box<dyn std::error::Error>> {
            let mut opt = usvg::Options::default();
            if let Some(parent) = svg.parent() {
                opt.resources_dir = Some(parent.to_path_buf());
            }
            let rtree = usvg::Tree::from_data(&svg_bytes, &opt)
                .map_err(|e| format!("usvg parse error: {}", e))?;
            let width = rtree.size().width().ceil() as u32;
            let height = rtree.size().height().ceil() as u32;
            if width == 0 || height == 0 {
                return Err("SVG has zero width or height".into());
            }

            let svg_w = rtree.size().width() as f64;
            let svg_h = rtree.size().height() as f64;
            if svg_w == 0.0 || svg_h == 0.0 {
                return Err("SVG has zero logical width/height".into());
            }

            let (target_width, target_h, render_w, render_h) =
                compute_svg_render_dims(svg_w, svg_h);

            let mut pixmap = tiny_skia::Pixmap::new(render_w, render_h)
                .ok_or("failed to allocate pixmap for high-res render")?;

            let scale_x = (render_w as f64) / svg_w;
            let scale_y = (render_h as f64) / svg_h;
            let transform = tiny_skia::Transform::from_scale(scale_x as f32, scale_y as f32);
            resvg::render(&rtree, transform, &mut pixmap.as_mut());

            // Convert tiny-skia pixmap into an image::RgbaImage directly
            // and downsample in-memory using the image crate.
            let data = pixmap.data().to_vec();
            let img_buf =
                image::ImageBuffer::<image::Rgba<u8>, Vec<u8>>::from_raw(render_w, render_h, data)
                    .ok_or("failed to create image buffer from pixmap data")?;
            let dynimg = image::DynamicImage::ImageRgba8(img_buf);
            let final_img = dynimg.resize_exact(
                target_width,
                target_h,
                image::imageops::FilterType::Lanczos3,
            );
            final_img.save(png)?;
            Ok(true)
        })() {
            Ok(true) => return Ok(true),
            Ok(false) => { /* continue to fallback methods */ }
            Err(e) => {
                log::warn!("resvg rasterization failed: {}", e);
            }
        }
    }

    // Try rsvg-convert first. Prefer to produce a high-resolution PNG and
    // downsample it to the target final size for quality (Lanczos3).
    if which::which("rsvg-convert").is_ok() {
        if let Ok(svg_bytes) = std::fs::read(svg)
            && let Ok(tree) = {
                let mut opt = usvg::Options::default();
                if let Some(parent) = svg.parent() {
                    opt.resources_dir = Some(parent.to_path_buf());
                }
                usvg::Tree::from_data(&svg_bytes, &opt)
            }
        {
            let svg_w = tree.size().width() as f64;
            let svg_h = tree.size().height() as f64;
            if svg_w > 0.0 && svg_h > 0.0 {
                let (target_width, target_h, render_w, render_h) =
                    compute_svg_render_dims(svg_w, svg_h);

                let tmp = tempfile::NamedTempFile::new()?;
                let tmp_path = tmp.path().to_path_buf();
                let status = Command::new("rsvg-convert")
                    .arg("-w")
                    .arg(render_w.to_string())
                    .arg("-h")
                    .arg(render_h.to_string())
                    .arg("-o")
                    .arg(&tmp_path)
                    .arg(svg)
                    .status()?;
                if status.success()
                    && let Ok(dynimg) = image::open(&tmp_path)
                {
                    let final_img = dynimg.resize_exact(
                        target_width,
                        target_h,
                        image::imageops::FilterType::Lanczos3,
                    );
                    final_img.save(png)?;
                    return Ok(true);
                }
            }
        }
        // If the above high-res -> downsample path failed, try a simple conversion
        let status = Command::new("rsvg-convert")
            .arg("-f")
            .arg("png")
            .arg("-o")
            .arg(png)
            .arg(svg)
            .status()?;
        if status.success() {
            return Ok(true);
        }
    }

    // Try ImageMagick: convert
    if which::which("convert").is_ok() {
        let status = Command::new("convert").arg(svg).arg(png).status()?;
        if status.success() {
            return Ok(true);
        }
    }

    // Try Windows-style 'magick' (some ImageMagick installs)
    if which::which("magick").is_ok() {
        let status = Command::new("magick")
            .arg("convert")
            .arg(svg)
            .arg(png)
            .status()?;
        if status.success() {
            return Ok(true);
        }
    }

    // If external tools are not available or conversion failed, create a
    // simple placeholder PNG so the rest of the application can continue.
    let (w, h) = std::env::var("STAMP_COA_PNG_WIDTH")
        .ok()
        .and_then(|width| width.parse::<u32>().ok())
        .map(|w| (w, (w * 3) / 4))
        .unwrap_or((320, 240));
    write_placeholder_png(png, w, h);
    Ok(true)
}
