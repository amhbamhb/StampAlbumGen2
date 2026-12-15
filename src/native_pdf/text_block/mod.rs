//! Unified Native PDF rich text block engine (`NATIVE_TEXT_BLOCK_START/END`)
//! and shared justified/auto-paginating paragraph layout for `PAGE_TEXT_PARAGRAPH_START`.

mod markdown;
mod metrics;
mod options;
mod paginate;
mod render;
mod wrap;

pub use markdown::{InlineSpan, TextBlockItem, parse_body, parse_inline_spans};
pub use options::{
    ColumnFlow, RenderedPageSlice, TextBlockAlign, TextBlockFormat, TextBlockLayout,
    TextBlockStyle, parse_header_options, sanitize_for_winansi_text,
};
pub use paginate::{layout_legacy_paragraph, layout_text_block};

#[cfg(test)]
use super::{Result, text::PositionedTextLine};

#[cfg(test)]
mod tests;
