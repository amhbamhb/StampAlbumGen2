// Re-export album generator helpers so callers can continue using
// `crate::album_globals::helpers::{...}`.
pub use crate::album_globals::generator::helpers::{
    build_date_page_text_centre_template, build_engraving_page_text_centre_template,
    build_page_text_template, build_series_page_text_centre_template,
    build_watermark_page_text_centre_template, emit_row_start,
};
