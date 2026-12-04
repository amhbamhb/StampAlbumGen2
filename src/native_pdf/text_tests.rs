use super::*;

#[test]
fn line_collisions_ignore_blank_lines_hints_and_touching_edges() -> Result<()> {
    let a = vec![PositionedTextLine {
        text: "A".into(),
        left_mm: 0.0,
        baseline_mm: 10.0,
        width_mm: 5.0,
    }];
    let bounds = Bounds {
        left: 0.0,
        right: 5.0,
        bottom: 9.0,
        top: 12.0,
    };
    let b = vec![PositionedTextLine {
        left_mm: 5.0,
        ..a[0].clone()
    }];
    assert!(!text_lines_overlap(&a, bounds, &b, bounds)?);
    let b = vec![PositionedTextLine {
        left_mm: 4.0,
        ..a[0].clone()
    }];
    assert!(text_lines_overlap(&a, bounds, &b, bounds)?);
    let b = vec![PositionedTextLine {
        baseline_mm: 13.0,
        ..a[0].clone()
    }];
    let upper = Bounds {
        bottom: 12.0,
        top: 15.0,
        ..bounds
    };
    assert!(!text_lines_overlap(&a, bounds, &b, upper)?);
    let b = vec![PositionedTextLine {
        text: " ".into(),
        ..a[0].clone()
    }];
    assert!(!text_lines_overlap(&a, bounds, &b, bounds)?);
    let b = vec![
        PositionedTextLine {
            text: " ".into(),
            baseline_mm: 15.0,
            ..a[0].clone()
        },
        PositionedTextLine {
            text: "B".into(),
            baseline_mm: 5.0,
            ..a[0].clone()
        },
    ];
    assert!(!text_lines_overlap(
        &a,
        bounds,
        &b,
        Bounds {
            bottom: 4.0,
            top: 17.0,
            ..bounds
        }
    )?);
    Ok(())
}
