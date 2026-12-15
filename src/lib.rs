pub mod catalog;
pub mod cli;
pub mod colnect;
pub mod config;
pub mod data_sources;
pub mod external_album;
pub mod flagdb;
pub mod modes;
pub mod native_pdf;
pub mod progress;
pub mod review_ui;
pub mod runtime_defaults;
pub mod setup;
pub mod updater;
pub mod validation;
pub mod wikipedia;
pub use crate::config::{Config, HeaderFormatting, load_slug_overrides};
// Main library file for StampAlbumGen2
// External crates

// Image and font handling

// HTML parsing and HTTP requests

// Add more modules as needed

pub mod album_globals;
pub mod album_utils;
pub mod commands_file_generator;
pub mod file_utils;
pub mod image_utils;
pub mod placeholder_image;
pub mod stampworld;
pub mod time_utils;
pub mod types;
pub mod us1847;

// db utilities refactored into modular structure
pub mod db_utils;
pub use db_utils::{
    insert_stamp, insert_stamp_placeholder, migrate_fix_block_metadata, migrate_stamps_table,
};

pub mod image_downloader;
pub mod sample_images;

// Re-export commonly used functions and types
// Re-export album generation wrapper
pub use album_globals::generate_album_output;
pub use album_utils::*;
pub use config::load_effective_config;
pub use file_utils::*;
pub use types::{ImageStatus, OSType, SeriesInfo};

// Re-export selected DB helpers for convenience tests and external callers
