use super::markdown::{TextBlockItem, parse_body};
use super::metrics::{FontSpec, font_metrics_mm, parse_builtin_font};
use super::options::{
    ColumnFlow, TextBlockAlign, TextBlockFormat, TextBlockLayout, TextBlockStyle,
};
use super::render::render_page_plan;
use super::wrap::{VisualKind, VisualLine, wrap_block_item};
use crate::native_pdf::{Result, colour::NamedColour, document::Bounds};

// ---------------------------------------------------------------------------
// Multi-column pagination, balanced flow, orphan protection, & box rendering
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug)]
pub(super) struct ColumnRect {
    pub(super) left: f64,
    pub(super) width: f64,
}

#[derive(Clone, Debug)]
pub(super) struct PlacedLine {
    pub(super) col_left: f64,
    pub(super) col_width: f64,
    pub(super) top_y: f64,
    pub(super) line: VisualLine,
}

#[derive(Clone, Debug)]
pub(super) struct PagePlan {
    pub(super) box_top: f64,
    pub(super) columns_top: f64,
    pub(super) content_bottom: f64,
    pub(super) box_bottom: f64,
    /// Number of columns actually populated on this page (for column_rule).
    pub(super) populated_cols: usize,
    pub(super) placed: Vec<PlacedLine>,
}

/// Lay out a unified `NATIVE_TEXT_BLOCK_START/END` block starting at `start_y_mm` within
/// `content_bounds`, automatically paginating onto continuation pages as needed.
pub fn layout_text_block(
    style: &TextBlockStyle,
    body: &str,
    content_bounds: Bounds,
    start_y_mm: f64,
) -> Result<TextBlockLayout> {
    layout_text_block_inner(style, body, content_bounds, start_y_mm, 0.45)
}

/// Lay out a legacy `PAGE_TEXT_PARAGRAPH_START/END` block using true `JUSTIFIED` alignment
/// and automatic multi-page continuation while preserving classic single-spaced line advance.
#[allow(clippy::too_many_arguments)]
pub fn layout_legacy_paragraph(
    font: &str,
    size_pt: f64,
    align: TextBlockAlign,
    color: NamedColour,
    left_pad_mm: f64,
    right_pad_mm: f64,
    vspace_mm: f64,
    body: &str,
    content_bounds: Bounds,
    start_y_mm: f64,
) -> Result<TextBlockLayout> {
    let upper_font = font.trim().to_ascii_uppercase();
    if parse_builtin_font(&upper_font).is_none() {
        return Err("Text font must be a supported built-in AlbumEasy font token".into());
    }
    if !size_pt.is_finite() || size_pt <= 0.0 {
        return Err("Text size must be finite and positive points".into());
    }
    let mut style = TextBlockStyle::default_with_color(color);
    style.font = upper_font;
    style.size_pt = size_pt;
    style.align = align;
    style.line_spacing = 1.0;
    style.format = TextBlockFormat::Plain;
    style.pad_l_mm = left_pad_mm;
    style.pad_r_mm = right_pad_mm;
    style.vspace_mm = vspace_mm;
    style.column_ratios = vec![1.0];
    layout_text_block_inner(&style, body, content_bounds, start_y_mm, 0.0)
}

fn layout_text_block_inner(
    style: &TextBlockStyle,
    body: &str,
    content_bounds: Bounds,
    start_y_mm: f64,
    paragraph_gap_factor: f64,
) -> Result<TextBlockLayout> {
    let mut blocks = parse_body(body, style.format);
    if blocks.is_empty() {
        return Ok(TextBlockLayout {
            slices: Vec::new(),
            starts_on_new_page: false,
            final_cursor_y_mm: start_y_mm,
        });
    }

    let base_font = parse_builtin_font(&style.font)
        .ok_or("Text font must be a supported built-in AlbumEasy font token")?;
    let base_metrics = font_metrics_mm(base_font, style.size_pt)?;
    let base_line_h = base_metrics.natural_line_advance_mm * style.line_spacing;

    let outer_left = content_bounds.left + style.pad_l_mm;
    let outer_right = content_bounds.right - style.pad_r_mm;
    let outer_w = outer_right - outer_left;
    if !outer_w.is_finite() || outer_w <= 2.0 {
        return Err("Text block padding leaves no text width".into());
    }

    let box_pad = if style.has_box() {
        style.box_pad_mm
    } else {
        0.0
    };
    let inner_left = outer_left + box_pad;
    let inner_right = outer_right - box_pad;
    let inner_w = inner_right - inner_left;
    if !inner_w.is_finite() || inner_w <= 2.0 {
        return Err("Text block box padding leaves no text width".into());
    }

    let num_cols = style.column_ratios.len();
    let total_gap = style.column_gap_mm * (num_cols.saturating_sub(1) as f64);
    let cols_net_w = inner_w - total_gap;
    if cols_net_w <= (num_cols as f64) * 4.0 {
        return Err("Text block columns and gap leave no usable column width".into());
    }
    let mut cols = Vec::with_capacity(num_cols);
    let mut x_cursor = inner_left;
    for &ratio in &style.column_ratios {
        let w = cols_net_w * ratio;
        cols.push(ColumnRect {
            left: x_cursor,
            width: w,
        });
        x_cursor += w + style.column_gap_mm;
    }

    // Optional full-width spanned H1 title before columns
    let spanned_title_lines = if style.title_span
        && num_cols > 1
        && matches!(
            blocks.first(),
            Some(TextBlockItem::Heading { level: 1, .. })
        ) {
        let first = blocks.remove(0);
        wrap_block_item(
            &first,
            0,
            style,
            base_font,
            base_line_h,
            inner_w,
            paragraph_gap_factor,
        )?
    } else {
        Vec::new()
    };

    let at_page_top = start_y_mm >= content_bounds.top - 0.5;
    let first_attempt = plan_all_pages(
        style,
        &blocks,
        &spanned_title_lines,
        base_font,
        base_line_h,
        inner_left,
        inner_w,
        &cols,
        box_pad,
        content_bounds,
        start_y_mm,
        paragraph_gap_factor,
    );

    let (starts_on_new_page, plans) = match first_attempt {
        Ok(plans) if style.keep_together && !at_page_top && plans.len() > 1 => {
            let fresh_plans = plan_all_pages(
                style,
                &blocks,
                &spanned_title_lines,
                base_font,
                base_line_h,
                inner_left,
                inner_w,
                &cols,
                box_pad,
                content_bounds,
                content_bounds.top,
                paragraph_gap_factor,
            )?;
            if fresh_plans.len() < plans.len() {
                (true, fresh_plans)
            } else {
                (false, plans)
            }
        }
        Ok(plans) => {
            // If the first page slice ended up empty (because nothing fit in the tiny remainder
            // at the bottom of the starting page), treat the layout as starting on a fresh page.
            if plans.len() > 1 && plans[0].placed.is_empty() {
                (true, plans.into_iter().skip(1).collect())
            } else {
                (false, plans)
            }
        }
        Err(_) if !at_page_top => {
            let fresh_plans = plan_all_pages(
                style,
                &blocks,
                &spanned_title_lines,
                base_font,
                base_line_h,
                inner_left,
                inner_w,
                &cols,
                box_pad,
                content_bounds,
                content_bounds.top,
                paragraph_gap_factor,
            )?;
            (true, fresh_plans)
        }
        Err(err) => return Err(err),
    };

    let outer_bounds_x = (outer_left, outer_right);
    let total_slices = plans.len();
    let mut slices = Vec::with_capacity(total_slices);
    for (slice_idx, plan) in plans.into_iter().enumerate() {
        slices.push(render_page_plan(
            &plan,
            style,
            &cols,
            outer_bounds_x,
            slice_idx,
            total_slices,
        )?);
    }

    let final_bottom = slices.last().map(|s| s.bottom_y_mm).unwrap_or(start_y_mm);
    let final_cursor_y_mm = (final_bottom - style.vspace_mm).max(content_bounds.bottom);

    Ok(TextBlockLayout {
        slices,
        starts_on_new_page,
        final_cursor_y_mm,
    })
}

#[allow(clippy::too_many_arguments)]
fn plan_all_pages(
    style: &TextBlockStyle,
    blocks: &[TextBlockItem],
    spanned_title: &[VisualLine],
    base_font: FontSpec,
    base_line_h: f64,
    inner_left: f64,
    inner_w: f64,
    cols: &[ColumnRect],
    box_pad: f64,
    content_bounds: Bounds,
    first_page_start_y: f64,
    paragraph_gap_factor: f64,
) -> Result<Vec<PagePlan>> {
    let full_page_h = content_bounds.top - content_bounds.bottom;
    if full_page_h <= box_pad * 2.0 + 1.0 {
        return Err("Page content height is too small for text block".into());
    }

    if style.column_flow == ColumnFlow::Manual && cols.len() > 1 {
        return plan_manual_columns(
            style,
            blocks,
            spanned_title,
            base_font,
            base_line_h,
            inner_left,
            inner_w,
            cols,
            box_pad,
            content_bounds,
            first_page_start_y,
            paragraph_gap_factor,
        );
    }

    // Wrap all blocks into VisualLines.
    // For equal-width columns (1, 2, 3, 50:50), all columns share the same wrap width.
    // For unequal ratios (e.g. 60:40) in sequential/balanced flow, use the narrowest column width
    // if single-wrap or wrap per-column dynamically when column widths differ.
    let equal_cols = cols
        .windows(2)
        .all(|pair| (pair[0].width - pair[1].width).abs() < 1e-4);

    if equal_cols {
        let mut all_lines = Vec::new();
        for (idx, item) in blocks.iter().enumerate() {
            let mut wrapped = wrap_block_item(
                item,
                idx + 1,
                style,
                base_font,
                base_line_h,
                cols[0].width,
                paragraph_gap_factor,
            )?;
            // In sequential/balanced flow, ignore ColumnBreak markers (treat as no-op)
            wrapped.retain(|l| !matches!(l.kind, VisualKind::ColumnBreak));
            all_lines.extend(wrapped);
        }
        plan_equal_width_pages(
            style,
            &all_lines,
            spanned_title,
            inner_left,
            inner_w,
            cols,
            box_pad,
            content_bounds,
            first_page_start_y,
        )
    } else {
        plan_unequal_width_pages(
            style,
            blocks,
            spanned_title,
            base_font,
            base_line_h,
            inner_left,
            inner_w,
            cols,
            box_pad,
            content_bounds,
            first_page_start_y,
            paragraph_gap_factor,
        )
    }
}

#[allow(clippy::too_many_arguments)]
fn plan_equal_width_pages(
    style: &TextBlockStyle,
    lines: &[VisualLine],
    spanned_title: &[VisualLine],
    inner_left: f64,
    inner_w: f64,
    cols: &[ColumnRect],
    box_pad: f64,
    content_bounds: Bounds,
    first_page_start_y: f64,
) -> Result<Vec<PagePlan>> {
    let mut plans = Vec::new();
    let mut cursor = 0usize;
    let mut title_pending = !spanned_title.is_empty();
    let mut page_start_y = first_page_start_y;
    let mut is_first_page = true;

    while cursor < lines.len() || title_pending {
        let box_top = page_start_y;
        let inner_top = box_top - box_pad;
        let min_inner_bottom = content_bounds.bottom + box_pad;
        let avail_h = inner_top - min_inner_bottom;

        // Place optional spanned title on the first page that has room for it
        let mut placed = Vec::new();
        let mut columns_top = inner_top;
        if title_pending {
            let title_h = measure_lines_height(spanned_title);
            let min_needed = title_h + lines.first().map(|l| l.height_mm).unwrap_or(0.0);
            if min_needed > avail_h {
                if is_first_page && first_page_start_y < content_bounds.top - 0.5 {
                    plans.push(PagePlan {
                        box_top,
                        columns_top: inner_top,
                        content_bottom: inner_top,
                        box_bottom: box_top,
                        populated_cols: 0,
                        placed: Vec::new(),
                    });
                    page_start_y = content_bounds.top;
                    is_first_page = false;
                    continue;
                }
                if title_h > avail_h {
                    return Err("Spanned heading exceeds available page height".into());
                }
            }
            let mut y = inner_top;
            let mut prev_after = 0.0_f64;
            for (idx, line) in spanned_title.iter().enumerate() {
                if idx > 0 {
                    y -= prev_after.max(line.space_before_mm);
                }
                placed.push(PlacedLine {
                    col_left: inner_left,
                    col_width: inner_w,
                    top_y: y,
                    line: line.clone(),
                });
                y -= line.height_mm;
                prev_after = line.space_after_mm;
            }
            columns_top = y - prev_after;
            title_pending = false;
        }

        let col_avail_h = columns_top - min_inner_bottom;
        let prev_cursor = cursor;
        let mut populated_cols = 0usize;
        let mut lowest_y = columns_top;

        if cursor < lines.len() {
            if col_avail_h <= 0.0 {
                if is_first_page
                    && first_page_start_y < content_bounds.top - 0.5
                    && placed.is_empty()
                {
                    plans.push(PagePlan {
                        box_top,
                        columns_top,
                        content_bottom: columns_top,
                        box_bottom: box_top,
                        populated_cols: 0,
                        placed,
                    });
                    page_start_y = content_bounds.top;
                    is_first_page = false;
                    continue;
                }
                return Err("Text block exceeds available page height".into());
            }

            let target_h = if cols.len() > 1 && style.column_flow == ColumnFlow::Balanced {
                let (full_end, _) = simulate_equal_columns(lines, cursor, cols.len(), col_avail_h);
                if full_end >= lines.len() {
                    // Remaining lines all fit on this page: binary-search minimum balanced height!
                    let mut lo = lines[cursor].height_mm;
                    let mut hi = col_avail_h;
                    for _ in 0..22 {
                        let mid = (lo + hi) * 0.5;
                        let (end_idx, _) = simulate_equal_columns(lines, cursor, cols.len(), mid);
                        if end_idx >= lines.len() {
                            hi = mid;
                        } else {
                            lo = mid;
                        }
                    }
                    hi
                } else {
                    col_avail_h
                }
            } else {
                col_avail_h
            };

            let (next_cursor, col_slices) =
                simulate_equal_columns(lines, cursor, cols.len(), target_h);

            if next_cursor == prev_cursor {
                if is_first_page
                    && first_page_start_y < content_bounds.top - 0.5
                    && placed.is_empty()
                {
                    plans.push(PagePlan {
                        box_top,
                        columns_top,
                        content_bottom: columns_top,
                        box_bottom: box_top,
                        populated_cols: 0,
                        placed,
                    });
                    page_start_y = content_bounds.top;
                    is_first_page = false;
                    continue;
                }
                return Err("Text block line exceeds full page height".into());
            }

            for (col_idx, range) in col_slices.into_iter().enumerate() {
                if range.is_empty() {
                    continue;
                }
                populated_cols = populated_cols.max(col_idx + 1);
                let col = cols[col_idx];
                let mut y = columns_top;
                let mut prev_after = 0.0_f64;
                for (local_i, line_idx) in range.enumerate() {
                    let line = &lines[line_idx];
                    if local_i > 0 {
                        y -= prev_after.max(line.space_before_mm);
                    }
                    placed.push(PlacedLine {
                        col_left: col.left,
                        col_width: col.width,
                        top_y: y,
                        line: line.clone(),
                    });
                    y -= line.height_mm;
                    prev_after = line.space_after_mm;
                }
                lowest_y = lowest_y.min(y);
            }
            cursor = next_cursor;
        }

        let box_bottom = (lowest_y - box_pad).max(content_bounds.bottom);
        plans.push(PagePlan {
            box_top,
            columns_top,
            content_bottom: lowest_y,
            box_bottom,
            populated_cols,
            placed,
        });

        page_start_y = content_bounds.top;
        is_first_page = false;
    }

    Ok(plans)
}

/// Simulate filling `num_cols` columns of height `max_h` starting at `start_idx`,
/// applying heading orphan protection (heading + at least 2 lines of the following block).
fn simulate_equal_columns(
    lines: &[VisualLine],
    start_idx: usize,
    num_cols: usize,
    max_h: f64,
) -> (usize, Vec<std::ops::Range<usize>>) {
    let mut cursor = start_idx;
    let mut ranges = Vec::with_capacity(num_cols);
    for _ in 0..num_cols {
        let col_start = cursor;
        let mut used_h = 0.0_f64;
        let mut prev_after = 0.0_f64;
        while cursor < lines.len() {
            let line = &lines[cursor];
            let gap = if cursor == col_start {
                0.0
            } else {
                prev_after.max(line.space_before_mm)
            };
            // Heading orphan protection: if starting a heading and the column is non-empty,
            // ensure the heading plus up to 2 lines of the next non-heading block fit.
            if line.is_heading
                && cursor > col_start
                && (cursor == 0 || lines[cursor - 1].block_id != line.block_id)
            {
                let needed = heading_group_min_height(lines, cursor).min(max_h);
                if used_h + gap + needed > max_h + 1e-6 {
                    break;
                }
            }
            if used_h + gap + line.height_mm > max_h + 1e-6 {
                break;
            }
            used_h += gap + line.height_mm;
            prev_after = line.space_after_mm;
            cursor += 1;
        }
        ranges.push(col_start..cursor);
    }
    (cursor, ranges)
}

fn heading_group_min_height(lines: &[VisualLine], heading_start: usize) -> f64 {
    let heading_block = lines[heading_start].block_id;
    let mut idx = heading_start;
    let mut h = 0.0_f64;
    let mut prev_after = 0.0_f64;
    while idx < lines.len() && lines[idx].block_id == heading_block {
        if idx > heading_start {
            h += prev_after.max(lines[idx].space_before_mm);
        }
        h += lines[idx].height_mm;
        prev_after = lines[idx].space_after_mm;
        idx += 1;
    }
    // Include up to 2 lines of the immediately following non-heading block
    if idx < lines.len() && !lines[idx].is_heading {
        let next_block = lines[idx].block_id;
        let mut count = 0usize;
        while idx < lines.len() && lines[idx].block_id == next_block && count < 2 {
            h += prev_after.max(lines[idx].space_before_mm);
            h += lines[idx].height_mm;
            prev_after = lines[idx].space_after_mm;
            idx += 1;
            count += 1;
        }
    }
    h
}

fn measure_lines_height(lines: &[VisualLine]) -> f64 {
    let mut h = 0.0;
    let mut prev_after = 0.0_f64;
    for (idx, line) in lines.iter().enumerate() {
        if idx > 0 {
            h += prev_after.max(line.space_before_mm);
        }
        h += line.height_mm;
        prev_after = line.space_after_mm;
    }
    h
}

/// Manual column flow (`column_flow=manual`): each `:::column` marker advances to the next
/// column, wrapping each section to its exact column width (supporting `60:40`, `30:40:30`, etc.).
#[allow(clippy::too_many_arguments)]
fn plan_manual_columns(
    style: &TextBlockStyle,
    blocks: &[TextBlockItem],
    spanned_title: &[VisualLine],
    base_font: FontSpec,
    base_line_h: f64,
    inner_left: f64,
    inner_w: f64,
    cols: &[ColumnRect],
    box_pad: f64,
    content_bounds: Bounds,
    first_page_start_y: f64,
    paragraph_gap_factor: f64,
) -> Result<Vec<PagePlan>> {
    // Split blocks into manual column sections at `ColumnBreak` markers.
    let mut sections: Vec<Vec<(usize, &TextBlockItem)>> = vec![Vec::new()];
    for (idx, item) in blocks.iter().enumerate() {
        if matches!(item, TextBlockItem::ColumnBreak) {
            sections.push(Vec::new());
        } else if let Some(last) = sections.last_mut() {
            last.push((idx + 1, item));
        }
    }

    // Group sections into page rows of up to `cols.len()` sections each.
    let mut plans = Vec::new();
    let mut title_pending = !spanned_title.is_empty();
    let mut page_start_y = first_page_start_y;
    let mut is_first_page = true;

    for chunk in sections.chunks(cols.len()) {
        // Wrap each section to its assigned column width
        let mut col_lines: Vec<Vec<VisualLine>> = Vec::with_capacity(chunk.len());
        for (col_idx, sec) in chunk.iter().enumerate() {
            let mut wrapped_sec = Vec::new();
            for &(block_id, item) in sec {
                wrapped_sec.extend(wrap_block_item(
                    item,
                    block_id,
                    style,
                    base_font,
                    base_line_h,
                    cols[col_idx].width,
                    paragraph_gap_factor,
                )?);
            }
            col_lines.push(wrapped_sec);
        }

        let mut cursors = vec![0usize; col_lines.len()];
        loop {
            let any_remaining = cursors
                .iter()
                .enumerate()
                .any(|(i, &c)| c < col_lines[i].len());
            if !any_remaining && !title_pending {
                break;
            }

            let box_top = page_start_y;
            let inner_top = box_top - box_pad;
            let min_inner_bottom = content_bounds.bottom + box_pad;
            let avail_h = inner_top - min_inner_bottom;

            let mut placed = Vec::new();
            let mut columns_top = inner_top;

            if title_pending {
                let title_h = measure_lines_height(spanned_title);
                if title_h > avail_h {
                    if is_first_page && first_page_start_y < content_bounds.top - 0.5 {
                        plans.push(PagePlan {
                            box_top,
                            columns_top: inner_top,
                            content_bottom: inner_top,
                            box_bottom: box_top,
                            populated_cols: 0,
                            placed: Vec::new(),
                        });
                        page_start_y = content_bounds.top;
                        is_first_page = false;
                        continue;
                    }
                    return Err("Spanned heading exceeds available page height".into());
                }
                let mut y = inner_top;
                let mut prev_after = 0.0_f64;
                for (idx, line) in spanned_title.iter().enumerate() {
                    if idx > 0 {
                        y -= prev_after.max(line.space_before_mm);
                    }
                    placed.push(PlacedLine {
                        col_left: inner_left,
                        col_width: inner_w,
                        top_y: y,
                        line: line.clone(),
                    });
                    y -= line.height_mm;
                    prev_after = line.space_after_mm;
                }
                columns_top = y - prev_after;
                title_pending = false;
            }

            let col_avail_h = columns_top - min_inner_bottom;
            let mut progressed = false;
            let mut populated_cols = 0usize;
            let mut lowest_y = columns_top;

            for (col_idx, lines) in col_lines.iter().enumerate() {
                let start = cursors[col_idx];
                if start >= lines.len() {
                    continue;
                }
                let (next_c, ranges) = simulate_equal_columns(lines, start, 1, col_avail_h);
                if next_c > start {
                    progressed = true;
                    populated_cols = populated_cols.max(col_idx + 1);
                    let col = cols[col_idx];
                    let mut y = columns_top;
                    let mut prev_after = 0.0_f64;
                    if let Some(range) = ranges.first() {
                        for (local_i, line_idx) in range.clone().enumerate() {
                            let line = &lines[line_idx];
                            if local_i > 0 {
                                y -= prev_after.max(line.space_before_mm);
                            }
                            placed.push(PlacedLine {
                                col_left: col.left,
                                col_width: col.width,
                                top_y: y,
                                line: line.clone(),
                            });
                            y -= line.height_mm;
                            prev_after = line.space_after_mm;
                        }
                    }
                    lowest_y = lowest_y.min(y);
                    cursors[col_idx] = next_c;
                }
            }

            if !progressed && any_remaining {
                if is_first_page
                    && first_page_start_y < content_bounds.top - 0.5
                    && placed.is_empty()
                {
                    plans.push(PagePlan {
                        box_top,
                        columns_top,
                        content_bottom: columns_top,
                        box_bottom: box_top,
                        populated_cols: 0,
                        placed,
                    });
                    page_start_y = content_bounds.top;
                    is_first_page = false;
                    continue;
                }
                return Err("Text block manual column exceeds available page height".into());
            }

            let box_bottom = (lowest_y - box_pad).max(content_bounds.bottom);
            plans.push(PagePlan {
                box_top,
                columns_top,
                content_bottom: lowest_y,
                box_bottom,
                populated_cols,
                placed,
            });
            page_start_y = content_bounds.top;
            is_first_page = false;
        }
    }

    Ok(plans)
}

/// Sequential or balanced flow across unequal column widths (e.g., `columns=60:40`),
/// wrapping blocks dynamically to each column's exact width.
#[allow(clippy::too_many_arguments)]
fn plan_unequal_width_pages(
    style: &TextBlockStyle,
    blocks: &[TextBlockItem],
    spanned_title: &[VisualLine],
    base_font: FontSpec,
    base_line_h: f64,
    inner_left: f64,
    inner_w: f64,
    cols: &[ColumnRect],
    box_pad: f64,
    content_bounds: Bounds,
    first_page_start_y: f64,
    paragraph_gap_factor: f64,
) -> Result<Vec<PagePlan>> {
    // Filter out ColumnBreak in non-manual modes
    let active_blocks: Vec<(usize, &TextBlockItem)> = blocks
        .iter()
        .enumerate()
        .filter(|(_, item)| !matches!(item, TextBlockItem::ColumnBreak))
        .map(|(i, item)| (i + 1, item))
        .collect();

    // Pre-wrap each block for each distinct column width so binary search is instantaneous.
    let mut wrapped_per_col: Vec<Vec<Vec<VisualLine>>> = Vec::with_capacity(cols.len());
    for col in cols {
        let mut per_block = Vec::with_capacity(active_blocks.len());
        for &(block_id, item) in &active_blocks {
            per_block.push(wrap_block_item(
                item,
                block_id,
                style,
                base_font,
                base_line_h,
                col.width,
                paragraph_gap_factor,
            )?);
        }
        wrapped_per_col.push(per_block);
    }

    let mut plans = Vec::new();
    let mut block_cursor = 0usize;
    let mut title_pending = !spanned_title.is_empty();
    let mut page_start_y = first_page_start_y;
    let mut is_first_page = true;

    while block_cursor < active_blocks.len() || title_pending {
        let box_top = page_start_y;
        let inner_top = box_top - box_pad;
        let min_inner_bottom = content_bounds.bottom + box_pad;
        let avail_h = inner_top - min_inner_bottom;

        let mut placed = Vec::new();
        let mut columns_top = inner_top;

        if title_pending {
            let title_h = measure_lines_height(spanned_title);
            if title_h > avail_h {
                if is_first_page && first_page_start_y < content_bounds.top - 0.5 {
                    plans.push(PagePlan {
                        box_top,
                        columns_top: inner_top,
                        content_bottom: inner_top,
                        box_bottom: box_top,
                        populated_cols: 0,
                        placed: Vec::new(),
                    });
                    page_start_y = content_bounds.top;
                    is_first_page = false;
                    continue;
                }
                return Err("Spanned heading exceeds available page height".into());
            }
            let mut y = inner_top;
            let mut prev_after = 0.0_f64;
            for (idx, line) in spanned_title.iter().enumerate() {
                if idx > 0 {
                    y -= prev_after.max(line.space_before_mm);
                }
                placed.push(PlacedLine {
                    col_left: inner_left,
                    col_width: inner_w,
                    top_y: y,
                    line: line.clone(),
                });
                y -= line.height_mm;
                prev_after = line.space_after_mm;
            }
            columns_top = y - prev_after;
            title_pending = false;
        }

        let col_avail_h = columns_top - min_inner_bottom;
        let prev_cursor = block_cursor;
        let mut populated_cols = 0usize;
        let mut lowest_y = columns_top;

        if block_cursor < active_blocks.len() {
            let target_h = if style.column_flow == ColumnFlow::Balanced {
                let (end_b, _) =
                    simulate_unequal_columns(&wrapped_per_col, block_cursor, col_avail_h);
                if end_b >= active_blocks.len() {
                    let mut lo = base_line_h;
                    let mut hi = col_avail_h;
                    for _ in 0..22 {
                        let mid = (lo + hi) * 0.5;
                        let (e, _) = simulate_unequal_columns(&wrapped_per_col, block_cursor, mid);
                        if e >= active_blocks.len() {
                            hi = mid;
                        } else {
                            lo = mid;
                        }
                    }
                    hi
                } else {
                    col_avail_h
                }
            } else {
                col_avail_h
            };

            let (next_b, col_block_ranges) =
                simulate_unequal_columns(&wrapped_per_col, block_cursor, target_h);

            if next_b == prev_cursor {
                if is_first_page
                    && first_page_start_y < content_bounds.top - 0.5
                    && placed.is_empty()
                {
                    plans.push(PagePlan {
                        box_top,
                        columns_top,
                        content_bottom: columns_top,
                        box_bottom: box_top,
                        populated_cols: 0,
                        placed,
                    });
                    page_start_y = content_bounds.top;
                    is_first_page = false;
                    continue;
                }
                // Fall back to line-splitting this oversized block in column 0
                let fallback_lines = &wrapped_per_col[0][block_cursor];
                let (end_l, _) = simulate_equal_columns(fallback_lines, 0, 1, col_avail_h);
                if end_l == 0 {
                    return Err("Text block exceeds full page height".into());
                }
                let col = cols[0];
                let mut y = columns_top;
                let mut prev_after = 0.0_f64;
                for (i, line) in fallback_lines.iter().take(end_l).enumerate() {
                    if i > 0 {
                        y -= prev_after.max(line.space_before_mm);
                    }
                    placed.push(PlacedLine {
                        col_left: col.left,
                        col_width: col.width,
                        top_y: y,
                        line: line.clone(),
                    });
                    y -= line.height_mm;
                    prev_after = line.space_after_mm;
                }
                lowest_y = lowest_y.min(y);
                populated_cols = 1;
                block_cursor += 1;
            } else {
                for (col_idx, range) in col_block_ranges.into_iter().enumerate() {
                    if range.is_empty() {
                        continue;
                    }
                    populated_cols = populated_cols.max(col_idx + 1);
                    let col = cols[col_idx];
                    let mut y = columns_top;
                    let mut prev_after = 0.0_f64;
                    let mut first_in_col = true;
                    for b_idx in range {
                        for line in &wrapped_per_col[col_idx][b_idx] {
                            if !first_in_col {
                                y -= prev_after.max(line.space_before_mm);
                            }
                            first_in_col = false;
                            placed.push(PlacedLine {
                                col_left: col.left,
                                col_width: col.width,
                                top_y: y,
                                line: line.clone(),
                            });
                            y -= line.height_mm;
                            prev_after = line.space_after_mm;
                        }
                    }
                    lowest_y = lowest_y.min(y);
                }
                block_cursor = next_b;
            }
        }

        let box_bottom = (lowest_y - box_pad).max(content_bounds.bottom);
        plans.push(PagePlan {
            box_top,
            columns_top,
            content_bottom: lowest_y,
            box_bottom,
            populated_cols,
            placed,
        });
        page_start_y = content_bounds.top;
        is_first_page = false;
    }

    Ok(plans)
}

fn simulate_unequal_columns(
    wrapped_per_col: &[Vec<Vec<VisualLine>>],
    start_block: usize,
    max_h: f64,
) -> (usize, Vec<std::ops::Range<usize>>) {
    let total_blocks = wrapped_per_col.first().map(|v| v.len()).unwrap_or(0);
    let mut cursor = start_block;
    let mut ranges = Vec::with_capacity(wrapped_per_col.len());
    for col_blocks in wrapped_per_col {
        let col_start = cursor;
        let mut used_h = 0.0_f64;
        let mut prev_after = 0.0_f64;
        while cursor < total_blocks {
            let blines = &col_blocks[cursor];
            if blines.is_empty() {
                cursor += 1;
                continue;
            }
            let gap = if cursor == col_start {
                0.0
            } else {
                prev_after.max(blines[0].space_before_mm)
            };
            let bh = measure_lines_height(blines);
            // Heading orphan protection: keep heading with next block if column already has content
            if blines[0].is_heading && cursor > col_start && cursor + 1 < total_blocks {
                let next_lines = &col_blocks[cursor + 1];
                let next_head_h = if !next_lines.is_empty() {
                    let g2 = blines
                        .last()
                        .map(|l| l.space_after_mm)
                        .unwrap_or(0.0)
                        .max(next_lines[0].space_before_mm);
                    g2 + measure_lines_height(&next_lines[..next_lines.len().min(2)])
                } else {
                    0.0
                };
                if used_h + gap + (bh + next_head_h).min(max_h) > max_h + 1e-6 {
                    break;
                }
            }
            if used_h + gap + bh > max_h + 1e-6 {
                break;
            }
            used_h += gap + bh;
            prev_after = blines.last().map(|l| l.space_after_mm).unwrap_or(0.0);
            cursor += 1;
        }
        ranges.push(col_start..cursor);
    }
    (cursor, ranges)
}
