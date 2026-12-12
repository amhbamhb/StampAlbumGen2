use super::*;

#[test]
fn unequal_headings_use_shared_vertical_alignment_without_padding() {
    for has_image in [true, false] {
        let mut output = Vec::new();
        for (number, name, width, height) in [
            ("1", "First\\nSecond\\nThird", 30.0, 40.0),
            ("2", "Short", 50.0, 30.0),
        ] {
            let ctx = EmitContext {
                emit_width: width,
                emit_height: height,
                image_path: "images/stamp.png",
                left: "18",
                centre: "Original caption",
                right: "",
                sh_font: "HN",
                sh_size: 8,
                sh_label: "Scott",
                sgnum: number,
                stamp_name: Some(name),
                perforation: None,
                include_perforation: false,
            };
            emit_stamp(&mut output, has_image, &ctx).expect("emit stamp");
        }
        let output = String::from_utf8(output).expect("UTF-8 output");
        assert_eq!(output.matches("STAMP_HEADING_VA(").count(), 2);
        assert!(!output.contains("STAMP_HEADING("));
        assert!(output.contains("\"Scott : 1 \\n First \\n Second \\n Third\""));
        assert!(output.contains("\"Scott : 2 \\n Short\""));
        let command = if has_image {
            "STAMP_ADD_IMG"
        } else {
            "STAMP_ADD"
        };
        assert!(output.contains(&format!("{command} (30.0 40.0")));
        assert!(output.contains(&format!("{command} (50.0 30.0")));
        assert_eq!(output.matches("\"Original caption\"").count(), 2);
    }
}

#[test]
fn heading_wrapping_uses_font_metrics_and_defers_under_stamp_text_policy() {
    use crate::native_pdf::stamp_text::{ExpandedWidthLimit, StampTextPolicy, TextWidthPolicy};

    // At 6pt Helvetica, "Quotation of Thorbecke, J.R. - Coil" is ~35mm wide and
    // must fit cleanly on one line over a 39mm stamp instead of being chopped into 3.
    let legacy_heading = format_stamp_heading_with_policy(
        "StampWorld",
        "989R",
        Some("Quotation of Thorbecke, J.R. - Coil"),
        None,
        false,
        39.0,
        "HN",
        6,
        None,
    )
    .expect("heading");
    assert_eq!(
        legacy_heading,
        "StampWorld : 989R \\n Quotation of Thorbecke, J.R. - Coil"
    );

    // Narrow 25mm stamp with a longer name:
    // - WrapToFrame (25mm) wraps into more lines than ExpandFootprint (140% -> 35mm).
    // - Under any StampTextPolicy, emitted heading keeps the logical name unbroken so
    //   Native PDF wraps dynamically using real AFM metrics.
    let long_name = "Queen Juliana (1909-2004), Type 'Regina' - Coil";
    let wrap_to_frame = StampTextPolicy::new(
        TextWidthPolicy::WrapToFrame,
        ExpandedWidthLimit::new("percent", 100.0).expect("100%"),
        0.0,
        0.0,
        3.0,
    )
    .expect("wrap policy");
    let expand_140 = StampTextPolicy::new(
        TextWidthPolicy::ExpandFootprint,
        ExpandedWidthLimit::new("percent", 140.0).expect("140%"),
        0.0,
        0.0,
        3.0,
    )
    .expect("expand policy");

    let deferred = format_stamp_heading_with_policy(
        "StampWorld",
        "982R",
        Some(long_name),
        None,
        false,
        25.0,
        "HN",
        6,
        Some(&expand_140),
    )
    .expect("deferred heading");
    assert_eq!(
        deferred,
        "StampWorld : 982R \\n Queen Juliana (1909-2004), Type 'Regina' - Coil"
    );

    let lines_100 = estimate_stamp_heading_line_count_with_policy(
        "StampWorld",
        "982R",
        Some(long_name),
        None,
        false,
        25.0,
        "HN",
        6,
        Some(&wrap_to_frame),
    );
    let lines_140 = estimate_stamp_heading_line_count_with_policy(
        "StampWorld",
        "982R",
        Some(long_name),
        None,
        false,
        25.0,
        "HN",
        6,
        Some(&expand_140),
    );
    assert!(
        lines_140 < lines_100,
        "140% expanded heading ({lines_140} lines) should use fewer lines than 100% wrap_to_frame ({lines_100} lines)"
    );
}
