use super::*;
use std::io::Write;
use tempfile::tempdir;

#[test]
fn test_try_rasterize_svg_to_png_roundtrip() {
    // Create a minimal SVG file and a target PNG path in a temp dir.
    let dir = tempdir().expect("tempdir");
    let svg_path = dir.path().join("test_coa.svg");
    let png_path = dir.path().join("test_coa.png");

    let svg_content = r#"<?xml version='1.0' encoding='UTF-8'?>
<svg xmlns='http://www.w3.org/2000/svg' width='200' height='160'>
<rect width='200' height='160' fill='#ffffff'/>
<circle cx='100' cy='80' r='60' fill='#008000' />
<text x='100' y='85' font-size='24' text-anchor='middle' fill='#ffffff'>CA</text>
</svg>"#;

    let mut f = std::fs::File::create(&svg_path).expect("create svg");
    f.write_all(svg_content.as_bytes()).expect("write svg");

    // Ensure the function returns Ok(true) and the PNG is created.
    let res = try_rasterize_svg_to_png(&svg_path, &png_path).expect("rasterize result");
    assert!(res, "rasterizer should return true");
    assert!(png_path.exists(), "png output should exist");

    // Basic sanity: image crate can open it and has non-zero dimensions
    let img = image::open(&png_path).expect("open png");
    let (w, h) = img.dimensions();
    assert!(w > 0 && h > 0, "output image has non-zero dimensions");
}

#[test]
fn nexperts_asset_extraction_handles_multibyte_utf8_near_window_boundaries() {
    // Place multi-byte UTF-8 characters across the 64-byte lookbehind and 8-byte lookahead boundaries.
    let prefix = "é".repeat(40); // 80 bytes, no double-quote before /coa/fr.png
    let suffix = "ü".repeat(20);
    let html = format!("{prefix}https://countries.nexperts.nl/coa/fr.png{suffix}");
    let coa = nexperts::extract_coa_from_nexperts_html(&html, "fr");
    assert_eq!(
        coa.as_deref(),
        Some("https://countries.nexperts.nl/coa/fr.png")
    );
}

#[test]
fn ensure_coat_of_arms_hits_cached_png_without_any_network_calls() {
    use async_trait::async_trait;
    use reqwest::{StatusCode, header::HeaderMap};
    use std::sync::atomic::{AtomicUsize, Ordering};

    struct PanicOnNetworkFetcher {
        calls: AtomicUsize,
    }

    #[async_trait]
    impl Fetcher for PanicOnNetworkFetcher {
        async fn fetch_text(&self, url: &str) -> Result<(StatusCode, String), reqwest::Error> {
            self.calls.fetch_add(1, Ordering::SeqCst);
            panic!("Unexpected network fetch_text on cached PNG coat of arms: {url}");
        }
        async fn fetch_bytes(
            &self,
            url: &str,
        ) -> Result<(StatusCode, HeaderMap, Vec<u8>), reqwest::Error> {
            self.calls.fetch_add(1, Ordering::SeqCst);
            panic!("Unexpected network fetch_bytes on cached PNG coat of arms: {url}");
        }
    }

    let dir = tempdir().expect("tempdir");
    let coa_dir = dir.path().join("coats_of_arms");
    std::fs::create_dir_all(&coa_dir).expect("mkdir coats_of_arms");
    let png_path = coa_dir.join("zz.png");
    let img = image::RgbaImage::from_pixel(32, 32, image::Rgba([20, 60, 140, 255]));
    img.save(&png_path).expect("save cached coa png");

    let fetcher = PanicOnNetworkFetcher {
        calls: AtomicUsize::new(0),
    };
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("tokio runtime");
    let resolved = temp_env::with_var(
        "STAMP_FLAGS_DIR",
        Some(dir.path().to_string_lossy().as_ref()),
        || {
            rt.block_on(ensure_coat_of_arms_with_fetcher("ZZ", &fetcher))
                .expect("cached png coa should resolve locally")
        },
    );

    assert_eq!(Path::new(&resolved), png_path.as_path());
    assert_eq!(fetcher.calls.load(Ordering::SeqCst), 0);
}
