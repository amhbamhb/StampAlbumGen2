use super::*;
use crate::db_utils::text_blocks::CREATE_ALBUM_TEXT_BLOCKS_SQL;

#[test]
fn preview_html_renders_markdown_safely_and_escapes_html() {
    let style = TextBlockStyleConfig::default();
    let md = "# Title <script>alert(1)</script>\n\nParagraph with **bold**, *italic*, and `code`.\n\n- Bullet one\n- Bullet two\n\n> A quote\n\n---\n\n:::column\n\n## Column Two\n\nSecond column body.";
    let html = render_text_block_preview_html(md, &style);

    assert!(!html.contains("<script>"));
    assert!(html.contains("&lt;script&gt;alert(1)&lt;/script&gt;"));
    assert!(html.contains("<h1>Title"));
    assert!(html.contains("<strong>bold</strong>"));
    assert!(html.contains("<em>italic</em>"));
    assert!(html.contains("<code>code</code>"));
    assert!(html.contains("<ul><li>Bullet one</li><li>Bullet two</li></ul>"));
    assert!(html.contains("<blockquote>A quote</blockquote>"));
    assert!(html.contains("<hr />"));
    assert!(html.contains("tbPreviewManualCols"));
    assert!(html.contains("<h2>Column Two</h2>"));
}

#[test]
fn normalize_imported_wiki_markdown_clamps_headings_adds_h1_and_appends_attribution() {
    let raw = "Early postal services began in 1843.\n\n#### Deep Section\n\nDetails follow.\n";
    let md = normalize_imported_wiki_markdown("Great-Britain", raw, &ContentSource::Wikipedia);
    assert!(md.starts_with("# Postal History of Great Britain\n\nEarly postal services"));
    assert!(md.contains("### Deep Section"));
    assert!(!md.contains("####"));
    assert!(md.contains("CC BY-SA 4.0"));
    assert!(md.contains(
        "https://en.wikipedia.org/wiki/Postage_stamps_and_postal_history_of_the_United_Kingdom"
    ));

    // Idempotent: re-normalizing should not duplicate the attribution notice
    let md_again =
        normalize_imported_wiki_markdown("Great-Britain", &md, &ContentSource::Wikipedia);
    assert_eq!(md_again.matches("CC BY-SA 4.0").count(), 1);

    let with_h1 = "# Existing Heading\n\n## Sub\n\nText.";
    let md2 = normalize_imported_wiki_markdown("Canada", with_h1, &ContentSource::Grokipedia);
    assert!(md2.starts_with("# Existing Heading"));
    assert!(!md2.contains("Postal History of Canada"));
    assert!(md2.contains("Grokipedia"));
    assert!(md2.contains("Powered by xAI"));
    assert!(md2.contains("xAI Community License Agreement"));
    assert!(
        md2.contains("https://grokipedia.com/page/Postage_stamps_and_postal_history_of_Canada")
    );
}

#[test]
fn dry_run_preview_renders_real_pdf_and_reports_warnings() {
    let req = PreviewTextBlockRequest {
        title: "Postal History of Switzerland".to_string(),
        anchor_type: "country_intro".to_string(),
        anchor_key: String::new(),
        body_markdown: "# Postal History\n\nBefore 1849, cantons issued **classic stamps**.\n\n## Milestones\n- 1843 Zürich\n- 1850 Federal issues".to_string(),
        style: TextBlockStyleConfig {
            columns: "2".to_string(),
            column_flow: "balanced".to_string(),
            title_span: true,
            align: "JUSTIFIED".to_string(),
            ..Default::default()
        },
    };

    let DryRunPreviewResult {
        page_count: pages,
        warnings,
        header_options: header_opts,
        preview_html,
        pdf_bytes,
    } = dry_run_preview_text_block("Switzerland", &req).expect("dry-run preview should succeed");
    assert!(pages >= 1);
    assert!(warnings.is_empty(), "unexpected warnings: {warnings:?}");
    assert!(header_opts.contains("columns=2"));
    assert!(header_opts.contains("title_span=true"));
    assert!(preview_html.contains("<h1>Postal History</h1>"));
    assert!(
        pdf_bytes.starts_with(b"%PDF-"),
        "expected valid PDF bytes from preview render"
    );

    // Manual flow without :::column should emit a collector-friendly warning
    let manual_req = PreviewTextBlockRequest {
        title: "Manual Test".to_string(),
        anchor_type: "series_above".to_string(),
        anchor_key: String::new(),
        body_markdown: "Single block without marker.".to_string(),
        style: TextBlockStyleConfig {
            columns: "60:40".to_string(),
            column_flow: "manual".to_string(),
            ..Default::default()
        },
    };
    let manual_warnings = dry_run_preview_text_block("Switzerland", &manual_req)
        .expect("manual preview ok")
        .warnings;
    assert!(
        manual_warnings.iter().any(|w| w.contains(":::column")),
        "expected :::column warning, got {manual_warnings:?}"
    );
    assert!(
        manual_warnings
            .iter()
            .any(|w| w.contains("Select a Series")),
        "expected missing series anchor warning, got {manual_warnings:?}"
    );
}

#[test]
fn import_wikipedia_reads_local_cache_without_network() {
    let temp_cache =
        std::env::temp_dir().join(format!("sag2_test_wiki_cache_{}.db", std::process::id()));
    let _ = fs::remove_file(&temp_cache);
    let cache_str = temp_cache.to_string_lossy().to_string();

    cache_wikipedia_entry(
        &cache_str,
        "Switzerland",
        "## Early Cantons\n\nCantonal issues appeared in 1843.",
        &ContentSource::Wikipedia,
    )
    .expect("cache write ok");

    let (content, source, cached) =
        import_wikipedia_content("Switzerland", "auto", false, &cache_str)
            .expect("cache hit should succeed offline");
    assert!(cached);
    assert_eq!(source.as_str(), "wikipedia");
    assert!(content.contains("Early Cantons"));

    let _ = fs::remove_file(&temp_cache);
}

#[test]
fn build_list_payload_reports_table_readiness_and_anchor_choices() {
    let conn = Connection::open_in_memory().expect("in-memory db");
    conn.execute(
        "CREATE TABLE stamps (id INTEGER PRIMARY KEY, year INTEGER, series TEXT)",
        [],
    )
    .expect("stamps table");
    conn.execute(
        "INSERT INTO stamps (year, series) VALUES (1850, 'Rayon Issues'), (1854, 'Sitting Helvetia')",
        [],
    )
    .expect("seed stamps");

    // Legacy DB before Upgrade #6
    let legacy = build_list_payload(&conn, "Switzerland").expect("legacy list");
    assert_eq!(legacy["table_ready"], false);
    assert_eq!(legacy["enabled_count"], 0);
    assert_eq!(
        legacy["series_choices"].as_array().map(|a| a.len()),
        Some(2)
    );
    assert_eq!(legacy["year_choices"].as_array().map(|a| a.len()), Some(2));

    // Upgraded DB after Upgrade #6
    conn.execute_batch(CREATE_ALBUM_TEXT_BLOCKS_SQL)
        .expect("create album_text_blocks");
    let block = AlbumTextBlock {
        id: None,
        country: "Switzerland".to_string(),
        title: "Postal History".to_string(),
        anchor_type: "country_intro".to_string(),
        anchor_key: String::new(),
        sort_order: 0,
        enabled: true,
        page_break_before: true,
        page_break_after: true,
        body_markdown: "# Hello".to_string(),
        style: TextBlockStyleConfig::default(),
        source: "manual".to_string(),
        created_at: String::new(),
        updated_at: String::new(),
    };
    save_text_block(&conn, &block).expect("save block");

    let ready = build_list_payload(&conn, "Switzerland").expect("ready list");
    assert_eq!(ready["table_ready"], true);
    assert_eq!(ready["enabled_count"], 1);
    assert_eq!(ready["blocks"].as_array().map(|a| a.len()), Some(1));
}
