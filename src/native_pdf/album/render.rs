//! Pagination, side-label wrapping, numbering pass, and PDF output for `NativeAlbum`.

use super::NativeAlbum;
use crate::native_pdf::{
    Result,
    config::{NativeFooterNumberingConfig, NativePageNumberingScope, StampImageSideLabelConfig},
    numbering_pass::apply_footer_numbering,
    pagination::{StampItemPage, paginate_stamp_sections_with_page_breaks},
    renderer,
    stamp_heading::{self, VerticalAlignment},
    stamp_image::StampImageRowItem,
    text::MeasuredText,
};
use std::path::Path;

impl NativeAlbum {
    pub(super) fn write_pdf_with_numbering(
        &self,
        numbering: Option<NativeFooterNumberingConfig>,
        side_label_config: Option<StampImageSideLabelConfig>,
        output: &Path,
    ) -> Result<Vec<StampItemPage>> {
        let numbering = numbering.filter(|policy| policy.enabled);
        match (self.numbering_section_starts.is_empty(), numbering) {
            (false, Some(policy)) if policy.scope == NativePageNumberingScope::Section => {}
            (false, _) => {
                return Err("NATIVE_PAGE_NUMBER_SECTION requires enabled native_pdf.footer_number.scope = \"section\"".into());
            }
            (true, Some(policy)) if policy.scope == NativePageNumberingScope::Section => {}
            _ => {}
        }
        if numbering.is_some() && !self.page_settings.has_footer_number() {
            return Err(
                "Native footer numbering configuration requires NATIVE_PAGE_FOOTER_NUMBER".into(),
            );
        }

        let mut items = self.items.clone();
        resolve_side_labels(&mut items, side_label_config)?;

        let mut page_settings = self.page_settings.clone();
        if numbering.is_some() {
            page_settings.enable_native_numbering_tokens();
        }
        let mut pages = if self.headings.iter().any(|item| {
            item.heading.is_some()
                || item.footer_text.is_some()
                || item.vertical != VerticalAlignment::Top
        }) || items.iter().any(|item| {
            item.labels
                .as_ref()
                .is_some_and(|labels| labels.left.is_some() || labels.right.is_some())
        }) {
            stamp_heading::paginate_native_with_page_breaks(
                &page_settings,
                &items,
                &self.headings,
                &self.sections,
                &self.stamp_text_policy,
                &self.page_breaks,
            )?
        } else {
            let stamps = self
                .items
                .iter()
                .map(|item| item.stamp.clone())
                .collect::<Vec<_>>();
            paginate_stamp_sections_with_page_breaks(
                &page_settings,
                &stamps,
                &self.sections,
                &self.stamp_text_policy,
                page_settings.capture_generation_date(),
                &self.page_breaks,
            )?
        };
        if let Some(policy) = numbering {
            apply_footer_numbering(
                &page_settings,
                &mut pages,
                &self.numbering_section_starts,
                policy,
            )?;
        }
        renderer::write_native_heading_album_pdf(
            &page_settings,
            &items,
            pages,
            (self.frame_width_mm, self.frame_colour),
            self.page_background.as_ref(),
            output,
        )
    }
}

fn resolve_side_labels(
    items: &mut [StampImageRowItem],
    side_label_config: Option<StampImageSideLabelConfig>,
) -> Result<()> {
    for (index, item) in items.iter_mut().enumerate() {
        let Some(labels) = item.labels.as_mut() else {
            continue;
        };
        if labels.left.is_none() && labels.right.is_none() {
            continue;
        }
        let config = side_label_config.ok_or(
            "NATIVE_STAMP_IMAGE_SIDE_LABEL requires native_pdf.stamp_image_side_labels in the supplied TOML config",
        )?;
        let (wrap_width_mm, max_lines) = config.resolve(labels.wrap_width_mm, labels.max_lines)?;
        for (side, label) in [
            ("left", labels.left.as_mut()),
            ("right", labels.right.as_mut()),
        ] {
            let Some(label) = label else {
                continue;
            };
            let size_pt = config.resolve_font_size(label.size_pt)?;
            label.size_pt = Some(size_pt);
            let measured =
                MeasuredText::new(&label.font, size_pt, &label.text).map_err(|error| {
                    format!(
                        "Side label for native stamp {} ({side}): {error}",
                        index + 1
                    )
                })?;
            let wrapped = measured.wrapped_to_width(wrap_width_mm).map_err(|error| {
                format!(
                    "Side label for native stamp {} ({side}): {error}",
                    index + 1
                )
            })?;
            if wrapped.lines.len() > max_lines {
                return Err(format!(
                    "Side label for native stamp {} ({side}) uses {} lines; configured limit is {max_lines}",
                    index + 1,
                    wrapped.lines.len()
                ));
            }
            label.text = wrapped
                .lines
                .iter()
                .map(|line| line.text.as_str())
                .collect::<Vec<_>>()
                .join("\n");
        }
        labels.wrap_width_mm = Some(wrap_width_mm);
        labels.max_lines = Some(max_lines);
    }
    Ok(())
}
