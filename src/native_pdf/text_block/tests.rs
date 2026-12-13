use super::*;
use crate::native_pdf::colour::NamedColour;
use crate::native_pdf::document::Bounds;

fn us_letter_content_bounds() -> Bounds {
    // US Letter 215.9 x 279.4 mm with 15 mm margins
    Bounds {
        left: 15.0,
        right: 200.9,
        bottom: 15.0,
        top: 264.4,
    }
}

#[test]
fn parse_header_options_defaults_and_full_parameters() -> Result<()> {
    let default_style = parse_header_options("", NamedColour::BLACK)?;
    assert_eq!(default_style.font, "TN");
    assert!((default_style.size_pt - 11.0).abs() < 1e-6);
    assert_eq!(default_style.align, TextBlockAlign::Left);
    assert_eq!(default_style.format, TextBlockFormat::Markdown);
    assert_eq!(default_style.column_ratios, vec![1.0]);
    assert_eq!(default_style.column_flow, ColumnFlow::Balanced);
    assert!(!default_style.title_span);
    assert!(!default_style.has_box());
    assert!(!default_style.keep_together);

    let custom = parse_header_options(
        r#"font=HN size=10.5 align=JUSTIFIED colour="rgb(30, 74, 122)" line_spacing=1.35 pad_l=4.0 pad_r=5.0 vspace=6.0 columns=60:40 column_gap=7.5 column_flow=manual column_rule=0.2 column_rule_colour=#CCCCCC title_span=true box_border=0.3 box_border_colour=navy box_fill=#F8FAFC box_pad=4.5 keep_together=true"#,
        NamedColour::BLACK,
    )?;
    assert_eq!(custom.font, "HN");
    assert!((custom.size_pt - 10.5).abs() < 1e-6);
    assert_eq!(custom.align, TextBlockAlign::Justified);
    assert_eq!(custom.color, NamedColour::from_rgb(30, 74, 122));
    assert!((custom.line_spacing - 1.35).abs() < 1e-6);
    assert!((custom.pad_l_mm - 4.0).abs() < 1e-6);
    assert!((custom.pad_r_mm - 5.0).abs() < 1e-6);
    assert!((custom.vspace_mm - 6.0).abs() < 1e-6);
    assert_eq!(custom.column_ratios.len(), 2);
    assert!((custom.column_ratios[0] - 0.6).abs() < 1e-6);
    assert!((custom.column_ratios[1] - 0.4).abs() < 1e-6);
    assert!((custom.column_gap_mm - 7.5).abs() < 1e-6);
    assert_eq!(custom.column_flow, ColumnFlow::Manual);
    assert!((custom.column_rule_mm - 0.2).abs() < 1e-6);
    assert!(custom.title_span);
    assert!(custom.has_box());
    assert_eq!(
        custom.box_fill,
        Some(NamedColour::from_rgb(0xF8, 0xFA, 0xFC))
    );
    assert!(custom.keep_together);

    // 3-column ratios & box_fill=none
    let three = parse_header_options("columns=30:40:30 box_fill=none", NamedColour::BLACK)?;
    assert_eq!(three.column_ratios.len(), 3);
    assert!((three.column_ratios[1] - 0.4).abs() < 1e-6);
    assert!(three.box_fill.is_none());
    Ok(())
}

#[test]
fn parse_header_options_rejects_invalid_inputs() {
    for bad in [
        "unknown_key=123",
        "font=ZZ",
        "size=0",
        "size=-5",
        "align=DIAGONAL",
        "line_spacing=0.5",
        "line_spacing=4.0",
        "columns=4",
        "columns=50:30",
        "columns=50:0:50",
        "column_flow=zigzag",
        "title_span=maybe",
        "color=\"unterminated",
        "baretoken",
    ] {
        assert!(
            parse_header_options(bad, NamedColour::BLACK).is_err(),
            "Expected `{bad}` to fail parsing"
        );
    }
}

#[test]
fn markdown_parser_handles_blocks_inline_spans_and_escapes() {
    let md = r#"
# Postal History of Switzerland

Before 1849, **Zürich** and *Geneva* issued ***rare classics*** with `Post` markings and \*escaped\* stars.

---

## Milestones
- **1843**: Cantonal issues
* **1849**: Federal administration
1. First Rayon series
2. Second Rayon series

> Collector note: *early* Rayon stamps exist framed and unframed.

\:::column
:::column
Second column text
"#;
    let items = parse_body(md, TextBlockFormat::Markdown);
    assert!(matches!(items[0], TextBlockItem::Heading { level: 1, .. }));
    assert!(matches!(items[1], TextBlockItem::Paragraph { .. }));
    assert!(matches!(items[2], TextBlockItem::HorizontalRule));
    assert!(matches!(items[3], TextBlockItem::Heading { level: 2, .. }));
    assert!(matches!(items[4], TextBlockItem::BulletItem { .. }));
    assert!(matches!(items[5], TextBlockItem::BulletItem { .. }));
    assert!(matches!(items[6], TextBlockItem::NumberedItem { ref label, .. } if label == "1."));
    assert!(matches!(items[7], TextBlockItem::NumberedItem { ref label, .. } if label == "2."));
    assert!(matches!(items[8], TextBlockItem::Blockquote { .. }));
    // Escaped `\:::column` became literal paragraph text, followed by real `ColumnBreak`
    assert!(matches!(
        items[9],
        TextBlockItem::Paragraph { ref spans } if spans.iter().any(|s| s.text.contains(":::column"))
    ));
    assert!(matches!(items[10], TextBlockItem::ColumnBreak));
    assert!(matches!(items[11], TextBlockItem::Paragraph { .. }));

    // Inspect inline spans in paragraph 1
    if let TextBlockItem::Paragraph { spans } = &items[1] {
        assert!(
            spans
                .iter()
                .any(|s| s.bold && !s.italic && s.text.contains("Zürich"))
        );
        assert!(
            spans
                .iter()
                .any(|s| !s.bold && s.italic && s.text.contains("Geneva"))
        );
        assert!(
            spans
                .iter()
                .any(|s| s.bold && s.italic && s.text.contains("rare classics"))
        );
        assert!(spans.iter().any(|s| s.code && s.text == "Post"));
        assert!(
            spans
                .iter()
                .any(|s| !s.italic && s.text.contains("*escaped*"))
        );
    } else {
        panic!("Expected Paragraph at index 1");
    }
}

#[test]
fn justified_alignment_reaches_right_edge_on_wrapped_lines() -> Result<()> {
    let bounds = us_letter_content_bounds();
    let style = parse_header_options(
        "font=TN size=11 align=JUSTIFIED pad_l=10.0 pad_r=10.0",
        NamedColour::BLACK,
    )?;
    let body = "The federal postal administration of Switzerland unified cantonal postal services \
                in 1849 and issued its first federal adhesive postage stamps in 1850 across all cantons \
                using lithographic plates engraved in Bern by Carl Durheim for domestic mail.";
    let layout = layout_text_block(&style, body, bounds, bounds.top)?;
    assert_eq!(layout.slices.len(), 1);
    let slice = &layout.slices[0];
    let target_left = bounds.left + 10.0;
    let target_right = bounds.right - 10.0;

    // Group positioned runs by baseline_mm (rounded to 0.01 mm)
    let mut rows: Vec<(f64, Vec<&PositionedTextLine>)> = Vec::new();
    for group in &slice.text {
        for line in &group.lines {
            if let Some(entry) = rows
                .iter_mut()
                .find(|(y, _)| (*y - line.baseline_mm).abs() < 0.05)
            {
                entry.1.push(line);
            } else {
                rows.push((line.baseline_mm, vec![line]));
            }
        }
    }
    rows.sort_by(|a, b| b.0.total_cmp(&a.0));
    assert!(rows.len() >= 2, "Expected at least 2 wrapped lines");

    // First (non-final) line should start at target_left and end within 0.05 mm of target_right
    let first_row = &rows[0].1;
    let min_x = first_row
        .iter()
        .map(|l| l.left_mm)
        .fold(f64::INFINITY, f64::min);
    let max_x = first_row
        .iter()
        .map(|l| l.left_mm + l.width_mm)
        .fold(f64::NEG_INFINITY, f64::max);
    assert!(
        (min_x - target_left).abs() < 0.05,
        "left edge mismatch: {min_x} vs {target_left}"
    );
    assert!(
        (max_x - target_right).abs() < 0.05,
        "justified right edge mismatch: {max_x} vs {target_right}"
    );
    Ok(())
}

#[test]
fn balanced_two_column_with_title_span_and_rule() -> Result<()> {
    let bounds = us_letter_content_bounds();
    let style = parse_header_options(
        "font=TN size=10 align=JUSTIFIED columns=2 column_gap=6.0 column_flow=balanced column_rule=0.15 title_span=true",
        NamedColour::BLACK,
    )?;
    let para = "Early Swiss cantonal and federal stamps represent a landmark chapter in nineteenth-century \
                European philately, transitioning smoothly from cantonal administration to unified national service.";
    let body = format!("# Postal History of Switzerland\n\n{para}\n\n{para}\n\n{para}\n\n{para}");
    let layout = layout_text_block(&style, &body, bounds, bounds.top)?;
    assert_eq!(layout.slices.len(), 1);
    let slice = &layout.slices[0];

    // Expect 1 vertical column rule centered horizontally in the content area
    let mid_x = (bounds.left + bounds.right) * 0.5;
    assert_eq!(slice.rules.len(), 1, "Expected 1 vertical column rule");
    let ((x1, y1), (x2, y2), width_mm, _) = slice.rules[0];
    assert!((x1 - mid_x).abs() < 0.1 && (x2 - mid_x).abs() < 0.1);
    assert!((width_mm - 0.15).abs() < 1e-6);
    assert!(y1 > y2);

    // Balanced columns should consume significantly less than half the page height
    let used_h = bounds.top - slice.bottom_y_mm;
    assert!(
        used_h < (bounds.top - bounds.bottom) * 0.45,
        "Balanced 2-column block should be compact (used {used_h:.1} mm)"
    );
    Ok(())
}

#[test]
fn manual_60_40_columns_with_callout_box() -> Result<()> {
    let bounds = us_letter_content_bounds();
    let style = parse_header_options(
        "font=HN size=10 columns=60:40 column_gap=6.0 column_flow=manual box_border=0.25 box_fill=#F8FAFC box_pad=4.0",
        NamedColour::BLACK,
    )?;
    let body = "\
## Historical Context
Issued on 1 January 1850 following unification of the Swiss federal postal system across all cantons.
:::column
## Technical Details
- **Printer:** Lithography, Durheim
- **Paper:** Wove, unwatermarked
- **Perforation:** Imperforate";

    let layout = layout_text_block(&style, body, bounds, bounds.top)?;
    assert_eq!(layout.slices.len(), 1);
    let slice = &layout.slices[0];
    assert_eq!(
        slice.backgrounds.len(),
        1,
        "Expected 1 shaded callout background"
    );
    assert_eq!(
        slice.frames.len(),
        1,
        "Single-page box should emit 1 full frame"
    );

    // Verify right column text starts beyond the 60% mark of the inner width
    let inner_w = (bounds.right - bounds.left) - 8.0 - 6.0;
    let col2_expected_left = bounds.left + 4.0 + inner_w * 0.6 + 6.0;
    let has_col2_text = slice.text.iter().any(|group| {
        group
            .lines
            .iter()
            .any(|l| l.left_mm >= col2_expected_left - 0.5 && l.text.contains("Technical"))
    });
    assert!(
        has_col2_text,
        "Right column heading should appear at 60% + gap offset"
    );
    Ok(())
}

#[test]
fn keep_together_moves_short_box_to_fresh_page_when_near_bottom() -> Result<()> {
    let bounds = us_letter_content_bounds();
    let style = parse_header_options(
        "font=TN size=11 box_border=0.3 box_fill=#F0F4F8 box_pad=4.0 keep_together=true",
        NamedColour::BLACK,
    )?;
    let body = "## Collector Box\n\nLine one of a short callout note.\n\nLine two of the note.\n\nLine three of the note.";
    // Only 18 mm left on current page — too short for the box
    let layout = layout_text_block(&style, body, bounds, bounds.bottom + 18.0)?;
    assert!(
        layout.starts_on_new_page,
        "keep_together=true should move box cleanly to a new page"
    );
    assert_eq!(layout.slices.len(), 1);
    assert_eq!(layout.slices[0].frames.len(), 1);
    Ok(())
}

#[test]
fn tall_callout_box_splits_cleanly_across_pages_with_open_edges() -> Result<()> {
    let bounds = us_letter_content_bounds();
    let style = parse_header_options(
        "font=TN size=11 box_border=0.25 box_fill=#F8FAFC box_pad=4.0",
        NamedColour::BLACK,
    )?;
    let para = "Postal history paragraph repeated to fill more than one full US Letter page cleanly \
                with shaded callout background and open-bottom/open-top split frame edges across the break.";
    let body = (0..28)
        .map(|i| format!("Paragraph {}: {para}", i + 1))
        .collect::<Vec<_>>()
        .join("\n\n");
    let layout = layout_text_block(&style, &body, bounds, bounds.top)?;
    assert!(
        layout.slices.len() >= 2,
        "Expected tall callout box to paginate across >=2 pages, got {}",
        layout.slices.len()
    );
    // Split boxes use open-edge rules instead of closed 4-sided frames
    assert!(layout.slices[0].frames.is_empty());
    assert_eq!(layout.slices[0].backgrounds.len(), 1);
    // First slice has 3 border rules (left, right, top — open bottom)
    assert_eq!(layout.slices[0].rules.len(), 3);
    // Final slice has 3 border rules (left, right, bottom — open top)
    let last = layout.slices.last().ok_or("missing last slice")?;
    assert!(last.frames.is_empty());
    assert_eq!(last.rules.len(), 3);
    Ok(())
}

#[test]
fn heading_orphan_protection_moves_heading_with_following_lines() -> Result<()> {
    let bounds = us_letter_content_bounds();
    let style = parse_header_options("font=TN size=11", NamedColour::BLACK)?;
    // Start 20 mm above the page bottom with a short lead-in paragraph followed by a heading
    // and body paragraph: enough room for lead-in + heading alone, NOT lead-in + heading + 2 body lines.
    let body = "Lead-in paragraph placed near the bottom of the first page.

## Never Orphaned Heading

This body paragraph must stay attached to its heading across the page break rather than stranding the heading alone at the bottom of the first page.";
    let layout = layout_text_block(&style, body, bounds, bounds.bottom + 20.0)?;
    assert!(
        layout.slices.len() >= 2,
        "Expected 2 pages, got {}",
        layout.slices.len()
    );

    // Verify whichever page contains "Never Orphaned" also contains "attached" (or "must")
    for slice in &layout.slices {
        let all_text: String = slice
            .text
            .iter()
            .flat_map(|g| g.lines.iter().map(|l| l.text.as_str()))
            .collect::<Vec<_>>()
            .join(" ");
        if all_text.contains("Never Orphaned") {
            assert!(
                all_text.contains("must") || all_text.contains("body"),
                "Heading was orphaned without following paragraph text: {all_text}"
            );
        }
    }
    Ok(())
}

#[test]
fn legacy_paragraph_supports_multi_page_auto_pagination_and_justification() -> Result<()> {
    let bounds = us_letter_content_bounds();
    let long_para = (0..140)
        .map(|i| {
            format!(
                "Sentence {i} describes classic philatelic postal history across the nineteenth century in full detail."
            )
        })
        .collect::<Vec<_>>()
        .join(" ");
    let layout = layout_legacy_paragraph(
        "HN",
        11.0,
        TextBlockAlign::Justified,
        NamedColour::BLACK,
        5.0,
        5.0,
        3.0,
        &long_para,
        bounds,
        bounds.top,
    )?;
    assert!(
        layout.slices.len() >= 2,
        "Long legacy paragraph should auto-paginate instead of erroring"
    );
    Ok(())
}
