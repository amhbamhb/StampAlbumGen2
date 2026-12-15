//! Unit tests for StampWorld data collection, including canonical HTML fixture
//! parity modeled on `Example-Stampworldwebpage.txt`.

use super::persistence::resolve_collector_db_path;
use super::row_extract::{
    CONTENT_SELECTOR, STAMP_TR_SELECTOR, baseline_description_and_issued, extract_block_context,
    extract_day_month, extract_pricing_and_issued, extract_row_year, flatten_row_cells,
    normalize_currency_token, select_row_image,
};
use super::slug_fallback::build_slug_fallback_urls;
use super::{CollectStampworldParams, collect_stampworld_data_with_fetcher};
use async_trait::async_trait;
use reqwest::StatusCode;
use reqwest::header::HeaderMap;
use scraper::Html;
use std::collections::HashMap;
use std::sync::Mutex;
use tempfile::tempdir;

/// Canonical StampWorld block HTML matching the authoritative structure in
/// `Example-Stampworldwebpage.txt` (`group_box_48742`, Switzerland 1975).
const CANONICAL_STAMPWORLD_HTML: &str = r#"
<html><body>
<div class="container-fluid content_table" id="group_box_48742">
  <div class="row">
    <div class="col-12 table_header">
      <a href="https://www.stampworld.com/stamps/Switzerland/Postage-stamps/g1040//">
        1975  The 100th Anniversary of the International Metric Convention
      </a>
      <p>
        13. February
        WM: None
        Design: Roland Hirter
        Engraving: Courvoisier  S.A.
        Perforation: 11¾
      </p>
    </div>
  </div>
  <div class="row">
    <div class="col-12 images_container">
      <span class="stamp_img stamp_img_js" data-stamp-type="ANZ" data-stamp-group-id="48742">
        <img class="img-fluid" src="https://www.stampworld.com/media/catalogue/Switzerland/Postage-stamps/ANZ-s.jpg" alt="[Metric Convention, type ANZ]">
      </span>
      <span class="stamp_img stamp_img_js" data-stamp-type="AOA" data-stamp-group-id="48742">
        <img class="img-fluid" src="https://www.stampworld.com/media/catalogue/Switzerland/Postage-stamps/AOA-s.jpg" alt="[Metric Convention, type AOA]">
      </span>
    </div>
  </div>
  <div class="row table-responsive">
    <table class="table table-striped table-sm table-hover data_table">
      <thead>
        <tr>
          <th scope="col">No.</th>
          <th scope="col">Type</th>
          <th scope="col">D</th>
          <th scope="col" class="hidden-xs"></th>
          <th scope="col" class="hidden-xs">Color</th>
          <th scope="col" class="hidden-xs"></th>
          <th scope="col" class="hidden-xs col-2">Description</th>
          <th scope="col" class="hidden-xs">
            <img src="/static/layout/released.gif" alt="Stamps Issued">
          </th>
          <th scope="col" class="hidden-xs"></th>
          <th scope="col"><img src="/static/layout/mint2.gif" alt="Mint Condition"></th>
          <th scope="col"><img src="/static/layout/mint1.gif" alt="Unused"></th>
          <th scope="col"><img src="/static/layout/stamp.gif" alt="Used"></th>
          <th scope="col"><img src="/static/layout/letter.gif" alt="Letter/FDC"></th>
          <th scope="col"></th>
          <th scope="col" class="hidden-xs omit_in_print"></th>
          <th scope="col" class="omit_in_print"></th>
          <th scope="col" class="omit_in_print"></th>
          <th scope="col" class="omit_in_print"></th>
        </tr>
      </thead>
      <tbody>
        <tr class="stamp_tr" data-stamp-group-id="48742" data-stamp-type="ANZ">
          <th scope="row"><a name="1040" id="a_s_1040">1040</a></th>
          <td><a href="/en/stamps/Switzerland/Postage stamps?type=ANZ">ANZ</a></td>
          <td>15(C)</td>
          <td class="hidden-xs">&nbsp;</td>
          <td class="hidden-xs">multicoloured</td>
          <td class="hidden-xs">&nbsp;</td>
          <td class="hidden-xs">Metric Convention</td>
          <td class="hidden-xs">(10036000)</td>
          <td class="hidden-xs">&nbsp;</td>
          <td>0.29</td>
          <td>-</td>
          <td>0.29</td>
          <td>-</td>
          <td>USD</td>
          <td class="hidden-xs omit_in_print">
            <img src="/static/layout/share-icon.png" alt="Share stamp">
          </td>
          <td class="omit_in_print">
            <img src="/static/layout/info-icon.png" alt="Info">
          </td>
          <td class="omit_in_print"><button>Buy</button></td>
          <td class="omit_in_print"><button>Sell</button></td>
        </tr>
        <tr class="stamp_tr" data-stamp-group-id="48742" data-stamp-type="AOA">
          <th scope="row"><a name="1041" id="a_s_1041">1041</a></th>
          <td><a href="/en/stamps/Switzerland/Postage stamps?type=AOA">AOA</a></td>
          <td>35(C)</td>
          <td class="hidden-xs">&nbsp;</td>
          <td class="hidden-xs">blue</td>
          <td class="hidden-xs">&nbsp;</td>
          <td class="hidden-xs">Women's Year</td>
          <td class="hidden-xs">(8000000)</td>
          <td class="hidden-xs">&nbsp;</td>
          <td>0.45</td>
          <td>0.30</td>
          <td>0.25</td>
          <td>1.20</td>
          <td>USD</td>
          <td class="hidden-xs omit_in_print"></td>
          <td class="omit_in_print"></td>
          <td class="omit_in_print"><button>Buy</button></td>
          <td class="omit_in_print"><button>Sell</button></td>
        </tr>
      </tbody>
    </table>
  </div>
</div>
</body></html>
"#;

struct MapFetcher {
    responses: HashMap<String, (StatusCode, String)>,
    default_body: String,
    seen_urls: Mutex<Vec<String>>,
}

impl MapFetcher {
    fn single_page(html: &str) -> Self {
        Self {
            responses: HashMap::new(),
            default_body: html.to_string(),
            seen_urls: Mutex::new(Vec::new()),
        }
    }
}

#[async_trait]
impl crate::stampworld::fetch::Fetcher for MapFetcher {
    async fn fetch_text(&self, url: &str) -> Result<(StatusCode, String), reqwest::Error> {
        if let Ok(mut guard) = self.seen_urls.lock() {
            guard.push(url.to_string());
        }
        if let Some((status, body)) = self.responses.get(url) {
            return Ok((*status, body.clone()));
        }
        Ok((StatusCode::OK, self.default_body.clone()))
    }

    async fn fetch_bytes(
        &self,
        _url: &str,
    ) -> Result<(StatusCode, HeaderMap, Vec<u8>), reqwest::Error> {
        Ok((StatusCode::NOT_FOUND, HeaderMap::new(), Vec::new()))
    }
}

#[test]
fn canonical_html_block_and_row_extraction_matches_stampworld_structure() {
    let doc = Html::parse_document(CANONICAL_STAMPWORLD_HTML);
    let content_div = doc
        .select(&CONTENT_SELECTOR)
        .next()
        .expect("canonical content_table div");

    let block = extract_block_context(&content_div);
    assert_eq!(block.block_year_int, 1975);
    assert!(
        block
            .series_desc
            .contains("International Metric Convention")
    );
    assert_eq!(block.global_images.len(), 2);
    assert!(block.global_images[0].0.ends_with("/ANZ-s.jpg"));
    assert!(block.global_images[1].0.ends_with("/AOA-s.jpg"));
    assert_eq!(block.col_map.get("stamps_issued"), Some(&7));
    assert_eq!(block.col_map.get("mint_condition"), Some(&9));
    assert_eq!(block.col_map.get("unused"), Some(&10));
    assert_eq!(block.col_map.get("used"), Some(&11));
    assert_eq!(block.col_map.get("letter_fdc"), Some(&12));

    let (month, day, month_num) = extract_day_month(
        block.deduped_details.iter().map(String::as_str),
        &|m| match m {
            "February" => "2".to_string(),
            _ => "0".to_string(),
        },
    );
    assert_eq!(day, "13");
    assert_eq!(month, "February");
    assert_eq!(month_num, "2");

    let rows: Vec<_> = content_div.select(&STAMP_TR_SELECTOR).collect();
    assert_eq!(rows.len(), 2);

    let mut image_idx = 0usize;
    let (tds0, cells0) = flatten_row_cells(&rows[0]);
    assert_eq!(cells0[0], "1040");
    assert_eq!(cells0[1], "ANZ");
    assert_eq!(cells0[2], "15(C)");
    assert_eq!(cells0[4], "multicoloured");
    let (desc0, base_issued0) = baseline_description_and_issued(&cells0);
    assert_eq!(desc0, "Metric Convention");
    assert_eq!(base_issued0, "(10036000)");
    assert_eq!(extract_row_year(&tds0, &desc0, block.block_year_int), 1975);

    // Row-local share/info layout icons must be skipped in favor of global ANZ-s.jpg
    let (img0, _) = select_row_image(&rows[0], &block.global_images, &mut image_idx);
    assert!(img0.ends_with("/ANZ-s.jpg"));
    assert_eq!(image_idx, 1);

    let pricing0 = extract_pricing_and_issued(
        &rows[0],
        &tds0,
        &block,
        &block.series_desc,
        "1040",
        base_issued0,
    );
    assert_eq!(pricing0.stamps_issued, "(10036000)");
    assert_eq!(pricing0.mint_condition, "0.29");
    assert_eq!(pricing0.used, "0.29");
    assert_eq!(pricing0.currency_norm, "USD");
}

#[tokio::test]
async fn canonical_html_end_to_end_populates_sqlite_rows_with_sw_catalog_code() {
    let td = tempdir().expect("tempdir");
    let images_dir = td.path().join("images");
    std::fs::create_dir_all(&images_dir).expect("mkdir images");
    let images_dir_str = images_dir.to_string_lossy().to_string();

    let fetcher = MapFetcher::single_page(CANONICAL_STAMPWORLD_HTML);
    let mut sequencer = 0i32;
    let month_number = |m: &str| match m {
        "February" => "2".to_string(),
        _ => "0".to_string(),
    };
    let downloader = |_url: &str, _desired: &str, _overwrite: bool| {
        crate::types::ImageStatus::new("", false, 0, 0, "")
    };

    let lines = collect_stampworld_data_with_fetcher(
        &fetcher,
        CollectStampworldParams {
            sequencer: &mut sequencer,
            separator: "@",
            site_name: "Switzerland",
            images_directory: &images_dir_str,
            month_number_fn: &month_number,
            downloader: &downloader,
            base_url: "https://example.test/page=",
            start_year: 1975,
            end_year: 1975,
            overwrite_images: false,
            page_callback: None,
            max_pages: 1,
            stop_after_no_hits: 1,
        },
    )
    .await;

    assert_eq!(
        lines.len(),
        2,
        "expected 2 collected stamp lines: {:?}",
        lines
    );

    let db_path = resolve_collector_db_path(&images_dir_str, "Switzerland");
    let conn = crate::db_utils::init_db(&db_path).expect("open db");

    type StampRow = (
        String,
        String,
        String,
        String,
        String,
        String,
        String,
        String,
        String,
        String,
    );
    let row: StampRow = conn
        .query_row(
            "SELECT sg_number, type, denomination, color, stamps_issued, mint_condition, currency, design, engraving, catalog_code
             FROM stamps WHERE sg_number = '1040'",
            [],
            |r| {
                Ok((
                    r.get(0)?,
                    r.get(1)?,
                    r.get(2)?,
                    r.get(3)?,
                    r.get(4)?,
                    r.get(5)?,
                    r.get(6)?,
                    r.get(7)?,
                    r.get(8)?,
                    r.get(9)?,
                ))
            },
        )
        .expect("query sg_number 1040");

    assert_eq!(row.0, "1040");
    assert_eq!(row.1, "ANZ");
    assert_eq!(row.2, "15(C)");
    assert_eq!(row.3, "multicoloured");
    assert_eq!(row.4, "10036000");
    assert_eq!(row.5, "0.29");
    assert_eq!(row.6, "USD");
    assert_eq!(row.7, "Roland Hirter");
    assert_eq!(row.8, "Courvoisier  S.A");
    assert_eq!(row.9, "sw");
}

#[test]
fn slug_fallback_urls_generate_deterministic_unique_variants() {
    let multi = build_slug_fallback_urls("Germany-West-Berlin", 1950, 1960);
    assert_eq!(multi.len(), 2);
    assert!(multi[0].contains("/Germany%21West-Berlin/Postage%20stamps/1950-1960?page="));
    assert!(multi[1].contains("/Germany-West%21Berlin/Postage%20stamps/1950-1960?page="));

    let single = build_slug_fallback_urls("Great-Britain", 1970, 1975);
    assert_eq!(single.len(), 1);
    assert!(single[0].contains("/Great%21Britain/Postage%20stamps/1970-1975?page="));

    assert!(build_slug_fallback_urls("Germany!Berlin", 1950, 1960).is_empty());
    assert!(build_slug_fallback_urls("Switzerland", 1970, 1975).is_empty());
}

#[test]
fn normalize_currency_token_maps_site_tokens_cleanly() {
    assert_eq!(normalize_currency_token("SELL"), "USD");
    assert_eq!(normalize_currency_token("us$"), "USD");
    assert_eq!(normalize_currency_token("$"), "USD");
    assert_eq!(normalize_currency_token("€"), "EUR");
    assert_eq!(normalize_currency_token("£"), "GBP");
    assert_eq!(normalize_currency_token("chf"), "CHF");
    assert_eq!(normalize_currency_token("   "), "");
}

#[test]
fn resolve_collector_db_path_uses_parent_album_basename() {
    let path = resolve_collector_db_path("/tmp/Albums/Switzerland/images", "Switzerland");
    assert!(
        path.ends_with("Switzerland/Switzerland.db")
            || path.ends_with("Switzerland\\Switzerland.db"),
        "unexpected db path: {}",
        path
    );
}

#[test]
fn image_download_overwrites_existing_target_and_avoids_double_sg_prefix() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let images_dir = tmp.path().to_str().expect("utf8 path");

    // Pre-existing canonical target that should be replaced when overwrite_images = true
    let canonical = tmp.path().join("123-photo.jpg");
    std::fs::write(&canonical, b"old-bytes").expect("write old target");

    let resolved = super::image_download::download_and_canonicalize_image(
        "https://www.stampworld.com/img/photo.jpg",
        "123",
        images_dir,
        true,
        &|_url, _sg, _overwrite| {
            let fresh = tmp.path().join("photo.jpg");
            std::fs::write(&fresh, b"new-bytes").expect("write fresh download");
            crate::types::ImageStatus::new(
                "https://www.stampworld.com/img/photo.jpg",
                true,
                0,
                0,
                "photo.jpg",
            )
        },
    );
    assert_eq!(resolved.local_image_path, "images/123-photo.jpg");
    assert_eq!(
        std::fs::read(&canonical).expect("read canonical"),
        b"new-bytes",
        "overwrite_images=true must replace existing canonical target"
    );

    // Already SG-prefixed filename returned by downloader must NOT be double-prefixed
    let already_prefixed = super::image_download::download_and_canonicalize_image(
        "https://www.stampworld.com/img/photo.jpg",
        "123",
        images_dir,
        false,
        &|_url, _sg, _overwrite| {
            crate::types::ImageStatus::new(
                "https://www.stampworld.com/img/photo.jpg",
                true,
                0,
                0,
                "123-photo.jpg",
            )
        },
    );
    assert_eq!(already_prefixed.local_image_path, "images/123-photo.jpg");
    assert!(canonical.exists());
}
