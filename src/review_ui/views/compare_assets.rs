pub(super) fn render_compare_top_html(reconnect_banner_compare_html: &str) -> String {
    format!(
        r#"<body>
<div class='wrap'>
    {reconnect_banner_compare_html}
    <div class='top'>
        <button class='btn-refresh' onclick='returnToStartReviewPage()' title='Return to the main screen to select a different country'>Back To Country Selection</button>
        <span class='badge'>Return to main screen to pick another country</span>
        <span id='status' class='badge statusPillTop' role='status' aria-live='polite'>Ready</span>
        <div class='topActionsRight'>
            <a href='/help-manual.pdf' target='_blank' rel='noopener noreferrer' id='btnHelpManualTop' class='btn-help' title='Open the Stamp Album Generator 2 Help Manual (PDF)'>❓ Help Manual</a>
            <button id='btnConfigStaleBadge' class='btn-config-stale' style='display:none;' onclick='openConfigStalenessDialog()'>⚙️ New Settings Available</button>
            <button id='btnDbUpgradeBadge' class='btn-config-stale' style='display:none;' onclick='openDbUpgradeDialog()' title='Optional database update available (includes automatic backup &amp; restore)'>🗄️ Optional DB Update</button>
            <button id='btnUpdateBadge' class='btn-update' style='display:none;' onclick='openUpdateDialog()'>✨ Update Available</button>
            <button class='danger' onclick='closeReviewUi()' title='Close Review UI and exit Stamp Album Generator 2'>Close &amp; Exit</button>
        </div>
    </div>
    <div id='startGuide' class='startGuide'>
        <h2>Country Review Session</h2>
        <h2><strong>Current country:</strong> <span class='currentReviewCountry' style='color:#b45309;'>Unknown</span></h2>
        <p>Review your saved album stamps alongside catalog candidates, link matches safely to your database, and generate ready-to-print Native PDF album pages.</p>
        <div class='guideStats'>
            <span id='statLeftCount' class='badge' title='Number of stamps recorded in this country database and included for PDF album printing'>Album Stamps (for PDF): 0</span>
            <span id='statRightCount' class='badge' title='Number of catalog items not yet in your database that can be matched or imported from this page'>Importable Candidates: 0</span>
            <span id='statAssignedCount' class='badge' title='Matches assigned in this session waiting to be saved with Apply Matches To DB'>Pending Matches: 0</span>
        </div>
        <div class='guideActions'>
            <button class='success guideStartReviewButton' onclick='scrollToComparePanels()' title='Jump directly to the Left / Right stamp comparison panels below'>Start Reviewing</button>
            <button class='btn-config guideFieldOptionsButton' onclick='scrollToFilters()' title='Expand and jump to the display, filter, and sort order options for stamps shown on the left side'>Stamp Display &amp; Filter Options</button>
            <button class='btn-setup guideSessionSetupButton' onclick='scrollToSessionSetup()' title='Expand and jump to Session Setup &amp; Data Sources (Configuration, Colnect Import, and Stamp Page Import)'>Jump To Session Setup</button>
            <button class='btn-folder guideOpenCountryFolderButton' onclick='openCountryFolder()' title='Open this country folder in your computer file explorer (Windows Explorer / Linux File Manager)'>Open Country Folder</button>
            <a href='/help-manual.pdf' target='_blank' rel='noopener noreferrer' id='btnHelpManualGuide' class='btn-help guideHelpManualButton' title='Open the Stamp Album Generator 2 Help Manual (PDF)'>❓ Help Manual</a>
            <button class='danger reviewNavigationExitButton' onclick='closeReviewUi()' title='Close the Review UI and exit the program (opens a confirmation dialog)'>Close &amp; Exit Program</button>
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
                    <label><input type='checkbox' id='f_context'/> themes / context</label>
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
                <label id='addModeCandidateWrap' style='display:none;'><input id='addModeCandidate' type='radio' name='addImageMode' value='candidate_image' onchange='toggleAddImageOptions()'/> Use candidate's image</label>
                <label><input type='radio' name='addImageMode' value='current_left' checked onchange='toggleAddImageOptions()'/> Use current left image</label>
                <label><input type='radio' name='addImageMode' value='upload' onchange='toggleAddImageOptions()'/> Upload image file</label>
                <label><input type='radio' name='addImageMode' value='none' onchange='toggleAddImageOptions()'/> No image</label>
            </div>
            <div class='rowx' id='uploadRow' style='display:none;'>
                <div id='addUploadDropZone' class='modalDropZone'>
                    <label>Upload <input id='addUploadFile' type='file' accept='image/png,image/jpeg,image/webp,image/gif,image/bmp'/></label>
                    <div id='addUploadDropHint' class='modalDropHint'>Drop an image file here, or click Choose File above.</div>
                </div>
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
        <div id='convertSourceEditorWrap' class='convertSourceEditorWrap initiallyHidden'>
            <div class='convertSourceEditorHead'>
                <div>
                    <strong>Edit Source .txt Directly</strong>
                    <span id='convertSourceEditorMeta' class='convertSourceEditorMeta'></span>
                </div>
                <div class='convertSourceEditorActions'>
                    <button type='button' id='convertSourceSaveReconvertBtn' class='btn-create-theme' onclick='saveAndReconvertSourceTxt()'>Save &amp; Re-Convert</button>
                    <button type='button' class='btn-subtle' onclick='closeConvertSourceEditor()'>Close Editor</button>
                </div>
            </div>
            <div class='convertSourceEditorHint'>A timestamped backup of your original <code>.txt</code> is created automatically before saving any edits.</div>
            <div id='convertSourceEditorStatus' class='convertSourceEditorStatus initiallyHidden'></div>
            <div class='convertSourceEditorBody'>
                <pre id='convertSourceLineNumbers' class='convertSourceLineNumbers' aria-hidden='true'>1</pre>
                <textarea id='convertSourceTextarea' class='convertSourceTextarea' spellcheck='false' wrap='off' oninput='syncConvertSourceLineNumbers()' onscroll='syncConvertSourceEditorScroll()'></textarea>
            </div>
        </div>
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
            <div class='convertChangesIntro'>These updates were handled automatically during conversion. Items marked <strong>No Action Needed</strong> are safe format upgrades or old <code>#</code> comments kept for reference — they do not change your printed album pages.</div>
            <div id='convertModalChanges' class='convertModalList'></div>
        </div>
        <div class='convertModalFooter'>
            <div class='convertModalFooterLeft'>
                <button type='button' id='convertModalEditSourceBtn' class='btn-config initiallyHidden' onclick='openConvertSourceEditor(null)'>Edit Source .txt&#8230;</button>
                <button type='button' class='btn-refresh' onclick='openCountryFolderFromModal()'>Open Folder</button>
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

pub(super) fn render_export_txt_modal_html() -> String {
    r#"<div id='exportTxtModalBackdrop' class='modal-backdrop' onclick='if (event.target === this) closeExportTxtModal()'>
    <div id='exportTxtModal' class='modal convertModal' role='dialog' aria-modal='true' aria-labelledby='exportTxtModalTitle'>
        <div class='convertModalHeader'>
            <div class='convertModalTitleWrap'>
                <h3 id='exportTxtModalTitle' class='convertModalTitle'>Export Legacy AlbumEasy .txt</h3>
                <span id='exportTxtStatusBadge' class='convertStatusPill ok'>Stays on .stampalbum</span>
            </div>
            <button type='button' class='btn-subtle convertModalCloseBtn' onclick='closeExportTxtModal()' aria-label='Close'>&times;</button>
        </div>
        <div id='exportTxtFeedbackBanner' class='exportTxtFeedbackBanner initiallyHidden' role='status' aria-live='polite'></div>
        <div id='exportTxtPreExportWrap'>
            <div class='exportTxtWarningBox'>
                <strong>One-way legacy compatibility export:</strong>
                <ul>
                    <li>Exports the <strong>current <code>.stampalbum</code> file</strong> to a legacy AlbumEasy <code>.txt</code> copy.</li>
                    <li><strong>Native <code>.stampalbum</code> values and styling will be omitted</strong> (per-stamp styles, image rotations, native text blocks, custom border styles, hex colors, and in-frame/side labels) — the exported <code>.txt</code> album <strong>will not look the same</strong>.</li>
                    <li><strong>This country will continue using <code>.stampalbum</code> going forward</strong> (it cannot be converted back to legacy <code>.txt</code> mode). Any existing <code>.txt</code> file is backed up automatically before writing.</li>
                </ul>
            </div>
            <label for='exportTxtAckCheckbox' class='exportTxtAckLabel'>
                <input id='exportTxtAckCheckbox' type='checkbox' onchange='onExportTxtAckChange()' />
                <span>I understand that native <code>.stampalbum</code> values will be omitted, the exported <code>.txt</code> will not look the same, and this country will continue using <code>.stampalbum</code>.</span>
            </label>
        </div>
        <div id='exportTxtResultWrap' class='initiallyHidden'>
            <div id='exportTxtSummaryMsg' class='convertModalSummaryMsg'></div>
            <div id='exportTxtFiles' class='convertModalFiles'></div>
            <div id='exportTxtStats' class='convertModalStats'></div>
            <div class='convertModalSection'>
                <div class='convertModalSectionHead'>
                    <h4>Omitted Native Features &amp; Changes</h4>
                    <span id='exportTxtChangesCount' class='convertSectionCount'>0</span>
                </div>
                <div id='exportTxtChanges' class='convertModalList'></div>
            </div>
        </div>
        <div class='convertModalFooter'>
            <div class='convertModalFooterLeft'>
                <button type='button' id='exportTxtOpenFolderBtn' class='btn-refresh initiallyHidden' onclick='openCountryFolderFromModal()'>Open Country Folder</button>
                <button type='button' id='exportTxtCopyBtn' class='btn-refresh initiallyHidden' onclick='copyExportTxtSummaryReport()'>Copy Report</button>
                <button type='button' class='btn-refresh' onclick='closeExportTxtModal(); togglePdfActionLogPanel(true);'>Show Action Log</button>
            </div>
            <div class='convertModalFooterRight'>
                <button type='button' id='exportTxtConfirmBtn' class='btn-create-theme' disabled onclick='runExportStampalbumToTxt()'>Export .txt</button>
                <button type='button' class='btn-subtle' onclick='closeExportTxtModal()'>Close</button>
            </div>
        </div>
    </div>
</div>"#.to_string()
}

pub(super) fn render_stamp_style_modal_html() -> String {
    r#"<div id='stampStyleBackdrop' class='modal-backdrop' onclick='if (event.target === this) closeStampStyleModal()'>
    <div id='stampStyleDialog' class='modal stampStyleDialog' role='dialog' aria-modal='true' aria-labelledby='stampStyleTitle'>
        <div class='stampStyleHeader'>
            <div class='stampStyleTitleWrap'>
                <div class='stampStyleTitleRow'>
                    <h3 id='stampStyleTitle' class='stampStyleTitle'>Stamp Style &#8212; Native PDF</h3>
                    <span id='stampStyleOverrideCountBadge' class='stampStyleCountBadge'>Using Album Defaults</span>
                </div>
                <div id='stampStyleStampInfo' class='stampStyleStampInfo'>Select a stamp to customize</div>
            </div>
            <button type='button' class='btn-subtle stampStyleCloseBtn' onclick='closeStampStyleModal()' aria-label='Close'>&times;</button>
        </div>

        <div id='stampStyleDbUpgradeNotice' style='display:none;margin:10px 18px 0 18px;padding:10px 12px;border-radius:8px;border:1px solid #fcd34d;background:#fffbeb;color:#78350f;font-size:12.5px;align-items:center;justify-content:space-between;gap:10px;flex-wrap:wrap;'>
            <span><strong>Optional Database Update Needed to Save:</strong> You can preview every style here right now. Saving per-stamp styles to your database requires a one-time optional database update (with automatic backup &amp; restore).</span>
            <button type='button' class='btn-config' onclick='openDbUpgradeDialog()'>Back Up &amp; Update Database&#8230;</button>
        </div>

        <div class='stampStyleBody'>
            <div class='stampStylePreviewCol'>
                <div class='stampStylePreviewHead'>
                    <strong>Live Mini-Preview</strong>
                    <span class='stampStylePreviewHint'>Live config.toml heading, full caption &amp; fit check</span>
                </div>
                <div id='stampStylePreviewStage' class='stampStylePreviewStage'>
                    <div id='stampStylePrevHeading' class='stampStylePrevHeading'></div>
                    <div class='stampStylePrevMiddle'>
                        <div id='stampStylePrevLeft' class='stampStylePrevSideLabel stampStylePrevLeft'></div>
                        <div id='stampStylePrevBox' class='stampStylePrevBox'>
                            <svg id='stampStylePrevShapeSvg' class='stampStylePrevShapeSvg' viewBox='0 0 100 100' preserveAspectRatio='none' aria-hidden='true' style='display:none;'></svg>
                            <div id='stampStylePrevInner' class='stampStylePrevInner'>
                                <div id='stampStylePrevAbove' class='stampStylePrevLabel stampStylePrevAbove'></div>
                                <div id='stampStylePrevImgWrap' class='stampStylePrevImgWrap'>
                                    <img id='stampStylePrevImg' class='stampStylePrevImg' alt='Stamp preview' onload='updateStampStylePreview()' />
                                </div>
                                <div id='stampStylePrevNoImg' class='stampStylePrevNoImg'>Blank Mount Box</div>
                                <div id='stampStylePrevBelow' class='stampStylePrevLabel stampStylePrevBelow'></div>
                            </div>
                        </div>
                        <div id='stampStylePrevRight' class='stampStylePrevSideLabel stampStylePrevRight'></div>
                    </div>
                    <div id='stampStylePrevCaption' class='stampStylePrevCaption'></div>
                </div>
                <div class='stampStyleQuickRotateBar' aria-label='Quick image rotation'>
                    <span class='stampStyleQuickRotateLabel'>Rotate:</span>
                    <button type='button' class='btn-subtle ssRotBtn' onclick='rotateStampStyleBy(-90)' title='Rotate image 90 degrees counter-clockwise'>&#8634; 90&deg;</button>
                    <button type='button' class='btn-subtle ssRotBtn' onclick='rotateStampStyleBy(90)' title='Rotate image 90 degrees clockwise'>&#8635; 90&deg;</button>
                    <button type='button' class='btn-subtle ssRotBtn' onclick='setStampStyleRotation(180)' title='Rotate image 180 degrees'>180&deg;</button>
                    <button type='button' class='btn-subtle ssRotBtn' onclick='setStampStyleRotation(45)' title='Rotate image 45 degrees'>45&deg;</button>
                    <button type='button' class='btn-subtle ssRotBtn' onclick='setStampStyleRotation(0)' title='Reset image rotation to 0 degrees'>0&deg;</button>
                    <span id='ssQuickRotateReadout' class='stampStyleQuickRotateBadge'>0&deg;</span>
                </div>
                <div id='stampStyleDimsBar' class='stampStyleDimsBar' aria-live='polite'></div>
                <div id='stampStyleFitStatus' class='stampStyleFitStatus' role='status'></div>
                <div id='stampStyleModalSummaryPills' class='stampStyleModalSummaryPills'></div>
                <div class='stampStyleQuickActions'>
                    <button type='button' class='btn-refresh' onclick='copyStampStyle()' title='Copy this stamp&apos;s style settings so you can paste onto another stamp'>Copy Style</button>
                    <button type='button' id='stampStylePasteBtn' class='btn-refresh' onclick='pasteStampStyle()' disabled title='Paste the previously copied stamp style'>Paste Style</button>
                    <button type='button' class='warn' onclick='resetStampStyleForm()' title='Clear all per-stamp overrides so this stamp inherits your album defaults'>Reset to Defaults</button>
                </div>
                <p class='stampStyleStorageNote'>
                    <strong>Native PDF feature only:</strong> Saved to this country&apos;s SQLite database (<code>stamps.native_style_json</code>) and applied automatically when generating <code>.stampalbum</code> / <strong>Native PDF</strong> albums. Classic AlbumEasy does not support these per-stamp styling options &mdash; in <code>.txt</code> exports they are written only as comments that AlbumEasy safely ignores (so <code>.txt</code> files still open without errors, but custom per-stamp styles only render in <strong>Native PDF</strong>).
                </p>
            </div>

            <div class='stampStyleControlsCol'>
                <div class='stampStyleTabs' role='tablist'>
                    <button type='button' id='ssTabBtn_frame' class='stampStyleTabBtn is-active' role='tab' aria-selected='true' onclick='switchStampStyleTab("frame")'>1. Frame &amp; Background</button>
                    <button type='button' id='ssTabBtn_labels' class='stampStyleTabBtn' role='tab' aria-selected='false' onclick='switchStampStyleTab("labels")'>2. Side &amp; Image Labels</button>
                    <button type='button' id='ssTabBtn_image' class='stampStyleTabBtn' role='tab' aria-selected='false' onclick='switchStampStyleTab("image")'>3. Image &amp; Text</button>
                </div>

                <div id='stampStyleTab_frame' class='stampStyleTabPane is-active'>
                    <div class='ssFieldGroup'>
                        <div class='ssGroupTitle'>Stamp Mount Shape (Unusual Shapes)</div>
                        <label class='ssField'>
                            <span>Mount Frame Shape</span>
                            <select id='ssStampShape' onchange='onStampStyleFieldInput()'>
                                <option value=''>Rectangle (Default)</option>
                                <optgroup label='Classic &amp; Rounded'>
                                    <option value='ROUNDED_RECT'>Rounded Rectangle</option>
                                    <option value='OVAL'>Oval / Circle</option>
                                    <option value='DIAMOND'>Diamond (Rhombus)</option>
                                </optgroup>
                                <optgroup label='Polygons'>
                                    <option value='HEXAGON'>Hexagon &#8212; Flat Top (Side Up)</option>
                                    <option value='HEXAGON_POINTY'>Hexagon &#8212; Pointed Top (Corner Up)</option>
                                    <option value='PENTAGON'>Pentagon &#8212; Pointed Top</option>
                                    <option value='PENTAGON_FLAT'>Pentagon &#8212; Flat Top</option>
                                    <option value='OCTAGON'>Octagon &#8212; Flat Top</option>
                                    <option value='OCTAGON_POINTY'>Octagon &#8212; Pointed Top</option>
                                </optgroup>
                                <optgroup label='Triangles'>
                                    <option value='TRIANGLE'>Triangle &#8212; Upright (Point Up)</option>
                                    <option value='TRIANGLE_INV'>Triangle &#8212; Inverted (Point Down)</option>
                                    <option value='RT_TRIANGLE_CU_L'>Right Triangle &#8212; Corner Up, Left</option>
                                    <option value='RT_TRIANGLE_CU_R'>Right Triangle &#8212; Corner Up, Right</option>
                                    <option value='RT_TRIANGLE_CD_L'>Right Triangle &#8212; Corner Down, Left</option>
                                    <option value='RT_TRIANGLE_CD_R'>Right Triangle &#8212; Corner Down, Right</option>
                                </optgroup>
                                <optgroup label='Trapezoids &amp; Parallelograms'>
                                    <option value='TRAPEZOID'>Trapezoid &#8212; Narrow Top</option>
                                    <option value='TRAPEZOID_INV'>Trapezoid &#8212; Narrow Bottom</option>
                                    <option value='PARALLELOGRAM_R'>Parallelogram &#8212; Lean Right</option>
                                    <option value='PARALLELOGRAM_L'>Parallelogram &#8212; Lean Left</option>
                                </optgroup>
                                <optgroup label='Novelty &amp; Heraldic'>
                                    <option value='ARCH'>Arch / Dome Top</option>
                                    <option value='SHIELD'>Shield / Crest</option>
                                    <option value='HEART'>Heart</option>
                                </optgroup>
                            </select>
                        </label>
                        <div class='stampStyleSwatches' aria-label='Quick stamp shape presets'>
                            <button type='button' class='ssSwatch' onclick='setStampStyleShape("")'>Rect</button>
                            <button type='button' class='ssSwatch' onclick='setStampStyleShape("HEXAGON")'>Hex Flat</button>
                            <button type='button' class='ssSwatch' onclick='setStampStyleShape("HEXAGON_POINTY")'>Hex Pointy</button>
                            <button type='button' class='ssSwatch' onclick='setStampStyleShape("TRIANGLE")'>Triangle</button>
                            <button type='button' class='ssSwatch' onclick='setStampStyleShape("DIAMOND")'>Diamond</button>
                            <button type='button' class='ssSwatch' onclick='setStampStyleShape("TRAPEZOID")'>Trapezoid</button>
                            <button type='button' class='ssSwatch' onclick='setStampStyleShape("OVAL")'>Oval/Circle</button>
                            <button type='button' class='ssSwatch' onclick='setStampStyleShape("OCTAGON")'>Octagon</button>
                            <button type='button' class='ssSwatch' onclick='setStampStyleShape("ARCH")'>Arch</button>
                            <button type='button' class='ssSwatch' onclick='setStampStyleShape("HEART")'>Heart</button>
                        </div>
                        <div class='ssInlineHelp' style='margin-top:5px;'>Clips the stamp image and draws vector outer &amp; inner borders in the selected shape (great for hexagonal, triangular, diamond, oval, and octagonal issues).</div>
                    </div>

                    <div class='ssFieldGroup'>
                        <div class='ssGroupTitle'>Stamp Box Background</div>
                        <div class='ssColorControlRow'>
                            <input id='ssBackgroundColor' type='text' placeholder='Inherit album default (e.g. ivory, white, #FAF6EA)' oninput='onStampStyleFieldInput()' />
                            <input id='ssBackgroundColorPicker' type='color' value='#fffff0' title='Pick a custom background color' oninput='applyStampStyleColorPicker("ssBackgroundColor", this.value)' />
                            <button type='button' class='btn-subtle ssClearBtn' onclick='setStampStyleColor("ssBackgroundColor", "")'>Inherit</button>
                        </div>
                        <div class='stampStyleSwatches' aria-label='Background color presets'>
                            <button type='button' class='ssSwatch' style='background:#ffffff;' title='white' onclick='setStampStyleColor("ssBackgroundColor", "white")'>white</button>
                            <button type='button' class='ssSwatch' style='background:#fffff0;' title='ivory' onclick='setStampStyleColor("ssBackgroundColor", "ivory")'>ivory</button>
                            <button type='button' class='ssSwatch' style='background:#faf0e6;' title='linen' onclick='setStampStyleColor("ssBackgroundColor", "linen")'>linen</button>
                            <button type='button' class='ssSwatch' style='background:#f5f5dc;' title='beige' onclick='setStampStyleColor("ssBackgroundColor", "beige")'>beige</button>
                            <button type='button' class='ssSwatch' style='background:#f0f8ff;' title='aliceblue' onclick='setStampStyleColor("ssBackgroundColor", "aliceblue")'>aliceblue</button>
                            <button type='button' class='ssSwatch' style='background:#fff8dc;' title='cornsilk' onclick='setStampStyleColor("ssBackgroundColor", "cornsilk")'>cornsilk</button>
                            <button type='button' class='ssSwatch' style='background:#ffe4e1;' title='mistyrose' onclick='setStampStyleColor("ssBackgroundColor", "mistyrose")'>mistyrose</button>
                        </div>
                    </div>

                    <div class='ssFieldGroup'>
                        <div class='ssGroupTitle'>Outer Frame Border</div>
                        <label class='ssCheckRow'>
                            <input id='ssNoFrame' type='checkbox' onchange='onStampStyleFieldInput()' />
                            <span><strong>No Frame (<code>NO_FRAME</code>)</strong> &#8212; hide outer frame around this stamp</span>
                        </label>
                        <div class='ssGrid2'>
                            <label class='ssField'>
                                <span>Border Style</span>
                                <select id='ssBorderStyle' onchange='onStampStyleFieldInput()'>
                                    <option value=''>Inherit album default</option>
                                    <option value='SOLID'>SOLID (Continuous line)</option>
                                    <option value='DASHED'>DASHED (Dashed line)</option>
                                    <option value='DOTTED'>DOTTED (Dotted line)</option>
                                    <option value='DOT_DASH'>DOT_DASH (Dash-dot pattern)</option>
                                    <option value='CORNER'>CORNER (Corner marks only)</option>
                                    <option value='BLANK'>BLANK (Hidden)</option>
                                </select>
                            </label>
                            <label class='ssField'>
                                <span>Border Color</span>
                                <div class='ssColorControlRow'>
                                    <input id='ssBorderColor' type='text' placeholder='Inherit (e.g. black, navy, #1E4A7A)' oninput='onStampStyleFieldInput()' />
                                    <input id='ssBorderColorPicker' type='color' value='#000000' title='Pick outer border color' oninput='applyStampStyleColorPicker("ssBorderColor", this.value)' />
                                </div>
                            </label>
                        </div>
                        <div class='stampStyleSwatches' aria-label='Border color presets'>
                            <button type='button' class='ssSwatch ssSwatchDark' style='background:#000000;' onclick='setStampStyleColor("ssBorderColor", "black")'>black</button>
                            <button type='button' class='ssSwatch ssSwatchDark' style='background:#000080;' onclick='setStampStyleColor("ssBorderColor", "navy")'>navy</button>
                            <button type='button' class='ssSwatch ssSwatchDark' style='background:#8b0000;' onclick='setStampStyleColor("ssBorderColor", "darkred")'>darkred</button>
                            <button type='button' class='ssSwatch ssSwatchDark' style='background:#006400;' onclick='setStampStyleColor("ssBorderColor", "darkgreen")'>darkgreen</button>
                            <button type='button' class='ssSwatch ssSwatchDark' style='background:#696969;' onclick='setStampStyleColor("ssBorderColor", "dimgray")'>dimgray</button>
                            <button type='button' class='ssSwatch ssSwatchDark' style='background:#b8860b;' onclick='setStampStyleColor("ssBorderColor", "darkgoldenrod")'>gold</button>
                        </div>
                    </div>

                    <div class='ssFieldGroup'>
                        <div class='ssGroupTitle'>Inner Decorative Border &amp; Box Sizing</div>
                        <label class='ssCheckRow'>
                            <input id='ssInnerBorderEnabled' type='checkbox' onchange='onStampStyleFieldInput()' />
                            <span>Enable custom inner border (<code>STAMP_INNER_BORDER</code>)</span>
                        </label>
                        <div id='ssInnerBorderFields' class='ssGrid2 ssSubFields'>
                            <label class='ssField'>
                                <span>Inner Offset (mm)</span>
                                <input id='ssInnerBorderOffset' type='number' step='0.1' min='0' placeholder='1.0' oninput='onStampStyleFieldInput()' />
                            </label>
                            <label class='ssField'>
                                <span>Inner Line Width (mm)</span>
                                <input id='ssInnerBorderWidth' type='number' step='0.05' min='0.05' placeholder='0.20' oninput='onStampStyleFieldInput()' />
                            </label>
                            <label class='ssField'>
                                <span>Inner Border Style</span>
                                <select id='ssInnerBorderStyle' onchange='onStampStyleFieldInput()'>
                                    <option value=''>Inherit</option>
                                    <option value='SOLID'>SOLID (Continuous line)</option>
                                    <option value='DASHED'>DASHED (Dashed line)</option>
                                    <option value='DOTTED'>DOTTED (Dotted line)</option>
                                    <option value='DOT_DASH'>DOT_DASH (Dash-dot pattern)</option>
                                    <option value='CORNER'>CORNER (Corner marks only)</option>
                                    <option value='BLANK'>BLANK (Hidden)</option>
                                </select>
                            </label>
                            <label class='ssField'>
                                <span>Inner Border Color</span>
                                <div class='ssColorControlRow'>
                                    <input id='ssInnerBorderColor' type='text' placeholder='e.g. navy, gray' oninput='onStampStyleFieldInput()' />
                                    <input id='ssInnerBorderColorPicker' type='color' value='#334155' title='Pick inner border color' oninput='applyStampStyleColorPicker("ssInnerBorderColor", this.value)' />
                                </div>
                            </label>
                        </div>
                        <div class='ssGrid2' style='margin-top:8px;'>
                            <label class='ssField'>
                                <span>Box Size Adjust (mm)</span>
                                <input id='ssBoxSizeAdjust' type='number' step='0.5' placeholder='Inherit (e.g. -2.0 or 2.0)' oninput='onStampStyleFieldInput()' />
                            </label>
                            <div class='ssInlineHelp'>Adds or subtracts mm relative to your album&apos;s default stamp box size (positive enlarges; negative tightens).</div>
                        </div>
                        <div id='ssBoxSizingDimsReadout' class='ssBoxSizingDimsReadout' aria-live='polite'></div>
                        <label class='ssCheckRow ssFeatureExpandRow' style='margin-top:10px;'>
                            <input id='ssFeatureBoxAutoExpand' type='checkbox' onchange='onStampStyleFieldInput()' />
                            <span><strong>Dedicated Showcase Row (always center on its own row)</strong> &#8212; long Above/Below labels automatically expand this stamp as a single self-contained unit up to page margins on PDF generation (keeping the stamp photo at its true physical size). Check this box to always give this stamp its own dedicated centered showcase row even with short notes.</span>
                        </label>
                    </div>
                </div>

                <div id='stampStyleTab_labels' class='stampStyleTabPane'>
                    <div class='ssFieldGroup'>
                        <div class='ssGroupTitle'>Visual Label Positions Around This Stamp</div>
                        <p class='ssInlineHelp' style='margin:0 0 8px 0;'>Add collector notes or longer feature text (die/plate varieties, watermarks, perforations, or history). If Above/Below or Left/Right notes need more room than a normal stamp box, Native PDF automatically treats this stamp as a single self-contained unit — expanding up to page margins on its own row while keeping the stamp photo at its true physical size and never overflowing the page border.</p>
                        <div class='ssCrossLayout'>
                            <div class='ssCrossTop'>
                                <label class='ssField'>
                                    <span>Above Stamp (inside/top)</span>
                                    <input id='ssLabelAboveText' type='text' placeholder='e.g. Die I - Plate 4' oninput='onStampStyleFieldInput()' />
                                </label>
                            </div>
                            <div class='ssCrossMiddle'>
                                <label class='ssField'>
                                    <span>Left Side Label</span>
                                    <input id='ssLabelLeftText' type='text' placeholder='e.g. Perf 14' oninput='onStampStyleFieldInput()' />
                                </label>
                                <div class='ssCrossCenterStamp'>STAMP</div>
                                <label class='ssField'>
                                    <span>Right Side Label</span>
                                    <input id='ssLabelRightText' type='text' placeholder='e.g. Wmk Crown' oninput='onStampStyleFieldInput()' />
                                </label>
                            </div>
                            <div class='ssCrossBottom'>
                                <label class='ssField'>
                                    <span>Below Stamp (inside/bottom)</span>
                                    <input id='ssLabelBelowText' type='text' placeholder='e.g. Issued 1856' oninput='onStampStyleFieldInput()' />
                                </label>
                            </div>
                        </div>
                    </div>

                    <div class='ssFieldGroup'>
                        <div class='ssGroupTitle'>Above / Below Label Typography</div>
                        <div class='ssGrid3'>
                            <label class='ssField'>
                                <span>Font</span>
                                <select id='ssLabelTBFont' onchange='onStampStyleFieldInput()'>
                                    <option value=''>HN (Helvetica Regular)</option>
                                    <option value='HB'>HB (Helvetica Bold)</option>
                                    <option value='HI'>HI (Helvetica Italic)</option>
                                    <option value='HS'>HS (Helvetica Bold Italic)</option>
                                    <option value='TN'>TN (Times Regular)</option>
                                    <option value='TB'>TB (Times Bold)</option>
                                    <option value='TI'>TI (Times Italic)</option>
                                    <option value='TS'>TS (Times Bold Italic)</option>
                                    <option value='CN'>CN (Courier Regular)</option>
                                    <option value='CB'>CB (Courier Bold)</option>
                                    <option value='CI'>CI (Courier Italic)</option>
                                    <option value='CS'>CS (Courier Bold Italic)</option>
                                </select>
                            </label>
                            <label class='ssField'>
                                <span>Size (pt)</span>
                                <input id='ssLabelTBSize' type='number' step='0.5' min='3' max='24' placeholder='6.0' oninput='onStampStyleFieldInput()' />
                            </label>
                            <label class='ssField'>
                                <span>Color</span>
                                <div class='ssColorControlRow'>
                                    <input id='ssLabelTBColor' type='text' placeholder='black' oninput='onStampStyleFieldInput()' />
                                    <input id='ssLabelTBColorPicker' type='color' value='#000000' title='Pick Above/Below label color' oninput='applyStampStyleColorPicker("ssLabelTBColor", this.value)' />
                                </div>
                            </label>
                        </div>
                    </div>

                    <div class='ssFieldGroup'>
                        <div class='ssGroupTitle'>Left / Right Side Label Typography &amp; Wrapping</div>
                        <div class='ssGrid3'>
                            <label class='ssField'>
                                <span>Font</span>
                                <select id='ssLabelLRFont' onchange='onStampStyleFieldInput()'>
                                    <option value=''>HN (Helvetica Regular)</option>
                                    <option value='HB'>HB (Helvetica Bold)</option>
                                    <option value='HI'>HI (Helvetica Italic)</option>
                                    <option value='HS'>HS (Helvetica Bold Italic)</option>
                                    <option value='TN'>TN (Times Regular)</option>
                                    <option value='TB'>TB (Times Bold)</option>
                                    <option value='TI'>TI (Times Italic)</option>
                                    <option value='TS'>TS (Times Bold Italic)</option>
                                    <option value='CN'>CN (Courier Regular)</option>
                                    <option value='CB'>CB (Courier Bold)</option>
                                    <option value='CI'>CI (Courier Italic)</option>
                                    <option value='CS'>CS (Courier Bold Italic)</option>
                                </select>
                            </label>
                            <label class='ssField'>
                                <span>Size (pt)</span>
                                <input id='ssLabelLRSize' type='number' step='0.5' min='3' max='24' placeholder='3.5' oninput='onStampStyleFieldInput()' />
                            </label>
                            <label class='ssField'>
                                <span>Color</span>
                                <div class='ssColorControlRow'>
                                    <input id='ssLabelLRColor' type='text' placeholder='black' oninput='onStampStyleFieldInput()' />
                                    <input id='ssLabelLRColorPicker' type='color' value='#000000' title='Pick Left/Right label color' oninput='applyStampStyleColorPicker("ssLabelLRColor", this.value)' />
                                </div>
                            </label>
                        </div>
                        <div class='ssGrid2' style='margin-top:8px;'>
                            <label class='ssField'>
                                <span>Side Label Wrap Width (mm)</span>
                                <input id='ssSideLabelWrapWidth' type='number' step='0.5' min='2' placeholder='Auto (e.g. 14.0)' oninput='onStampStyleFieldInput()' />
                            </label>
                            <label class='ssField'>
                                <span>Side Label Max Lines</span>
                                <input id='ssSideLabelMaxLines' type='number' step='1' min='1' max='12' placeholder='Auto (e.g. 3)' oninput='onStampStyleFieldInput()' />
                            </label>
                        </div>
                    </div>
                </div>

                <div id='stampStyleTab_image' class='stampStyleTabPane'>
                    <div class='ssFieldGroup'>
                        <div class='ssGroupTitle'>Image Rotation &amp; Orientation (Non-Destructive)</div>
                        <div class='ssRotateControlsRow'>
                            <div class='ssRotateBtnGroup'>
                                <button type='button' class='btn-subtle ssRotBtn' onclick='rotateStampStyleBy(-90)' title='Rotate 90 degrees left (counter-clockwise)'>&#8634; 90&deg; Left</button>
                                <button type='button' class='btn-subtle ssRotBtn' onclick='rotateStampStyleBy(90)' title='Rotate 90 degrees right (clockwise)'>&#8635; 90&deg; Right</button>
                                <button type='button' class='btn-subtle ssRotBtn' onclick='setStampStyleRotation(180)' title='Flip 180 degrees'>180&deg;</button>
                                <button type='button' class='btn-subtle ssRotBtn' onclick='setStampStyleRotation(45)' title='Rotate 45 degrees'>45&deg;</button>
                                <button type='button' class='btn-subtle ssRotBtn' onclick='setStampStyleRotation(0)' title='Reset to unrotated 0 degrees'>0&deg; Reset</button>
                            </div>
                            <label class='ssField ssRotateAngleField'>
                                <span>Custom Angle (&deg;)</span>
                                <input id='ssImageRotationDeg' type='number' step='1' min='-360' max='360' placeholder='0 (none)' oninput='onStampStyleFieldInput()' />
                            </label>
                        </div>
                        <label class='ssCheckRow' style='margin-top:8px;'>
                            <input id='ssRotationAdjustDims' type='checkbox' checked onchange='onStampStyleFieldInput()' />
                            <span><strong>Auto-swap / update stamp box width &amp; height for rotation</strong> &#8212; swaps width &harr; height on 90&deg;/270&deg; turns and expands the bounding box on 45&deg; or custom angles during Native PDF generation. Leaves your original image file untouched.</span>
                        </label>
                        <div id='ssRotationDimsReadout' class='ssInlineHelp' style='margin-top:4px;'></div>
                    </div>

                    <div class='ssFieldGroup'>
                        <div class='ssGroupTitle'>Stamp Image Appearance</div>
                        <div class='ssGrid2'>
                            <label class='ssField'>
                                <span>Color Mode</span>
                                <select id='ssGrayscale' onchange='onStampStyleFieldInput()'>
                                    <option value=''>Inherit album default</option>
                                    <option value='true'>Force Grayscale (classic B&amp;W)</option>
                                    <option value='false'>Force Full Color</option>
                                </select>
                            </label>
                            <label class='ssCheckRow' style='align-self:end;padding-bottom:6px;'>
                                <input id='ssHideImage' type='checkbox' onchange='onStampStyleFieldInput()' />
                                <span><strong>Hide Image</strong> (blank mount box)</span>
                            </label>
                        </div>
                    </div>

                    <div class='ssFieldGroup'>
                        <div class='ssGroupTitle'>Image Fit &amp; Inside Padding</div>
                        <div class='ssGrid3'>
                            <label class='ssField'>
                                <span>Padding Unit</span>
                                <select id='ssPaddingUnit' onchange='onStampStyleFieldInput()'>
                                    <option value=''>Inherit (MM)</option>
                                    <option value='MM'>MM</option>
                                    <option value='PERCENT'>PERCENT</option>
                                </select>
                            </label>
                            <label class='ssField'>
                                <span>Horizontal Pad</span>
                                <input id='ssPaddingH' type='number' step='0.2' min='0' placeholder='Inherit' oninput='onStampStyleFieldInput()' />
                            </label>
                            <label class='ssField'>
                                <span>Vertical Pad</span>
                                <input id='ssPaddingV' type='number' step='0.2' min='0' placeholder='Inherit' oninput='onStampStyleFieldInput()' />
                            </label>
                        </div>
                        <div class='ssGrid2' style='margin-top:8px;'>
                            <label class='ssField'>
                                <span>Stretch Small Images</span>
                                <select id='ssStretchSmall' onchange='onStampStyleFieldInput()'>
                                    <option value=''>Inherit album default</option>
                                    <option value='true'>Yes (stretch to fill)</option>
                                    <option value='false'>No (keep small)</option>
                                </select>
                            </label>
                            <label class='ssField'>
                                <span>Aspect Ratio</span>
                                <select id='ssAspectRatio' onchange='onStampStyleFieldInput()'>
                                    <option value=''>Inherit album default</option>
                                    <option value='PRESERVE'>PRESERVE (no distortion)</option>
                                    <option value='FIT'>FIT (stretch to frame)</option>
                                </select>
                            </label>
                        </div>
                    </div>

                    <div class='ssFieldGroup'>
                        <div class='ssGroupTitle'>Per-Stamp Heading &amp; Caption Spacing</div>
                        <div class='ssGrid3'>
                            <label class='ssField'>
                                <span>Heading Padding (mm)</span>
                                <input id='ssHeadingPadding' type='number' step='0.2' placeholder='Inherit' oninput='onStampStyleFieldInput()' />
                            </label>
                            <label class='ssField'>
                                <span>Caption Alignment</span>
                                <select id='ssFooterTextAlign' onchange='onStampStyleFieldInput()'>
                                    <option value=''>Inherit album default</option>
                                    <option value='ALIGN'>ALIGN (Left / Center / Right edges)</option>
                                    <option value='CENTER'>CENTER (Centered under stamp)</option>
                                    <option value='CNR_CENTER'>CNR_CENTER (Corner-centered)</option>
                                </select>
                            </label>
                            <label class='ssField'>
                                <span>Caption Pad (mm)</span>
                                <input id='ssFooterTextPad' type='number' step='0.2' placeholder='Inherit' oninput='onStampStyleFieldInput()' />
                            </label>
                        </div>
                    </div>
                </div>
            </div>
        </div>

        <div class='stampStyleFooter'>
            <div id='stampStyleModalStatus' class='stampStyleModalStatus'>Ready</div>
            <div class='stampStyleFooterBtns'>
                <button type='button' class='btn-subtle' onclick='closeStampStyleModal()'>Cancel</button>
                <button type='button' id='stampStyleApplySeriesBtn' class='btn-info' onclick='saveStampStyle(true)' title='Save these style settings to every stamp in the same series'>Apply to Entire Series</button>
                <button type='button' id='stampStyleSaveBtn' class='primary' onclick='saveStampStyle(false)'>Save Stamp Style</button>
            </div>
        </div>
    </div>
</div>"#.to_string()
}

pub(super) fn render_db_upgrade_dialog_html() -> String {
    r#"<dialog id='dbUpgradeDialog' style='padding:24px;border-radius:10px;border:1px solid #cbd5e1;max-width:580px;width:92%;box-sizing:border-box;box-shadow:0 12px 30px rgba(0,0,0,0.22);font-family:system-ui,-apple-system,sans-serif;'>
    <div style='display:flex;flex-direction:column;gap:14px;'>
        <div style='display:flex;align-items:flex-start;justify-content:space-between;gap:12px;'>
            <div>
                <h3 id='dbUpgradeTitle' style='margin:0;color:#1e293b;font-size:18px;display:flex;align-items:center;gap:8px;'>
                    <span>🗄️</span> Optional Database Update Available
                </h3>
                <p id='dbUpgradeSubtext' style='margin:5px 0 0 0;font-size:13px;color:#475569;line-height:1.45;'>
                    A one-time optional update is available for your country stamp database.
                </p>
            </div>
            <button type='button' onclick='closeDbUpgradeDialog()' style='background:none;border:none;font-size:20px;color:#64748b;cursor:pointer;padding:2px 6px;' aria-label='Close'>&times;</button>
        </div>

        <div style='background:#f0fdf4;border:1px solid #bbf7d0;border-radius:8px;padding:12px;'>
            <strong style='font-size:13px;color:#14532d;display:flex;align-items:center;gap:6px;'>
                <span>🛡️</span> Automatic Backup &amp; Auto-Restore Protection
            </strong>
            <p style='margin:6px 0 0 0;font-size:12.5px;color:#166534;line-height:1.45;'>
                Before changing anything, StampAlbumGen2 automatically creates a verified, timestamped backup copy of your database inside this country's <code>db_backups/</code> folder (<code>.bak.&lt;timestamp&gt;</code>), checks SQLite integrity, and verifies your exact stamp count. If anything goes wrong at any step, your database is <strong>automatically restored from the backup</strong> so you cannot lose any data.
            </p>
        </div>

        <div style='background:#f8fafc;border:1px solid #e2e8f0;border-radius:8px;padding:12px;'>
            <strong style='font-size:13px;color:#1e293b;display:flex;align-items:center;gap:6px;'>
                <span>✨</span> Completely Optional &#8212; Nothing Is Changed Without Your Permission
            </strong>
            <p style='margin:6px 0 0 0;font-size:12.5px;color:#475569;line-height:1.45;'>
                You do not have to update now. If you skip this update, your existing stamps, images, Colnect matches, and album/PDF generation continue working completely normally with album defaults. You can come back and run this anytime from the <strong>Optional DB Update</strong> button in the top bar.
            </p>
        </div>

        <div style='background:#ffffff;border:1px solid #dbe4ec;border-radius:8px;padding:12px;'>
            <strong style='font-size:13px;color:#0f2942;display:block;margin-bottom:6px;'>📋 What This Update Does (Plain English)</strong>
            <div id='dbUpgradeMetaLine' style='font-size:12px;color:#475569;margin-bottom:8px;'></div>
            <div id='dbUpgradeList' style='display:flex;flex-direction:column;gap:8px;font-size:12.5px;color:#1e293b;'></div>
        </div>

        <div id='dbUpgradeStatusBox' style='display:none;background:#eff6ff;border:1px solid #bfdbfe;border-radius:8px;padding:12px;color:#1e3a8a;font-size:13px;line-height:1.45;'>
            <div id='dbUpgradeStatusMsg'></div>
        </div>

        <div style='display:flex;gap:10px;justify-content:flex-end;margin-top:4px;flex-wrap:wrap;'>
            <button type='button' id='btnDbUpgradeDismiss' class='btn-subtle' onclick='dismissDbUpgradeDialog(true)'>Not Now (Keep Current Database)</button>
            <button type='button' id='btnDoDbUpgrade' class='primary' onclick='executeDbUpgrade()'>Back Up &amp; Update Database Now</button>
        </div>
    </div>
</dialog>"#.to_string()
}

pub(super) fn render_db_backup_restore_modal_html() -> String {
    r#"<dialog id='dbBackupRestoreDialog' style='padding:22px;border-radius:10px;border:1px solid #cbd5e1;max-width:660px;width:92%;box-sizing:border-box;box-shadow:0 16px 40px rgba(15,23,42,0.22);'>
    <div style='display:flex;flex-direction:column;gap:14px;'>
        <div style='display:flex;align-items:flex-start;justify-content:space-between;gap:12px;'>
            <div>
                <h3 style='margin:0;color:#0f2942;font-size:18px;display:flex;align-items:center;gap:8px;'>
                    <span>🛡️</span> Database Backups &amp; Restore
                </h3>
                <p style='margin:4px 0 0 0;font-size:13px;color:#475569;'>
                    Restore a saved snapshot for <strong id='dbRestoreCountryName'>this country</strong>, or create a fresh manual backup anytime.
                </p>
            </div>
            <button type='button' onclick='closeDbRestoreModal()' style='background:none;border:none;font-size:20px;color:#64748b;cursor:pointer;padding:2px 6px;' aria-label='Close'>&times;</button>
        </div>

        <div style='background:#f0fdf4;border:1px solid #bbf7d0;border-radius:8px;padding:11px 12px;font-size:12.5px;color:#166534;line-height:1.45;'>
            <strong>Automatic Safety Protection:</strong> Before restoring any snapshot, StampAlbumGen2 automatically verifies the backup with SQLite integrity checks and saves a fresh <code>pre-restore</code> safety backup of your current database in <code>db_backups/</code> first.
        </div>

        <div style='font-size:12px;color:#475569;word-break:break-all;'>
            <strong>Backups folder:</strong> <code id='dbRestoreFolderPath'>(loading...)</code>
        </div>

        <div id='dbBackupListContainer' class='dbBackupList'>
            <div style='font-size:13px;color:#64748b;'>Loading saved backups&#8230;</div>
        </div>

        <div id='dbRestoreStatusBox' style='display:none;background:#eff6ff;border:1px solid #bfdbfe;border-radius:8px;padding:10px 12px;color:#1e3a8a;font-size:12.5px;line-height:1.45;'></div>

        <div style='display:flex;gap:8px;justify-content:flex-end;flex-wrap:wrap;margin-top:2px;'>
            <button type='button' class='btn-import' onclick='backupDatabaseNow()'>Backup Database Now</button>
            <button type='button' class='btn-folder' onclick='openDbBackupsFolder()'>Open Backups Folder</button>
            <button type='button' class='btn-subtle' onclick='closeDbRestoreModal()'>Close</button>
        </div>
    </div>
</dialog>"#.to_string()
}

pub(super) fn render_text_blocks_modal_html() -> &'static str {
    include_str!("text_blocks_modal.html")
}

pub(super) fn compare_head_css() -> String {
    format!(
        "<style>{}{}{}{}</style>",
        include_str!("compare_assets.css"),
        include_str!("compare.css"),
        include_str!("country_url.css"),
        include_str!("text_blocks_modal.css")
    )
}
