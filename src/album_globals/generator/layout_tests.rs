use super::*;

#[test]
fn header_measurement_matches_font_spacing_and_explicit_breaks() {
    assert!(
        (page_text_height("PAGE_TEXT_CENTRE (HN 8 \"Series\" 1.0)", 0.0)
            - (8.0 * 25.4 / 72.0 + 1.0))
            .abs()
            < 0.001
    );
    assert!(
        (page_text_height("PAGE_TEXT_CENTRE (HN 8 \"A\\nB\" 2.0)", 0.0)
            - (16.0 * 25.4 / 72.0 + 2.0))
            .abs()
            < 0.001
    );
    assert_eq!(page_text_height("# comment", 3.0), 3.0);
}

#[test]
fn header_spacing_is_numeric_even_with_a_legacy_marker() {
    let config = crate::config::Config {
        page_vspace_marker: Some("legacy-marker".to_string()),
        ..Default::default()
    };
    let mut output = Vec::new();
    let height = write_header_block(
        &mut output,
        &[("PAGE_TEXT_CENTRE (HN 8 \"Series\" 1.0)".to_string(), 4.0)],
        1.0,
        2.0,
        &config,
    )
    .expect("write header");
    let output = String::from_utf8(output).expect("UTF-8 output");
    assert_eq!(height, 7.0);
    assert!(output.starts_with("PAGE_VSPACE (1)\n"));
    assert!(output.ends_with("PAGE_VSPACE (2)\n"));
    assert!(output.contains("# HEADER_HEIGHT mm=4.0000"));
    assert!(!output.contains("legacy-marker"));
}
