use super::*;
use crate::db_utils::init_db;

fn fixture() -> Connection {
    let conn = init_db(":memory:").expect("selection database");
    for (number, year, emission, format, series) in [
        ("1001", 1975, "Official", "Stamp", "Regular"),
        ("1002", 1976, "Definitive", "Stamp", "Regular"),
        ("1003", 1976, "Official", "Miniature Sheet", "Sheets"),
        ("1004", 1976, "", "", "Unknown"),
        ("1005", 1977, "", "", "Fallback"),
        ("1006", 1976, " official ", " stamp ", "Regular"),
    ] {
        conn.execute(
            "INSERT INTO stamps (country, series, year, sg_number, type, image_path,
             colnect_emission, colnect_format, uniq_key)
             VALUES ('Testland', ?1, ?2, ?3, 'Postage', '', ?4, ?5, ?3)",
            rusqlite::params![series, year, number, emission, format],
        )
        .expect("fixture stamp");
    }
    conn.execute(
        "INSERT INTO colnect_stamps (colnect_id, sg_number, emission, format)
         VALUES ('ref-1005', '1005', 'Revenue', 'Stamp')",
        [],
    )
    .expect("reference metadata");
    conn.execute(
        "INSERT INTO colnect_stamps (colnect_id, sg_number, emission, format)
         VALUES ('ref-1002', '1002', 'Official', 'Miniature Sheet')",
        [],
    )
    .expect("conflicting reference");
    conn.execute(
        "INSERT INTO colnect_stamps (colnect_id, sg_number, emission, format)
         VALUES ('candidate-only', '9000', 'Candidate Only', 'Booklet')",
        [],
    )
    .expect("unmatched candidate");
    conn
}

fn count(prepared: &PreparedPdfStamps) -> usize {
    prepared.values().map(Vec::len).sum()
}

#[test]
fn dynamic_options_use_resolved_album_records_and_keep_countries_separate() {
    let conn = fixture();
    let options = colnect_pdf_options(&conn).expect("options");
    assert_eq!(options.emission, ["", "Definitive", "Official", "Revenue"]);
    assert_eq!(options.format, ["", "Miniature Sheet", "Stamp"]);
    let other_country = init_db(":memory:").expect("another country's database");
    assert!(
        colnect_pdf_options(&other_country)
            .expect("empty country")
            .emission
            .is_empty()
    );
    conn.execute(
        "UPDATE stamps SET colnect_emission = 'New Category' WHERE sg_number = '1001'",
        [],
    )
    .expect("new category");
    assert!(
        colnect_pdf_options(&conn)
            .expect("updated options")
            .emission
            .contains(&"New Category".into())
    );
}

#[test]
fn selection_composes_or_and_years_and_preserves_metadata_precedence() {
    let conn = fixture();
    let all = prepare_pdf_stamps(&conn, &ColnectPdfFilters::default(), None, None).expect("All");
    assert_eq!(count(&all), 6);
    let filters = ColnectPdfFilters {
        emission: vec!["Official".into(), "Definitive".into()],
        format: vec!["Stamp".into()],
    };
    let selected = prepare_pdf_stamps(&conn, &filters, Some(1976), Some(1976)).expect("selected");
    assert_eq!(count(&selected), 2);
    assert!(selected["Sheets"].is_empty());
    assert!(selected["Regular"].iter().any(|stamp| {
        stamp
            .attrs
            .get("sg_number")
            .is_some_and(|value| value == "1002")
    }));
    let fallback = ColnectPdfFilters {
        emission: vec!["revenue".into()],
        format: vec![],
    };
    assert_eq!(
        count(&prepare_pdf_stamps(&conn, &fallback, Some(1977), None).expect("fallback")),
        1
    );
    let unknown = ColnectPdfFilters {
        emission: vec!["".into()],
        format: vec!["".into()],
    };
    assert_eq!(
        count(&prepare_pdf_stamps(&conn, &unknown, None, None).expect("unknown")),
        1
    );
}

#[test]
fn selection_reports_empty_results_and_database_errors() {
    let conn = fixture();
    let filters = ColnectPdfFilters {
        emission: vec!["Not present".into()],
        format: vec![],
    };
    assert!(
        prepare_pdf_stamps(&conn, &filters, None, None)
            .expect_err("empty")
            .contains("No stamps match")
    );
    conn.execute("DROP TABLE colnect_catalog_codes", [])
        .expect("broken reference schema");
    assert!(colnect_pdf_options(&conn).is_err());
    assert!(
        prepare_pdf_stamps(&conn, &filters, None, None)
            .expect_err("broken database")
            .contains("Failed to load PDF selection")
    );
}

#[test]
fn selection_allows_country_without_reference_tables() {
    let conn = fixture();
    conn.execute("DROP TABLE colnect_stamps", [])
        .expect("legacy country");
    let options = colnect_pdf_options(&conn).expect("stored metadata only");
    assert!(options.emission.contains(&"Official".into()));
    assert!(!options.emission.contains(&"Revenue".into()));
}
