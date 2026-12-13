use serde::{Deserialize, Serialize};

#[derive(Debug, Deserialize, Serialize, Clone)]
pub struct HeaderFormatting {
    pub date_format: Option<String>,
    /// Optional date pattern for stamp-group headers. Supported tokens are
    /// `{year}`, `{month}`, `{month_num}`, and `{day}`. When set, this takes
    /// precedence over the legacy `date_format` style selector.
    pub date_pattern: Option<String>,
    pub label_style: Option<String>,
    pub series_style: Option<String>,
    pub include_currency: Option<bool>,
    // Optional toggles that may be placed inside the [header_formatting]
    // table in older or alternate config layouts. We accept these here
    // and propagate them up into the top-level `Config` so either
    // placement works.
    pub include_design: Option<bool>,
    pub include_engraving: Option<bool>,
    pub include_watermark: Option<bool>,
    pub include_perforation: Option<bool>,
    pub include_catalog_numbers: Option<bool>,
    pub include_series: Option<bool>,
    pub include_country: Option<bool>,
    pub include_date: Option<bool>,
    // Stamp-row side/center value visibility toggles
    pub include_denomination: Option<bool>,
    pub include_stamps_issued: Option<bool>,
    pub include_description: Option<bool>,
    pub include_color: Option<bool>,
    pub include_mint_unused: Option<bool>,
    pub include_used: Option<bool>,
    pub print_flag_cover: Option<bool>,
    pub header_spacing: Option<f32>,
}

#[derive(Debug, Deserialize, Serialize, Clone, Default)]
pub struct Config {
    pub reference_width_mm: Option<f32>,
    pub reference_height_mm: Option<f32>,
    /// Maximum stamp height (mm) used when sizing_mode is "fit_box".
    pub target_stamp_height_mm: Option<f32>,
    pub stamp_box_adjust: Option<f32>,
    // Page layout overrides (mm)
    pub album_page_width_mm: Option<f32>,
    pub album_page_height_mm: Option<f32>,
    // Album title/header font and size (AlbumEasy font codes)
    pub album_pages_title_font: Option<String>,
    pub album_pages_title_size: Option<f32>,
    // Header position: L, R, C, LR, RL
    pub album_pages_header_position: Option<String>,
    pub page_top_margin_mm: Option<f32>,
    pub page_bottom_margin_mm: Option<f32>,
    pub page_left_margin_mm: Option<f32>,
    pub page_right_margin_mm: Option<f32>,
    pub page_border_outer: Option<f32>,
    pub page_border_inner1: Option<f32>,
    pub page_border_inner2: Option<f32>,
    pub page_border_spacing: Option<f32>,
    pub album_pages_spacing_h: Option<f32>,
    pub album_pages_spacing_v: Option<f32>,
    pub median_width_cap_3: Option<f32>,
    pub median_width_cap_4: Option<f32>,
    pub row_font_spacing: Option<f32>,
    pub global_scale: Option<f32>,
    pub header_font_spacing: Option<f32>,
    pub header_formatting: Option<HeaderFormatting>,
    // Footer/page number controls
    pub album_pages_footer_number_enabled: Option<bool>,
    pub album_pages_footer_number_font: Option<String>,
    pub album_pages_footer_number_size: Option<f32>,
    pub album_pages_footer_number_position: Option<String>,
    pub album_pages_footer_number_start: Option<i32>,
    pub album_pages_footer_number_before: Option<String>,
    pub album_pages_footer_number_after: Option<String>,
    // When true, emit detailed per-stamp PAGE_FIT diagnostics into generated
    // AlbumEasy text output to help debug page-fit math (disabled by default).
    pub detailed_page_fit_diagnostics: Option<bool>,
    // When set to Some("placeholders"), grouped-range tokens like "1067-1068"
    // encountered on StampWorld pages will be expanded into individual
    // placeholder DB rows (fast). When set to Some("detail_fetch") the
    // collector may attempt to visit individual stamp detail pages to
    // populate full metadata (slower, not implemented here yet).
    pub expand_grouped_ranges: Option<String>,
    // Conservative buffer reserved at bottom of page (mm) to avoid footer bleed
    pub page_fit_conservative_buffer_mm: Option<f32>,
    // Optional path to an offline calibration CSV file. CSV format:
    // filename,mm_per_px_w,mm_per_px_h
    pub calibration_csv: Option<String>,
    // Optional toggles to include certain header fields when true
    pub include_design: Option<bool>,
    pub include_engraving: Option<bool>,
    pub include_watermark: Option<bool>,
    pub include_perforation: Option<bool>,
    pub include_catalog_numbers: Option<bool>,
    pub include_series: Option<bool>,
    pub include_country: Option<bool>,
    pub include_date: Option<bool>,
    // Stamp-row side/center value visibility toggles
    pub include_denomination: Option<bool>,
    pub include_stamps_issued: Option<bool>,
    pub include_description: Option<bool>,
    pub include_color: Option<bool>,
    pub include_mint_unused: Option<bool>,
    pub include_used: Option<bool>,
    // Stamp detail layout mode: "inline" (default), "separate_rows", "minimal"
    // - inline: All details inside stamp boxes (current behavior, can be cluttered)
    // - separate_rows: Clean stamps on first row, organized details below each stamp
    // - minimal: Only essential info (face value) in stamps, no detail rows
    pub stamp_detail_layout: Option<String>,
    // Which Colnect fields to include in detail output (comma-separated)
    // Options: print_run, themes, printing, paper, gum, designers, printers, colors, description
    // Default: "print_run,themes,designers" for concise output
    pub colnect_detail_fields: Option<String>,
    // Dedicated Colnect detail-output controls. If present, this section
    // takes precedence over legacy top-level Colnect detail keys.
    pub colnect: Option<ColnectConfig>,
    // Dedicated StampWorld scraper and auth controls.
    pub stampworld: Option<StampworldConfig>,
    // Review UI visual controls.
    pub review_ui: Option<ReviewUiConfig>,
    // Automatic update check controls.
    pub updates: Option<UpdatesConfig>,
    // Font size for stamp details in separate_rows mode (e.g., 6, 7, 8)
    // Default: 8
    pub stamp_detail_font_size: Option<u8>,
    // Vertical space before and after stamp details in separate_rows mode
    // Default: 2.0
    pub stamp_detail_vspace: Option<f64>,
    // Allow overriding maximum rows per page when header is larger
    pub max_rows_per_page: Option<usize>,
    // Maximum PAGE_VSPACE (mm) the centering postprocessor is allowed to emit.
    // Helps avoid excessive whitespace on sparse pages.
    pub max_page_vspace_mm: Option<f32>,
    // When false, don't emit ROW_START_ES automatically after PAGE_START
    // Default: true
    pub row_start_es_enabled: Option<bool>,
    // Configurable ROW_START_ES parameters
    pub row_start_es_font: Option<String>,
    pub row_start_es_size: Option<f32>,
    pub row_start_es_spacing: Option<f32>,
    pub row_start_es_vspace: Option<f32>,
    // Configurable ROW_START_ES parameters (font/size/spacing/vspace)
    // Allow a single very large stamp (or row) to occupy a page if enabled
    // and it exceeds the fraction `single_stamp_threshold_pct` of usable height.
    pub allow_single_large_stamp_per_page: Option<bool>,
    // Fraction (0.0..1.0) above which a single-row page is permitted.
    pub single_stamp_threshold_pct: Option<f32>,
    // Extra padding subtracted from usable height (mm) to avoid bleed at page bottom
    pub usable_height_padding_mm: Option<f32>,
    pub header_vspace_before_mm: Option<f32>,
    pub header_vspace_after_mm: Option<f32>,
    pub text_line_height_mm: Option<f32>,
    pub image_spacing_mm: Option<f32>,
    // Optional per-series inter-row gap (mm). When set, this value will be
    // applied between rows inside a series before distributing any leftover
    // vertical space to top/between-series/bottom gaps. If None, no explicit
    // per-row gap is applied (legacy behavior).
    pub series_row_gap_mm: Option<f32>,
    pub max_stamps_per_row: Option<u32>,
    /// Extra mm added to every stamp box width (applied uniformly, regardless of image source).
    pub extra_width_mm: Option<f32>,
    /// Extra mm added to every stamp box height (applied uniformly, regardless of image source).
    pub extra_height_mm: Option<f32>,
    pub album_stamp_img_new_setting_preserve_aspect: Option<bool>,
    // If false, the generator will skip emitting the large flag/title cover page
    // Default: true (when None or not present)
    pub print_flag_cover: Option<bool>,
    // When true, overwrite existing downloaded flag PNGs from remote sources
    // Default: false
    pub flag_cover_overwrite_flag: Option<bool>,
    // When true, overwrite existing downloaded coat-of-arms images from remote sources
    // Default: false
    pub flag_cover_overwrite_coa: Option<bool>,
    // If true, fetch a short Wikipedia summary for the album/site and save
    // it under the album directory (wiki_summary.txt). Default: false
    pub fetch_wikipedia: Option<bool>,
    // Legacy / alternate name: include_wikipedia_content
    pub include_wikipedia_content: Option<bool>,
    // Controls whether Wikipedia fallback ingest inserts rows into album DB
    // when scraping returns no stamps.
    pub wikipedia_ingest_enable: Option<bool>,
    // Maximum number of placeholder rows inserted by fallback ingest.
    pub wikipedia_ingest_max_entries: Option<usize>,
    // Prefix used for fallback ingest series/context labels.
    pub wikipedia_ingest_series_prefix: Option<String>,
    // Keep-alive alias for preserve aspect ratio flag used in some configs
    pub preserve_aspect: Option<bool>,
    // Alternative alias for aspect ratio preservation (used in some config files)
    pub album_stamp_img_aspect_ratio: Option<bool>,

    // Emit extra diagnostics related to placeholder expansion
    pub emit_placeholder_diagnostics: Option<bool>,

    // When true (default), placeholders generated with explicit mm/mm_per_px
    // mappings will be recreated/overwritten to ensure pixel dimensions match
    // emitted mm box sizes. When false, existing placeholder files will be
    // preserved if their pixel dimensions match the desired size.
    pub placeholder_always_overwrite: Option<bool>,

    // Backwards-compatible alias for detailed_page_fit_diagnostics
    pub detailed_page_fit: Option<bool>,

    // Legacy compatibility flag. Visible headings are always measured for safe pagination.
    pub stamp_heading_in_row_height: Option<bool>,
    // Legacy compatibility flag. Explicit vertical spacing is always measured.
    pub pages_vspace_in_row_height: Option<bool>,

    // Packing safety margins (mm) - used to add small horizontal/vertical
    // safety paddings during packing to avoid visual overlap.
    pub packing_horizontal_safety_mm: Option<f32>,
    pub packing_vertical_safety_mm: Option<f32>,
    // When true, emit a PAGE_HSPACE line before rows to indicate an intended
    // horizontal left offset to center the row. This is a prototype helper
    // for renderers that can honor per-row horizontal offsets. Default: false
    pub enable_row_centering: Option<bool>,
    // When true, emit a compact ROW_META diagnostic comment before each row
    // showing the number of stamps, computed row width and available usable
    // width. This helps tune packing/centering without changing rendering.
    pub show_stamps_per_row: Option<bool>,

    // Color customization keys (string names understood by the generator)
    pub color_album_border: Option<String>,
    pub color_album_footer: Option<String>,
    pub color_album_header: Option<String>,
    pub color_album_title: Option<String>,
    pub color_album_margin_txt: Option<String>,
    pub color_stamp_border: Option<String>,
    pub color_stamp_heading: Option<String>,
    pub color_stamp_text: Option<String>,
    pub color_stamp_background: Option<String>,
    // Flag cover specific settings (unique names prefixed with `flag_cover_`)
    pub flag_cover_img_w_mm: Option<f32>,
    pub flag_cover_img_h_mm: Option<f32>,
    pub flag_cover_page_vspace_top: Option<f32>,
    pub flag_cover_image_vspace_after: Option<f32>,
    // Order and optional elements for the flag cover page. Example in config.toml:
    // flag_cover_elements = ["coat", "flag", "name"]
    // If omitted, the default order is ["coat","flag","name"].
    pub flag_cover_elements: Option<Vec<String>>,
    // Optional size for the coat of arms image on the cover (mm)
    pub flag_cover_coat_img_w_mm: Option<f32>,
    pub flag_cover_coat_img_h_mm: Option<f32>,
    pub flag_cover_image_title_font: Option<String>,
    pub flag_cover_image_title_size: Option<f32>,
    pub flag_cover_image_title_scale: Option<f32>,
    pub flag_cover_text_only_vspace_top: Option<f32>,
    pub flag_cover_text_only_title_font: Option<String>,
    pub flag_cover_text_only_title_size: Option<f32>,
    pub flag_cover_text_only_title_scale: Option<f32>,
    pub flag_cover_text_only_vspace_after: Option<f32>,
    pub flag_cover_background_color: Option<String>,
    // How series are ordered in generated albums. Options:
    // - Some("first_date"): order series by the date of their first stamp (default behavior)
    // - Some("first_sg"): order series by the first stamp's SG number
    // - Some("alpha"): alphabetical series order
    pub series_order: Option<String>,
    // Custom string markers emitted around headers and row starts so tests
    // and downstream tools can reliably parse and identify sections.
    // Default values are chosen to reproduce historic output.
    pub page_vspace_marker: Option<String>,
    pub row_start_es_marker: Option<String>,
    // Optional templates for PAGE_TEXT output. Each template must include
    // a single `{}` placeholder which will be replaced with the text to
    // emit. If omitted the generator falls back to historical literals
    // such as `PAGE_TEXT_CENTRE (TN 8 "{}" 1.0)`.
    pub page_text_format: Option<String>,
    pub page_text_centre_format: Option<String>,
    pub page_text_right_format: Option<String>,
    // Per-field overrides for PAGE_TEXT templates. If present these fields
    // are used to synthesize a template string and provide convenient tuning
    // for font, size and optional vspace without having to provide a full
    // template string. Each of these are optional and defaults are used
    // when omitted.
    pub page_text_font: Option<String>,
    pub page_text_size: Option<f32>,
    pub page_text_vspace: Option<f32>,
    pub page_text_centre_font: Option<String>,
    pub page_text_centre_size: Option<f32>,
    pub page_text_centre_vspace: Option<f32>,
    // Optional per-header-line PAGE_TEXT_CENTRE templates and overrides.
    // Each `*_format` should contain a single `{}` placeholder for text.
    #[serde(default)]
    pub series_page_text_centre_format_enabled: bool,
    pub series_page_text_centre_format: Option<String>,
    // Optional series-header-specific PAGE_TEXT_CENTRE overrides. When any of
    // these are set, series name lines use these values instead of the generic
    // centered text template.
    pub series_page_text_centre_font: Option<String>,
    pub series_page_text_centre_size: Option<f32>,
    pub series_page_text_centre_vspace: Option<f32>,
    #[serde(default)]
    pub date_page_text_centre_format_enabled: bool,
    pub date_page_text_centre_format: Option<String>,
    pub date_page_text_centre_font: Option<String>,
    pub date_page_text_centre_size: Option<f32>,
    pub date_page_text_centre_vspace: Option<f32>,
    #[serde(default)]
    pub watermark_page_text_centre_format_enabled: bool,
    pub watermark_page_text_centre_format: Option<String>,
    pub watermark_page_text_centre_font: Option<String>,
    pub watermark_page_text_centre_size: Option<f32>,
    pub watermark_page_text_centre_vspace: Option<f32>,
    #[serde(default)]
    pub engraving_page_text_centre_format_enabled: bool,
    pub engraving_page_text_centre_format: Option<String>,
    pub engraving_page_text_centre_font: Option<String>,
    pub engraving_page_text_centre_size: Option<f32>,
    pub engraving_page_text_centre_vspace: Option<f32>,
    pub page_text_right_font: Option<String>,
    pub page_text_right_size: Option<f32>,
    pub page_text_right_vspace: Option<f32>,
    // Stamp heading formatting: font, size and label used in STAMP_HEADING
    pub stamp_heading_font: Option<String>,
    pub stamp_heading_size: Option<f32>,
    pub stamp_heading_label: Option<String>,
    pub stamp_heading_padding: Option<f32>,
    pub page_vertical_alignment: Option<String>,
    pub page_vertical_equal_spacing: Option<bool>,
    pub stamp_caption_max_width_mm: Option<f32>,
    pub keep_series_together_widen_captions: Option<bool>,
    pub stamp_sort_order: Option<String>,
    pub default_catalog_code: Option<String>,
    // Optional override: force a DPI to be used when converting pixels -> mm.
    // If present the generator will compute mm_per_pixel = 25.4 / dpi and
    // use that instead of the embedded-reference ratio when converting
    // stored pixel dimensions to millimetres.
    pub force_dpi: Option<f32>,
    // Controls how stamp image heights are treated during emission.
    // "fit_box": scale images down to target_stamp_height_mm when taller.
    // "real_world": emit the actual DPI-derived/physical dimensions as-is.
    pub sizing_mode: Option<String>,

    // Progress indicator settings
    // When true, show spinning progress indicator with current operation status
    pub show_progress_indicator: Option<bool>,
    // Default Colnect inbox directory used when `--colnect-inbox` is not
    // provided on the CLI for `--source colnectexport` runs.
    pub colnect_inbox_path: Option<String>,
    // PDF rendering engine used to generate PDFs from album files.
    // Supported values: "native_pdf" (default) or "albumeasy".
    pub pdf_renderer: Option<String>,
    // Optional AlbumEasy CLI path for PDF generation from generated text files.
    // Example: "/path/to/AlbumEasy/AlbumEasy.sh"
    pub albumeasy_cli_path: Option<String>,
    // Optional Albums root path override used by Review UI bootstrap selector.
    // Supports either the Albums directory itself or a parent containing Albums.
    pub bootstrap_albums_root_path: Option<String>,
    // When true, run AlbumEasy in console mode (-c) after generating the
    // album text file so the PDF is produced automatically.
    pub albumeasy_auto_generate_pdf: Option<bool>,
    // Seconds to wait for a fresh PDF after the AlbumEasy launcher exits.
    pub albumeasy_pdf_timeout_secs: Option<std::num::NonZeroU32>,
    // When true, emit additional PDF generation diagnostics to logs.
    // This is intended as a support/DX switch for shipped binaries.
    pub pdf_dx_logging: Option<bool>,

    // Wikipedia content configuration
    // Path to Wikipedia cache database
    pub wikipedia_cache_db_path: Option<String>,
    // Wikipedia content font settings
    pub content_wiki_font: Option<String>,
    pub content_wiki_font_size: Option<u32>,
    pub content_wiki_max_lines_per_page: Option<u32>,
    pub content_wiki_estimated_chars_per_line: Option<usize>,
    // Wikipedia paragraph formatting
    pub wikipedia_paragraph_font: Option<String>,
    pub wikipedia_paragraph_font_size: Option<u32>,
    pub wikipedia_paragraph_alignment: Option<String>,
    pub wikipedia_paragraph_padding: Option<f32>,
    pub wikipedia_paragraph_vspace: Option<f32>,
    pub wikipedia_paragraph_right_padding: Option<f32>,
    // Pagination strategy for Wikipedia content: "balanced" | "conservative" | "no_balance"
    pub wikipedia_pagination_strategy: Option<String>,
    // If true, distribute leftover vertical space as top padding to center content on page
    pub wikipedia_center_content: Option<bool>,
    // Conservative pagination fraction (used by conservative strategy). e.g., 0.75
    pub wikipedia_pagination_conservative_fraction: Option<f32>,
    // Wikipedia section title formatting
    pub wikipedia_section_title_font: Option<String>,
    pub wikipedia_section_title_font_size: Option<u32>,
    pub wikipedia_section_title_spacing: Option<f64>,
    pub wikipedia_use_math_spacing: Option<bool>,
}

#[derive(Debug, Deserialize, Serialize, Clone, Default)]
pub struct StampworldConfig {
    pub username: Option<String>,
    pub password: Option<String>,
    pub auto_login: Option<bool>,
}

#[derive(Debug, Deserialize, Serialize, Clone, Default)]
pub struct ColnectConfig {
    pub username: Option<String>,
    pub password: Option<String>,
    pub auto_login: Option<bool>,
    // Master toggle for including Colnect detail metadata in output.
    // Defaults to true when omitted.
    pub include_details: Option<bool>,
    // Optional comma-separated list of Colnect detail fields. When omitted,
    // falls back to legacy `colnect_detail_fields` or built-in defaults.
    pub detail_fields: Option<String>,
    // Optional per-field boolean toggles. When at least one toggle is
    // explicitly set (true or false), this map takes precedence over
    // `detail_fields`.
    pub fields: Option<ColnectFieldToggles>,
}

#[derive(Debug, Deserialize, Serialize, Clone, Default)]
pub struct ColnectFieldToggles {
    pub name: Option<bool>,
    pub catalog_codes: Option<bool>,
    pub country: Option<bool>,
    pub colnect_link: Option<bool>,
    pub issued_on: Option<bool>,
    pub expiry_date: Option<bool>,
    pub width: Option<bool>,
    pub height: Option<bool>,
    pub size: Option<bool>,
    pub themes: Option<bool>,
    pub printing: Option<bool>,
    pub printing_type: Option<bool>,
    pub paper: Option<bool>,
    pub gum: Option<bool>,
    pub designers: Option<bool>,
    pub printers: Option<bool>,
    pub colors: Option<bool>,
    pub watermark: Option<bool>,
    pub format: Option<bool>,
    pub emission: Option<bool>,
    pub perforation: Option<bool>,
    pub face_value: Option<bool>,
    pub currency: Option<bool>,
    pub print_run: Option<bool>,
    pub score: Option<bool>,
    pub accuracy: Option<bool>,
    pub ord_mi: Option<bool>,
    pub ord_sn: Option<bool>,
    pub ord_yt: Option<bool>,
    pub ord_sg: Option<bool>,
    pub parent_item: Option<bool>,
    pub variant: Option<bool>,
    pub overprint_variant: Option<bool>,
    pub list: Option<bool>,
    pub quantity: Option<bool>,
    pub condition: Option<bool>,
    pub public_note: Option<bool>,
    pub private_note: Option<bool>,
    pub description: Option<bool>,
}

#[derive(Debug, Deserialize, Serialize, Clone, Default)]
pub struct ReviewUiConfig {
    pub odd_row_color: Option<String>,
    pub even_row_color: Option<String>,
    pub first_column_color: Option<String>,
    pub second_column_color: Option<String>,
    pub default_sort_mode: Option<String>,
    pub default_series_checked: Option<bool>,
    pub default_description_checked: Option<bool>,
    pub default_watermark_checked: Option<bool>,
    pub default_design_checked: Option<bool>,
    pub default_engraving_checked: Option<bool>,
    pub default_perforation_checked: Option<bool>,
    pub default_context_checked: Option<bool>,
    pub default_colnect_links_checked: Option<bool>,
    pub default_colnect_image_url_checked: Option<bool>,
    pub default_colnect_metadata_checked: Option<bool>,
    pub default_replace_sg_number_checked: Option<bool>,
    pub default_right_unmatched_only_checked: Option<bool>,
    #[serde(
        alias = "show_imageless_left_rows",
        alias = "default_show_imageless_left_checked"
    )]
    pub default_show_imageless_left_rows: Option<bool>,
    // Optional catalog family list for Review UI selectors.
    // Format per entry: "code|label|count" (count optional)
    // Example: "sn|Stamp Number|814224"
    pub catalog_family_options: Option<Vec<String>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PdfRenderer {
    NativePdf,
    AlbumEasy,
}

impl PdfRenderer {
    pub fn parse(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "native_pdf" | "native-pdf" | "native" => Some(Self::NativePdf),
            "albumeasy" | "album_easy" | "album-easy" => Some(Self::AlbumEasy),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::NativePdf => "native_pdf",
            Self::AlbumEasy => "albumeasy",
        }
    }
}

pub struct EffectiveNativePdfConfig {
    pub config: crate::native_pdf::config::NativePdfConfig,
    pub apply_border_colors: bool,
}

#[derive(Debug, Deserialize, Serialize, Clone, Default)]
pub struct UpdatesConfig {
    pub check_on_startup: Option<bool>,
}

impl Config {
    pub fn updates_check_on_startup(&self) -> bool {
        self.updates
            .as_ref()
            .and_then(|u| u.check_on_startup)
            .unwrap_or(true)
    }

    pub fn effective_stampworld_username(&self) -> Option<String> {
        std::env::var("STAMPWORLD_USER")
            .or_else(|_| std::env::var("STAMPWORLD_USERNAME"))
            .ok()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .or_else(|| {
                self.stampworld
                    .as_ref()
                    .and_then(|s| s.username.clone())
                    .map(|s| s.trim().to_string())
                    .filter(|s| !s.is_empty())
            })
    }

    pub fn effective_stampworld_password(&self) -> Option<String> {
        std::env::var("STAMPWORLD_PASS")
            .or_else(|_| std::env::var("STAMPWORLD_PASSWORD"))
            .ok()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .or_else(|| {
                self.stampworld
                    .as_ref()
                    .and_then(|s| s.password.clone())
                    .map(|s| s.trim().to_string())
                    .filter(|s| !s.is_empty())
            })
    }

    pub fn effective_colnect_username(&self) -> Option<String> {
        std::env::var("COLNECT_USER")
            .or_else(|_| std::env::var("COLNECT_USERNAME"))
            .ok()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .or_else(|| {
                self.colnect
                    .as_ref()
                    .and_then(|s| s.username.clone())
                    .map(|s| s.trim().to_string())
                    .filter(|s| !s.is_empty())
            })
    }

    pub fn effective_colnect_password(&self) -> Option<String> {
        std::env::var("COLNECT_PASS")
            .or_else(|_| std::env::var("COLNECT_PASSWORD"))
            .ok()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .or_else(|| {
                self.colnect
                    .as_ref()
                    .and_then(|s| s.password.clone())
                    .map(|s| s.trim().to_string())
                    .filter(|s| !s.is_empty())
            })
    }

    /// Returns a Config with all default values set (used for auto-fixing missing config fields)
    pub fn with_defaults() -> Self {
        Config {
            reference_width_mm: Some(19.0),
            reference_height_mm: Some(25.0),
            target_stamp_height_mm: Some(25.0),
            stamp_box_adjust: Some(0.0),
            album_page_width_mm: Some(216.0),
            album_page_height_mm: Some(279.4),
            album_pages_title_font: Some("HN".to_string()),
            album_pages_title_size: Some(10.0),
            album_pages_header_position: Some("C".to_string()),
            page_top_margin_mm: Some(10.0),
            page_bottom_margin_mm: Some(10.0),
            page_left_margin_mm: Some(10.0),
            page_right_margin_mm: Some(10.0),
            page_border_outer: Some(0.5),
            page_border_inner1: Some(0.1),
            page_border_inner2: Some(0.0),
            page_border_spacing: Some(3.0),
            album_pages_spacing_h: Some(3.0),
            album_pages_spacing_v: Some(0.0),
            row_font_spacing: Some(0.1),
            header_font_spacing: Some(5.0),
            album_pages_footer_number_enabled: Some(true),
            album_pages_footer_number_font: Some("HN".to_string()),
            album_pages_footer_number_size: Some(8.0),
            album_pages_footer_number_position: Some("C".to_string()),
            album_pages_footer_number_start: Some(1),
            album_pages_footer_number_before: Some("Page ".to_string()),
            album_pages_footer_number_after: Some(" of $PAGES$".to_string()),
            detailed_page_fit_diagnostics: Some(false),
            expand_grouped_ranges: Some("placeholders".to_string()),
            page_fit_conservative_buffer_mm: Some(2.0),
            include_design: Some(true),
            include_engraving: Some(true),
            include_watermark: Some(true),
            include_perforation: Some(true),
            include_catalog_numbers: Some(true),
            include_series: Some(true),
            include_country: Some(true),
            include_date: Some(true),
            include_denomination: Some(true),
            include_stamps_issued: Some(true),
            include_description: Some(true),
            include_color: Some(true),
            include_mint_unused: Some(true),
            include_used: Some(true),
            stamp_detail_layout: Some("separate_rows".to_string()),
            colnect_detail_fields: Some("print_run,themes,designers,printing_type".to_string()),
            review_ui: Some(ReviewUiConfig {
                odd_row_color: Some("#ffffff".to_string()),
                even_row_color: Some("#e6eef4".to_string()),
                first_column_color: Some("#f2f6fb".to_string()),
                second_column_color: Some("#ffffff".to_string()),
                default_sort_mode: Some("year_series_date_catalog".to_string()),
                default_series_checked: Some(true),
                default_description_checked: Some(true),
                default_watermark_checked: Some(false),
                default_design_checked: Some(false),
                default_engraving_checked: Some(false),
                default_perforation_checked: Some(false),
                default_context_checked: Some(false),
                default_colnect_links_checked: Some(true),
                default_colnect_image_url_checked: Some(true),
                default_colnect_metadata_checked: Some(true),
                default_replace_sg_number_checked: Some(false),
                default_right_unmatched_only_checked: Some(false),
                default_show_imageless_left_rows: Some(true),
                catalog_family_options: None,
            }),
            max_rows_per_page: Some(5),
            max_page_vspace_mm: Some(60.0),
            row_start_es_enabled: Some(true),
            row_start_es_font: Some("HN".to_string()),
            row_start_es_size: Some(6.0),
            row_start_es_spacing: Some(0.1),
            row_start_es_vspace: Some(5.0),
            allow_single_large_stamp_per_page: Some(true),
            single_stamp_threshold_pct: Some(0.7),
            usable_height_padding_mm: Some(6.0),
            header_vspace_before_mm: Some(10.0),
            header_vspace_after_mm: Some(1.0),
            text_line_height_mm: Some(2.6),
            image_spacing_mm: Some(5.0),
            series_row_gap_mm: None,
            max_stamps_per_row: Some(3),
            extra_width_mm: Some(6.0),
            extra_height_mm: Some(6.0),
            album_stamp_img_new_setting_preserve_aspect: Some(true),
            print_flag_cover: Some(true),
            include_wikipedia_content: Some(true),
            wikipedia_ingest_enable: Some(true),
            wikipedia_ingest_max_entries: Some(12),
            wikipedia_ingest_series_prefix: Some("Wikipedia import".to_string()),
            album_stamp_img_aspect_ratio: Some(true),
            packing_horizontal_safety_mm: Some(5.0),
            packing_vertical_safety_mm: Some(2.0),
            enable_row_centering: Some(false),
            show_stamps_per_row: Some(false),
            color_album_border: Some("darkblue".to_string()),
            color_album_footer: Some("darkblue".to_string()),
            color_album_header: Some("darkblue".to_string()),
            color_album_title: Some("darkblue".to_string()),
            color_album_margin_txt: Some("darkblue".to_string()),
            color_stamp_border: Some("black".to_string()),
            color_stamp_heading: Some("black".to_string()),
            color_stamp_text: Some("black".to_string()),
            color_stamp_background: Some("black".to_string()),
            flag_cover_img_w_mm: Some(160.0),
            flag_cover_img_h_mm: Some(80.0),
            flag_cover_page_vspace_top: Some(40.0),
            flag_cover_image_vspace_after: Some(12.0),
            flag_cover_image_title_font: Some("HN".to_string()),
            flag_cover_image_title_size: Some(32.0),
            flag_cover_image_title_scale: Some(1.0),
            flag_cover_text_only_vspace_top: Some(24.0),
            flag_cover_text_only_title_font: Some("HN".to_string()),
            flag_cover_text_only_title_size: Some(48.0),
            flag_cover_text_only_title_scale: Some(1.0),
            flag_cover_text_only_vspace_after: Some(18.0),
            series_order: Some("first_date".to_string()),
            page_vspace_marker: Some("6".to_string()),
            row_start_es_marker: Some("ROW_START_ES".to_string()),
            page_text_format: Some(r#"PAGE_TEXT (HN 10 "{}" 1.0)"#.to_string()),
            page_text_centre_format: Some(r#"PAGE_TEXT_CENTRE (TN 8 "{}" 1.0)"#.to_string()),
            page_text_right_format: Some(r#"PAGE_TEXT_RIGHT (HN 10 "{}" 1.0)"#.to_string()),
            page_text_font: Some("HN".to_string()),
            page_text_size: Some(10.0),
            page_text_vspace: Some(1.0),
            page_text_centre_font: Some("HN".to_string()),
            page_text_centre_size: Some(8.0),
            page_text_centre_vspace: Some(1.0),
            series_page_text_centre_format_enabled: false,
            series_page_text_centre_format: None,
            series_page_text_centre_font: None,
            series_page_text_centre_size: None,
            series_page_text_centre_vspace: None,
            date_page_text_centre_format_enabled: false,
            date_page_text_centre_format: None,
            date_page_text_centre_font: None,
            date_page_text_centre_size: None,
            date_page_text_centre_vspace: None,
            watermark_page_text_centre_format_enabled: false,
            watermark_page_text_centre_format: None,
            watermark_page_text_centre_font: None,
            watermark_page_text_centre_size: None,
            watermark_page_text_centre_vspace: None,
            engraving_page_text_centre_format_enabled: false,
            engraving_page_text_centre_format: None,
            engraving_page_text_centre_font: None,
            engraving_page_text_centre_size: None,
            engraving_page_text_centre_vspace: Some(5.0),
            page_text_right_font: Some("HN".to_string()),
            page_text_right_size: Some(10.0),
            page_text_right_vspace: Some(1.0),
            stamp_heading_font: Some("HN".to_string()),
            stamp_heading_size: Some(6.0),
            stamp_heading_label: Some("auto".to_string()),
            stamp_heading_padding: Some(2.5),
            page_vertical_alignment: Some("center".to_string()),
            page_vertical_equal_spacing: Some(true),
            stamp_caption_max_width_mm: Some(45.0),
            keep_series_together_widen_captions: Some(true),
            stamp_sort_order: Some("year_series_date_catalog".to_string()),
            default_catalog_code: Some("sg".to_string()),
            force_dpi: Some(96.0),
            sizing_mode: Some("fit_box".to_string()),
            show_progress_indicator: Some(true),
            colnect_inbox_path: Some("samples/colnect_inbox".to_string()),
            pdf_renderer: Some("native_pdf".to_string()),
            albumeasy_cli_path: None,
            bootstrap_albums_root_path: None,
            albumeasy_auto_generate_pdf: Some(false),
            albumeasy_pdf_timeout_secs: std::num::NonZeroU32::new(300),
            pdf_dx_logging: Some(false),
            wikipedia_cache_db_path: Some("wikipedia_cache.db".to_string()),
            content_wiki_font: Some("HN".to_string()),
            content_wiki_font_size: Some(12),
            // Prefer automatic estimation by default; allow users to override
            // with explicit caps only when necessary.
            content_wiki_max_lines_per_page: None,
            content_wiki_estimated_chars_per_line: None,
            wikipedia_paragraph_font: Some("HN".to_string()),
            wikipedia_paragraph_font_size: Some(12),
            wikipedia_paragraph_alignment: Some("JUSTIFIED".to_string()),
            wikipedia_paragraph_padding: Some(10.0),
            wikipedia_paragraph_vspace: Some(2.0),
            wikipedia_paragraph_right_padding: Some(10.0),
            wikipedia_pagination_strategy: Some("balanced".to_string()),
            wikipedia_center_content: Some(true),
            wikipedia_pagination_conservative_fraction: Some(0.75),
            wikipedia_section_title_font: Some("HB".to_string()),
            wikipedia_section_title_font_size: Some(14),
            wikipedia_section_title_spacing: Some(2.0),
            wikipedia_use_math_spacing: Some(true),
            // All other fields remain None (not set in defaults)
            ..Default::default()
        }
    }

    /// Effective master toggle for Colnect detail metadata output.
    /// New `[colnect] include_details` takes precedence when present.
    pub fn colnect_details_enabled(&self) -> bool {
        self.colnect
            .as_ref()
            .and_then(|c| c.include_details)
            .unwrap_or(true)
    }

    /// Effective comma-separated Colnect detail fields list.
    /// New `[colnect] detail_fields` takes precedence over legacy
    /// top-level `colnect_detail_fields`.
    pub fn effective_colnect_detail_fields(&self) -> &str {
        self.colnect
            .as_ref()
            .and_then(|c| c.detail_fields.as_deref())
            .or(self.colnect_detail_fields.as_deref())
            .unwrap_or("print_run,themes,designers,printing_type")
    }

    /// Effective enabled Colnect detail fields.
    /// Precedence:
    /// 1) `[colnect.fields]` booleans when at least one key is explicitly set
    ///    (true or false)
    /// 2) `[colnect].detail_fields` comma-separated list
    /// 3) legacy top-level `colnect_detail_fields`
    /// 4) built-in default list
    pub fn effective_colnect_detail_field_set(&self) -> std::collections::HashSet<String> {
        if let Some(fields) = self.colnect.as_ref().and_then(|c| c.fields.as_ref()) {
            let any_set = [
                fields.name,
                fields.catalog_codes,
                fields.country,
                fields.colnect_link,
                fields.issued_on,
                fields.expiry_date,
                fields.width,
                fields.height,
                fields.size,
                fields.themes,
                fields.printing,
                fields.printing_type,
                fields.paper,
                fields.gum,
                fields.designers,
                fields.printers,
                fields.colors,
                fields.watermark,
                fields.format,
                fields.emission,
                fields.perforation,
                fields.face_value,
                fields.currency,
                fields.print_run,
                fields.score,
                fields.accuracy,
                fields.ord_mi,
                fields.ord_sn,
                fields.ord_yt,
                fields.ord_sg,
                fields.parent_item,
                fields.variant,
                fields.overprint_variant,
                fields.list,
                fields.quantity,
                fields.condition,
                fields.public_note,
                fields.private_note,
                fields.description,
            ]
            .iter()
            .any(|v| v.is_some());

            if any_set {
                let mut set = std::collections::HashSet::new();
                if fields.name.unwrap_or(false) {
                    set.insert("name".to_string());
                }
                if fields.catalog_codes.unwrap_or(false) {
                    set.insert("catalog_codes".to_string());
                }
                if fields.country.unwrap_or(false) {
                    set.insert("country".to_string());
                }
                if fields.colnect_link.unwrap_or(false) {
                    set.insert("colnect_link".to_string());
                }
                if fields.issued_on.unwrap_or(false) {
                    set.insert("issued_on".to_string());
                }
                if fields.expiry_date.unwrap_or(false) {
                    set.insert("expiry_date".to_string());
                }
                if fields.width.unwrap_or(false) {
                    set.insert("width".to_string());
                }
                if fields.height.unwrap_or(false) {
                    set.insert("height".to_string());
                }
                if fields.size.unwrap_or(false) {
                    set.insert("size".to_string());
                }
                if fields.themes.unwrap_or(false) {
                    set.insert("themes".to_string());
                }
                if fields.printing.unwrap_or(false) {
                    set.insert("printing".to_string());
                }
                if fields.printing_type.unwrap_or(false) {
                    set.insert("printing_type".to_string());
                }
                if fields.paper.unwrap_or(false) {
                    set.insert("paper".to_string());
                }
                if fields.gum.unwrap_or(false) {
                    set.insert("gum".to_string());
                }
                if fields.designers.unwrap_or(false) {
                    set.insert("designers".to_string());
                }
                if fields.printers.unwrap_or(false) {
                    set.insert("printers".to_string());
                }
                if fields.colors.unwrap_or(false) {
                    set.insert("colors".to_string());
                }
                if fields.watermark.unwrap_or(false) {
                    set.insert("watermark".to_string());
                }
                if fields.format.unwrap_or(false) {
                    set.insert("format".to_string());
                }
                if fields.emission.unwrap_or(false) {
                    set.insert("emission".to_string());
                }
                if fields.perforation.unwrap_or(false) {
                    set.insert("perforation".to_string());
                }
                if fields.face_value.unwrap_or(false) {
                    set.insert("face_value".to_string());
                }
                if fields.currency.unwrap_or(false) {
                    set.insert("currency".to_string());
                }
                if fields.print_run.unwrap_or(false) {
                    set.insert("print_run".to_string());
                }
                if fields.score.unwrap_or(false) {
                    set.insert("score".to_string());
                }
                if fields.accuracy.unwrap_or(false) {
                    set.insert("accuracy".to_string());
                }
                if fields.ord_mi.unwrap_or(false) {
                    set.insert("ord_mi".to_string());
                }
                if fields.ord_sn.unwrap_or(false) {
                    set.insert("ord_sn".to_string());
                }
                if fields.ord_yt.unwrap_or(false) {
                    set.insert("ord_yt".to_string());
                }
                if fields.ord_sg.unwrap_or(false) {
                    set.insert("ord_sg".to_string());
                }
                if fields.parent_item.unwrap_or(false) {
                    set.insert("parent_item".to_string());
                }
                if fields.variant.unwrap_or(false) {
                    set.insert("variant".to_string());
                }
                if fields.overprint_variant.unwrap_or(false) {
                    set.insert("overprint_variant".to_string());
                }
                if fields.list.unwrap_or(false) {
                    set.insert("list".to_string());
                }
                if fields.quantity.unwrap_or(false) {
                    set.insert("quantity".to_string());
                }
                if fields.condition.unwrap_or(false) {
                    set.insert("condition".to_string());
                }
                if fields.public_note.unwrap_or(false) {
                    set.insert("public_note".to_string());
                }
                if fields.private_note.unwrap_or(false) {
                    set.insert("private_note".to_string());
                }
                if fields.description.unwrap_or(false) {
                    set.insert("description".to_string());
                }
                return set;
            }
        }

        self.effective_colnect_detail_fields()
            .split(',')
            .map(|s| s.trim())
            .filter(|s| !s.is_empty())
            .map(|s| s.to_string())
            .collect()
    }

    pub fn review_ui_odd_row_color(&self) -> &str {
        self.review_ui
            .as_ref()
            .and_then(|r| r.odd_row_color.as_deref())
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("#ffffff")
    }

    pub fn review_ui_even_row_color(&self) -> &str {
        self.review_ui
            .as_ref()
            .and_then(|r| r.even_row_color.as_deref())
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("#70c1ff")
    }

    pub fn review_ui_first_column_color(&self) -> &str {
        self.review_ui
            .as_ref()
            .and_then(|r| r.first_column_color.as_deref())
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("#f2f6fb")
    }

    pub fn review_ui_second_column_color(&self) -> &str {
        self.review_ui
            .as_ref()
            .and_then(|r| r.second_column_color.as_deref())
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("#ffffff")
    }

    pub fn review_ui_default_sort_mode(&self) -> String {
        let mode = self
            .review_ui
            .as_ref()
            .and_then(|r| r.default_sort_mode.as_deref())
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("year_series_date_catalog")
            .to_ascii_lowercase();

        match mode.as_str() {
            "year_series_date_catalog" => "year_series_date_catalog".to_string(),
            "catalog" => "catalog".to_string(),
            "year_catalog" => "year_catalog".to_string(),
            "series_catalog" => "series_catalog".to_string(),
            "series_date_catalog" => "series_date_catalog".to_string(),
            "sg" => "catalog".to_string(),
            "year_sg" => "year_catalog".to_string(),
            "series_sg" => "series_catalog".to_string(),
            "series_date_sg" => "series_date_catalog".to_string(),
            "rowid" | "colnect_id" => mode,
            _ => "year_series_date_catalog".to_string(),
        }
    }

    pub fn review_ui_series_default_checked(&self) -> bool {
        self.review_ui
            .as_ref()
            .and_then(|r| r.default_series_checked)
            .unwrap_or(true)
    }

    pub fn review_ui_description_default_checked(&self) -> bool {
        self.review_ui
            .as_ref()
            .and_then(|r| r.default_description_checked)
            .unwrap_or(true)
    }

    pub fn review_ui_watermark_default_checked(&self) -> bool {
        self.review_ui
            .as_ref()
            .and_then(|r| r.default_watermark_checked)
            .unwrap_or(false)
    }

    pub fn review_ui_design_default_checked(&self) -> bool {
        self.review_ui
            .as_ref()
            .and_then(|r| r.default_design_checked)
            .unwrap_or(false)
    }

    pub fn review_ui_engraving_default_checked(&self) -> bool {
        self.review_ui
            .as_ref()
            .and_then(|r| r.default_engraving_checked)
            .unwrap_or(false)
    }

    pub fn review_ui_perforation_default_checked(&self) -> bool {
        self.review_ui
            .as_ref()
            .and_then(|r| r.default_perforation_checked)
            .unwrap_or(false)
    }

    pub fn review_ui_context_default_checked(&self) -> bool {
        self.review_ui
            .as_ref()
            .and_then(|r| r.default_context_checked)
            .unwrap_or(false)
    }

    pub fn review_ui_colnect_links_default_checked(&self) -> bool {
        self.review_ui
            .as_ref()
            .and_then(|r| r.default_colnect_links_checked)
            .unwrap_or(true)
    }

    pub fn review_ui_colnect_image_url_default_checked(&self) -> bool {
        self.review_ui
            .as_ref()
            .and_then(|r| r.default_colnect_image_url_checked)
            .unwrap_or(true)
    }

    pub fn review_ui_colnect_metadata_default_checked(&self) -> bool {
        self.review_ui
            .as_ref()
            .and_then(|r| r.default_colnect_metadata_checked)
            .unwrap_or(true)
    }

    pub fn review_ui_replace_sg_number_default_checked(&self) -> bool {
        self.review_ui
            .as_ref()
            .and_then(|r| r.default_replace_sg_number_checked)
            .unwrap_or(false)
    }

    pub fn review_ui_right_unmatched_only_default_checked(&self) -> bool {
        self.review_ui
            .as_ref()
            .and_then(|r| r.default_right_unmatched_only_checked)
            .unwrap_or(false)
    }

    pub fn review_ui_show_imageless_left_rows_default(&self) -> bool {
        self.review_ui
            .as_ref()
            .and_then(|r| r.default_show_imageless_left_rows)
            .unwrap_or(true)
    }

    pub fn review_ui_catalog_family_options(&self) -> Vec<String> {
        self.review_ui
            .as_ref()
            .and_then(|r| r.catalog_family_options.clone())
            .unwrap_or_default()
    }

    pub fn effective_default_catalog_code(&self) -> String {
        self.default_catalog_code
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(crate::catalog::normalize_catalog_type)
            .unwrap_or_else(|| "sg".to_string())
    }

    pub fn wikipedia_ingest_enabled(&self) -> bool {
        self.wikipedia_ingest_enable.unwrap_or(true)
    }

    pub fn effective_wikipedia_ingest_max_entries(&self) -> usize {
        self.wikipedia_ingest_max_entries.unwrap_or(12)
    }

    pub fn effective_wikipedia_ingest_series_prefix(&self) -> &str {
        self.wikipedia_ingest_series_prefix
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("Wikipedia import")
    }

    pub fn effective_stamp_heading_label(&self) -> String {
        match self
            .stamp_heading_label
            .as_deref()
            .map(str::trim)
            .unwrap_or("auto")
        {
            "" => String::new(),
            label if label.eq_ignore_ascii_case("auto") => {
                crate::catalog::catalog_display_name(&self.effective_default_catalog_code())
                    .to_string()
            }
            label => label.to_string(),
        }
    }

    /// Effective default Colnect inbox path from configuration.
    pub fn effective_colnect_inbox_path(&self) -> Option<&str> {
        self.colnect_inbox_path
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
    }

    /// Effective PDF rendering engine (`native_pdf` by default, or `albumeasy`).
    pub fn effective_pdf_renderer(&self) -> PdfRenderer {
        match self.pdf_renderer.as_deref().map(str::trim) {
            None | Some("") => PdfRenderer::NativePdf,
            Some(raw) => match PdfRenderer::parse(raw) {
                Some(engine) => engine,
                None => {
                    log::warn!(
                        "Unknown runtime.pdf_renderer value '{}'; defaulting to 'native_pdf'",
                        raw
                    );
                    PdfRenderer::NativePdf
                }
            },
        }
    }

    /// True when the built-in native PDF engine is selected.
    pub fn uses_native_pdf(&self) -> bool {
        self.effective_pdf_renderer() == PdfRenderer::NativePdf
    }

    /// Effective AlbumEasy CLI path for post-generation PDF rendering.
    pub fn effective_albumeasy_cli_path(&self) -> Option<&str> {
        self.albumeasy_cli_path
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
    }

    /// Optional persisted Albums root path for Review UI bootstrap.
    pub fn effective_bootstrap_albums_root_path(&self) -> Option<&str> {
        self.bootstrap_albums_root_path
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
    }

    /// True when generated album text should be passed to AlbumEasy CLI (-c)
    /// to produce PDF output automatically.
    pub fn albumeasy_auto_pdf_enabled(&self) -> bool {
        self.albumeasy_auto_generate_pdf.unwrap_or(false)
    }

    /// Maximum PDF discovery wait after the AlbumEasy launcher exits.
    pub fn albumeasy_pdf_timeout_secs(&self) -> u32 {
        self.albumeasy_pdf_timeout_secs
            .map_or(300, |value| value.get())
    }

    /// True when additional PDF generation diagnostics should be emitted.
    pub fn pdf_dx_logging_enabled(&self) -> bool {
        self.pdf_dx_logging.unwrap_or(false)
    }
}
