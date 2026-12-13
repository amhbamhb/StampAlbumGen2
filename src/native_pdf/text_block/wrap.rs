use super::markdown::{InlineSpan, TextBlockItem};
use super::metrics::{FontSpec, font_metrics_mm, measure_width_mm};
use super::options::{TextBlockAlign, TextBlockStyle, sanitize_for_winansi_text};
use crate::native_pdf::{Result, colour::NamedColour};

// ---------------------------------------------------------------------------
// Span-aware wrapping, WordCluster tokenization, and VisualLine representation
// ---------------------------------------------------------------------------

#[derive(Clone, Debug)]
pub(super) struct StyledFragment {
    pub(super) text: String,
    pub(super) font_spec: FontSpec,
    pub(super) size_pt: f64,
    pub(super) colour: NamedColour,
    pub(super) width_mm: f64,
    pub(super) ascent_mm: f64,
}

#[derive(Clone, Debug)]
pub(super) struct WordCluster {
    pub(super) fragments: Vec<StyledFragment>,
    pub(super) width_mm: f64,
    /// Space width following this cluster in natural flow.
    pub(super) space_after_mm: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum LineAlign {
    Left,
    Center,
    Right,
    Justified,
}

#[derive(Clone, Debug)]
pub(super) enum VisualKind {
    Text {
        clusters: Vec<WordCluster>,
        prefix: Option<StyledFragment>,
        indent_left_mm: f64,
        indent_right_mm: f64,
        align: LineAlign,
        blockquote_bar: bool,
        ascent_mm: f64,
    },
    HorizontalRule {
        thickness_mm: f64,
        colour: NamedColour,
    },
    ColumnBreak,
}

#[derive(Clone, Debug)]
pub(super) struct VisualLine {
    pub(super) kind: VisualKind,
    pub(super) height_mm: f64,
    pub(super) space_before_mm: f64,
    pub(super) space_after_mm: f64,
    pub(super) is_heading: bool,
    pub(super) block_id: usize,
}

pub(super) fn build_word_clusters(
    spans: &[InlineSpan],
    base_font: FontSpec,
    size_pt: f64,
    colour: NamedColour,
    force_bold: bool,
    force_italic: bool,
) -> Result<Vec<WordCluster>> {
    let mut clusters: Vec<WordCluster> = Vec::new();
    let mut current_frags: Vec<StyledFragment> = Vec::new();
    let mut current_width = 0.0;
    let mut last_space_mm = measure_width_mm(" ", base_font, size_pt);

    let flush_cluster = |frags: &mut Vec<StyledFragment>,
                         width: &mut f64,
                         space_mm: f64,
                         out: &mut Vec<WordCluster>| {
        if !frags.is_empty() {
            out.push(WordCluster {
                fragments: std::mem::take(frags),
                width_mm: *width,
                space_after_mm: space_mm,
            });
            *width = 0.0;
        }
    };

    for span in spans {
        let spec = base_font.resolve(
            span.bold || force_bold,
            span.italic || force_italic,
            span.code,
        );
        let eff_size = if span.code { size_pt * 0.94 } else { size_pt };
        let metrics = font_metrics_mm(spec, eff_size)?;
        let space_w = measure_width_mm(" ", spec, eff_size);
        let mut token = String::new();
        for ch in span.text.chars() {
            if ch.is_whitespace() {
                if !token.is_empty() {
                    let w = measure_width_mm(&token, spec, eff_size);
                    current_width += w;
                    current_frags.push(StyledFragment {
                        text: std::mem::take(&mut token),
                        font_spec: spec,
                        size_pt: eff_size,
                        colour,
                        width_mm: w,
                        ascent_mm: metrics.ascent_mm,
                    });
                    last_space_mm = space_w;
                }
                flush_cluster(
                    &mut current_frags,
                    &mut current_width,
                    last_space_mm,
                    &mut clusters,
                );
            } else {
                token.push(ch);
            }
        }
        if !token.is_empty() {
            let w = measure_width_mm(&token, spec, eff_size);
            current_width += w;
            current_frags.push(StyledFragment {
                text: token,
                font_spec: spec,
                size_pt: eff_size,
                colour,
                width_mm: w,
                ascent_mm: metrics.ascent_mm,
            });
            last_space_mm = space_w;
        }
    }
    flush_cluster(
        &mut current_frags,
        &mut current_width,
        last_space_mm,
        &mut clusters,
    );
    Ok(clusters)
}

pub(super) fn split_overlong_cluster(
    cluster: WordCluster,
    avail_w: f64,
) -> Result<Vec<WordCluster>> {
    if cluster.width_mm <= avail_w {
        return Ok(vec![cluster]);
    }
    let mut result = Vec::new();
    let mut cur_frags: Vec<StyledFragment> = Vec::new();
    let mut cur_w = 0.0;
    let space_after = cluster.space_after_mm;

    for frag in cluster.fragments {
        let mut piece = String::new();
        let mut piece_w = 0.0;
        for ch in frag.text.chars() {
            let mut next_piece = piece.clone();
            next_piece.push(ch);
            let next_piece_w = measure_width_mm(&next_piece, frag.font_spec, frag.size_pt);
            if cur_w + next_piece_w > avail_w {
                if !piece.is_empty() {
                    cur_frags.push(StyledFragment {
                        text: std::mem::take(&mut piece),
                        font_spec: frag.font_spec,
                        size_pt: frag.size_pt,
                        colour: frag.colour,
                        width_mm: piece_w,
                        ascent_mm: frag.ascent_mm,
                    });
                    cur_w += piece_w;
                }
                if !cur_frags.is_empty() {
                    result.push(WordCluster {
                        fragments: std::mem::take(&mut cur_frags),
                        width_mm: cur_w,
                        space_after_mm: 0.0,
                    });
                    cur_w = 0.0;
                }
                let mut buf = [0u8; 4];
                let ch_s = ch.encode_utf8(&mut buf);
                let single_w = measure_width_mm(ch_s, frag.font_spec, frag.size_pt);
                if single_w > avail_w {
                    return Err("Text block column width is narrower than a single glyph".into());
                }
                piece.push(ch);
                piece_w = single_w;
            } else {
                piece = next_piece;
                piece_w = next_piece_w;
            }
        }
        if !piece.is_empty() {
            cur_frags.push(StyledFragment {
                text: piece,
                font_spec: frag.font_spec,
                size_pt: frag.size_pt,
                colour: frag.colour,
                width_mm: piece_w,
                ascent_mm: frag.ascent_mm,
            });
            cur_w += piece_w;
        }
    }
    if !cur_frags.is_empty() {
        result.push(WordCluster {
            fragments: cur_frags,
            width_mm: cur_w,
            space_after_mm: space_after,
        });
    }
    Ok(result)
}

pub(super) fn wrap_clusters_to_lines(
    clusters: Vec<WordCluster>,
    avail_w: f64,
) -> Result<Vec<Vec<WordCluster>>> {
    if !avail_w.is_finite() || avail_w <= 1.0 {
        return Err("Text block column width leaves no room for text".into());
    }
    let mut expanded = Vec::with_capacity(clusters.len());
    for cluster in clusters {
        if cluster.width_mm > avail_w {
            expanded.extend(split_overlong_cluster(cluster, avail_w)?);
        } else {
            expanded.push(cluster);
        }
    }
    let mut lines: Vec<Vec<WordCluster>> = Vec::new();
    let mut cur_line: Vec<WordCluster> = Vec::new();
    let mut cur_w = 0.0;
    for cluster in expanded {
        if cur_line.is_empty() {
            cur_w = cluster.width_mm;
            cur_line.push(cluster);
        } else {
            let gap = cur_line.last().map(|c| c.space_after_mm).unwrap_or(0.0);
            if cur_w + gap + cluster.width_mm <= avail_w + 1e-6 {
                cur_w += gap + cluster.width_mm;
                cur_line.push(cluster);
            } else {
                lines.push(std::mem::take(&mut cur_line));
                cur_w = cluster.width_mm;
                cur_line.push(cluster);
            }
        }
    }
    if !cur_line.is_empty() {
        lines.push(cur_line);
    }
    Ok(lines)
}

pub(super) fn wrap_block_item(
    item: &TextBlockItem,
    block_id: usize,
    style: &TextBlockStyle,
    base_font: FontSpec,
    base_line_h: f64,
    col_w: f64,
    paragraph_gap_factor: f64,
) -> Result<Vec<VisualLine>> {
    match item {
        TextBlockItem::ColumnBreak => Ok(vec![VisualLine {
            kind: VisualKind::ColumnBreak,
            height_mm: 0.0,
            space_before_mm: 0.0,
            space_after_mm: 0.0,
            is_heading: false,
            block_id,
        }]),
        TextBlockItem::HorizontalRule => Ok(vec![VisualLine {
            kind: VisualKind::HorizontalRule {
                thickness_mm: 0.25,
                colour: NamedColour::from_rgb(160, 160, 160),
            },
            height_mm: 0.3,
            space_before_mm: base_line_h * 0.55,
            space_after_mm: base_line_h * 0.55,
            is_heading: false,
            block_id,
        }]),
        TextBlockItem::Heading { level, spans } => {
            let (scale, before_f, after_f) = match level {
                1 => (1.45, 0.75, 0.35),
                2 => (1.25, 0.65, 0.28),
                _ => (1.10, 0.50, 0.22),
            };
            let h_size = style.size_pt * scale;
            let h_spec = base_font.resolve(true, false, false);
            let h_metrics = font_metrics_mm(h_spec, h_size)?;
            let line_h = h_metrics.natural_line_advance_mm * style.line_spacing;
            let clusters = build_word_clusters(spans, base_font, h_size, style.color, true, false)?;
            let wrapped = wrap_clusters_to_lines(clusters, col_w)?;
            let h_align = match style.align {
                TextBlockAlign::Center => LineAlign::Center,
                TextBlockAlign::Right => LineAlign::Right,
                TextBlockAlign::Left | TextBlockAlign::Justified => LineAlign::Left,
            };
            let count = wrapped.len();
            let mut out = Vec::with_capacity(count);
            for (idx, line_clusters) in wrapped.into_iter().enumerate() {
                let ascent = max_cluster_ascent(&line_clusters, h_metrics.ascent_mm);
                out.push(VisualLine {
                    kind: VisualKind::Text {
                        clusters: line_clusters,
                        prefix: None,
                        indent_left_mm: 0.0,
                        indent_right_mm: 0.0,
                        align: h_align,
                        blockquote_bar: false,
                        ascent_mm: ascent,
                    },
                    height_mm: line_h,
                    space_before_mm: if idx == 0 {
                        base_line_h * before_f
                    } else {
                        0.0
                    },
                    space_after_mm: if idx + 1 == count {
                        base_line_h * after_f
                    } else {
                        0.0
                    },
                    is_heading: true,
                    block_id,
                });
            }
            Ok(out)
        }
        TextBlockItem::Paragraph { spans } => {
            let metrics = font_metrics_mm(base_font, style.size_pt)?;
            let line_h = metrics.natural_line_advance_mm * style.line_spacing;
            let clusters =
                build_word_clusters(spans, base_font, style.size_pt, style.color, false, false)?;
            let wrapped = wrap_clusters_to_lines(clusters, col_w)?;
            let count = wrapped.len();
            let mut out = Vec::with_capacity(count);
            for (idx, line_clusters) in wrapped.into_iter().enumerate() {
                let is_last = idx + 1 == count;
                let align = resolve_line_align(style.align, is_last);
                let ascent = max_cluster_ascent(&line_clusters, metrics.ascent_mm);
                out.push(VisualLine {
                    kind: VisualKind::Text {
                        clusters: line_clusters,
                        prefix: None,
                        indent_left_mm: 0.0,
                        indent_right_mm: 0.0,
                        align,
                        blockquote_bar: false,
                        ascent_mm: ascent,
                    },
                    height_mm: line_h,
                    space_before_mm: if idx == 0 {
                        base_line_h * paragraph_gap_factor
                    } else {
                        0.0
                    },
                    space_after_mm: 0.0,
                    is_heading: false,
                    block_id,
                });
            }
            Ok(out)
        }
        TextBlockItem::BulletItem { spans } => {
            let indent = (style.size_pt * 0.45).clamp(3.8, 7.0);
            let avail_w = col_w - indent;
            if avail_w <= 2.0 {
                return Err("Text block column width is too narrow for list items".into());
            }
            let metrics = font_metrics_mm(base_font, style.size_pt)?;
            let line_h = metrics.natural_line_advance_mm * style.line_spacing;
            let bullet_text = sanitize_for_winansi_text("\u{2022}");
            let bullet_w = measure_width_mm(&bullet_text, base_font, style.size_pt);
            let clusters =
                build_word_clusters(spans, base_font, style.size_pt, style.color, false, false)?;
            let wrapped = wrap_clusters_to_lines(clusters, avail_w)?;
            let count = wrapped.len();
            let mut out = Vec::with_capacity(count);
            for (idx, line_clusters) in wrapped.into_iter().enumerate() {
                let is_last = idx + 1 == count;
                let align = resolve_line_align(style.align, is_last);
                let ascent = max_cluster_ascent(&line_clusters, metrics.ascent_mm);
                let prefix = if idx == 0 {
                    Some(StyledFragment {
                        text: bullet_text.clone(),
                        font_spec: base_font,
                        size_pt: style.size_pt,
                        colour: style.color,
                        width_mm: bullet_w,
                        ascent_mm: metrics.ascent_mm,
                    })
                } else {
                    None
                };
                out.push(VisualLine {
                    kind: VisualKind::Text {
                        clusters: line_clusters,
                        prefix,
                        indent_left_mm: indent,
                        indent_right_mm: 0.0,
                        align,
                        blockquote_bar: false,
                        ascent_mm: ascent,
                    },
                    height_mm: line_h,
                    space_before_mm: if idx == 0 { base_line_h * 0.18 } else { 0.0 },
                    space_after_mm: 0.0,
                    is_heading: false,
                    block_id,
                });
            }
            Ok(out)
        }
        TextBlockItem::NumberedItem { label, spans } => {
            let label_clean = sanitize_for_winansi_text(label);
            let label_w = measure_width_mm(&label_clean, base_font, style.size_pt);
            let indent = (label_w + 1.8).max((style.size_pt * 0.55).clamp(5.0, 9.0));
            let avail_w = col_w - indent;
            if avail_w <= 2.0 {
                return Err("Text block column width is too narrow for numbered lists".into());
            }
            let metrics = font_metrics_mm(base_font, style.size_pt)?;
            let line_h = metrics.natural_line_advance_mm * style.line_spacing;
            let clusters =
                build_word_clusters(spans, base_font, style.size_pt, style.color, false, false)?;
            let wrapped = wrap_clusters_to_lines(clusters, avail_w)?;
            let count = wrapped.len();
            let mut out = Vec::with_capacity(count);
            for (idx, line_clusters) in wrapped.into_iter().enumerate() {
                let is_last = idx + 1 == count;
                let align = resolve_line_align(style.align, is_last);
                let ascent = max_cluster_ascent(&line_clusters, metrics.ascent_mm);
                let prefix = if idx == 0 {
                    Some(StyledFragment {
                        text: label_clean.clone(),
                        font_spec: base_font,
                        size_pt: style.size_pt,
                        colour: style.color,
                        width_mm: label_w,
                        ascent_mm: metrics.ascent_mm,
                    })
                } else {
                    None
                };
                out.push(VisualLine {
                    kind: VisualKind::Text {
                        clusters: line_clusters,
                        prefix,
                        indent_left_mm: indent,
                        indent_right_mm: 0.0,
                        align,
                        blockquote_bar: false,
                        ascent_mm: ascent,
                    },
                    height_mm: line_h,
                    space_before_mm: if idx == 0 { base_line_h * 0.18 } else { 0.0 },
                    space_after_mm: 0.0,
                    is_heading: false,
                    block_id,
                });
            }
            Ok(out)
        }
        TextBlockItem::Blockquote { spans } => {
            let indent_l = 5.0;
            let indent_r = 2.0;
            let avail_w = col_w - indent_l - indent_r;
            if avail_w <= 2.0 {
                return Err("Text block column width is too narrow for blockquotes".into());
            }
            let q_spec = base_font.resolve(false, true, false);
            let metrics = font_metrics_mm(q_spec, style.size_pt)?;
            let line_h = metrics.natural_line_advance_mm * style.line_spacing;
            let clusters =
                build_word_clusters(spans, base_font, style.size_pt, style.color, false, true)?;
            let wrapped = wrap_clusters_to_lines(clusters, avail_w)?;
            let count = wrapped.len();
            let mut out = Vec::with_capacity(count);
            for (idx, line_clusters) in wrapped.into_iter().enumerate() {
                let is_last = idx + 1 == count;
                let align = resolve_line_align(style.align, is_last);
                let ascent = max_cluster_ascent(&line_clusters, metrics.ascent_mm);
                out.push(VisualLine {
                    kind: VisualKind::Text {
                        clusters: line_clusters,
                        prefix: None,
                        indent_left_mm: indent_l,
                        indent_right_mm: indent_r,
                        align,
                        blockquote_bar: true,
                        ascent_mm: ascent,
                    },
                    height_mm: line_h,
                    space_before_mm: if idx == 0 { base_line_h * 0.45 } else { 0.0 },
                    space_after_mm: if is_last { base_line_h * 0.45 } else { 0.0 },
                    is_heading: false,
                    block_id,
                });
            }
            Ok(out)
        }
    }
}

pub(super) fn resolve_line_align(align: TextBlockAlign, is_last_line: bool) -> LineAlign {
    match align {
        TextBlockAlign::Left => LineAlign::Left,
        TextBlockAlign::Center => LineAlign::Center,
        TextBlockAlign::Right => LineAlign::Right,
        TextBlockAlign::Justified => {
            if is_last_line {
                LineAlign::Left
            } else {
                LineAlign::Justified
            }
        }
    }
}

pub(super) fn max_cluster_ascent(clusters: &[WordCluster], fallback: f64) -> f64 {
    clusters
        .iter()
        .flat_map(|c| c.fragments.iter())
        .map(|f| f.ascent_mm)
        .fold(fallback, f64::max)
}
