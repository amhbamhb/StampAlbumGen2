//! Post-pagination footer numbering pass for native `.stampalbum` documents.

use super::{
    Result,
    config::{NativeFooterNumberingConfig, NativePageNumberingScope},
    document::{Bounds, PageSettings},
    numbering::NumberingContext,
    pagination::StampItemPage,
};

/// Resolves document-wide or per-section footer numbering tokens across paginated pages
/// and verifies that numbering expansion does not alter content bounds.
pub(super) fn apply_footer_numbering(
    settings: &PageSettings,
    pages: &mut [StampItemPage],
    section_starts: &[usize],
    policy: NativeFooterNumberingConfig,
) -> Result<()> {
    let document_pages = pages.len();
    if document_pages == 0 {
        return Err("Native page numbering requires at least one rendered page".into());
    }

    let mut page_sections = Vec::with_capacity(document_pages);
    let mut current_section = 0usize;
    for page in pages.iter() {
        if let Some(first_item) = page.items.iter().map(|item| item.source_index).min() {
            current_section = section_starts.partition_point(|start| *start <= first_item);
        }
        page_sections.push(current_section);
    }

    let mut section_pages = vec![0usize; section_starts.len() + 1];
    for section in &page_sections {
        section_pages[*section] = section_pages[*section]
            .checked_add(1)
            .ok_or("Native numbering section page count overflow")?;
    }

    let generation_date = settings.capture_generation_date();
    let mut section_ordinals = vec![0usize; section_pages.len()];
    for (index, (page, section)) in pages.iter_mut().zip(page_sections).enumerate() {
        let ordinal = section_ordinals[section]
            .checked_add(1)
            .ok_or("Native numbering section ordinal overflow")?;
        section_ordinals[section] = ordinal;
        let section_scope = policy.scope == NativePageNumberingScope::Section;
        let context = NumberingContext {
            section_ordinal: if section_scope { ordinal } else { index + 1 },
            section_pages: if section_scope {
                section_pages[section]
            } else {
                document_pages
            },
            document_pages,
            start: if section_scope {
                policy.section_start
            } else {
                None
            },
        };
        let mut page_settings = settings.clone();
        page_settings.set_page_spacing(page.layout.spacing_override);
        let layout = page_settings
            .resolve_with_numbering_context(index + 1, document_pages, generation_date, context)
            .map_err(|error| format!("Native PDF page {}: {error}", index + 1))?;
        if !same_bounds(layout.content_bounds, page.layout.content_bounds) {
            return Err(format!(
                "Native PDF page {}: section numbering changed content bounds after pagination",
                index + 1
            ));
        }
        page.layout = layout;
    }
    Ok(())
}

fn same_bounds(left: Bounds, right: Bounds) -> bool {
    [
        (left.left, right.left),
        (left.bottom, right.bottom),
        (left.right, right.right),
        (left.top, right.top),
    ]
    .iter()
    .all(|(left, right)| (left - right).abs() <= 1e-9)
}
