#[allow(unused_imports)]
use super::super::{
    Result,
    colour::NamedColour,
    commands::{
        colour::colour_album_border::AlbumBorderColour,
        page::{
            album_pages_border::PageBorder,
            album_pages_footer::AlbumPagesFooter,
            album_pages_footer_number::AlbumPagesFooterNumber,
            album_pages_footer_pad::FooterPadding,
            album_pages_header::{AlbumPagesHeader, HeaderPosition},
            album_pages_header_number::AlbumPagesHeaderNumber,
            album_pages_header_pad::HeaderPadding,
            album_pages_margin_txt::{
                AlbumPagesMarginText, MarginAlignment, MarginDirection, MarginPosition,
            },
            album_pages_margins::Margins,
            album_pages_marginse::EvenMargins,
            album_pages_size::PageSize,
            album_pages_spacing::Spacing,
            album_pages_title::AlbumPagesTitle,
        },
    },
    document::{Bounds, PageSettings},
    lexer::{
        Argument, integer, number, parse_command, restore_stamp_settings, save_stamp_settings,
        strip_comment,
    },
    renderer::{ImportedPdfPage, write_imported_album_pdf},
    stamp_heading::{self, HeadingMode, HeadingRowItem, StampHeading, VerticalAlignment},
    stamp_image::{
        ImageAspectRatio, ImagePaddingUnit, StampImageLabels, StampImageOptions,
        StampImageSettings, StampSideLabelSettings, StampTextSettings,
    },
    stamp_inner_border::{BorderStyleState, InnerBorderPaths, InnerBorderStyle, StampInnerBorder},
    stamp_rows::RowAlignment,
    stamp_shape::StampShapeSpec,
    stamp_style::{
        NATIVE_STAMP_PHYSICAL_DIMS_MARKER, NATIVE_STAMP_STYLE_MARKER, StampNativeStyle,
        parse_physical_dims_marker,
    },
    stamp_text::{
        FooterTextAlignment, FooterTextSide, PositionedStampText, StampTextPolicy,
        position_footer_caption,
    },
    text::{MeasuredText, PositionedTextLine},
    units::mm_to_points,
};
use super::parser::{Command, count, n, text};
use std::path::PathBuf;

pub(super) struct StampImageOverload {
    pub(super) no_frame: bool,
    pub(super) inside_text: Option<String>,
    pub(super) image_horizontal_offset_mm: f64,
    pub(super) image_vertical_offset_mm: f64,
    pub(super) text_horizontal_offset_mm: f64,
    pub(super) text_vertical_offset_mm: f64,
}

pub(super) fn stamp_image_overload(c: &Command) -> Result<StampImageOverload> {
    let (combined, no_frame, horizontal_offsets) = match c.args.len() {
        6 => (false, false, false),
        7 => (false, true, false),
        9 => (true, false, false),
        10 => (true, true, false),
        11 => (true, false, true),
        12 => (true, true, true),
        _ => {
            return Err(
                "STAMP_ADD_IMG expects the basic form or a documented combined overload".into(),
            );
        }
    };
    if no_frame {
        let index = c.args.len() - 1;
        if c.args[index].quoted || c.args[index].value != "NO_FRAME" {
            return Err("Optional STAMP_ADD_IMG suffix must be unquoted NO_FRAME".into());
        }
    }
    if !combined {
        return Ok(StampImageOverload {
            no_frame,
            inside_text: None,
            image_horizontal_offset_mm: 0.0,
            image_vertical_offset_mm: 0.0,
            text_horizontal_offset_mm: 0.0,
            text_vertical_offset_mm: 0.0,
        });
    }
    let inside_text = text(c, 6)?.to_string();
    let image_vertical_offset_mm = n(c, 7)?;
    let text_vertical_offset_mm = n(c, 8)?;
    let (image_horizontal_offset_mm, text_horizontal_offset_mm) = if horizontal_offsets {
        (n(c, 9)?, n(c, 10)?)
    } else {
        (0.0, 0.0)
    };
    Ok(StampImageOverload {
        no_frame,
        inside_text: Some(inside_text),
        image_horizontal_offset_mm,
        image_vertical_offset_mm,
        text_horizontal_offset_mm,
        text_vertical_offset_mm,
    })
}

pub(super) struct Item {
    pub(super) width: f64,
    pub(super) height: f64,
    pub(super) image: Option<PathBuf>,
    pub(super) options: StampImageOptions,
    pub(super) captions: Vec<Option<MeasuredText>>,
    pub(super) raw_captions: Vec<Option<MeasuredText>>,
    pub(super) policy_wrap_width_mm: Option<f64>,
    pub(super) footer_alignment: FooterTextAlignment,
    pub(super) footer_padding_mm: f64,
    pub(super) heading: Option<StampHeading>,
    pub(super) raw_heading: Option<MeasuredText>,
    pub(super) frame: bool,
    pub(super) outer_style: BorderStyleState,
    pub(super) background: Option<NamedColour>,
    pub(super) border_colour: NamedColour,
    pub(super) text_colour: NamedColour,
    pub(super) inner_border: Option<StampInnerBorder>,
    pub(super) inside_text: Option<MeasuredText>,
    pub(super) inside_text_colour: Option<NamedColour>,
    pub(super) center_inside_text_vertically: bool,
    pub(super) image_horizontal_offset_mm: f64,
    pub(super) image_vertical_offset_mm: f64,
    pub(super) text_horizontal_offset_mm: f64,
    pub(super) text_vertical_offset_mm: f64,
    pub(super) labels: Option<StampImageLabels>,
    pub(super) auto_expand: bool,
    pub(super) shape: StampShapeSpec,
}

fn height(t: &MeasuredText) -> f64 {
    t.ascent_mm + t.descent_mm + (t.lines.len() - 1) as f64 * t.line_advance_mm
}

pub(super) fn positioned(
    t: MeasuredText,
    left: f64,
    top: f64,
    width: f64,
    align: usize,
    colour: NamedColour,
) -> PositionedStampText {
    let lines = t
        .lines
        .iter()
        .enumerate()
        .map(|(index, line)| PositionedTextLine {
            text: line.text.clone(),
            left_mm: match align {
                0 => left,
                2 => left + width - line.width_mm,
                _ => left + (width - line.width_mm) / 2.0,
            },
            baseline_mm: top - t.ascent_mm - index as f64 * t.line_advance_mm,
            width_mm: line.width_mm,
        })
        .collect();
    let bounds = Bounds {
        left,
        right: left + width,
        top,
        bottom: top - height(&t),
    };
    PositionedStampText {
        measured: t,
        colour,
        lines,
        bounds,
    }
}

pub(super) fn position_inside_text(
    measured: MeasuredText,
    frame: Bounds,
    horizontal_offset_mm: f64,
    vertical_offset_mm: f64,
    colour: NamedColour,
) -> Result<PositionedStampText> {
    let first = measured
        .lines
        .first()
        .ok_or("Inside text has no measured lines")?;
    let text_height = height(&measured);
    let centre_x = (frame.left + frame.right) / 2.0 + horizontal_offset_mm;
    let top = frame.top - vertical_offset_mm;
    let first_left = centre_x - first.width_mm / 2.0;
    let align_subsequent_to_first = horizontal_offset_mm != 0.0;
    let lines = measured
        .lines
        .iter()
        .enumerate()
        .map(|(index, line)| PositionedTextLine {
            text: line.text.clone(),
            left_mm: if align_subsequent_to_first {
                first_left
            } else {
                centre_x - line.width_mm / 2.0
            },
            baseline_mm: top - measured.ascent_mm - index as f64 * measured.line_advance_mm,
            width_mm: line.width_mm,
        })
        .collect::<Vec<_>>();
    let left = lines
        .iter()
        .map(|line| line.left_mm)
        .fold(f64::INFINITY, f64::min);
    let right = lines
        .iter()
        .map(|line| line.left_mm + line.width_mm)
        .fold(f64::NEG_INFINITY, f64::max);
    let bottom = top - text_height;
    if ![left, right, bottom, top]
        .iter()
        .all(|value| value.is_finite() && mm_to_points(*value).is_finite())
        || lines.iter().any(|line| {
            !line.baseline_mm.is_finite()
                || !mm_to_points(line.baseline_mm).is_finite()
                || !line.width_mm.is_finite()
                || !mm_to_points(line.width_mm).is_finite()
        })
    {
        return Err("STAMP_ADD_IMG inside-text offsets exceed native PDF coordinates".into());
    }
    Ok(PositionedStampText {
        measured,
        colour,
        lines,
        bounds: Bounds {
            left,
            right,
            bottom,
            top,
        },
    })
}

#[derive(Clone, Copy, Debug)]
pub(super) enum RowMode {
    EqualSpace,
    FixedSpace(f64),
    Justified,
}

pub(super) struct Row {
    pub(super) font: String,
    pub(super) size: f64,
    pub(super) border: f64,
    pub(super) mode: RowMode,
    pub(super) alignment: RowAlignment,
    pub(super) items: Vec<Item>,
    pub(super) vertical: VerticalAlignment,
}

fn estimate_side_label_reserve_mm(
    opt: Option<&StampSideLabelSettings>,
    wrap_width_mm: Option<f64>,
    page_w: f64,
) -> f64 {
    let Some(side) = opt else {
        return 0.0;
    };
    let side_gap = super::super::stamp_image::STAMP_IMAGE_LABEL_GAP_MM;
    let cap_w = wrap_width_mm.unwrap_or(28.0).min(page_w * 0.28).max(4.0);
    let measured_w = MeasuredText::new(&side.font, side.size_pt.unwrap_or(6.0), &side.text)
        .map(|m| m.lines.iter().map(|l| l.width_mm).fold(0.0, f64::max))
        .unwrap_or(cap_w);
    measured_w.min(cap_w) + side_gap + 1.0
}

/// Evaluates each stamp in `row` as a self-contained assembled unit (physical stamp
/// image + inside Above/Below labels + inner border/padding + outside Left/Right side
/// labels + heading + caption). Whenever a stamp's inside labels exceed its standard
/// box OR `item.auto_expand` is explicitly enabled, the box automatically expands up
/// to the usable page frame while keeping the stamp image at its true physical size.
///
/// Returns a per-item boolean vector indicating which items were assembled/expanded.
fn assemble_row_items(
    row: &mut Row,
    page_layout: &super::super::document::PageLayout,
    current_top: f64,
    page_has_frames: bool,
) -> Vec<bool> {
    let page_w = page_layout.content_bounds.right - page_layout.content_bounds.left;
    let page_h = page_layout.content_bounds.top - page_layout.content_bounds.bottom;
    let remaining_h = (current_top - page_layout.content_bounds.bottom).max(0.0);
    // When this row is the very first stamp row on a page (only a compact title/series
    // header above it), fit oversized vertical frames into the remaining height so we
    // never leave an orphaned header-only page before an overflow page.
    let vertical_budget_h = if !page_has_frames && remaining_h >= page_h * 0.72 {
        remaining_h
    } else {
        page_h
    };
    let side_gap = super::super::stamp_image::STAMP_IMAGE_LABEL_GAP_MM;
    let mut expanded = vec![false; row.items.len()];

    let row_max_above = row
        .items
        .iter()
        .filter_map(|item| item.heading.as_ref())
        .map(|h| {
            h.measured.ascent_mm
                + h.measured.lines.len().saturating_sub(1) as f64 * h.measured.line_advance_mm
                + h.gap_mm
        })
        .fold(0.0, f64::max);

    for (idx, item) in row.items.iter_mut().enumerate() {
        let has_inside_labels = item
            .labels
            .as_ref()
            .is_some_and(|l| l.above.is_some() || l.below.is_some());
        let heading_above = item
            .heading
            .as_ref()
            .map(|h| {
                h.measured.ascent_mm
                    + h.measured.lines.len().saturating_sub(1) as f64 * h.measured.line_advance_mm
                    + h.gap_mm
            })
            .unwrap_or(0.0);
        let shared_heading_above = match item.heading.as_ref() {
            Some(h) if h.mode == HeadingMode::Local => heading_above,
            _ => row_max_above,
        };
        let caption_below = item
            .captions
            .iter()
            .flatten()
            .map(|caption| (height(caption) + 0.5 + item.footer_padding_mm).max(0.0))
            .fold(0.0, f64::max);
        let is_rotated =
            super::super::stamp_style::normalize_rotation_deg(item.options.rotation_deg).is_some();
        let rotated_exceeds_page = is_rotated
            && ((shared_heading_above + item.height + caption_below) > vertical_budget_h - 0.5
                || item.width > page_w - 0.5);
        if !item.auto_expand && !has_inside_labels && !rotated_exceeds_page {
            continue;
        }

        let orig_w = item.width;
        let orig_h = item.height;
        let inner_edge_inset = item
            .inner_border
            .and_then(|inner| inner.inner_edge_inset_mm(row.border))
            .unwrap_or(0.0);
        let (opt_pad_h, opt_pad_v) = match item.options.padding_unit {
            ImagePaddingUnit::Millimetres => (
                item.options.padding_horizontal,
                item.options.padding_vertical,
            ),
            ImagePaddingUnit::Percent => (
                orig_w * item.options.padding_horizontal / 100.0,
                orig_h * item.options.padding_vertical / 100.0,
            ),
        };
        let cap_w = (orig_w - 2.0 * opt_pad_h).max(5.0);
        let cap_h = (orig_h - 2.0 * opt_pad_v).max(5.0);

        let inner_inset = if inner_edge_inset > 0.0 {
            inner_edge_inset + 0.4
        } else {
            0.0
        };
        let label_inset_h = inner_inset.max(opt_pad_h.min(0.7));
        let label_inset_v = inner_inset.max(opt_pad_v.min(0.7));

        let orig_slot_w = (orig_w - 2.0 * label_inset_h).max(2.0);
        let mut orig_above_reserve = 0.0_f64;
        let mut orig_below_reserve = 0.0_f64;
        if let Some(labels) = item.labels.as_ref() {
            if let Some(above) = labels.above.as_ref()
                && let Ok(m) = super::super::stamp_image::measure_wrapped_label(above, orig_slot_w)
            {
                orig_above_reserve =
                    super::super::stamp_image::measured_text_height_mm(&m) + side_gap;
            }
            if let Some(below) = labels.below.as_ref()
                && let Ok(m) = super::super::stamp_image::measure_wrapped_label(below, orig_slot_w)
            {
                orig_below_reserve =
                    super::super::stamp_image::measured_text_height_mm(&m) + side_gap;
            }
        }

        let inner_avail_h = (orig_h - 2.0 * label_inset_v).max(0.0);
        let min_preserved_img_h = if item.image.is_some() {
            (cap_h * 0.65).max(6.0).min(inner_avail_h)
        } else {
            0.0
        };
        let total_orig_reserve = orig_above_reserve + orig_below_reserve;
        let inside_labels_need_expand = total_orig_reserve > 0.0
            && total_orig_reserve > (inner_avail_h - min_preserved_img_h).max(0.0) + 1e-6;

        if !item.auto_expand && !inside_labels_need_expand && !rotated_exceeds_page {
            continue;
        }

        let (left_reserve, right_reserve) = if let Some(labels) = item.labels.as_ref() {
            let l =
                estimate_side_label_reserve_mm(labels.left.as_ref(), labels.wrap_width_mm, page_w);
            let r =
                estimate_side_label_reserve_mm(labels.right.as_ref(), labels.wrap_width_mm, page_w);
            let max_sides = (page_w - orig_w.min(page_w)).max(0.0);
            if l + r > max_sides && (l + r) > 1e-6 {
                let s = max_sides / (l + r);
                (l * s, r * s)
            } else {
                (l, r)
            }
        } else {
            (0.0, 0.0)
        };
        let max_box_w = (page_w - left_reserve - right_reserve)
            .max(orig_w.min(page_w))
            .min(page_w);

        let mut natural_label_w = 0.0_f64;
        if let Some(labels) = item.labels.as_ref() {
            for opt in [labels.above.as_ref(), labels.below.as_ref()]
                .into_iter()
                .flatten()
            {
                if let Ok(m) = MeasuredText::new(&opt.font, opt.size_pt, &opt.text) {
                    let mw = m.lines.iter().map(|l| l.width_mm).fold(0.0, f64::max);
                    natural_label_w = natural_label_w.max(mw);
                }
            }
        }
        let target_w = if natural_label_w > orig_w - 2.0 * label_inset_h {
            (natural_label_w + 2.0 * label_inset_h + 2.0).clamp(orig_w.min(max_box_w), max_box_w)
        } else {
            orig_w.min(max_box_w)
        };

        let slot_w = (target_w - 2.0 * label_inset_h).max(2.0);
        let mut above_reserve = 0.0_f64;
        let mut below_reserve = 0.0_f64;
        if let Some(labels) = item.labels.as_ref() {
            if let Some(above) = labels.above.as_ref()
                && let Ok(m) = super::super::stamp_image::measure_wrapped_label(above, slot_w)
            {
                above_reserve = super::super::stamp_image::measured_text_height_mm(&m) + side_gap;
            }
            if let Some(below) = labels.below.as_ref()
                && let Ok(m) = super::super::stamp_image::measure_wrapped_label(below, slot_w)
            {
                below_reserve = super::super::stamp_image::measured_text_height_mm(&m) + side_gap;
            }
        }

        let min_for_labels = if !has_inside_labels {
            0.0
        } else if item.image.is_some() {
            cap_h + 2.0 * label_inset_v + above_reserve + below_reserve + 2.0
        } else {
            2.0 * label_inset_v + above_reserve + below_reserve + 4.0
        };
        // Never allow the frame height plus its heading and caption to exceed the usable
        // vertical page budget (fixes tall rotated panes and large box_size_adjust deltas).
        let max_box_h = (vertical_budget_h - heading_above - caption_below - 2.0).max(16.0);
        let mut final_w = target_w;
        let mut final_h = orig_h.max(min_for_labels).min(max_box_h);
        let mut final_cap_w = cap_w;
        let mut final_cap_h = cap_h;
        if !has_inside_labels && orig_w > 0.0 && orig_h > 0.0 {
            let scale_w = max_box_w / orig_w;
            let scale_h = max_box_h / orig_h;
            let scale = scale_w.min(scale_h).min(1.0);
            if scale < 1.0 - 1e-4 {
                final_w = (orig_w * scale).max(1.0).min(max_box_w);
                final_h = (orig_h * scale).max(1.0).min(max_box_h);
                let (eff_pad_h, eff_pad_v) = match item.options.padding_unit {
                    ImagePaddingUnit::Millimetres => (
                        item.options.padding_horizontal,
                        item.options.padding_vertical,
                    ),
                    ImagePaddingUnit::Percent => (
                        final_w * item.options.padding_horizontal / 100.0,
                        final_h * item.options.padding_vertical / 100.0,
                    ),
                };
                final_cap_w = (final_w - 2.0 * eff_pad_h).max(1.0).min(cap_w * scale);
                final_cap_h = (final_h - 2.0 * eff_pad_v).max(1.0).min(cap_h * scale);
                log::warn!(
                    "Native PDF: oversized stamp box ({:.1}x{:.1} mm + {:.1} mm heading/caption) exceeded usable page area ({:.1}x{:.1} mm); proportionally auto-fitted box to {:.1}x{:.1} mm.",
                    orig_w,
                    orig_h,
                    heading_above + caption_below,
                    max_box_w,
                    vertical_budget_h,
                    final_w,
                    final_h
                );
            } else {
                final_w = orig_w;
                final_h = orig_h;
            }
        } else if (final_h < orig_h - 0.1 || final_w < orig_w - 0.1) && orig_w > 0.0 && orig_h > 0.0
        {
            let scale = (final_w / orig_w).min(final_h / orig_h).clamp(0.1, 1.0);
            let (eff_pad_h, eff_pad_v) = match item.options.padding_unit {
                ImagePaddingUnit::Millimetres => (
                    item.options.padding_horizontal,
                    item.options.padding_vertical,
                ),
                ImagePaddingUnit::Percent => (
                    final_w * item.options.padding_horizontal / 100.0,
                    final_h * item.options.padding_vertical / 100.0,
                ),
            };
            final_cap_h = (final_h - 2.0 * eff_pad_v).max(1.0).min(cap_h * scale);
            final_cap_w = (final_w - 2.0 * eff_pad_h).max(1.0).min(cap_w * scale);
            log::warn!(
                "Native PDF: tall/wide labeled stamp box ({:.1}x{:.1} mm + {:.1} mm heading/caption) exceeded usable page area ({:.1}x{:.1} mm); auto-fitted box to {:.1}x{:.1} mm.",
                orig_w,
                orig_h,
                heading_above + caption_below,
                max_box_w,
                vertical_budget_h,
                final_w,
                final_h
            );
        }

        item.width = final_w;
        item.height = final_h;
        if let Some(labels) = item.labels.as_mut() {
            labels.max_image_size_mm = Some((final_cap_w, final_cap_h));
            labels.clamp_to_page_bounds = true;
        }
        expanded[idx] = true;
    }

    // Also isolate any stamp in a multi-stamp row whose Left/Right side labels would
    // collide with a neighboring stamp in the row's spacing mode, or whose rotated
    // dimensions pushed the multi-stamp row past the usable page width.
    let count = row.items.len();
    if count > 1 {
        let sum_w: f64 = row.items.iter().map(|i| i.width).sum();
        let min_gap = match row.mode {
            RowMode::FixedSpace(g) => g.max(0.0),
            RowMode::EqualSpace | RowMode::Justified => 0.0,
        };
        if sum_w + min_gap * (count - 1) as f64 > page_w + 1e-6 {
            for (idx, item) in row.items.iter().enumerate() {
                if super::super::stamp_style::normalize_rotation_deg(item.options.rotation_deg)
                    .is_some()
                {
                    expanded[idx] = true;
                }
            }
        }
        let est_gap = match row.mode {
            RowMode::EqualSpace => ((page_w - sum_w) / (count + 1) as f64).max(0.0),
            RowMode::FixedSpace(g) => g.max(0.0),
            RowMode::Justified => ((page_w - sum_w) / (count - 1) as f64).max(0.0),
        };
        let side_reserves: Vec<(f64, f64)> = row
            .items
            .iter()
            .map(|item| {
                item.labels
                    .as_ref()
                    .map(|l| {
                        (
                            estimate_side_label_reserve_mm(
                                l.left.as_ref(),
                                l.wrap_width_mm,
                                page_w,
                            ),
                            estimate_side_label_reserve_mm(
                                l.right.as_ref(),
                                l.wrap_width_mm,
                                page_w,
                            ),
                        )
                    })
                    .unwrap_or((0.0, 0.0))
            })
            .collect();
        for idx in 0..count {
            let (l_need, r_need) = side_reserves[idx];
            if l_need <= 0.0 && r_need <= 0.0 {
                continue;
            }
            let collides_left = idx > 0 && (l_need + side_reserves[idx - 1].1) > est_gap + 0.5;
            let collides_right =
                idx + 1 < count && (r_need + side_reserves[idx + 1].0) > est_gap + 0.5;
            if collides_left || collides_right {
                expanded[idx] = true;
            }
        }
    }

    expanded
}

fn estimate_row_vertical_span(row: &Row) -> f64 {
    let max_height = row.items.iter().map(|item| item.height).fold(0.0, f64::max);
    let max_above = row
        .items
        .iter()
        .filter_map(|item| item.heading.as_ref())
        .map(|h| {
            h.measured.ascent_mm
                + h.measured.lines.len().saturating_sub(1) as f64 * h.measured.line_advance_mm
                + h.gap_mm
        })
        .fold(0.0, f64::max);
    let align_factor = match row.vertical {
        VerticalAlignment::Top => 0.0,
        VerticalAlignment::Middle => 0.5,
        VerticalAlignment::Bottom => 1.0,
    };
    row.items
        .iter()
        .map(|item| {
            let shift = (max_height - item.height) * align_factor;
            let above = match item.heading.as_ref() {
                Some(h) if h.mode == HeadingMode::Local => {
                    h.measured.ascent_mm
                        + h.measured.lines.len().saturating_sub(1) as f64
                            * h.measured.line_advance_mm
                        + h.gap_mm
                }
                _ => max_above,
            };
            let caption_below = item
                .captions
                .iter()
                .flatten()
                .map(|caption| (height(caption) + 0.5 + item.footer_padding_mm).max(0.0))
                .fold(0.0, f64::max);
            let frame_span = above + shift + item.height + caption_below;
            let heading_span = item
                .heading
                .as_ref()
                .map(|h| {
                    let heading_shift = if h.mode == HeadingMode::Local {
                        shift
                    } else {
                        0.0
                    };
                    heading_shift
                        + h.measured.ascent_mm
                        + h.measured.descent_mm
                        + h.measured.lines.len().saturating_sub(1) as f64
                            * h.measured.line_advance_mm
                })
                .unwrap_or(0.0);
            frame_span.max(heading_span)
        })
        .fold(0.0, f64::max)
}

#[derive(Debug, Clone, Copy)]
pub(super) struct ColumnModeState {
    pub(super) active_col: u8,
    pub(super) left_bounds: Bounds,
    pub(super) right_bounds: Bounds,
    pub(super) start_y: f64,
    pub(super) left_bottom_y: f64,
    pub(super) start_page_index: usize,
}

impl ColumnModeState {
    pub(super) fn active_bounds(&self) -> Bounds {
        if self.active_col == 0 {
            self.left_bounds
        } else {
            self.right_bounds
        }
    }
}

pub(super) fn active_bounds_for_page(
    page: &ImportedPdfPage,
    column_mode: Option<ColumnModeState>,
) -> Bounds {
    column_mode
        .map(|col| col.active_bounds())
        .unwrap_or(page.layout.content_bounds)
}

pub(super) fn parse_column_start_bounds(
    c: &Command,
    full_bounds: Bounds,
    default_outer_pad: f64,
) -> Result<(Bounds, Bounds)> {
    count(c, 0, 5)?;
    let (left_pct, outer_l, inner_l, inner_r, outer_r) = match c.args.len() {
        0 => (50.0, default_outer_pad, 2.0, 2.0, default_outer_pad),
        1 => {
            let v0 = n(c, 0)?;
            if !v0.is_finite() || v0 < 0.0 {
                return Err("PAGE_COLUMN_START parameter must be nonnegative".into());
            }
            if v0 <= 10.0 {
                // Legacy AlbumEasy 4.2.1 single-argument center-gap padding (mm)
                (50.0, default_outer_pad, v0, v0, default_outer_pad)
            } else {
                // AlbumEasy 4.5.0 left-column width percentage
                (v0, default_outer_pad, 2.0, 2.0, default_outer_pad)
            }
        }
        2 => {
            let lp = n(c, 0)?;
            let ol = n(c, 1)?;
            (lp, ol, 0.0, 0.0, ol)
        }
        3 => {
            let lp = n(c, 0)?;
            let ol = n(c, 1)?;
            let il = n(c, 2)?;
            (lp, ol, il, il, ol)
        }
        4 => {
            let lp = n(c, 0)?;
            let ol = n(c, 1)?;
            let il = n(c, 2)?;
            let ir = n(c, 3)?;
            (lp, ol, il, ir, ol)
        }
        _ => (n(c, 0)?, n(c, 1)?, n(c, 2)?, n(c, 3)?, n(c, 4)?),
    };
    if !left_pct.is_finite() || left_pct <= 5.0 || left_pct >= 95.0 {
        return Err("PAGE_COLUMN_START left width percentage must be between 5 and 95".into());
    }
    for pad in [outer_l, inner_l, inner_r, outer_r] {
        if !pad.is_finite() || pad < 0.0 {
            return Err("PAGE_COLUMN_START padding values must be nonnegative".into());
        }
    }
    let total_w = full_bounds.right - full_bounds.left;
    let split_x = full_bounds.left + total_w * (left_pct / 100.0);
    let left_bounds = Bounds {
        left: full_bounds.left + outer_l,
        right: split_x - inner_l,
        bottom: full_bounds.bottom,
        top: full_bounds.top,
    };
    let right_bounds = Bounds {
        left: split_x + inner_r,
        right: full_bounds.right - outer_r,
        bottom: full_bounds.bottom,
        top: full_bounds.top,
    };
    if left_bounds.right - left_bounds.left <= 2.0 || right_bounds.right - right_bounds.left <= 2.0
    {
        return Err("PAGE_COLUMN_START padding leaves no usable column width".into());
    }
    Ok((left_bounds, right_bounds))
}

pub(super) fn flush_onto_pages(
    row: &mut Option<Row>,
    pages: &mut Vec<ImportedPdfPage>,
    top: &mut f64,
    page_settings: &PageSettings,
    total: usize,
    generation_date: Option<chrono::NaiveDate>,
    bounds_override: Option<Bounds>,
) -> Result<()> {
    let Some(mut active_row) = row.take() else {
        return Ok(());
    };
    if active_row.items.is_empty() {
        return Ok(());
    }

    let expanded = if let Some(current_page) = pages.last() {
        let mut effective_layout = current_page.layout.clone();
        if let Some(b) = bounds_override {
            effective_layout.content_bounds = b;
        }
        assemble_row_items(
            &mut active_row,
            &effective_layout,
            *top,
            !current_page.frames.is_empty(),
        )
    } else {
        vec![false; active_row.items.len()]
    };

    // Treat every auto-expanded / showcase stamp as a single self-contained assembled
    // unit placed cleanly on its own centered sub-row so it never collides with neighbors
    // or overflows the row width.
    let any_expanded = expanded.iter().any(|&flag| flag);
    let was_split = any_expanded && active_row.items.len() > 1;
    let sub_rows: Vec<(Row, bool)> = if was_split {
        let mut out = Vec::new();
        let mut pending_normal: Vec<Item> = Vec::new();
        let font = active_row.font;
        let size = active_row.size;
        let border = active_row.border;
        let mode = active_row.mode;
        let alignment = active_row.alignment;
        let vertical = active_row.vertical;
        for (item, is_exp) in active_row.items.into_iter().zip(expanded) {
            if is_exp {
                if !pending_normal.is_empty() {
                    out.push((
                        Row {
                            font: font.clone(),
                            size,
                            border,
                            mode,
                            alignment,
                            items: std::mem::take(&mut pending_normal),
                            vertical,
                        },
                        false,
                    ));
                }
                out.push((
                    Row {
                        font: font.clone(),
                        size,
                        border,
                        mode,
                        alignment: RowAlignment::Center,
                        items: vec![item],
                        vertical,
                    },
                    true,
                ));
            } else {
                pending_normal.push(item);
            }
        }
        if !pending_normal.is_empty() {
            out.push((
                Row {
                    font,
                    size,
                    border,
                    mode,
                    alignment,
                    items: pending_normal,
                    vertical,
                },
                false,
            ));
        }
        out
    } else {
        vec![(active_row, any_expanded)]
    };

    for (sub_row, is_assembled) in sub_rows {
        let any_rotated = sub_row.items.iter().any(|i| {
            super::super::stamp_style::normalize_rotation_deg(i.options.rotation_deg).is_some()
        });
        let row_has_native_override = is_assembled || was_split || any_rotated;
        if let Some(current_page) = pages.last()
            && (row_has_native_override || current_page.had_native_flow_override)
        {
            let needed_h = estimate_row_vertical_span(&sub_row);
            let remaining_h = *top - current_page.layout.content_bounds.bottom;
            let at_page_top = *top >= current_page.layout.content_bounds.top - 1.0;
            if needed_h > remaining_h - 0.5 && !at_page_top {
                let new_page_num = pages.len() + 1;
                let layout = page_settings.resolve_with_context(
                    new_page_num,
                    total.max(new_page_num),
                    generation_date,
                )?;
                *top = layout.content_bounds.top;
                pages.push(ImportedPdfPage {
                    settings: page_settings.clone(),
                    layout,
                    images: Vec::new(),
                    image_clips: Vec::new(),
                    text: Vec::new(),
                    frames: Vec::new(),
                    backgrounds: Vec::new(),
                    shaped_backgrounds: Vec::new(),
                    inner_borders: Vec::new(),
                    rules: Vec::new(),
                    had_native_flow_override: false,
                });
            }
        }
        let Some(page) = pages.last_mut() else {
            return Err("Row requires PAGE_START".into());
        };
        if row_has_native_override {
            page.had_native_flow_override = true;
        }
        let mut wrapped = Some(sub_row);
        flush(
            &mut wrapped,
            page,
            top,
            page_settings.spacing().vertical_mm(),
            bounds_override,
        )?;
    }
    Ok(())
}

pub(super) fn flush(
    row: &mut Option<Row>,
    page: &mut ImportedPdfPage,
    top: &mut f64,
    spacing: f64,
    bounds_override: Option<Bounds>,
) -> Result<()> {
    let Some(mut row) = row.take() else {
        return Ok(());
    };
    if row.items.is_empty() {
        return Ok(());
    }
    let active_bounds = bounds_override.unwrap_or(page.layout.content_bounds);
    let available = active_bounds.right - active_bounds.left;
    if row.items.len() == 1 && row.items[0].width > available + 1e-6 && available > 1.0 {
        let orig_w = row.items[0].width;
        let orig_h = row.items[0].height;
        let scale = available / orig_w;
        row.items[0].width = available;
        row.items[0].height = (orig_h * scale).max(1.0);
        log::warn!(
            "Native PDF: oversized single stamp box ({:.1}x{:.1} mm) exceeded usable page width ({:.1} mm); scaled proportionally to {:.1}x{:.1} mm to fit. To print at full 1:1 size, use wider/landscape paper or edit the stamp dimensions.",
            orig_w,
            orig_h,
            available,
            row.items[0].width,
            row.items[0].height
        );
    }
    let sum: f64 = row.items.iter().map(|i| i.width).sum();
    let count = row.items.len();
    let (gap, left) = match row.mode {
        RowMode::EqualSpace => {
            let g = (available - sum) / (count + 1) as f64;
            let used = sum + g * (count - 1) as f64;
            if g < 0.0 || used > available + 1e-6 {
                return Err(
                    "Imported AlbumEasy row exceeds the page width; split the row explicitly"
                        .into(),
                );
            }
            let start = match row.alignment {
                RowAlignment::Left => active_bounds.left,
                RowAlignment::Right => active_bounds.right - used,
                RowAlignment::Center | RowAlignment::Justified => {
                    active_bounds.left + (available - used) / 2.0
                }
            };
            (g, start)
        }
        RowMode::FixedSpace(g) => {
            let used = sum + g * (count - 1) as f64;
            if g < 0.0 || used > available + 1e-6 {
                return Err(
                    "Imported AlbumEasy row exceeds the page width; split the row explicitly"
                        .into(),
                );
            }
            let start = match row.alignment {
                RowAlignment::Left => active_bounds.left,
                RowAlignment::Right => active_bounds.right - used,
                RowAlignment::Justified if count > 1 => {
                    let jg = (available - sum) / (count - 1) as f64;
                    return flush_with_gap(
                        row,
                        page,
                        top,
                        spacing,
                        jg,
                        active_bounds.left,
                        active_bounds,
                    );
                }
                RowAlignment::Center | RowAlignment::Justified => {
                    active_bounds.left + (available - used) / 2.0
                }
            };
            (g, start)
        }
        RowMode::Justified => {
            if sum > available + 1e-6 {
                return Err(
                    "Imported AlbumEasy row exceeds the page width; split the row explicitly"
                        .into(),
                );
            }
            if count == 1 {
                (0.0, active_bounds.left + (available - sum) / 2.0)
            } else {
                let g = (available - sum) / (count - 1) as f64;
                (g, active_bounds.left)
            }
        }
    };
    let left = if row.items.len() == 1
        && let Some(labels) = row.items[0].labels.as_ref()
        && labels.clamp_to_page_bounds
        && (labels.left.is_some() || labels.right.is_some())
    {
        let left_need =
            estimate_side_label_reserve_mm(labels.left.as_ref(), labels.wrap_width_mm, available);
        let right_need =
            estimate_side_label_reserve_mm(labels.right.as_ref(), labels.wrap_width_mm, available);
        let item_w = row.items[0].width;
        let avail_left = left - active_bounds.left;
        let avail_right = active_bounds.right - (left + item_w);
        if avail_left < left_need - 0.1 || avail_right < right_need - 0.1 {
            let total_unit = left_need + item_w + right_need;
            let balanced = if total_unit <= available {
                active_bounds.left + (available - total_unit) / 2.0 + left_need
            } else {
                let min_l = active_bounds.left;
                let max_l = (active_bounds.right - item_w).max(min_l);
                let ratio = if left_need + right_need > 1e-6 {
                    left_need / (left_need + right_need)
                } else {
                    0.5
                };
                min_l + (max_l - min_l) * ratio
            };
            balanced.clamp(
                active_bounds.left,
                (active_bounds.right - item_w).max(active_bounds.left),
            )
        } else {
            left
        }
    } else {
        left
    };
    flush_with_gap(row, page, top, spacing, gap, left, active_bounds)
}

fn clamp_row_policy_text_to_bounds(row: &mut Row, lefts: &[f64], active_bounds: Bounds) {
    let available = (active_bounds.right - active_bounds.left).max(1.0);
    for (item, &item_left) in row.items.iter_mut().zip(lefts.iter()) {
        let Some(policy_w) = item.policy_wrap_width_mm else {
            continue;
        };
        let item_right = item_left + item.width;
        let frame_centre = (item_left + item_right) / 2.0;
        let max_center_w = (2.0
            * (frame_centre - active_bounds.left).min(active_bounds.right - frame_centre))
        .clamp(1.0, available);

        for (align, caption_slot) in item.captions.iter_mut().enumerate() {
            let Some(caption) = caption_slot.as_ref() else {
                continue;
            };
            let max_side_w = match align {
                0 => (active_bounds.right - item_left).clamp(1.0, available),
                2 => (item_right - active_bounds.left).clamp(1.0, available),
                _ => max_center_w,
            };
            let target_w = policy_w.min(max_side_w).max(1.0);
            let exceeds = caption
                .lines
                .iter()
                .any(|line| line.width_mm > target_w + 0.05);
            if exceeds
                && let Some(raw) = item.raw_captions.get(align).and_then(|c| c.as_ref())
                && let Ok(rewrapped) = raw.wrapped_to_width(target_w)
            {
                *caption_slot = Some(rewrapped);
            }
        }

        if let Some(heading) = item.heading.as_mut() {
            let target_heading_w = policy_w.min(max_center_w).max(1.0);
            let exceeds = heading
                .measured
                .lines
                .iter()
                .any(|line| line.width_mm > target_heading_w + 0.05);
            if exceeds
                && let Some(raw_h) = item.raw_heading.as_ref()
                && let Ok(rewrapped) = raw_h.wrapped_to_width(target_heading_w)
            {
                heading.measured = rewrapped;
            }
        }
    }
}

fn flush_with_gap(
    mut row: Row,
    page: &mut ImportedPdfPage,
    top: &mut f64,
    spacing: f64,
    gap: f64,
    mut left: f64,
    active_bounds: Bounds,
) -> Result<()> {
    let lefts = row
        .items
        .iter()
        .map(|item| {
            let position = left;
            left += item.width + gap;
            position
        })
        .collect::<Vec<_>>();
    clamp_row_policy_text_to_bounds(&mut row, &lefts, active_bounds);
    let row_items = row
        .items
        .iter()
        .map(|item| {
            let caption_below = item
                .captions
                .iter()
                .flatten()
                .map(|caption| (height(caption) + 0.5 + item.footer_padding_mm).max(0.0))
                .fold(0.0, f64::max);
            HeadingRowItem {
                width_mm: item.width,
                height_mm: item.height,
                heading: item.heading.as_ref(),
                below_mm: caption_below,
                left_overhang_mm: 0.0,
                right_overhang_mm: 0.0,
                top_overhang_mm: 0.0,
                bottom_overhang_mm: 0.0,
            }
        })
        .collect::<Vec<_>>();
    let layout = stamp_heading::layout_row(active_bounds, *top, &row_items, &lefts, row.vertical)
        .map_err(|error| {
        format!("Imported AlbumEasy row: {error}; add PAGE_START or correct heading/row settings")
    })?;
    for (item, placed) in row.items.into_iter().zip(layout.items) {
        let bounds = placed.frame;
        let inner_edge_inset = item
            .inner_border
            .and_then(|inner| inner.inner_edge_inset_mm(row.border));
        let mut item_labels = item.labels;
        if let (Some(edge), Some(labels)) = (inner_edge_inset, item_labels.as_mut()) {
            labels.inner_border_inset_mm = edge + 0.4;
        }
        if let Some(image_path) = item.image {
            let image_bounds = Bounds {
                left: bounds.left + item.image_horizontal_offset_mm,
                right: bounds.right + item.image_horizontal_offset_mm,
                bottom: bounds.bottom - item.image_vertical_offset_mm,
                top: bounds.top - item.image_vertical_offset_mm,
            };
            let has_inside_labels = item_labels
                .as_ref()
                .is_some_and(|l| l.above.is_some() || l.below.is_some());
            let (extra_pad_h, extra_pad_v) = if let (Some(edge), true) =
                (inner_edge_inset, has_inside_labels)
            {
                let (opt_h, opt_v) = match item.options.padding_unit {
                    ImagePaddingUnit::Millimetres => (
                        item.options.padding_horizontal,
                        item.options.padding_vertical,
                    ),
                    ImagePaddingUnit::Percent => (
                        (image_bounds.right - image_bounds.left) * item.options.padding_horizontal
                            / 100.0,
                        (image_bounds.top - image_bounds.bottom) * item.options.padding_vertical
                            / 100.0,
                    ),
                };
                let target = edge + 0.4;
                ((target - opt_h).max(0.0), (target - opt_v).max(0.0))
            } else {
                (0.0, 0.0)
            };
            let mut img_options = item.options.with_default_rotation_fill(item.background);
            if !item.shape.is_rectangle() {
                img_options = img_options
                    .with_shaped_matte_fill(Some(item.background.unwrap_or(NamedColour::WHITE)));
            }
            page.images.push(StampImageSettings {
                image_path,
                box_bounds: image_bounds,
                image_scale_pt_per_pixel: 1.0,
                options: img_options,
                image_padding_horizontal_mm: extra_pad_h,
                image_padding_vertical_mm: extra_pad_v,
                text_gap_mm: 0.0,
                heading: None,
                caption: None,
                labels: item_labels,
            });
            let image_clip = if !item.shape.is_rectangle() {
                let clip_inset = inner_edge_inset.map(|edge| edge + 0.15).unwrap_or_else(|| {
                    if item.frame {
                        (row.border / 2.0).max(0.05)
                    } else {
                        0.0
                    }
                });
                item.shape
                    .inset_outline_points(bounds, clip_inset)
                    .or_else(|| Some(item.shape.outline_points(bounds)))
            } else {
                None
            };
            page.image_clips.push(image_clip);
        } else if let Some(labels) = item_labels {
            let box_inset = inner_edge_inset.map(|edge| edge + 0.4).unwrap_or(0.7);
            let positioned = super::super::stamp_image::prepare_box_labels(
                bounds,
                &labels,
                box_inset,
                &page.layout,
            )?;
            page.text.extend(positioned);
        }
        if item.frame && row.border > 0.0 {
            if !item.shape.is_rectangle() {
                page.inner_borders
                    .push(InnerBorderPaths::for_closed_polygon(
                        item.shape.outline_points(bounds),
                        row.border,
                        item.outer_style.style,
                        item.border_colour,
                    ));
            } else if item.outer_style.uses_legacy_rectangle() {
                page.frames.push((bounds, row.border, item.border_colour));
            } else {
                page.inner_borders.push(item.outer_style.outer_paths(
                    bounds,
                    row.border,
                    item.border_colour,
                )?);
            }
        }
        if let Some(inner) = item.inner_border
            && let Some(paths) = inner.layout_shaped(bounds, row.border, item.shape)?
        {
            page.inner_borders.push(paths);
        }
        if let Some(colour) = item.background {
            if !item.shape.is_rectangle() {
                page.shaped_backgrounds
                    .push((item.shape.outline_points(bounds), colour));
            } else {
                page.backgrounds.push((bounds, colour));
            }
        }
        if let Some(heading) = placed.heading {
            page.text.push(heading);
        }
        if let Some(inside_text) = item.inside_text {
            let bw = bounds.right - bounds.left;
            let bh = bounds.top - bounds.bottom;
            let th = height(&inside_text);
            let (h_offset, v_offset) =
                if item.center_inside_text_vertically && item.text_vertical_offset_mm == 0.0 {
                    use super::super::stamp_shape::StampShape;
                    match item.shape.shape {
                        StampShape::TriangleUp => {
                            (item.text_horizontal_offset_mm, ((bh - th) * 0.62).max(0.5))
                        }
                        StampShape::TriangleDown => {
                            (item.text_horizontal_offset_mm, ((bh - th) * 0.34).max(0.5))
                        }
                        StampShape::RightTriangle { corner_up, left } => {
                            let auto_h = if item.text_horizontal_offset_mm == 0.0 {
                                if left { -bw * 0.17 } else { bw * 0.17 }
                            } else {
                                item.text_horizontal_offset_mm
                            };
                            let auto_v = if corner_up {
                                ((bh - th) * 0.68).max(0.5)
                            } else {
                                ((bh - th) * 0.28).max(0.5)
                            };
                            (auto_h, auto_v)
                        }
                        _ => (item.text_horizontal_offset_mm, ((bh - th) / 2.0).max(0.5)),
                    }
                } else {
                    (item.text_horizontal_offset_mm, item.text_vertical_offset_mm)
                };
            page.text.push(position_inside_text(
                inside_text,
                bounds,
                h_offset,
                v_offset,
                item.inside_text_colour.unwrap_or(item.text_colour),
            )?);
        }
        for (align, caption) in item.captions.into_iter().enumerate() {
            if let Some(caption) = caption {
                let side = match align {
                    0 => FooterTextSide::Left,
                    1 => FooterTextSide::Centre,
                    _ => FooterTextSide::Right,
                };
                page.text.push(position_footer_caption(
                    caption,
                    bounds,
                    super::super::stamp_text::footer_caption_top(
                        bounds.bottom,
                        (1.2 + row.border / 2.0).max(1.5),
                        item.footer_padding_mm,
                    )?,
                    side,
                    item.footer_alignment,
                    item.text_colour,
                )?);
            }
        }
    }
    *top = layout.bottom_mm - spacing;
    Ok(())
}
