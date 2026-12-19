use super::*;

mod bootstrap;
mod db_admin;
mod matcher;
mod pdf_convert;
mod review;
mod shared;

pub(super) use bootstrap::serve_bootstrap_requests;
pub(in crate::review_ui) use pdf_convert::inspect_album_format_status;
pub(super) use review::serve_review_requests;
#[cfg(test)]
use shared::REVIEW_UI_HTML_CSP;
pub use shared::is_allowed_image_file;
pub(in crate::review_ui) use shared::respond_secure;

#[cfg(test)]
use pdf_convert::{find_latest_album_stampalbum, find_latest_album_txt_for_conversion};

pub(in crate::review_ui) struct ReviewHandlersStateRequests {
    pub(in crate::review_ui) conn: Connection,
    pub(in crate::review_ui) db_path: String,
    pub(in crate::review_ui) album_name: String,
    pub(in crate::review_ui) html: String,
    pub(in crate::review_ui) right_map: HashMap<String, RightCandidate>,
    pub(in crate::review_ui) default_catalog_code: String,
    pub(in crate::review_ui) default_sort_mode: String,
    pub(in crate::review_ui) odd_row_color: String,
    pub(in crate::review_ui) even_row_color: String,
    pub(in crate::review_ui) first_column_color: String,
    pub(in crate::review_ui) second_column_color: String,
    pub(in crate::review_ui) series_default_checked: bool,
    pub(in crate::review_ui) description_default_checked: bool,
    pub(in crate::review_ui) watermark_default_checked: bool,
    pub(in crate::review_ui) design_default_checked: bool,
    pub(in crate::review_ui) engraving_default_checked: bool,
    pub(in crate::review_ui) perforation_default_checked: bool,
    pub(in crate::review_ui) context_default_checked: bool,
    pub(in crate::review_ui) colnect_links_default_checked: bool,
    pub(in crate::review_ui) colnect_image_url_default_checked: bool,
    pub(in crate::review_ui) colnect_metadata_default_checked: bool,
    pub(in crate::review_ui) replace_sg_number_default_checked: bool,
    pub(in crate::review_ui) right_unmatched_only_default_checked: bool,
    pub(in crate::review_ui) show_imageless_left_rows_default: bool,
    pub(in crate::review_ui) albumeasy_auto_generate_pdf_default: bool,
    pub(in crate::review_ui) albumeasy_cli_configured: bool,
    pub(in crate::review_ui) pdf_renderer: String,
    pub(in crate::review_ui) catalog_family_options: Vec<String>,
}

#[cfg(test)]
mod tests;
