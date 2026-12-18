use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use tiny_http::Server;

#[derive(Debug, Clone, serde::Deserialize, serde::Serialize)]
pub(super) struct DbField {
    pub(super) key: String,
    pub(super) value: String,
}

#[derive(Debug, Clone, serde::Deserialize, serde::Serialize)]
pub(super) struct LeftStamp {
    pub(super) rowid: i64,
    pub(super) sg_number: String,
    pub(super) catalog_code: String,
    pub(super) year: i32,
    pub(super) month_num: i32,
    pub(super) day: String,
    pub(super) series: String,
    pub(super) image_path: String,
    pub(super) image_abs: String,
    pub(super) stampworld_image_url: String,
    pub(super) description: String,
    pub(super) watermark: String,
    pub(super) design: String,
    pub(super) engraving: String,
    pub(super) perforation: String,
    pub(super) context: String,
    pub(super) colnect_page_url: String,
    pub(super) colnect_image_url: String,
    pub(super) colnect_id: String,
    pub(super) colnect_name: String,
    pub(super) colnect_catalog_codes: String,
    pub(super) colnect_country: String,
    pub(super) colnect_width: String,
    pub(super) colnect_height: String,
    pub(super) colnect_format: String,
    pub(super) colnect_emission: String,
    pub(super) colnect_printing: String,
    pub(super) colnect_paper: String,
    pub(super) colnect_gum: String,
    pub(super) colnect_ord_mi: String,
    pub(super) colnect_ord_sn: String,
    pub(super) colnect_ord_yt: String,
    pub(super) colnect_face_value: String,
    pub(super) colnect_currency: String,
    pub(super) colnect_ord_sg: String,
    pub(super) colnect_expiry_date: String,
    pub(super) colnect_print_run: String,
    pub(super) colnect_colors: String,
    pub(super) colnect_parent_item: String,
    pub(super) colnect_variant: String,
    pub(super) colnect_overprint_variant: String,
    pub(super) colnect_score: String,
    pub(super) colnect_accuracy: String,
    pub(super) colnect_list: String,
    pub(super) colnect_quantity: String,
    pub(super) colnect_condition: String,
    pub(super) colnect_public_note: String,
    pub(super) colnect_private_note: String,
    #[serde(default)]
    pub(super) country: String,
    #[serde(default)]
    pub(super) issued_on: String,
    #[serde(default)]
    pub(super) themes: String,
    #[serde(default)]
    pub(super) stamp_type: String,
    #[serde(default)]
    pub(super) denomination: String,
    #[serde(default)]
    pub(super) stamp_color: String,
    #[serde(default)]
    pub(super) stamps_issued: String,
    #[serde(default)]
    pub(super) currency: String,
    #[serde(default)]
    pub(super) native_style_json: String,
    #[serde(default)]
    pub(super) sort_sg_text: String,
    #[serde(default)]
    pub(super) sort_issue_day: u32,
    pub(super) all_db_fields: Vec<DbField>,
}

#[derive(Debug, Clone, serde::Deserialize)]
pub(super) struct SaveStampStyleRequest {
    pub(super) rowid: i64,
    #[serde(default)]
    pub(super) style: crate::native_pdf::stamp_style::StampNativeStyle,
    #[serde(default)]
    pub(super) apply_to_series: bool,
}

#[derive(Debug, Clone, serde::Serialize)]
pub(super) struct SaveStampStyleResponse {
    pub(super) ok: bool,
    pub(super) message: String,
    pub(super) updated_count: usize,
    pub(super) native_style_json: String,
    pub(super) affected_rowids: Vec<i64>,
    #[serde(default)]
    pub(super) updated_styles: Vec<(i64, String)>,
    #[serde(default)]
    pub(super) upgrade_required: bool,
}

#[derive(Debug, Clone, serde::Deserialize, serde::Serialize)]
pub(super) struct RightCandidate {
    pub(super) colnect_id: String,
    pub(super) sg_number: String,
    pub(super) year: i32,
    pub(super) series: String,
    pub(super) page_url: String,
    pub(super) image_url: String,
    pub(super) image_path: String,
    #[serde(default)]
    pub(super) own_image_path: String,
    pub(super) image_abs: String,
    pub(super) description: String,
    pub(super) watermark: String,
    pub(super) design: String,
    pub(super) engraving: String,
    pub(super) perforation: String,
    pub(super) context: String,
    pub(super) name: String,
    pub(super) catalog_codes_text: String,
    pub(super) country: String,
    pub(super) width: String,
    pub(super) height: String,
    pub(super) format: String,
    pub(super) emission: String,
    pub(super) printing: String,
    pub(super) paper: String,
    pub(super) gum: String,
    pub(super) ord_mi: String,
    pub(super) ord_sn: String,
    pub(super) ord_yt: String,
    pub(super) ord_sg: String,
    pub(super) expiry_date: String,
    pub(super) print_run: String,
    pub(super) face_value: String,
    pub(super) currency: String,
    pub(super) colors: String,
    pub(super) parent_item: String,
    pub(super) variant: String,
    pub(super) overprint_variant: String,
    pub(super) score: String,
    pub(super) accuracy: String,
    pub(super) list: String,
    pub(super) quantity: String,
    pub(super) condition: String,
    pub(super) public_note: String,
    pub(super) private_note: String,
    #[serde(default)]
    pub(super) issued_on: String,
    #[serde(default)]
    pub(super) themes: String,
    #[serde(default)]
    pub(super) sort_sg_text: String,
    #[serde(default)]
    pub(super) sort_issue_day: u32,
    pub(super) catalog_code_pairs: Vec<CatalogCodePair>,
}

#[derive(Debug, Clone, serde::Deserialize, serde::Serialize)]
pub(super) struct CatalogCodePair {
    pub(super) catalog_type: String,
    pub(super) code: String,
}

#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize, PartialEq, Eq)]
pub(super) struct AlbumFormatStatus {
    pub(super) using_stampalbum: bool,
    pub(super) can_convert_to_stampalbum: bool,
    pub(super) can_export_txt: bool,
    pub(super) is_new_stampalbum_only: bool,
    pub(super) stampalbum_file: Option<String>,
    pub(super) legacy_txt_file: Option<String>,
    pub(super) native_todo_count: usize,
    pub(super) status_label: String,
    pub(super) status_detail: String,
}

#[derive(Debug, serde::Serialize, serde::Deserialize)]
pub(super) struct MatcherPayload {
    pub(super) left: Vec<LeftStamp>,
    pub(super) right: Vec<RightCandidate>,
    pub(super) album_name: String,
    pub(super) colnect_dir: String,
    pub(super) colnect_file_count: usize,
    pub(super) show_imageless_left_rows: bool,
    pub(super) default_catalog_code: String,
    pub(super) default_sort_mode: String,
    pub(super) odd_row_color: String,
    pub(super) even_row_color: String,
    pub(super) first_column_color: String,
    pub(super) second_column_color: String,
    pub(super) series_default_checked: bool,
    pub(super) description_default_checked: bool,
    pub(super) watermark_default_checked: bool,
    pub(super) design_default_checked: bool,
    pub(super) engraving_default_checked: bool,
    pub(super) perforation_default_checked: bool,
    pub(super) context_default_checked: bool,
    pub(super) colnect_links_default_checked: bool,
    pub(super) colnect_image_url_default_checked: bool,
    pub(super) colnect_metadata_default_checked: bool,
    pub(super) replace_sg_number_default_checked: bool,
    pub(super) right_unmatched_only_default_checked: bool,
    pub(super) albumeasy_auto_generate_pdf_default: bool,
    pub(super) albumeasy_cli_configured: bool,
    pub(super) pdf_renderer: String,
    pub(super) catalog_family_options: Vec<String>,
    #[serde(default)]
    pub(super) catalog_family_registry: Vec<crate::catalog::CatalogFamilyOption>,
    #[serde(default)]
    pub(super) inferred_initial_catalog_code: String,
    #[serde(default)]
    pub(super) album_format_status: AlbumFormatStatus,
}

#[derive(Debug, Clone, serde::Serialize)]
pub(super) struct BootstrapCountryInfo {
    pub(super) country: String,
    pub(super) db_path: String,
    pub(super) colnect_file_count: usize,
    pub(super) colnect_candidate_count: usize,
    pub(super) colnect_dir: String,
    pub(super) stampworld_file_count: usize,
    pub(super) stampworld_dir: String,
}

#[derive(Debug, serde::Serialize)]
pub(super) struct BootstrapStateResponse {
    pub(super) countries: Vec<BootstrapCountryInfo>,
    pub(super) albums_root: Option<String>,
}

#[derive(Debug, serde::Deserialize)]
pub(super) struct BootstrapStartRequest {
    pub(super) country: String,
}

#[derive(Debug, serde::Deserialize, serde::Serialize)]
pub(super) struct BootstrapStartResponse {
    pub(super) ok: bool,
    pub(super) message: String,
    pub(super) country: Option<String>,
    pub(super) db_path: Option<String>,
}

#[derive(Debug, serde::Deserialize)]
pub(super) struct BootstrapCreateCountryRequest {
    pub(super) name: String,
}

#[derive(Debug, serde::Serialize)]
pub(super) struct BootstrapCreateCountryResponse {
    pub(super) ok: bool,
    pub(super) message: String,
    pub(super) country: Option<String>,
    pub(super) db_path: Option<String>,
}

#[derive(Debug, serde::Deserialize)]
pub(super) struct BootstrapGeneratePdfRequest {
    pub(super) country: String,
    #[serde(default)]
    pub(super) start_year: Option<i32>,
    #[serde(default)]
    pub(super) end_year: Option<i32>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct ReviewGeneratePdfRequest {
    #[serde(default)]
    pub(super) start_year: Option<i32>,
    #[serde(default)]
    pub(super) end_year: Option<i32>,
    #[serde(default)]
    pub(super) open_pdf: bool,
    #[serde(default)]
    pub(super) sort_mode: Option<String>,
    #[serde(default)]
    pub(super) filters: crate::album_globals::selection::ColnectPdfFilters,
    #[serde(default)]
    pub(super) render_existing_stampalbum: bool,
}

impl ReviewGeneratePdfRequest {
    pub(super) fn validate(&self) -> Result<(), String> {
        self.filters.validate()?;
        if self
            .start_year
            .is_some_and(|year| !(1840..=2100).contains(&year))
            || self
                .end_year
                .is_some_and(|year| !(1840..=2100).contains(&year))
        {
            return Err("PDF years must be between 1840 and 2100, or blank.".into());
        }
        if matches!((self.start_year, self.end_year), (Some(start), Some(end)) if start > end) {
            return Err("PDF start year must not be after the end year.".into());
        }
        Ok(())
    }
}

#[derive(Debug, Serialize)]
pub(super) struct BootstrapGeneratePdfResponse {
    pub(super) ok: bool,
    pub(super) message: String,
    pub(super) generated_output_path: Option<String>,
    pub(super) generated_pdf_path: Option<String>,
    pub(super) action_log: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) album_format_status: Option<AlbumFormatStatus>,
}

#[derive(Debug, Deserialize)]
pub(super) struct BootstrapStampWorldRunRequest {
    pub(super) country: String,
    pub(super) start_year: i32,
    pub(super) end_year: i32,
    #[serde(default)]
    pub(super) preset: Option<String>,
    #[serde(default)]
    pub(super) extra_flags: Option<String>,
}

#[derive(Debug, Serialize)]
pub(super) struct BootstrapStampWorldRunResponse {
    pub(super) ok: bool,
    pub(super) message: String,
    pub(super) started: bool,
}

#[derive(Debug, Serialize)]
pub(super) struct BootstrapStampWorldStatusResponse {
    pub(super) ok: bool,
    pub(super) running: bool,
    pub(super) finished: bool,
    pub(super) success: Option<bool>,
    pub(super) message: String,
    pub(super) country: Option<String>,
    pub(super) db_path: Option<String>,
}

#[derive(Debug, Serialize)]
pub(super) struct BootstrapAlbumEasyStatusResponse {
    pub(super) ok: bool,
    pub(super) configured: bool,
    pub(super) cli_path: Option<String>,
    pub(super) path_exists: bool,
    pub(super) message: String,
    pub(super) download_url: String,
    pub(super) pdf_renderer: String,
}

#[derive(Debug, Serialize)]
pub(super) struct ReviewConvertStampalbumResponse {
    pub(super) ok: bool,
    pub(super) message: String,
    pub(super) source_path: Option<String>,
    pub(super) output_path: Option<String>,
    pub(super) total_lines: usize,
    pub(super) supported_commands: usize,
    pub(super) unsupported_commands: Vec<String>,
    pub(super) validated_pages: Option<usize>,
    pub(super) changes: Vec<crate::native_pdf::albumeasy::ConversionChange>,
    pub(super) issues: Vec<crate::native_pdf::albumeasy::ConversionIssue>,
    pub(super) action_log: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) album_format_status: Option<AlbumFormatStatus>,
}

#[derive(Debug, Deserialize)]
pub(super) struct ReviewExportTxtRequest {
    #[serde(default)]
    pub(super) acknowledged: bool,
}

#[derive(Debug, Serialize)]
pub(super) struct ReviewExportTxtResponse {
    pub(super) ok: bool,
    pub(super) message: String,
    pub(super) source_path: Option<String>,
    pub(super) output_path: Option<String>,
    pub(super) backup_path: Option<String>,
    pub(super) total_lines: usize,
    pub(super) preserved_commands: usize,
    pub(super) mapped_commands: usize,
    pub(super) omitted_native_commands: usize,
    pub(super) omitted_command_names: Vec<String>,
    pub(super) changes: Vec<crate::native_pdf::albumeasy::ConversionChange>,
    pub(super) action_log: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) album_format_status: Option<AlbumFormatStatus>,
}

#[derive(Debug, Serialize)]
pub(super) struct ReviewConvertSourceResponse {
    pub(super) ok: bool,
    pub(super) message: String,
    pub(super) path: Option<String>,
    pub(super) file_name: Option<String>,
    pub(super) content: String,
    pub(super) line_count: usize,
}

#[derive(Debug, Deserialize)]
pub(super) struct ReviewSaveConvertSourceRequest {
    pub(super) content: String,
}

#[derive(Debug, Serialize)]
pub(super) struct ReviewSaveConvertSourceResponse {
    pub(super) ok: bool,
    pub(super) message: String,
    pub(super) path: Option<String>,
    pub(super) backup_path: Option<String>,
    pub(super) line_count: usize,
}

#[derive(Debug, Serialize)]
pub(super) struct StampWorldLogTailResponse {
    pub(super) ok: bool,
    pub(super) lines: Vec<String>,
}

#[derive(Debug, Deserialize)]
pub(super) struct BootstrapAlbumEasySetPathRequest {
    pub(super) cli_path: String,
}

#[derive(Debug, Deserialize)]
pub(super) struct BootstrapAlbumEasyPickPathRequest {
    pub(super) current_path: Option<String>,
}

#[derive(Debug, Deserialize)]
pub(super) struct BootstrapSetAlbumsRootRequest {
    pub(super) path: String,
}

#[derive(Debug, Serialize)]
pub(super) struct BootstrapSetAlbumsRootResponse {
    pub(super) ok: bool,
    pub(super) message: String,
    pub(super) albums_root: Option<String>,
    pub(super) countries_count: usize,
}

#[derive(Debug, Serialize)]
pub(super) struct BootstrapPickAlbumsRootResponse {
    pub(super) ok: bool,
    pub(super) picked: bool,
    pub(super) message: String,
    pub(super) albums_root: Option<String>,
    pub(super) countries_count: usize,
}

#[derive(Debug, Deserialize)]
pub(super) struct BootstrapPickColnectFileRequest {
    pub(super) country: String,
}

#[derive(Debug, Serialize)]
pub(super) struct BootstrapPickColnectFileResponse {
    pub(super) ok: bool,
    pub(super) picked: bool,
    pub(super) message: String,
    pub(super) file_name: Option<String>,
    pub(super) dest_path: Option<String>,
    pub(super) colnect_dir: Option<String>,
}

#[derive(Debug, Serialize)]
pub(super) struct BootstrapAlbumEasySetPathResponse {
    pub(super) ok: bool,
    pub(super) message: String,
}

#[derive(Debug, Serialize)]
pub(super) struct BootstrapAlbumEasyPickPathResponse {
    pub(super) ok: bool,
    pub(super) picked: bool,
    pub(super) message: String,
    pub(super) cli_path: Option<String>,
}

#[derive(Debug, Deserialize)]
pub(super) struct SelectedMatch {
    pub(super) left_rowid: i64,
    pub(super) colnect_id: String,
    pub(super) selected_catalog_code: Option<String>,
    pub(super) selected_catalog_type: Option<String>,
    pub(super) width: Option<String>,
    pub(super) height: Option<String>,
}

#[derive(Debug, Deserialize, Default, Clone)]
pub(super) struct FieldSelection {
    pub(super) update_series: bool,
    pub(super) update_description: bool,
    pub(super) update_watermark: bool,
    pub(super) update_design: bool,
    pub(super) update_engraving: bool,
    pub(super) update_perforation: bool,
    pub(super) update_context: bool,
    pub(super) update_colnect_links: bool,
    pub(super) update_colnect_image_url: bool,
    pub(super) update_colnect_metadata: bool,
    pub(super) replace_sg_number: bool,
}

#[derive(Debug, Deserialize)]
pub(super) struct ApplyMatchesEnvelope {
    pub(super) matches: Vec<SelectedMatch>,
    pub(super) fields: FieldSelection,
}

#[derive(Debug, Serialize)]
pub(super) struct ApplyMatchesResponse {
    pub(super) updated_rows: usize,
    pub(super) skipped_rows: usize,
    pub(super) skipped_details: Vec<String>,
    pub(super) processed_colnect_ids: Vec<String>,
    pub(super) errors: Vec<String>,
}

#[derive(Debug, Deserialize)]
pub(super) struct AddColnectStampRequest {
    pub(super) colnect_id: String,
    pub(super) source_left_rowid: Option<i64>,
    pub(super) target_sg_number: Option<String>,
    pub(super) target_year: Option<i32>,
    pub(super) target_series: Option<String>,
    pub(super) associate_image: bool,
    pub(super) image_mode: Option<String>,
    pub(super) upload_data_url: Option<String>,
    pub(super) upload_filename: Option<String>,
}

#[derive(Debug, Serialize)]
pub(super) struct AddColnectStampResponse {
    pub(super) ok: bool,
    pub(super) message: String,
    pub(super) added_left: Option<LeftStamp>,
    pub(super) processed_colnect_id: Option<String>,
}

#[derive(Debug, Deserialize, Default)]
#[serde(default)]
pub(super) struct UploadLeftImageRequest {
    pub(super) rowid: i64,
    pub(super) upload_data_url: Option<String>,
    pub(super) upload_filename: Option<String>,
    pub(super) image_url: Option<String>,
    pub(super) source_image_path: Option<String>,
}

#[derive(Debug, Serialize)]
pub(super) struct UploadLeftImageResponse {
    pub(super) ok: bool,
    pub(super) message: String,
    pub(super) updated_left: Option<LeftStamp>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) pending: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) job_id: Option<String>,
}

#[derive(Debug, Deserialize, Default)]
#[serde(default)]
pub(super) struct UploadRightImageRequest {
    pub(super) colnect_id: String,
    pub(super) upload_data_url: Option<String>,
    pub(super) upload_filename: Option<String>,
    pub(super) image_url: Option<String>,
    pub(super) source_image_path: Option<String>,
}

#[derive(Debug, Serialize)]
pub(super) struct UploadRightImageResponse {
    pub(super) ok: bool,
    pub(super) message: String,
    pub(super) colnect_id: String,
    pub(super) image_path: String,
    pub(super) image_abs: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) pending: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) job_id: Option<String>,
}

#[derive(Debug, Serialize)]
pub(super) struct ImageUploadStatusResponse {
    pub(super) ok: bool,
    pub(super) pending: bool,
    pub(super) side: String,
    pub(super) message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) updated_left: Option<LeftStamp>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) colnect_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) image_path: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) image_abs: Option<String>,
}

#[derive(Debug, Deserialize, Default)]
#[serde(default)]
pub(super) struct SaveLeftStampRequest {
    pub(super) rowid: i64,
    pub(super) sg_number: String,
    pub(super) catalog_code: String,
    pub(super) year: i32,
    pub(super) series: String,
    pub(super) description: String,
    pub(super) watermark: String,
    pub(super) design: String,
    pub(super) engraving: String,
    pub(super) perforation: String,
    pub(super) context: String,
    pub(super) width: String,
    pub(super) height: String,
    pub(super) colnect_page_url: String,
    pub(super) colnect_image_url: String,
    pub(super) colnect_id: String,
    pub(super) colnect_name: String,
    pub(super) colnect_catalog_codes: String,
    pub(super) colnect_country: String,
    pub(super) colnect_width: String,
    pub(super) colnect_height: String,
    pub(super) colnect_format: String,
    pub(super) colnect_emission: String,
    pub(super) colnect_printing: String,
    pub(super) colnect_paper: String,
    pub(super) colnect_gum: String,
    pub(super) colnect_ord_mi: String,
    pub(super) colnect_ord_sn: String,
    pub(super) colnect_ord_yt: String,
    pub(super) colnect_face_value: String,
    pub(super) colnect_currency: String,
    pub(super) colnect_ord_sg: String,
    pub(super) colnect_expiry_date: String,
    pub(super) colnect_print_run: String,
    pub(super) colnect_colors: String,
    pub(super) colnect_parent_item: String,
    pub(super) colnect_variant: String,
    pub(super) colnect_overprint_variant: String,
    pub(super) colnect_score: String,
    pub(super) colnect_accuracy: String,
    pub(super) colnect_list: String,
    pub(super) colnect_quantity: String,
    pub(super) colnect_condition: String,
    pub(super) colnect_public_note: String,
    pub(super) colnect_private_note: String,
    pub(super) image_mode: Option<String>,
    pub(super) upload_data_url: Option<String>,
    pub(super) upload_filename: Option<String>,
    pub(super) field_visibility: Option<std::collections::BTreeMap<String, bool>>,
}

#[derive(Debug, Serialize)]
pub(super) struct SaveLeftStampResponse {
    pub(super) ok: bool,
    pub(super) message: String,
    pub(super) updated_left: Option<LeftStamp>,
}

#[derive(Debug, Deserialize, Default)]
#[serde(default)]
pub(super) struct AddLeftStampRequest {
    pub(super) source_rowid: Option<i64>,
    pub(super) sg_number: String,
    pub(super) catalog_code: String,
    pub(super) year: i32,
    pub(super) series: String,
    pub(super) description: String,
    pub(super) watermark: String,
    pub(super) design: String,
    pub(super) engraving: String,
    pub(super) perforation: String,
    pub(super) context: String,
    pub(super) width: String,
    pub(super) height: String,
    pub(super) colnect_page_url: String,
    pub(super) colnect_image_url: String,
    pub(super) colnect_id: String,
    pub(super) colnect_name: String,
    pub(super) colnect_catalog_codes: String,
    pub(super) colnect_country: String,
    pub(super) colnect_width: String,
    pub(super) colnect_height: String,
    pub(super) colnect_format: String,
    pub(super) colnect_emission: String,
    pub(super) colnect_printing: String,
    pub(super) colnect_paper: String,
    pub(super) colnect_gum: String,
    pub(super) colnect_ord_mi: String,
    pub(super) colnect_ord_sn: String,
    pub(super) colnect_ord_yt: String,
    pub(super) colnect_face_value: String,
    pub(super) colnect_currency: String,
    pub(super) colnect_ord_sg: String,
    pub(super) colnect_expiry_date: String,
    pub(super) colnect_print_run: String,
    pub(super) colnect_colors: String,
    pub(super) colnect_parent_item: String,
    pub(super) colnect_variant: String,
    pub(super) colnect_overprint_variant: String,
    pub(super) colnect_score: String,
    pub(super) colnect_accuracy: String,
    pub(super) colnect_list: String,
    pub(super) colnect_quantity: String,
    pub(super) colnect_condition: String,
    pub(super) colnect_public_note: String,
    pub(super) colnect_private_note: String,
    pub(super) image_mode: Option<String>,
    pub(super) upload_data_url: Option<String>,
    pub(super) upload_filename: Option<String>,
    pub(super) field_visibility: Option<std::collections::BTreeMap<String, bool>>,
}

#[derive(Debug, Serialize)]
pub(super) struct AddLeftStampResponse {
    pub(super) ok: bool,
    pub(super) message: String,
    pub(super) added_left: Option<LeftStamp>,
}

#[derive(Debug, Deserialize, Default)]
#[serde(default)]
pub(super) struct SaveFieldVisibilityRequest {
    pub(super) rowid: i64,
    pub(super) field_visibility: std::collections::BTreeMap<String, bool>,
    pub(super) apply_to_series: bool,
}

#[derive(Debug, Serialize)]
pub(super) struct SaveFieldVisibilityResponse {
    pub(super) ok: bool,
    pub(super) message: String,
    pub(super) updated_count: usize,
    pub(super) affected_rowids: Vec<i64>,
    pub(super) updated_styles: Vec<(i64, String)>,
    pub(super) upgrade_required: bool,
}

#[derive(Debug, Deserialize)]
pub(super) struct DeleteLeftStampRequest {
    pub(super) rowid: i64,
}

#[derive(Debug, Serialize)]
pub(super) struct DeleteLeftStampResponse {
    pub(super) ok: bool,
    pub(super) message: String,
    pub(super) deleted_rowid: Option<i64>,
    pub(super) restored_colnect_id: Option<String>,
}

#[derive(Debug, Deserialize)]
pub(super) struct ClearLeftColnectLinkRequest {
    pub(super) rowid: i64,
}

#[derive(Debug, Serialize)]
pub(super) struct ClearLeftColnectLinkResponse {
    pub(super) ok: bool,
    pub(super) message: String,
    pub(super) updated_left: Option<LeftStamp>,
    pub(super) restored_colnect_id: Option<String>,
}

#[derive(Debug, Deserialize)]
pub(super) struct DeleteColnectCandidateRequest {
    pub(super) colnect_id: String,
}

#[derive(Debug, Serialize)]
pub(super) struct DeleteColnectCandidateResponse {
    pub(super) ok: bool,
    pub(super) message: String,
    pub(super) deleted_stamp_rows: usize,
    pub(super) deleted_code_rows: usize,
}

#[derive(Debug, Deserialize)]
pub(super) struct UndoColnectDeleteRequest {
    pub(super) colnect_id: String,
}

#[derive(Debug, Serialize)]
pub(super) struct UndoColnectDeleteResponse {
    pub(super) ok: bool,
    pub(super) message: String,
    pub(super) restored_rows: usize,
}

#[derive(Debug, Deserialize)]
pub(super) struct ShutdownRequest {
    pub(super) generate_album: bool,
    #[serde(default)]
    pub(super) generate_pdf: bool,
    #[serde(default)]
    pub(super) start_year: Option<i32>,
    #[serde(default)]
    pub(super) end_year: Option<i32>,
}

#[derive(Debug, Serialize)]
pub(super) struct ShutdownResponse {
    pub(super) ok: bool,
    pub(super) message: String,
    pub(super) generated_output_path: Option<String>,
    pub(super) generated_pdf_path: Option<String>,
}

#[derive(Debug, Deserialize)]
pub(super) struct ColnectImportRequest {
    pub(super) country: Option<String>,
}

#[derive(Debug, Serialize)]
pub(super) struct ColnectImportResponse {
    pub(super) ok: bool,
    pub(super) message: String,
    pub(super) files_processed: usize,
    pub(super) stamps_imported: usize,
    pub(super) stamps_skipped: usize,
    pub(super) errors: Vec<String>,
}

#[derive(Debug, Deserialize)]
pub(super) struct UpdateDefaultCatalogRequest {
    pub(super) default_catalog_code: String,
}

#[derive(Debug, Serialize)]
pub(super) struct UpdateDefaultCatalogResponse {
    pub(super) ok: bool,
    pub(super) message: String,
}

#[derive(Debug, Clone, Serialize)]
pub(super) struct ConfigEditorField {
    pub(super) id: String,
    pub(super) section_id: String,
    pub(super) section_title: String,
    pub(super) key: String,
    pub(super) template_value: String,
    pub(super) current_value: String,
    /// Value from the global config.toml before any album override is applied.
    /// Equals `current_value` when there is no album override for this field.
    pub(super) global_value: String,
    /// True when this field is explicitly set in the album-local config.toml.
    pub(super) is_album_override: bool,
    pub(super) comments: Vec<String>,
    pub(super) from_template: bool,
}

#[derive(Debug, Clone, Serialize)]
pub(super) struct ConfigEditorSection {
    pub(super) id: String,
    pub(super) title: String,
    pub(super) comments: Vec<String>,
    pub(super) fields: Vec<ConfigEditorField>,
}

#[derive(Debug, Serialize)]
pub(super) struct ConfigEditorDataResponse {
    pub(super) ok: bool,
    pub(super) message: String,
    pub(super) sections: Vec<ConfigEditorSection>,
    /// Empty string when there is no active album (bootstrap UI).
    pub(super) album_name: String,
    /// True when Albums/<album_name>/config.toml already exists.
    pub(super) has_album_override: bool,
}

#[derive(Debug, Deserialize)]
pub(super) struct SaveConfigEditorRequest {
    pub(super) values: HashMap<String, String>,
}

#[derive(Debug, Serialize)]
pub(super) struct SaveConfigEditorResponse {
    pub(super) ok: bool,
    pub(super) message: String,
    pub(super) reload_required: bool,
}

/// Boxed payload for the `Selected` bootstrap outcome to avoid large enum size.
pub struct ReviewUiSelected {
    pub db_path: String,
    pub country: String,
    pub server: Server,
    pub bind: String,
}

pub enum ReviewUiBootstrapOutcome {
    Exit,
    AlreadyRunning,
    ReloadRequested,
    Selected(Box<ReviewUiSelected>),
}

pub enum ReviewUiRunOutcome {
    Exit,
    ReloadRequested,
    ReturnToStartRequested,
}

/// Review UI display defaults (sort, colours, checkbox defaults, AlbumEasy flags).
pub struct MatcherPayloadOptions<'a> {
    pub default_catalog_code: &'a str,
    pub default_sort_mode: &'a str,
    pub odd_row_color: &'a str,
    pub even_row_color: &'a str,
    pub first_column_color: &'a str,
    pub second_column_color: &'a str,
    pub series_default_checked: bool,
    pub description_default_checked: bool,
    pub watermark_default_checked: bool,
    pub design_default_checked: bool,
    pub engraving_default_checked: bool,
    pub perforation_default_checked: bool,
    pub context_default_checked: bool,
    pub colnect_links_default_checked: bool,
    pub colnect_image_url_default_checked: bool,
    pub colnect_metadata_default_checked: bool,
    pub replace_sg_number_default_checked: bool,
    pub right_unmatched_only_default_checked: bool,
    pub show_imageless_left_rows_default: bool,
    pub albumeasy_auto_generate_pdf_default: bool,
    pub albumeasy_cli_configured: bool,
    pub pdf_renderer: &'a str,
    pub catalog_family_options: &'a [String],
}
