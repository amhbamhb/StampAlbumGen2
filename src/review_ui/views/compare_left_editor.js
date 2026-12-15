// Add Candidate & Tabbed Base Stamp Editor modal controller (extracted from compare.js).

function getSelectedAddImageMode() {
    const radios = document.querySelectorAll("input[name='addImageMode']");
    for (const r of radios) {
        if (r.checked) return r.value;
    }
    return 'current_left';
}

function toggleAddImageOptions() {
    const assoc = !!document.getElementById('addAssociateImage')?.checked;
    const options = document.getElementById('addImageOptions');
    if (options) options.style.display = assoc ? '' : 'none';
    const uploadRow = document.getElementById('uploadRow');
    const mode = getSelectedAddImageMode();
    if (uploadRow) uploadRow.style.display = assoc && mode === 'upload' ? '' : 'none';
}

function openAddDialog() {
    const r = currentRightCandidate();
    if (!r) {
        setMatchStatus('No current candidate to add');
        return;
    }
    const preferredCode = selectedCatalogCodeForCurrent(r) || r.sg_number || '';
    const preferredType = selectedCatalogTypeForCurrent(r) || getEffectiveDefaultCatalogCode() || '';
    const labelText = preferredType
        ? `${catalogDisplayName(preferredType)} (${String(preferredType).toUpperCase()})`
        : 'Catalog';
    const labelEl = document.getElementById('addCatalogLabel');
    if (labelEl) labelEl.innerText = labelText;
    document.getElementById('addSg').value = normalizeCatalogNumber(preferredCode);
    document.getElementById('addYear').value = Number.isFinite(r.year) ? r.year : '';
    document.getElementById('addSeries').value = r.series || '';
    document.getElementById('addAssociateImage').checked = true;
    const candWrap = document.getElementById('addModeCandidateWrap');
    const radioCandidate = document.getElementById('addModeCandidate');
    const radioCurrent = document.querySelector("input[name='addImageMode'][value='current_left']");
    const hasCandImg = b(r.image_abs) || b(r.own_image_path);
    if (candWrap) candWrap.style.display = hasCandImg ? '' : 'none';
    if (b(r.own_image_path) && radioCandidate) {
        radioCandidate.checked = true;
    } else if (radioCurrent) {
        radioCurrent.checked = true;
    }
    const upload = document.getElementById('addUploadFile');
    if (upload) upload.value = '';
    droppedAddUploadFile = null;
    const addHint = document.getElementById('addUploadDropHint');
    if (addHint) addHint.textContent = 'Drop an image file here, or click Choose File above.';
    toggleAddImageOptions();
    document.getElementById('addModalBackdrop').style.display = 'flex';
}

function closeAddDialog() {
    const modal = document.getElementById('addModalBackdrop');
    if (modal) modal.style.display = 'none';
}

function fileToDataUrl(file) {
    return new Promise((resolve, reject) => {
        const reader = new FileReader();
        reader.onload = () => resolve(String(reader.result || ''));
        reader.onerror = () => reject(new Error('failed to read upload file'));
        reader.readAsDataURL(file);
    });
}

function getSelectedLeftImageMode() {
    const radios = document.querySelectorAll("input[name='leftImageMode']");
    for (const radio of radios) {
        if (radio.checked) return radio.value;
    }
    return leftEditorMode === 'edit' ? 'keep' : 'upload';
}

function toggleLeftEditorImageOptions() {
    const mode = getSelectedLeftImageMode();
    const uploadRow = document.getElementById('leftUploadRow');
    const keepWrap = document.getElementById('leftModeKeepWrap');
    const currentWrap = document.getElementById('leftModeCurrentWrap');
    if (keepWrap) keepWrap.style.display = leftEditorMode === 'edit' ? '' : 'none';
    if (currentWrap) currentWrap.style.display = leftEditorMode === 'add' ? '' : 'none';
    if (uploadRow) uploadRow.style.display = mode === 'upload' ? '' : 'none';
}

function toggleLeftEditorCatalogCodeCustom() {
    const selectEl = document.getElementById('leftEditorCatalogCodeSelect');
    const customWrap = document.getElementById('leftEditorCatalogCodeCustomWrap');
    const isCustom = String(selectEl?.value || '') === 'custom';
    if (customWrap) customWrap.style.display = isCustom ? '' : 'none';
}

function parseCatalogTypesFromRaw(raw) {
    const out = [];
    const seen = new Set();
    for (const part of String(raw || '').split(/[|,]/)) {
        const trimmed = String(part || '').trim();
        if (!trimmed) continue;
        const idx = trimmed.indexOf(':');
        if (idx < 1) continue;
        const code = normalizeCatalogCodeForUi(trimmed.slice(0, idx));
        if (!code || seen.has(code)) continue;
        seen.add(code);
        out.push(code);
    }
    return out;
}

function leftEditorSuggestedCatalogCodes(base) {
    const suggested = [];
    const seen = new Set();
    const push = (code) => {
        const normalized = normalizeCatalogCodeForUi(code);
        if (!normalized || seen.has(normalized)) return;
        seen.add(normalized);
        suggested.push(normalized);
    };
    push(base?.catalog_code);
    for (const c of parseCatalogTypesFromRaw(base?.colnect_catalog_codes)) push(c);
    push(getEffectiveDefaultCatalogCode());
    return suggested;
}

function catalogFamilyOptionText(item) {
    const countText = Number.isFinite(Number(item?.count || 0)) && Number(item.count) > 0
        ? ` (${Number(item.count).toLocaleString()})`
        : '';
    return `${item.label} (${String(item.code || '').toUpperCase()})${countText}`;
}

function catalogFamilySearchText(item) {
    return `${item.label} [${String(item.code || '').toUpperCase()}]`;
}

function parseCatalogCodeFromSearchValue(v) {
    const raw = String(v || '').trim();
    if (!raw) return '';
    
    // Try format: "Label [CODE]" (from datalist selection)
    let m = raw.match(/\[([^\]]+)\]\s*$/);
    if (m) return String(m[1] || '').trim().toLowerCase();
    
    // Try format: "Label (CODE)" (user might type this)
    m = raw.match(/\(([A-Za-z0-9]+)\)(?:\s|$)/);
    if (m) return String(m[1] || '').trim().toLowerCase();
    
    // Try to find CODE anywhere in the string (2-4 letter catalog codes)
    // Look for capital letter codes like WNS, WAD, SG, MI, SN, YT, etc.
    m = raw.match(/(^|\s|-)([A-Z0-9]{2,4})(\s|$|\)|#)/);
    if (m && m[2]) return String(m[2]).trim().toLowerCase();
    
    return '';
}

function populateLeftEditorCatalogSearchSuggestions(items) {
    const listEl = document.getElementById('leftEditorCatalogCodeSearchList');
    if (!listEl) return;
    listEl.innerHTML = (items || [])
        .slice(0, 200)
        .map(item => `<option value='${html(catalogFamilySearchText(item))}'></option>`)
        .join('');
}

function applyLeftEditorCatalogSearchChoice() {
    const searchEl = document.getElementById('leftEditorCatalogCodeSearch');
    if (!searchEl) return false;
    const code = parseCatalogCodeFromSearchValue(searchEl.value);
    if (!code) return false;
    rebuildLeftEditorCatalogTypeOptions(code);
    scheduleLeftEditorLivePreview(40);
    return true;
}

function tryApplyLeftEditorCatalogSearchChoice() {
    // Called on blur: silently try to extract and apply catalog code if possible
    const searchEl = document.getElementById('leftEditorCatalogCodeSearch');
    if (!searchEl || !searchEl.value.trim()) return false;
    const code = parseCatalogCodeFromSearchValue(searchEl.value);
    if (!code) return false; // Silently ignore if parsing fails
    rebuildLeftEditorCatalogTypeOptions(code);
    scheduleLeftEditorLivePreview(40);
    return true;
}

function rebuildLeftEditorCatalogTypeOptions(selectedCode) {
    const selectEl = document.getElementById('leftEditorCatalogCodeSelect');
    const customEl = document.getElementById('leftEditorCatalogCodeCustom');
    const searchEl = document.getElementById('leftEditorCatalogCodeSearch');
    if (!selectEl || !customEl) return;

    const query = String(searchEl?.value || '').trim().toLowerCase();
    const normalizedSelected = normalizeCatalogCodeForUi(selectedCode);
    const parsedQueryCode = normalizeCatalogCodeForUi(parseCatalogCodeFromSearchValue(searchEl?.value || ''));
    const suggested = new Set(leftEditorSuggestedCatalogCodes(window.__leftEditorCatalogBase || null));
    const visible = reviewCatalogFamilies.filter(item => {
        if (!query) return true;
        const itemCode = String(item.code || '').toLowerCase();
        const itemLabel = String(item.label || '').toLowerCase();
        return itemCode.includes(query)
            || itemLabel.includes(query)
            || (parsedQueryCode && itemCode === parsedQueryCode)
            || (normalizedSelected && itemCode === normalizedSelected);
    });
    const suggestedItems = visible.filter(item => suggested.has(item.code));
    const otherItems = visible.filter(item => !suggested.has(item.code));

    populateLeftEditorCatalogSearchSuggestions(visible);

    const mkOption = (item) => `<option value='${html(item.code)}'>${html(catalogFamilyOptionText(item))}</option>`;
    let optionsHtml = '';
    if (suggestedItems.length) {
        optionsHtml += `<optgroup label='For this stamp'>${suggestedItems.map(mkOption).join('')}</optgroup>`;
    }
    if (otherItems.length) {
        optionsHtml += `<optgroup label='Other catalogs'>${otherItems.map(mkOption).join('')}</optgroup>`;
    }
    optionsHtml += "<option value='custom'>Other / Custom...</option>";
    selectEl.innerHTML = optionsHtml;

    const normalized = normalizeCatalogCodeForUi(selectedCode);
    if (normalized && reviewCatalogKnownCodes.has(normalized)) {
        selectEl.value = normalized;
        customEl.value = '';
    } else if (String(selectedCode || '').trim()) {
        selectEl.value = 'custom';
        customEl.value = String(selectedCode || '').trim().toLowerCase();
    } else {
        const fallback = getEffectiveDefaultCatalogCode();
        if (reviewCatalogKnownCodes.has(fallback)) {
            selectEl.value = fallback;
        } else {
            selectEl.value = 'custom';
            customEl.value = fallback;
        }
    }
    toggleLeftEditorCatalogCodeCustom();
}

function filterLeftEditorCatalogTypeOptions() {
    const searchEl = document.getElementById('leftEditorCatalogCodeSearch');
    const rawSearch = String(searchEl?.value || '').trim();
    const current = getLeftEditorCatalogCodeValue();
    // Selecting an entry from the datalist sets "Label [CODE]" and fires oninput immediately.
    if (/\[[^\]]+\]\s*$/.test(rawSearch)) {
        const parsed = parseCatalogCodeFromSearchValue(rawSearch);
        if (parsed) {
            rebuildLeftEditorCatalogTypeOptions(parsed);
            scheduleLeftEditorLivePreview(40);
            return;
        }
    }
    rebuildLeftEditorCatalogTypeOptions(current);
    if (getLeftEditorCatalogCodeValue() !== current) {
        scheduleLeftEditorLivePreview(40);
    }
}

function setLeftEditorCatalogCodeValue(code) {
    rebuildLeftEditorCatalogTypeOptions(code);
}

function getLeftEditorCatalogCodeValue() {
    const selectEl = document.getElementById('leftEditorCatalogCodeSelect');
    const customEl = document.getElementById('leftEditorCatalogCodeCustom');
    if (String(selectEl?.value || '') === 'custom') {
        return String(customEl?.value || '').trim().toLowerCase();
    }
    return String(selectEl?.value || '').trim().toLowerCase();
}

let leftEditorActiveTab = 'base';
let leftEditorConfigDefaults = {};
let leftEditorFieldVisibility = {};
let leftEditorLoadedVisibilityKeys = new Set();
let leftEditorPreviewTimer = null;
let leftEditorPreviewSeq = 0;

const LEFT_EDITOR_VIS_LABELS = {
    series: 'Series Header',
    date: 'Date / Year',
    watermark: 'Watermark',
    design: 'Design',
    engraving: 'Engraving',
    perforation: 'Perforation',
    catalog_numbers: 'Catalog #',
    stamp_name: 'Stamp Name (Heading)',
    description: 'Description',
    denomination: 'Denomination',
    color: 'Stamp Color',
    stamps_issued: 'Stamps Issued / Print Run',
    mint_unused: 'Mint / Unused',
    used: 'Used',
    'colnect.name': 'Colnect Name (Caption)',
    'colnect.description': 'Colnect Description',
    'colnect.country': 'Colnect Country',
    'colnect.catalog_codes': 'Catalog Codes',
    'colnect.colnect_link': 'Colnect Page URL',
    'colnect.designers': 'Designers',
    'colnect.printers': 'Printers',
    'colnect.watermark': 'Colnect Watermark',
    'colnect.issued_on': 'Issued Date',
    'colnect.expiry_date': 'Expiry Date',
    'colnect.width': 'Colnect Width',
    'colnect.height': 'Colnect Height',
    'colnect.size': 'Combined Size',
    'colnect.format': 'Format',
    'colnect.emission': 'Emission',
    'colnect.printing': 'Printing',
    'colnect.paper': 'Paper',
    'colnect.gum': 'Gum',
    'colnect.face_value': 'Face Value',
    'colnect.currency': 'Currency',
    'colnect.colors': 'Colors',
    'colnect.themes': 'Themes',
    'colnect.ord_mi': 'Ord MI',
    'colnect.ord_sn': 'Ord SN',
    'colnect.ord_yt': 'Ord YT',
    'colnect.ord_sg': 'Ord Catalog',
    'colnect.parent_item': 'Parent Item',
    'colnect.variant': 'Variant',
    'colnect.overprint_variant': 'Overprint Variant',
    'colnect.score': 'Score',
    'colnect.accuracy': 'Accuracy',
    'colnect.list': 'List',
    'colnect.quantity': 'Quantity',
    'colnect.condition': 'Condition',
    'colnect.public_note': 'Public Note',
    'colnect.private_note': 'Private Note',
};

function normalizeLeftEditorFieldVisibility(raw) {
    const out = {};
    if (!raw || typeof raw !== 'object' || Array.isArray(raw)) return out;
    for (const [k, v] of Object.entries(raw)) {
        const key = String(k || '').trim();
        if (!key || typeof v !== 'boolean') continue;
        out[key] = v;
    }
    return out;
}

function setLeftEditorStatus(message, kind = '') {
    const el = document.getElementById('leftEditorModalStatus');
    if (!el) return;
    el.textContent = String(message || '');
    el.classList.remove('is-ok', 'is-error');
    if (kind === 'ok') el.classList.add('is-ok');
    else if (kind === 'error') el.classList.add('is-error');
}

function switchLeftEditorTab(tabKey) {
    const validTabs = ['base', 'colnect', 'dims', 'image'];
    const target = validTabs.includes(tabKey) ? tabKey : 'base';
    leftEditorActiveTab = target;
    for (const key of validTabs) {
        const active = key === target;
        const btn = document.getElementById(`leTabBtn_${key}`);
        const pane = document.getElementById(`leftEditTab_${key}`);
        if (btn) {
            btn.classList.toggle('is-active', active);
            btn.setAttribute('aria-selected', active ? 'true' : 'false');
        }
        if (pane) {
            pane.classList.toggle('is-active', active);
        }
    }
}

function effectiveLeftEditorVis(key) {
    if (Object.prototype.hasOwnProperty.call(leftEditorFieldVisibility, key)) {
        return Boolean(leftEditorFieldVisibility[key]);
    }
    if (Object.prototype.hasOwnProperty.call(leftEditorConfigDefaults, key)) {
        return Boolean(leftEditorConfigDefaults[key]);
    }
    return true;
}

function pruneRedundantLeftEditorVisibilityOverrides() {
    for (const key of Object.keys(leftEditorFieldVisibility)) {
        if (leftEditorLoadedVisibilityKeys.has(key)) {
            continue;
        }
        if (
            Object.prototype.hasOwnProperty.call(leftEditorConfigDefaults, key) &&
            Boolean(leftEditorConfigDefaults[key]) === Boolean(leftEditorFieldVisibility[key])
        ) {
            delete leftEditorFieldVisibility[key];
        }
    }
}

function clearSingleLeftEditorVisibilityOverride(key) {
    if (!key) return;
    leftEditorLoadedVisibilityKeys.delete(key);
    delete leftEditorFieldVisibility[key];
    syncLeftEditorVisibilityCheckboxes();
    scheduleLeftEditorLivePreview(40);
}

function syncLeftEditorVisibilityCheckboxes() {
    const root = document.getElementById('leftEditorBackdrop');
    if (!root) return;
    const boxes = root.querySelectorAll('.leftEditorVisCb[data-vis-key]');
    boxes.forEach(cb => {
        const key = String(cb.getAttribute('data-vis-key') || '').trim();
        if (!key) return;
        const effective = effectiveLeftEditorVis(key);
        cb.checked = effective;
        const hasOverride = Object.prototype.hasOwnProperty.call(leftEditorFieldVisibility, key);
        const wrap = cb.closest('.leftEditorPrintToggle, .leftEditorPrintChip');
        if (wrap) {
            wrap.classList.toggle('is-override', hasOverride && effective);
            wrap.classList.toggle('is-override-off', hasOverride && !effective);
        }
    });

    const overrideEntries = Object.entries(leftEditorFieldVisibility).sort((a, b) => a[0].localeCompare(b[0]));
    const badge = document.getElementById('leftEditorOverrideBadge');
    if (badge) {
        if (overrideEntries.length > 0) {
            badge.textContent = `${overrideEntries.length} Print Override${overrideEntries.length === 1 ? '' : 's'}`;
            badge.classList.add('has-overrides');
        } else {
            badge.textContent = 'Using config.toml Defaults';
            badge.classList.remove('has-overrides');
        }
    }

    const pills = document.getElementById('leftEditorOverridePills');
    if (pills) {
        if (!overrideEntries.length) {
            pills.innerHTML = `<span class='leftEditorPreviewHint'>No per-stamp print overrides yet — all fields follow config.toml.</span>`;
        } else {
            pills.innerHTML = overrideEntries
                .map(([key, val]) => {
                    const label = LEFT_EDITOR_VIS_LABELS[key] || key;
                    const cls = val ? 'is-on' : 'is-off';
                    const prefix = val ? '&#10003;' : '&#10005;';
                    return `<button type='button' class='leftEditorOverridePill ${cls}' onclick='clearSingleLeftEditorVisibilityOverride(${JSON.stringify(key)})' title='Click to reset "${html(label)}" back to config.toml default'>${prefix} ${html(label)}</button>`;
                })
                .join('');
        }
    }
}

function onLeftEditorVisibilityChange(cb) {
    if (!cb) return;
    const key = String(cb.getAttribute('data-vis-key') || '').trim();
    if (!key) return;
    leftEditorLoadedVisibilityKeys.delete(key);
    const checked = Boolean(cb.checked);
    if (
        Object.prototype.hasOwnProperty.call(leftEditorConfigDefaults, key) &&
        Boolean(leftEditorConfigDefaults[key]) === checked
    ) {
        delete leftEditorFieldVisibility[key];
    } else {
        leftEditorFieldVisibility[key] = checked;
    }
    syncLeftEditorVisibilityCheckboxes();
    scheduleLeftEditorLivePreview(40);
}

function resetLeftEditorFieldVisibility() {
    leftEditorLoadedVisibilityKeys.clear();
    leftEditorFieldVisibility = {};
    syncLeftEditorVisibilityCheckboxes();
    setLeftEditorStatus('Print toggles reset to config.toml defaults (click Save Stamp to persist).', 'ok');
    refreshLeftEditorLivePreview();
}

function setAllColnectFieldVisibility(enablePrint) {
    const root = document.getElementById('leftEditorBackdrop');
    const pane = document.getElementById('leftEditTab_colnect');
    if (!root && !pane) return;
    const seen = new Set();
    const candidates = (root || pane).querySelectorAll('.leftEditorVisCb[data-vis-key]');
    candidates.forEach(cb => {
        const key = String(cb.getAttribute('data-vis-key') || '').trim();
        if (!key || seen.has(key)) return;
        const inColnectPane = Boolean(pane && pane.contains(cb));
        if (!inColnectPane && !key.startsWith('colnect.')) return;
        seen.add(key);
        leftEditorLoadedVisibilityKeys.delete(key);
        const val = Boolean(enablePrint);
        if (
            Object.prototype.hasOwnProperty.call(leftEditorConfigDefaults, key) &&
            Boolean(leftEditorConfigDefaults[key]) === val
        ) {
            delete leftEditorFieldVisibility[key];
        } else {
            leftEditorFieldVisibility[key] = val;
        }
    });
    syncLeftEditorVisibilityCheckboxes();
    scheduleLeftEditorLivePreview(40);
}

function filterLeftEditorColnectFields() {
    const pane = document.getElementById('leftEditTab_colnect');
    if (!pane) return;
    const query = String(document.getElementById('leftEditorColnectFilter')?.value || '').trim().toLowerCase();
    const populatedOnly = Boolean(document.getElementById('leftEditorColnectPopulatedOnly')?.checked);
    pane.querySelectorAll('.leftEditorField[data-colnect-label]').forEach(fieldEl => {
        const label = String(fieldEl.getAttribute('data-colnect-label') || '').toLowerCase();
        const inputId = fieldEl.getAttribute('data-input-id') || '';
        const inputEl = inputId ? document.getElementById(inputId) : fieldEl.querySelector('input, textarea');
        const val = String(inputEl?.value || '').trim();
        const matchesQuery = !query || label.includes(query) || val.toLowerCase().includes(query);
        const matchesPopulated = !populatedOnly || val.length > 0;
        fieldEl.classList.toggle('is-hidden', !(matchesQuery && matchesPopulated));
    });
}

function hasUnsavedLeftEditorSeriesOrYear(currentLeft) {
    if (!currentLeft) return false;
    const savedSeries = String(currentLeft.series || '').trim();
    const draftSeries = String(document.getElementById('leftEditorSeries')?.value || '').trim();
    const savedYear = Number(currentLeft.year || 0);
    const rawDraftYear = String(document.getElementById('leftEditorYear')?.value || '').trim();
    const draftYear = rawDraftYear === '' ? 0 : Number(rawDraftYear);
    return (
        draftSeries !== savedSeries ||
        !Number.isFinite(draftYear) ||
        draftYear !== savedYear
    );
}

function updateLeftEditorApplySeriesBtnState() {
    const seriesVisBtn = document.getElementById('leftEditorApplySeriesVisBtn');
    if (!seriesVisBtn) return;
    const currentLeft = leftEditorMode === 'edit' ? (left[leftIdx] || null) : null;
    const visible = leftEditorMode === 'edit' && Boolean(currentLeft);
    seriesVisBtn.style.display = visible ? 'inline-flex' : 'none';
    if (!visible) return;
    const savedSeries = String(currentLeft?.series || '').trim();
    const draftSeries = String(document.getElementById('leftEditorSeries')?.value || '').trim();
    const unsavedSeriesOrYear = hasUnsavedLeftEditorSeriesOrYear(currentLeft);
    const disabled = !savedSeries || !draftSeries || unsavedSeriesOrYear;
    seriesVisBtn.disabled = disabled;
    if (!savedSeries || !draftSeries) {
        seriesVisBtn.title = 'Assign and save a series name before applying print toggles across a series.';
    } else if (unsavedSeriesOrYear) {
        seriesVisBtn.title = 'Save your Series or Year edits first before applying print toggles across a series.';
    } else {
        seriesVisBtn.title = 'Apply the current print visibility toggles to every stamp in this series.';
    }
}

function updateLeftEditorPreviewIdentity() {
    updateLeftEditorApplySeriesBtnState();
    const idEl = document.getElementById('leftEditorPreviewIdentity');
    if (!idEl) return;
    const sg = String(document.getElementById('leftEditorSg')?.value || '').trim();
    const cat = String(getLeftEditorCatalogCodeValue() || '').toUpperCase();
    const yr = String(document.getElementById('leftEditorYear')?.value || '').trim();
    const series = String(document.getElementById('leftEditorSeries')?.value || '').trim();
    const parts = [];
    if (cat || sg) parts.push(`${cat ? cat + ' ' : ''}${sg || '(no #)'}`);
    if (yr) parts.push(yr);
    const strongEl = document.createElement('strong');
    strongEl.textContent = parts.join(' · ') || 'New Stamp Draft';
    if (series) {
        const brEl = document.createElement('br');
        const spanEl = document.createElement('span');
        spanEl.textContent = series;
        idEl.replaceChildren(strongEl, brEl, spanEl);
    } else {
        idEl.replaceChildren(strongEl);
    }
}

function collectLeftEditorDraftPayload() {
    const yearValue = Number(document.getElementById('leftEditorYear')?.value || 0);
    const currentLeft = leftEditorMode === 'edit' ? (left[leftIdx] || null) : null;
    return {
        rowid: currentLeft ? Number(currentLeft.rowid) : null,
        sg_number: document.getElementById('leftEditorSg')?.value || '',
        catalog_code: getLeftEditorCatalogCodeValue(),
        year: Number.isFinite(yearValue) ? yearValue : 0,
        series: document.getElementById('leftEditorSeries')?.value || '',
        description: document.getElementById('leftEditorDescription')?.value || '',
        watermark: document.getElementById('leftEditorWatermark')?.value || '',
        design: document.getElementById('leftEditorDesign')?.value || '',
        engraving: document.getElementById('leftEditorEngraving')?.value || '',
        perforation: document.getElementById('leftEditorPerforation')?.value || '',
        context: document.getElementById('leftEditorContext')?.value || '',
        width: document.getElementById('leftEditorWidth')?.value || '',
        height: document.getElementById('leftEditorHeight')?.value || '',
        colnect_id: document.getElementById('leftEditorColnectId')?.value || '',
        colnect_page_url: document.getElementById('leftEditorColnectPageUrl')?.value || '',
        colnect_name: document.getElementById('leftEditorColnectName')?.value || '',
        colnect_catalog_codes: document.getElementById('leftEditorColnectCatalogCodes')?.value || '',
        colnect_country: document.getElementById('leftEditorColnectCountry')?.value || '',
        colnect_width: document.getElementById('leftEditorColnectWidth')?.value || '',
        colnect_height: document.getElementById('leftEditorColnectHeight')?.value || '',
        colnect_format: document.getElementById('leftEditorColnectFormat')?.value || '',
        colnect_emission: document.getElementById('leftEditorColnectEmission')?.value || '',
        colnect_printing: document.getElementById('leftEditorColnectPrinting')?.value || '',
        colnect_paper: document.getElementById('leftEditorColnectPaper')?.value || '',
        colnect_gum: document.getElementById('leftEditorColnectGum')?.value || '',
        colnect_ord_mi: document.getElementById('leftEditorColnectOrdMi')?.value || '',
        colnect_ord_sn: document.getElementById('leftEditorColnectOrdSn')?.value || '',
        colnect_ord_yt: document.getElementById('leftEditorColnectOrdYt')?.value || '',
        colnect_face_value: document.getElementById('leftEditorColnectFaceValue')?.value || '',
        colnect_currency: document.getElementById('leftEditorColnectCurrency')?.value || '',
        colnect_ord_sg: document.getElementById('leftEditorColnectOrdSg')?.value || '',
        colnect_expiry_date: document.getElementById('leftEditorColnectExpiryDate')?.value || '',
        colnect_print_run: document.getElementById('leftEditorColnectPrintRun')?.value || '',
        colnect_colors: document.getElementById('leftEditorColnectColors')?.value || '',
        colnect_parent_item: document.getElementById('leftEditorColnectParentItem')?.value || '',
        colnect_variant: document.getElementById('leftEditorColnectVariant')?.value || '',
        colnect_overprint_variant: document.getElementById('leftEditorColnectOverprintVariant')?.value || '',
        colnect_score: document.getElementById('leftEditorColnectScore')?.value || '',
        colnect_accuracy: document.getElementById('leftEditorColnectAccuracy')?.value || '',
        colnect_list: document.getElementById('leftEditorColnectList')?.value || '',
        colnect_quantity: document.getElementById('leftEditorColnectQuantity')?.value || '',
        colnect_condition: document.getElementById('leftEditorColnectCondition')?.value || '',
        colnect_public_note: document.getElementById('leftEditorColnectPublicNote')?.value || '',
        colnect_private_note: document.getElementById('leftEditorColnectPrivateNote')?.value || '',
        field_visibility: { ...leftEditorFieldVisibility },
    };
}

function setLeftEditorPreviewBox(elId, text, emptyFallback) {
    const el = document.getElementById(elId);
    if (!el) return;
    const clean = String(text || '').trim();
    if (clean) {
        el.textContent = clean;
        el.classList.remove('is-empty');
    } else {
        el.textContent = emptyFallback;
        el.classList.add('is-empty');
    }
}

function renderLeftEditorLivePreview(preview) {
    const seriesLines = Array.isArray(preview?.series_header_lines)
        ? preview.series_header_lines.filter(line => String(line || '').trim().length > 0)
        : [];
    setLeftEditorPreviewBox('leftEditorPrevSeries', seriesLines.join('\n'), '(no series header lines printed)');
    setLeftEditorPreviewBox('leftEditorPrevHeading', preview?.heading || '', '(no heading above stamp)');
    setLeftEditorPreviewBox('leftEditorPrevCaptionLeft', preview?.left || '', '—');
    setLeftEditorPreviewBox('leftEditorPrevCaptionCentre', preview?.centre || '', '—');
    setLeftEditorPreviewBox('leftEditorPrevCaptionRight', preview?.right || '', '—');
}

function scheduleLeftEditorLivePreview(delayMs = 140) {
    updateLeftEditorPreviewIdentity();
    if (leftEditorPreviewTimer) {
        clearTimeout(leftEditorPreviewTimer);
        leftEditorPreviewTimer = null;
    }
    leftEditorPreviewTimer = setTimeout(() => {
        leftEditorPreviewTimer = null;
        refreshLeftEditorLivePreview();
    }, delayMs);
}

async function refreshLeftEditorLivePreview() {
    updateLeftEditorPreviewIdentity();
    const seq = ++leftEditorPreviewSeq;
    const statusEl = document.getElementById('leftEditorPreviewStatus');
    if (statusEl) statusEl.textContent = 'Updating…';
    try {
        const response = await fetch('/api/stamp-live-preview', {
            method: 'POST',
            headers: { 'Content-Type': 'application/json' },
            body: JSON.stringify(collectLeftEditorDraftPayload()),
        });
        const payload = await response.json();
        if (seq !== leftEditorPreviewSeq) return;
        if (!payload?.ok || !payload?.preview) {
            if (statusEl) statusEl.textContent = payload?.message || 'Preview unavailable';
            return;
        }
        const pv = payload.preview;
        if (pv.config_defaults && typeof pv.config_defaults === 'object') {
            leftEditorConfigDefaults = normalizeLeftEditorFieldVisibility(pv.config_defaults);
            pruneRedundantLeftEditorVisibilityOverrides();
            syncLeftEditorVisibilityCheckboxes();
        }
        renderLeftEditorLivePreview(pv);
        if (statusEl) statusEl.textContent = 'Live';
    } catch (_) {
        if (seq === leftEditorPreviewSeq && statusEl) {
            statusEl.textContent = 'Preview offline';
        }
    }
}

function openLeftEditor(mode) {
    leftEditorMode = mode === 'add' ? 'add' : 'edit';
    const currentLeft = left[leftIdx] || null;
    leftEditorSourceRowid = currentLeft ? Number(currentLeft.rowid) : null;

    const title = document.getElementById('leftEditorTitle');
    const hint = document.getElementById('leftEditorHint');
    if (title) title.innerText = leftEditorMode === 'add' ? 'Add Base / Watermark Item' : 'Edit Base Stamp';
    if (hint) hint.innerText = leftEditorMode === 'add'
        ? 'Create a left-side reference row for a missing base stamp or watermark image, choose which fields print, and watch the live album text.'
        : 'Edit stamp details, toggle which fields print on the album page, and preview the exact album text live.';

    const base = leftEditorMode === 'edit'
        ? currentLeft
        : {
            sg_number: '',
            catalog_code: getEffectiveDefaultCatalogCode(),
            year: currentLeft?.year || 0,
            series: currentLeft?.series || '',
            description: '',
            watermark: '',
            design: '',
            engraving: '',
            perforation: '',
            context: '',
            width: '',
            height: '',
            colnect_page_url: '',
            colnect_image_url: '',
            colnect_id: '',
            colnect_name: '',
            colnect_catalog_codes: '',
            colnect_country: '',
            colnect_width: '',
            colnect_height: '',
            colnect_format: '',
            colnect_emission: '',
            colnect_printing: '',
            colnect_paper: '',
            colnect_gum: '',
            colnect_ord_mi: '',
            colnect_ord_sn: '',
            colnect_ord_yt: '',
            colnect_face_value: '',
            colnect_currency: '',
            colnect_ord_sg: '',
            colnect_expiry_date: '',
            colnect_print_run: '',
            colnect_colors: '',
            colnect_parent_item: '',
            colnect_variant: '',
            colnect_overprint_variant: '',
            colnect_score: '',
            colnect_accuracy: '',
            colnect_list: '',
            colnect_quantity: '',
            colnect_condition: '',
            colnect_public_note: '',
            colnect_private_note: '',
            native_style_json: '',
        };

    window.__leftEditorCatalogBase = base;
    const catalogSearchInput = document.getElementById('leftEditorCatalogCodeSearch');
    if (catalogSearchInput) catalogSearchInput.value = '';

    document.getElementById('leftEditorSg').value = base?.sg_number || '';
    setLeftEditorCatalogCodeValue(base?.catalog_code);
    document.getElementById('leftEditorYear').value = Number(base?.year || 0) || '';
    document.getElementById('leftEditorSeries').value = base?.series || '';
    document.getElementById('leftEditorDescription').value = base?.description || '';
    document.getElementById('leftEditorWatermark').value = base?.watermark || '';
    document.getElementById('leftEditorDesign').value = base?.design || '';
    document.getElementById('leftEditorEngraving').value = base?.engraving || '';
    document.getElementById('leftEditorPerforation').value = base?.perforation || '';
    document.getElementById('leftEditorContext').value = base?.context || base?.themes || '';
    document.getElementById('leftEditorWidth').value = base?.width || base?.colnect_width || '';
    document.getElementById('leftEditorHeight').value = base?.height || base?.colnect_height || '';
    document.getElementById('leftEditorColnectPageUrl').value = base?.colnect_page_url || '';
    document.getElementById('leftEditorColnectImageUrl').value = base?.colnect_image_url || '';
    document.getElementById('leftEditorColnectId').value = base?.colnect_id || '';
    document.getElementById('leftEditorColnectName').value = base?.colnect_name || '';
    document.getElementById('leftEditorColnectCatalogCodes').value = base?.colnect_catalog_codes || '';
    document.getElementById('leftEditorColnectCountry').value = base?.colnect_country || '';
    document.getElementById('leftEditorColnectWidth').value = base?.colnect_width || '';
    document.getElementById('leftEditorColnectHeight').value = base?.colnect_height || '';
    document.getElementById('leftEditorColnectFormat').value = base?.colnect_format || '';
    document.getElementById('leftEditorColnectEmission').value = base?.colnect_emission || '';
    document.getElementById('leftEditorColnectPrinting').value = base?.colnect_printing || '';
    document.getElementById('leftEditorColnectPaper').value = base?.colnect_paper || '';
    document.getElementById('leftEditorColnectGum').value = base?.colnect_gum || '';
    document.getElementById('leftEditorColnectOrdMi').value = base?.colnect_ord_mi || '';
    document.getElementById('leftEditorColnectOrdSn').value = base?.colnect_ord_sn || '';
    document.getElementById('leftEditorColnectOrdYt').value = base?.colnect_ord_yt || '';
    document.getElementById('leftEditorColnectFaceValue').value = base?.colnect_face_value || '';
    document.getElementById('leftEditorColnectCurrency').value = base?.colnect_currency || '';
    document.getElementById('leftEditorColnectOrdSg').value = base?.colnect_ord_sg || '';
    document.getElementById('leftEditorColnectExpiryDate').value = base?.colnect_expiry_date || '';
    document.getElementById('leftEditorColnectPrintRun').value = base?.colnect_print_run || '';
    document.getElementById('leftEditorColnectColors').value = base?.colnect_colors || '';
    document.getElementById('leftEditorColnectParentItem').value = base?.colnect_parent_item || '';
    document.getElementById('leftEditorColnectVariant').value = base?.colnect_variant || '';
    document.getElementById('leftEditorColnectOverprintVariant').value = base?.colnect_overprint_variant || '';
    document.getElementById('leftEditorColnectScore').value = base?.colnect_score || '';
    document.getElementById('leftEditorColnectAccuracy').value = base?.colnect_accuracy || '';
    document.getElementById('leftEditorColnectList').value = base?.colnect_list || '';
    document.getElementById('leftEditorColnectQuantity').value = base?.colnect_quantity || '';
    document.getElementById('leftEditorColnectCondition').value = base?.colnect_condition || '';
    document.getElementById('leftEditorColnectPublicNote').value = base?.colnect_public_note || '';
    document.getElementById('leftEditorColnectPrivateNote').value = base?.colnect_private_note || '';

    const keepRadio = document.getElementById('leftModeKeep');
    const currentRadio = document.getElementById('leftModeCurrent');
    const uploadRadio = document.getElementById('leftModeUpload');
    if (leftEditorMode === 'edit') {
        if (keepRadio) keepRadio.checked = true;
    } else if (currentLeft) {
        if (currentRadio) currentRadio.checked = true;
    } else if (uploadRadio) {
        uploadRadio.checked = true;
    }
    const uploadInput = document.getElementById('leftEditorUploadFile');
    if (uploadInput) uploadInput.value = '';
    droppedLeftEditorUploadFile = null;
    const leftDropHint = document.getElementById('leftEditorUploadDropHint');
    if (leftDropHint) leftDropHint.textContent = 'Drop an image file here, or click Choose File above.';
    toggleLeftEditorImageOptions();

    const thumbEl = document.getElementById('leftEditorPreviewThumb');
    if (thumbEl) {
        const thumbSrc = leftEditorMode === 'edit' && currentLeft
            ? (b(currentLeft.image_abs) ? `/image?path=${encodeURIComponent(currentLeft.image_abs)}` : (currentLeft.stampworld_image_url || ''))
            : '';
        if (thumbSrc) {
            thumbEl.src = thumbSrc;
            thumbEl.style.display = 'block';
        } else {
            thumbEl.removeAttribute('src');
            thumbEl.style.display = 'none';
        }
    }

    const parsedStyle = leftEditorMode === 'edit'
        ? parseStampNativeStyle(base?.native_style_json)
        : defaultStampNativeStyle();
    leftEditorFieldVisibility = normalizeLeftEditorFieldVisibility(parsedStyle.field_visibility);
    leftEditorLoadedVisibilityKeys = new Set(Object.keys(leftEditorFieldVisibility));

    const colnectFilter = document.getElementById('leftEditorColnectFilter');
    if (colnectFilter) colnectFilter.value = '';
    const colnectPop = document.getElementById('leftEditorColnectPopulatedOnly');
    if (colnectPop) colnectPop.checked = false;
    filterLeftEditorColnectFields();

    updateLeftEditorApplySeriesBtnState();
    const saveBtn = document.getElementById('leftEditorSaveBtn');
    if (saveBtn) {
        saveBtn.textContent = leftEditorMode === 'add' ? 'Add Stamp' : 'Save Stamp';
    }

    switchLeftEditorTab('base');
    syncLeftEditorVisibilityCheckboxes();
    setLeftEditorStatus('Ready');
    document.getElementById('leftEditorBackdrop').style.display = 'flex';
    refreshLeftEditorLivePreview();
}

function closeLeftEditor() {
    if (leftEditorPreviewTimer) {
        clearTimeout(leftEditorPreviewTimer);
        leftEditorPreviewTimer = null;
    }
    const backdrop = document.getElementById('leftEditorBackdrop');
    if (backdrop) backdrop.style.display = 'none';
}

async function applyLeftEditorFieldVisibilityToSeries() {
    if (leftEditorMode !== 'edit') return;
    const currentLeft = left[leftIdx];
    if (!currentLeft) {
        setLeftEditorStatus('No current stamp selected.', 'error');
        return;
    }
    if (!String(currentLeft.series || '').trim()) {
        setLeftEditorStatus('Cannot apply print toggles to series: this stamp has no series name.', 'error');
        return;
    }
    if (hasUnsavedLeftEditorSeriesOrYear(currentLeft)) {
        setLeftEditorStatus('Save your Series or Year edits before applying print toggles to the series.', 'error');
        return;
    }
    pruneRedundantLeftEditorVisibilityOverrides();
    setLeftEditorStatus('Applying print toggles to entire series…');
    try {
        const response = await fetch('/save-stamp-field-visibility', {
            method: 'POST',
            headers: { 'Content-Type': 'application/json' },
            body: JSON.stringify({
                rowid: Number(currentLeft.rowid),
                field_visibility: { ...leftEditorFieldVisibility },
                apply_to_series: true,
            }),
        });
        const payload = await response.json();
        if (!payload?.ok) {
            setLeftEditorStatus(payload?.message || 'Failed to apply print toggles to series.', 'error');
            if (payload?.upgrade_required) {
                alert(payload.message || 'Database upgrade required to save per-stamp print toggles.');
            }
            return;
        }
        const styleMap = new Map(
            Array.isArray(payload.updated_styles)
                ? payload.updated_styles.map(pair => [Number(pair[0]), String(pair[1] || '')])
                : []
        );
        for (const item of left) {
            const rid = Number(item.rowid);
            if (styleMap.has(rid)) {
                item.native_style_json = styleMap.get(rid);
            }
        }
        leftEditorLoadedVisibilityKeys = new Set(Object.keys(leftEditorFieldVisibility));
        syncLeftEditorVisibilityCheckboxes();
        const msg = payload.message || `Applied print toggles to ${payload.updated_count || 0} stamp(s) in series.`;
        setLeftEditorStatus(msg, 'ok');
        const statusBanner = document.getElementById('status');
        if (statusBanner) statusBanner.innerText = msg;
        render();
        refreshLeftEditorLivePreview();
    } catch (error) {
        setLeftEditorStatus(`Failed to apply print toggles: ${String(error)}`, 'error');
    }
}

async function submitLeftEditor() {
    const sgNumber = document.getElementById('leftEditorSg')?.value || '';
    if (!sgNumber.trim()) {
        alert('Enter a catalog number / reference code before saving.');
        switchLeftEditorTab('base');
        return;
    }

    const yearValue = Number(document.getElementById('leftEditorYear')?.value || 0);
    const mode = getSelectedLeftImageMode();
    let uploadDataUrl = null;
    let uploadFilename = null;
    if (mode === 'upload') {
        const file = document.getElementById('leftEditorUploadFile')?.files?.[0] || droppedLeftEditorUploadFile;
        if (!file) {
            alert('Choose an image file to upload.');
            switchLeftEditorTab('image');
            return;
        }
        try {
            uploadDataUrl = await fileToDataUrl(file);
            uploadFilename = file.name || null;
        } catch (error) {
            alert(String(error));
            return;
        }
    }

    pruneRedundantLeftEditorVisibilityOverrides();
    setLeftEditorStatus('Saving stamp…');

    const body = {
        sg_number: sgNumber,
        catalog_code: getLeftEditorCatalogCodeValue(),
        year: Number.isFinite(yearValue) ? yearValue : 0,
        series: document.getElementById('leftEditorSeries')?.value || '',
        description: document.getElementById('leftEditorDescription')?.value || '',
        watermark: document.getElementById('leftEditorWatermark')?.value || '',
        design: document.getElementById('leftEditorDesign')?.value || '',
        engraving: document.getElementById('leftEditorEngraving')?.value || '',
        perforation: document.getElementById('leftEditorPerforation')?.value || '',
        context: document.getElementById('leftEditorContext')?.value || '',
        width: document.getElementById('leftEditorWidth')?.value || '',
        height: document.getElementById('leftEditorHeight')?.value || '',
        colnect_page_url: document.getElementById('leftEditorColnectPageUrl')?.value || '',
        colnect_image_url: document.getElementById('leftEditorColnectImageUrl')?.value || '',
        colnect_id: document.getElementById('leftEditorColnectId')?.value || '',
        colnect_name: document.getElementById('leftEditorColnectName')?.value || '',
        colnect_catalog_codes: document.getElementById('leftEditorColnectCatalogCodes')?.value || '',
        colnect_country: document.getElementById('leftEditorColnectCountry')?.value || '',
        colnect_width: document.getElementById('leftEditorColnectWidth')?.value || '',
        colnect_height: document.getElementById('leftEditorColnectHeight')?.value || '',
        colnect_format: document.getElementById('leftEditorColnectFormat')?.value || '',
        colnect_emission: document.getElementById('leftEditorColnectEmission')?.value || '',
        colnect_printing: document.getElementById('leftEditorColnectPrinting')?.value || '',
        colnect_paper: document.getElementById('leftEditorColnectPaper')?.value || '',
        colnect_gum: document.getElementById('leftEditorColnectGum')?.value || '',
        colnect_ord_mi: document.getElementById('leftEditorColnectOrdMi')?.value || '',
        colnect_ord_sn: document.getElementById('leftEditorColnectOrdSn')?.value || '',
        colnect_ord_yt: document.getElementById('leftEditorColnectOrdYt')?.value || '',
        colnect_face_value: document.getElementById('leftEditorColnectFaceValue')?.value || '',
        colnect_currency: document.getElementById('leftEditorColnectCurrency')?.value || '',
        colnect_ord_sg: document.getElementById('leftEditorColnectOrdSg')?.value || '',
        colnect_expiry_date: document.getElementById('leftEditorColnectExpiryDate')?.value || '',
        colnect_print_run: document.getElementById('leftEditorColnectPrintRun')?.value || '',
        colnect_colors: document.getElementById('leftEditorColnectColors')?.value || '',
        colnect_parent_item: document.getElementById('leftEditorColnectParentItem')?.value || '',
        colnect_variant: document.getElementById('leftEditorColnectVariant')?.value || '',
        colnect_overprint_variant: document.getElementById('leftEditorColnectOverprintVariant')?.value || '',
        colnect_score: document.getElementById('leftEditorColnectScore')?.value || '',
        colnect_accuracy: document.getElementById('leftEditorColnectAccuracy')?.value || '',
        colnect_list: document.getElementById('leftEditorColnectList')?.value || '',
        colnect_quantity: document.getElementById('leftEditorColnectQuantity')?.value || '',
        colnect_condition: document.getElementById('leftEditorColnectCondition')?.value || '',
        colnect_public_note: document.getElementById('leftEditorColnectPublicNote')?.value || '',
        colnect_private_note: document.getElementById('leftEditorColnectPrivateNote')?.value || '',
        image_mode: mode,
        upload_data_url: uploadDataUrl,
        upload_filename: uploadFilename,
        field_visibility: { ...leftEditorFieldVisibility },
    };

    let endpoint = '/save-left-stamp';
    if (leftEditorMode === 'edit') {
        const currentLeft = left[leftIdx];
        if (!currentLeft) {
            alert('No current left stamp to edit.');
            return;
        }
        body.rowid = Number(currentLeft.rowid);
    } else {
        endpoint = '/add-left-stamp';
        body.source_rowid = leftEditorSourceRowid;
    }

    const response = await fetch(endpoint, {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify(body)
    });
    const payload = await response.json();
    if (!payload.ok) {
        setLeftEditorStatus(payload.message || 'Left-side save failed', 'error');
        alert(payload.message || 'Left-side save failed');
        return;
    }

    const updatedLeft = payload.updated_left || payload.added_left || null;
    if (updatedLeft) upsertLeftRow(updatedLeft);
    closeLeftEditor();
    document.getElementById('status').innerText = payload.message || 'Left-side item saved';
    render();
    await reviewPdfFilters.refresh();
}
