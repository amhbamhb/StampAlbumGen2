use super::*;

#[test]
fn ten_section_pages_starting_at_ten_end_at_nineteen() -> Result<()> {
    let numbering = PageNumbering::new(
        1,
        "Page ",
        " of $PAGES$; section $SECTION_PAGE$/$SECTION_PAGES$; document $DOCUMENT_PAGES$",
    );
    for ordinal in 1..=10 {
        let label = numbering.text_with_context(
            NumberingContext {
                section_ordinal: ordinal,
                section_pages: 10,
                document_pages: 27,
                start: Some(10),
            },
            "ALBUM_PAGES_FOOTER_NUMBER",
            "album_pages_footer_number_start",
        )?;
        assert_eq!(
            label,
            format!(
                "Page {} of 27; section {ordinal}/10; document 27",
                9 + ordinal
            )
        );
    }
    Ok(())
}
