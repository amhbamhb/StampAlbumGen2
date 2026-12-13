use std::cell::RefCell;
use std::path::PathBuf;

mod first_run;
mod loader;
mod native_pdf_loader;
mod schema;
mod slug_overrides;

// Native-only layout settings are validated by native_pdf::config, not legacy generation.
// Keep their per-key template comments: the config editor displays them as field help.
const EMBEDDED_CONFIG_TEMPLATE: &str = include_str!("../../config_template.toml");
const EMBEDDED_PDF_HELP: &[u8] = include_bytes!("../../StampAlbumGenerator2HelpManual.pdf");

thread_local! {
    static SCOPED_ALBUM_CONFIG_DIR: RefCell<Option<PathBuf>> = const { RefCell::new(None) };
    static SCOPED_STAMP_SORT_ORDER: RefCell<Option<String>> = const { RefCell::new(None) };
}

pub use first_run::{
    embedded_config_template, embedded_pdf_help, ensure_config_and_template_files,
    load_pdf_content_with_fallback, load_template_content_with_fallback,
};
pub use loader::{
    check_config_staleness, create_config_from_template, load_config, load_config_with_override,
    load_effective_config, with_album_config_override, with_album_config_override_async,
    with_sort_order_override, with_sort_order_override_async,
};
pub use native_pdf_loader::load_effective_native_pdf_config;
pub use schema::{
    ColnectConfig, ColnectFieldToggles, Config, EffectiveNativePdfConfig, HeaderFormatting,
    PdfRenderer, ReviewUiConfig, StampworldConfig, UpdatesConfig,
};
pub use slug_overrides::load_slug_overrides;
pub(crate) use slug_overrides::{slug_override_path, try_load_slug_overrides};

#[cfg(test)]
use loader::{deep_merge_toml_values, detect_duplicate_keys};

#[cfg(test)]
mod tests;
