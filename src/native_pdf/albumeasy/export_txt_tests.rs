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
