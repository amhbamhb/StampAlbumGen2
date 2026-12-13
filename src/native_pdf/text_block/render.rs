use super::metrics::FontSpec;
use super::options::{RenderedPageSlice, TextBlockStyle};
use super::paginate::{ColumnRect, PagePlan};
use super::wrap::{LineAlign, VisualKind};
use crate::native_pdf::{
    Result,
    colour::NamedColour,
    document::Bounds,
    renderer::PdfRuleSegment,
    stamp_text::PositionedStampText,
    text::{MeasuredText, PositionedTextLine},
};

// ---------------------------------------------------------------------------
// PagePlan -> PDF primitives (`PositionedStampText`, backgrounds, frames, rules)
// ---------------------------------------------------------------------------

struct StyledTextGroup {
    token: &'static str,
    size_pt: f64,
    colour: NamedColour,
    lines: Vec<PositionedTextLine>,
    bounds: Bounds,
}

#[allow(clippy::too_many_arguments)]
fn push_positioned_run(
    groups: &mut Vec<StyledTextGroup>,
    spec: FontSpec,
    size_pt: f64,
    colour: NamedColour,
    text: String,
    left_mm: f64,
    baseline_mm: f64,
    width_mm: f64,
    top_mm: f64,
    bottom_mm: f64,
) {
    if text.trim().is_empty() {
        return;
    }
    let token = spec.token();
    let line = PositionedTextLine {
        text,
        left_mm,
        baseline_mm,
        width_mm,
    };
    let line_bounds = Bounds {
        left: left_mm,
        right: left_mm + width_mm,
        top: top_mm,
        bottom: bottom_mm,
    };
    if let Some(group) = groups
        .iter_mut()
        .find(|g| g.token == token && (g.size_pt - size_pt).abs() < 1e-6 && g.colour == colour)
    {
        group.bounds.left = group.bounds.left.min(line_bounds.left);
        group.bounds.right = group.bounds.right.max(line_bounds.right);
        group.bounds.top = group.bounds.top.max(line_bounds.top);
        group.bounds.bottom = group.bounds.bottom.min(line_bounds.bottom);
        group.lines.push(line);
    } else {
        groups.push(StyledTextGroup {
            token,
            size_pt,
            colour,
            lines: vec![line],
            bounds: line_bounds,
        });
    }
}

pub(super) fn render_page_plan(
    plan: &PagePlan,
    style: &TextBlockStyle,
    cols: &[ColumnRect],
    outer_bounds_x: (f64, f64),
    slice_idx: usize,
    total_slices: usize,
) -> Result<RenderedPageSlice> {
    let mut groups: Vec<StyledTextGroup> = Vec::new();
    let mut backgrounds = Vec::new();
    let mut frames = Vec::new();
    let mut rules: Vec<PdfRuleSegment> = Vec::new();

    // 1. Callout box background & frame (complete on single-page; open bottom/top on splits)
    if style.has_box() && plan.box_top > plan.box_bottom {
        let box_bounds = Bounds {
            left: outer_bounds_x.0,
            right: outer_bounds_x.1,
            top: plan.box_top,
            bottom: plan.box_bottom,
        };
        if let Some(fill) = style.box_fill {
            backgrounds.push((box_bounds, fill));
        }
        if style.box_border_mm > 0.0 {
            let bw = style.box_border_mm;
            let bc = style.box_border_color;
            if total_slices <= 1 {
                frames.push((box_bounds, bw, bc));
            } else {
                // Left and right vertical borders on every slice
                rules.push((
                    (box_bounds.left, box_bounds.top),
                    (box_bounds.left, box_bounds.bottom),
                    bw,
                    bc,
                ));
                rules.push((
                    (box_bounds.right, box_bounds.top),
                    (box_bounds.right, box_bounds.bottom),
                    bw,
                    bc,
                ));
                // Top border only on first slice
                if slice_idx == 0 {
                    rules.push((
                        (box_bounds.left, box_bounds.top),
                        (box_bounds.right, box_bounds.top),
                        bw,
                        bc,
                    ));
                }
                // Bottom border only on final slice
                if slice_idx + 1 == total_slices {
                    rules.push((
                        (box_bounds.left, box_bounds.bottom),
                        (box_bounds.right, box_bounds.bottom),
                        bw,
                        bc,
                    ));
                }
            }
        }
    }

    // 2. Vertical column rules centered in each gutter between populated columns
    if style.column_rule_mm > 0.0 && cols.len() > 1 && plan.populated_cols > 1 {
        let rule_top = plan.columns_top;
        let rule_bottom = plan.content_bottom;
        if rule_top > rule_bottom {
            for col in cols
                .iter()
                .take((plan.populated_cols - 1).min(cols.len() - 1))
            {
                let x = col.left + col.width + style.column_gap_mm * 0.5;
                rules.push((
                    (x, rule_top),
                    (x, rule_bottom),
                    style.column_rule_mm,
                    style.column_rule_color,
                ));
            }
        }
    }

    // 3. Emit text runs, horizontal rules, and continuous blockquote accent bars
    let mut active_quote_bar: Option<(f64, f64, f64)> = None; // (x, top_y, bottom_y)
    let flush_quote_bar = |bar: &mut Option<(f64, f64, f64)>,
                           rules_out: &mut Vec<PdfRuleSegment>| {
        if let Some((x, top_y, bottom_y)) = bar.take()
            && top_y > bottom_y
        {
            rules_out.push((
                (x, top_y),
                (x, bottom_y),
                0.5,
                NamedColour::from_rgb(130, 140, 155),
            ));
        }
    };

    for placed in &plan.placed {
        let line_top = placed.top_y;
        let line_bottom = line_top - placed.line.height_mm;
        match &placed.line.kind {
            VisualKind::ColumnBreak => {
                flush_quote_bar(&mut active_quote_bar, &mut rules);
            }
            VisualKind::HorizontalRule {
                thickness_mm,
                colour,
            } => {
                flush_quote_bar(&mut active_quote_bar, &mut rules);
                let y = (line_top + line_bottom) * 0.5;
                rules.push((
                    (placed.col_left, y),
                    (placed.col_left + placed.col_width, y),
                    *thickness_mm,
                    *colour,
                ));
            }
            VisualKind::Text {
                clusters,
                prefix,
                indent_left_mm,
                indent_right_mm,
                align,
                blockquote_bar,
                ascent_mm,
            } => {
                if *blockquote_bar {
                    let bar_x = placed.col_left + 1.5;
                    match active_quote_bar {
                        Some((prev_x, prev_top, _)) if (prev_x - bar_x).abs() < 0.1 => {
                            active_quote_bar = Some((prev_x, prev_top, line_bottom));
                        }
                        _ => {
                            flush_quote_bar(&mut active_quote_bar, &mut rules);
                            active_quote_bar = Some((bar_x, line_top, line_bottom));
                        }
                    }
                } else {
                    flush_quote_bar(&mut active_quote_bar, &mut rules);
                }

                let baseline_mm = line_top - *ascent_mm;
                let text_left = placed.col_left + *indent_left_mm;
                let avail_w = placed.col_width - *indent_left_mm - *indent_right_mm;

                if let Some(pref) = prefix {
                    let pref_left = placed.col_left + 1.0;
                    push_positioned_run(
                        &mut groups,
                        pref.font_spec,
                        pref.size_pt,
                        pref.colour,
                        pref.text.clone(),
                        pref_left,
                        baseline_mm,
                        pref.width_mm,
                        line_top,
                        line_bottom,
                    );
                }

                if clusters.is_empty() {
                    continue;
                }

                let natural_w: f64 = clusters.iter().map(|c| c.width_mm).sum::<f64>()
                    + clusters
                        .iter()
                        .take(clusters.len().saturating_sub(1))
                        .map(|c| c.space_after_mm)
                        .sum::<f64>();

                let use_justified = *align == LineAlign::Justified
                    && clusters.len() >= 2
                    && natural_w >= avail_w * 0.55
                    && natural_w < avail_w;

                if use_justified {
                    let extra_per_gap = (avail_w - natural_w) / (clusters.len() - 1) as f64;
                    let mut x = text_left;
                    for (idx, cluster) in clusters.iter().enumerate() {
                        for frag in &cluster.fragments {
                            push_positioned_run(
                                &mut groups,
                                frag.font_spec,
                                frag.size_pt,
                                frag.colour,
                                frag.text.clone(),
                                x,
                                baseline_mm,
                                frag.width_mm,
                                line_top,
                                line_bottom,
                            );
                            x += frag.width_mm;
                        }
                        if idx + 1 < clusters.len() {
                            x += cluster.space_after_mm + extra_per_gap;
                        }
                    }
                } else {
                    let start_x = match align {
                        LineAlign::Left | LineAlign::Justified => text_left,
                        LineAlign::Center => text_left + (avail_w - natural_w) * 0.5,
                        LineAlign::Right => text_left + (avail_w - natural_w),
                    };
                    // Coalesce contiguous runs with the same style on this line for clean PDF text extraction
                    let mut run_spec: Option<(FontSpec, f64, NamedColour, f64, String, f64)> = None;
                    let mut x = start_x;
                    for (c_idx, cluster) in clusters.iter().enumerate() {
                        for frag in &cluster.fragments {
                            match &mut run_spec {
                                Some((spec, sz, col, _, buf, w))
                                    if *spec == frag.font_spec
                                        && (*sz - frag.size_pt).abs() < 1e-6
                                        && *col == frag.colour =>
                                {
                                    buf.push_str(&frag.text);
                                    *w += frag.width_mm;
                                }
                                _ => {
                                    if let Some((spec, sz, col, rx, buf, w)) = run_spec.take() {
                                        push_positioned_run(
                                            &mut groups,
                                            spec,
                                            sz,
                                            col,
                                            buf,
                                            rx,
                                            baseline_mm,
                                            w,
                                            line_top,
                                            line_bottom,
                                        );
                                    }
                                    run_spec = Some((
                                        frag.font_spec,
                                        frag.size_pt,
                                        frag.colour,
                                        x,
                                        frag.text.clone(),
                                        frag.width_mm,
                                    ));
                                }
                            }
                            x += frag.width_mm;
                        }
                        if c_idx + 1 < clusters.len() {
                            let next_first = clusters[c_idx + 1].fragments.first();
                            let same_style = matches!(
                                (&run_spec, next_first),
                                (Some((spec, sz, col, _, _, _)), Some(nf))
                                    if *spec == nf.font_spec
                                        && (*sz - nf.size_pt).abs() < 1e-6
                                        && *col == nf.colour
                            );
                            if same_style && let Some((_, _, _, _, buf, w)) = &mut run_spec {
                                buf.push(' ');
                                *w += cluster.space_after_mm;
                            } else if let Some((spec, sz, col, rx, buf, w)) = run_spec.take() {
                                push_positioned_run(
                                    &mut groups,
                                    spec,
                                    sz,
                                    col,
                                    buf,
                                    rx,
                                    baseline_mm,
                                    w,
                                    line_top,
                                    line_bottom,
                                );
                            }
                            x += cluster.space_after_mm;
                        }
                    }
                    if let Some((spec, sz, col, rx, buf, w)) = run_spec.take() {
                        push_positioned_run(
                            &mut groups,
                            spec,
                            sz,
                            col,
                            buf,
                            rx,
                            baseline_mm,
                            w,
                            line_top,
                            line_bottom,
                        );
                    }
                }
            }
        }
    }
    flush_quote_bar(&mut active_quote_bar, &mut rules);

    let mut text = Vec::with_capacity(groups.len());
    for group in groups {
        let sample = group.lines.first().map(|l| l.text.as_str()).unwrap_or("x");
        let measured = MeasuredText::new(group.token, group.size_pt, sample)?;
        text.push(PositionedStampText {
            measured,
            colour: group.colour,
            lines: group.lines,
            bounds: group.bounds,
        });
    }

    Ok(RenderedPageSlice {
        text,
        backgrounds,
        frames,
        rules,
        bottom_y_mm: plan.box_bottom,
    })
}
