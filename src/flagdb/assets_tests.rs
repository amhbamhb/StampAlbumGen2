use super::*;
use async_trait::async_trait;
use reqwest::{StatusCode, header::HeaderMap};
use std::sync::Mutex;

struct FakeFetcher {
    replies: Vec<(StatusCode, Vec<u8>)>,
    urls: Mutex<Vec<String>>,
}

impl FakeFetcher {
    fn new(replies: Vec<(StatusCode, Vec<u8>)>) -> Self {
        Self {
            replies,
            urls: Mutex::new(Vec::new()),
        }
    }
    fn requests(&self) -> Vec<String> {
        self.urls.lock().expect("test lock").clone()
    }
}

#[async_trait]
impl Fetcher for FakeFetcher {
    async fn fetch_text(&self, _url: &str) -> Result<(StatusCode, String), reqwest::Error> {
        panic!("Flag downloads must not request country HTML");
    }
    async fn fetch_bytes(
        &self,
        url: &str,
    ) -> Result<(StatusCode, HeaderMap, Vec<u8>), reqwest::Error> {
        let mut urls = self.urls.lock().expect("test lock");
        let response = self
            .replies
            .get(urls.len())
            .cloned()
            .unwrap_or((StatusCode::NOT_FOUND, Vec::new()));
        urls.push(url.into());
        Ok((response.0, HeaderMap::new(), response.1))
    }
}

fn png(color: u8) -> Vec<u8> {
    let image = image::RgbaImage::from_pixel(4, 2, image::Rgba([color, 0, 0, 255]));
    let mut bytes = std::io::Cursor::new(Vec::new());
    image
        .write_to(&mut bytes, image::ImageFormat::Png)
        .expect("fixture PNG");
    bytes.into_inner()
}

const SVG: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="20" height="10"><rect width="20" height="10" fill="red"/></svg>"#;

#[tokio::test]
async fn failed_http_and_invalid_images_continue_to_flagcdn_without_caching_errors() {
    for bad in [
        (StatusCode::NOT_FOUND, b"<html>Not found</html>".to_vec()),
        (StatusCode::NOT_FOUND, png(120)),
        (StatusCode::OK, b"<html>Error</html>".to_vec()),
        (StatusCode::OK, Vec::new()),
        (StatusCode::OK, SVG.to_vec()),
    ] {
        let temp = tempfile::tempdir().expect("test directory");
        let good = png(120);
        let fetcher = FakeFetcher::new(vec![
            bad,
            (StatusCode::NOT_FOUND, Vec::new()),
            (StatusCode::OK, good.clone()),
        ]);
        let result = ensure_flag("KR", "w320", &fetcher, &[temp.path().into()], false)
            .await
            .expect("CDN fallback");
        assert_eq!(fs::read(result).expect("saved flag"), good);
        assert_eq!(
            fetcher.requests(),
            [
                "https://countries.nexperts.nl/flags/kr.png",
                "https://countries.nexperts.nl/flags/kr.svg",
                "https://flagcdn.com/w320/kr.png",
            ]
        );
        assert_eq!(fs::read_dir(temp.path()).expect("files").count(), 1);
    }
}

#[tokio::test]
async fn valid_svg_is_rendered_to_a_real_png_at_the_requested_size() {
    let temp = tempfile::tempdir().expect("test directory");
    let fetcher = FakeFetcher::new(vec![
        (StatusCode::NOT_FOUND, Vec::new()),
        (StatusCode::OK, SVG.to_vec()),
    ]);
    let result = ensure_flag("kr", "w320", &fetcher, &[temp.path().into()], false)
        .await
        .expect("SVG fallback");
    let image = image::open(&result).expect("real PNG");
    assert_eq!(image.width(), 320);
    assert_eq!(image.height(), 160);
    assert_eq!(fetcher.requests().len(), 2);
    let album = temp.path().join("album");
    let copied = copy_to_album(Path::new(&result), &album).expect("album copy");
    assert!(copied.ends_with("flag_placeholder.png"));
    image::open(copied).expect("copied real PNG");
}

#[tokio::test]
async fn valid_cache_skips_network_corrupt_cache_is_repaired_and_overwrite_refreshes() {
    let temp = tempfile::tempdir().expect("test directory");
    let dirs = [temp.path().into()];
    let path = temp.path().join("kr-w320.png");
    fs::write(&path, png(10)).expect("cached flag");
    let no_network = FakeFetcher::new(Vec::new());
    ensure_flag("kr", "w320", &no_network, &dirs, false)
        .await
        .expect("cached");
    assert!(no_network.requests().is_empty());
    let refreshed = png(20);
    let overwrite = FakeFetcher::new(vec![(StatusCode::OK, refreshed.clone())]);
    ensure_flag("kr", "w320", &overwrite, &dirs, true)
        .await
        .expect("refresh");
    assert_eq!(overwrite.requests().len(), 1);
    assert_eq!(fs::read(&path).expect("updated"), refreshed);
    fs::write(&path, "<html>old cached error</html>").expect("bad cache");
    let repair = FakeFetcher::new(vec![(StatusCode::OK, png(30))]);
    ensure_flag("kr", "w320", &repair, &dirs, false)
        .await
        .expect("repair");
    valid_file(&path).expect("repaired image");
    assert_eq!(repair.requests().len(), 1);
}

#[tokio::test]
async fn failed_refresh_preserves_good_cache_and_no_error_body_is_written() {
    let temp = tempfile::tempdir().expect("test directory");
    let path = temp.path().join("kr-w320.png");
    let original = png(50);
    fs::write(&path, &original).expect("cache");
    let fetcher = FakeFetcher::new(Vec::new());
    let error = ensure_flag("kr", "w320", &fetcher, &[temp.path().into()], true)
        .await
        .expect_err("sources missing");
    assert!(error.to_string().contains("HTTP 404"));
    assert_eq!(fs::read(&path).expect("original preserved"), original);
    fs::remove_file(&path).expect("remove fixture");
    assert!(
        ensure_flag("kr", "w320", &fetcher, &[temp.path().into()], false)
            .await
            .is_err()
    );
    assert_eq!(fs::read_dir(temp.path()).expect("files").count(), 0);
}

#[tokio::test]
async fn cached_svg_is_supported_and_invalid_inputs_do_not_access_network() {
    let temp = tempfile::tempdir().expect("test directory");
    fs::write(temp.path().join("kr.svg"), SVG).expect("SVG cache");
    let fetcher = FakeFetcher::new(Vec::new());
    let result = ensure_flag("kr", "w80", &fetcher, &[temp.path().into()], false)
        .await
        .expect("cached SVG");
    assert_eq!(image::open(result).expect("PNG").width(), 80);
    for (code, size) in [
        ("../us", "w320"),
        ("xyz", "w320"),
        ("us", "../320"),
        ("us", "w0"),
        ("us", "w99999"),
    ] {
        assert!(
            ensure_flag(code, size, &fetcher, &[temp.path().into()], false)
                .await
                .is_err()
        );
    }
    assert!(fetcher.requests().is_empty());
}

#[test]
fn album_local_fallback_checks_real_images_and_preserves_svg_extension() {
    let temp = tempfile::tempdir().expect("test directory");
    let album = temp.path().join("album");
    fs::create_dir(&album).expect("album");
    fs::write(album.join("flag_placeholder.png"), "<html>invalid</html>").expect("invalid");
    assert!(local_album_flag(&album).is_none());
    let source = temp.path().join("kr.svg");
    fs::write(&source, SVG).expect("SVG");
    let result = copy_to_album(&source, &album).expect("copy");
    assert!(result.ends_with("flag_placeholder.svg"));
    assert_eq!(
        local_album_flag(&album).expect("valid local SVG"),
        PathBuf::from(result)
    );
}
