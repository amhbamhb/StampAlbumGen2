//! Editable AlbumEasy layouts. The command database, not the copied TXT, is authoritative.

mod db;
mod fs_assets;
mod parser;
mod reflow;
mod render;
mod workflow;

use serde::{Deserialize, Serialize};

pub use db::{asset_directory, is_imported, list_albums, load_album};
pub(crate) use render::NATIVE_PDF_RENDERER_MARKER;
pub use workflow::{approve_album, edit_page, export_layout, import_album, inspect, retry_album};
pub(crate) use workflow::{generate_artifacts, generate_artifacts_with_format};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Argument {
    pub value: String,
    pub quoted: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct LayoutCommand {
    pub name: String,
    pub args: Vec<Argument>,
    pub source_line: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct LayoutPage {
    pub index: usize,
    pub commands: Vec<LayoutCommand>,
}

#[derive(Debug, Serialize)]
pub struct Inspection {
    pub files: usize,
    pub bytes: u64,
    pub pages: usize,
    pub placements: usize,
    pub unique_images: usize,
    pub commands: Vec<String>,
    pub warnings: Vec<String>,
    pub errors: Vec<String>,
}

#[derive(Debug, Serialize)]
pub struct AlbumSummary {
    pub name: String,
    pub display_name: String,
    pub status: String,
    pub revision: i64,
}

#[derive(Debug, Serialize)]
pub struct AlbumDetails {
    pub name: String,
    pub display_name: String,
    pub status: String,
    pub revision: i64,
    pub pages: Vec<LayoutPage>,
    pub globals: Vec<LayoutCommand>,
    pub warnings: Vec<String>,
    pub reference_pdf: String,
    pub generated_pdf: String,
    pub message: String,
}

pub(super) type Result<T> = std::result::Result<T, String>;

pub(super) fn err(context: &str, error: impl std::fmt::Display) -> String {
    format!("{context}: {error}")
}

pub(super) fn json<T: Serialize>(value: &T) -> Result<String> {
    serde_json::to_string(value).map_err(|e| err("Encode layout", e))
}
