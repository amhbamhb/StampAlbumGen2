//! Helper submodules for album generation: templates, DB stamp loading, and placeholder sizing.

mod placeholders;
mod stamp_loader;
mod templates;

pub(crate) use placeholders::ensure_placeholder_for_stamp_deferred;
pub use placeholders::{
    PlaceholderCallOptions, PlaceholderOptions, ensure_placeholder_for_stamp_and_update_db,
    estimate_and_ensure_placeholders,
};
pub use stamp_loader::fetch_and_filter_stamps;
pub(crate) use stamp_loader::{
    StoredColnectMeta, build_stamp_from_stub_and_meta, empty_stamp_stub,
    fetch_all_stamps_grouped_by_series, load_stamp_stub_and_meta_by_rowid,
};
pub use templates::{
    RowSpacingMode, StampDiag, build_date_page_text_centre_template,
    build_engraving_page_text_centre_template, build_page_text_template,
    build_series_page_text_centre_template, build_watermark_page_text_centre_template,
    emit_row_start, emit_stamp_diag,
};
