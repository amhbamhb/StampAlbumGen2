use super::{
    BACKEND_NOT_RESPONDING_MESSAGE, CONFIG_STALENESS_CLIENT_JS, FOOTER_YEAR_UPDATE_JS,
    MatcherPayload, UPDATE_CLIENT_JS, render_app_footer_html, render_config_editor_assets,
    render_config_staleness_dialog_html, render_footer_year_script, render_reconnect_banner_html,
    render_runtime_log_panel_html, render_update_dialog_html,
};

use super::compare_assets::{
    compare_head_css, render_add_modal_html, render_compare_action_rows_html,
    render_compare_filters_html, render_compare_panels_html, render_compare_top_html,
    render_convert_stampalbum_modal_html, render_db_backup_restore_modal_html,
    render_db_upgrade_dialog_html, render_export_txt_modal_html, render_op_busy_modal_html,
    render_stamp_style_modal_html, render_text_blocks_modal_html,
};

use crate::review_ui::views::shared::ReconnectBannerParams;
use crate::review_ui::views::shared::RuntimeLogPanelParams;

pub(super) fn render_html(payload: &MatcherPayload) -> String {
    let json =
        serde_json::to_string(payload).unwrap_or_else(|_| "{\"left\":[],\"right\":[]}".to_string());
    let compare_css = compare_head_css();
    let reconnect_banner_compare_html = render_reconnect_banner_html(
        &(ReconnectBannerParams {
            banner_id: "reconnectBannerCompare",
            title_id: "reconnectBannerCompareTitle",
            text_id: None,
            text_html: None,
            extra_html: "\n        <button class='btn-refresh' onclick='refreshState()'>Refresh</button>\n        <button class='btn-config' onclick='openConfigEditor()'>Edit Config</button>",
            retry_fn: "retryBackendHealthCheckCompare",
            reload_fn: "reloadCurrentPageCompare",
            meta_id: "reconnectBannerCompareMeta",
        }),
    );
    let runtime_log_compare_panel_html = render_runtime_log_panel_html(
        &(RuntimeLogPanelParams {
            panel_id: "runtimeLogComparePanel",
            panel_style: "border:1px solid #dbe4ec;border-radius:12px;background:#fbfdff;padding:12px 14px;margin-top:14px;box-shadow:0 2px 8px rgba(15, 23, 42, 0.04);",
            header_style: "display:flex;gap:8px;justify-content:space-between;align-items:center;flex-wrap:wrap;margin-bottom:8px;",
            controls_style: "display:flex;gap:8px;align-items:center;flex-wrap:wrap;",
            body_id: "runtimeLogCompareBody",
            textarea_id: "runtimeLogCompare",
            checkbox_id: "showRuntimeLogCompare",
            toggle_fn: "toggleRuntimeLogVisibilityCompare",
            copy_fn: "copyRuntimeLogCompare",
        }),
    );
    let compare_top_html = render_compare_top_html(&reconnect_banner_compare_html);
    let compare_filters_html = render_compare_filters_html();
    let compare_action_rows_html = render_compare_action_rows_html();
    let compare_panels_html = render_compare_panels_html();
    let compare_add_modal_html = render_add_modal_html();
    let compare_op_busy_modal_html = render_op_busy_modal_html();
    let compare_convert_modal_html = render_convert_stampalbum_modal_html();
    let compare_export_txt_modal_html = render_export_txt_modal_html();
    let compare_stamp_style_modal_html = render_stamp_style_modal_html();
    let compare_text_blocks_modal_html = render_text_blocks_modal_html();
    let compare_db_upgrade_dialog_html = render_db_upgrade_dialog_html();
    let compare_db_backup_restore_modal_html = render_db_backup_restore_modal_html();
    let local_catalog_select_assets =
        " <div class='sessionRow'>
                        <button class='btn-config' onclick='openConfigEditor()'>Edit Local Config</button>

                        <label for='defaultCatalogSelect'>Local Catalog</label>
                        <select id='defaultCatalogSelect' onchange='changeCountryDefaultCatalog()'>
                            <option value='sg'>Stanley Gibbons (SG)</option>
                                 <option value='sw'>StampWorld (SW)</option>
                            <option value='sn'>Scott Number (SN)</option>
                            <option value='mi'>Michel (MI)</option>
                            <option value='yt'>Yvert (YT)</option>
                            <option value='afa'>AFA</option>
                            <option value='nvp'>NVP</option>
                            <option value='un'>Unificato (UN)</option>
                            <option value='col'>Colnect (COL)</option>
                        </select>
                        <button class='btn-config' onclick='saveCatalogDefaultToConfig()'>Update Local Config Default</button>
                    </div>";
    let import_colnect_files =
        " <div class='sessionSectionTitle'>Import Colnect - User Created Files</div>
        <div class='sessionRow'>
            <button id='importColnectPickBtn' class='btn-create-theme' onclick='pickAndCopyColnectFileReview()'>Browse &amp; Copy Colnect
                File&#8230;</button>
            <button id='importColnectBtn' class='btn-import' onclick='importColnectFilesReview()'>Import Colnect - User Created Files</button>
            <button id='refreshColnectBtn' class='btn-refresh' onclick='refreshColnectCandidatesReview()'>Refresh Colnect</button>
            <span id='reviewColnectCopyCountBadge' class='badge'>Files: 0</span>
        </div>";
    let colnect_destination_dir_path =
        "<div class='reviewColnectDestination'>
            Destination: <code id='reviewColnectDirPath' class='reviewColnectDirPath'>(unknown)</code>
        </div>";
    let colnect_import_status =
        " <div id='colnectImportStatus' class='colnectImportStatus sessionStatusBox sessionStatusGreen'>
            <div class='colnectImportSpinRow'>
                <span class='colnectImportSpinner initiallyHidden'></span>
                <span id='colnectImportStatusText' class='colnectImportStatusText'>Ready</span>
            </div>
            <div id='colnectImportLog' class='colnectImportLog initiallyHidden'></div>
        </div>";
    let stampworld_pull_year_setup =
        "
            <div class='sessionRow reviewSwRow reviewSwYearRow'>
                <div class='reviewSwYearLine'>
                    <label for='reviewSwStartYear' class='reviewPdfYearLabel'>Start Year</label>
                    <input id='reviewSwStartYear' type='number' placeholder='Start' min='1840' max='2100' />
                </div>
                <div class='reviewSwYearLine'>
                    <label for='reviewSwEndYear' class='reviewPdfYearLabel'>End Year</label>
                    <input id='reviewSwEndYear' type='number' placeholder='End' min='1840' max='2100' />
                </div>
            </div>";
    let stampworld_pull_command_preset = "
            <div class='sessionRow reviewSwRow reviewSwPresetRow'>
                <label for='reviewSwPreset'>Command Preset</label>
                <select id='reviewSwPreset'>
                    <option value='basic'>Basic Pull</option>
                    <option value='overwrite_album'>Overwrite Album Output</option>
                    <option value='overwrite_all'>Overwrite Album + Images</option>
                    <option value='bounded_pages'>Limit Pages (fast test)</option>
                    <option value='accept_typo'>Auto Accept Source Typos</option>
                </select>
            </div>";
    let stampworld_pull_command_info =
        "
           <div class='sessionRow reviewSwRow reviewSwFlagsRow'>
                        <label for='reviewSwExtraFlags'>Extra Flags</label>
                        <input id='reviewSwExtraFlags' class='reviewSwExtraFlagsInput' type='text' placeholder='--max-pages 20 --stop-after-no-hits 5' />
                    </div>
                    <div class='sessionRow reviewSwRow reviewSwActionRow'>
                        <button class='btn-import reviewSwRunButton' onclick='runReviewStampWorldPull()'>Run StampWorld pull for <span id='reviewSwRunCountry'>this country</span></button>
                    </div>
                    <div class='sessionRow reviewSwRow reviewSwCommandRow'>
                        <strong>Suggested command:</strong>
                        <code id='reviewSwCmd'></code>
                    </div>
                    <div class='sessionRow reviewSwRow reviewSwCommandRow'>
                        <button class='btn-refresh' onclick='copyReviewStampWorldCommand()'>Copy</button>
                    </div>";
    let stampworld_pull_review_status =
        "
             <div id='reviewSwStatusWrap' class='reviewSwStatusWrap sessionStatusBox sessionStatusAmber'>
                        <span id='reviewSwRunSpinner' class='colnectImportSpinner initiallyHidden'></span>
                        <span id='reviewSwRunStatus' class='reviewSwStatusText'>Ready</span>
                    </div>
                    <div id='reviewSwPullLogPanel' class='reviewSwLogPanel initiallyHidden'>
                        <div class='reviewSwLogTitle'>StampWorld Pull Progress: Real-Time Log</div>
                        <textarea id='reviewSwPullLog' readonly class='reviewSwLogBox'></textarea>
                    </div>";

    let stampworld_sort_order_selector =
        "<div class='pdfFieldBlock'>
            <div class='pdfFieldLabelRow'>
                <label for='reviewPdfSortMode' class='pdfFieldLabel'>Stamp Sort Order</label>
            </div>
            <div class='pdfOrderControlRow'>
                <select id='reviewPdfSortMode' class='reviewPdfSortSelect' onchange='changePdfSortMode()'>
                    <option value='year_series_date_catalog'>Year then issue date in series then catalog number (default)</option>
                    <option value='catalog'>Catalog number</option>
                    <option value='year_catalog'>Year then catalog number</option>
                    <option value='series_catalog'>Series then catalog number</option>
                    <option value='series_date_catalog'>Series then issue date then catalog number</option>
                    <option value='rowid'>DB row id</option>
                    <option value='colnect_id'>Colnect ID</option>
                </select>
                <button id='reviewPdfSortModeMakeDefaultBtn' class='btn-config initiallyHidden' type='button' onclick='makePdfSortModeDefault()'>Make default?</button>
                <button id='reviewPdfSortModeResetDefaultBtn' class='warn initiallyHidden' type='button' onclick='resetPdfSortModeDefault()'>Reset default</button>
            </div>
        </div>";
    let stampworld_generate_pdf_button =
            "<button id='reviewPdfBtn' class='btn-pdf reviewPdfGenerateButton'
        onclick='generatePdfNowReview()' title='Generate the album PDF using the configured renderer (Native PDF or AlbumEasy).'
        >Generate PDF Now</button>
            <button id='reviewPdfPreviewBtn' class='btn-info' type='button' onclick='previewLastPdfReview()'>Preview Last PDF</button>
            <span id='reviewStampalbumStatusBadge' class='badge stampalbumStatusBadge using-stampalbum' title='Active album file format for this country.'>Using .stampalbum</span>
            <button id='reviewConvertStampalbumBtn' class='btn-create-theme' type='button' onclick='convertToStampalbumReview()' title='Convert this album&apos;s legacy .txt file into .stampalbum format for Native PDF (preserves the original .txt file).'>Convert to .stampalbum</button>
            <button id='reviewExportTxtBtn' class='btn-subtle' type='button' onclick='openExportTxtModal()' title='Export a legacy AlbumEasy .txt copy from the current .stampalbum (native .stampalbum values will be omitted; this country continues using .stampalbum).'>Export .txt&#8230;</button>
            <button id='reviewTextBlocksBtn' class='btn-info' type='button' onclick='openTextBlocksModal()' title='Create and manage rich Markdown country intros, era divider pages, multi-column notes, series notes, and appendices.'>Text Blocks&#8230; <span id='reviewTextBlocksBadge' class='badge'>0</span></button>
            <button id='reviewPdfActionLogBtn' class='btn-refresh' type='button' onclick='togglePdfActionLogPanel()' title='Show or hide the live step-by-step Action Output for PDF generation and conversion.'>Action Log</button>";
    let stampworld_start_end_year =
        "<div class='pdfFieldBlock'>
            <div class='pdfFieldLabelRow'>
                <span class='pdfFieldLabel'>Year Range</span>
                <span class='reviewPdfYearHint'>Leave blank to generate all pages</span>
            </div>
            <div class='pdfYearsRow'>
                <div class='reviewPdfYearLine'>
                    <label for='reviewPdfStartYear' class='reviewPdfYearLabel'>Start Year</label>
                    <input id='reviewPdfStartYear' type='number' placeholder='e.g. 1840' min='1840' max='2100'
                        class='reviewPdfYearInput' />
                </div>
                <div class='reviewPdfYearLine'>
                    <label for='reviewPdfEndYear' class='reviewPdfYearLabel'>End Year</label>
                    <input id='reviewPdfEndYear' type='number' placeholder='e.g. 2026' min='1840' max='2100'
                        class='reviewPdfYearInput' />
                </div>
                <label for='reviewPdfAlwaysShow' class='reviewPdfAlwaysShowLabel'>
                    <input id='reviewPdfAlwaysShow' type='checkbox' onchange='togglePdfAlwaysOpenPreference()' />
                    Always open PDF after generation
                </label>
            </div>
        </div>";
    let stampworld_pdf_filters =
        "<div class='pdfFieldBlock'>
            <div class='pdfFieldLabelRow'>
                <span class='pdfFieldLabel'>Country Filters</span>
                <button id='reviewPdfRefreshFilters' class='btn-refresh pdfRefreshFiltersBtn' type='button'>Refresh filter choices</button>
            </div>
            <div class='reviewPdfMetadataFilters'>
                <details class='reviewPdfFilter'>
                    <summary id='reviewPdfemissionSummary'>Emission: All</summary>
                    <div id='reviewPdfemissionChoices' class='reviewPdfFilterChoices' role='group' aria-label='PDF emission choices'></div>
                </details>
                <details class='reviewPdfFilter'>
                    <summary id='reviewPdfformatSummary'>Format: All</summary>
                    <div id='reviewPdfformatChoices' class='reviewPdfFilterChoices' role='group' aria-label='PDF format choices'></div>
                </details>
                <span id='reviewPdfFilterStatus' role='status' aria-live='polite'>Loading country filter choices...</span>
                <small>Emission/Format apply to Generate PDF Now only. Generate &amp; Close uses the year range, without these filters.</small>
            </div>
        </div>";
    let stampworld_pdf_status =
        " <div id='pdfStatusWrap' class='pdfStatusWrap sessionStatusBox sessionStatusAmber' onclick='togglePdfActionLogPanel()' style='cursor:pointer;' title='Click to show or hide step-by-step Action Output'>
                        <span id='pdfStatusSpinner' class='colnectImportSpinner initiallyHidden'></span>
                        <span id='pdfStatus' class='pdfStatusText'>Ready</span>
                    </div>
                    <div id='reviewPdfActionLogPanel' class='initiallyHidden' style='width:100%;margin-top:8px;border:1px solid #cbd5e1;border-radius:8px;background:#f8fafc;padding:8px;box-sizing:border-box;'>
                        <div style='display:flex;align-items:center;justify-content:space-between;gap:8px;flex-wrap:wrap;margin-bottom:6px;'>
                            <div style='display:flex;align-items:center;gap:8px;flex-wrap:wrap;'>
                                <strong style='font-size:12px;'>Action Output</strong>
                                <span id='reviewPdfRendererBadge' class='badge'>Renderer: native_pdf</span>
                            </div>
                            <div style='display:flex;gap:6px;'>
                                <button type='button' class='btn-refresh' onclick='copyPdfActionLog()'>Copy</button>
                                <button type='button' class='btn-subtle' onclick='clearPdfActionLog()'>Clear</button>
                                <button type='button' class='btn-subtle' onclick='togglePdfActionLogPanel(false)'>Hide</button>
                            </div>
                        </div>
                        <textarea id='reviewPdfActionLog' readonly style='width:100%;min-height:110px;max-height:240px;resize:vertical;padding:6px;border:1px solid #cbd5e1;border-radius:6px;font-family:monospace;font-size:12px;background:#ffffff;box-sizing:border-box;' placeholder='Run Generate PDF Now or Convert to .stampalbum to see step-by-step actions here.'></textarea>
                    </div>";
    // let left_edit_base_stamp_page = "<div class='leftEditorHead'>
    //         <h4 id='leftEditorTitle' class='leftEditorTitle'>123 Edit Base Stamp for <span id='currentReviewSessionCountry'>Unknown</span></h4>
    //         <p id='leftEditorHint' class='leftEditorHint'>Use this for StampWorld corrections, watermark/reference images, or fixing a bad Colnect placement.</p>
    //     </div>";
    let edit_based_page_fields = "<div class='leftEditorField'>
    <div class='leftEditorFieldHead'><label for='leftEditorSg'>Catalog # / Ref Code</label><label class='leftEditorPrintToggle' title='Show or hide the catalog number heading above this stamp'><input type='checkbox' class='leftEditorVisCb' data-vis-key='catalog_numbers' onchange='onLeftEditorVisibilityChange(this)' /> Print</label></div>
    <input id='leftEditorSg' type='text' oninput='scheduleLeftEditorLivePreview()' />
</div>
<div class='leftEditorField'>
    <div class='leftEditorFieldHead'><label for='leftEditorCatalogCodeSearch'>Catalog Type Search</label></div>
    <input id='leftEditorCatalogCodeSearch' type='text' list='leftEditorCatalogCodeSearchList'
        placeholder='Type to filter catalogs...' oninput='filterLeftEditorCatalogTypeOptions()'
        onchange='if (applyLeftEditorCatalogSearchChoice()) scheduleLeftEditorLivePreview(40);' onblur='if (tryApplyLeftEditorCatalogSearchChoice()) scheduleLeftEditorLivePreview(40);' />
</div>
<div class='leftEditorField'>
    <div class='leftEditorFieldHead'><label for='leftEditorCatalogCodeSelect'>Catalog Type</label></div>
    <select id='leftEditorCatalogCodeSelect' onchange='toggleLeftEditorCatalogCodeCustom(); scheduleLeftEditorLivePreview();'>
        <option value='sg'>Stanley Gibbons (SG)</option>
        <option value='sw'>StampWorld (SW)</option>
        <option value='sn'>Scott Number (SN)</option>
        <option value='mi'>Michel (MI)</option>
        <option value='yt'>Yvert (YT)</option>
        <option value='afa'>AFA</option>
        <option value='nvp'>NVP</option>
        <option value='un'>Unificato (UN)</option>
        <option value='col'>Colnect (COL)</option>
        <option value='custom'>Custom...</option>
    </select>
</div>
<div id='leftEditorCatalogCodeCustomWrap' class='leftEditorField' style='display: none;'>
    <div class='leftEditorFieldHead'><label for='leftEditorCatalogCodeCustom'>Custom Catalog Type Code</label></div>
    <input id='leftEditorCatalogCodeCustom' type='text' placeholder='e.g. zz' oninput='scheduleLeftEditorLivePreview()' />
</div>
<div class='leftEditorField'>
    <div class='leftEditorFieldHead'><label for='leftEditorYear'>Year</label><label class='leftEditorPrintToggle' title='Show or hide the Date / Year line in the Series Header'><input type='checkbox' class='leftEditorVisCb' data-vis-key='date' onchange='onLeftEditorVisibilityChange(this)' /> Print Date</label></div>
    <input id='leftEditorYear' type='number' oninput='scheduleLeftEditorLivePreview()' />
</div>
<div class='leftEditorField'>
    <div class='leftEditorFieldHead'><label for='leftEditorSeries'>Series</label><label class='leftEditorPrintToggle' title='Show or hide the Series title line in the Series Header'><input type='checkbox' class='leftEditorVisCb' data-vis-key='series' onchange='onLeftEditorVisibilityChange(this)' /> Print Series</label></div>
    <input id='leftEditorSeries' type='text' oninput='scheduleLeftEditorLivePreview()' />
</div>
<div class='leftEditorField'>
    <div class='leftEditorFieldHead'><label for='leftEditorDescription'>Description</label><label class='leftEditorPrintToggle' title='Show or hide Description under this stamp'><input type='checkbox' class='leftEditorVisCb' data-vis-key='description' onchange='onLeftEditorVisibilityChange(this)' /> Print</label></div>
    <textarea id='leftEditorDescription' oninput='scheduleLeftEditorLivePreview()'></textarea>
</div>
<div class='leftEditorField'>
    <div class='leftEditorFieldHead'><label for='leftEditorWatermark'>Watermark</label><label class='leftEditorPrintToggle' title='Show or hide Watermark in the Series Header'><input type='checkbox' class='leftEditorVisCb' data-vis-key='watermark' onchange='onLeftEditorVisibilityChange(this)' /> Print</label></div>
    <textarea id='leftEditorWatermark' oninput='scheduleLeftEditorLivePreview()'></textarea>
</div>
<div class='leftEditorField'>
    <div class='leftEditorFieldHead'><label for='leftEditorDesign'>Design</label><label class='leftEditorPrintToggle' title='Show or hide Design in the Series Header'><input type='checkbox' class='leftEditorVisCb' data-vis-key='design' onchange='onLeftEditorVisibilityChange(this)' /> Print</label></div>
    <textarea id='leftEditorDesign' oninput='scheduleLeftEditorLivePreview()'></textarea>
</div>
<div class='leftEditorField'>
    <div class='leftEditorFieldHead'><label for='leftEditorEngraving'>Engraving</label><label class='leftEditorPrintToggle' title='Show or hide Engraving in the Series Header'><input type='checkbox' class='leftEditorVisCb' data-vis-key='engraving' onchange='onLeftEditorVisibilityChange(this)' /> Print</label></div>
    <textarea id='leftEditorEngraving' oninput='scheduleLeftEditorLivePreview()'></textarea>
</div>
<div class='leftEditorField'>
    <div class='leftEditorFieldHead'><label for='leftEditorPerforation'>Perforation</label><label class='leftEditorPrintToggle' title='Show or hide Perforation in the Series Header and Stamp Heading'><input type='checkbox' class='leftEditorVisCb' data-vis-key='perforation' onchange='onLeftEditorVisibilityChange(this)' /> Print</label></div>
    <textarea id='leftEditorPerforation' oninput='scheduleLeftEditorLivePreview()'></textarea>
</div>
<div class='leftEditorField'>
    <div class='leftEditorFieldHead'><label for='leftEditorContext'>Themes / Context</label><label class='leftEditorPrintToggle' title='Show or hide Themes under this stamp'><input type='checkbox' class='leftEditorVisCb' data-vis-key='colnect.themes' onchange='onLeftEditorVisibilityChange(this)' /> Print</label></div>
    <textarea id='leftEditorContext' oninput='scheduleLeftEditorLivePreview()'></textarea>
</div>";

    let edit_based_page_dimensions = "<div class='leftEditorSectionDimensions'>
    <p class='leftEditorHint' style='margin:0 0 10px 0;'>Stamp dimensions in millimeters (mm) determine the printed mount box size. Use the Print checkboxes below to show or hide Colnect dimension captions beneath this stamp.</p>
    <div class='leftEditorDimsGrid'>
        <div class='leftEditorField'>
            <div class='leftEditorFieldHead'><label for='leftEditorWidth'>Width (mm)</label><span class='leftEditorMetaOnly'>Box size</span></div>
            <input id='leftEditorWidth' type='text' placeholder='e.g. 25' oninput='scheduleLeftEditorLivePreview()' />
        </div>
        <div class='leftEditorField'>
            <div class='leftEditorFieldHead'><label for='leftEditorHeight'>Height (mm)</label><span class='leftEditorMetaOnly'>Box size</span></div>
            <input id='leftEditorHeight' type='text' placeholder='e.g. 30' oninput='scheduleLeftEditorLivePreview()' />
        </div>
        <div class='leftEditorField'>
            <div class='leftEditorFieldHead'><label for='leftEditorColnectWidth'>Colnect Width (mm)</label><label class='leftEditorPrintToggle'><input type='checkbox' class='leftEditorVisCb' data-vis-key='colnect.width' onchange='onLeftEditorVisibilityChange(this)' /> Print</label></div>
            <input id='leftEditorColnectWidth' type='text' placeholder='e.g. 25' oninput='scheduleLeftEditorLivePreview()' />
        </div>
        <div class='leftEditorField'>
            <div class='leftEditorFieldHead'><label for='leftEditorColnectHeight'>Colnect Height (mm)</label><label class='leftEditorPrintToggle'><input type='checkbox' class='leftEditorVisCb' data-vis-key='colnect.height' onchange='onLeftEditorVisibilityChange(this)' /> Print</label></div>
            <input id='leftEditorColnectHeight' type='text' placeholder='e.g. 30' oninput='scheduleLeftEditorLivePreview()' />
        </div>
    </div>
    <div class='leftEditorExtraTogglesBox' style='margin-top:12px;'>
        <div class='leftEditorExtraTogglesTitle'>Combined Size Caption</div>
        <div class='leftEditorExtraTogglesGrid'>
            <label class='leftEditorPrintChip'><input type='checkbox' class='leftEditorVisCb' data-vis-key='colnect.size' onchange='onLeftEditorVisibilityChange(this)' /> Print Combined Size (W &times; H mm)</label>
        </div>
    </div>
</div>";
    let compare_script_html = format!(
        "{}\n{}\n{}\n{}\n{}\n{}\n{}\n{}\n{}\n{}\n{}\n{}\ninitCompareScreen();\n{{footer_year_update_js}}",
        include_str!("review_common.js"),
        include_str!("country_url.js"),
        include_str!("pdf_filters.js"),
        include_str!("stampworld_start_error.js"),
        include_str!("text_blocks_modal.js"),
        include_str!("compare.js"),
        include_str!("compare_stampworld.js"),
        include_str!("compare_left_editor.js"),
        include_str!("compare_convert.js"),
        include_str!("compare_colnect_import.js"),
        include_str!("compare_stamp_style.js"),
        include_str!("compare_db_admin.js"),
    )
    .replace("{json}", &json)
    .replace(
        "{backend_not_responding_message}",
        BACKEND_NOT_RESPONDING_MESSAGE,
    )
    .replace("{footer_year_update_js}", FOOTER_YEAR_UPDATE_JS);
    include_str!("compare.html")
        .replace("{country_url_controls}", include_str!("country_url.html"))
        .replace("{{", "{")
        .replace("}}", "}")
        .replace("{compare_css}", &compare_css)
        .replace("{compare_top_html}", &compare_top_html)
        .replace("{compare_script_html}", &compare_script_html)
        .replace("{local_catalog_select_assets}", local_catalog_select_assets)
        .replace("{import_colnect_files}", import_colnect_files)
        .replace(
            "{colnect_destination_dir_path}",
            colnect_destination_dir_path,
        )
        .replace("{colnect_import_status}", colnect_import_status)
        .replace("{stampworld_pull_year_setup}", stampworld_pull_year_setup)
        .replace(
            "{stampworld_pull_command_preset}",
            stampworld_pull_command_preset,
        )
        .replace(
            "{stampworld_pull_command_info}",
            stampworld_pull_command_info,
        )
        .replace(
            "{stampworld_pull_review_status}",
            stampworld_pull_review_status,
        )
        .replace(
            "{stampworld_generate_pdf_button}",
            stampworld_generate_pdf_button,
        )
        .replace(
            "{stampworld_sort_order_selector}",
            stampworld_sort_order_selector,
        )
        .replace("{stampworld_start_end_year}", stampworld_start_end_year)
        .replace("{stampworld_pdf_filters}", stampworld_pdf_filters)
        .replace("{stampworld_pdf_status}", stampworld_pdf_status)
        .replace(
            "{runtime_log_compare_panel_html}",
            &runtime_log_compare_panel_html,
        )
        .replace("{compare_filters_html}", &compare_filters_html)
        .replace("{compare_action_rows_html}", &compare_action_rows_html)
        .replace("{compare_panels_html}", &compare_panels_html)
        .replace("{compare_add_modal_html}", &compare_add_modal_html)
        .replace("{compare_op_busy_modal_html}", &compare_op_busy_modal_html)
        .replace("{compare_convert_modal_html}", &compare_convert_modal_html)
        .replace(
            "{compare_export_txt_modal_html}",
            &compare_export_txt_modal_html,
        )
        .replace(
            "{compare_stamp_style_modal_html}",
            &compare_stamp_style_modal_html,
        )
        .replace(
            "{compare_text_blocks_modal_html}",
            compare_text_blocks_modal_html,
        )
        .replace(
            "{compare_db_upgrade_dialog_html}",
            &compare_db_upgrade_dialog_html,
        )
        .replace(
            "{compare_db_backup_restore_modal_html}",
            &compare_db_backup_restore_modal_html,
        )
        // .replace("{left_edit_base_stamp_page}", &left_edit_base_stamp_page)
        .replace("{edit_based_page_fields}", edit_based_page_fields)
        .replace("{edit_based_page_dimensions}", edit_based_page_dimensions)
        .replace("{footer_html}", &render_app_footer_html())
        .replace("{footer_year_script}", &render_footer_year_script())
        .replace("{config_editor_assets}", &render_config_editor_assets())
        .replace("{update_dialog_html}", render_update_dialog_html())
        .replace("{update_client_js}", UPDATE_CLIENT_JS)
        .replace(
            "{config_staleness_dialog_html}",
            render_config_staleness_dialog_html(),
        )
        .replace("{config_staleness_client_js}", CONFIG_STALENESS_CLIENT_JS)
}
