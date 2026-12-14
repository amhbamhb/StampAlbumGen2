//! Native `.stampalbum` document model, command parser, and PDF writer.

mod builder;
mod page_cmds;
mod render;
mod stamp_cmds;

use super::{
    Result,
    colour::NamedColour,
    config::NativePdfConfig,
    document::PageSettings,
    pagination::{NativePageBreak, StampItemPage, StampRowSection},
    stamp_heading::NativeHeadingItem,
    stamp_image::{NativePageBackgroundImage, StampImageRowItem},
    stamp_text::StampTextPolicy,
};
use builder::NativeAlbumBuilder;
use std::{fs, path::Path};

/// A parsed native album. Settings and asset paths come only from the file.
#[derive(Debug)]
pub struct NativeAlbum {
    pub(super) page_settings: PageSettings,
    pub(super) stamp_text_policy: StampTextPolicy,
    pub(super) frame_width_mm: f64,
    pub(super) frame_colour: NamedColour,
    pub(super) page_background: Option<NativePageBackgroundImage>,
    pub(super) items: Vec<StampImageRowItem>,
    pub(super) sections: Vec<StampRowSection>,
    pub(super) page_breaks: Vec<NativePageBreak>,
    pub(super) numbering_section_starts: Vec<usize>,
    pub(super) headings: Vec<NativeHeadingItem>,
}

impl NativeAlbum {
    /// Loads a `.stampalbum` document and resolves its assets relative to the file.
    pub fn load(path: &Path) -> Result<Self> {
        if path.extension().and_then(|value| value.to_str()) != Some("stampalbum") {
            return Err(format!(
                "Native album file must use the .stampalbum extension: {}",
                path.display()
            ));
        }
        let source = fs::read_to_string(path)
            .map_err(|error| format!("Cannot read native album {}: {error}", path.display()))?;
        let base = path.parent().unwrap_or_else(|| Path::new(""));
        Self::parse(&source, base)
            .map_err(|error| format!("Native album {}: {error}", path.display()))
    }

    /// Parses the version-1 command text; relative image paths use `asset_root`.
    pub fn parse(source: &str, asset_root: &Path) -> Result<Self> {
        let mut builder = NativeAlbumBuilder::new(asset_root);
        builder.parse_source(source)?;
        builder.finish()
    }

    /// Generates a native PDF directly without launching AlbumEasy or exporting TXT.
    pub fn write_pdf(&self, output: &Path) -> Result<Vec<StampItemPage>> {
        self.write_pdf_with_numbering(None, None, output)
    }

    /// Generates a native PDF using explicitly supplied TOML layout policies.
    pub fn write_pdf_with_config(
        &self,
        config: &NativePdfConfig,
        output: &Path,
    ) -> Result<Vec<StampItemPage>> {
        self.write_pdf_with_numbering(
            config.footer_numbering,
            config.stamp_image_side_labels,
            output,
        )
    }
}

#[cfg(test)]
mod tests;
