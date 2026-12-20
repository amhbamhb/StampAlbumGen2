const payload = {json};
let left = payload.left || [];
let rightAll = payload.right || [];
const reviewColnectDir = String(payload.colnect_dir || '');
let reviewColnectFileCount = Number(payload.colnect_file_count || 0);
const showImagelessLeftRowsDefault = payload.show_imageless_left_rows === true;
const configDefaultCatalogCode = String(payload.default_catalog_code || '').toLowerCase();
const configDefaultSortMode = String(payload.default_sort_mode || 'year_series_date_catalog').toLowerCase();
const reviewCountryName = String(payload.album_name || '').trim();
const stampworldCountryUrl = new StampWorldCountryUrl(() => reviewCountryName);
const reviewPdfFilters = new ReviewPdfFilters(reviewCountryName || 'default');
const countryCatalogStorageKey = 'reviewui.defaultCatalog.' + String(payload.album_name || 'default');
const stampWorldYearsStorageKey = 'reviewui.stampWorldYears.' + String(payload.album_name || 'default');
const pdfYearsStorageKey = 'reviewui.pdfYears.' + String(payload.album_name || 'default');
const sortModeDefaultStorageKey = 'reviewui.defaultSortMode.' + String(payload.album_name || 'default');
const pdfSortModeDefaultStorageKey = 'reviewui.defaultPdfSortMode.' + String(payload.album_name || 'default');
let countryDefaultCatalogCode = '';
let leftIdx = 0;
let leftImageCacheBust = 0;
let rightIdxByLeft = {};
let assignedByLeft = {}; // left_rowid -> colnect_id
let selectedCatalogCodeByLeft = {}; // left_rowid -> chosen code
let selectedCatalogTypeByLeft = {}; // left_rowid -> chosen catalog family
let deletedCandidatesStack = []; // stack entries: candidate + removedAssignments
let guideDismissed = false;
let resolvingRightImageById = {};
let resolvedRightImageById = {};
let leftEditorMode = 'edit';
let leftEditorSourceRowid = null;
let sortModeDefault = normalizeSortMode(configDefaultSortMode);
let pdfSortModeDefault = normalizeSortMode(configDefaultSortMode);
let sortMode = sortModeDefault;
let pdfSortMode = pdfSortModeDefault;
let leftSearchMatches = [];
let leftSearchMatchPos = -1;
let leftSearchQuery = '';
let rightSearchQuery = '';
let opBusyDotsTimer = null;

const runtimeLogCompareVisibleStorageKey = 'reviewui.compare.showRuntimeLog';
const reviewPdfAlwaysOpenStorageKey = 'reviewui.pdf.always_open';
const backendHealthComparePollMs = 15000;
const backendHealthCompareFailureThreshold = 2;
let reviewLastGeneratedPdfPath = '';
let reviewStampWorldRunPollTimer = null;
let reviewStampWorldLastStatusMessage = '';
let reviewStampWorldPollCount = 0;
let reviewStampWorldRunRequested = false;
let reviewStampWorldPollFailureCount = 0;
let reviewStampWorldStatusSyncInFlight = false;
let allowUnloadWithoutPrompt = false;

function hasPendingAssignments() {
    return Object.keys(assignedByLeft || {}).length > 0;
}

async function fetchJsonNoStoreWithTimeout(url, timeoutMs) {
    const controller = new AbortController();
    const timer = setTimeout(() => controller.abort(), timeoutMs);
    const sep = url.includes('?') ? '&' : '?';
    const cacheBustedUrl = `${url}${sep}_ts=${Date.now()}`;
    try {
        const r = await fetch(cacheBustedUrl, { cache: 'no-store', signal: controller.signal });
        const j = await r.json();
        return { r, j };
    } finally {
        clearTimeout(timer);
    }
}

const currentReviewCountryEls = document.querySelectorAll('.currentReviewCountry');
currentReviewCountryEls.forEach((element) => {
    element.textContent = reviewCountryName || 'Unknown';
});
const currentReviewSessionCountryEl = document.getElementById('currentReviewSessionCountry');
if (currentReviewSessionCountryEl) currentReviewSessionCountryEl.textContent = reviewCountryName || 'Unknown';
const reviewSwRunCountryEl = document.getElementById('reviewSwRunCountry');
if (reviewSwRunCountryEl) reviewSwRunCountryEl.textContent = reviewCountryName || 'this country';
window.__returnToStartInFlight = false;
const reviewPdfLastPathStorageKey = 'reviewui.pdf.last_path.' + String(payload.album_name || 'default');
const reviewPdfLastStatusStorageKey = 'reviewui.pdf.last_status.' + String(payload.album_name || 'default');

function persistPdfUiState(statusText, tone) {
    try {
        localStorage.setItem(reviewPdfLastPathStorageKey, String(reviewLastGeneratedPdfPath || ''));
        localStorage.setItem(reviewPdfLastStatusStorageKey, JSON.stringify({
            text: String(statusText || ''),
            tone: String(tone || '')
        }));
    } catch (_) {}
}

function restorePdfUiState() {
    const statusEl = document.getElementById('pdfStatus');
    if (!statusEl) return;
    try {
        reviewLastGeneratedPdfPath = String(localStorage.getItem(reviewPdfLastPathStorageKey) || '');
    } catch (_) {
        reviewLastGeneratedPdfPath = '';
    }
    updatePdfPreviewControls();
    try {
        const raw = localStorage.getItem(reviewPdfLastStatusStorageKey);
        if (!raw) return;
        const parsed = JSON.parse(raw);
        const text = String(parsed?.text || '').trim();
        const tone = String(parsed?.tone || '').trim();
        if (!text) return;
        statusEl.classList.remove('pdfStatusDone', 'pdfStatusFail');
        if (tone === 'done') statusEl.classList.add('pdfStatusDone');
        if (tone === 'fail') statusEl.classList.add('pdfStatusFail');
        statusEl.innerText = text;
    } catch (_) {}
}

function updatePdfPreviewControls() {
    const previewBtn = document.getElementById('reviewPdfPreviewBtn');
    if (!previewBtn) return;
    const hasPdf = !!String(reviewLastGeneratedPdfPath || '').trim();
    previewBtn.disabled = !hasPdf;
}

function togglePdfAlwaysOpenPreference() {
    const cb = document.getElementById('reviewPdfAlwaysShow');
    if (!cb) return;
    try {
        localStorage.setItem(reviewPdfAlwaysOpenStorageKey, cb.checked ? '1' : '0');
    } catch (_) {}
}

async function previewLastPdfReview() {
    const statusEl = document.getElementById('pdfStatus');
    const spinnerEl = document.getElementById('pdfStatusSpinner');
    const path = String(reviewLastGeneratedPdfPath || '').trim();
    if (!path) {
        if (statusEl) {
            statusEl.classList.remove('pdfStatusDone');
            statusEl.classList.add('pdfStatusFail');
            statusEl.innerText = 'No generated PDF found yet. Generate PDF first.';
        }
        return;
    }

    if (statusEl) {
        statusEl.classList.remove('pdfStatusDone', 'pdfStatusFail');
        statusEl.innerText = 'Opening PDF preview...';
    }
    if (spinnerEl) spinnerEl.style.display = 'inline-block';

    try {
        const r = await fetch('/open-local-path', {
            method: 'POST',
            headers: { 'Content-Type': 'application/json' },
            body: JSON.stringify({ path })
        });
        const j = await r.json();
        if (j.ok) {
            if (statusEl) {
                statusEl.classList.remove('pdfStatusFail');
                statusEl.classList.add('pdfStatusDone');
                statusEl.innerText = j.message || 'Opened PDF preview.';
            }
        } else {
            if (statusEl) {
                statusEl.classList.remove('pdfStatusDone');
                statusEl.classList.add('pdfStatusFail');
                statusEl.innerText = j.message || 'Failed to open PDF preview.';
            }
        }
    } catch (e) {
        if (statusEl) {
            statusEl.classList.remove('pdfStatusDone');
            statusEl.classList.add('pdfStatusFail');
            statusEl.innerText = 'Failed to open PDF preview: ' + e;
        }
    } finally {
        if (spinnerEl) spinnerEl.style.display = 'none';
    }
}

function setMainStatus(message) {
    const statusEl = document.getElementById('status');
    if (statusEl) statusEl.innerText = message;
}

function logRuntimeCompare(message) {
    const box = document.getElementById('runtimeLogCompare');
    if (!box) return;
    const line = `[Review StampWorld] ${String(message || '')}`;
    const atBottom = (box.scrollTop + box.clientHeight + 20) >= box.scrollHeight;
    if (box.value && !box.value.endsWith('\n')) box.value += '\n';
    box.value += line;
    if (atBottom) box.scrollTop = box.scrollHeight;
}

function emitReviewClientLog(message) {
    const text = String(message || '').trim();
    if (!text) return;
    fetch('/api/review-client-log', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ message: text, ts: Date.now() }),
        keepalive: true
    }).catch(() => {});
}

function setMatchStatus(message) {
    const matchEl = document.getElementById('matchActionStatus');
    if (matchEl) matchEl.innerText = message;
    setMainStatus(message);
}

function setConfigStatus(message) {
    const configEl = document.getElementById('configStatus');
    if (configEl) configEl.innerText = message;
    setMainStatus(message);
}

window.setConfigStatus = setConfigStatus;

window.addEventListener('beforeunload', (event) => {
    if (allowUnloadWithoutPrompt || !hasPendingAssignments()) return;
    event.preventDefault();
    event.returnValue = 'You have staged assignments that are not yet saved to the database. Click "Apply Matches To DB" before refreshing or closing this page.';
});

function reloadCurrentPageCompare() {
    allowUnloadWithoutPrompt = true;
    window.location.reload();
}

const compareCopyAlertCfg = {
    dialogId: 'copyAlertDialogCompare',
    titleId: 'copyAlertTitleCompare',
    textId: 'copyAlertTextCompare',
    copyBtnId: 'copyAlertCopyBtnCompare',
    closeBtnId: 'copyAlertCloseBtnCompare',
    copyBtnClass: 'btn-refresh',
    closeBtnClass: 'btn-subtle'
};
const compareHealthMonitor = createBackendHealthMonitor({
    bannerId: 'reconnectBannerCompare',
    titleId: 'reconnectBannerCompareTitle',
    textId: 'reconnectBannerCompareText',
    metaId: 'reconnectBannerCompareMeta',
    pollMs: backendHealthComparePollMs,
    failureThreshold: backendHealthCompareFailureThreshold,
    defaultMessage: '{backend_not_responding_message}',
    shouldSkip: () => window.__reviewPdfRequestInFlight === true,
    resetFailuresOnSkip: true,
    onRecoveredReload: () => {
        allowUnloadWithoutPrompt = true;
        window.location.reload();
    }
});
const compareRuntimeLog = createRuntimeLogController({
    checkboxId: 'showRuntimeLogCompare',
    bodyId: 'runtimeLogCompareBody',
    textareaId: 'runtimeLogCompare',
    storageKey: runtimeLogCompareVisibleStorageKey,
    statusId: 'status',
    shouldSkip: () => window.__reviewPdfRequestInFlight === true,
    onAfterRefresh: async () => {
        if ((reviewStampWorldRunRequested || reviewStampWorldRunPollTimer) && !reviewStampWorldStatusSyncInFlight) {
            reviewStampWorldStatusSyncInFlight = true;
            try {
                await pollReviewStampWorldStatus();
            } finally {
                reviewStampWorldStatusSyncInFlight = false;
            }
        }
    }
});

function setReconnectBannerCompare(visible, title, text, recovered) {
    compareHealthMonitor.setBanner(visible, title, text, recovered);
}

async function fetchBackendHealthCompare() {
    return reviewFetchBackendHealth(4000);
}

async function checkBackendHealthCompare() {
    return compareHealthMonitor.check();
}

function startBackendHealthPollingCompare() {
    compareHealthMonitor.start();
}

function retryBackendHealthCheckCompare() {
    compareHealthMonitor.retry();
}

function isRuntimeLogVisibleCompare() {
    return compareRuntimeLog.isVisible();
}

function applyRuntimeLogVisibilityCompare() {
    compareRuntimeLog.applyVisibility();
}

function toggleRuntimeLogVisibilityCompare() {
    compareRuntimeLog.toggle();
}

function copyTextToClipboardCompare(text) {
    return copyTextToClipboard(text);
}

function ensureCopyableAlertDialogCompare() {
    reviewEnsureCopyableAlertDialog(compareCopyAlertCfg);
}

function showCopyableAlertCompare(message, title) {
    reviewShowCopyableAlert(compareCopyAlertCfg, message, title);
}

window.alert = function(message) {
    showCopyableAlertCompare(message, 'Message');
};

async function refreshRuntimeLogCompare() {
    return compareRuntimeLog.refresh();
}

function startRuntimeLogPollingCompare() {
    compareRuntimeLog.start();
}

async function copyRuntimeLogCompare() {
    return compareRuntimeLog.copy();
}

function setOperationBusy(active, message) {
    const backdrop = document.getElementById('opBusyBackdrop');
    const text = document.getElementById('opBusyText');
    const dots = document.getElementById('opBusyDots');
    if (!backdrop || !text || !dots) return;

    if (!active) {
        backdrop.style.display = 'none';
        if (opBusyDotsTimer) {
            clearInterval(opBusyDotsTimer);
            opBusyDotsTimer = null;
        }
        dots.innerText = '';
        return;
    }

    text.innerText = message || 'Please wait...';
    backdrop.style.display = 'flex';
    if (!opBusyDotsTimer) {
        let idx = 0;
        const frames = ['', '.', '..', '...'];
        opBusyDotsTimer = setInterval(() => {
            idx = (idx + 1) % frames.length;
            dots.innerText = frames[idx];
        }, 260);
    }
}

function setBusy(active, message) {
    setOperationBusy(active, message);
}

async function navigateWithFade(url) {
    try {
        if (document.body) document.body.classList.add('pageLeaving');
        await new Promise(resolve => setTimeout(resolve, 140));
    } catch (_) {}
    window.location.href = url;
}

async function waitForBootstrapReady(maxAttempts, delayMs) {
    for (let i = 0; i < maxAttempts; i++) {
        const controller = new AbortController();
        const timer = setTimeout(() => controller.abort(), Math.max(350, delayMs));
        try {
            const res = await fetch('/bootstrap-state', {
                cache: 'no-store',
                signal: controller.signal,
            });
            if (res.ok) return true;
        } catch (_) {
            // Ignore transient network errors while the server switches modes.
        } finally {
            clearTimeout(timer);
        }
        await new Promise(resolve => setTimeout(resolve, delayMs));
    }
    return false;
}

function removeCandidateFromUi(colnectId) {
    if (!colnectId) return;
    rightAll = rightAll.filter(c => c.colnect_id !== colnectId);
    Object.keys(assignedByLeft).forEach(k => {
        if (assignedByLeft[k] === colnectId) delete assignedByLeft[k];
    });
    Object.keys(selectedCatalogCodeByLeft).forEach(k => {
        if (!assignedByLeft[k]) delete selectedCatalogCodeByLeft[k];
    });
    Object.keys(selectedCatalogTypeByLeft).forEach(k => {
        if (!assignedByLeft[k]) delete selectedCatalogTypeByLeft[k];
    });
    for (const key of Object.keys(rightIdxByLeft)) {
        rightIdxByLeft[key] = 0;
    }
    for (let i = deletedCandidatesStack.length - 1; i >= 0; i -= 1) {
        if (deletedCandidatesStack[i]?.candidate?.colnect_id === colnectId) {
            deletedCandidatesStack.splice(i, 1);
        }
    }
}

function pruneAssignmentsToExistingCandidates() {
    const valid = new Set((rightAll || []).map(c => c.colnect_id));
    Object.keys(assignedByLeft).forEach(k => {
        if (!valid.has(assignedByLeft[k])) delete assignedByLeft[k];
    });
    Object.keys(selectedCatalogCodeByLeft).forEach(k => {
        if (!assignedByLeft[k]) delete selectedCatalogCodeByLeft[k];
    });
    Object.keys(selectedCatalogTypeByLeft).forEach(k => {
        if (!assignedByLeft[k]) delete selectedCatalogTypeByLeft[k];
    });
}

async function reloadLeftRowsFromServer(preferredRowid = null) {
    try {
        const checkbox = document.getElementById('f_show_imageless_left');
        const showNoImage = checkbox ? checkbox.checked : showImagelessLeftRowsDefault;
        const url = `/api/fresh-left?show_no_image=${showNoImage ? '1' : '0'}&_ts=${Date.now()}`;
        const res = await fetch(url, { cache: 'no-store' });
        if (!res.ok) {
            logRuntimeCompare(`Failed to reload left rows: HTTP ${res.status}`);
            return false;
        }
        const freshLeft = await res.json();
        if (Array.isArray(freshLeft)) {
            const hadNoRows = left.length === 0;
            const currentRowid = preferredRowid || left[leftIdx]?.rowid;
            left = freshLeft;
            leftImageCacheBust = Date.now();
            lastRenderedLeftPanelHtml = null;
            lastRenderedLeftActionBannerHtml = null;
            if (hadNoRows) leftIdx = 0;
            sortLeftRows(currentRowid);
            render();
            logRuntimeCompare(`Reloaded ${left.length} left rows from server`);
            await reviewPdfFilters.refresh();
            return true;
        }
    } catch (e) {
        logRuntimeCompare('Failed to reload left rows from server: ' + e);
    }
    return false;
}

async function refreshRightCandidatesRealtime(restoredColnectId = null) {
    try {
        const cr = await fetch('/api/fresh-candidates', { cache: 'no-store' });
        const freshRight = await cr.json();
        if (!Array.isArray(freshRight)) return false;
        rightAll = freshRight;
        pruneAssignmentsToExistingCandidates();
        for (const key of Object.keys(rightIdxByLeft)) {
            const idx = Number(rightIdxByLeft[key] || 0);
            if (!Number.isFinite(idx) || idx < 0 || idx >= rightAll.length) rightIdxByLeft[key] = 0;
        }
        if (restoredColnectId && !rightAll.some(c => c.colnect_id === restoredColnectId)) {
            setMatchStatus('Updated, but restored candidate is filtered out or unavailable right now.');
        }
        render();
        await reviewPdfFilters.refresh();
        return true;
    } catch (_) {
        return false;
    }
}
const rowOddColor = (payload.odd_row_color || '').trim() || '#ffffff';
const rowEvenColor = (payload.even_row_color || '').trim() || '#e6eef4';
const firstColumnColor = (payload.first_column_color || '').trim() || '#f2f6fb';
const secondColumnColor = (payload.second_column_color || '').trim() || '#ffffff';
const checkboxDefaults = {
  f_series: payload.series_default_checked !== false,
  f_description: payload.description_default_checked !== false,
  f_watermark: payload.watermark_default_checked !== false,
  f_design: payload.design_default_checked !== false,
  f_engraving: payload.engraving_default_checked !== false,
  f_perforation: payload.perforation_default_checked !== false,
  f_context: payload.context_default_checked !== false,
  f_links: payload.colnect_links_default_checked !== false,
  f_image_url: payload.colnect_image_url_default_checked !== false,
  f_colnect_meta: payload.colnect_metadata_default_checked !== false,
  f_replace_sg: payload.replace_sg_number_default_checked !== false,
  f_right_unmatched_only: payload.right_unmatched_only_default_checked !== false
};
const pdfGenerationDefaults = {
    enabledByDefault: payload.albumeasy_auto_generate_pdf_default !== false,
    cliConfigured: payload.albumeasy_cli_configured !== false,
    pdfRenderer: String(payload.pdf_renderer || 'native_pdf')
};
// The stylesheet defines defaults on body, so set the configured values on
// body as well; setting them only on html would be shadowed by body values.
const reviewColorRoot = document.body || document.documentElement;
reviewColorRoot.style.setProperty('--row-odd-bg', rowOddColor);
reviewColorRoot.style.setProperty('--row-even-bg', rowEvenColor);
reviewColorRoot.style.setProperty('--column-first-bg', firstColumnColor);
reviewColorRoot.style.setProperty('--column-second-bg', secondColumnColor);

function b(v) { return !!v && String(v).trim().length > 0; }
function fmt(v) { return b(v) ? String(v) : '(no info)'; }
function html(v) {
  return String(v)
    .replace(/&/g, '&amp;')
    .replace(/</g, '&lt;')
    .replace(/>/g, '&gt;')
    .replace(/"/g, '&quot;')
    .replace(/'/g, '&#39;');
}
function safeCssColor(raw) {
  const val = String(raw || '').trim();
  return /^(#[0-9a-f]{3}|#[0-9a-f]{6}|#[0-9a-f]{8}|[a-z]{1,32})$/i.test(val) ? val : '';
}
function safeImageSrc(raw) {
  const val = String(raw || '').trim();
  if (!val) return '';
  if (val.startsWith('/') && !val.startsWith('//')) return val;
  if (/^(https?:\/\/|data:image\/)/i.test(val)) return val;
  return '';
}
function row(k, v) {
    const val = fmt(v);
    const strVal = String(val).trim();
    if (strVal.startsWith('http://') || strVal.startsWith('https://')) {
        return `<tr><td class='k'>${html(k)}</td><td class='v'><a href="${html(strVal)}" target="_blank" rel="noopener noreferrer">${html(strVal)}</a></td></tr>`;
    }
    return `<tr><td class='k'>${html(k)}</td><td class='v'>${html(val)}</td></tr>`;
}
function allDbRows(fields) {
    if (!Array.isArray(fields) || !fields.length) return row('DB Fields', '(no fields)');
    return fields.map(f => row(`DB:${f.key || ''}`, f.value || '')).join('');
}
function toggleImagelessLeftRows() {
    const checkbox = document.getElementById('f_show_imageless_left');
    const url = new URL(window.location.href);
    if (checkbox?.checked) {
        url.searchParams.set('show_no_image', '1');
    } else {
        url.searchParams.set('show_no_image', '0');
    }
    window.location.href = url.pathname + url.search;
}

function parseConfiguredCatalogFamilyOptions(entries) {
    const parsed = [];
    for (const raw of (Array.isArray(entries) ? entries : [])) {
        const line = String(raw || '').trim();
        if (!line) continue;
        const parts = line.split('|').map(v => String(v || '').trim());
        if (!parts[0] || !parts[1]) continue;
        const code = parts[0].toLowerCase();
        const label = parts[1];
        const count = parts[2] ? Number(String(parts[2]).replaceAll(',', '')) : 0;
        parsed.push({ code, label, count: Number.isFinite(count) ? count : 0 });
    }
    return parsed;
}

// Canonical 68-entry catalog family registry is built and popularity-sorted in Rust
// (src/catalog.rs::build_catalog_family_registry) and shipped in payload.catalog_family_registry.
const reviewCatalogFamilies = (() => {
    if (Array.isArray(payload.catalog_family_registry) && payload.catalog_family_registry.length > 0) {
        return payload.catalog_family_registry
            .map(item => ({
                code: String(item?.code || '').trim().toLowerCase(),
                label: String(item?.label || '').trim(),
                count: Number(item?.count || 0),
            }))
            .filter(item => item.code && item.label);
    }
    return parseConfiguredCatalogFamilyOptions(payload.catalog_family_options).sort((a, b) => {
        const ac = Number(a?.count || 0);
        const bc = Number(b?.count || 0);
        if (bc !== ac) return bc - ac;
        return String(a?.label || '').localeCompare(String(b?.label || ''));
    });
})();
const reviewCatalogFamilyByCode = (() => {
    const m = new Map();
    for (const item of reviewCatalogFamilies) m.set(item.code, item);
    return m;
})();
const reviewCatalogKnownCodes = new Set(reviewCatalogFamilies.map(v => v.code));

function catalogDisplayName(code) {
    const c = String(code || '').trim().toLowerCase();
    const known = reviewCatalogFamilyByCode.get(c);
    if (known && known.label) return known.label;
    return c ? c.toUpperCase() : 'Catalog';
}

function normalizeCatalogCodeForUi(code) {
    const c = String(code || '').trim().toLowerCase();
    if (c === 'stampworld') return 'sw';
    if (c === 'stanleygibbons' || c === 'stanley_gibbons') return 'sg';
    // Colnect stores "pol" for the Polish Fischer catalog; "fischer" is an alias
    if (c === 'fischer') return 'pol';
    // Colnect stores "nor"; "norgeskatalogen" is the long-form alias
    if (c === 'norgeskatalogen') return 'nor';
    // Colnect stores "zum"; "zumstein" is the long-form alias
    if (c === 'zumstein') return 'zum';
    return c;
}

const serverInferredInitialCatalogCode = normalizeCatalogCodeForUi(payload.inferred_initial_catalog_code);

function inferInitialCatalogCodeFromLeftRows() {
    if (left === payload.left && serverInferredInitialCatalogCode) {
        return serverInferredInitialCatalogCode;
    }
    if (!Array.isArray(left) || left.length === 0) return '';

    const counts = new Map();
    const bump = (code) => {
        const c = normalizeCatalogCodeForUi(code);
        if (!c) return;
        counts.set(c, (counts.get(c) || 0) + 1);
    };

    for (const item of left) {
        const explicit = normalizeCatalogCodeForUi(item?.catalog_code);
        if (explicit) {
            bump(explicit);
            continue;
        }
        if (String(item?.stampworld_image_url || '').trim()) {
            bump('sw');
        }
    }

    if (!counts.size) return '';
    let bestCode = '';
    let bestCount = -1;
    for (const [code, count] of counts.entries()) {
        if (count > bestCount) {
            bestCount = count;
            bestCode = code;
        }
    }
    return bestCode;
}

function getEffectiveDefaultCatalogCode() {
    return normalizeCatalogCodeForUi(countryDefaultCatalogCode)
        || normalizeCatalogCodeForUi(configDefaultCatalogCode)
        || inferInitialCatalogCodeFromLeftRows()
        || 'sg';
}

function changeCountryDefaultCatalog() {
    const sel = document.getElementById('defaultCatalogSelect');
    if (!sel) return;
    countryDefaultCatalogCode = normalizeCatalogCodeForUi(sel.value) || getEffectiveDefaultCatalogCode();
    try {
        localStorage.setItem(countryCatalogStorageKey, countryDefaultCatalogCode);
    } catch (_) {}
    render();
}

async function saveCatalogDefaultToConfig() {
    const sel = document.getElementById('defaultCatalogSelect');
    const code = normalizeCatalogCodeForUi(sel?.value) || '';
    if (!code) {
        alert('Choose a catalog first.');
        return;
    }

    const targetAlbum = reviewCountryName || 'the current album';
    const ok = confirm(`Update ${targetAlbum}'s config.toml default catalog to '${code}'?\n\nThis writes to the album-local config.toml and changes future saves/exports for this album.`);
    if (!ok) {
        return;
    }

    setConfigStatus('Updating config default catalog...');
    try {
        const r = await fetch('/api/default-catalog-config', {
            method: 'POST',
            headers: { 'Content-Type': 'application/json' },
            body: JSON.stringify({ default_catalog_code: code })
        });
        const j = await r.json();
        if (j.ok) {
            setConfigStatus(j.message || 'Config default updated');
            alert(j.message || 'Config updated.');
        } else {
            setConfigStatus('Config update failed');
            alert(j.message || 'Failed to update config default.');
        }
    } catch (e) {
        setConfigStatus('Config update error');
        alert('Config update error: ' + e);
    }
}
function normalizeCatalogNumber(v) {
    let s = String(v || '').trim();
    if (!s) return '';
    const colonIdx = s.indexOf(':');
    if (colonIdx >= 0) s = s.slice(colonIdx + 1).trim();
    // Match 2-3 letter country prefixes like "NO 1" / "CA. 454".
    const m = s.match(/^([A-Za-z]{2,3})\.?\s+(.+)$/);
    if (m && m[2]) return String(m[2]).trim();
    return s;
}

function parseCatalogCodePairs(raw) {
    const text = String(raw || '');
    if (!text.trim()) return [];
    const parts = text.split(/[|,]/);
    const out = [];
    for (const part of parts) {
        const trimmed = String(part || '').trim();
        if (!trimmed) continue;
        const idx = trimmed.indexOf(':');
        if (idx <= 0) continue;
        const catalogType = String(trimmed.slice(0, idx)).trim().toLowerCase();
        const code = String(trimmed.slice(idx + 1)).trim();
        if (!catalogType || !code) continue;
        out.push({ catalogType, code });
    }
    return out;
}

function inferCatalogTypeForNumber(rawCatalogCodes, displayedNumber, fallbackCatalogCode) {
    const normalizedDisplay = normalizeCatalogNumber(displayedNumber);
    const pairs = parseCatalogCodePairs(rawCatalogCodes);
    for (const pair of pairs) {
        if (normalizeCatalogNumber(pair.code) === normalizedDisplay) return pair.catalogType;
    }
    return normalizeCatalogCodeForUi(fallbackCatalogCode) || '';
}

function effectiveCatalogCodeForItem(item) {
    const explicit = normalizeCatalogCodeForUi(item?.catalog_code);
    if (explicit) return explicit;
    const inferred = inferCatalogTypeForNumber(
        item?.colnect_catalog_codes,
        item?.sg_number,
        getEffectiveDefaultCatalogCode()
    );
    return inferred || getEffectiveDefaultCatalogCode();
}
function imageBox(src, label, opts) {
  const side = opts && (opts.side === 'left' || opts.side === 'right') ? opts.side : '';
  const validatedSrc = safeImageSrc(src || '');
  const hasImg = b(validatedSrc);
  const safeSrc = html(validatedSrc);
  if (!side) {
    if (hasImg) return `<div class='imgbox'><img src='${safeSrc}' alt='${html(label)}'/></div>`;
    return `<div class='imgbox'><div class='imgph'>${html(label)}<br/>No image available</div></div>`;
  }
  const imgPathAttr = html((opts && opts.imagePath) || '');
  const imgUrlAttr = html((opts && opts.imageUrl) || '');
  const titleAttr = hasImg
    ? 'Drop an image file, drag from another browser tab, or drag from the other panel to replace this image'
    : 'Drop an image file, drag from another browser tab, or click to choose an image';
  const overlayTitle = hasImg ? 'Drop image to replace' : 'Drop image to add';
  if (hasImg) {
    return `<div class='imgbox imgbox-droppable' data-drop-side='${side}' data-has-image='1' title='${titleAttr}'>`
      + `<img src='${safeSrc}' alt='${html(label)}' draggable='true' data-drag-side='${side}' data-image-path='${imgPathAttr}' data-image-url='${imgUrlAttr}'/>`
      + `<button type='button' class='imgbox-hover-pill' data-quick-upload-side='${side}' title='Choose a local image file to replace this image'>Replace Image&#8230;</button>`
      + `<div class='imgbox-drop-overlay'><span>${overlayTitle}</span><small>Local file, browser tab image, or other panel</small></div>`
      + `</div>`;
  }
  return `<div class='imgbox imgbox-droppable' data-drop-side='${side}' data-has-image='0' title='${titleAttr}'>`
    + `<div class='imgph'>${html(label)}<br/>No image available<span class='imgbox-empty-hint'>Drop an image file, drag from a browser tab, or click to browse</span></div>`
    + `<div class='imgbox-drop-overlay'><span>${overlayTitle}</span><small>Local file, browser tab image, or other panel</small></div>`
    + `</div>`;
}

function leftSortKey(item) {
    const year = Number(item?.year || 0);
    const sg = String(item?.sg_number || '');
    return [year, sg.toLowerCase(), Number(item?.rowid || 0)];
}

function sgSortText(item) {
    if (item && typeof item.sort_sg_text === 'string' && item.sort_sg_text.length > 0) {
        return item.sort_sg_text;
    }
    return normalizeCatalogNumber(String(item?.sg_number || '')).toLowerCase();
}

function normalizeSortMode(mode) {
    const m = String(mode || 'year_series_date_catalog').toLowerCase();
    if (m === 'catalog' || m === 'year_catalog' || m === 'series_catalog' || m === 'series_date_catalog' || m === 'year_series_date_catalog' || m === 'rowid' || m === 'colnect_id') return m;
    if (m === 'sg') return 'catalog';
    if (m === 'year_sg') return 'year_catalog';
    if (m === 'series_sg') return 'series_catalog';
    if (m === 'series_date_sg') return 'series_date_catalog';
    return 'year_series_date_catalog';
}

function updateSortDefaultButtons() {
    const configDefault = normalizeSortMode(configDefaultSortMode);
    const sortBtn = document.getElementById('sortModeMakeDefaultBtn');
    if (sortBtn) sortBtn.style.display = (normalizeSortMode(sortMode) !== normalizeSortMode(sortModeDefault)) ? '' : 'none';
    const sortResetBtn = document.getElementById('sortModeResetDefaultBtn');
    if (sortResetBtn) sortResetBtn.style.display = (normalizeSortMode(sortModeDefault) !== configDefault) ? '' : 'none';
    const pdfBtn = document.getElementById('reviewPdfSortModeMakeDefaultBtn');
    if (pdfBtn) pdfBtn.style.display = (normalizeSortMode(pdfSortMode) !== normalizeSortMode(pdfSortModeDefault)) ? '' : 'none';
    const pdfResetBtn = document.getElementById('reviewPdfSortModeResetDefaultBtn');
    if (pdfResetBtn) pdfResetBtn.style.display = (normalizeSortMode(pdfSortModeDefault) !== configDefault) ? '' : 'none';
}

function parseIssueDayValue(value) {
    const text = String(value || '').trim();
    if (!text) return 0;
    const match = text.match(/\d+/);
    return match ? (Number(match[0]) || 0) : 0;
}

function compareIssueDateParts(a, b) {
    const ay = Number(a?.year || 0);
    const by = Number(b?.year || 0);
    if (ay !== by) return ay - by;
    const am = Number(a?.month_num || 0);
    const bm = Number(b?.month_num || 0);
    if (am !== bm) return am - bm;
    const ad = typeof a?.sort_issue_day === 'number' ? a.sort_issue_day : parseIssueDayValue(a?.day);
    const bd = typeof b?.sort_issue_day === 'number' ? b.sort_issue_day : parseIssueDayValue(b?.day);
    if (ad !== bd) return ad - bd;
    return 0;
}

function compareBySortMode(a, b, mode) {
    const m = normalizeSortMode(mode);
    if (m === 'rowid') {
        return Number(a?.rowid || 0) - Number(b?.rowid || 0);
    }
    if (m === 'year_catalog') {
        const ay = Number(a?.year || 0);
        const by = Number(b?.year || 0);
        if (ay !== by) return ay - by;
        const asg = sgSortText(a);
        const bsg = sgSortText(b);
        if (asg !== bsg) return asg.localeCompare(bsg, undefined, { numeric: true, sensitivity: 'base' });
        return Number(a?.rowid || 0) - Number(b?.rowid || 0);
    }
    if (m === 'series_catalog') {
        const aser = String(a?.series || '').toLowerCase();
        const bser = String(b?.series || '').toLowerCase();
        if (aser !== bser) return aser.localeCompare(bser, undefined, { numeric: true, sensitivity: 'base' });
        const asg = sgSortText(a);
        const bsg = sgSortText(b);
        if (asg !== bsg) return asg.localeCompare(bsg, undefined, { numeric: true, sensitivity: 'base' });
        return Number(a?.rowid || 0) - Number(b?.rowid || 0);
    }
    if (m === 'series_date_catalog') {
        const aser = String(a?.series || '').toLowerCase();
        const bser = String(b?.series || '').toLowerCase();
        if (aser !== bser) return aser.localeCompare(bser, undefined, { numeric: true, sensitivity: 'base' });
        const dateCmp = compareIssueDateParts(a, b);
        if (dateCmp !== 0) return dateCmp;
        const asg = sgSortText(a);
        const bsg = sgSortText(b);
        if (asg !== bsg) return asg.localeCompare(bsg, undefined, { numeric: true, sensitivity: 'base' });
        return Number(a?.rowid || 0) - Number(b?.rowid || 0);
    }
    if (m === 'year_series_date_catalog') {
        const ay = Number(a?.year || 0);
        const by = Number(b?.year || 0);
        if (ay !== by) return ay - by;
        const aser = String(a?.series || '').toLowerCase();
        const bser = String(b?.series || '').toLowerCase();
        if (aser !== bser) return aser.localeCompare(bser, undefined, { numeric: true, sensitivity: 'base' });
        const dateCmp = compareIssueDateParts(a, b);
        if (dateCmp !== 0) return dateCmp;
        const asg = sgSortText(a);
        const bsg = sgSortText(b);
        if (asg !== bsg) return asg.localeCompare(bsg, undefined, { numeric: true, sensitivity: 'base' });
        return Number(a?.rowid || 0) - Number(b?.rowid || 0);
    }
    if (m === 'colnect_id') {
        const acid = String(a?.colnect_id || '').toLowerCase();
        const bcid = String(b?.colnect_id || '').toLowerCase();
        if (acid !== bcid) return acid.localeCompare(bcid, undefined, { numeric: true, sensitivity: 'base' });
        return Number(a?.rowid || 0) - Number(b?.rowid || 0);
    }

    const asg = sgSortText(a);
    const bsg = sgSortText(b);
    if (asg !== bsg) return asg.localeCompare(bsg, undefined, { numeric: true, sensitivity: 'base' });
    const ay = Number(a?.year || 0);
    const by = Number(b?.year || 0);
    if (ay !== by) return ay - by;
    return Number(a?.rowid || 0) - Number(b?.rowid || 0);
}

function sortLeftRows(preferredRowid) {
    left.sort((a, b) => compareBySortMode(a, b, sortMode));
    if (!left.length) {
        leftIdx = 0;
        updateLeftSearchMatches(true);
        return;
    }
    const idx = preferredRowid == null ? -1 : left.findIndex(item => String(item.rowid) === String(preferredRowid));
    if (idx >= 0) {
        leftIdx = idx;
    } else if (leftIdx >= left.length) {
        leftIdx = left.length - 1;
    }
    updateLeftSearchMatches(true);
}

function upsertLeftRow(updatedLeft) {
    if (!updatedLeft || updatedLeft.rowid == null) return;
    const idx = left.findIndex(item => String(item.rowid) === String(updatedLeft.rowid));
    if (idx >= 0) left[idx] = updatedLeft;
    else left.push(updatedLeft);
    sortLeftRows(updatedLeft.rowid);
}

function removeLeftRow(rowid) {
    const before = left.length;
    left = left.filter(item => String(item.rowid) !== String(rowid));
    if (left.length !== before) sortLeftRows(null);
}

function setLeftSearchStatus(text) {
    const el = document.getElementById('leftSearchStatus');
    if (el) el.innerText = text;
}

const leftSearchTextCache = new WeakMap();
const rightSearchTextCache = new WeakMap();
let leftSearchDebounceTimer = null;
let rightSearchDebounceTimer = null;
const SEARCH_INPUT_DEBOUNCE_MS = 80;

function invalidateLeftSearchCache(item) {
    if (item && typeof item === 'object') leftSearchTextCache.delete(item);
}

function leftSearchText(item) {
    if (!item || typeof item !== 'object') return '';
    const cached = leftSearchTextCache.get(item);
    if (cached !== undefined) return cached;
    const parts = [
        item.sg_number,
        item.series,
        item.description,
        item.themes,
        item.watermark,
        item.context,
        item.country,
        item.issued_on,
        item.stamp_type,
        item.denomination,
        item.stamp_color,
        item.colnect_id,
        item.colnect_name,
        item.colnect_catalog_codes,
        item.colnect_country,
        item.year,
        item.rowid,
    ];
    const text = parts
        .map(v => String(v || '').toLowerCase())
        .join(' | ');
    leftSearchTextCache.set(item, text);
    return text;
}

function rightSearchText(item) {
    if (!item || typeof item !== 'object') return '';
    const cached = rightSearchTextCache.get(item);
    if (cached !== undefined) return cached;
    const parts = [
        item.colnect_id,
        item.sg_number,
        item.series,
        item.name,
        item.country,
        item.issued_on,
        item.catalog_codes_text,
        item.description,
        item.themes,
        item.watermark,
        item.format,
        item.emission,
        item.printing,
        item.paper,
        item.gum,
        item.context,
        item.year,
    ];
    const text = parts
        .map(v => String(v || '').toLowerCase())
        .join(' | ');
    rightSearchTextCache.set(item, text);
    return text;
}

function setRightSearchStatus(text) {
    const el = document.getElementById('rightSearchStatus');
    if (el) el.innerText = text;
}

function updateRightSearchStatus(precomputedAvail) {
    const l = left[leftIdx];
    if (!l) {
        setRightSearchStatus('Matches: 0/0');
        return;
    }
    const avail = Array.isArray(precomputedAvail) ? precomputedAvail : availableCandidatesForCurrentLeft();
    if (!avail.length) {
        setRightSearchStatus('Matches: 0/0');
        return;
    }
    const key = String(l.rowid);
    if (!(key in rightIdxByLeft) || rightIdxByLeft[key] >= avail.length) rightIdxByLeft[key] = 0;
    setRightSearchStatus(`Matches: ${(rightIdxByLeft[key] || 0) + 1}/${avail.length}`);
}

function applyRightSearchNow() {
    if (rightSearchDebounceTimer) {
        clearTimeout(rightSearchDebounceTimer);
        rightSearchDebounceTimer = null;
    }
    const input = document.getElementById('rightSearchInput');
    const selStart = input ? input.selectionStart : null;
    const selEnd   = input ? input.selectionEnd   : null;
    if (input) rightSearchQuery = String(input.value || '');
    const l = left[leftIdx];
    if (l) rightIdxByLeft[String(l.rowid)] = 0;
    render();
    const newInput = document.getElementById('rightSearchInput');
    if (newInput) {
        newInput.focus();
        if (selStart !== null) newInput.setSelectionRange(selStart, selEnd);
    }
}

function onRightSearchInput() {
    const input = document.getElementById('rightSearchInput');
    if (input) rightSearchQuery = String(input.value || '');
    if (rightSearchDebounceTimer) clearTimeout(rightSearchDebounceTimer);
    rightSearchDebounceTimer = setTimeout(applyRightSearchNow, SEARCH_INPUT_DEBOUNCE_MS);
}

function updateLeftSearchMatches(preserveCurrentSelection) {
    const input = document.getElementById('leftSearchInput');
    if (input) leftSearchQuery = String(input.value || '');
    const query = String(leftSearchQuery || '').trim().toLowerCase();

    if (!left.length) {
        leftSearchMatches = [];
        leftSearchMatchPos = -1;
        setLeftSearchStatus('Matches: 0/0');
        return;
    }

    if (!query) {
        leftSearchMatches = left.map((_, idx) => idx);
    } else {
        leftSearchMatches = left
            .map((item, idx) => (leftSearchText(item).includes(query) ? idx : -1))
            .filter(idx => idx >= 0);
    }

    if (!leftSearchMatches.length) {
        leftSearchMatchPos = -1;
        setLeftSearchStatus('Matches: 0/0');
        return;
    }

    if (preserveCurrentSelection) {
        const currentPos = leftSearchMatches.indexOf(leftIdx);
        if (currentPos >= 0) {
            leftSearchMatchPos = currentPos;
            setLeftSearchStatus(`Matches: ${leftSearchMatchPos + 1}/${leftSearchMatches.length}`);
            return;
        }
    }

    leftSearchMatchPos = 0;
    leftIdx = leftSearchMatches[0];
    setLeftSearchStatus(`Matches: 1/${leftSearchMatches.length}`);
}

function applyLeftSearchNow() {
    if (leftSearchDebounceTimer) {
        clearTimeout(leftSearchDebounceTimer);
        leftSearchDebounceTimer = null;
    }
    const input = document.getElementById('leftSearchInput');
    if (input) leftSearchQuery = String(input.value || '');
    const before = leftIdx;
    updateLeftSearchMatches(true);
    if (leftIdx !== before) render({ preserveRightScroll: true });
}

function onLeftSearchInput() {
    const input = document.getElementById('leftSearchInput');
    if (input) leftSearchQuery = String(input.value || '');
    if (leftSearchDebounceTimer) clearTimeout(leftSearchDebounceTimer);
    leftSearchDebounceTimer = setTimeout(applyLeftSearchNow, SEARCH_INPUT_DEBOUNCE_MS);
}

function captureSearchFocusState() {
    const active = document.activeElement;
    if (!active) return null;
    const id = active.id;
    if (id !== 'leftSearchInput' && id !== 'rightSearchInput') return null;
    return {
        id,
        start: typeof active.selectionStart === 'number' ? active.selectionStart : null,
        end: typeof active.selectionEnd === 'number' ? active.selectionEnd : null,
    };
}

function restoreSearchFocusState(state) {
    if (!state || !state.id) return;
    const input = document.getElementById(state.id);
    if (!input) return;
    input.focus();
    if (state.start !== null) {
        try {
            input.setSelectionRange(state.start, state.end);
        } catch (_) {}
    }
}

function stepLeftSearch(delta) {
    if (leftSearchDebounceTimer) {
        clearTimeout(leftSearchDebounceTimer);
        leftSearchDebounceTimer = null;
    }
    updateLeftSearchMatches(true);
    if (!leftSearchMatches.length) return;

    const total = leftSearchMatches.length;
    if (leftSearchMatchPos < 0) leftSearchMatchPos = 0;
    leftSearchMatchPos = (leftSearchMatchPos + delta + total) % total;
    leftIdx = leftSearchMatches[leftSearchMatchPos];
    setLeftSearchStatus(`Matches: ${leftSearchMatchPos + 1}/${total}`);
    render({ preserveRightScroll: true });
}

async function ensureRightImageUrl(r) {
    if (!r || !b(r.colnect_id) || !b(r.page_url)) return;
    if (b(r.image_abs) || b(r.image_url)) return;

    const key = String(r.colnect_id);
    if (key in resolvedRightImageById) {
        r.image_url = resolvedRightImageById[key] || '';
        return;
    }
    if (resolvingRightImageById[key]) return;

    resolvingRightImageById[key] = true;
    try {
        const res = await fetch(`/resolve-colnect-image?page_url=${encodeURIComponent(r.page_url)}`);
        const j = await res.json();
        const url = (j && j.ok && b(j.image_url)) ? String(j.image_url) : '';
        resolvedRightImageById[key] = url;
        r.image_url = url;

        const current = currentRightCandidate();
        if (current && String(current.colnect_id) === key) {
            render();
        }
    } catch (_) {
        resolvedRightImageById[key] = '';
    } finally {
        delete resolvingRightImageById[key];
    }
}

function scrollToComparePanels() {
    const target = document.querySelector('.compareToolbarTop') || document.getElementById('comparePanels');
    target?.scrollIntoView({ behavior: 'smooth', block: 'start' });
}

function dismissStartGuide() {
    // Keep the top Country Review Session bar visible and jump straight to the Left/Right review panels.
    scrollToComparePanels();
}

const compareScrollSyncStorageKey = 'reviewui.compare.syncScroll';
let compareScrollSyncEnabled = false;
let compareScrollSyncLock = false;

function setCollapsibleSectionState(sectionId, isOpen, persist) {
    const el = document.getElementById(sectionId);
    if (!el) return;
    el.classList.toggle('is-collapsed', !isOpen);
    const btn = el.querySelector('.collapsibleHeaderBtn');
    if (btn) {
        btn.setAttribute('aria-expanded', isOpen ? 'true' : 'false');
        const chevron = btn.querySelector('.collapsibleChevron');
        if (chevron) chevron.innerHTML = isOpen ? '&#9662;' : '&#9656;';
    }
    if (persist !== false) {
        const key = el.getAttribute('data-collapse-key');
        if (key) {
            try {
                localStorage.setItem(key, isOpen ? '1' : '0');
            } catch (_) {}
        }
    }
}

function toggleCollapsibleSection(sectionId) {
    const el = document.getElementById(sectionId);
    if (!el) return;
    const currentlyOpen = !el.classList.contains('is-collapsed');
    setCollapsibleSectionState(sectionId, !currentlyOpen, true);
}

function initCollapsibleSections() {
    document.querySelectorAll('.collapsibleSection[data-collapse-key]').forEach((el) => {
        const key = el.getAttribute('data-collapse-key');
        const defaultOpen = el.getAttribute('data-default-open') === '1';
        let isOpen = defaultOpen;
        try {
            const saved = localStorage.getItem(key);
            if (saved === '1' || saved === '0') {
                isOpen = saved === '1';
            }
        } catch (_) {}
        setCollapsibleSectionState(el.id, isOpen, false);
    });
}

function initCompareScrollSync() {
    const cb = document.getElementById('syncCompareScroll');
    let enabled = false;
    try {
        enabled = localStorage.getItem(compareScrollSyncStorageKey) === '1';
    } catch (_) {
        enabled = false;
    }
    compareScrollSyncEnabled = enabled;
    if (cb) cb.checked = enabled;
}

function toggleCompareScrollSync() {
    const cb = document.getElementById('syncCompareScroll');
    compareScrollSyncEnabled = !!(cb && cb.checked);
    try {
        localStorage.setItem(compareScrollSyncStorageKey, compareScrollSyncEnabled ? '1' : '0');
    } catch (_) {}
    if (compareScrollSyncEnabled) {
        const leftBody = document.querySelector('#leftPanel .panelBody');
        const rightBody = document.querySelector('#rightPanel .panelBody');
        if (leftBody && rightBody) {
            compareScrollSyncLock = true;
            rightBody.scrollTop = leftBody.scrollTop;
            requestAnimationFrame(() => { compareScrollSyncLock = false; });
        }
    }
}

function scrollComparePanelsToTop() {
    const leftBody = document.querySelector('#leftPanel .panelBody');
    const rightBody = document.querySelector('#rightPanel .panelBody');
    compareScrollSyncLock = true;
    if (leftBody) leftBody.scrollTop = 0;
    if (rightBody) rightBody.scrollTop = 0;
    requestAnimationFrame(() => { compareScrollSyncLock = false; });
}

function attachComparePanelScrollSync() {
    const leftBody = document.querySelector('#leftPanel .panelBody');
    const rightBody = document.querySelector('#rightPanel .panelBody');
    if (leftBody && !leftBody.dataset.syncBound) {
        leftBody.dataset.syncBound = '1';
        leftBody.addEventListener('scroll', () => {
            if (!compareScrollSyncEnabled || compareScrollSyncLock) return;
            const other = document.querySelector('#rightPanel .panelBody');
            if (!other) return;
            compareScrollSyncLock = true;
            other.scrollTop = leftBody.scrollTop;
            requestAnimationFrame(() => { compareScrollSyncLock = false; });
        }, { passive: true });
    }
    if (rightBody && !rightBody.dataset.syncBound) {
        rightBody.dataset.syncBound = '1';
        rightBody.addEventListener('scroll', () => {
            if (!compareScrollSyncEnabled || compareScrollSyncLock) return;
            const other = document.querySelector('#leftPanel .panelBody');
            if (!other) return;
            compareScrollSyncLock = true;
            other.scrollTop = rightBody.scrollTop;
            requestAnimationFrame(() => { compareScrollSyncLock = false; });
        }, { passive: true });
    }
}

function scrollToFilters() {
    setCollapsibleSectionState('filtersCard', true, true);
    document.getElementById('filtersCard')?.scrollIntoView({ behavior: 'smooth', block: 'start' });
}

function scrollToSessionSetup() {
    setCollapsibleSectionState('sessionSetupCard', true, true);
    document.getElementById('sessionSetupCard')?.scrollIntoView({ behavior: 'smooth', block: 'start' });
}

function scrollToPanels() {
    scrollToComparePanels();
}

// StampWorld pull/import helpers live in compare_stampworld.js.

function updateGuide() {
    const leftCount = left.length;
    const rightCount = rightAll.length;
    const assignedCount = Object.keys(assignedByLeft).length;

    const leftBadge = document.getElementById('statLeftCount');
    const rightBadge = document.getElementById('statRightCount');
    const assignedBadge = document.getElementById('statAssignedCount');
    if (leftBadge) leftBadge.innerText = `Album Stamps (for PDF): ${leftCount}`;
    if (rightBadge) rightBadge.innerText = `Importable Candidates: ${rightCount}`;
    if (assignedBadge) assignedBadge.innerText = `Pending Matches: ${assignedCount}`;

    const guide = document.getElementById('startGuide');
    if (guide) guide.style.display = '';
}

function initReviewPdfYearInputs() {
    const currentCountry = String(reviewCountryName || currentReviewCountryEls[0]?.textContent || '').trim();
    const reviewPdfBtn = document.getElementById('reviewPdfBtn');
    if (reviewPdfBtn && currentCountry && currentCountry !== 'Unknown') {
        reviewPdfBtn.title = `Generate the album PDF for ${currentCountry}.`;
    }
    const startYearInput = document.getElementById('reviewPdfStartYear');
    const endYearInput = document.getElementById('reviewPdfEndYear');
    if (!startYearInput || !endYearInput) return;

    const currentYear = new Date().getFullYear();
    let savedYears = null;
    try {
        const stored = JSON.parse(localStorage.getItem(pdfYearsStorageKey) || 'null');
        if (
            stored &&
            Number.isInteger(Number(stored.start)) &&
            Number.isInteger(Number(stored.end))
        ) {
            savedYears = {
                start: Number(stored.start),
                end: Number(stored.end),
            };
        }
    } catch (_) {
        savedYears = null;
    }

    startYearInput.value = String(savedYears?.start ?? currentYear - 2);
    endYearInput.value = String(savedYears?.end ?? currentYear);

    const persistPdfYears = () => {
        try {
            localStorage.setItem(
                pdfYearsStorageKey,
                JSON.stringify({
                    start: startYearInput.value,
                    end: endYearInput.value,
                })
            );
        } catch (_) {
            // Local storage may be unavailable in restricted browser modes.
        }
    };
    startYearInput?.addEventListener('input', persistPdfYears);
    endYearInput?.addEventListener('input', persistPdfYears);
}

function usedColnectIds(exceptLeftRowId) {
  const used = new Set();
  for (const [l, cid] of Object.entries(assignedByLeft)) {
    if (String(exceptLeftRowId) === String(l)) continue;
    used.add(cid);
  }
  return used;
}

let sortedRightCache = { ref: null, len: -1, mode: null, items: [] };

function getSortedRightAll() {
    if (
        sortedRightCache.ref === rightAll &&
        sortedRightCache.len === rightAll.length &&
        sortedRightCache.mode === sortMode
    ) {
        return sortedRightCache.items;
    }
    const items = rightAll.slice().sort((a, b) => compareBySortMode(a, b, sortMode));
    sortedRightCache = { ref: rightAll, len: rightAll.length, mode: sortMode, items };
    return items;
}

function availableCandidatesForCurrentLeft() {
    if (!left.length) return [];
    const currentLeft = left[leftIdx];
    const used = usedColnectIds(currentLeft.rowid);
    const assignedForCurrent = assignedByLeft[currentLeft.rowid];
    const unmatchedOnly = !!document.getElementById('f_right_unmatched_only')?.checked;
    const matchedInDb = unmatchedOnly
        ? new Set(left.map(s => String(s.colnect_id || '').trim()).filter(v => !!v))
        : null;
    const query = String(rightSearchQuery || '').trim().toLowerCase();
    const sorted = getSortedRightAll();
    const out = [];
    for (let i = 0; i < sorted.length; i++) {
        const c = sorted[i];
        const keepUsed = (!used.has(c.colnect_id) || c.colnect_id === assignedForCurrent);
        if (!keepUsed) continue;
        if (unmatchedOnly && c.colnect_id !== assignedForCurrent && matchedInDb.has(String(c.colnect_id || '').trim())) {
            continue;
        }
        if (query && !rightSearchText(c).includes(query)) continue;
        out.push(c);
    }
    return out;
}

function normalizeIndex(cur, len) {
    if (len <= 0) return 0;
    if (!Number.isFinite(cur)) return 0;
    if (cur < 0) return 0;
    if (cur >= len) return len - 1;
    return cur;
}

function jumpLeft(delta) {
    if (!left.length) return;
    leftIdx = normalizeIndex(leftIdx + Number(delta || 0), left.length);
    render({ preserveRightScroll: true });
}

function firstLeft() {
    if (!left.length) return;
    leftIdx = 0;
    render({ preserveRightScroll: true });
}

function lastLeft() {
    if (!left.length) return;
    leftIdx = left.length - 1;
    render({ preserveRightScroll: true });
}

function jumpRight(delta) {
    const l = left[leftIdx];
    if (!l) return;
    const avail = availableCandidatesForCurrentLeft();
    if (!avail.length) return;
    const key = String(l.rowid);
    const cur = rightIdxByLeft[key] || 0;
    rightIdxByLeft[key] = normalizeIndex(cur + Number(delta || 0), avail.length);
    render();
}

function firstRight() {
    const l = left[leftIdx];
    if (!l) return;
    const avail = availableCandidatesForCurrentLeft();
    if (!avail.length) return;
    rightIdxByLeft[String(l.rowid)] = 0;
    render();
}

function lastRight() {
    const l = left[leftIdx];
    if (!l) return;
    const avail = availableCandidatesForCurrentLeft();
    if (!avail.length) return;
    rightIdxByLeft[String(l.rowid)] = avail.length - 1;
    render();
}

function changeSortMode() {
    const src = document.getElementById('sortMode');
    sortMode = normalizeSortMode(String(src?.value || 'year_series_date_catalog'));
    updateSortDefaultButtons();
    const currentRowid = left[leftIdx]?.rowid;
    sortLeftRows(currentRowid);
    for (const key of Object.keys(rightIdxByLeft)) rightIdxByLeft[key] = 0;
    render();
}

function changePdfSortMode() {
    const src = document.getElementById('reviewPdfSortMode');
    pdfSortMode = normalizeSortMode(String(src?.value || 'year_series_date_catalog'));
    updateSortDefaultButtons();
}

function makeSortModeDefault() {
    sortModeDefault = normalizeSortMode(sortMode);
    try {
        localStorage.setItem(sortModeDefaultStorageKey, sortModeDefault);
    } catch (_) {}
    updateSortDefaultButtons();
    const statusEl = document.getElementById('status');
    if (statusEl) statusEl.innerText = 'Saved Field Update order default.';
}

function makePdfSortModeDefault() {
    pdfSortModeDefault = normalizeSortMode(pdfSortMode);
    try {
        localStorage.setItem(pdfSortModeDefaultStorageKey, pdfSortModeDefault);
    } catch (_) {}
    updateSortDefaultButtons();
    const statusEl = document.getElementById('pdfStatus');
    if (statusEl) statusEl.innerText = 'Saved PDF order default.';
}

function resetSortModeDefault() {
    const configDefault = normalizeSortMode(configDefaultSortMode);
    sortModeDefault = configDefault;
    sortMode = configDefault;
    try {
        localStorage.removeItem(sortModeDefaultStorageKey);
    } catch (_) {}
    const sel = document.getElementById('sortMode');
    if (sel) sel.value = sortMode;
    updateSortDefaultButtons();
    const currentRowid = left[leftIdx]?.rowid;
    sortLeftRows(currentRowid);
    for (const key of Object.keys(rightIdxByLeft)) rightIdxByLeft[key] = 0;
    render();
    const statusEl = document.getElementById('status');
    if (statusEl) statusEl.innerText = 'Reset Field Update order default to config.';
}

function resetPdfSortModeDefault() {
    const configDefault = normalizeSortMode(configDefaultSortMode);
    pdfSortModeDefault = configDefault;
    pdfSortMode = configDefault;
    try {
        localStorage.removeItem(pdfSortModeDefaultStorageKey);
    } catch (_) {}
    const sel = document.getElementById('reviewPdfSortMode');
    if (sel) sel.value = pdfSortMode;
    updateSortDefaultButtons();
    const statusEl = document.getElementById('pdfStatus');
    if (statusEl) statusEl.innerText = 'Reset PDF order default to config.';
}

function currentRightCandidate() {
  const avail = availableCandidatesForCurrentLeft();
  if (!avail.length) return null;
  const key = String(left[leftIdx].rowid);
  if (!(key in rightIdxByLeft) || rightIdxByLeft[key] >= avail.length) rightIdxByLeft[key] = 0;
  return avail[rightIdxByLeft[key]];
}

function selectedCatalogCodeForCurrent(r) {
    const l = left[leftIdx];
    if (!l || !r) return '';
    const existing = selectedCatalogCodeByLeft[l.rowid] || '';
    if (existing) return existing;
    const pairs = r.catalog_code_pairs || [];
    if (!pairs.length) return '';
    const preferredCode = getEffectiveDefaultCatalogCode();
    const preferred = pairs.find(p => String(p.catalog_type || '').toLowerCase() === preferredCode);
    return preferred ? preferred.code : (pairs[0].code || '');
}

function selectedCatalogTypeForCurrent(r) {
    const l = left[leftIdx];
    if (!l || !r) return '';
    const existingType = selectedCatalogTypeByLeft[l.rowid] || '';
    if (existingType) return String(existingType).toLowerCase();
    const selectedCode = selectedCatalogCodeForCurrent(r);
    const pairs = r.catalog_code_pairs || [];
    if (!pairs.length) return '';
    const matched = pairs.find(p => String(p.code || '') === String(selectedCode || ''));
    if (matched && matched.catalog_type) return String(matched.catalog_type).toLowerCase();
    const preferredCode = getEffectiveDefaultCatalogCode();
    const preferred = pairs.find(p => String(p.catalog_type || '').toLowerCase() === preferredCode);
    if (preferred && preferred.catalog_type) return String(preferred.catalog_type).toLowerCase();
    return String(pairs[0].catalog_type || '').toLowerCase();
}

function rightCatalogFamiliesForCandidate(r) {
    const families = [];
    const seen = new Set();
    for (const pair of (r?.catalog_code_pairs || [])) {
        const code = normalizeCatalogCodeForUi(pair?.catalog_type);
        if (!code || seen.has(code)) continue;
        seen.add(code);
        families.push(code);
    }
    return families;
}

function populateRightCatalogSearchSuggestions(items) {
    const listEl = document.getElementById('catalogCodeSearchList');
    if (!listEl) return;
    listEl.innerHTML = (items || [])
        .slice(0, 200)
        .map(item => `<option value='${html(catalogFamilySearchText(item))}'></option>`)
        .join('');
}

function applyRightCatalogSearchChoice() {
    const inputEl = document.getElementById('catalogCodeSearchInput');
    const selectEl = document.getElementById('catalogCodeSelect');
    if (!inputEl || !selectEl) return;
    const code = parseCatalogCodeFromSearchValue(inputEl.value);
    if (!code) return;

    const specificOpt = Array.from(selectEl.options).find(opt => String(opt.dataset?.cat || '').toLowerCase() === code && !String(opt.value || '').startsWith('__family__'));
    if (specificOpt) {
        selectEl.value = specificOpt.value;
        rememberCatalogCode();
        return;
    }
    const familyValue = `__family__${code}`;
    if (Array.from(selectEl.options).some(opt => opt.value === familyValue)) {
        selectEl.value = familyValue;
        rememberCatalogCode();
    }
}

function tryApplyRightCatalogSearchChoice() {
    // Called on blur: silently try to extract and apply catalog code if possible
    const inputEl = document.getElementById('catalogCodeSearchInput');
    if (!inputEl || !inputEl.value.trim()) return;
    applyRightCatalogSearchChoice(); // Just call the regular function, it silently ignores if no code found
}

function buildRightCatalogSelectOptions(r, selectedCode, selectedType) {
    const query = String(document.getElementById('catalogCodeSearchInput')?.value || '').trim().toLowerCase();
    const pairs = Array.isArray(r?.catalog_code_pairs) ? r.catalog_code_pairs : [];
    const familySet = new Set(rightCatalogFamiliesForCandidate(r));
    const matchesQuery = (text) => !query || String(text || '').toLowerCase().includes(query);

    const stampSpecific = pairs.filter(p => {
        const catCode = normalizeCatalogCodeForUi(p?.catalog_type);
        const text = `${catalogDisplayName(catCode)} ${String(catCode || '').toUpperCase()} ${p?.code || ''}`;
        return matchesQuery(text);
    });

    const otherFamilies = reviewCatalogFamilies.filter(item => {
        if (familySet.has(item.code)) return false;
        return matchesQuery(`${item.label} ${item.code}`);
    });

    populateRightCatalogSearchSuggestions([
        ...reviewCatalogFamilies.filter(item => familySet.has(item.code)),
        ...otherFamilies
    ]);

    const optionSpecific = stampSpecific.map(p => {
        const catCode = normalizeCatalogCodeForUi(p?.catalog_type);
        const label = `${catalogDisplayName(catCode)} (${String(catCode || '').toUpperCase()}): ${p.code || ''}`;
        const selected = String(selectedCode || '') === String(p.code || '') ? ' selected' : '';
        return `<option value='${html(p.code || '')}' data-cat='${html(catCode)}'${selected}>${html(label)}</option>`;
    }).join('');

    const optionOther = otherFamilies.map(item => {
        const value = `__family__${item.code}`;
        const selected = !selectedCode && String(selectedType || '') === String(item.code) ? ' selected' : '';
        return `<option value='${html(value)}' data-cat='${html(item.code)}'${selected}>${html(catalogFamilyOptionText(item))}</option>`;
    }).join('');

    return [
        "<option value=''>-- none --</option>",
        optionSpecific ? `<optgroup label='For this stamp'>${optionSpecific}</optgroup>` : '',
        optionOther ? `<optgroup label='Other catalogs'>${optionOther}</optgroup>` : ''
    ].join('');
}

function ordinalValueForCatalog(item, catalogCode) {
    const code = normalizeCatalogCodeForUi(catalogCode);
    if (code === 'sg') return item?.ord_sg || item?.colnect_ord_sg || '';
    if (code === 'sn') return item?.ord_sn || item?.colnect_ord_sn || '';
    if (code === 'mi') return item?.ord_mi || item?.colnect_ord_mi || '';
    if (code === 'yt') return item?.ord_yt || item?.colnect_ord_yt || '';
    return '';
}

let lastRenderedLeftActionBannerHtml = null;
let lastRenderedLeftPanelHtml = null;
let lastRenderedRightPanelHtml = null;

function render(options) {
    const searchFocusState = captureSearchFocusState();
    const resetScroll = options && options.resetScroll === true;
    const leftPanelBefore = document.getElementById('leftPanel');
    const leftPanelBodyBefore = leftPanelBefore ? leftPanelBefore.querySelector('.panelBody') : null;
    const savedLeftScrollTop = (!resetScroll && leftPanelBodyBefore) ? leftPanelBodyBefore.scrollTop : 0;
    const rightPanelBefore = document.getElementById('rightPanel');
    const rightPanelBodyBefore = rightPanelBefore ? rightPanelBefore.querySelector('.panelBody') : null;
    const savedRightScrollTop = (!resetScroll && rightPanelBodyBefore) ? rightPanelBodyBefore.scrollTop : 0;

    function restorePanelScrollPositions() {
        const leftPanelAfter = document.getElementById('leftPanel');
        const leftPanelBodyAfter = leftPanelAfter ? leftPanelAfter.querySelector('.panelBody') : null;
        const rightPanelAfter = document.getElementById('rightPanel');
        const rightPanelBodyAfter = rightPanelAfter ? rightPanelAfter.querySelector('.panelBody') : null;
        compareScrollSyncLock = true;
        if (leftPanelBodyAfter) leftPanelBodyAfter.scrollTop = savedLeftScrollTop;
        if (rightPanelBodyAfter) rightPanelBodyAfter.scrollTop = savedRightScrollTop;
        attachComparePanelScrollSync();
        requestAnimationFrame(() => { compareScrollSyncLock = false; });
    }

    updateGuide();
  if (!left.length) {
        lastRenderedLeftActionBannerHtml = null;
        lastRenderedLeftPanelHtml = null;
        lastRenderedRightPanelHtml = null;
        document.getElementById('leftPos').innerText = 'Current Stamp/Position 0/0';
        document.getElementById('rightPos').innerText = rightAll.length
            ? `Candidates: ${rightAll.length} loaded`
            : 'Candidate/Position 0/0';
    document.getElementById('leftActionBanner').innerHTML = `
        <div class='leftActionTop'>
            <strong>Manual Base Stamp Tools</strong>
            <span class='badge'>No left rows loaded</span>
        </div>
        <p class='leftActionText'>Add a base/reference item here before matching Colnect data, or create one directly.${showImagelessLeftRowsDefault ? ' Image-less rows are currently visible.' : ''}</p>
        <div class='leftActionBtns'>
            <button class='btn-create-theme' onclick='openLeftEditor("add")'>Add Base / Watermark Item</button>
            <button class='btn-refresh' onclick='refreshLeftStampsReview()'>Refresh Stamps</button>
        </div>`;
    document.getElementById('leftPanel').innerHTML = rightAll.length
        ? `<div class='imgph' style='text-align:left; padding:16px;'>
            <strong>No Base Stamps on Left</strong>
            <p style='margin-top:8px;'>There are <strong>${rightAll.length} Colnect candidates</strong> loaded, but no left-side base stamps exist yet to match them against.</p>
            <p style='margin-top:8px;'>Click <strong>Add Base / Watermark Item</strong> above to add your first base stamp, or create a starter record.</p>
           </div>`
        : '<div class="imgph">No StampWorld rows with real images found</div>';

    document.getElementById('rightActionBanner').innerHTML = `
        <div class='rightActionTop'>
            <strong>Candidate Search And Navigation</strong>
            <span class='badge'>${rightAll.length} candidate(s) loaded</span>
        </div>
        <p class='leftActionText'>${rightAll.length ? 'Add a base stamp on the left to begin comparing and linking these Colnect candidates.' : 'No Colnect candidates loaded yet. Open Session Setup &amp; Data Sources above to import Colnect files.'}</p>`;
    if (!rightAll.length) {
        document.getElementById('rightPanel').innerHTML = `
            <div class='panelCard'>
                <div class='panelHead'><strong>No Colnect Candidates</strong></div>
                <div class='panelBody'><div class='imgbox'><div class='imgph'>Colnect candidate image<br/>No candidates loaded</div></div></div>
            </div>`;
    } else {
        document.getElementById('rightPanel').innerHTML = `
            <div class='panelCard'>
                <div class='panelHead'>
                    <strong>Colnect Candidates (${rightAll.length})</strong>
                    <div style='margin-top:6px; font-size:12px;'>Waiting for left base stamp</div>
                </div>
                <div class='panelBody'>
                    <div class='imgph' style='text-align:left; padding:16px;'>
                        <div><strong>Total candidates loaded:</strong> ${rightAll.length}</div>
                        <p style='margin-top:8px;'>Colnect stamps were imported successfully! To begin matching and linking them, add at least one base stamp on the left.</p>
                        <div style='margin-top:14px;'>
                            <button class='btn-create-theme' onclick='openLeftEditor("add")'>Add First Base Stamp Now</button>
                        </div>
                    </div>
                </div>
            </div>`;
    }
    restorePanelScrollPositions();
    restoreSearchFocusState(searchFocusState);
    return;
  }

  const seriesEl = document.getElementById('f_series');
  if (seriesEl && !seriesEl.dataset.userTouched) {
    seriesEl.checked = checkboxDefaults.f_series;
  }

  const l = left[leftIdx];
    const effectiveCatalogCode = getEffectiveDefaultCatalogCode();
    const effectiveCatalogCodeUpper = String(effectiveCatalogCode || '').toUpperCase();
    const effectiveCatalogOrdLabel = `Ord Current Catalog (${effectiveCatalogCodeUpper || 'N/A'})`;
    const leftEffectiveCatalogOrdValue = ordinalValueForCatalog(l, effectiveCatalogCode);
    const leftCatalogCode = effectiveCatalogCodeForItem(l);
    const leftCatalogLabel = catalogDisplayName(leftCatalogCode);
    const leftCatalogTypeLabel = leftCatalogCode
        ? `${leftCatalogLabel} (${String(leftCatalogCode).toUpperCase()})`
        : leftCatalogLabel;
  const leftImg = b(l.image_abs) ? `/image?path=${encodeURIComponent(l.image_abs)}${leftImageCacheBust ? `&v=${leftImageCacheBust}` : ''}` : l.stampworld_image_url;
  const leftStyleObj = parseStampNativeStyle(l.native_style_json);
  const leftStylePills = summarizeStampStylePills(leftStyleObj);
  const leftVisOverrideCount = Object.keys(leftStyleObj.field_visibility || {}).length;
  document.getElementById('leftPos').innerText = `Left ${leftIdx + 1}/${left.length} (rowid=${l.rowid})`;
  const nextLeftActionBannerHtml = `
        <div class='leftActionTop'>
            <strong>Manual Base Stamp Tools</strong>
            <div class='leftActionNote'>
                <span class='badge'>Current rowid=${html(l.rowid)}</span>
                <span class='badge'>${b(l.colnect_id) ? `Linked Colnect: ${html(l.colnect_id)}` : 'No Colnect link'}</span>
            </div>
        </div>
        <p class='leftActionText'>Use these when the StampWorld base row is wrong, when a watermark/reference image should live on the left, or when a Colnect import landed on the wrong base row.${showImagelessLeftRowsDefault ? ' Image-less rows are visible in this session.' : ' New left items need an image to remain visible here.'}</p>
        <div class='leftActionBtns'>
            <button class='btn-info EditCurrentBaseStamp' onclick='openLeftEditor("edit")' title='Edit stamp details, toggle per-field print visibility, and preview live album text'>Edit Current${leftVisOverrideCount ? `<span class='stampStyleBtnBadge' title='${leftVisOverrideCount} per-stamp print override(s)'>${leftVisOverrideCount}</span>` : ''}</button>
            <button id='stampStyleOpenBtn' class='btn-config' onclick='openStampStyleModal()' title='Customize per-stamp Native PDF frame, background, side/image labels, and image display (saved in SQLite)'>&#x1F3A8; Stamp Style&#8230;${leftStylePills.length ? `<span class='stampStyleBtnBadge'>${leftStylePills.length}</span>` : ''}</button>
            <button id='leftTextBlocksOpenBtn' class='btn-info' type='button' onclick='openTextBlocksModal()' title='Create and manage rich Markdown country intros, era divider pages, multi-column notes, series notes, and appendices'>&#x1F4DD; Text Blocks&#8230;${(typeof tbState !== 'undefined' && Array.isArray(tbState.blocks) && tbState.blocks.filter(x => x.enabled).length) ? `<span id='leftTextBlocksBadge' class='stampStyleBtnBadge'>${tbState.blocks.filter(x => x.enabled).length}</span>` : `<span id='leftTextBlocksBadge' class='stampStyleBtnBadge' style='display:none;'>0</span>`}</button>
            <button class='btn-create-theme' onclick='openLeftEditor("add")'>Add Base / Watermark Item</button>
            <button class='warn' onclick='clearCurrentLeftColnectLink()' ${b(l.colnect_id) ? '' : 'disabled'}>Clear Colnect Link</button>
            <button class='danger DeleteCurrentCandidateButton' onclick='deleteCurrentLeft()'>Delete Current</button>
        </div>
        <div class='leftSearchRow'>
            <label for='leftSearchInput'>Search Left</label>
            <input id='leftSearchInput' type='text' placeholder='Catalog #, series, name...' oninput='onLeftSearchInput()'/>
            <button class='leftBackButton' onclick='stepLeftSearch(-1)'>Back</button>
            <button class='leftForwardButton' onclick='stepLeftSearch(1)'>Forward</button>
            <span id='leftSearchStatus' class='badge'>Matches: 0/0</span>
        </div>
        <div class='leftNavRow'>
            <button class='navBtn LeftNavPreviousCandidateFirstButton' onclick='firstLeft()'>First</button>
            <button class='navBtn LeftNavPreviousCandidateJump50PlusButton' onclick='jumpLeft(-50)'>-50</button>
            <button class='navBtn LeftNavPreviousCandidate10MinusButton' onclick='jumpLeft(-10)'>-10</button>
      
            <button class='navBtn LeftNavPreviousCandidateButton' onclick='prevLeft()'>Prev Candidate</button>
            <button class='navBtn LeftNavNextCandidateButton' onclick='nextLeft()'>Next Candidate</button>
            <button class='navBtn LeftNavNextCandidate10PlusButton' onclick='jumpLeft(10)'>+10</button>
            <button class='navBtn LeftNavNextCandidateJump50MinusButton' onclick='jumpLeft(50)'>+50</button>
            <button class='navBtn LeftNavNextCandidateLastButton' onclick='lastLeft()'>Last</button>
        </div>`;
  if (nextLeftActionBannerHtml !== lastRenderedLeftActionBannerHtml) {
      document.getElementById('leftActionBanner').innerHTML = nextLeftActionBannerHtml;
      lastRenderedLeftActionBannerHtml = nextLeftActionBannerHtml;
  }
  const leftSearchElAfter = document.getElementById('leftSearchInput');
  if (leftSearchElAfter) leftSearchElAfter.value = leftSearchQuery;
  updateLeftSearchMatches(true);
  const rightCatalogQuery = String(document.getElementById('catalogCodeSearchInput')?.value || '');
  const nextLeftPanelHtml = `
        <div class='panelCard'>
            <div class='panelHead'>
                <strong>Base Stamp</strong> ${html(leftCatalogTypeLabel)} #=${html(fmt(l.sg_number))} | Year=${html(fmt(l.year))} | Series=${html(fmt(l.series))}${b(l.series) ? ` <button type='button' id='seriesNoteShortcutBtn' class='seriesNoteShortcutBtn' onclick='openCurrentLeftSeriesNote()' title='Add or edit a Markdown note placed above or below this stamp series'>+ Series Note</button>` : ''}
            </div>
            <div class='panelBody'>
                ${imageBox(leftImg, 'StampWorld image', { side: 'left', imagePath: l.image_path || '', imageUrl: l.stampworld_image_url || '' })}
                ${renderStampStylePillsHtml(leftStylePills)}
                <table class='kv'>
                    ${row('Colnect ID', l.colnect_id)}
                    ${row('Catalog Type', leftCatalogTypeLabel)}
                    ${row('Catalog #', l.sg_number)}
                    ${row('Catalog Codes Text', l.colnect_catalog_codes)}
                    ${row('Year', l.year)}
                    ${row('Issued On', l.issued_on)}
                    ${row('Country', l.colnect_country || l.country)}
                    ${row('Series', l.series)}
                    ${row('Page URL', l.colnect_page_url)}
                    ${row('Image URL', l.colnect_image_url)}
                    ${row('Name', l.colnect_name)}
                    ${row('Description', l.description)}
                    ${row('Themes', l.themes || l.context)}
                    ${row('Watermark', l.watermark)}
                    ${row('Format', l.colnect_format)}
                    ${row('Emission', l.colnect_emission)}
                    ${row('Printing', l.colnect_printing)}
                    ${row('Paper', l.colnect_paper)}
                    ${row('Gum', l.colnect_gum)}
                    ${(() => {
                        const rawW = Number(l.colnect_width);
                        const rawH = Number(l.colnect_height);
                        const st = parseStampNativeStyle(l.native_style_json);
                        const rd = normalizeStampRotationDeg(st.image_rotation_deg);
                        if (rd !== null && st.rotation_adjust_dimensions !== false && Number.isFinite(rawW) && rawW > 0 && Number.isFinite(rawH) && rawH > 0) {
                            const dims = rotatedStampDimsMm(rawW, rawH, rd, true);
                            return row('Width', `${l.colnect_width} (rotated ${formatStampRotationDeg(rd)} → ${dims.w.toFixed(1)} mm)`)
                                + row('Height', `${l.colnect_height} (rotated ${formatStampRotationDeg(rd)} → ${dims.h.toFixed(1)} mm)`);
                        }
                        return row('Width', l.colnect_width) + row('Height', l.colnect_height);
                    })()}
                    ${row('Face Value', l.colnect_face_value || l.denomination)}
                    ${row('Currency', l.colnect_currency || l.currency)}
                    ${row('Colors', l.colnect_colors || l.stamp_color)}
                    ${row('Design', l.design)}
                    ${row('Engraving', l.engraving)}
                    ${row('Perforation', l.perforation)}
                    ${row(effectiveCatalogOrdLabel, leftEffectiveCatalogOrdValue)}
                    ${row('ORD MI', l.colnect_ord_mi)}
                    ${row('ORD SN', l.colnect_ord_sn)}
                    ${row('ORD YT', l.colnect_ord_yt)}
                    ${row('ORD SG', l.colnect_ord_sg)}
                    ${row('Print Run', l.colnect_print_run || l.stamps_issued)}
                    ${row('Expiry Date', l.colnect_expiry_date)}
                    ${row('Parent Item', l.colnect_parent_item)}
                    ${row('Variant', l.colnect_variant)}
                    ${row('Overprint Variant', l.colnect_overprint_variant)}
                    ${row('Score', l.colnect_score)}
                    ${row('Accuracy', l.colnect_accuracy)}
                    ${row('List', l.colnect_list)}
                    ${row('Quantity', l.colnect_quantity)}
                    ${row('Condition', l.colnect_condition)}
                    ${row('Public Note', l.colnect_public_note)}
                    ${row('Private Note', l.colnect_private_note)}
                    ${row('Context', l.context)}
                    ${row('Stamp Type', l.stamp_type)}
                    ${row('Denomination', l.denomination)}
                    ${row('StampWorld Color', l.stamp_color)}
                    ${row('Stamps Issued', l.stamps_issued)}
                    ${row('Image Path', l.image_path)}
                    ${row('StampWorld URL', l.stampworld_image_url)}
                    ${allDbRows(l.all_db_fields)}
                    ${row('Assigned Colnect ID', assignedByLeft[l.rowid] || '(none)')}
                </table>
            </div>
        </div>
  `;
  if (nextLeftPanelHtml !== lastRenderedLeftPanelHtml) {
      document.getElementById('leftPanel').innerHTML = nextLeftPanelHtml;
      lastRenderedLeftPanelHtml = nextLeftPanelHtml;
  }

  const avail = availableCandidatesForCurrentLeft();
  const key = String(l.rowid);
  if (avail.length && (!(key in rightIdxByLeft) || rightIdxByLeft[key] >= avail.length)) {
      rightIdxByLeft[key] = 0;
  }
  const r = avail.length ? avail[rightIdxByLeft[key] || 0] : null;
  if (!r) {
    const unmatchedOnly = !!document.getElementById('f_right_unmatched_only')?.checked;
    const query = String(rightSearchQuery || '').trim();
    const used = usedColnectIds(l.rowid);
    const assignedForCurrent = assignedByLeft[l.rowid];
    const matchedInDb = new Set(left.map(s => String(s.colnect_id || '').trim()).filter(v => !!v));
    const baseAvailCount = rightAll.filter(c => {
        const keepUsed = (!used.has(c.colnect_id) || c.colnect_id === assignedForCurrent);
        if (!keepUsed) return false;
        if (!unmatchedOnly) return true;
        if (c.colnect_id === assignedForCurrent) return true;
        return !matchedInDb.has(String(c.colnect_id || '').trim());
    }).length;

    let reason = 'All candidates already staged as assignments in this session';
    if (!rightAll.length) {
        reason = 'No candidates loaded for this country';
    } else if (query && baseAvailCount > 0 && !avail.length) {
        reason = 'No candidates match the current right-side search';
    } else if (unmatchedOnly && baseAvailCount === 0) {
        reason = 'No unmatched candidates remain for the current left row';
    } else if (baseAvailCount === 0) {
        reason = 'All remaining candidates are already used by other rows';
    }

    document.getElementById('rightPos').innerText = 'No available candidate';
    document.getElementById('rightActionBanner').innerHTML = rightAll.length
        ? `<div class='rightActionTop'>
                <strong>Candidate Search And Navigation</strong>
                <span class='badge'>Filtered by current left row</span>
           </div>
           <div class='rightBottomBlock'>
                <div class='rightSearchRow'>
                    <label for='rightSearchInput'>Search Right</label>
                    <input id='rightSearchInput' type='text' placeholder='ID, catalog #, name, series...' oninput='onRightSearchInput()'/>
                    <span id='rightSearchStatus' class='badge'>Matches: 0/0</span>
                </div>
                <p class='leftActionText'>${html(reason)}</p>
           </div>`
        : `<div class='rightActionTop'>
                <strong>Candidate Search And Navigation</strong>
                <span class='badge'>0 candidates loaded</span>
           </div>
           <p class='leftActionText'>No Colnect candidates are loaded for this country yet. Expand <strong>Session Setup &amp; Data Sources</strong> above to import Colnect files.</p>`;
    const emptyRightSearchEl = document.getElementById('rightSearchInput');
    if (emptyRightSearchEl) emptyRightSearchEl.value = rightSearchQuery;
    const rightPanelEl = document.getElementById('rightPanel');
    if (rightPanelEl) {
        const card = document.createElement('div');
        card.className = 'panelCard';
        const head = document.createElement('div');
        head.className = 'panelHead';
        const headTitle = document.createElement('strong');
        headTitle.textContent = 'No Right Candidate Visible';
        const headReason = document.createElement('div');
        headReason.style.marginTop = '6px';
        headReason.style.fontSize = '12px';
        headReason.textContent = reason;
        head.append(headTitle, headReason);
        const body = document.createElement('div');
        body.className = 'panelBody';
        const summary = document.createElement('div');
        summary.className = 'imgph';
        summary.style.textAlign = 'left';
        const addStat = (label, val) => {
            const line = document.createElement('div');
            const strong = document.createElement('strong');
            strong.textContent = label;
            line.append(strong, document.createTextNode(` ${val}`));
            summary.appendChild(line);
        };
        addStat('Total candidates:', String(rightAll.length));
        addStat('Eligible before search:', String(baseAvailCount));
        addStat('Visible after search:', String(avail.length));
        addStat('Right search query:', query || '(empty)');
        addStat('Unmatched-only filter:', unmatchedOnly ? 'ON' : 'OFF');
        body.appendChild(summary);
        card.append(head, body);
        rightPanelEl.replaceChildren(card);
    }
    lastRenderedRightPanelHtml = null;
        updateRightSearchStatus(avail);
    restorePanelScrollPositions();
    restoreSearchFocusState(searchFocusState);
    return;
  }

  document.getElementById('rightPos').innerText = `Candidate ${(rightIdxByLeft[key] || 0) + 1}/${avail.length}`;
    ensureRightImageUrl(r);
  const rightImg = b(r.image_abs) ? `/image?path=${encodeURIComponent(r.image_abs)}` : r.image_url;
        const effectiveCatalogOrdValue = ordinalValueForCatalog(r, effectiveCatalogCode);
    const rightCatalogType = inferCatalogTypeForNumber(
        r.catalog_codes_text,
        r.sg_number,
        effectiveCatalogCode
    );
    const rightCatalogTypeLabel = rightCatalogType
        ? `${catalogDisplayName(rightCatalogType)} (${String(rightCatalogType).toUpperCase()})`
        : 'Catalog';
    const selectedCode = selectedCatalogCodeForCurrent(r);
    const selectedType = selectedCatalogTypeForCurrent(r);
    const rightCatalogOptions = buildRightCatalogSelectOptions(r, selectedCode, selectedType);
  document.getElementById('rightActionBanner').innerHTML = `
        <div class='rightActionTop'>
            <strong>Candidate Search And Navigation</strong>
            <span class='badge'>Filtered by current left row</span>
        </div>
        <div class='rightBottomBlock'>
        <div class='rightCatalogRow'>
            <label for='catalogCodeSearchInput'>Catalog code to assign (for catalog number replace)</label>
            <input id='catalogCodeSearchInput' type='text' list='catalogCodeSearchList' placeholder='Type to filter catalogs...' oninput='render({ preserveRightScroll: true })' onchange='applyRightCatalogSearchChoice()' onblur='tryApplyRightCatalogSearchChoice()' />
            <datalist id='catalogCodeSearchList'></datalist>
            <select id='catalogCodeSelect' onchange='rememberCatalogCode()'>
                ${rightCatalogOptions}
            </select>
        </div>
        <div class='rightSearchRow'>
            <label for='rightSearchInput'>Search Right</label>
            <input id='rightSearchInput' type='text' placeholder='ID, catalog #, name, series...' oninput='onRightSearchInput()'/>
            <button class='navBtn rightBackButton' onclick='jumpRight(-1)'>Back</button>
            <button class='rightForwardButton' onclick='jumpRight(1)'>Forward</button>
            <span id='rightSearchStatus' class='badge'>Matches: 0/0</span>
        </div>
        <div class='rightNavRow'>
            <button class='navBtn RightNavPreviousCandidateFirstButton' onclick='firstRight()'>First</button>
            <button class='navBtn RightNavPreviousCandidateJump50PlusButton' onclick='jumpRight(-50)'>-50</button>
            <button class='navBtn RightNavPreviousCandidate10MinusButton' onclick='jumpRight(-10)'>-10</button>
            <button class='navBtn RightNavPreviousCandidateButton' onclick='prevRight()'>Prev Candidate</button>
            <button class='navBtn RightNavNextCandidateButton' onclick='nextRight()'>Next Candidate</button>
            <button class='navBtn RightNavNextCandidate10PlusButton' onclick='jumpRight(10)'>+10</button>
            <button class='navBtn RightNavNextCandidateJump50MinusButton' onclick='jumpRight(50)'>+50</button>
            <button class='navBtn RightNavNextCandidateLastButton' onclick='lastRight()'>Last</button>
        </div>
 
        </div>`;
  const catSearchElAfter = document.getElementById('catalogCodeSearchInput');
  if (catSearchElAfter) catSearchElAfter.value = rightCatalogQuery;
  const rightSearchElAfter = document.getElementById('rightSearchInput');
  if (rightSearchElAfter) rightSearchElAfter.value = rightSearchQuery;
  updateRightSearchStatus(avail);
  const nextRightPanelHtml = `
        <div class='panelCard'>
            <div class='panelHead'>
                <strong>Colnect Candidate</strong> ${html(rightCatalogTypeLabel)} #=${html(fmt(r.sg_number))} | Year=${html(fmt(r.year))} | Series=${html(fmt(r.series))}
            </div>
            <div class='panelBody'>
                ${imageBox(rightImg, 'Colnect candidate image', { side: 'right', imagePath: r.image_path || '', imageUrl: r.image_url || '' })}
                <table class='kv'>
                    ${row('Colnect ID', r.colnect_id)}
                    ${row('Catalog Type', rightCatalogTypeLabel)}
                    ${row('Catalog #', r.sg_number)}
                    ${row('Catalog Codes Text', r.catalog_codes_text)}
                    ${row('Year', r.year)}
                    ${row('Issued On', r.issued_on)}
                    ${row('Country', r.country)}
                    ${row('Series', r.series)}
                    ${row('Page URL', r.page_url)}
                    ${row('Image URL', r.image_url)}
                    ${row('Name', r.name)}
                    ${row('Description', r.description)}
                    ${row('Themes', r.themes || r.context)}
                    ${row('Watermark', r.watermark)}
                    ${row('Format', r.format)}
                    ${row('Emission', r.emission)}
                    ${row('Printing', r.printing)}
                    ${row('Paper', r.paper)}
                    ${row('Gum', r.gum)}
                    ${row('Width', r.width)}
                    ${row('Height', r.height)}
                    ${row('Face Value', r.face_value)}
                    ${row('Currency', r.currency)}
                    ${row('Colors', r.colors)}
                    ${row('Design', r.design)}
                    ${row('Engraving', r.engraving)}
                    ${row('Perforation', r.perforation)}
                    ${row(effectiveCatalogOrdLabel, effectiveCatalogOrdValue)}
                    ${row('ORD MI', r.ord_mi)}
                    ${row('ORD SN', r.ord_sn)}
                    ${row('ORD YT', r.ord_yt)}
                    ${row('ORD SG', r.ord_sg)}
                    ${row('Print Run', r.print_run)}
                    ${row('Expiry Date', r.expiry_date)}
                    ${row('Parent Item', r.parent_item)}
                    ${row('Variant', r.variant)}
                    ${row('Overprint Variant', r.overprint_variant)}
                    ${row('Score', r.score)}
                    ${row('Accuracy', r.accuracy)}
                    ${row('List', r.list)}
                    ${row('Quantity', r.quantity)}
                    ${row('Condition', r.condition)}
                    ${row('Public Note', r.public_note)}
                    ${row('Private Note', r.private_note)}
                    ${row('Context', r.context)}
                </table>
            </div>
        </div>
  `;
  if (nextRightPanelHtml !== lastRenderedRightPanelHtml) {
      document.getElementById('rightPanel').innerHTML = nextRightPanelHtml;
      lastRenderedRightPanelHtml = nextRightPanelHtml;
  }

    const sel = document.getElementById('catalogCodeSelect');
    if (sel) {
        if (selectedCode) {
            sel.value = selectedCode;
        } else if (selectedType) {
            sel.value = `__family__${selectedType}`;
        }
    }

    restorePanelScrollPositions();
    restoreSearchFocusState(searchFocusState);
}

function rememberCatalogCode() {
    const l = left[leftIdx];
    if (!l) return;
    const sel = document.getElementById('catalogCodeSelect');
    if (!sel) return;
    const rawValue = String(sel.value || '');
    if (rawValue.startsWith('__family__')) {
        selectedCatalogCodeByLeft[l.rowid] = '';
        selectedCatalogTypeByLeft[l.rowid] = rawValue.slice('__family__'.length);
        return;
    }
    selectedCatalogCodeByLeft[l.rowid] = rawValue;
    const selectedOpt = sel.options[sel.selectedIndex];
    selectedCatalogTypeByLeft[l.rowid] = selectedOpt?.dataset?.cat || '';
}

function prevLeft() {
  if (!left.length) return;
  leftIdx = (leftIdx - 1 + left.length) % left.length;
  render({ preserveRightScroll: true });
}
function nextLeft() {
  if (!left.length) return;
  leftIdx = (leftIdx + 1) % left.length;
  render({ preserveRightScroll: true });
}
function prevRight() {
  const l = left[leftIdx];
  const avail = availableCandidatesForCurrentLeft();
  if (!avail.length) return;
  const key = String(l.rowid);
  const cur = rightIdxByLeft[key] || 0;
  rightIdxByLeft[key] = (cur - 1 + avail.length) % avail.length;
  render();
}
function nextRight() {
  const l = left[leftIdx];
  const avail = availableCandidatesForCurrentLeft();
  if (!avail.length) return;
  const key = String(l.rowid);
  const cur = rightIdxByLeft[key] || 0;
  rightIdxByLeft[key] = (cur + 1) % avail.length;
  render();
}
function assignCurrent() {
  const l = left[leftIdx];
  const r = currentRightCandidate();
    if (!l || !r) return;
    rememberCatalogCode();
  assignedByLeft[l.rowid] = r.colnect_id;
    setMatchStatus(`Assigned rowid=${l.rowid} -> colnect_id=${r.colnect_id} (staged only; click Apply Matches To DB to save)`);
  render();
}
function clearAssignment() {
  const l = left[leftIdx];
  if (!l) return;
  delete assignedByLeft[l.rowid];
    delete selectedCatalogCodeByLeft[l.rowid];
    delete selectedCatalogTypeByLeft[l.rowid];
    setMatchStatus(`Cleared staged assignment for rowid=${l.rowid}`);
  render();
}

function applySuccessfulMatchToLocalLeft(match, candidate, fields) {
    if (!match || !candidate || !fields) return;
    const leftRow = left.find(item => String(item.rowid) === String(match.left_rowid));
    if (!leftRow) return;

    if (fields.replace_sg_number && match.selected_catalog_code && String(match.selected_catalog_code).trim()) {
        leftRow.sg_number = String(match.selected_catalog_code).trim();
        leftRow.catalog_code = String(match.selected_catalog_type || '').trim();
        leftRow.sort_sg_text = normalizeCatalogNumber(leftRow.sg_number).toLowerCase();
    }
    if (fields.update_series && candidate.series) leftRow.series = candidate.series;
    if (fields.update_description && candidate.description) leftRow.description = candidate.description;
    if (fields.update_watermark && candidate.watermark) leftRow.watermark = candidate.watermark;
    if (fields.update_design && candidate.design) leftRow.design = candidate.design;
    if (fields.update_engraving && candidate.engraving) leftRow.engraving = candidate.engraving;
    if (fields.update_perforation && candidate.perforation) leftRow.perforation = candidate.perforation;
    if (fields.update_context && candidate.context) leftRow.context = candidate.context;

    if (fields.update_colnect_links) {
        if (candidate.page_url) leftRow.colnect_page_url = candidate.page_url;
    }

    if (fields.update_colnect_image_url) {
        if (candidate.image_url) leftRow.colnect_image_url = candidate.image_url;
        const remote = String(leftRow.remote_image_url || '').trim();
        if (candidate.image_url && (!remote || remote.includes('colnect.com/stamps/stamp/'))) {
            leftRow.remote_image_url = candidate.image_url;
        }
    }

    if (fields.update_colnect_metadata) {
        leftRow.colnect_id = candidate.colnect_id || leftRow.colnect_id;
        leftRow.colnect_name = candidate.name || leftRow.colnect_name;
        leftRow.colnect_catalog_codes = candidate.catalog_codes_text || leftRow.colnect_catalog_codes;
        leftRow.colnect_country = candidate.country || leftRow.colnect_country;
        leftRow.colnect_width = match.width || candidate.width || leftRow.colnect_width;
        leftRow.colnect_height = match.height || candidate.height || leftRow.colnect_height;
        leftRow.colnect_format = candidate.format || leftRow.colnect_format;
        leftRow.colnect_emission = candidate.emission || leftRow.colnect_emission;
        leftRow.colnect_printing = candidate.printing || leftRow.colnect_printing;
        leftRow.colnect_paper = candidate.paper || leftRow.colnect_paper;
        leftRow.colnect_gum = candidate.gum || leftRow.colnect_gum;
        leftRow.colnect_ord_mi = candidate.ord_mi || leftRow.colnect_ord_mi;
        leftRow.colnect_ord_sn = candidate.ord_sn || leftRow.colnect_ord_sn;
        leftRow.colnect_ord_yt = candidate.ord_yt || leftRow.colnect_ord_yt;
        leftRow.colnect_ord_sg = candidate.ord_sg || leftRow.colnect_ord_sg;
        leftRow.colnect_expiry_date = candidate.expiry_date || leftRow.colnect_expiry_date;
        leftRow.colnect_print_run = candidate.print_run || leftRow.colnect_print_run;
        leftRow.colnect_face_value = candidate.face_value || leftRow.colnect_face_value;
        leftRow.colnect_currency = candidate.currency || leftRow.colnect_currency;
        leftRow.colnect_colors = candidate.colors || leftRow.colnect_colors;
        leftRow.colnect_parent_item = candidate.parent_item || leftRow.colnect_parent_item;
        leftRow.colnect_variant = candidate.variant || leftRow.colnect_variant;
        leftRow.colnect_overprint_variant = candidate.overprint_variant || leftRow.colnect_overprint_variant;
        leftRow.colnect_score = candidate.score || leftRow.colnect_score;
        leftRow.colnect_accuracy = candidate.accuracy || leftRow.colnect_accuracy;
        leftRow.colnect_list = candidate.list || leftRow.colnect_list;
        leftRow.colnect_quantity = candidate.quantity || leftRow.colnect_quantity;
        leftRow.colnect_condition = candidate.condition || leftRow.colnect_condition;
        leftRow.colnect_public_note = candidate.public_note || leftRow.colnect_public_note;
        leftRow.colnect_private_note = candidate.private_note || leftRow.colnect_private_note;
    }

    const leftPath = String(leftRow.image_path || '').trim();
    const leftIsPlaceholder = !leftPath || leftPath.toLowerCase().startsWith('images/no_image');
    if (leftIsPlaceholder && b(candidate.own_image_path)) {
        leftRow.image_path = candidate.own_image_path;
        if (b(candidate.image_abs)) {
            leftRow.image_abs = candidate.image_abs;
        }
    }
    invalidateLeftSearchCache(leftRow);
}

async function applyMatches() {
    const candidateMap = {};
    rightAll.forEach(c => { candidateMap[c.colnect_id] = c; });
    const matches = Object.entries(assignedByLeft).map(([leftRowid, colnectId]) => {
        const candidate = candidateMap[colnectId];
        return {
    left_rowid: Number(leftRowid),
        colnect_id: colnectId,
                selected_catalog_code: selectedCatalogCodeByLeft[leftRowid] || null,
            selected_catalog_type: selectedCatalogTypeByLeft[leftRowid] || null,
                width: candidate?.width || null,
                height: candidate?.height || null
        };
    });

    if (!matches.length) {
        setMatchStatus('No assigned matches selected. Use Assign Candidate first.');
        return;
    }

    const fields = {
        update_series: !!document.getElementById('f_series')?.checked,
        update_description: !!document.getElementById('f_description')?.checked,
        update_watermark: !!document.getElementById('f_watermark')?.checked,
        update_design: !!document.getElementById('f_design')?.checked,
        update_engraving: !!document.getElementById('f_engraving')?.checked,
        update_perforation: !!document.getElementById('f_perforation')?.checked,
        update_context: !!document.getElementById('f_context')?.checked,
        update_colnect_links: !!document.getElementById('f_links')?.checked,
        update_colnect_image_url: !!document.getElementById('f_image_url')?.checked,
        update_colnect_metadata: !!document.getElementById('f_colnect_meta')?.checked,
        replace_sg_number: !!document.getElementById('f_replace_sg')?.checked
    };

  const res = await fetch('/apply-matches', {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ matches, fields })
  });
  const j = await res.json();
        const skippedDetails = Array.isArray(j.skipped_details) ? j.skipped_details : [];
    for (const colnectId of (j.processed_colnect_ids || [])) {
        const appliedMatch = matches.find(m => m.colnect_id === colnectId);
        const appliedCandidate = candidateMap[colnectId];
        applySuccessfulMatchToLocalLeft(appliedMatch, appliedCandidate, fields);
        removeCandidateFromUi(colnectId);
    }
    let statusMsg = `Applied: updated=${j.updated_rows}, skipped=${j.skipped_rows}, errors=${(j.errors||[]).length}`;
    if (skippedDetails.length) {
        statusMsg += ` | first skip: ${skippedDetails[0]}`;
    }
    setMatchStatus(statusMsg);
    const notices = [];
    if (skippedDetails.length) notices.push('Skipped details:\n' + skippedDetails.join('\n'));
    if ((j.errors || []).length) notices.push('Errors:\n' + j.errors.join('\n'));
    if (notices.length) {
        alert(notices.join('\n\n'));
  }
    if ((j.updated_rows || 0) > 0 && typeof reviewPdfFilters?.markDirty === 'function') {
        reviewPdfFilters.markDirty();
    }
    render();
}

// Add Candidate & Base Stamp Editor modal helpers live in compare_left_editor.js.

function confirmDestructiveActionCompare(message, title = 'Permanent deletion warning', confirmLabel = 'Delete permanently') {
    return new Promise(resolve => {
        const dlg = document.createElement('dialog');
        dlg.className = 'destructiveConfirmDialog';
        dlg.innerHTML =
            "<div class='destructiveConfirmHead'></div>" +
            "<div class='destructiveConfirmBody'></div>" +
            "<div class='destructiveConfirmActions'>" +
            "<button type='button' class='btn-subtle destructiveConfirmCancel'>Cancel</button>" +
            "<button type='button' class='danger destructiveConfirmDelete'></button>" +
            "</div>";
        dlg.querySelector('.destructiveConfirmHead').textContent = String(title || '');
        dlg.querySelector('.destructiveConfirmBody').textContent = String(message || '');
        dlg.querySelector('.destructiveConfirmDelete').textContent = String(confirmLabel || '');
        let settled = false;
        const finish = confirmed => {
            if (settled) return;
            settled = true;
            dlg.close();
            dlg.remove();
            resolve(confirmed);
        };
        dlg.querySelector('.destructiveConfirmCancel')?.addEventListener('click', () => finish(false));
        dlg.querySelector('.destructiveConfirmDelete')?.addEventListener('click', () => finish(true));
        dlg.addEventListener('cancel', event => {
            event.preventDefault();
            finish(false);
        }, { once: true });
        dlg.addEventListener('close', () => {
            if (document.body.contains(dlg)) finish(false);
        }, { once: true });
        document.body.appendChild(dlg);
        dlg.showModal();
    });
}

async function deleteCurrentLeft() {
    const currentLeft = left[leftIdx];
    if (!currentLeft) {
        document.getElementById('status').innerText = 'No current left stamp to delete';
        return;
    }

    const warning = currentLeft.colnect_id
        ? `Deleting this left-side base stamp is permanent and cannot be recovered.\n\nLinked Colnect candidate ${currentLeft.colnect_id} will be returned to the right side.\n\nContinue?`
        : 'Delete this left-side base/reference row? This cannot be recovered and is permanent!';
    if (!await confirmDestructiveActionCompare(warning)) return;

    const response = await fetch('/delete-left-stamp', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ rowid: Number(currentLeft.rowid) })
    });
    const payload = await response.json();
    if (!payload.ok) {
        alert(payload.message || 'Delete failed');
        return;
    }

    if (payload.deleted_rowid != null) removeLeftRow(payload.deleted_rowid);
    if (payload.restored_colnect_id) {
        const refreshed = await refreshRightCandidatesRealtime(payload.restored_colnect_id);
        if (!refreshed) setMatchStatus('Candidate restored; press Refresh if right list looks stale.');
    }
    document.getElementById('status').innerText = payload.message || 'Left-side row deleted';
    render();
}

async function clearCurrentLeftColnectLink() {
    const currentLeft = left[leftIdx];
    if (!currentLeft) {
        document.getElementById('status').innerText = 'No current left stamp selected';
        return;
    }
    if (!currentLeft.colnect_id) {
        document.getElementById('status').innerText = 'Current left stamp has no linked Colnect data';
        return;
    }
    if (!await confirmDestructiveActionCompare(
        `Clear linked Colnect data from rowid=${currentLeft.rowid} and return ${currentLeft.colnect_id} to the candidate list?`,
        'Clear Colnect link warning',
        'Clear Colnect link'
    )) return;

    const response = await fetch('/clear-left-colnect-link', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ rowid: Number(currentLeft.rowid) })
    });
    const payload = await response.json();
    if (!payload.ok) {
        alert(payload.message || 'Clear link failed');
        return;
    }

    if (payload.updated_left) upsertLeftRow(payload.updated_left);
    document.getElementById('status').innerText = payload.message || 'Linked Colnect data cleared';
    if (payload.restored_colnect_id) {
        const refreshed = await refreshRightCandidatesRealtime(payload.restored_colnect_id);
        if (!refreshed) setMatchStatus('Candidate restored; press Refresh if right list looks stale.');
    } else {
        render();
    }
}

async function addCurrentColnectAsStamp() {
    const r = currentRightCandidate();
    if (!r) {
        setMatchStatus('No current candidate to add');
        return;
    }

    const assoc = !!document.getElementById('addAssociateImage')?.checked;
    const mode = getSelectedAddImageMode();
    const l = left[leftIdx];

    let uploadDataUrl = null;
    let uploadFilename = null;
    if (assoc && mode === 'upload') {
        const input = document.getElementById('addUploadFile');
        const file = input?.files?.[0] || droppedAddUploadFile;
        if (!file) {
            alert('Choose an image file to upload, or switch image mode.');
            return;
        }
        try {
            uploadDataUrl = await fileToDataUrl(file);
            uploadFilename = file.name || null;
        } catch (e) {
            alert(String(e));
            return;
        }
    }

    const body = {
        colnect_id: r.colnect_id,
        source_left_rowid: l ? Number(l.rowid) : null,
        target_sg_number: document.getElementById('addSg')?.value || r.sg_number || '',
        target_year: Number(document.getElementById('addYear')?.value || r.year || 0),
        target_series: document.getElementById('addSeries')?.value || r.series || '',
        associate_image: assoc,
        image_mode: assoc ? mode : 'none',
        upload_data_url: uploadDataUrl,
        upload_filename: uploadFilename
    };

    const res = await fetch('/add-colnect-stamp', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify(body)
    });
    const j = await res.json();
    if (!j.ok) {
        alert(j.message || 'Add failed');
        return;
    }

    if (j.added_left) {
        left.push(j.added_left);
    }
    if (j.processed_colnect_id) {
        removeCandidateFromUi(j.processed_colnect_id);
        const _ = await refreshRightCandidatesRealtime();
    }
    closeAddDialog();
    setMatchStatus(j.message || 'Added to stamps');
    render();
}

async function deleteCurrentCandidate() {
    const r = currentRightCandidate();
    if (!r) {
        setMatchStatus('No current candidate to delete');
        return;
    }

    const assignedCount = Object.values(assignedByLeft).filter(id => id === r.colnect_id).length;
    const warning = assignedCount
        ? `Delete Colnect candidate ${r.colnect_id}? It is assigned to ${assignedCount} left-side row(s); those assignments will be removed.\n\nUse Undo Delete to restore it.`
        : `Delete Colnect candidate ${r.colnect_id} from the candidate list?\n\nUse Undo Delete to restore it.`;
    if (!await confirmDestructiveActionCompare(warning, 'Delete candidate warning', 'Delete candidate')) return;

    const res = await fetch('/delete-colnect-candidate', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ colnect_id: r.colnect_id })
    });
    const j = await res.json();
    if (!j.ok) {
        alert(j.message || 'Delete failed');
        return;
    }

    const removedAssignments = [];
    Object.keys(assignedByLeft).forEach(k => {
        if (assignedByLeft[k] === r.colnect_id) {
            removedAssignments.push([k, assignedByLeft[k], selectedCatalogCodeByLeft[k] || '', selectedCatalogTypeByLeft[k] || '']);
        }
    });
    deletedCandidatesStack.push({ candidate: r, removedAssignments });

    removeCandidateFromUi(r.colnect_id);
    if (typeof reviewPdfFilters?.markDirty === 'function') {
        reviewPdfFilters.markDirty();
    }
    setMatchStatus(j.message || 'Soft-deleted candidate');
    render();
}

async function undoLastDelete() {
    const last = deletedCandidatesStack.pop();
    if (!last) {
        setMatchStatus('Nothing to undo');
        return;
    }

    const res = await fetch('/undo-colnect-delete', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ colnect_id: last.candidate.colnect_id })
    });
    const j = await res.json();
    if (!j.ok) {
        deletedCandidatesStack.push(last);
        alert(j.message || 'Undo failed');
        return;
    }

    let refreshed = await refreshRightCandidatesRealtime(last.candidate.colnect_id);
    if (!refreshed && !rightAll.some(c => c.colnect_id === last.candidate.colnect_id)) {
        rightAll.push(last.candidate);
    }
    for (const [k, cid, code, catalogType] of last.removedAssignments || []) {
        assignedByLeft[k] = cid;
        if (code) selectedCatalogCodeByLeft[k] = code;
        if (catalogType) selectedCatalogTypeByLeft[k] = catalogType;
    }
    setMatchStatus(j.message || 'Undo complete');
    render();
}

async function closeReviewUi() {
    const statusEl = document.getElementById('status');
    if (window.__closeReviewInFlight === true) {
        if (statusEl) statusEl.innerText = 'Close request already in progress...';
        return;
    }

    // Show a 3-button modal: Generate & Close | Close Only | Cancel
    const CLOSE_PDF_PREF_KEY = 'stampAlbumReviewUiClosePdfEnabled';
    const choice = await new Promise(resolve => {
        const isNativePdf = pdfGenerationDefaults.pdfRenderer === 'native_pdf';
        const pdfEngineReady = isNativePdf || pdfGenerationDefaults.cliConfigured;
        const configDefault = pdfGenerationDefaults.enabledByDefault && pdfEngineReady;
        // Persist the user's last preference across sessions; fall back to config default on first use.
        const savedPref = localStorage.getItem(CLOSE_PDF_PREF_KEY);
        const pdfChecked = pdfEngineReady &&
            (savedPref !== null ? savedPref === 'true' : configDefault);
        const pdfLabelText = isNativePdf
            ? '<span>Generate PDF with built-in <strong>Native PDF</strong> renderer and open it after generation</span>'
            : '<span>Generate PDF with AlbumEasy CLI <code>-c</code> and open it after generation</span>';
        const pdfOptionHtml =
            '<label style="display:flex;align-items:flex-start;gap:0.65em;margin:0 0 1.1em;text-align:left;font-size:0.95em;line-height:1.4">' +
            `<input id="_dlg_pdf" type="checkbox" ${pdfChecked ? 'checked' : ''} ${pdfEngineReady ? '' : 'disabled'} style="margin-top:0.2em" />` +
            pdfLabelText +
            '</label>' +
            (pdfEngineReady
                ? ''
                : '<div style="margin:-0.45em 0 1.1em;text-align:left;color:#8a3b12;font-size:0.9em">AlbumEasy CLI is not configured. Set runtime.albumeasy_cli_path in config.toml or switch runtime.pdf_renderer = "native_pdf" to enable this.</div>');
        const dlg = document.createElement('dialog');
        dlg.style.cssText = [
            'padding:1.8em 2.2em',
            'border-radius:10px',
            'font-family:sans-serif',
            'border:1px solid #bbb',
            'min-width:360px',
            'max-width:520px',
            'text-align:center',
            'box-shadow:0 4px 24px rgba(0,0,0,.25)',
        ].join(';');
        dlg.innerHTML =
            '<h3 style="margin:0 0 0.45em;font-size:1.15em;color:#1b365d">Close Review UI &amp; Exit Program?</h3>' +
            '<p style="margin:0 0 1.0em;font-size:0.92em;color:#475467;line-height:1.45">Choose how you would like to finish your session. Any matches already applied to your database are safely saved.</p>' +
            pdfOptionHtml +
            '<ul style="margin:0 0 1.2em;padding:0.7em 0.9em 0.7em 1.8em;text-align:left;font-size:0.86em;line-height:1.5;color:#344054;background:#f8fafc;border:1px solid #e2e8f0;border-radius:6px">' +
            '<li><strong>Generate &amp; Close:</strong> Builds your updated album files (and creates/opens the PDF if checked above), then exits the program.</li>' +
            '<li><strong>Close Without Generating:</strong> Exits the program immediately without generating new album files.</li>' +
            '<li><strong>Cancel:</strong> Closes this window and returns to your review session.</li>' +
            '</ul>' +
            '<div style="display:flex;gap:0.6em;justify-content:center;flex-wrap:wrap">' +
            '<button id="_dlg_gen" class="btn-pdf">Generate &amp; Close</button>' +
            '<button id="_dlg_cls" class="danger">Close Without Generating</button>' +
            '<button id="_dlg_cxl" class="btn-subtle">Cancel</button>' +
            '</div>';
        document.body.appendChild(dlg);
        dlg.showModal();
        const done = v => {
            const cbChecked = !!dlg.querySelector('#_dlg_pdf')?.checked;
            const generatePdf = v === 'generate' && cbChecked;
            // Persist the checkbox state (even on close/cancel so next open respects it).
            if (v !== 'cancel') {
                try { localStorage.setItem(CLOSE_PDF_PREF_KEY, String(cbChecked)); } catch (_) {}
            }
            dlg.close();
            dlg.remove();
            resolve({ choice: v, generatePdf });
        };
        dlg.querySelector('#_dlg_gen').onclick  = () => done('generate');
        dlg.querySelector('#_dlg_cls').onclick  = () => done('close');
        dlg.querySelector('#_dlg_cxl').onclick  = () => done('cancel');
        dlg.addEventListener('cancel', () => done('cancel')); // Esc key
    });

    if (choice.choice === 'cancel') return;

    const generateAlbum = choice.choice === 'generate';
    const closeBusyMsg = generateAlbum
        ? (choice.generatePdf
            ? 'Generating album text and PDF, then closing Review UI...'
            : 'Generating album text, then closing Review UI...')
        : 'Closing Review UI...';
    window.__closeReviewInFlight = true;
    if (statusEl) statusEl.innerText = closeBusyMsg;
    setOperationBusy(true, closeBusyMsg);

    let j;
    try {
        const res = await fetch('/shutdown', {
            method: 'POST',
            headers: { 'Content-Type': 'application/json' },
            body: JSON.stringify({
                generate_album: generateAlbum,
                generate_pdf: choice.generatePdf,
                start_year: (() => { const v = document.getElementById('reviewPdfStartYear')?.value.trim(); return v ? parseInt(v, 10) : null; })(),
                end_year:   (() => { const v = document.getElementById('reviewPdfEndYear')?.value.trim();   return v ? parseInt(v, 10) : null; })(),
            })
        });

        j = await res.json();
    } catch (e) {
        setOperationBusy(false, '');
        window.__closeReviewInFlight = false;
        if (statusEl) statusEl.innerText = 'Close failed: ' + e;
        alert('Failed to close Review UI: ' + e);
        return;
    }

    setOperationBusy(false, '');
    window.__closeReviewInFlight = false;

    // Build a clear alert: include PDF status (generated, skipped, or failed).
    const parts = [j.message || 'Review UI shutdown request sent.'];
    if (j.generated_output_path) parts.push(`\nOutput: ${j.generated_output_path}`);
    if (choice.generatePdf) {
        if (j.generated_pdf_path) {
            parts.push(`\nPDF: ${j.generated_pdf_path}`);
        } else {
            parts.push('\nPDF generation was requested but no PDF was produced. Check the PDF renderer settings and runtime logs.');
        }
    }
    alert(parts.join(''));

    const makeFileUrl = path => {
        const p = String(path || '').trim();
        if (!p) return '';
        const normalized = p.startsWith('/') ? p : ('/' + p);
        return 'file://' + encodeURI(normalized);
    };

    const outputPath = String(j.generated_output_path || '').trim();
    const pdfPath = String(j.generated_pdf_path || '').trim();
    const outputUrl = makeFileUrl(outputPath);
    const pdfUrl = makeFileUrl(pdfPath);

    const openLinksHtml = [
        outputUrl
            ? `<p><a href="${html(outputUrl)}" target="_blank" rel="noopener">Open generated album text</a><br/><small>${html(outputPath)}</small></p>`
            : '',
        pdfUrl
            ? `<p><a href="${html(pdfUrl)}" target="_blank" rel="noopener">Open generated PDF</a><br/><small>${html(pdfPath)}</small></p>`
            : ''
    ].join('');

    document.body.innerHTML =
        "<div style='font-family:sans-serif;margin:20px;max-width:780px;'>" +
        "<h2>Review UI closed</h2>" +
        `<p>${html(j.message || 'Review UI shutdown request sent.')}</p>` +
        openLinksHtml +
        "<p>You can close this browser tab now.</p>" +
        "</div>";

    // Try to close if this tab was script-opened; if blocked, keep the page with links.
    window.close();
}

async function returnToStartReviewPage() {
    const statusEl = document.getElementById('status');
    const originalText = statusEl?.innerText || 'Ready';
    if (reviewStampWorldRunRequested) {
        const msg = 'Cannot return to country selection while a StampWorld pull is running.';
        if (statusEl) statusEl.innerText = msg;
        alert(msg);
        return;
    }
    if (window.__returnToStartInFlight) {
        if (statusEl) statusEl.innerText = 'Return to Start is already in progress...';
        return;
    }
    window.__returnToStartInFlight = true;

    logRuntimeCompare('return-to-start requested from compare page UI');

    if (statusEl) statusEl.innerText = 'Step 1/2: Switching server mode...';
    setOperationBusy(true, 'Step 1/2: Switching server mode...');

    try {
        const res = await fetch('/return-to-start', {
            method: 'POST',
            headers: { 'Content-Type': 'application/json' },
            body: JSON.stringify({})
        });
        const j = await res.json();
        if (!j.ok) {
            if (statusEl) statusEl.innerText = 'Return to Start failed';
            setOperationBusy(false, '');
            alert(j.message || 'Failed to return to Start Review page.');
            return;
        }

        if (statusEl) statusEl.innerText = 'Step 2/2: Loading country selector...';
        setOperationBusy(true, 'Step 2/2: Loading country selector...');

        const ready = await waitForBootstrapReady(20, 250);
        if (ready) {
            setOperationBusy(true, 'Step 2/2: Loading country selector... Redirecting...');
            await navigateWithFade('/');
            return;
        }

        setOperationBusy(true, 'Step 2/2: Loading country selector... Redirecting with fallback...');
        await navigateWithFade('/');
    } catch (e) {
        if (statusEl) statusEl.innerText = 'Return to Start request failed';
        setOperationBusy(false, '');
        alert('Return to Start request failed: ' + e);
    } finally {
        window.__returnToStartInFlight = false;
        setTimeout(() => {
            if (statusEl) statusEl.innerText = originalText;
        }, 2200);
    }
}

// PDF Action Log & Convert-to-.stampalbum modal helpers live in compare_convert.js.
// Colnect import & candidate refresh helpers live in compare_colnect_import.js.
// Per-Stamp Native PDF Style modal helpers live in compare_stamp_style.js.
// Optional DB Upgrade & Backup Restore helpers live in compare_db_admin.js.

const STAMP_DRAG_MIME = 'application/x-stampalbum-image';
let droppedLeftEditorUploadFile = null;
let droppedAddUploadFile = null;
let quickUploadTargetSide = null;

function isLikelyImageFile(file) {
    if (!file) return false;
    const type = String(file.type || '').toLowerCase();
    if (type.startsWith('image/')) return true;
    const name = String(file.name || '').toLowerCase();
    return /\.(png|jpe?g|webp|gif|bmp|tiff?|ico)$/.test(name);
}

function extractImageUrlFromHtmlSnippet(htmlText) {
    if (!b(htmlText)) return '';
    const raw = String(htmlText);
    const len = raw.length;
    const isWs = (ch) => ch === ' ' || ch === '\t' || ch === '\n' || ch === '\r' || ch === '\f';
    let i = 0;
    while (i < len) {
        const lt = raw.indexOf('<', i);
        if (lt === -1) return '';
        const next4 = raw.slice(lt, lt + 4).toLowerCase();
        const afterName = lt + 4 < len ? raw[lt + 4] : '';
        if (next4 !== '<img' || (afterName && !isWs(afterName) && afterName !== '/' && afterName !== '>')) {
            i = lt + 1;
            continue;
        }
        let pos = lt + 4;
        while (pos < len) {
            while (pos < len && isWs(raw[pos])) pos += 1;
            if (pos >= len) return '';
            if (raw[pos] === '>') {
                pos += 1;
                break;
            }
            if (raw[pos] === '/') {
                pos += 1;
                continue;
            }
            const nameStart = pos;
            while (pos < len && !isWs(raw[pos]) && raw[pos] !== '=' && raw[pos] !== '>' && raw[pos] !== '/') {
                pos += 1;
            }
            const attrName = raw.slice(nameStart, pos).toLowerCase();
            while (pos < len && isWs(raw[pos])) pos += 1;
            let attrVal = '';
            if (pos < len && raw[pos] === '=') {
                pos += 1;
                while (pos < len && isWs(raw[pos])) pos += 1;
                if (pos < len && (raw[pos] === '"' || raw[pos] === "'")) {
                    const quote = raw[pos];
                    pos += 1;
                    const valStart = pos;
                    const endQuote = raw.indexOf(quote, pos);
                    if (endQuote === -1) {
                        attrVal = raw.slice(valStart);
                        pos = len;
                    } else {
                        attrVal = raw.slice(valStart, endQuote);
                        pos = endQuote + 1;
                    }
                } else {
                    const valStart = pos;
                    while (pos < len && !isWs(raw[pos]) && raw[pos] !== '>') {
                        pos += 1;
                    }
                    attrVal = raw.slice(valStart, pos);
                }
            }
            if (attrName === 'src' && attrVal) {
                const decoded = attrVal.trim().replace(/&(?:amp|#38|#x26);/gi, '&');
                const safe = safeImageSrc(decoded);
                if (safe) return safe;
            }
        }
        i = pos;
    }
    return '';
}

function extractFirstUrlFromUriList(uriList) {
    if (!b(uriList)) return '';
    const lines = String(uriList).split(/\r?\n/);
    for (const rawLine of lines) {
        const line = rawLine.trim();
        if (!line || line.startsWith('#')) continue;
        return line;
    }
    return '';
}

function extractDroppedImagePayload(dataTransfer) {
    if (!dataTransfer) return null;

    // 1. Cross-panel drag inside Review UI
    try {
        const rawCustom = dataTransfer.getData(STAMP_DRAG_MIME);
        if (b(rawCustom)) {
            const parsed = JSON.parse(rawCustom);
            if (parsed && (parsed.side === 'left' || parsed.side === 'right')) {
                return {
                    kind: 'panel',
                    fromSide: parsed.side,
                    imagePath: String(parsed.imagePath || '').trim(),
                    imageUrl: String(parsed.imageUrl || '').trim(),
                    label: parsed.side === 'left' ? 'the Left (Base Stamp) image' : 'the Right (Colnect Candidate) image'
                };
            }
        }
    } catch (_) {}

    // 2. Local image file dropped from Finder/Explorer
    const files = dataTransfer.files;
    if (files && files.length > 0) {
        for (let i = 0; i < files.length; i++) {
            const f = files[i];
            if (isLikelyImageFile(f)) {
                return { kind: 'file', file: f, label: f.name || 'dropped image file' };
            }
        }
        return { kind: 'unsupported_file', label: files[0]?.name || 'file' };
    }

    // 3. Image dragged from another browser tab or web page
    let candidateUrl = extractImageUrlFromHtmlSnippet(dataTransfer.getData('text/html'));
    if (!candidateUrl) {
        candidateUrl = extractFirstUrlFromUriList(dataTransfer.getData('text/uri-list'));
    }
    if (!candidateUrl) {
        const plain = String(dataTransfer.getData('text/plain') || '').trim();
        if (/^(https?:\/\/|data:image\/)/i.test(plain)) {
            candidateUrl = plain;
        }
    }

    if (candidateUrl) {
        if (/^data:image\//i.test(candidateUrl)) {
            return { kind: 'data_url', dataUrl: candidateUrl, label: 'dragged browser image' };
        }
        try {
            const u = new URL(candidateUrl, window.location.href);
            if (u.origin === window.location.origin && u.pathname === '/image') {
                const absPath = u.searchParams.get('path') || '';
                const norm = absPath.replace(/\\/g, '/');
                const idx = norm.lastIndexOf('/images/');
                if (idx >= 0) {
                    const rel = norm.slice(idx + 1);
                    return { kind: 'album_path', imagePath: rel, label: rel };
                }
            }
            if (u.protocol === 'http:' || u.protocol === 'https:') {
                const shortName = u.pathname.split('/').filter(Boolean).pop() || u.hostname;
                return { kind: 'url', imageUrl: u.href, label: shortName };
            }
        } catch (_) {}
    }

    return null;
}

function setImgboxUploadingState(side, uploading, text) {
    const panelId = side === 'left' ? 'leftPanel' : 'rightPanel';
    const box = document.querySelector(`#${panelId} .imgbox-droppable[data-drop-side="${side}"]`);
    if (!box) return;
    box.classList.remove('is-dragover');
    box.classList.toggle('is-uploading', !!uploading);
    const overlay = box.querySelector('.imgbox-drop-overlay');
    if (overlay && uploading) {
        overlay.innerHTML = `<span>${html(text || 'Saving image\u2026')}</span><small>Validating and writing to album images/</small>`;
    }
}

async function handlePanelImageDrop(side, payload) {
    if (!payload) {
        setMatchStatus('Could not detect an image from that drop. Try dropping a local image file or dragging directly from an image.');
        return;
    }
    if (payload.kind === 'unsupported_file') {
        alert(`"${payload.label}" does not appear to be a supported image file (PNG, JPG, WebP, GIF, BMP, or TIFF).`);
        return;
    }
    if (payload.kind === 'panel' && payload.fromSide === side) {
        return;
    }

    const l = (Array.isArray(left) && leftIdx >= 0 && leftIdx < left.length) ? left[leftIdx] : null;
    const r = currentRightCandidate();

    if (side === 'left' && !l) {
        setMatchStatus('No current Base Stamp selected to receive an image.');
        return;
    }
    if (side === 'right' && !r) {
        setMatchStatus('No current Colnect Candidate selected to receive an image.');
        return;
    }

    const hasExisting = side === 'left'
        ? (b(l.image_abs) || b(l.stampworld_image_url))
        : (b(r.image_abs) || b(r.image_url));

    if (hasExisting) {
        const targetLabel = side === 'left'
            ? `Base Stamp #${fmt(l.sg_number) || l.rowid}`
            : `Colnect Candidate #${fmt(r.colnect_id)}`;
        const sourceDesc = payload.label || 'the dropped image';
        const ok = window.confirm(
            `Replace the existing image on ${targetLabel} with ${sourceDesc}?\n\nThe new image will be saved into this album's images/ folder.`
        );
        if (!ok) return;
    }

    const reqBody = side === 'left'
        ? { rowid: Number(l.rowid) }
        : { colnect_id: String(r.colnect_id || '') };

    try {
        if (payload.kind === 'file') {
            setImgboxUploadingState(side, true, 'Reading dropped image\u2026');
            reqBody.upload_data_url = await fileToDataUrl(payload.file);
            reqBody.upload_filename = payload.file.name || 'upload.png';
        } else if (payload.kind === 'data_url') {
            setImgboxUploadingState(side, true, 'Saving dropped image\u2026');
            reqBody.upload_data_url = payload.dataUrl;
            reqBody.upload_filename = 'dropped.png';
        } else if (payload.kind === 'album_path') {
            setImgboxUploadingState(side, true, 'Linking album image\u2026');
            reqBody.source_image_path = payload.imagePath;
        } else if (payload.kind === 'panel') {
            setImgboxUploadingState(side, true, 'Copying image across panels\u2026');
            if (b(payload.imagePath)) {
                reqBody.source_image_path = payload.imagePath;
            } else if (b(payload.imageUrl)) {
                reqBody.image_url = payload.imageUrl;
            } else {
                setImgboxUploadingState(side, false);
                alert('The dragged panel does not have a transferable image source.');
                return;
            }
        } else if (payload.kind === 'url') {
            setImgboxUploadingState(side, true, 'Downloading image from browser link\u2026');
            reqBody.image_url = payload.imageUrl;
        } else {
            return;
        }

        const endpoint = side === 'left' ? '/api/upload-left-image' : '/api/upload-right-image';
        const res = await fetch(endpoint, {
            method: 'POST',
            headers: { 'Content-Type': 'application/json' },
            body: JSON.stringify(reqBody)
        });
        let j = await res.json();
        if (res.ok && j && j.ok && j.pending && j.job_id) {
            const jobId = String(j.job_id);
            const maxPolls = 180; // ~45s at 250ms intervals (>25s backend end-to-end deadline)
            for (let attempt = 0; attempt < maxPolls; attempt++) {
                await new Promise(resolve => setTimeout(resolve, 250));
                const pollRes = await fetch(`/api/image-upload-status?job_id=${encodeURIComponent(jobId)}`);
                const pollData = await pollRes.json();
                j = pollData;
                if (!pollRes.ok || !pollData || !pollData.ok || !pollData.pending) {
                    break;
                }
            }
            if (j && j.pending) {
                setImgboxUploadingState(side, false);
                const errMsg = 'Image download timed out while waiting for the remote host.';
                setMatchStatus(`Image update failed: ${errMsg}`);
                alert(errMsg);
                return;
            }
        }
        if (!res.ok || !j || !j.ok) {
            setImgboxUploadingState(side, false);
            const errMsg = (j && j.message) || 'Image upload failed.';
            setMatchStatus(`Image update failed: ${errMsg}`);
            alert(errMsg);
            return;
        }

        if (side === 'left') {
            if (j.updated_left) {
                const idx = left.findIndex(item => Number(item.rowid) === Number(j.updated_left.rowid));
                if (idx >= 0) {
                    left[idx] = j.updated_left;
                }
            }
            setMatchStatus(j.message || 'Updated Base Stamp image.');
            render({ preserveRightScroll: true });
        } else {
            const target = rightAll.find(item => String(item.colnect_id) === String(j.colnect_id));
            if (target) {
                target.image_path = j.image_path || target.image_path;
                target.own_image_path = j.image_path || target.own_image_path;
                target.image_abs = j.image_abs || target.image_abs;
            }
            setMatchStatus(j.message || 'Updated Colnect Candidate image.');
            render({ preserveRightScroll: true });
        }
    } catch (err) {
        setImgboxUploadingState(side, false);
        const msg = `Image update failed: ${String(err)}`;
        setMatchStatus(msg);
        alert(msg);
    }
}

function openQuickImagePickerForSide(side) {
    const input = document.getElementById('reviewQuickImageFileInput');
    if (!input) return;
    quickUploadTargetSide = side;
    input.value = '';
    input.click();
}

function assignFileToModalInput(inputEl, file, hintEl, storeFn) {
    if (!file) return;
    if (!isLikelyImageFile(file)) {
        alert(`"${file.name || 'file'}" does not appear to be a supported image file.`);
        return;
    }
    storeFn(file);
    try {
        if (typeof DataTransfer === 'function' && inputEl) {
            const dt = new DataTransfer();
            dt.items.add(file);
            inputEl.files = dt.files;
        }
    } catch (_) {
        // Fallback variable stored via storeFn will still be used on submit.
    }
    if (hintEl) {
        hintEl.textContent = `Selected: ${file.name} (${Math.max(1, Math.round(file.size / 1024))} KB) — drop another image to replace.`;
    }
}

function wireModalDropZone(zoneId, inputId, hintId, onFileSelected) {
    const zone = document.getElementById(zoneId);
    const input = document.getElementById(inputId);
    const hint = document.getElementById(hintId);
    if (!zone || !input) return;

    input.addEventListener('change', () => {
        const f = input.files?.[0] || null;
        onFileSelected(f);
        if (hint) {
            hint.textContent = f
                ? `Selected: ${f.name} (${Math.max(1, Math.round(f.size / 1024))} KB) — drop another image to replace.`
                : 'Drop an image file here, or click Choose File above.';
        }
    });

    zone.addEventListener('dragenter', (e) => {
        e.preventDefault();
        e.stopPropagation();
        zone.classList.add('is-dragover');
    });
    zone.addEventListener('dragover', (e) => {
        e.preventDefault();
        e.stopPropagation();
        if (e.dataTransfer) e.dataTransfer.dropEffect = 'copy';
        zone.classList.add('is-dragover');
    });
    zone.addEventListener('dragleave', (e) => {
        if (e.relatedTarget && zone.contains(e.relatedTarget)) return;
        zone.classList.remove('is-dragover');
    });
    zone.addEventListener('drop', (e) => {
        e.preventDefault();
        e.stopPropagation();
        zone.classList.remove('is-dragover');
        const f = e.dataTransfer?.files?.[0] || null;
        if (f) {
            assignFileToModalInput(input, f, hint, onFileSelected);
        }
    });
}

function wireComparePanelImageDrop(panelId, side) {
    const panel = document.getElementById(panelId);
    if (!panel) return;

    panel.addEventListener('dragstart', (e) => {
        const img = e.target?.closest?.('.imgbox-droppable img[data-drag-side]');
        if (!img || !e.dataTransfer) return;
        const dragSide = img.getAttribute('data-drag-side') || side;
        const payload = {
            side: dragSide,
            imagePath: img.getAttribute('data-image-path') || '',
            imageUrl: img.getAttribute('data-image-url') || ''
        };
        try {
            e.dataTransfer.setData(STAMP_DRAG_MIME, JSON.stringify(payload));
            e.dataTransfer.effectAllowed = 'copy';
        } catch (_) {}
    });

    panel.addEventListener('dragenter', (e) => {
        const box = e.target?.closest?.('.imgbox-droppable');
        if (!box) return;
        e.preventDefault();
        box.classList.add('is-dragover');
    });

    panel.addEventListener('dragover', (e) => {
        const box = e.target?.closest?.('.imgbox-droppable');
        if (!box) return;
        e.preventDefault();
        if (e.dataTransfer) e.dataTransfer.dropEffect = 'copy';
        box.classList.add('is-dragover');
    });

    panel.addEventListener('dragleave', (e) => {
        const box = e.target?.closest?.('.imgbox-droppable');
        if (!box) return;
        if (e.relatedTarget && box.contains(e.relatedTarget)) return;
        box.classList.remove('is-dragover');
    });

    panel.addEventListener('drop', (e) => {
        const box = e.target?.closest?.('.imgbox-droppable');
        if (!box) return;
        e.preventDefault();
        e.stopPropagation();
        box.classList.remove('is-dragover');
        const dropSide = box.getAttribute('data-drop-side') || side;
        const payload = extractDroppedImagePayload(e.dataTransfer);
        handlePanelImageDrop(dropSide, payload);
    });

    panel.addEventListener('click', (e) => {
        const btn = e.target?.closest?.('.imgbox-hover-pill[data-quick-upload-side]');
        if (btn) {
            e.preventDefault();
            e.stopPropagation();
            const targetSide = btn.getAttribute('data-quick-upload-side') || side;
            openQuickImagePickerForSide(targetSide);
            return;
        }
        const emptyBox = e.target?.closest?.('.imgbox-droppable[data-has-image="0"]');
        if (emptyBox) {
            e.preventDefault();
            const targetSide = emptyBox.getAttribute('data-drop-side') || side;
            openQuickImagePickerForSide(targetSide);
        }
    });
}

function initImageDragAndDrop() {
    wireComparePanelImageDrop('leftPanel', 'left');
    wireComparePanelImageDrop('rightPanel', 'right');

    const quickInput = document.getElementById('reviewQuickImageFileInput');
    if (quickInput) {
        quickInput.addEventListener('change', () => {
            const file = quickInput.files?.[0] || null;
            const side = quickUploadTargetSide;
            quickUploadTargetSide = null;
            quickInput.value = '';
            if (!file || (side !== 'left' && side !== 'right')) return;
            handlePanelImageDrop(side, {
                kind: isLikelyImageFile(file) ? 'file' : 'unsupported_file',
                file,
                label: file.name || 'selected image'
            });
        });
    }

    wireModalDropZone('leftEditorUploadDropZone', 'leftEditorUploadFile', 'leftEditorUploadDropHint', (f) => {
        droppedLeftEditorUploadFile = f;
        if (f) {
            const uploadRadio = document.getElementById('leftModeUpload');
            if (uploadRadio) uploadRadio.checked = true;
            toggleLeftEditorImageOptions();
        }
    });
    wireModalDropZone('addUploadDropZone', 'addUploadFile', 'addUploadDropHint', (f) => {
        droppedAddUploadFile = f;
        if (f) {
            const assoc = document.getElementById('addAssociateImage');
            if (assoc) assoc.checked = true;
            const uploadRadio = document.querySelector("input[name='addImageMode'][value='upload']");
            if (uploadRadio) uploadRadio.checked = true;
            toggleAddImageOptions();
        }
    });

    // Prevent the browser from navigating away if a collector misses the drop zone slightly.
    window.addEventListener('dragover', (e) => {
        if (e.dataTransfer && Array.from(e.dataTransfer.types || []).includes('Files')) {
            e.preventDefault();
        }
    });
    window.addEventListener('drop', (e) => {
        if (e.dataTransfer && Array.from(e.dataTransfer.types || []).includes('Files')) {
            e.preventDefault();
        }
    });
}

function openCurrentLeftSeriesNote() {
    const cur = (Array.isArray(left) && leftIdx >= 0 && leftIdx < left.length) ? left[leftIdx] : null;
    const seriesName = cur ? String(cur.series || '').trim() : '';
    if (typeof openSeriesNoteShortcut === 'function') {
        openSeriesNoteShortcut(seriesName);
    }
}

// Screen boot entrypoint invoked by compare.rs after all compare_*.js controllers load.
function initCompareScreen() {
    if (document.body) {
        document.body.classList.add('pageEnter');
        setTimeout(() => document.body.classList.remove('pageEnter'), 260);
    }

    const seriesToggle = document.getElementById('f_series');
    if (seriesToggle) {
      seriesToggle.checked = checkboxDefaults.f_series;
      seriesToggle?.addEventListener('change', () => {
        seriesToggle.dataset.userTouched = '1';
      });
    }

    // Apply all checkbox defaults from config
    for (const [checkboxId, checked] of Object.entries(checkboxDefaults)) {
      const el = document.getElementById(checkboxId);
      if (el) {
        el.checked = checked;
        el?.addEventListener('change', () => {
          el.dataset.userTouched = '1';
        });
      }
    }

    try {
        const storedCatalog = String(localStorage.getItem(countryCatalogStorageKey) || '').toLowerCase();
        countryDefaultCatalogCode = normalizeCatalogCodeForUi(storedCatalog)
            || normalizeCatalogCodeForUi(configDefaultCatalogCode)
            || inferInitialCatalogCodeFromLeftRows()
            || 'sg';
    } catch (_) {
        countryDefaultCatalogCode = normalizeCatalogCodeForUi(configDefaultCatalogCode)
            || inferInitialCatalogCodeFromLeftRows()
            || 'sg';
    }

    try {
        sortModeDefault = normalizeSortMode(String(localStorage.getItem(sortModeDefaultStorageKey) || configDefaultSortMode));
    } catch (_) {
        sortModeDefault = normalizeSortMode(configDefaultSortMode);
    }
    sortMode = sortModeDefault;

    try {
        pdfSortModeDefault = normalizeSortMode(String(localStorage.getItem(pdfSortModeDefaultStorageKey) || configDefaultSortMode));
    } catch (_) {
        pdfSortModeDefault = normalizeSortMode(configDefaultSortMode);
    }
    pdfSortMode = pdfSortModeDefault;

    const defaultCatalogSelect = document.getElementById('defaultCatalogSelect');
    if (defaultCatalogSelect) {
        defaultCatalogSelect.value = normalizeCatalogCodeForUi(countryDefaultCatalogCode) || getEffectiveDefaultCatalogCode();
        if (!defaultCatalogSelect.value) defaultCatalogSelect.value = getEffectiveDefaultCatalogCode();
    }

    const reviewColnectDirPathEl = document.getElementById('reviewColnectDirPath');
    if (reviewColnectDirPathEl) reviewColnectDirPathEl.textContent = reviewColnectDir || '(unknown)';
    const reviewColnectCopyCountBadgeEl = document.getElementById('reviewColnectCopyCountBadge');
    if (reviewColnectCopyCountBadgeEl) reviewColnectCopyCountBadgeEl.textContent = 'Files: ' + reviewColnectFileCount;

    const reviewPdfAlwaysShowEl = document.getElementById('reviewPdfAlwaysShow');
    if (reviewPdfAlwaysShowEl) {
        try {
            reviewPdfAlwaysShowEl.checked = localStorage.getItem(reviewPdfAlwaysOpenStorageKey) === '1';
        } catch (_) {
            reviewPdfAlwaysShowEl.checked = false;
        }
    }
    updatePdfPreviewControls();
    restorePdfUiState();
    initReviewStampWorldPanel();
    stampworldCountryUrl.load(reviewCountryName);
    initReviewPdfYearInputs();
    reviewPdfFilters.init();

    const sortModeSelect = document.getElementById('sortMode');
    if (sortModeSelect) sortModeSelect.value = sortMode;
    const reviewPdfSortModeSelect = document.getElementById('reviewPdfSortMode');
    if (reviewPdfSortModeSelect) reviewPdfSortModeSelect.value = pdfSortMode;
    updateSortDefaultButtons();
    const showImagelessLeftToggle = document.getElementById('f_show_imageless_left');
    if (showImagelessLeftToggle) showImagelessLeftToggle.checked = showImagelessLeftRowsDefault;
    sortLeftRows(left[leftIdx]?.rowid);

    ensureCopyableAlertDialogCompare();
    try {
        const v = localStorage.getItem(runtimeLogCompareVisibleStorageKey);
        const cb = document.getElementById('showRuntimeLogCompare');
        if (cb && (v === '0' || v === '1')) cb.checked = v === '1';
    } catch (_) {}
    applyRuntimeLogVisibilityCompare();
    startRuntimeLogPollingCompare();
    updatePdfActionLogUi();
    if (typeof applyAlbumFormatStatus === 'function') {
        applyAlbumFormatStatus(payload.album_format_status || null);
    }
    if (typeof refreshAlbumFormatStatus === 'function') {
        refreshAlbumFormatStatus();
    }
    startBackendHealthPollingCompare();
    document.getElementById('reviewSwStartYear')?.addEventListener('change', updateReviewStampWorldCommand);
    document.getElementById('reviewSwEndYear')?.addEventListener('change', updateReviewStampWorldCommand);
    document.getElementById('reviewSwPreset')?.addEventListener('change', updateReviewStampWorldCommand);
    document.getElementById('reviewSwExtraFlags')?.addEventListener('input', updateReviewStampWorldCommand);

    initCollapsibleSections();
    initCompareScrollSync();
    initImageDragAndDrop();
    render();
    checkDbUpgradeStatus(true);
    loadDbBackupsStatus();
    if (typeof refreshTextBlocksBadge === 'function') {
        refreshTextBlocksBadge();
    }
}
