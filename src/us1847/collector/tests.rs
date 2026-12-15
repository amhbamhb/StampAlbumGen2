use super::*;
use rusqlite::Connection;
use scraper::Html;

fn create_test_db() -> Connection {
    crate::db_utils::init_db(":memory:").expect("init in-memory sqlite schema")
}

#[test]
fn static_selectors_and_regexes_initialize_cleanly() {
    let _ = (
        &*H1_SELECTOR,
        &*H2_SELECTOR,
        &*H3_SELECTOR,
        &*P_SELECTOR,
        &*A_SELECTOR,
        &*TABLE_SELECTOR,
        &*TR_SELECTOR,
        &*TD_SELECTOR,
        &*IMG_SELECTOR,
        &*SCOTT_IMG_SELECTOR,
    );
    let _ = (
        &*PRESIDENT_RE,
        &*PM_RE,
        &*DOMESTIC_RATE_RE,
        &*POSTCARD_RATE_RE,
        &*AIRMAIL_RATE_RE,
        &*PORTRAIT_RE,
        &*LANDSCAPE_RE,
        &*SCOTT_RE,
        &*CENT_DENOM_RE,
        &*TITLE_DENOM_RE,
        &*DATE_RE,
        &*QUANT_RE,
        &*ORDINARY_SCOTT_RE,
        &*ORDINARY_DENOM_RE,
        &*COMMEM_SCOTT_RE,
        &*COMMEM_DENOM_RE,
        &*YEAR_RE,
    );
}

#[test]
fn extract_year_from_text_handles_diverse_four_digit_dates() {
    assert_eq!(extract_year_from_text("June 21, 1955"), Some(1955));
    assert_eq!(extract_year_from_text("Oct. 20, 1955"), Some(1955));
    assert_eq!(extract_year_from_text("July 4, 1976"), Some(1976));
    assert_eq!(extract_year_from_text("May 1, 1893"), Some(1893));
    assert_eq!(extract_year_from_text("January 10, 2001"), Some(2001));
    assert_eq!(
        extract_year_from_text("June 21, 1955125,944,400 issued"),
        Some(1955)
    );
    assert_eq!(
        extract_year_from_text("July 4, 197650,000,000 issued"),
        Some(1976)
    );
    assert_eq!(
        extract_year_from_text("1954-1968 Liberty Issue"),
        Some(1954)
    );
    assert_eq!(extract_year_from_text("125,944,400 issued"), None);
    assert_eq!(extract_year_from_text("Unknown"), None);
}

#[test]
fn strip_glued_year_prefix_generalizes_beyond_1955_and_preserves_valid_counts() {
    assert_eq!(
        strip_glued_year_prefix("1955125,944,400", Some(1955)),
        "125,944,400"
    );
    assert_eq!(
        strip_glued_year_prefix("197650,000,000", Some(1976)),
        "50,000,000"
    );
    assert_eq!(
        strip_glued_year_prefix("18931,500,000", Some(1893)),
        "1,500,000"
    );
    assert_eq!(
        strip_glued_year_prefix("200135,000,000", None),
        "35,000,000"
    );

    // Legitimate quantities must never be corrupted
    assert_eq!(strip_glued_year_prefix("195,500", Some(1955)), "195,500");
    assert_eq!(
        strip_glued_year_prefix("1,955,000", Some(1955)),
        "1,955,000"
    );
    assert_eq!(strip_glued_year_prefix("1955", Some(1955)), "1955");
}

#[test]
fn parse_stamp_from_title_and_description_handles_glued_dates_for_any_year() {
    let stamp_1955 = parse_stamp_from_title_and_description(
        "Scott 1068 - 3¢ New Hampshire Stamp",
        "Franconia, NH – June 21, 1955125,944,400 issued",
        "BEP",
        "11 x 10.5",
        "Rotary Press",
        "commemorative",
    )
    .expect("should parse 1955 glued stamp");
    assert_eq!(stamp_1955.scott_number, "1068");
    assert_eq!(stamp_1955.issue_date, "June 21, 1955");
    assert_eq!(stamp_1955.quantity_issued, "125,944,400");

    let stamp_1976 = parse_stamp_from_title_and_description(
        "Scott 1686 - 13¢ Declaration of Independence",
        "Philadelphia, PA – July 4, 197650,000,000 issued",
        "BEP",
        "11",
        "Giorgio",
        "commemorative",
    )
    .expect("should parse 1976 glued stamp");
    assert_eq!(stamp_1976.scott_number, "1686");
    assert_eq!(stamp_1976.issue_date, "July 4, 1976");
    assert_eq!(stamp_1976.quantity_issued, "50,000,000");

    let stamp_2001 = parse_stamp_from_title_and_description(
        "Scott 3500 - 34¢ Pan-American Inverts",
        "New York, NY – March 29, 2001 Wet Printing 15,000,000 issued",
        "BEP",
        "11",
        "Offset",
        "commemorative",
    )
    .expect("should parse 2001 stamp with printing method");
    assert_eq!(stamp_2001.issue_date, "March 29, 2001");
    assert_eq!(stamp_2001.quantity_issued, "15,000,000");
    assert!(stamp_2001.printing_details.contains("Wet Printing"));
}

#[test]
fn insert_and_sync_use_parsed_year_and_series_instead_of_1955() {
    let conn = create_test_db();
    conn.execute(
        "INSERT INTO us1847_series (series_name, series_url) VALUES (?1, ?2)",
        rusqlite::params!["1976 US Issues", "https://1847us.com/byyear/1976-year/"],
    )
    .expect("insert series");
    let series_id: i64 = conn.last_insert_rowid();

    let stamp = StampInfo {
        scott_number: "1686".to_string(),
        denomination: "13¢".to_string(),
        name: "Declaration of Independence".to_string(),
        color: "Multicolored".to_string(),
        place_issued: "Philadelphia, PA".to_string(),
        issue_date: "July 4, 1976".to_string(),
        quantity_issued: "50,000,000".to_string(),
        designer: "Vincent E. Hoffman".to_string(),
        vignette: String::new(),
        frame: String::new(),
        lettering: String::new(),
        engraver: String::new(),
        image_url: "https://1847us.com/ByYear/images2/1686.jpg".to_string(),
        printer: String::new(),
        perforation: "11".to_string(),
        printing_details: String::new(),
        tagging: String::new(),
        collectible_varieties: String::new(),
        usage: String::new(),
        description: "Bicentennial issue".to_string(),
        stamp_type: "commemorative".to_string(),
        design_size: String::new(),
    };

    insert_stamp_if_not_exists(&conn, series_id, "1976 US Issues", &stamp).expect("insert stamp");

    let (series, year, uniq_key): (String, i32, String) = conn
        .query_row(
            "SELECT series, year, uniq_key FROM stamps WHERE sg_number = '1686'",
            [],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .expect("query inserted stamp");
    assert_eq!(series, "1976 US Issues");
    assert_eq!(year, 1976);
    assert_eq!(uniq_key, "US|1976|1686");

    // Also test sync_us1847_to_stamps parses year dynamically (and falls back to series_title year)
    conn.execute("DELETE FROM stamps", [])
        .expect("clear stamps table");
    sync_us1847_to_stamps(&conn, series_id, "1976 US Issues").expect("sync stamps");

    let synced_year: i32 = conn
        .query_row(
            "SELECT year FROM stamps WHERE sg_number = '1686'",
            [],
            |r| r.get(0),
        )
        .expect("query synced stamp");
    assert_eq!(synced_year, 1976);
}

#[test]
fn parse_liberty_issue_stamp_does_not_write_tmp_debug_file() {
    let conn = create_test_db();
    conn.execute(
        "INSERT INTO us1847_series (series_name, series_url) VALUES (?1, ?2)",
        rusqlite::params![
            "1954-1968 Liberty Issue",
            "https://1847us.com/1954-liberty-issue/"
        ],
    )
    .expect("insert liberty series");
    let series_id = conn.last_insert_rowid();

    let html = Html::parse_document(
        r#"<html><body>
        <table>
            <tr><td>Cat. #</td><td>Issued</td><td>Printing</td><td>Perf</td><td>Tag</td><td>Var</td><td>Use</td><td>Note</td></tr>
            <tr><td colspan="8">1¢ George Washington · Green · Designer: C. R. Chickering</td></tr>
            <tr><td><img src="/images/1031.jpg" /></td></tr>
            <tr><td>1031</td><td>Aug. 26, 1954</td><td>Wet</td><td>11x10.5</td><td>Untagged</td><td></td><td>Regular</td></tr>
        </table>
        </body></html>"#,
    );

    let tmp_marker = std::path::Path::new("/tmp/function_called.txt");
    let existed_before = tmp_marker.exists();
    if !existed_before {
        let count = parse_liberty_issue_stamp(
            &html,
            series_id,
            "1954-1968 Liberty Issue",
            &conn,
            "https://1847us.com/1954-liberty-issue/",
        )
        .expect("parse liberty table");
        assert_eq!(count, 1);
        assert!(
            !tmp_marker.exists(),
            "parse_liberty_issue_stamp must never create /tmp/function_called.txt"
        );
    } else {
        let count = parse_liberty_issue_stamp(
            &html,
            series_id,
            "1954-1968 Liberty Issue",
            &conn,
            "https://1847us.com/1954-liberty-issue/",
        )
        .expect("parse liberty table");
        assert_eq!(count, 1);
    }

    let year: i32 = conn
        .query_row(
            "SELECT year FROM stamps WHERE sg_number = '1031'",
            [],
            |r| r.get(0),
        )
        .expect("query parsed liberty stamp");
    assert_eq!(year, 1954);
}

#[test]
fn default_stamp_image_url_routes_special_prefixes() {
    assert_eq!(
        default_stamp_image_url("QE1a"),
        "https://1847us.com/wp-content/uploads/2017/12/QE1a_dry-print.jpg"
    );
    assert_eq!(
        default_stamp_image_url("FA1"),
        "https://1847us.com/wp-content/uploads/2017/12/FA1_dry-print.jpg"
    );
    assert_eq!(
        default_stamp_image_url("1065"),
        "https://1847us.com/ByYear/images2/1065.jpg"
    );
}

#[test]
fn parse_ordinary_and_commemorative_lines_extract_expected_fields() {
    let ord = parse_ordinary_stamp_line(
        "Scott 1030a – 1¢ Benjamin Franklin – Wet Printing – Oct. 20, 1955",
    )
    .expect("parse ordinary line");
    assert_eq!(ord.scott_number, "1030a");
    assert_eq!(ord.denomination, "1");
    assert_eq!(ord.name, "Benjamin Franklin");
    assert_eq!(ord.printing_details, "Wet Printing");
    assert_eq!(ord.issue_date, "Oct. 20, 1955");
    assert_eq!(ord.stamp_type, "ordinary");

    let comm = parse_commemorative_line(
        "Scott 1064 – 3¢ Pennsylvania Academy – Designer: McCloskey, Jr. – Engraver: C. A. Brooks",
    )
    .expect("parse commemorative line");
    assert_eq!(comm.scott_number, "1064");
    assert_eq!(comm.denomination, "3");
    assert_eq!(comm.name, "Pennsylvania Academy");
    assert_eq!(comm.designer, "McCloskey, Jr.");
    assert_eq!(comm.engraver, "C. A. Brooks");
    assert_eq!(comm.stamp_type, "commemorative");
}

#[test]
fn extract_design_size_parses_portrait_and_landscape_dimensions() {
    let html = Html::parse_document(
        r#"<html><body>
        <p>Design size · Portrait Stamps: .75 x .82 inches (about 19 x 20.8mm)<br/>· Landscape Stamps: .82 x .75 in. (about 20.8 x 19mm)</p>
        </body></html>"#,
    );
    assert_eq!(
        extract_design_size(&html),
        "Portrait: .75 x .82; Landscape: .82 x .75"
    );
}

#[test]
fn parse_liberty_issue_stamp_handles_colspan_8_headings_without_middot() {
    let conn = Connection::open_in_memory().expect("in-memory db");
    conn.execute_batch(
        "CREATE TABLE series (id INTEGER PRIMARY KEY, title TEXT, year INTEGER, source_url TEXT);
         CREATE TABLE stamps (
             id INTEGER PRIMARY KEY, series_id INTEGER, scott_number TEXT, denomination TEXT,
             color TEXT, issue_date TEXT, printing_details TEXT, perforation TEXT,
             tagging TEXT, collectible_varieties TEXT, usage TEXT, designer TEXT,
             vignette TEXT, frame TEXT, lettering TEXT, engraver TEXT, image_url TEXT,
             stamp_type TEXT, design_size TEXT, name TEXT, description TEXT
         );",
    )
    .expect("create schema");
    let html = Html::parse_document(
        r#"<html><body><table>
        <tr><td>Cat. #</td><td>Date</td></tr>
        <tr><td colspan="8">Spacer Heading Without Separator</td></tr>
        <tr><td colspan="8"></td></tr>
        </table></body></html>"#,
    );
    let count = parse_liberty_issue_stamp(&html, 1, "Liberty Issue", &conn, "https://1847us.com")
        .expect("must not panic on colspan=8 rows without middot");
    assert_eq!(count, 0);
}
