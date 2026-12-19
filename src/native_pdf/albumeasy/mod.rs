//! Standalone, bounded AlbumEasy compatibility input for the native renderer.

use super::{Result, renderer::write_imported_album_pdf};
use std::{fs, path::Path};

mod convert;
mod export_txt;
mod interpreter;
mod parser;
mod row_layout;

pub use convert::{
    ConversionChange, ConversionIssue, StampAlbumConversionReport, UnsupportedCommand,
    commented_test_source, convert_txt_str_to_stampalbum, convert_txt_to_stampalbum,
    resolve_source_line_for_converted_error, suggest_for_unsupported_command,
    suggest_for_validation_error,
};
pub use export_txt::{
    EXPORTED_TXT_MARKER, TxtExportReport, export_stampalbum_to_txt, is_exported_legacy_txt_file,
};

/// Returns `true` when `cmd_name` is supported by the Native PDF AlbumEasy/StampAlbum parser.
pub fn is_supported_command(cmd_name: &str) -> bool {
    parser::supported(&cmd_name.trim().to_ascii_uppercase())
}

#[cfg(test)]
#[allow(unused_imports)]
use super::{
    colour::NamedColour,
    document::Bounds,
    lexer::parse_command,
    renderer::ImportedPdfPage,
    stamp_image::{ImageAspectRatio, ImagePaddingUnit},
    text::MeasuredText,
};
#[cfg(test)]
#[allow(unused_imports)]
use interpreter::build_pages_with_config;
#[cfg(test)]
#[allow(unused_imports)]
use parser::{command, expand_group_line, input_commands, text};
#[cfg(test)]
#[allow(unused_imports)]
use row_layout::{StampImageOverload, position_inside_text, stamp_image_overload};

/// Generates a PDF without invoking AlbumEasy. Unsupported commands are errors;
/// comments must be applied explicitly to a separate test copy beforehand.
pub fn render_file(input: &Path, output: &Path) -> Result<usize> {
    render_file_with_config(input, output, None)
}

/// Generates a PDF with the native renderer, optionally overlaying all enabled
/// `[native_pdf.*]` settings from the active `config.toml`.
pub fn render_file_with_config(
    input: &Path,
    output: &Path,
    native_cfg: Option<&crate::config::EffectiveNativePdfConfig>,
) -> Result<usize> {
    if !matches!(
        input.extension().and_then(|e| e.to_str()),
        Some("txt" | "stampalbum")
    ) {
        return Err("AlbumEasy input must use .txt or .stampalbum".into());
    }
    let source =
        fs::read_to_string(input).map_err(|e| format!("Cannot read {}: {e}", input.display()))?;
    render_with_config(
        &source,
        input.parent().unwrap_or_else(|| Path::new("")),
        output,
        native_cfg,
    )
}

/// Dry-run parse and layout validation of an album `.txt` or `.stampalbum` file
/// without writing a PDF. Returns the validated page count on success.
pub fn validate_file_with_config(
    input: &Path,
    native_cfg: Option<&crate::config::EffectiveNativePdfConfig>,
) -> Result<usize> {
    if !matches!(
        input.extension().and_then(|e| e.to_str()),
        Some("txt" | "stampalbum")
    ) {
        return Err("AlbumEasy input must use .txt or .stampalbum".into());
    }
    let source =
        fs::read_to_string(input).map_err(|e| format!("Cannot read {}: {e}", input.display()))?;
    validate_with_config(
        &source,
        input.parent().unwrap_or_else(|| Path::new("")),
        native_cfg,
    )
}

/// Dry-run parse and layout validation of album source text without writing a PDF.
pub fn validate_with_config(
    source: &str,
    assets: &Path,
    native_cfg: Option<&crate::config::EffectiveNativePdfConfig>,
) -> Result<usize> {
    build_or_render_with_config(source, assets, None, native_cfg)
}

pub fn render(source: &str, assets: &Path, output: &Path) -> Result<usize> {
    render_with_config(source, assets, output, None)
}

pub fn render_with_config(
    source: &str,
    assets: &Path,
    output: &Path,
    native_cfg: Option<&crate::config::EffectiveNativePdfConfig>,
) -> Result<usize> {
    build_or_render_with_config(source, assets, Some(output), native_cfg)
}

fn build_or_render_with_config(
    source: &str,
    assets: &Path,
    output: Option<&Path>,
    native_cfg: Option<&crate::config::EffectiveNativePdfConfig>,
) -> Result<usize> {
    let t_total = std::time::Instant::now();
    let t_parse = std::time::Instant::now();
    let (settings, pages) = interpreter::build_pages_with_config(source, assets, native_cfg)?;
    let parse_layout_ms = t_parse.elapsed().as_millis();
    let count = pages.len();
    let write_pdf_ms = if let Some(output_path) = output {
        let t_write = std::time::Instant::now();
        write_imported_album_pdf(&settings, pages, output_path)?;
        t_write.elapsed().as_millis()
    } else {
        0
    };
    let mode = if output.is_some() {
        "render"
    } else {
        "validate"
    };
    log::info!(
        "[PDF][Timing] native_pdf mode={mode} total={}ms (parse_layout={parse_layout_ms}ms, write_pdf={write_pdf_ms}ms, pages={count})",
        t_total.elapsed().as_millis()
    );
    Ok(count)
}

#[cfg(test)]
mod tests;
