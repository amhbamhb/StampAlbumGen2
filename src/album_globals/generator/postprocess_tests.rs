use super::*;

#[test]
fn centering_preserves_explicit_spacing_and_is_idempotent() {
    let dir = tempfile::tempdir().expect("temporary output directory");
    let path = dir.path().join("album.txt");
    let original = "### Page 1 - Stamps ###\nPAGE_START\nROW_START_ES (HN 6 0.1 6)\n\
        PAGE_VSPACE (1)\n# HEADER_HEIGHT mm=12.0\nPAGE_TEXT_CENTRE (HN 8 \"Series\" 1)\n\
        PAGE_VSPACE (2)\n# ROW_HEIGHT mm=95.0\nROW_START_ES (HN 6 0.1 6)\n\
        STAMP_ADD (24 28 \"test\" \"\" \"\" \"\")\nPAGE_VSPACE (4)\n\
        # ROW_HEIGHT mm=90.0\nROW_START_ES (HN 6 0.1 6)\n";
    std::fs::write(&path, original).expect("write output");
    let mut config = crate::config::Config::with_defaults();
    config.page_vertical_equal_spacing = Some(false);
    assert_eq!(
        compute_page_used_height(&original.lines().collect::<Vec<_>>(), &config),
        204.0
    );
    center_tmp_pages(&path, &config, 220.0).expect("center pages");
    let once = std::fs::read_to_string(&path).expect("read centered output");
    assert!(once.contains("# PAGE_CENTERING\nPAGE_VSPACE (8)"));
    for spacing in ["PAGE_VSPACE (1)", "PAGE_VSPACE (2)", "PAGE_VSPACE (4)"] {
        assert!(once.contains(spacing));
    }
    center_tmp_pages(&path, &config, 220.0).expect("repeat centering");
    assert_eq!(std::fs::read_to_string(&path).expect("read output"), once);
}

#[test]
fn equal_spacing_distributes_between_top_rows_and_bottom() {
    let dir = tempfile::tempdir().expect("temporary output directory");
    let path = dir.path().join("album.txt");
    let original = "### Page 1 - Stamps ###\nPAGE_START\n# ROW_HEIGHT mm=95.0\n\
        ROW_START_ES (HN 6 0.1 6)\nSTAMP_ADD (24 28 \"test\" \"\" \"\" \"\")\n\
        # ROW_HEIGHT mm=90.0\nROW_START_ES (HN 6 0.1 6)\n";
    std::fs::write(&path, original).expect("write output");
    let mut config = crate::config::Config::with_defaults();
    config.page_vertical_alignment = Some("center".to_string());
    config.page_vertical_equal_spacing = Some(true);
    // used = 185, usable = 200, extra = 15, rows = 2 => slots = 3 => gap = 5.0
    center_tmp_pages(&path, &config, 200.0).expect("center pages");
    let content = std::fs::read_to_string(&path).expect("read content");
    let vspace_count = content.matches("PAGE_VSPACE (5)").count();
    assert_eq!(vspace_count, 2); // 1 at PAGE_START, 1 before row 2
}

#[test]
fn full_pages_covers_and_disabled_centering_get_no_extra_space() {
    let config = crate::config::Config::with_defaults();
    let mut output = Vec::new();
    let full_page = [
        "### Page 1 - Stamps ###",
        "PAGE_START",
        "# ROW_HEIGHT mm=250",
    ];
    center_page(&full_page, &config, 240.0, 10.0, &mut output);
    assert!(!output.iter().any(|line| line == CENTERING_MARKER));
    output.clear();
    center_page(&full_page, &config, 300.0, 0.0, &mut output);
    assert!(!output.iter().any(|line| line == CENTERING_MARKER));
    output.clear();
    let cover = ["### Spain Flag ###", "PAGE_START", "PAGE_VSPACE (20)"];
    center_page(&cover, &config, 240.0, 10.0, &mut output);
    assert_eq!(output, cover);
}

#[test]
fn page_banners_include_ordered_series_names_and_stay_idempotent() {
    let dir = tempfile::tempdir().expect("temporary output directory");
    let path = dir.path().join("series_pages.txt");
    let original = concat!(
        "### Page 1 ###\n",
        "### Great Britain Flag ###\n",
        "PAGE_START\n",
        "PAGE_VSPACE (20)\n",
        "### Page 2 - Stamps ###\n",
        "PAGE_START\n",
        "# ROW_HEIGHT mm=95.0\n",
        "# HEADING_DIAG sg=\"1\" catalog_code=\"sg\" label=\"Stanley Gibbons\" series=\"Queen Victoria - Line Engraved\"\n",
        "# HEADING_DIAG sg=\"2\" catalog_code=\"sg\" label=\"Stanley Gibbons\" series=\"Queen Victoria - Line Engraved\"\n",
        "# HEADING_DIAG sg=\"3\" catalog_code=\"sg\" label=\"Stanley Gibbons\" series=\"Queen Victoria - Surface Printed\"\n",
        "STAMP_ADD (24 28 \"1d\" \"\" \"\" \"\")\n",
    );
    std::fs::write(&path, original).expect("write output");
    let config = crate::config::Config::with_defaults();
    center_tmp_pages(&path, &config, 220.0).expect("center pages");
    let once = std::fs::read_to_string(&path).expect("read centered output");
    assert!(once.contains("### Page 1 ###\n### Great Britain Flag ###"));
    assert!(once.contains(
        "### Page 2 - Queen Victoria - Line Engraved / Queen Victoria - Surface Printed ###"
    ));
    center_tmp_pages(&path, &config, 220.0).expect("repeat centering");
    assert_eq!(std::fs::read_to_string(&path).expect("read output"), once);
}

#[test]
fn series_named_flag_is_not_misclassified_as_cover_on_repeat_runs() {
    let dir = tempfile::tempdir().expect("temporary output directory");
    let path = dir.path().join("national_flags.txt");
    let original = concat!(
        "### Page 1 - Stamps ###\n",
        "PAGE_START\n",
        "# ROW_HEIGHT mm=95.0\n",
        "# HEADING_DIAG sg=\"1\" catalog_code=\"sn\" label=\"Scott\" series=\"National Flags\"\n",
        "ROW_START_ES (HN 6 0.1 6)\n",
        "STAMP_ADD (24 28 \"10c\" \"\" \"\" \"\")\n",
    );
    std::fs::write(&path, original).expect("write output");
    let mut config = crate::config::Config::with_defaults();
    config.page_vertical_equal_spacing = Some(false);

    center_tmp_pages(&path, &config, 220.0).expect("first centering pass");
    let once = std::fs::read_to_string(&path).expect("read first pass");
    assert!(once.contains("### Page 1 - National Flags ###"));
    assert!(once.contains(CENTERING_MARKER));

    center_tmp_pages(&path, &config, 220.0).expect("second centering pass");
    let twice = std::fs::read_to_string(&path).expect("read second pass");
    assert_eq!(
        twice, once,
        "### Page 1 - National Flags ### banner must not be treated as a flag cover on repeat passes"
    );
}
