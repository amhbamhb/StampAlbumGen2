use super::{clean_text, sanitize_filename};

#[test]
fn clean_text_preserves_exact_legacy_output_across_edge_cases() {
    let cases = [
        ("", ""),
        ("   \t\r\n  ", ""),
        ("Plain ASCII 123", "Plain ASCII 123"),
        (
            "  Multiple   spaces\tand\nlines\r\nhere  ",
            "Multiple spaces and lines here",
        ),
        ("Quote \"Hello\" World", "Quote 'Hello' World"),
        ("11⅝", "11 5/8"),
        ("13½ x 14¼", "13 1/2 x 14 1/4"),
        ("½c", "1/2c"),
        ("Â£5 Â€10 â¥100 $1", "£5 €10 ¥100 $1"),
        ("12Â½c", "12 1/2c"),
        ("Stray Â and â removed", "Stray and removed"),
        (
            "Series 001 — Commemorative ½ Issue",
            "Series 001   Commemorative 1/2 Issue",
        ),
        ("—leading and trailing—", " leading and trailing "),
        ("Café naïve", "Caf  na ve"),
        ("1⅓ 2⅔ 3⅛ 4⅜ 5¾ 6⅞", "1 1/3 2 2/3 3 1/8 4 3/8 5 3/4 6 7/8"),
        ("non\u{00A0}breaking  space", "non breaking space"),
    ];

    for (input, expected) in cases {
        assert_eq!(
            clean_text(input),
            expected,
            "clean_text mismatch for input: {input:?}"
        );
    }
}

#[test]
fn sanitize_filename_replaces_unsafe_chars() {
    assert_eq!(
        sanitize_filename("a/b:c*d?e\"f<g>h|i\\j"),
        "afbccsdqedflgghpibj"
    );
    assert_eq!(sanitize_filename("Stamp 1976.png"), "Stamp_1976.png");
}
