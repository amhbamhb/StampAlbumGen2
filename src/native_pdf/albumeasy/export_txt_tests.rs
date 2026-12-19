use super::{EXPORTED_TXT_MARKER, export_stampalbum_to_txt, is_exported_legacy_txt_file};
use std::fs;

#[test]
fn export_stampalbum_to_txt_maps_reversible_commands_and_omits_native_only_features() {
    let dir = tempfile::tempdir().expect("tempdir");
    let src = dir.path().join("Sample.stampalbum");
    let dst = dir.path().join("Sample.txt");

    let stampalbum_source = "\
STAMPALBUM 1
# Format: .stampalbum (Native PDF)
NATIVE_PAGE_SIZE (215.9 279.4)
NATIVE_PAGE_MARGINS (15.0 15.0 15.0 15.0)
NATIVE_PAGE_SPACING (5.0 5.0)
NATIVE_BORDER_COLOR (navy)
NATIVE_STAMP_BACKGROUND (ivory)
NATIVE_PAGE_START
NATIVE_TEXT_BLOCK_START (align=left font=HN size=10)
# Country History
Rich **markdown** intro paragraph.
NATIVE_TEXT_BLOCK_END
PAGE_TEXT_CENTRE (HB 14 \"1976 Issue\")
ROW_START_FS (HN 6 0.1 5.0)
NATIVE_STAMP_SETTINGS_SAVE
NATIVE_STAMP_BACKGROUND (#5c6bc0)
NATIVE_STAMP_BORDER_STYLE (DASHED)
NATIVE_STAMP_AUTO_EXPAND (ON)
NATIVE_STAMP_BOX_SIZE_ADJUST_DELTA (2.0)
NATIVE_STAMP_IMAGE_ROTATE (90)
STAMP_ADD (25.0 30.0 \"1\" \"\" \"Blue\" \"\")
NATIVE_STAMP_IMAGE_LABEL (HB 5.5 darkblue \"Die I\" \"\")
NATIVE_STAMP_IMAGE_SIDE_LABEL (HN 4.5 black 14.0 3 \"Perf 14\" \"\")
NATIVE_STAMP_SETTINGS_RESTORE
";
    fs::write(&src, stampalbum_source).expect("write stampalbum");

    let report = export_stampalbum_to_txt(&src, &dst).expect("export to txt");
    assert!(report.backup_path.is_none());
    assert!(report.mapped_commands >= 7);
    assert!(report.preserved_commands >= 3);
    assert!(report.omitted_native_commands >= 9);
    assert!(
        report
            .omitted_command_names
            .iter()
            .any(|n| n == "NATIVE_TEXT_BLOCK_START")
    );
    assert!(
        report
            .omitted_command_names
            .iter()
            .any(|n| n == "NATIVE_STAMP_IMAGE_ROTATE")
    );
    assert!(
        report
            .omitted_command_names
            .iter()
            .any(|n| n == "NATIVE_STAMP_BORDER_STYLE")
    );

    let exported = fs::read_to_string(&dst).expect("read exported txt");
    assert!(exported.starts_with(EXPORTED_TXT_MARKER));
    assert!(is_exported_legacy_txt_file(&dst));
    assert!(!is_exported_legacy_txt_file(&src));

    // Reversible NATIVE_* aliases mapped back to AlbumEasy syntax.
    assert!(exported.contains("\nALBUM_PAGES_SIZE (215.9 279.4)\n"));
    assert!(exported.contains("\nALBUM_PAGES_MARGINS (15.0 15.0 15.0 15.0)\n"));
    assert!(exported.contains("\nALBUM_PAGES_SPACING (5.0 5.0)\n"));
    assert!(exported.contains("\nCOLOR_ALBUM_BORDER (navy)\n"));
    assert!(exported.contains("\nCOLOR_STAMP_BACKGROUND (ivory)\n"));
    assert!(exported.contains("\nPAGE_START\n"));
    assert!(exported.contains("\nALBUM_STAMP_SETTINGS_SAVE\n"));
    assert!(exported.contains("\nALBUM_STAMP_SETTINGS_RESTORE\n"));

    // Standard AlbumEasy commands preserved.
    assert!(exported.contains("\nPAGE_TEXT_CENTRE (HB 14 \"1976 Issue\")\n"));
    assert!(exported.contains("\nSTAMP_ADD (25.0 30.0 \"1\" \"\" \"Blue\" \"\")\n"));

    // Native-only features omitted (commented with # [OMITTED-NATIVE]).
    assert!(exported.contains("# [OMITTED-NATIVE] STAMPALBUM 1"));
    assert!(exported.contains("# [OMITTED-NATIVE] NATIVE_TEXT_BLOCK_START"));
    assert!(exported.contains("# [OMITTED-NATIVE] Rich **markdown** intro paragraph."));
    assert!(exported.contains("# [OMITTED-NATIVE] NATIVE_TEXT_BLOCK_END"));
    assert!(exported.contains("# [OMITTED-NATIVE] NATIVE_STAMP_BACKGROUND (#5c6bc0)"));
    assert!(exported.contains("# [OMITTED-NATIVE] NATIVE_STAMP_BORDER_STYLE (DASHED)"));
    assert!(exported.contains("# [OMITTED-NATIVE] NATIVE_STAMP_IMAGE_ROTATE (90)"));
    assert!(exported.contains("# [OMITTED-NATIVE] NATIVE_STAMP_IMAGE_LABEL"));
    assert!(exported.contains("# [OMITTED-NATIVE] NATIVE_STAMP_IMAGE_SIDE_LABEL"));

    // Source .stampalbum must remain unmodified.
    assert_eq!(
        fs::read_to_string(&src).expect("re-read src"),
        stampalbum_source
    );
}

#[test]
fn export_stampalbum_to_txt_backs_up_existing_txt_before_overwrite() {
    let dir = tempfile::tempdir().expect("tempdir");
    let src = dir.path().join("France.stampalbum");
    let dst = dir.path().join("France.txt");

    fs::write(&src, "STAMPALBUM 1\nNATIVE_PAGE_START\n").expect("write stampalbum");
    fs::write(&dst, "PAGE_START\n# original legacy txt\n").expect("write original txt");
    assert!(!is_exported_legacy_txt_file(&dst));

    let report = export_stampalbum_to_txt(&src, &dst).expect("export to txt");
    let backup = report
        .backup_path
        .as_deref()
        .expect("expected backup path when overwriting existing .txt");
    let backup_contents = fs::read_to_string(backup).expect("read backup");
    assert_eq!(backup_contents, "PAGE_START\n# original legacy txt\n");
    assert!(is_exported_legacy_txt_file(&dst));
}

#[test]
fn convert_txt_to_stampalbum_autofixes_legacy_four_arg_row_start_es_and_explains_legacy_comments() {
    let dir = tempfile::tempdir().expect("tempdir");
    let src = dir.path().join("Nova-Scotia-1840-2026.txt");
    let dst = dir.path().join("Nova-Scotia-1840-2026.stampalbum");

    let legacy_txt = "\
ALBUM_PAGES_SIZE (216.0 279.4)
ALBUM_PAGES_MARGINS (10.0 10.0 10.0 10.0)
ALBUM_PAGES_SPACING (3.0 3.0)
COLOR_ALBUM_BORDER (black)
#ALBUM_PAGES_BORDER3 (0.1 0.0 0.0 3.0) #single line border
PAGE_START
ROW_START_ES (HN 6 0.1 6.0) # legacy 4th spacing arg
STAMP_ADD (25.0 30.0 \"1\" \"\" \"Blue\" \"\")
";
    fs::write(&src, legacy_txt).expect("write legacy txt");

    let report = crate::native_pdf::albumeasy::convert_txt_to_stampalbum(&src, &dst)
        .expect("convert legacy txt");
    let converted = fs::read_to_string(&dst).expect("read stampalbum");
    assert!(
        converted.contains("ROW_START_ES (HN 6 0.1) # legacy 4th spacing arg"),
        "expected normalized 3-arg ROW_START_ES:\n{converted}"
    );
    assert!(
        report
            .changes
            .iter()
            .any(|c| c.kind == "normalized_legacy_args"
                && c.note.contains("Auto-fixed legacy ROW_START_ES")),
        "expected normalized_legacy_args change entry"
    );
    assert!(
        report.changes.iter().any(|c| {
            c.kind == "upgraded_to_native"
                && c.after.contains("NATIVE_BORDER_COLOR")
                && c.note.contains("#RRGGBB")
        }),
        "expected NATIVE_BORDER_COLOR upgrade note to highlight #RRGGBB hex color capability"
    );
    assert!(
        report.changes.iter().any(|c| {
            c.kind == "tagged_legacy_comment"
                && c.note.contains("already-disabled")
                && c.note.contains("no action is needed")
        }),
        "expected collector-friendly explanation for [LEGACY_INFO] comment"
    );

    // Dry-run Native PDF validation must pass with 0 errors after auto-fix.
    let pages = crate::native_pdf::albumeasy::validate_file_with_config(&dst, None)
        .expect("dry-run validation should succeed");
    assert_eq!(pages, 1);

    // Source line mapping resolves shifted .stampalbum line back to original .txt line.
    let stamp_conv_line = converted
        .lines()
        .position(|l| l.trim().starts_with("STAMP_ADD"))
        .map(|i| i + 1);
    let mapped = crate::native_pdf::albumeasy::resolve_source_line_for_converted_error(
        legacy_txt,
        &converted,
        stamp_conv_line,
        Some("STAMP_ADD"),
    );
    assert_eq!(mapped, Some(8));
}

#[test]
fn export_stampalbum_to_txt_handles_semicolon_text_block_end_quoted_hex_border_colors_and_continuations()
 {
    let dir = tempfile::tempdir().expect("tempdir");
    let src = dir.path().join("EdgeCases.stampalbum");
    let dst = dir.path().join("EdgeCases.txt");

    let stampalbum_source = "\
STAMPALBUM 1
NATIVE_PAGE_SIZE (215.9 279.4)
NATIVE_PAGE_MARGINS (15.0 15.0 15.0 15.0)
NATIVE_PAGE_SPACING (5.0 5.0)
COLOR_ALBUM_BORDER (\"#1E4A7A\")
NATIVE_PAGE_BORDER (0.1 0.5 0.1 1.0 #1E4A7A)
NATIVE_PAGE_BORDER (0.1 0.5 0.1 1.0 black)
NATIVE_PAGE_START
NATIVE_TEXT_BLOCK_START (align=left)
Intro paragraph inside block.
NATIVE_TEXT_BLOCK_END;
PAGE_TEXT_CENTRE (HB 14 \"After Semicolon End\")
ROW_START_FS (HN 6 0.1 5.0)
NATIVE_STAMP_IMAGE_LABEL (HB 5.5 darkblue \\
    \"Continued Line 1\" \\
    \"Continued Line 2\")
STAMP_ADD (25.0 30.0 \"1\" \"\" \"Blue\" \"\")
";
    fs::write(&src, stampalbum_source).expect("write stampalbum");

    let report = export_stampalbum_to_txt(&src, &dst).expect("export edge cases");
    let exported = fs::read_to_string(&dst).expect("read exported");

    // 1. Semicolon-terminated NATIVE_TEXT_BLOCK_END; must close block so subsequent commands survive!
    assert!(
        exported.contains("\nPAGE_TEXT_CENTRE (HB 14 \"After Semicolon End\")\n"),
        "subsequent PAGE_TEXT_CENTRE must remain active after NATIVE_TEXT_BLOCK_END;:\n{exported}"
    );
    assert!(
        exported.contains("\nSTAMP_ADD (25.0 30.0 \"1\" \"\" \"Blue\" \"\")\n"),
        "subsequent STAMP_ADD must remain active:\n{exported}"
    );

    // 2. Quoted hex color in COLOR_ALBUM_BORDER ("#1E4A7A") must be omitted!
    assert!(
        exported.contains("# [OMITTED-NATIVE] COLOR_ALBUM_BORDER (\"#1E4A7A\")"),
        "quoted hex color must be omitted:\n{exported}"
    );

    // 3. Page border with hex color must be omitted, while named 5th color splits into
    //    COLOR_ALBUM_BORDER (<color>) + valid 4-arg ALBUM_PAGES_BORDER!
    assert!(
        exported.contains("# [OMITTED-NATIVE] NATIVE_PAGE_BORDER (0.1 0.5 0.1 1.0 #1E4A7A)"),
        "page border with hex color must be omitted:\n{exported}"
    );
    assert!(
        exported.contains("\nCOLOR_ALBUM_BORDER (black)\nALBUM_PAGES_BORDER (0.1 0.5 0.1 1.0)\n"),
        "5-arg NATIVE_PAGE_BORDER with named color must translate to COLOR_ALBUM_BORDER + 4-arg ALBUM_PAGES_BORDER:\n{exported}"
    );

    // 4. All physical lines of a backslash-continued omitted native command must be commented!
    assert!(
        exported.contains("# [OMITTED-NATIVE] NATIVE_STAMP_IMAGE_LABEL (HB 5.5 darkblue \\"),
        "first line of continued native command must be omitted:\n{exported}"
    );
    assert!(
        exported.contains("# [OMITTED-NATIVE]     \"Continued Line 1\" \\"),
        "middle continuation line must be omitted:\n{exported}"
    );
    assert!(
        exported.contains("# [OMITTED-NATIVE]     \"Continued Line 2\")"),
        "final continuation line must be omitted:\n{exported}"
    );
    assert!(report.omitted_native_commands >= 4);
}

#[cfg(unix)]
#[test]
fn export_stampalbum_to_txt_aborts_without_overwrite_when_backup_fails() {
    use std::os::unix::fs::PermissionsExt;

    let dir = tempfile::tempdir().expect("tempdir");
    let src = dir.path().join("Protected.stampalbum");
    let dst = dir.path().join("Protected.txt");
    fs::write(&src, "STAMPALBUM 1\nNATIVE_PAGE_START\n").expect("write src");
    fs::write(&dst, "PAGE_START\n# keep original\n").expect("write original dst");

    // Make directory read-only so creating a sibling backup fails while dst itself is writable.
    let orig_perms = fs::metadata(dir.path()).expect("meta").permissions();
    let mut ro_perms = orig_perms.clone();
    ro_perms.set_mode(0o555);
    fs::set_permissions(dir.path(), ro_perms).expect("set dir readonly");

    let res = export_stampalbum_to_txt(&src, &dst);

    // Restore permissions immediately so tempdir cleanup always succeeds.
    fs::set_permissions(dir.path(), orig_perms).expect("restore dir perms");

    // Skip assertion if running as root (where 0o555 still allows writes).
    if res.is_err() {
        assert_eq!(
            fs::read_to_string(&dst).expect("re-read dst"),
            "PAGE_START\n# keep original\n",
            "existing .txt must NOT be overwritten when backup fails"
        );
    }
}

#[test]
fn convert_txt_to_stampalbum_tracks_exact_source_lines_across_duplicate_commands() {
    let dir = tempfile::tempdir().expect("tempdir");
    let src = dir.path().join("Duplicates.txt");
    let dst = dir.path().join("Duplicates.stampalbum");

    let legacy_txt = "\
ALBUM_PAGES_SIZE (215.9 279.4)
ALBUM_PAGES_MARGINS (15.0 15.0 15.0 15.0)
ALBUM_PAGES_SPACING (5.0 5.0)
PAGE_START
ROW_START_FS (HN 6)
STAMP_ADD (25.0 30.0 \"1\" \"\" \"First\" \"\")
PAGE_START
ROW_START_FS (HN 6)
STAMP_ADD (25.0 30.0 \"2\" \"\" \"Second\" \"\")
";
    fs::write(&src, legacy_txt).expect("write duplicates txt");

    let report =
        crate::native_pdf::albumeasy::convert_txt_to_stampalbum(&src, &dst).expect("convert");
    let converted = fs::read_to_string(&dst).expect("read converted");

    let row_lines: Vec<usize> = converted
        .lines()
        .enumerate()
        .filter(|(_, l)| l.trim() == "ROW_START_FS (HN 6)")
        .map(|(i, _)| i + 1)
        .collect();
    assert_eq!(
        row_lines.len(),
        2,
        "expected 2 duplicate ROW_START_FS lines"
    );
    // Exact emitted-to-source tracking must map the FIRST duplicate to source line 5
    // and the SECOND duplicate to source line 8 (even with prepended metadata header lines!).
    assert_eq!(report.source_line_for_converted_line(row_lines[0]), Some(5));
    assert_eq!(report.source_line_for_converted_line(row_lines[1]), Some(8));
}

#[test]
fn export_stampalbum_to_txt_omits_bare_hex_and_rgb_colors_without_misclassifying_numeric_borders() {
    let dir = tempfile::tempdir().expect("tempdir");
    let src = dir.path().join("ColorEdge.stampalbum");
    let dst = dir.path().join("ColorEdge.txt");

    let script = "\
STAMPALBUM 1
NATIVE_PAGE_SIZE (215.9 279.4)
NATIVE_PAGE_MARGINS (15.0 15.0 15.0 15.0)
NATIVE_PAGE_SPACING (5.0 5.0)
NATIVE_PAGE_BORDER (0.1 0.5 0.1 1.0)
NATIVE_BORDER_COLOR (FF0000)
COLOR_ALBUM_BORDER (\"rgb(255, 0, 0)\")
NATIVE_STAMP_BACKGROUND (\"rgba(250, 240, 230, 0.9)\")
NATIVE_PAGE_START
";
    fs::write(&src, script).expect("write src");

    export_stampalbum_to_txt(&src, &dst).expect("export");
    let exported = fs::read_to_string(&dst).expect("read exported");

    // 4-arg numeric border must stay active!
    assert!(
        exported.contains("\nALBUM_PAGES_BORDER (0.1 0.5 0.1 1.0)\n"),
        "numeric 4-arg border must remain active:\n{exported}"
    );
    // Bare 6-digit hex, rgb(...), and rgba(...) must all be omitted!
    assert!(
        exported.contains("# [OMITTED-NATIVE] NATIVE_BORDER_COLOR (FF0000)"),
        "bare hex must be omitted:\n{exported}"
    );
    assert!(
        exported.contains("# [OMITTED-NATIVE] COLOR_ALBUM_BORDER (\"rgb(255, 0, 0)\")"),
        "rgb() color must be omitted:\n{exported}"
    );
    assert!(
        exported
            .contains("# [OMITTED-NATIVE] NATIVE_STAMP_BACKGROUND (\"rgba(250, 240, 230, 0.9)\")"),
        "rgba() color must be omitted:\n{exported}"
    );
}
