pub(super) fn render_compare_top_html(reconnect_banner_compare_html: &str) -> String {
    format!(
        r#"<body>
<div class='wrap'>
    {reconnect_banner_compare_html}
    <div class='top'>
        <button class='btn-refresh' onclick='returnToStartReviewPage()'>Back To Country Selection</button>
        <span class='badge'>Switch country without closing Review UI</span>
        <span id='status' class='badge statusPillTop' role='status' aria-live='polite'>Ready</span>
        <div class='topActionsRight'>
            <a href='/help-manual.pdf' target='_blank' rel='noopener noreferrer' id='btnHelpManualTop' class='btn-help' title='Open Help Manual (PDF)'>❓ Help Manual</a>
            <button id='btnConfigStaleBadge' class='btn-config-stale' style='display:none;' onclick='openConfigStalenessDialog()'>⚙️ New Settings Available</button>
            <button id='btnUpdateBadge' class='btn-update' style='display:none;' onclick='openUpdateDialog()'>✨ Update Available</button>
            <button class='danger' onclick='closeReviewUi()' title='Close Review UI and exit the program'>Close Review UI</button>
        </div>
    </div>
    <div id='startGuide' class='startGuide'>
        <h2>Start Country Review Session</h2>
        <h2><strong>Current country:</strong> <span class='currentReviewCountry' style='color:#b45309;'>Unknown</span></h2>
        <p>Use the grouped controls to navigate candidates, assign matches, and apply updates safely without losing CLI/config capabilities.</p>
        <div class='guideStats'>
            <span id='statLeftCount' class='badge'>Main Collection: 0</span>
            <span id='statRightCount' class='badge'>Potential Candidates: 0</span>
            <span id='statAssignedCount' class='badge'>Assigned: 0</span>
        </div>
        <div class='guideActions'>
            <button class='primary guideStartReviewButton' onclick='dismissStartGuide()'>Start Reviewing</button>
            <button class='btn-info guideFieldOptionsButton' onclick='scrollToFilters()'>Review Field Options</button>
            <button class='btn-info guideComparePanelsButton' onclick='scrollToPanels()'>Jump To Compare Panels</button>
            <button class='btn-create-theme guideOpenCountryFolderButton' onclick='openCountryFolder()'>Open Country Folder</button>
            <a href='/help-manual.pdf' target='_blank' rel='noopener noreferrer' id='btnHelpManualGuide' class='btn-help guideHelpManualButton' title='Open Help Manual (PDF)'>❓ Help Manual</a>
            <button class='danger reviewNavigationExitButton' onclick='closeReviewUi()'>Close Review UI and exit the program</button>
        </div>
        <div style='margin-top:14px;padding-top:10px;border-top:1px solid #e2e8f0;display:flex;align-items:center;gap:8px;'>
            <img src='/app-icon.ico' alt='SAG2' style='width:24px;height:24px;vertical-align:middle;object-fit:contain;' />
            <span style='font-size:12px;color:#64748b;font-weight:600;'>Stamp Album Generator 2</span>
        </div>
    </div>"#,
        reconnect_banner_compare_html = reconnect_banner_compare_html,
    )
}

pub(super) fn render_compare_filters_html() -> String {
    r#"        <div id='filtersCard' class='filtersCard collapsibleSection is-collapsed' data-collapse-key='reviewui.section.reviewOptions' data-default-open='0'>
            <div class='collapsibleBar'>
                <button type='button' class='collapsibleHeaderBtn' aria-expanded='false' aria-controls='filtersCardBody' onclick='toggleCollapsibleSection("filtersCard")'>
                    <span class='collapsibleChevron' aria-hidden='true'>&#9656;</span>
                    <span class='collapsibleTitle'>Current Review Session for <span id='currentReviewSessionCountry'>Unknown</span> Options</span>
                    <span class='collapsibleHint'>Field toggles, filters &amp; stamp order</span>
                </button>
            </div>
            <div id='filtersCardBody' class='collapsibleBody'>
                <div class='filtersGrid'>
                    <label><input type='checkbox' id='f_series'/> series</label>
                    <label><input type='checkbox' id='f_description' checked/> description</label>
                    <label><input type='checkbox' id='f_watermark'/> watermark</label>
                    <label><input type='checkbox' id='f_design'/> design</label>
                    <label><input type='checkbox' id='f_engraving'/> engraving</label>
                    <label><input type='checkbox' id='f_perforation'/> perforation</label>
                    <label><input type='checkbox' id='f_context'/> context</label>
                    <label><input type='checkbox' id='f_links' checked/> colnect links</label>
                    <label><input type='checkbox' id='f_image_url' checked/> colnect image url</label>
                    <label><input type='checkbox' id='f_colnect_meta' checked/> colnect metadata fields</label>
                    <label><input type='checkbox' id='f_replace_sg'/> replace catalog number</label>
                    <label><input type='checkbox' id='f_right_unmatched_only' onchange='render()'/> right unmatched only</label>
                    <label><input type='checkbox' id='f_show_imageless_left' checked onchange='toggleImagelessLeftRows()'/> show left rows without images</label>
                    <div class='orderSelectGroup'>
                        <label for='sortMode' class='orderSelectLabel'>Order</label>
                        <select id='sortMode' onchange='changeSortMode()'>
                            <option value='year_series_date_catalog'>Year then issue date in series then catalog number (default)</option>
                            <option value='catalog'>Catalog number</option>
                            <option value='year_catalog'>Year then catalog number</option>
                            <option value='series_catalog'>Series then catalog number</option>
                            <option value='series_date_catalog'>Series then issue date then catalog number</option>
                            <option value='rowid'>DB row id</option>
                            <option value='colnect_id'>Colnect ID</option>
                        </select>
                        <button id='sortModeMakeDefaultBtn' class='btn-config' type='button' onclick='makeSortModeDefault()' style='display:none;'>Make default?</button>
                        <button id='sortModeResetDefaultBtn' class='warn' type='button' onclick='resetSortModeDefault()' style='display:none;'>Reset default</button>
                    </div>
                </div>
            </div>
        </div>"#.to_string()
}

pub(super) fn render_compare_action_rows_html() -> String {
    r#"    <div class='actionRows compareToolbarTop'>
        <div class='compareActionGrid'>
            <div class='actionBar candidate'>
                <span class='actionBarTitle'>Candidate Management</span>
                <button class='btn-create-theme candidateManagementAddButton' onclick='openAddDialog()'>Add Colnect As Stamp</button>
                <button class='danger candidateManagementRemoveButton' onclick='deleteCurrentCandidate()'>Delete Candidate</button>
                <button class='btn-config candidateManagementUndoButton' onclick='undoLastDelete()'>Undo Delete</button>
            </div>
            <div class='actionBar match'>
                <span class='actionBarTitle'>Match Actions</span>
                <button class='success matchActionsAssignCanditateButton' onclick='assignCurrent()'>Assign Candidate</button>
                <button class='warn matchActionsClearAssignmentButton' onclick='clearAssignment()'>Clear Assignment</button>
                <button class='primary matchActionsApplyMatchToDB' onclick='applyMatches()'>Apply Matches To DB</button>
            </div>
        </div>
        <div class='compareStatusAndScrollRow'>
            <div id='matchActionStatus' class='actionMessage'>Ready</div>
            <div class='compareScrollControls'>
                <label class='scrollSyncLabel' title='When checked, scrolling Left or Right keeps both comparison panels at the same vertical position. When unchecked, each side scrolls independently and remembers its position when changing stamps.'>
                    <input type='checkbox' id='syncCompareScroll' onchange='toggleCompareScrollSync()' />
                    Sync Scroll
                </label>
                <button type='button' class='btn-subtle compareScrollTopBtn' onclick='scrollComparePanelsToTop()' title='Scroll both Left and Right comparison panels back to the top'>Scroll Top</button>
            </div>
        </div>
    </div>"#
        .to_string()
}

pub(super) fn render_compare_panels_html() -> String {
    r#"  <div id='comparePanels' class='row compareSyncGrid'>
    <div class='titleRow compareCellLeftTitle'>
        <h3>Left: StampWorld Base for <span class='currentReviewCountry' style='color:#b45309;'>Unknown</span></h3>
        <span id='leftPos' class='badge'></span>
    </div>
    <div class='titleRow compareCellRightTitle'>
        <h3>Right: Colnect Candidate for <span class='currentReviewCountry' style='color:#b45309;'>Unknown</span></h3>
        <span id='rightPos' class='badge'></span>
    </div>
    <div id='leftActionBanner' class='leftActionBanner compareCellLeftBanner'></div>
    <div id='rightActionBanner' class='rightActionBanner compareCellRightBanner'></div>
    <div id='leftPanel' class='compareCellLeftPanel'></div>
    <div id='rightPanel' class='compareCellRightPanel'></div>
  </div>"#.to_string()
}

pub(super) fn render_add_modal_html() -> String {
    r#"<div id='addModalBackdrop' class='modal-backdrop'>
    <div class='modal'>
        <h4>Add Colnect Candidate To stamps</h4>
        <div class='rowx'>
            <label><span id='addCatalogLabel'>Catalog</span> <input id='addSg' type='text' /></label>
            <label>Year <input id='addYear' type='number' /></label>
            <label>Series <input id='addSeries' type='text' /></label>
        </div>
        <div class='rowx'>
            <label><input id='addAssociateImage' type='checkbox' checked onchange='toggleAddImageOptions()'/> Associate image</label>
        </div>
        <div id='addImageOptions'>
            <div class='rowx'>
                <label><input type='radio' name='addImageMode' value='current_left' checked onchange='toggleAddImageOptions()'/> Use current left image</label>
                <label><input type='radio' name='addImageMode' value='upload' onchange='toggleAddImageOptions()'/> Upload image file</label>
                <label><input type='radio' name='addImageMode' value='none' onchange='toggleAddImageOptions()'/> No image</label>
            </div>
            <div class='rowx' id='uploadRow' style='display:none;'>
                <label>Upload <input id='addUploadFile' type='file' accept='image/png,image/jpeg,image/webp'/></label>
            </div>
        </div>
        <div class='rowx' style='justify-content:flex-end; margin-top: 12px;'>
            <button class='btn-subtle' onclick='closeAddDialog()'>Cancel</button>
            <button class='primary' onclick='addCurrentColnectAsStamp()'>Add</button>
        </div>
    </div>
</div>"#.to_string()
}

pub(super) fn render_op_busy_modal_html() -> String {
    r#"<div id='opBusyBackdrop' class='opBusyBackdrop'>
    <div class='opBusyCard'>
        <div class='opBusyRow'>
            <span class='opBusySpinner'></span>
            <div class='opBusyText'>
                <strong id='opBusyTitle'>Working<span id='opBusyDots' class='opBusyDots'></span></strong><br/>
                <span id='opBusyText'>Please wait...</span>
            </div>
        </div>
    </div>
</div>"#.to_string()
}

pub(super) fn render_convert_stampalbum_modal_html() -> String {
    r#"<div id='convertStampalbumModalBackdrop' class='modal-backdrop' onclick='if (event.target === this) closeConvertStampalbumModal()'>
    <div id='convertStampalbumModal' class='modal convertModal' role='dialog' aria-modal='true' aria-labelledby='convertModalTitle'>
        <div class='convertModalHeader'>
            <div class='convertModalTitleWrap'>
                <h3 id='convertModalTitle' class='convertModalTitle'>Convert to .stampalbum — Summary</h3>
                <span id='convertModalStatusBadge' class='convertStatusPill'>Ready</span>
            </div>
            <button type='button' class='btn-subtle convertModalCloseBtn' onclick='closeConvertStampalbumModal()' aria-label='Close'>&times;</button>
        </div>
        <div id='convertModalSummaryMsg' class='convertModalSummaryMsg'></div>
        <div id='convertModalFiles' class='convertModalFiles'></div>
        <div id='convertModalStats' class='convertModalStats'></div>
        <div class='convertModalSection'>
            <div class='convertModalSectionHead'>
                <h4>Validation &amp; Suggestions</h4>
                <span id='convertModalIssuesCount' class='convertSectionCount'>0</span>
            </div>
            <div id='convertModalIssues' class='convertModalList'></div>
        </div>
        <div class='convertModalSection'>
            <div class='convertModalSectionHead'>
                <h4>Changes Made</h4>
                <span id='convertModalChangesCount' class='convertSectionCount'>0</span>
            </div>
            <div id='convertModalChanges' class='convertModalList'></div>
        </div>
        <div class='convertModalFooter'>
            <div class='convertModalFooterLeft'>
                <button type='button' id='convertModalCopyBtn' class='btn-refresh' onclick='copyConvertSummaryReport()'>Copy Report</button>
                <button type='button' class='btn-refresh' onclick='closeConvertStampalbumModal(); togglePdfActionLogPanel(true);'>Show Action Log</button>
            </div>
            <div class='convertModalFooterRight'>
                <button type='button' id='convertModalGeneratePdfBtn' class='btn-pdf' onclick='generatePdfFromConvertModal()'>Generate PDF Now</button>
                <button type='button' class='btn-subtle' onclick='closeConvertStampalbumModal()'>Close</button>
            </div>
        </div>
    </div>
</div>"#.to_string()
}

pub(super) fn compare_head_css() -> String {
    format!(
        "<style>{}{}{}</style>",
        include_str!("compare_assets.css"),
        include_str!("compare.css"),
        include_str!("country_url.css")
    )
}
