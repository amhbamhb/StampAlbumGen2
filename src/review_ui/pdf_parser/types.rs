use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Debug, Default, Clone, Serialize, Deserialize)]
pub struct PdfStampRecord {
    pub catalog_number: String,
    pub stamp_type: String,
    pub description: String,
    pub color: String,
    pub denomination: String,
    pub year: String,
    pub series: String,
    pub designer: String,
    pub engraver: String,
    pub perforation: String,
    pub watermark: String,
    pub currency: String,
    pub stamps_issued: String,
    pub mint_price: String,
    pub unused_price: String,
    pub used_price: String,
    pub fdc_price: String,
    pub local_image_path: Option<String>,
    /// Absolute path to the extracted backup image in `stampworld/<pdf_stem>/`
    /// matched to this stamp row (copied into `Albums/<Country>/images/` on DB persist).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub matched_source_image: Option<PathBuf>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub image_width_px: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub image_height_px: Option<i64>,
}

#[derive(Debug, Default, Clone, Serialize, Deserialize)]
pub struct ImportSummary {
    pub total_found: usize,
    pub imported: usize,
    pub skipped: usize,
    #[serde(default)]
    pub images_extracted: usize,
    #[serde(default)]
    pub images_matched: usize,
    #[serde(default)]
    pub images_backfilled: usize,
    #[serde(default)]
    pub series_matched_exact: usize,
    #[serde(default)]
    pub series_matched_first_only: usize,
    #[serde(default)]
    pub series_unmatched: usize,
}
