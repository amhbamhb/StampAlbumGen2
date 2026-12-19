use super::{render_bootstrap_html, render_html};
use crate::review_ui::MatcherPayload;

fn minimal_payload() -> MatcherPayload {
    MatcherPayload {
        left: vec![],
        right: vec![],
        album_name: "Testland".to_string(),
        colnect_dir: "Albums/Testland/colnect_inbox".to_string(),
        colnect_file_count: 0,
        show_imageless_left_rows: false,
        default_catalog_code: "sg".to_string(),
        default_sort_mode: "year_series_date_catalog".to_string(),
        odd_row_color: "#ffffff".to_string(),
        even_row_color: "#f2f2f2".to_string(),
        first_column_color: "#f2f6fb".to_string(),
        second_column_color: "#ffffff".to_string(),
        series_default_checked: true,
        description_default_checked: true,
        watermark_default_checked: true,
        design_default_checked: true,
        engraving_default_checked: true,
        perforation_default_checked: true,
        context_default_checked: true,
        colnect_links_default_checked: true,
        colnect_image_url_default_checked: true,
        colnect_metadata_default_checked: true,
        replace_sg_number_default_checked: false,
        right_unmatched_only_default_checked: false,
        albumeasy_auto_generate_pdf_default: false,
        albumeasy_cli_configured: false,
        pdf_renderer: "native_pdf".to_string(),
        catalog_family_options: vec![],
        catalog_family_registry: crate::catalog::build_catalog_family_registry(&[]),
        inferred_initial_catalog_code: String::new(),
        album_format_status: Default::default(),
    }
}

#[test]
fn bootstrap_html_uses_default_inbox_hint_when_missing() {
    let html = render_bootstrap_html(None);
    assert!(html.contains("Colnect inbox hint: samples/colnect_inbox"));
}

#[test]
fn bootstrap_html_uses_custom_inbox_hint_when_present() {
    let html = render_bootstrap_html(Some("Albums/Testland/custom_inbox"));
    assert!(html.contains("Colnect inbox hint: Albums/Testland/custom_inbox"));
}

#[test]
fn bootstrap_html_contains_health_and_runtime_log_hooks() {
    let html = render_bootstrap_html(None);
    assert!(html.contains("/health"));
    assert!(html.contains("/runtime-log"));
    assert!(html.contains("id='runtimeLog'"));
}

#[test]
fn bootstrap_html_exposes_edit_config_action() {
    let html = render_bootstrap_html(None);
    assert!(html.contains("openConfigEditor()"));
    assert!(html.contains("Edit Config"));
}

#[test]
fn compare_html_embeds_payload_and_core_shell() {
    let payload = minimal_payload();
    let html = render_html(&payload);
    assert!(html.contains("const payload ="));
    assert!(html.contains("\"album_name\":\"Testland\""));
    assert!(html.contains("id='leftPanel'"));
    assert!(html.contains("id='rightPanel'"));
}

#[test]
fn compare_html_contains_backend_recovery_banner() {
    let payload = minimal_payload();
    let html = render_html(&payload);
    assert!(html.contains("id='reconnectBannerCompare'"));
    assert!(html.contains("retryBackendHealthCheckCompare"));
    assert!(html.contains("Connection lost, retrying..."));
}

#[test]
fn compare_html_contains_runtime_log_hooks() {
    let payload = minimal_payload();
    let html = render_html(&payload);
    assert!(html.contains("id='runtimeLogCompare'"));
    assert!(html.contains("id='showRuntimeLogCompare'"));
    assert!(html.contains("copyRuntimeLogCompare()"));
}

#[test]
fn compare_html_has_country_scoped_pdf_filters_only_on_review_screen() {
    let html = render_html(&minimal_payload());
    assert!(html.contains("id='reviewPdfemissionSummary'>Emission: All"));
    assert!(html.contains("id='reviewPdfformatSummary'>Format: All"));
    assert!(html.contains("class ReviewPdfFilters"));
    assert!(html.contains("reviewui.pdf.colnectFilters."));
    assert!(html.contains("filters: reviewPdfFilters.getSelection()"));
    assert!(!render_bootstrap_html(None).contains("reviewPdfemissionSummary"));
}

#[test]
fn both_pull_screens_embed_saved_country_url_controls() {
    for html in [render_bootstrap_html(None), render_html(&minimal_payload())] {
        assert!(html.contains("id='stampworldCountryUrl'"));
        assert!(html.contains("id='saveStampworldCountryUrl'"));
        assert!(html.contains("class StampWorldCountryUrl"));
        assert!(html.contains("await stampworldCountryUrl.ensureSaved(country)"));
        assert!(!html.contains("{country_url_controls}"));
    }
}

#[test]
fn both_pull_screens_explain_start_failures_and_offer_site_accounts() {
    for html in [render_bootstrap_html(None), render_html(&minimal_payload())] {
        assert!(html.contains("function showStampWorldStartError(message)"));
        assert!(html.contains("StampWorld pull could not start"));
        assert!(html.contains("Enter Credentials"));
        assert!(html.contains("'Not Now'"));
        assert!(html.contains("openSiteAccountsDialog(accountReason)"));
        assert!(html.contains("id='siteAccountsReason' hidden"));
        assert!(html.contains("Save your credentials, then run the StampWorld pull again."));
    }
    assert!(render_bootstrap_html(None).contains("showStampWorldStartError(j.message)"));
    assert!(render_html(&minimal_payload()).contains("showStampWorldStartError(backendMessage)"));
}

#[test]
fn both_screens_embed_config_staleness_dialog_and_hooks() {
    for html in [render_bootstrap_html(None), render_html(&minimal_payload())] {
        assert!(html.contains("id='configStaleDialog'"));
        assert!(html.contains("id='btnConfigStaleBadge'"));
        assert!(html.contains("/api/config-staleness"));
        assert!(html.contains("/api/config-upgrade"));
        assert!(html.contains("openConfigStalenessDialog()"));
        assert!(html.contains("executeConfigUpgrade()"));
        assert!(html.contains("Why the app never modifies config.toml automatically on launch"));
        assert!(html.contains("Built-in Defaults Apply Automatically"));
    }
}

#[test]
fn both_screens_embed_help_manual_button() {
    for html in [render_bootstrap_html(None), render_html(&minimal_payload())] {
        assert!(html.contains("/help-manual.pdf"));
        assert!(html.contains("Help Manual"));
    }
}

#[test]
fn both_screens_embed_app_icon() {
    for html in [render_bootstrap_html(None), render_html(&minimal_payload())] {
        assert!(html.contains("/app-icon.ico"));
    }
}

#[test]
fn compare_html_exposes_convert_to_stampalbum_button_and_pdf_renderer() {
    let payload = minimal_payload();
    let html = render_html(&payload);
    assert!(html.contains("id='reviewConvertStampalbumBtn'"));
    assert!(html.contains("convertToStampalbumReview()"));
    assert!(html.contains("Convert to .stampalbum"));
    assert!(html.contains("id='reviewStampalbumStatusBadge'"));
    assert!(html.contains("id='reviewExportTxtBtn'"));
    assert!(html.contains("openExportTxtModal()"));
    assert!(html.contains("id='exportTxtModalBackdrop'"));
    assert!(html.contains("id='exportTxtFeedbackBanner'"));
    assert!(html.contains("id='exportTxtOpenFolderBtn'"));
    assert!(html.contains("id='exportTxtAckCheckbox'"));
    assert!(html.contains("id='exportTxtConfirmBtn'"));
    assert!(html.contains("runExportStampalbumToTxt()"));
    assert!(html.contains("id='convertSourceEditorWrap'"));
    assert!(html.contains("id='convertSourceTextarea'"));
    assert!(html.contains("saveAndReconvertSourceTxt()"));
    assert!(html.contains("id='reviewPdfActionLogBtn'"));
    assert!(html.contains("id='reviewPdfActionLogPanel'"));
    assert!(html.contains("togglePdfActionLogPanel()"));
    assert!(html.contains("id='convertStampalbumModalBackdrop'"));
    assert!(html.contains("id='convertModalIssues'"));
    assert!(html.contains("id='convertModalChanges'"));
    assert!(html.contains("openConvertStampalbumModal("));
    assert!(html.contains("button.btn-pdf"));
    assert!(html.contains("button.btn-config"));
    assert!(html.contains("button.btn-create-theme"));
    assert!(html.contains("button.btn-info"));
    assert!(html.contains("class='btn-pdf reviewPdfGenerateButton'"));
    assert!(html.contains("class='groupCard pdfSectionCard collapsibleSection'"));
    assert!(
        html.contains("data-collapse-key='reviewui.section.sessionSetup' data-default-open='0'")
    );
    assert!(
        html.contains("data-collapse-key='reviewui.section.pdfGeneration' data-default-open='1'")
    );
    assert!(
        html.contains("data-collapse-key='reviewui.section.reviewOptions' data-default-open='0'")
    );
    assert!(html.contains("<div class='sessionSectionTitle'>Stamp Page Import</div>"));
    assert!(html.contains("Stamp Page Import (PDF/HTML)&#8230;"));
    assert!(html.contains("id='syncCompareScroll'"));
    assert!(html.contains("toggleCompareScrollSync()"));
    assert!(!html.contains("sessionSectionTitle'>Navigation<"));
    let toolbar_pos = html
        .find("class='actionRows compareToolbarTop'")
        .expect("compareToolbarTop present");
    let panels_pos = html
        .find("id='comparePanels'")
        .expect("comparePanels present");
    let log_pos = html
        .find("id='runtimeLogComparePanel'")
        .expect("runtimeLogComparePanel present");
    assert!(
        toolbar_pos < panels_pos,
        "shared Candidate Management / Match Actions bar should sit above comparePanels"
    );
    assert!(
        log_pos > panels_pos,
        "runtime log should appear at the bottom below comparePanels"
    );
    assert!(html.contains("\"pdf_renderer\":\"native_pdf\""));
}

#[test]
fn compare_html_embeds_per_stamp_native_style_modal_and_hooks() {
    let html = render_html(&minimal_payload());
    assert!(!html.contains("{compare_stamp_style_modal_html}"));
    assert!(html.contains("id='stampStyleBackdrop'"));
    assert!(html.contains("id='ssStampShape'"));
    assert!(html.contains("id='stampStylePrevShapeSvg'"));
    assert!(html.contains("value='HEXAGON'"));
    assert!(html.contains("value='TRAPEZOID'"));
    assert!(html.contains("value='PARALLELOGRAM_R'"));
    assert!(html.contains("value='ROUNDED_RECT'"));
    assert!(html.contains("value='ARCH'"));
    assert!(html.contains("value='SHIELD'"));
    assert!(html.contains("value='HEART'"));
    assert!(html.contains("id='stampStylePreviewStage'"));
    assert!(html.contains("id='stampStyleOpenBtn'"));
    assert!(html.contains("openStampStyleModal()"));
    assert!(html.contains("saveStampStyle(false)"));
    assert!(html.contains("saveStampStyle(true)"));
    assert!(html.contains("fetch('/save-stamp-style'"));
    assert!(html.contains("1. Frame &amp; Background"));
    assert!(html.contains("2. Side &amp; Image Labels"));
    assert!(html.contains("3. Image &amp; Text"));
    assert!(!html.contains("{compare_db_upgrade_dialog_html}"));
    assert!(html.contains("id='dbUpgradeDialog'"));
    assert!(html.contains("id='btnDbUpgradeBadge'"));
    assert!(html.contains("id='stampStyleDbUpgradeNotice'"));
    assert!(html.contains("/api/db-upgrade-status"));
    assert!(html.contains("/api/db-upgrade"));
    assert!(html.contains("Automatic Backup &amp; Auto-Restore Protection"));
    assert!(html.contains("Not Now (Keep Current Database)"));
    assert!(html.contains("Back Up &amp; Update Database Now"));
    // Verify Stamp Style dropdowns only offer exact valid Native PDF tokens (MT-04)
    assert!(!html.contains("<option value='DOUBLE'>"));
    assert!(html.contains("<option value='DOT_DASH'>"));
    assert!(html.contains("<option value='CORNER'>"));
    assert!(!html.contains("<option value='LEFT'>"));
    assert!(!html.contains("<option value='RIGHT'>"));
    assert!(html.contains("<option value='ALIGN'>"));
    assert!(html.contains("<option value='CNR_CENTER'>"));
    // Verify honest Native PDF-only storage note and existing heading/caption preview slots
    assert!(html.contains("Native PDF feature only:"));
    assert!(!html.contains("Classic AlbumEasy <code>.txt</code> files remain 100% compatible."));
    assert!(html.contains("id='stampStylePrevHeading'"));
    assert!(html.contains("id='stampStylePrevCaption'"));
    assert!(html.contains("id='stampStyleFitStatus'"));
    assert!(html.contains("id='ssFeatureBoxAutoExpand'"));
    assert!(html.contains("/api/stamp-preview-text?rowid="));
    // Verify non-destructive per-stamp image rotation controls (Issue #184)
    assert!(html.contains("id='ssImageRotationDeg'"));
    assert!(html.contains("id='ssRotationAdjustDims'"));
    assert!(html.contains("id='ssQuickRotateReadout'"));
    assert!(html.contains("id='ssRotationDimsReadout'"));
    assert!(html.contains("id='stampStyleDimsBar'"));
    assert!(html.contains("id='ssBoxSizingDimsReadout'"));
    assert!(html.contains("id='stampStylePrevImgWrap'"));
    assert!(html.contains("rotateStampStyleBy(-90)"));
    assert!(html.contains("rotateStampStyleBy(90)"));
    assert!(html.contains("setStampStyleRotation(45)"));
}

#[test]
fn compare_html_embeds_manual_db_backups_card_and_restore_modal() {
    let html = render_html(&minimal_payload());
    assert!(!html.contains("{compare_db_backup_restore_modal_html}"));
    assert!(html.contains("Database Backups"));
    assert!(html.contains("id='reviewDbBackupNowBtn'"));
    assert!(html.contains("id='reviewDbOpenBackupsBtn'"));
    assert!(html.contains("id='reviewDbRestoreBtn'"));
    assert!(html.contains("id='reviewDbBackupCountBadge'"));
    assert!(html.contains("id='dbBackupRestoreDialog'"));
    assert!(html.contains("/api/db-backups"));
    assert!(html.contains("/api/db-backup-now"));
    assert!(html.contains("/api/open-db-backups-folder"));
    assert!(html.contains("/api/db-restore-backup"));
    assert!(html.contains("db_backups/"));
}

#[test]
fn compare_html_destructive_deletes_use_red_warning_modal() {
    let html = render_html(&minimal_payload());
    // Regression: Cancel button must bind to .destructiveConfirmCancel (not stale .neutral)
    assert!(html.contains("class='btn-subtle destructiveConfirmCancel'"));
    assert!(html.contains("dlg.querySelector('.destructiveConfirmCancel')"));
    assert!(!html.contains("dlg.querySelector('.neutral')"));
    // Both left delete, right candidate delete, and clear Colnect link must use the red warning modal
    assert!(html.contains("async function deleteCurrentLeft()"));
    assert!(html.contains("if (!await confirmDestructiveActionCompare(warning)) return;"));
    assert!(html.contains(
        "if (!await confirmDestructiveActionCompare(warning, 'Delete candidate warning', 'Delete candidate')) return;"
    ));
    assert!(html.contains("'Clear Colnect link warning'"));
    // Config editor Delete Album Override must also use the red destructive warning modal
    assert!(html.contains("function confirmDestructiveConfigAction("));
    assert!(html.contains("Delete album override warning"));
    assert!(html.contains(r#"class="cfgDangerBtn cfgHidden""#));
    assert!(html.contains(".cfgDestructiveDialog"));
}

#[test]
fn config_editor_groups_colnect_fields_high_with_distinct_colors() {
    let html = render_html(&minimal_payload());
    let colnect_pos = html
        .find("id: \"colnect_fields\"")
        .expect("colnect_fields group present");
    let page_borders_pos = html
        .find("id: \"page_borders\"")
        .expect("page_borders group present");
    assert!(
        colnect_pos < page_borders_pos,
        "Colnect & Stamp Fields group should appear near the top before Page & Borders"
    );
    for group_id in [
        "colnect_fields",
        "page_borders",
        "title_header",
        "footer",
        "stamps_layout",
        "cover_templates",
        "sources_app",
        "additional",
    ] {
        assert!(
            html.contains(&format!("data-group-id=\"{}\"", group_id)),
            "expected distinct color CSS for config editor group {group_id}"
        );
    }
}

#[test]
fn compare_html_fit_indicator_does_not_promise_unavailable_height_autofit() {
    let html = render_html(&minimal_payload());
    assert!(html.contains("const widthScale = boxW > pageW ? (pageW / boxW) : 1.0;"));
    assert!(html.contains("const heightAfterWidthFit = Math.max(1.0, boxH * widthScale);"));
    assert!(html.contains(
        "const exceedsHeightAfterWidthFit = heightAfterWidthFit + estMetaH > pageH - 2.0;"
    ));
    assert!(html.contains(
        "const canAutoFitHeight = !!s.feature_box_auto_expand || isRotated || (insideTextH > 0 && (insideTextH + minPhotoH) > availInsideH);"
    ));
    assert!(html.contains("if (exceedsHeightAfterWidthFit && !canAutoFitHeight)"));
    assert!(html.contains("Native PDF will not auto-fit height without Dedicated Showcase Row"));
}

#[test]
fn compare_html_renders_tabbed_edit_stamp_modal_with_live_preview_and_print_toggles() {
    let html = render_html(&minimal_payload());
    assert!(html.contains("id='leTabBtn_base'"));
    assert!(html.contains("id='leTabBtn_colnect'"));
    assert!(html.contains("id='leTabBtn_dims'"));
    assert!(html.contains("id='leTabBtn_image'"));
    assert!(html.contains("Live Album Text Stream"));
    assert!(html.contains("id='leftEditorPrevSeries'"));
    assert!(html.contains("id='leftEditorPrevHeading'"));
    assert!(html.contains("id='leftEditorPrevCaptionCentre'"));
    assert!(html.contains("data-vis-key='catalog_numbers'"));
    assert!(html.contains("data-vis-key='series'"));
    assert!(html.contains("data-vis-key='colnect.paper'"));
    assert!(html.contains("id='leftEditorApplySeriesVisBtn'"));
    assert!(html.contains("Reset Print Toggles to Config"));
    assert!(html.contains("/api/stamp-live-preview"));
    assert!(html.contains("/save-stamp-field-visibility"));
    assert!(html.contains("data-vis-key='stamp_name'"));
    assert!(html.contains("data-vis-key='colnect.name'"));
    assert!(html.contains("function updateLeftEditorApplySeriesBtnState()"));
    assert!(html.contains("Array.isArray(data.updated_styles)"));
    assert!(html.contains("function hasUnsavedLeftEditorSeriesOrYear("));
    assert!(html.contains("leftEditorLoadedVisibilityKeys"));
    assert!(
        html.contains(
            "if (applyLeftEditorCatalogSearchChoice()) scheduleLeftEditorLivePreview(40);"
        )
    );
}

#[test]
fn config_editor_uses_horizontal_tabs_and_clickable_boolean_switches() {
    let html = render_html(&minimal_payload());
    assert!(html.contains("id=\"cfgTabsBar\""));
    assert!(html.contains("function switchConfigEditorTab("));
    assert!(html.contains("class='cfgTabPane'"));
    assert!(html.contains("class='cfgBoolSwitch"));
    assert!(html.contains("role='switch'"));
    assert!(html.contains("function onConfigBoolToggleChanged("));
    assert!(html.contains("function readConfigInputElementValue("));
    assert!(html.contains("is-empty-match"));
    assert!(html.contains("id=\"cfgEmptySearchNotice\""));
}

#[test]
fn compare_html_renders_text_blocks_manager_modal_and_series_note_shortcut() {
    let html = render_html(&minimal_payload());
    assert!(html.contains("id='reviewTextBlocksBtn'"));
    assert!(html.contains("id='reviewTextBlocksBadge'"));
    assert!(html.contains("openTextBlocksModal()"));
    assert!(html.contains("id='textBlocksBackdrop'"));
    assert!(html.contains("id='tbUpgradeBanner'"));
    assert!(html.contains("tbEnableTableUpgrade()"));
    assert!(html.contains("id='tbImportBar'"));
    assert!(html.contains("tbImportWikipedia()"));
    assert!(html.contains("id='tbStyleColumnsPreset'"));
    assert!(html.contains("id='tbStyleColFlow'"));
    assert!(html.contains("id='tbStyleTitleSpan'"));
    assert!(html.contains("id='tbStyleBoxBorder'"));
    assert!(html.contains("id='tbStyleBoxFill'"));
    assert!(html.contains("tbApplyMarkdownAction(\"colsplit\")"));
    assert!(html.contains("id='tbTestRenderBtn'"));
    assert!(html.contains("tbTestRenderPage()"));
    assert!(html.contains("id='tbOpenPreviewPdfLink'"));
    assert!(html.contains("/api/text-blocks/save"));
    assert!(html.contains("/api/text-blocks/delete"));
    assert!(html.contains("/api/text-blocks/reorder"));
    assert!(html.contains("/api/text-blocks/import-wikipedia"));
    assert!(html.contains("/api/text-blocks/preview"));
    assert!(html.contains("id='leftTextBlocksOpenBtn'"));
    assert!(html.contains("id='leftTextBlocksBadge'"));
    assert!(html.contains("openCurrentLeftSeriesNote()"));
    assert!(html.contains("+ Series Note"));
    assert!(!html.contains("{compare_text_blocks_modal_html}"));
    assert!(!render_bootstrap_html(None).contains("id='textBlocksBackdrop'"));
}

#[test]
fn compare_html_embeds_drag_and_drop_image_upload_hooks() {
    let html = render_html(&minimal_payload());
    assert!(html.contains("initImageDragAndDrop()"));
    assert!(html.contains("/api/upload-left-image"));
    assert!(html.contains("/api/upload-right-image"));
    assert!(html.contains("imgbox-droppable"));
    assert!(html.contains("id='reviewQuickImageFileInput'"));
    assert!(html.contains("id='addModeCandidate'"));
    assert!(html.contains("id='leftEditorUploadDropZone'"));
    assert!(html.contains("id='addUploadDropZone'"));
    assert!(html.contains("Replace the existing image on"));
    // Issue #198 & #208: regex apostrophe escaping, URL scheme validation, and no DOMParser HTML parsing
    assert!(html.contains(".replace(/'/g, '&#39;')"));
    assert!(html.contains("const validatedSrc = safeImageSrc(src || '');"));
    assert!(html.contains("const safeSrc = html(validatedSrc);"));
    assert!(html.contains("src='${safeSrc}'"));
    assert!(!html.contains("DOMParser"));
    assert!(html.contains("/api/image-upload-status?job_id="));
}
