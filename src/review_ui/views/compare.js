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
let runtimeLogCompareTimer = null;
let backendHealthCompareTimer = null;
let backendHealthCompareFailures = 0;
let backendHealthCompareCheckInFlight = false;
let backendCompareMarkedDisconnected = false;
let backendCompareRecoveredReloadPending = false;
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

function setReconnectBannerCompare(visible, title, text, recovered) {
    const banner = document.getElementById('reconnectBannerCompare');
    const titleEl = document.getElementById('reconnectBannerCompareTitle');
    const textEl = document.getElementById('reconnectBannerCompareText');
    const metaEl = document.getElementById('reconnectBannerCompareMeta');
    if (!banner || !titleEl || !textEl || !metaEl) return;
    titleEl.innerText = title || 'Connection lost, retrying...';
    textEl.innerText = text || '{backend_not_responding_message}';
    metaEl.innerText = visible ? ('Checks every ' + Math.round(backendHealthComparePollMs / 1000) + 's') : '';
    banner.classList.toggle('show', !!visible);
    banner.classList.toggle('recovered', !!recovered);
}

async function fetchBackendHealthCompare() {
    const controller = typeof AbortController !== 'undefined' ? new AbortController() : null;
    const timeoutId = controller ? setTimeout(() => controller.abort(), 4000) : null;
    try {
        const res = await fetch('/health', { cache: 'no-store', signal: controller ? controller.signal : undefined });
        if (!res.ok) throw new Error('HTTP ' + res.status);
        const j = await res.json();
        if (!j || j.ok !== true) throw new Error('invalid health response');
        return j;
    } finally {
        if (timeoutId) clearTimeout(timeoutId);
    }
}

async function checkBackendHealthCompare() {
    if (window.__reviewPdfRequestInFlight === true) {
        backendHealthCompareFailures = 0;
        return;
    }
    if (backendHealthCompareCheckInFlight) return;
    backendHealthCompareCheckInFlight = true;
    try {
        await fetchBackendHealthCompare();
        backendHealthCompareFailures = 0;
        if (backendCompareMarkedDisconnected && !backendCompareRecoveredReloadPending) {
            backendCompareRecoveredReloadPending = true;
            setReconnectBannerCompare(true, 'Connection restored', 'The backend is responding again. Reloading this page now.', true);
            setTimeout(() => {
                allowUnloadWithoutPrompt = true;
                window.location.reload();
            }, 900);
        } else if (!backendCompareRecoveredReloadPending) {
            setReconnectBannerCompare(false, '', '', false);
        }
        backendCompareMarkedDisconnected = false;
    } catch (_) {
        backendHealthCompareFailures += 1;
        if (backendHealthCompareFailures >= backendHealthCompareFailureThreshold) {
            backendCompareMarkedDisconnected = true;
            backendCompareRecoveredReloadPending = false;
            setReconnectBannerCompare(
                true,
                'Connection lost, retrying...',
                   '{backend_not_responding_message}',
                false
            );
        }
    } finally {
        backendHealthCompareCheckInFlight = false;
    }
}

function startBackendHealthPollingCompare() {
    if (backendHealthCompareTimer) clearInterval(backendHealthCompareTimer);
    checkBackendHealthCompare();
    backendHealthCompareTimer = setInterval(checkBackendHealthCompare, backendHealthComparePollMs);
    window.addEventListener('online', checkBackendHealthCompare);
    document.addEventListener('visibilitychange', () => {
        if (!document.hidden) checkBackendHealthCompare();
    });
}

function retryBackendHealthCheckCompare() {
    checkBackendHealthCompare();
}

function isRuntimeLogVisibleCompare() {
    const cb = document.getElementById('showRuntimeLogCompare');
    return cb ? !!cb.checked : true;
}

function applyRuntimeLogVisibilityCompare() {
    const body = document.getElementById('runtimeLogCompareBody');
    if (!body) return;
    body.style.display = isRuntimeLogVisibleCompare() ? '' : 'none';
}

function toggleRuntimeLogVisibilityCompare() {
    applyRuntimeLogVisibilityCompare();
    try {
        localStorage.setItem(runtimeLogCompareVisibleStorageKey, isRuntimeLogVisibleCompare() ? '1' : '0');
    } catch (_) {}
}

function copyTextToClipboardCompare(text) {
    if (navigator.clipboard && navigator.clipboard.writeText) {
        return navigator.clipboard.writeText(text);
    }
    return new Promise((resolve, reject) => {
        try {
            const ta = document.createElement('textarea');
            ta.value = text;
            ta.style.position = 'fixed';
            ta.style.left = '-9999px';
            document.body.appendChild(ta);
            ta.focus();
            ta.select();
            document.execCommand('copy');
            document.body.removeChild(ta);
            resolve();
        } catch (e) {
            reject(e);
        }
    });
}

function ensureCopyableAlertDialogCompare() {
    if (document.getElementById('copyAlertDialogCompare')) return;
    const dlg = document.createElement('dialog');
    dlg.id = 'copyAlertDialogCompare';
    dlg.style.maxWidth = '760px';
    dlg.style.width = '92vw';
    dlg.innerHTML =
        "<div style='display:flex;flex-direction:column;gap:10px;'>" +
        "<h3 id='copyAlertTitleCompare' style='margin:0;'>Message</h3>" +
        "<textarea id='copyAlertTextCompare' readonly style='width:100%;min-height:180px;resize:vertical;padding:8px;border:1px solid #c8d5e2;border-radius:8px;font-family:monospace;font-size:12px;'></textarea>" +
        "<div style='display:flex;gap:8px;justify-content:flex-end;'>" +
        "<button id='copyAlertCopyBtnCompare' class='btn-refresh'>Copy</button>" +
        "<button id='copyAlertCloseBtnCompare' class='btn-subtle'>Close</button>" +
        "</div></div>";
    document.body.appendChild(dlg);
    dlg.querySelector('#copyAlertCloseBtnCompare').addEventListener('click', () => dlg.close());
    dlg.querySelector('#copyAlertCopyBtnCompare').addEventListener('click', async () => {
        const text = dlg.querySelector('#copyAlertTextCompare')?.value || '';
        try {
            await copyTextToClipboardCompare(text);
        } catch (_) {}
    });
}

function showCopyableAlertCompare(message, title) {
    ensureCopyableAlertDialogCompare();
    const dlg = document.getElementById('copyAlertDialogCompare');
    const titleEl = document.getElementById('copyAlertTitleCompare');
    const textEl = document.getElementById('copyAlertTextCompare');
    if (!dlg || !textEl || !titleEl) return;
    titleEl.innerText = title || 'Message';
    textEl.value = String(message || '');
    if (!dlg.open) dlg.showModal();
    textEl.focus();
    textEl.select();
}

window.alert = function(message) {
    showCopyableAlertCompare(message, 'Message');
};

async function refreshRuntimeLogCompare() {
    try {
        if (!isRuntimeLogVisibleCompare()) return;
        const r = await fetch('/runtime-log');
        const j = await r.json();
        const box = document.getElementById('runtimeLogCompare');
        if (!box) return;
        const lines = Array.isArray(j?.lines) ? j.lines : [];
        const atBottom = (box.scrollTop + box.clientHeight + 20) >= box.scrollHeight;
        box.value = lines.join('\n');
        if (atBottom) box.scrollTop = box.scrollHeight;

        if ((reviewStampWorldRunRequested || reviewStampWorldRunPollTimer) && !reviewStampWorldStatusSyncInFlight) {
            reviewStampWorldStatusSyncInFlight = true;
            try {
                await pollReviewStampWorldStatus();
            } finally {
                reviewStampWorldStatusSyncInFlight = false;
            }
        }
    } catch (_) {}
}

function startRuntimeLogPollingCompare() {
    if (runtimeLogCompareTimer) clearInterval(runtimeLogCompareTimer);
    refreshRuntimeLogCompare();
    runtimeLogCompareTimer = setInterval(refreshRuntimeLogCompare, 1200);
}

async function copyRuntimeLogCompare() {
    const box = document.getElementById('runtimeLogCompare');
    const statusEl = document.getElementById('status');
    if (!box) return;
    try {
        await copyTextToClipboardCompare(box.value || '');
        if (statusEl) statusEl.innerText = 'Runtime log copied to clipboard.';
    } catch (e) {
        if (statusEl) statusEl.innerText = 'Failed to copy runtime log: ' + e;
    }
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
        const url = `/api/fresh-left?show_no_image=${showNoImage ? '1' : '0'}`;
        const res = await fetch(url, { cache: 'no-store' });
        if (!res.ok) {
            logRuntimeCompare(`Failed to reload left rows: HTTP ${res.status}`);
            return false;
        }
        const freshLeft = await res.json();
        if (Array.isArray(freshLeft)) {
            const currentRowid = preferredRowid || left[leftIdx]?.rowid;
            left = freshLeft;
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

function defaultCatalogFamilyOptions() {
    return [
        { code: 'afa', label: 'AFA number', count: 117404 },
        { code: 'afm', label: 'Afinsa-Mundifil', count: 17227 },
        { code: 'ank', label: 'ANK', count: 8320 },
        { code: 'barefoot', label: 'Barefoot', count: 18178 },
        { code: 'belaruspost', label: 'Belarus post Inc.', count: 2534 },
        { code: 'belgium', label: 'Belgium', count: 26789 },
        { code: 'bertossa', label: 'Bertossa', count: 2689 },
        { code: 'bolaffi', label: 'Bolaffi', count: 2354 },
        { code: 'bw', label: 'Brusden-White', count: 1319 },
        { code: 'bustamante', label: 'Bustamante', count: 2952 },
        { code: 'campbellpaterson', label: 'Campbell Paterson', count: 6975 },
        { code: 'cps', label: 'Chilean Philatelic Society', count: 3018 },
        { code: 'css', label: 'China Stamp Society', count: 3271 },
        { code: 'ciardi', label: 'Ciardi', count: 7451 },
        { code: 'col', label: 'Colnect codes', count: 449649 },
        { code: 'croatianpost', label: 'Croatian post Inc.', count: 1648 },
        { code: 'dainippon', label: 'Dai Nippon', count: 1610 },
        { code: 'durland', label: 'Durland', count: 7995 },
        { code: 'edifil', label: 'Edifil', count: 15019 },
        { code: 'facit', label: 'Facit', count: 7964 },
        { code: 'farahbakhsh', label: 'Farahbakhsh', count: 4292 },
        { code: 'forbin', label: 'Forbin', count: 9104 },
        { code: 'gotigjalil', label: 'G\u00f6tig and Jalil', count: 5772 },
        { code: 'gz', label: 'Gz (Cefiloza)', count: 9869 },
        { code: 'hectormena', label: 'Hector Mena', count: 202 },
        { code: 'hibernian', label: 'Hibernian', count: 3104 },
        { code: 'iscmalaysia', label: 'ISC Malaysia', count: 5179 },
        { code: 'isfila', label: '\u0130sfila', count: 2269 },
        { code: 'ipf', label: 'Israel Philatelic Federation', count: 2256 },
        { code: 'karamitsos', label: 'Karamitsos', count: 5526 },
        { code: 'lapefinland', label: 'LaPe Finland', count: 5046 },
        { code: 'leotemprano', label: 'Leo Temprano', count: 3336 },
        { code: 'markapmr', label: 'Markapmr.ru', count: 1681 },
        { code: 'maury', label: 'Maury', count: 1759 },
        { code: 'mi', label: 'Michel', count: 1127690 },
        { code: 'ngo', label: 'Ngo', count: 1753 },
        { code: 'nilepost', label: 'Nile Post', count: 164 },
        { code: 'nor', label: 'Norgeskatalogen', count: 3079 },
        { code: 'nvp', label: 'NVPH', count: 18985 },
        { code: 'philaindia', label: 'Phila-India', count: 95 },
        { code: 'phh', label: 'Philatelia Hungarica Catalog', count: 24475 },
        { code: 'pofis', label: 'POFIS', count: 14009 },
        { code: 'pol', label: 'Polish Stamps Catalog (Fischer)', count: 13603 },
        { code: 'rhm', label: 'RHM', count: 6129 },
        { code: 'romfilatelia', label: 'Romfilatelia', count: 7453 },
        { code: 'sakura', label: 'Sakura', count: 14636 },
        { code: 'sassone', label: 'Sassone', count: 18783 },
        { code: 'sevenseas', label: 'Seven Seas Stamps', count: 15554 },
        { code: 'sfk', label: 'SFK Serbia', count: 2820 },
        { code: 'siddiqui', label: 'Siddiqui Catalogue', count: 1644 },
        { code: 'slovenika', label: 'Slovenika', count: 2270 },
        { code: 'soloviev', label: 'Soloviev', count: 7516 },
        { code: 'safrican', label: 'South African Stamp Catalog', count: 3640 },
        { code: 'sn', label: 'Scott Number', count: 814800 },
        { code: 'sg', label: 'Stanley Gibbons', count: 706535 },
        { code: 'sw', label: 'StampWorld', count: 0 },
        { code: 'thaistamp', label: 'Thai Stamp Catalogue', count: 3615 },
        { code: 'ukrposhta', label: 'Ukrposhta', count: 3707 },
        { code: 'un', label: 'Unificato', count: 169470 },
        { code: 'vandam', label: 'Van Dam', count: 2619 },
        { code: 'wad', label: 'WADP Numbering System - WNS', count: 91196 },
        { code: 'wsp', label: 'World Stamps Project', count: 3152 },
        { code: 'yang', label: 'Yang', count: 871 },
        { code: 'yt', label: 'Yvert et Tellier', count: 927763 },
        { code: 'zagorskiy', label: 'Zagorskiy', count: 14287 },
        { code: 'zimbrul', label: 'Zimbrul Carpatin', count: 1567 },
        { code: 'zonnebloem', label: 'Zonnebloem', count: 4948 },
        { code: 'zum', label: 'Zumstein', count: 8605 }
    ];
}

const reviewCatalogFamilies = (() => {
    const merged = new Map();
    for (const item of defaultCatalogFamilyOptions()) merged.set(item.code, item);
    for (const item of parseConfiguredCatalogFamilyOptions(payload.catalog_family_options)) merged.set(item.code, item);
    return Array.from(merged.values()).sort((a, b) => {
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

function inferInitialCatalogCodeFromLeftRows() {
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
    const ad = parseIssueDayValue(a?.day);
    const bd = parseIssueDayValue(b?.day);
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

function leftSearchText(item) {
    const parts = [
        item?.sg_number,
        item?.series,
        item?.description,
        item?.themes,
        item?.watermark,
        item?.context,
        item?.country,
        item?.issued_on,
        item?.stamp_type,
        item?.denomination,
        item?.stamp_color,
        item?.colnect_id,
        item?.colnect_name,
        item?.colnect_catalog_codes,
        item?.colnect_country,
        item?.year,
        item?.rowid,
    ];
    return parts
        .map(v => String(v || '').toLowerCase())
        .join(' | ');
}

function rightSearchText(item) {
    const parts = [
        item?.colnect_id,
        item?.sg_number,
        item?.series,
        item?.name,
        item?.country,
        item?.issued_on,
        item?.catalog_codes_text,
        item?.description,
        item?.themes,
        item?.watermark,
        item?.format,
        item?.emission,
        item?.printing,
        item?.paper,
        item?.gum,
        item?.context,
        item?.year,
    ];
    return parts
        .map(v => String(v || '').toLowerCase())
        .join(' | ');
}

function setRightSearchStatus(text) {
    const el = document.getElementById('rightSearchStatus');
    if (el) el.innerText = text;
}

function updateRightSearchStatus() {
    const l = left[leftIdx];
    if (!l) {
        setRightSearchStatus('Matches: 0/0');
        return;
    }
    const avail = availableCandidatesForCurrentLeft();
    if (!avail.length) {
        setRightSearchStatus('Matches: 0/0');
        return;
    }
    const key = String(l.rowid);
    if (!(key in rightIdxByLeft) || rightIdxByLeft[key] >= avail.length) rightIdxByLeft[key] = 0;
    setRightSearchStatus(`Matches: ${(rightIdxByLeft[key] || 0) + 1}/${avail.length}`);
}

function onRightSearchInput() {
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

function onLeftSearchInput() {
    const input = document.getElementById('leftSearchInput');
    if (input) leftSearchQuery = String(input.value || '');
    const before = leftIdx;
    updateLeftSearchMatches(true);
    if (leftIdx !== before) render({ preserveRightScroll: true });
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

async function openCountryFolder() {
    try {
        const resp = await fetch('/api/open-country-folder', { method: 'POST' });
        const j = await resp.json();
        if (!j.ok) {
            logRuntimeCompare('Open folder failed: ' + (j.message || 'unknown error'));
        }
    } catch (e) {
        logRuntimeCompare('Open folder error: ' + e);
    }
}

function reviewStampworldPresetFlags() {
    const preset = document.getElementById('reviewSwPreset')?.value || 'basic';
    if (preset === 'overwrite_album') return '--overwrite-album';
    if (preset === 'overwrite_all') return '--overwrite-album --overwrite-images';
    if (preset === 'bounded_pages') return '--max-pages 25 --stop-after-no-hits 3';
    if (preset === 'accept_typo') return '--yes';
    return '';
}

function reviewSuggestedStampworldCommand() {
    const country = String(reviewCountryName || currentReviewCountryEls[0]?.textContent || '').trim();
    const startYear = document.getElementById('reviewSwStartYear')?.value || '1840';
    const endYear = document.getElementById('reviewSwEndYear')?.value || '2026';
    const presetFlags = reviewStampworldPresetFlags();
    const extraFlags = String(document.getElementById('reviewSwExtraFlags')?.value || '').trim();
    const suffix = [presetFlags, extraFlags].filter(Boolean).join(' ');
    return `./stamp_album_gen2 --source stampworld --site-name "${country}" --album-name "${country}" --start-year ${startYear} --end-year ${endYear}${suffix ? ' ' + suffix : ''}`;
}

function updateReviewStampWorldCommand() {
    const cmd = document.getElementById('reviewSwCmd');
    if (cmd) cmd.innerText = reviewSuggestedStampworldCommand();
}

function updateReviewStampWorldStatus(text, isRunning) {
    const statusWrap = document.getElementById('reviewSwStatusWrap');
    const spinner = document.getElementById('reviewSwRunSpinner');
    const statusEl = document.getElementById('reviewSwRunStatus');
    if (statusEl) statusEl.innerText = text || 'Ready';
    if (spinner) spinner.style.display = isRunning ? 'inline-block' : 'none';
    if (statusWrap) {
        statusWrap.classList.remove('pdfStatusDone', 'pdfStatusFail');
        if (isRunning) statusWrap.classList.remove('pdfStatusDone', 'pdfStatusFail');
    }
    if (isRunning) setBusy(true, 'Running StampWorld pull...');
}

async function pollReviewStampWorldStatus() {
    try {
        const { j } = await fetchJsonNoStoreWithTimeout('/api/stampworld-status', 7000);
        reviewStampWorldPollFailureCount = 0;
        if (!j.ok) {
            logRuntimeCompare('Status poll returned not-ok payload.');
            const msg = j.message || 'Status poll returned not-ok payload.';
            updateReviewStampWorldStatus(msg, reviewStampWorldRunRequested);
            return;
        }

        const noJobStartedYet = !j.running && !j.finished && !j.country && !j.db_path;
        if (noJobStartedYet && !reviewStampWorldRunRequested) {
            updateReviewStampWorldStatus('Ready', false);
            return;
        }

        reviewStampWorldPollCount += 1;
        if (j.running) {
            const statusMessage = j.message || 'StampWorld pull running...';
            updateReviewStampWorldStatus(statusMessage, true);
            if (statusMessage !== reviewStampWorldLastStatusMessage || reviewStampWorldPollCount % 8 === 0) {
                logRuntimeCompare(`status poll #${reviewStampWorldPollCount}: running=true finished=false message="${statusMessage}"`);
                reviewStampWorldLastStatusMessage = statusMessage;
            }

            try {
                const { j: logJ } = await fetchJsonNoStoreWithTimeout('/api/stampworld-log-tail', 7000);
                const logPanel = document.getElementById('reviewSwPullLogPanel');
                const logArea = document.getElementById('reviewSwPullLog');
                if (logPanel && logArea && logJ.ok && logJ.lines) {
                    logPanel.style.display = '';
                    logArea.value = logJ.lines.join('\n');
                    logArea.scrollTop = logArea.scrollHeight;
                    if (reviewStampWorldPollCount % 8 === 0) {
                        logRuntimeCompare(`log tail lines received: ${logJ.lines.length}`);
                    }
                }
            } catch (e) {
                logRuntimeCompare('log tail fetch failed: ' + e);
                updateReviewStampWorldStatus('StampWorld log poll failed: ' + e, true);
            }

            return;
        }

        if (!j.finished) {
            // Transient idle state: keep polling instead of stopping immediately.
            const idleMsg = j.message || 'StampWorld status is idle; waiting for run state...';
            updateReviewStampWorldStatus(idleMsg, reviewStampWorldRunRequested);
            if (reviewStampWorldRunRequested && reviewStampWorldPollCount < 20) return;
        }

        if (reviewStampWorldRunPollTimer) {
            clearInterval(reviewStampWorldRunPollTimer);
            reviewStampWorldRunPollTimer = null;
        }
        setBusy(false, '');

        const logPanel = document.getElementById('reviewSwPullLogPanel');
        if (logPanel) logPanel.style.display = 'none';

        const finishedMessage = j.message || (j.success === true ? 'StampWorld completed.' : 'StampWorld failed.');
        logRuntimeCompare(`status poll #${reviewStampWorldPollCount}: running=false finished=${j.finished === true} success=${j.success === true} message="${finishedMessage}"`);

        if (j.finished) {
            const success = j.success === true;
            reviewStampWorldRunRequested = false;
            updateReviewStampWorldStatus(j.message || (success ? 'Completed' : 'Failed'), false);
            if (success) {
                await reloadLeftRowsFromServer();
            }
        } else {
            const timeoutMsg = 'StampWorld status did not transition from idle. Request may not have started.';
            reviewStampWorldRunRequested = false;
            updateReviewStampWorldStatus(timeoutMsg, false);
        }
    } catch (e) {
        reviewStampWorldPollFailureCount += 1;
        logRuntimeCompare('status poll failed: ' + e);
        const msg = 'StampWorld status poll failed: ' + e;
        const shouldStop = reviewStampWorldPollFailureCount >= 3;
        if (shouldStop) {
            reviewStampWorldRunRequested = false;
            if (reviewStampWorldRunPollTimer) {
                clearInterval(reviewStampWorldRunPollTimer);
                reviewStampWorldRunPollTimer = null;
            }
            setBusy(false, '');
            updateReviewStampWorldStatus('Lost connection while polling status. Job may still be running; click Run to reattach.', false);
            emitReviewClientLog('status poll failed repeatedly; auto-stopped spinner');
            return;
        }
        updateReviewStampWorldStatus(msg, reviewStampWorldRunRequested);
    }
}

async function runReviewStampWorldPull() {
    emitReviewClientLog('runReviewStampWorldPull entered');
    const country = String(reviewCountryName || currentReviewCountryEls[0]?.textContent || '').trim();
    if (!country || country === 'Unknown') {
        updateReviewStampWorldStatus('Current country is required for StampWorld pull.', false);
        logRuntimeCompare('blocked run request: missing country context on review page.');
        emitReviewClientLog('run blocked: missing country context');
        return;
    }

    const startYear = parseInt(document.getElementById('reviewSwStartYear')?.value || '1840', 10);
    const endYear = parseInt(document.getElementById('reviewSwEndYear')?.value || '2026', 10);
    const preset = document.getElementById('reviewSwPreset')?.value || 'basic';
    const extraFlags = String(document.getElementById('reviewSwExtraFlags')?.value || '').trim();

    reviewStampWorldPollCount = 0;
    reviewStampWorldLastStatusMessage = '';
    reviewStampWorldPollFailureCount = 0;
    logRuntimeCompare(`run request: country="${country}" start_year=${startYear} end_year=${endYear} preset="${preset}" extra_flags="${extraFlags}"`);
    emitReviewClientLog(`run request prepared country=${country} start=${startYear} end=${endYear} preset=${preset}`);

    emitReviewClientLog('run preflight: before UI busy state update');
    try {
        updateReviewStampWorldStatus('Starting StampWorld pull...', true);
    } catch (e) {
        logRuntimeCompare('run preflight UI update failed: ' + e);
        emitReviewClientLog('run preflight UI update failed: ' + e);
        updateReviewStampWorldStatus('Starting StampWorld pull (UI preflight warning): ' + e, false);
    }
    emitReviewClientLog('run preflight: after UI busy state update');
    reviewStampWorldRunRequested = true;

    try {
        const payload = { country: country, start_year: startYear, end_year: endYear, preset: preset, extra_flags: extraFlags };
        await stampworldCountryUrl.ensureSaved(country);
        emitReviewClientLog('run request sending POST /api/stampworld-run');
        const r = await fetch('/api/stampworld-run', {
            method: 'POST',
            headers: { 'Content-Type': 'application/json' },
            body: JSON.stringify(payload)
        });
        logRuntimeCompare(`run endpoint response: http_status=${r.status}`);
        emitReviewClientLog(`run response received status=${r.status}`);
        const j = await r.json();
        if (!j.ok) {
            const backendMessage = String(j.message || 'unknown error');
            const alreadyRunning = r.status === 409 && backendMessage.toLowerCase().includes('already running');
            if (alreadyRunning) {
                reviewStampWorldRunRequested = true;
                updateReviewStampWorldStatus('A StampWorld pull is already running. Attaching to live status...', true);
                logRuntimeCompare('run endpoint reported already-running job; attaching to status poll.');
                emitReviewClientLog('run endpoint already-running; attaching to status poll');
                if (reviewStampWorldRunPollTimer) clearInterval(reviewStampWorldRunPollTimer);
                reviewStampWorldRunPollTimer = setInterval(pollReviewStampWorldStatus, 1400);
                await pollReviewStampWorldStatus();
                return;
            }

            reviewStampWorldRunRequested = false;
            setBusy(false, '');
            updateReviewStampWorldStatus(backendMessage || 'Failed to start', false);
            logRuntimeCompare('run endpoint returned failure: ' + backendMessage);
            emitReviewClientLog('run response payload not ok: ' + backendMessage);
            showStampWorldStartError(backendMessage);
            return;
        }

        updateReviewStampWorldStatus('StampWorld pull accepted. Waiting for first status update...', true);
        logRuntimeCompare('run endpoint started job: ' + (j.message || 'started'));
        emitReviewClientLog('run accepted by backend: ' + (j.message || 'started'));
        if (reviewStampWorldRunPollTimer) clearInterval(reviewStampWorldRunPollTimer);
        reviewStampWorldRunPollTimer = setInterval(pollReviewStampWorldStatus, 1400);
        await pollReviewStampWorldStatus();
    } catch (e) {
        reviewStampWorldRunRequested = false;
        setBusy(false, '');
        updateReviewStampWorldStatus('StampWorld request failed: ' + e, false);
        logRuntimeCompare('run request exception: ' + e);
        emitReviewClientLog('run request exception: ' + e);
    }
}

async function readSiteAccountResponse(res) {
    const text = await res.text();
    if (!text.trim()) {
        throw new Error(`Site Accounts returned an empty response (HTTP ${res.status}). Restart the application with the updated binary and reload this page.`);
    }
    let data;
    try {
        data = JSON.parse(text);
    } catch (_) {
        throw new Error(`Site Accounts returned invalid JSON (HTTP ${res.status}).`);
    }
    if (!res.ok || !data || !data.ok) {
        throw new Error(data?.message || `Site Accounts request failed (HTTP ${res.status}).`);
    }
    return data;
}

async function loadAccountAuthStatus() {
    try {
        const res = await fetch('/api/account-auth-status', { cache: 'no-store' });
        const data = await readSiteAccountResponse(res);
        if (data && data.ok) {
            if (data.stampworld) {
                const swInput = document.getElementById('swUsernameInput');
                if (swInput && !swInput.value) swInput.value = data.stampworld.username || '';
                const password = document.getElementById('swPasswordInput');
                if (password) password.placeholder = data.stampworld.has_password
                    ? 'Password already saved; leave blank to keep it' : 'StampWorld password';
            }
            if (data.colnect) {
                const colInput = document.getElementById('colUsernameInput');
                if (colInput && !colInput.value) colInput.value = data.colnect.username || '';
                const password = document.getElementById('colPasswordInput');
                if (password) password.placeholder = data.colnect.has_password
                    ? 'Password already saved; leave blank to keep it' : 'Colnect password';
            }
            return data;
        }
    } catch (err) {
        const statusEl = document.getElementById('siteAccountsStatus');
        if (statusEl) {
            statusEl.style.color = 'red';
            statusEl.innerText = 'Unable to load site accounts: ' + err.message;
        }
    }
    return null;
}

function openSiteAccountsDialog(reason = '') {
    const dialog = document.getElementById('siteAccountsDialog');
    if (!dialog) return;
    const reasonEl = document.getElementById('siteAccountsReason');
    reasonEl.textContent = reason ? reason + '\nSave your credentials, then run the StampWorld pull again.' : '';
    reasonEl.hidden = !reason;
    const statusEl = document.getElementById('siteAccountsStatus');
    if (statusEl) {
        statusEl.innerText = '';
        statusEl.style.color = '';
    }
    document.getElementById('swPasswordInput').value = '';
    document.getElementById('colPasswordInput').value = '';
    loadAccountAuthStatus();
    if (typeof dialog.showModal === 'function') {
        dialog.showModal();
    } else {
        dialog.style.display = 'block';
    }
}

function closeSiteAccountsDialog() {
    const dialog = document.getElementById('siteAccountsDialog');
    if (!dialog) return;
    if (typeof dialog.close === 'function') {
        dialog.close();
    } else {
        dialog.style.display = 'none';
    }
}

async function submitSiteAccounts() {
    const swUser = (document.getElementById('swUsernameInput')?.value || '').trim();
    const swPass = document.getElementById('swPasswordInput')?.value || '';
    const colUser = (document.getElementById('colUsernameInput')?.value || '').trim();
    const colPass = document.getElementById('colPasswordInput')?.value || '';
    const statusEl = document.getElementById('siteAccountsStatus');

    if (statusEl) {
        statusEl.style.color = 'var(--accent-ink,#2b4c7e)';
        statusEl.innerText = 'Saving site account credentials...';
    }

    try {
        const res = await fetch('/api/save-site-credentials', {
            method: 'POST',
            headers: { 'Content-Type': 'application/json' },
            body: JSON.stringify({
                stampworld_username: swUser,
                stampworld_password: swPass || null,
                colnect_username: colUser,
                colnect_password: colPass || null
            })
        });
        const data = await readSiteAccountResponse(res);
        if (data && data.ok) {
            if (statusEl) {
                statusEl.style.color = 'green';
                statusEl.innerText = data.message || 'Saved successfully!';
            }
            setTimeout(() => {
                closeSiteAccountsDialog();
            }, 800);
        } else {
            if (statusEl) {
                statusEl.style.color = 'red';
                statusEl.innerText = (data && data.message) ? data.message : 'Failed to save credentials.';
            }
        }
    } catch (err) {
        if (statusEl) {
            statusEl.style.color = 'red';
            statusEl.innerText = 'Error: ' + err.message;
        }
    }
}

function copyReviewStampWorldCommand() {
    const cmd = document.getElementById('reviewSwCmd')?.innerText || '';
    const status = document.getElementById('status');
    if (!cmd.trim()) {
        if (status) status.innerText = 'No command available to copy.';
        return;
    }

    navigator.clipboard?.writeText
        ? navigator.clipboard.writeText(cmd)
        : Promise.resolve().then(() => {
            const ta = document.createElement('textarea');
            ta.value = cmd;
            ta.style.position = 'fixed';
            ta.style.left = '-9999px';
            document.body.appendChild(ta);
            ta.focus();
            ta.select();
            document.execCommand('copy');
            document.body.removeChild(ta);
        }).then(() => undefined);

    if (status) status.innerText = 'Suggested command copied to clipboard.';
}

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

async function importReviewStampworldFile() {
    const button = document.getElementById('reviewSwImportBtn');
    const status = document.getElementById('reviewSwImportStatus');
    if (button) button.disabled = true;
    if (status) status.textContent = 'Select a StampWorld PDF/HTML file. Importing may take a moment...';
    try {
        const response = await fetch('/api/stampworld-import-file', {
            method: 'POST',
            headers: { 'Content-Type': 'application/json' },
            body: JSON.stringify({ country: reviewCountryName })
        });
        const result = await response.json();
        if (!response.ok || !result.ok) throw new Error(result.message || 'StampWorld import failed');
        if (status) status.textContent = result.message;
        logRuntimeCompare(result.message);
        if (result.picked) {
            const showImageless = document.getElementById('f_show_imageless_left');
            if (showImageless) showImageless.checked = true;
            if (!await reloadLeftRowsFromServer()) {
                throw new Error('Import completed, but refreshing the stamp list failed. Reload the page.');
            }
        }
    } catch (error) {
        if (status) status.textContent = 'Import failed: ' + error.message;
        logRuntimeCompare('StampWorld import failed: ' + error.message);
    } finally {
        if (button) button.disabled = false;
    }
}

function initReviewStampWorldPanel() {
    const currentCountry = String(reviewCountryName || currentReviewCountryEls[0]?.textContent || '').trim() || 'Unknown';
    const countryLabel = document.getElementById('reviewSwCountry');
    if (countryLabel) countryLabel.textContent = currentCountry;
    const runCountryLabel = document.getElementById('reviewSwRunCountry');
    if (runCountryLabel) runCountryLabel.textContent = currentCountry !== 'Unknown' ? currentCountry : 'this country';
    const startYearInput = document.getElementById('reviewSwStartYear');
    const endYearInput = document.getElementById('reviewSwEndYear');
    const currentYear = new Date().getFullYear();
    let savedYears = null;
    try {
        const stored = JSON.parse(localStorage.getItem(stampWorldYearsStorageKey) || 'null');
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
    if (startYearInput) {
        startYearInput.value = String(savedYears?.start ?? currentYear - 2);
    }
    if (endYearInput) {
        endYearInput.value = String(savedYears?.end ?? currentYear);
    }
    const persistStampWorldYears = () => {
        try {
            localStorage.setItem(
                stampWorldYearsStorageKey,
                JSON.stringify({
                    start: startYearInput?.value || '',
                    end: endYearInput?.value || '',
                })
            );
        } catch (_) {
            // Local storage may be unavailable in restricted browser modes.
        }
    };
    startYearInput?.addEventListener('input', persistStampWorldYears);
    endYearInput?.addEventListener('input', persistStampWorldYears);
    updateReviewStampWorldCommand();
    updateReviewStampWorldStatus('Ready', false);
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

function availableCandidatesForCurrentLeft() {
  if (!left.length) return [];
  const currentLeft = left[leftIdx];
  const used = usedColnectIds(currentLeft.rowid);
  const assignedForCurrent = assignedByLeft[currentLeft.rowid];
    const unmatchedOnly = !!document.getElementById('f_right_unmatched_only')?.checked;
    const matchedInDb = new Set(left.map(s => String(s.colnect_id || '').trim()).filter(v => !!v));
    const filtered = rightAll.filter(c => {
        const keepUsed = (!used.has(c.colnect_id) || c.colnect_id === assignedForCurrent);
        if (!keepUsed) return false;
        if (!unmatchedOnly) return true;
        if (c.colnect_id === assignedForCurrent) return true;
        return !matchedInDb.has(String(c.colnect_id || '').trim());
    });
    filtered.sort((a, b) => compareBySortMode(a, b, sortMode));

    const query = String(rightSearchQuery || '').trim().toLowerCase();
    if (!query) return filtered;
    return filtered.filter(item => rightSearchText(item).includes(query));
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
  const leftImg = b(l.image_abs) ? `/image?path=${encodeURIComponent(l.image_abs)}` : l.stampworld_image_url;
  const leftStyleObj = parseStampNativeStyle(l.native_style_json);
  const leftStylePills = summarizeStampStylePills(leftStyleObj);
  const leftVisOverrideCount = Object.keys(leftStyleObj.field_visibility || {}).length;
  document.getElementById('leftPos').innerText = `Left ${leftIdx + 1}/${left.length} (rowid=${l.rowid})`;
  document.getElementById('leftActionBanner').innerHTML = `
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
  const leftSearchElAfter = document.getElementById('leftSearchInput');
  if (leftSearchElAfter) leftSearchElAfter.value = leftSearchQuery;
  updateLeftSearchMatches(true);
  const rightCatalogQuery = String(document.getElementById('catalogCodeSearchInput')?.value || '');
  document.getElementById('leftPanel').innerHTML = `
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

  const avail = availableCandidatesForCurrentLeft();
  const r = currentRightCandidate();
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
        updateRightSearchStatus();
    restorePanelScrollPositions();
    restoreSearchFocusState(searchFocusState);
    return;
  }

  const key = String(l.rowid);
  document.getElementById('rightPos').innerText = `Candidate ${(rightIdxByLeft[key] || 0) + 1}/${avail.length}`;
        updateRightSearchStatus();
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
  updateRightSearchStatus();
  document.getElementById('rightPanel').innerHTML = `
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
    render();
}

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

if (document.body) {
    document.body.classList.add('pageEnter');
    setTimeout(() => document.body.classList.remove('pageEnter'), 260);
}


const pdfActionLogEntries = [];

function formatActionTimeNow() {
    const d = new Date();
    const pad = n => String(n).padStart(2, '0');
    return `${pad(d.getHours())}:${pad(d.getMinutes())}:${pad(d.getSeconds())}`;
}

function updatePdfActionLogUi() {
    const panel = document.getElementById('reviewPdfActionLogPanel');
    const btn = document.getElementById('reviewPdfActionLogBtn');
    const box = document.getElementById('reviewPdfActionLog');
    const badge = document.getElementById('reviewPdfRendererBadge');
    if (badge) {
        badge.innerText = 'Renderer: ' + (pdfGenerationDefaults.pdfRenderer || 'native_pdf');
    }
    if (box) {
        box.value = pdfActionLogEntries.join('\n');
        box.scrollTop = box.scrollHeight;
    }
    const isOpen = panel && !panel.classList.contains('initiallyHidden') && panel.style.display !== 'none';
    if (btn) {
        const countSuffix = pdfActionLogEntries.length > 0 ? ` (${pdfActionLogEntries.length})` : '';
        btn.innerText = (isOpen ? 'Hide Action Log' : 'Action Log') + countSuffix;
    }
}

function togglePdfActionLogPanel(forceOpen) {
    const panel = document.getElementById('reviewPdfActionLogPanel');
    if (!panel) return;
    const currentlyHidden = panel.classList.contains('initiallyHidden') || panel.style.display === 'none';
    const shouldOpen = typeof forceOpen === 'boolean' ? forceOpen : currentlyHidden;
    if (shouldOpen) {
        panel.classList.remove('initiallyHidden');
        panel.style.display = 'block';
    } else {
        panel.classList.add('initiallyHidden');
        panel.style.display = 'none';
    }
    updatePdfActionLogUi();
}

function appendPdfActionLog(line) {
    const text = String(line || '').trim();
    if (!text) return;
    const stamped = text.startsWith('[') ? text : `[${formatActionTimeNow()}] ${text}`;
    pdfActionLogEntries.push(stamped);
    while (pdfActionLogEntries.length > 300) pdfActionLogEntries.shift();
    updatePdfActionLogUi();
}

function appendPdfActionLogLines(lines) {
    if (!Array.isArray(lines) || lines.length === 0) return;
    for (const line of lines) {
        const text = String(line || '').trim();
        if (!text) continue;
        pdfActionLogEntries.push(text);
    }
    while (pdfActionLogEntries.length > 300) pdfActionLogEntries.shift();
    updatePdfActionLogUi();
}

function clearPdfActionLog() {
    pdfActionLogEntries.length = 0;
    updatePdfActionLogUi();
}

async function copyPdfActionLog() {
    const statusEl = document.getElementById('pdfStatus');
    try {
        await copyTextToClipboardCompare(pdfActionLogEntries.join('\n'));
        if (statusEl) statusEl.innerText = 'Action Log copied to clipboard.';
    } catch (e) {
        if (statusEl) statusEl.innerText = 'Failed to copy Action Log: ' + e;
    }
}

async function generatePdfNowReview() {
    const statusWrap = document.getElementById('pdfStatusWrap');
    const spinnerEl = document.getElementById('pdfStatusSpinner');
    const statusEl = document.getElementById('pdfStatus');
    const btnEl = document.getElementById('reviewPdfBtn');
    const previewBtnEl = document.getElementById('reviewPdfPreviewBtn');
    const alwaysOpenPdfEl = document.getElementById('reviewPdfAlwaysShow');
    const startYearInput = document.getElementById('reviewPdfStartYear');
    const endYearInput = document.getElementById('reviewPdfEndYear');
    if (window.__reviewPdfRestoreTimer) {
        clearTimeout(window.__reviewPdfRestoreTimer);
        window.__reviewPdfRestoreTimer = null;
    }

    const setPdfUiState = (active, message) => {
        if (statusEl && typeof message === 'string') statusEl.innerText = message;
        if (statusWrap) statusWrap.style.display = 'flex';
        if (spinnerEl) spinnerEl.style.display = active ? 'inline-block' : 'none';
        if (btnEl) btnEl.disabled = active;
        if (previewBtnEl) previewBtnEl.disabled = active || !String(reviewLastGeneratedPdfPath || '').trim();
        if (alwaysOpenPdfEl) alwaysOpenPdfEl.disabled = active;
        if (startYearInput) startYearInput.disabled = active;
        if (endYearInput) endYearInput.disabled = active;
        reviewPdfFilters.setDisabled(active);
    };

    if (window.__reviewPdfRequestInFlight === true) {
        if (statusEl) statusEl.innerText = 'PDF generation already in progress. Please wait.';
        if (statusWrap) statusWrap.style.display = 'inline-flex';
        return;
    }

    window.__reviewPdfRequestInFlight = true;
    appendPdfActionLog(`--- Starting Generate PDF Now (renderer: ${pdfGenerationDefaults.pdfRenderer}) ---`);
    appendPdfActionLog('Refreshing country PDF filters...');
    setPdfUiState(true, 'Refreshing country PDF filters...');
    try {
        await reviewPdfFilters.refresh();
        reviewPdfFilters.assertReady();
    } catch (error) {
        window.__reviewPdfRequestInFlight = false;
        if (statusEl) statusEl.classList.add('pdfStatusFail');
        setPdfUiState(false, error.message);
        return;
    }

    const startYearVal = document.getElementById('reviewPdfStartYear')?.value.trim();
    const endYearVal   = document.getElementById('reviewPdfEndYear')?.value.trim();
    const startYear    = startYearVal ? parseInt(startYearVal, 10) : null;
    const endYear      = endYearVal   ? parseInt(endYearVal, 10)   : null;
    const yearDesc     = (startYear || endYear) ? ` (years ${startYear || 'start'}–${endYear || 'end'})` : '';
    if (statusEl) statusEl.classList.remove('pdfStatusDone', 'pdfStatusFail');
    const renderStepLabel = pdfGenerationDefaults.pdfRenderer === 'native_pdf'
        ? 'Rendering PDF with Native PDF engine'
        : 'Running AlbumEasy CLI';
    const phases = [
        'Preparing PDF request',
        'Generating album text',
        renderStepLabel,
        'Finalizing PDF output'
    ];
    let phaseIdx = 0;
    setPdfUiState(true, phases[phaseIdx] + yearDesc + '...');
    const phaseTimer = setInterval(() => {
        phaseIdx = (phaseIdx + 1) % phases.length;
        setPdfUiState(true, phases[phaseIdx] + yearDesc + '...');
    }, 1200);

    window.__reviewPdfRequestInFlight = true;

    try {
        const sortSelect = document.getElementById('reviewPdfSortMode');
        const sortMode = sortSelect ? sortSelect.value : (pdfSortMode || 'year_series_date_catalog');
        appendPdfActionLog(`Sending /generate-pdf-now request (sort: ${sortMode}${yearDesc})...`);
        const res = await fetch('/generate-pdf-now', {
            method: 'POST',
            headers: { 'Content-Type': 'application/json' },
            body: JSON.stringify({
                start_year: startYear,
                end_year: endYear,
                sort_mode: sortMode,
                open_pdf: !!alwaysOpenPdfEl?.checked,
                filters: reviewPdfFilters.getSelection()
            })
        });
        const j = await res.json();
        appendPdfActionLogLines(j.action_log);
        if (typeof refreshRuntimeLogCompare === 'function') refreshRuntimeLogCompare();
        if (!j.ok) {
            appendPdfActionLog('FAILED: ' + (j.message || 'PDF generation failed.'));
            togglePdfActionLogPanel(true);
            if (statusEl) statusEl.classList.add('pdfStatusFail');
            setPdfUiState(false, j.message || 'PDF generation failed.');
            persistPdfUiState(j.message || 'PDF generation failed.', 'fail');
            return;
        }

        reviewLastGeneratedPdfPath = String(j.generated_pdf_path || '');
        updatePdfPreviewControls();

        if (statusEl) statusEl.classList.add('pdfStatusDone');
        if (reviewLastGeneratedPdfPath.trim()) {
            appendPdfActionLog('Completed: ' + (j.message || 'PDF generated successfully.'));
            const openedTxt = alwaysOpenPdfEl?.checked
                ? 'Opened automatically. Use Preview Last PDF to open it again.'
                : 'Use Preview Last PDF to open it.';
            const finalMsg = (j.message || 'PDF generation completed.') + ' ' + openedTxt;
            setPdfUiState(false, finalMsg);
            persistPdfUiState(finalMsg, 'done');
        } else {
            appendPdfActionLog('WARNING: ' + (j.message || 'No PDF was produced.'));
            togglePdfActionLogPanel(true);
            const finalMsg = j.message || 'PDF generation completed, but no PDF was produced.';
            setPdfUiState(false, finalMsg);
            persistPdfUiState(finalMsg, 'fail');
        }
    } catch (e) {
        if (statusEl) statusEl.classList.add('pdfStatusFail');
        const finalMsg = 'PDF generation request failed: ' + e;
        setPdfUiState(false, finalMsg);
        persistPdfUiState(finalMsg, 'fail');
    } finally {
        window.__reviewPdfRequestInFlight = false;
        clearInterval(phaseTimer);
        window.__reviewPdfRestoreTimer = null;
    }
}

async function convertToStampalbumReview() {
    const btn = document.getElementById('reviewConvertStampalbumBtn');
    const statusWrap = document.getElementById('pdfStatusWrap');
    const spinnerEl = document.getElementById('pdfStatusSpinner');
    const statusEl = document.getElementById('pdfStatus');
    if (btn) btn.disabled = true;
    if (statusWrap) statusWrap.style.display = 'flex';
    if (spinnerEl) spinnerEl.style.display = 'inline-block';
    if (statusEl) {
        statusEl.classList.remove('pdfStatusDone', 'pdfStatusFail');
        statusEl.innerText = 'Converting album .txt to .stampalbum...';
    }
    try {
        appendPdfActionLog('--- Starting Convert to .stampalbum ---');
        const res = await fetch('/convert-to-stampalbum', {
            method: 'POST',
            headers: { 'Content-Type': 'application/json' },
            body: '{}'
        });
        const j = await res.json();
        appendPdfActionLogLines(j.action_log);
        if (typeof refreshRuntimeLogCompare === 'function') refreshRuntimeLogCompare();
        if (!j.ok) togglePdfActionLogPanel(true);
        if (spinnerEl) spinnerEl.style.display = 'none';
        if (statusEl) {
            statusEl.classList.add(j.ok ? 'pdfStatusDone' : 'pdfStatusFail');
            statusEl.innerText = j.message || (j.ok ? 'Converted to .stampalbum.' : 'Conversion failed.');
        }
        if (typeof persistPdfUiState === 'function') {
            persistPdfUiState(
                j.message || (j.ok ? 'Converted to .stampalbum.' : 'Conversion failed.'),
                j.ok ? 'done' : 'fail'
            );
        }
        if (typeof logRuntimeCompare === 'function') {
            logRuntimeCompare('convert-to-stampalbum: ' + (j.message || 'done'));
        }
        openConvertStampalbumModal(j);
    } catch (e) {
        if (spinnerEl) spinnerEl.style.display = 'none';
        if (statusEl) {
            statusEl.classList.add('pdfStatusFail');
            statusEl.innerText = 'Convert to .stampalbum failed: ' + e;
        }
        openConvertStampalbumModal({
            ok: false,
            message: 'Convert to .stampalbum request failed: ' + e,
            source_path: null,
            output_path: null,
            total_lines: 0,
            supported_commands: 0,
            unsupported_commands: [],
            validated_pages: null,
            changes: [],
            issues: [{
                severity: 'error',
                line: null,
                command: null,
                message: 'Could not reach the Review UI conversion endpoint: ' + e,
                suggestion: 'Make sure the Review UI server is still running and try clicking Convert to .stampalbum again.'
            }]
        });
    } finally {
        if (btn) btn.disabled = false;
    }
}

window.__lastConvertStampalbumReport = null;

function convertEscapeHtml(s) {
    return String(s == null ? '' : s)
        .replace(/&/g, '&amp;')
        .replace(/</g, '&lt;')
        .replace(/>/g, '&gt;')
        .replace(/"/g, '&quot;')
        .replace(/'/g, '&#39;');
}

function closeConvertStampalbumModal() {
    const backdrop = document.getElementById('convertStampalbumModalBackdrop');
    if (backdrop) backdrop.style.display = 'none';
}

function generatePdfFromConvertModal() {
    closeConvertStampalbumModal();
    if (typeof generatePdfNowReview === 'function') {
        generatePdfNowReview();
    }
}

function buildConvertSummaryPlainText(report) {
    const r = report || {};
    const lines = [];
    lines.push('StampAlbumGen2 — Convert to .stampalbum Summary');
    lines.push('Status: ' + (r.message || (r.ok ? 'Converted' : 'Failed')));
    if (r.source_path) lines.push('Source (.txt preserved): ' + r.source_path);
    if (r.output_path) lines.push('Output (.stampalbum): ' + r.output_path);
    lines.push(
        'Stats: ' +
        (r.supported_commands || 0) + ' commands ready, ' +
        (r.validated_pages != null ? r.validated_pages + ' validated page(s)' : 'dry-run not passed') + ', ' +
        ((r.changes && r.changes.length) || 0) + ' change(s), ' +
        ((r.issues && r.issues.length) || 0) + ' issue(s)'
    );
    const issues = Array.isArray(r.issues) ? r.issues : [];
    if (issues.length > 0) {
        lines.push('');
        lines.push('Validation & Suggestions:');
        for (const item of issues) {
            const loc = (item.line != null ? 'Line ' + item.line : 'General') +
                (item.command ? ' (' + item.command + ')' : '');
            lines.push('- [' + String(item.severity || 'warning').toUpperCase() + '] ' + loc + ': ' + (item.message || ''));
            if (item.suggestion) lines.push('  Suggestion: ' + item.suggestion);
        }
    }
    const changes = Array.isArray(r.changes) ? r.changes : [];
    if (changes.length > 0) {
        lines.push('');
        lines.push('Changes Made:');
        for (const ch of changes) {
            lines.push('- Line ' + ch.line + ' [' + ch.kind + ']: ' + (ch.note || ''));
            if (ch.before != null) lines.push('  Before: ' + ch.before);
            if (ch.after != null) lines.push('  After:  ' + ch.after);
        }
    }
    return lines.join('\n');
}

async function copyConvertSummaryReport() {
    const text = buildConvertSummaryPlainText(window.__lastConvertStampalbumReport);
    const btn = document.getElementById('convertModalCopyBtn');
    try {
        if (navigator.clipboard && navigator.clipboard.writeText) {
            await navigator.clipboard.writeText(text);
        }
        if (btn) {
            const prev = btn.textContent;
            btn.textContent = 'Copied!';
            setTimeout(() => { btn.textContent = prev || 'Copy Report'; }, 1500);
        }
    } catch (_) {
        // Clipboard may be unavailable in restricted contexts
    }
}

function openConvertStampalbumModal(report) {
    window.__lastConvertStampalbumReport = report || {};
    const backdrop = document.getElementById('convertStampalbumModalBackdrop');
    if (!backdrop) return;
    const issues = Array.isArray(report && report.issues) ? report.issues : [];
    const changes = Array.isArray(report && report.changes) ? report.changes : [];
    const errorCount = issues.filter(i => String(i.severity || '').toLowerCase() === 'error').length;
    const warnCount = issues.length - errorCount;

    const badge = document.getElementById('convertModalStatusBadge');
    if (badge) {
        badge.classList.remove('ok', 'warn', 'err');
        if (!report.ok || errorCount > 0) {
            badge.classList.add('err');
            badge.textContent = 'Needs Attention';
        } else if (warnCount > 0) {
            badge.classList.add('warn');
            badge.textContent = 'Converted with Warnings';
        } else {
            badge.classList.add('ok');
            badge.textContent = 'Ready for Native PDF';
        }
    }

    const msgEl = document.getElementById('convertModalSummaryMsg');
    if (msgEl) msgEl.textContent = report.message || '';

    const filesEl = document.getElementById('convertModalFiles');
    if (filesEl) {
        if (report.source_path || report.output_path) {
            filesEl.style.display = '';
            filesEl.innerHTML =
                '<div><strong>Source (.txt preserved):</strong> <code>' + convertEscapeHtml(report.source_path || '—') + '</code></div>' +
                '<div style="margin-top:3px;"><strong>Output (.stampalbum):</strong> <code>' + convertEscapeHtml(report.output_path || '—') + '</code></div>';
        } else {
            filesEl.style.display = 'none';
            filesEl.innerHTML = '';
        }
    }

    const statsEl = document.getElementById('convertModalStats');
    if (statsEl) {
        const pagesLabel = report.validated_pages != null ? String(report.validated_pages) : (report.ok ? 'Check failed' : '—');
        statsEl.innerHTML =
            '<div class="convertStatCard"><div class="convertStatLabel">Commands Ready</div><div class="convertStatValue">' + convertEscapeHtml(report.supported_commands || 0) + '</div></div>' +
            '<div class="convertStatCard"><div class="convertStatLabel">Validated Pages</div><div class="convertStatValue">' + convertEscapeHtml(pagesLabel) + '</div></div>' +
            '<div class="convertStatCard"><div class="convertStatLabel">Changes Made</div><div class="convertStatValue">' + convertEscapeHtml(changes.length) + '</div></div>' +
            '<div class="convertStatCard"><div class="convertStatLabel">Warnings / Errors</div><div class="convertStatValue">' + convertEscapeHtml(issues.length) + '</div></div>';
    }

    const issuesCountEl = document.getElementById('convertModalIssuesCount');
    if (issuesCountEl) issuesCountEl.textContent = String(issues.length);

    const issuesEl = document.getElementById('convertModalIssues');
    if (issuesEl) {
        if (issues.length === 0 && report.ok) {
            const pagesNote = report.validated_pages != null
                ? ' across ' + report.validated_pages + ' page(s)'
                : '';
            issuesEl.innerHTML =
                '<div class="convertIssueCard ok"><strong>All clear!</strong> Dry-run Native PDF check passed for all ' +
                convertEscapeHtml(report.supported_commands || 0) + ' commands' + convertEscapeHtml(pagesNote) +
                '. You can click <strong>Generate PDF Now</strong> to render this album.</div>';
        } else {
            issuesEl.innerHTML = issues.map(item => {
                const isErr = String(item.severity || '').toLowerCase() === 'error';
                const cls = isErr ? 'err' : 'warn';
                const pill = isErr ? 'Error' : 'Warning';
                const loc = (item.line != null ? 'Line ' + item.line : 'Album Check') +
                    (item.command ? ' • ' + item.command : '');
                const suggHtml = item.suggestion
                    ? '<div class="convertSuggestion"><strong>Suggestion:</strong> ' + convertEscapeHtml(item.suggestion) + '</div>'
                    : '';
                return '<div class="convertIssueCard ' + cls + '">' +
                    '<div class="convertIssueHead"><span class="convertStatusPill ' + cls + '">' + pill + '</span><span>' + convertEscapeHtml(loc) + '</span></div>' +
                    '<div>' + convertEscapeHtml(item.message || '') + '</div>' +
                    suggHtml +
                    '</div>';
            }).join('');
        }
    }

    const changesCountEl = document.getElementById('convertModalChangesCount');
    if (changesCountEl) changesCountEl.textContent = String(changes.length);

    const changesEl = document.getElementById('convertModalChanges');
    if (changesEl) {
        if (changes.length === 0) {
            changesEl.innerHTML =
                '<div class="convertChangeCard">No line modifications were required — all ' +
                convertEscapeHtml(report.supported_commands || 0) +
                ' commands were already in valid <code>.stampalbum</code> format.</div>';
        } else {
            const maxShown = 80;
            const visible = changes.slice(0, maxShown);
            const cards = visible.map(ch => {
                const label = ch.kind === 'header_added'
                    ? 'Header Added'
                    : (ch.kind === 'upgraded_to_native'
                        ? 'Upgraded to Native'
                        : (ch.kind === 'tagged_legacy_comment'
                            ? 'Tagged Legacy Comment ([LEGACY_INFO])'
                            : (ch.kind === 'commented_unsupported' ? 'Commented (# NATIVE-TODO)' : ch.kind)));
                const beforeHtml = ch.before != null
                    ? '<div class="convertChangeCode before">- ' + convertEscapeHtml(ch.before) + '</div>'
                    : '';
                const afterHtml = ch.after != null
                    ? '<div class="convertChangeCode after">+ ' + convertEscapeHtml(ch.after) + '</div>'
                    : '';
                return '<div class="convertChangeCard">' +
                    '<div class="convertChangeHead">Line ' + convertEscapeHtml(ch.line) + ' &bull; ' + convertEscapeHtml(label) + '</div>' +
                    '<div>' + convertEscapeHtml(ch.note || '') + '</div>' +
                    beforeHtml + afterHtml +
                    '</div>';
            });
            if (changes.length > maxShown) {
                cards.push(
                    '<div class="convertChangeCard"><em>Showing first ' + maxShown + ' of ' + changes.length +
                    ' changes. Click Copy Report for the complete list.</em></div>'
                );
            }
            if (changes.length === 1 && changes[0].kind === 'header_added' && (report.supported_commands || 0) > 0) {
                cards.push(
                    '<div class="convertChangeCard" style="background:#f8fafc;color:#475569;">All ' +
                    convertEscapeHtml(report.supported_commands) +
                    ' album commands were preserved verbatim without changes.</div>'
                );
            }
            changesEl.innerHTML = cards.join('');
        }
    }

    const genBtn = document.getElementById('convertModalGeneratePdfBtn');
    if (genBtn) {
        genBtn.disabled = !report.ok || errorCount > 0;
        genBtn.title = genBtn.disabled
            ? 'Resolve the validation error(s) above before generating the Native PDF.'
            : 'Close this dialog and generate the PDF now.';
    }

    backdrop.style.display = 'flex';
}

document.addEventListener('keydown', function (ev) {
    if (ev.key === 'Escape') {
        const backdrop = document.getElementById('convertStampalbumModalBackdrop');
        if (backdrop && backdrop.style.display === 'flex') {
            closeConvertStampalbumModal();
        }
    }
});

async function importColnectFilesReview() {
    const btn = document.getElementById('importColnectBtn');
    const statusBox = document.getElementById('colnectImportStatus');
    const statusText = document.getElementById('colnectImportStatusText');
    const logEl = document.getElementById('colnectImportLog');

    if (btn) btn.disabled = true;
    if (statusBox) statusBox.style.display = '';
    if (statusText) { statusText.className = 'colnectImportStatusText'; statusText.textContent = 'Starting import\u2026'; }
    if (logEl) {
        logEl.style.display = '';
        const sep = document.createElement('div');
        sep.className = 'colnectLogLine';
        sep.textContent = '--- ' + new Date().toLocaleTimeString() + ' import started ---';
        logEl.appendChild(sep);
        while (logEl.children.length > 20) logEl.removeChild(logEl.firstChild);
    }

    const spinner = statusBox ? statusBox.querySelector('.colnectImportSpinner') : null;
    if (spinner) spinner.style.display = 'inline-block';

    // Snapshot current runtime log position so only new lines appear
    let shownLogCount = 0;
    try {
        const snap = await fetch('/runtime-log', { cache: 'no-store' });
        const snapJ = await snap.json();
        shownLogCount = (snapJ.lines || []).length;
    } catch (_) {}

    const importKeywords = ['parsing', 'parsed', 'imported', 'assessed', 'already', 'ingest', 'csv', 'failed', 'stamp'];

    function appendLogLine(text) {
        if (!logEl) return;
        const el = document.createElement('div');
        el.className = 'colnectLogLine';
        el.textContent = text;
        logEl.appendChild(el);
        while (logEl.children.length > 12) logEl.removeChild(logEl.firstChild);
        logEl.scrollTop = logEl.scrollHeight;
    }

    async function pollImportLog() {
        try {
            const r = await fetch('/runtime-log', { cache: 'no-store' });
            const j = await r.json();
            const lines = j.lines || [];
            const newLines = lines.slice(shownLogCount);
            shownLogCount = lines.length;
            for (const line of newLines) {
                if (importKeywords.some(k => line.toLowerCase().includes(k))) {
                    appendLogLine(line);
                }
            }
        } catch (_) {}
    }

    const logPollTimer = setInterval(pollImportLog, 800);

    try {
        const r = await fetch('/api/colnect-import', {
            method: 'POST',
            headers: { 'Content-Type': 'application/json' },
            body: JSON.stringify({})
        });
        const j = await r.json();
        clearInterval(logPollTimer);
        await pollImportLog(); // final sweep to catch last log lines
        if (spinner) spinner.style.display = 'none';

        const imported = j.stamps_imported || 0;
        const skipped = j.stamps_skipped || 0;

        if (j.ok && imported > 0) {
            if (statusText) {
                statusText.className = 'colnectImportStatusText colnectImportDone';
                statusText.textContent = '\u2714 Imported ' + imported + ' new stamp' + (imported === 1 ? '' : 's') +
                    (skipped > 0 ? ', ' + skipped + ' already in database' : '');
            }
            appendLogLine('✔ ' + (j.message || 'Import completed'));
            if (btn) btn.disabled = false;
            // Refresh right-panel candidates without a full page reload so that
            // newly imported Colnect stamps appear immediately in the list.
            try {
                const refreshed = await refreshRightCandidatesRealtime();
                if (refreshed) {
                    appendLogLine('\u21bb Right panel refreshed (' + rightAll.length + ' candidates)');
                } else {
                    appendLogLine('(Could not auto-refresh right panel - please reload if list looks stale)');
                }
            } catch (_) {
                appendLogLine('(Could not auto-refresh right panel \u2014 please reload if list looks stale)');
            }
        } else if (j.ok && imported === 0) {
            if (statusText) {
                statusText.className = 'colnectImportStatusText';
                statusText.textContent = skipped > 0
                    ? '\u2714 ' + skipped + ' assessed \u2014 all already in database'
                    : 'No new stamps found';
            }
            if (btn) btn.disabled = false;
            appendLogLine(j.message || 'No new stamps found');
            if (j.errors && j.errors.length > 0) {
                for (const err of j.errors) appendLogLine('! ' + err);
            }
            try {
                const refreshed = await refreshRightCandidatesRealtime();
                if (refreshed) {
                    appendLogLine('\u21bb Right panel refreshed (' + rightAll.length + ' candidates)');
                }
            } catch (_) {}
        } else {
            if (statusText) {
                statusText.className = 'colnectImportStatusText colnectImportFail';
                statusText.textContent = '\u2718 ' + (j.message || 'Import failed');
            }
            if (btn) btn.disabled = false;
            appendLogLine('✘ ' + (j.message || 'Import failed'));
            if (j.errors && j.errors.length > 0) {
                for (const err of j.errors) appendLogLine('! ' + err);
            }
        }
    } catch (e) {
        clearInterval(logPollTimer);
        if (spinner) spinner.style.display = 'none';
        if (statusText) {
            statusText.className = 'colnectImportStatusText colnectImportFail';
            statusText.textContent = '\u2718 Import error';
        }
        appendLogLine('Error: ' + String(e));
        if (btn) btn.disabled = false;
    }
}

async function pickAndCopyColnectFileReview() {
    const btn = document.getElementById('importColnectPickBtn');
    const statusBox = document.getElementById('colnectImportStatus');
    const statusText = document.getElementById('colnectImportStatusText');
    const logEl = document.getElementById('colnectImportLog');
    const countBadge = document.getElementById('reviewColnectCopyCountBadge');
    const destEl = document.getElementById('reviewColnectDirPath');

    if (btn) btn.disabled = true;
    if (statusBox) statusBox.style.display = '';
    if (statusText) {
        statusText.className = 'colnectImportStatusText';
        statusText.textContent = 'Opening file picker\u2026';
    }

    const spinner = statusBox ? statusBox.querySelector('.colnectImportSpinner') : null;
    if (spinner) spinner.style.display = 'none';

    if (logEl && !logEl.innerHTML) {
        logEl.style.display = '';
        const line = document.createElement('div');
        line.className = 'colnectLogLine';
        line.textContent = 'Ready to pick a CSV and copy to the country colnect folder.';
        logEl.appendChild(line);
    }

    try {
        const r = await fetch('/api/review-pick-colnect-file', {
            method: 'POST',
            headers: { 'Content-Type': 'application/json' },
            body: JSON.stringify({})
        });
        const j = await r.json();

        if (destEl && j.colnect_dir) destEl.textContent = j.colnect_dir;

        if (j.ok && j.picked) {
            reviewColnectFileCount += 1;
            if (countBadge) countBadge.textContent = 'Files: ' + reviewColnectFileCount;
            if (statusText) {
                statusText.className = 'colnectImportStatusText colnectImportDone';
                statusText.textContent = '\u2714 Copied: ' + (j.file_name || 'CSV');
            }
            if (logEl) {
                const line = document.createElement('div');
                line.className = 'colnectLogLine';
                line.textContent = '\u2714 ' + (j.message || 'Copied to destination folder');
                logEl.appendChild(line);
                while (logEl.children.length > 12) logEl.removeChild(logEl.firstChild);
                logEl.scrollTop = logEl.scrollHeight;
            }
        } else if (j.ok && !j.picked) {
            if (statusText) {
                statusText.className = 'colnectImportStatusText';
                statusText.textContent = 'Cancelled';
            }
        } else {
            if (statusText) {
                statusText.className = 'colnectImportStatusText colnectImportFail';
                statusText.textContent = '\u2718 ' + (j.message || 'Copy failed');
            }
            if (logEl) {
                const line = document.createElement('div');
                line.className = 'colnectLogLine';
                line.textContent = '\u2718 ' + (j.message || 'Copy failed');
                logEl.appendChild(line);
                while (logEl.children.length > 12) logEl.removeChild(logEl.firstChild);
                logEl.scrollTop = logEl.scrollHeight;
            }
        }
    } catch (e) {
        if (statusText) {
            statusText.className = 'colnectImportStatusText colnectImportFail';
            statusText.textContent = '\u2718 Copy error';
        }
        if (logEl) {
            const line = document.createElement('div');
            line.className = 'colnectLogLine';
            line.textContent = 'Error: ' + String(e);
            logEl.appendChild(line);
            while (logEl.children.length > 12) logEl.removeChild(logEl.firstChild);
            logEl.scrollTop = logEl.scrollHeight;
        }
    } finally {
        if (btn) btn.disabled = false;
    }
}

async function refreshColnectCandidatesReview() {
    const btn = document.getElementById('refreshColnectBtn');
    const statusBox = document.getElementById('colnectImportStatus');
    const statusText = document.getElementById('colnectImportStatusText');
    const logEl = document.getElementById('colnectImportLog');

    if (btn) btn.disabled = true;
    if (statusBox) statusBox.style.display = '';
    if (statusText) {
        statusText.className = 'colnectImportStatusText';
        statusText.textContent = 'Refreshing candidates\u2026';
    }

    try {
        const ok = await refreshRightCandidatesRealtime();
        if (statusText) {
            if (ok) {
                statusText.className = 'colnectImportStatusText colnectImportDone';
                statusText.textContent = '\u2714 Refreshed (' + rightAll.length + ' candidates)';
            } else {
                statusText.className = 'colnectImportStatusText colnectImportFail';
                statusText.textContent = '\u2718 Refresh failed';
            }
        }
        if (logEl) {
            logEl.style.display = '';
            const line = document.createElement('div');
            line.className = 'colnectLogLine';
            line.textContent = ok ? '\u21bb Right panel candidates refreshed: ' + rightAll.length + ' total' : '\u2718 Failed to refresh right panel candidates';
            logEl.appendChild(line);
            while (logEl.children.length > 12) logEl.removeChild(logEl.firstChild);
            logEl.scrollTop = logEl.scrollHeight;
        }
    } catch (e) {
        if (statusText) {
            statusText.className = 'colnectImportStatusText colnectImportFail';
            statusText.textContent = '\u2718 Refresh error: ' + e;
        }
    } finally {
        if (btn) btn.disabled = false;
    }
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
startBackendHealthPollingCompare();
document.getElementById('reviewSwStartYear')?.addEventListener('change', updateReviewStampWorldCommand);
document.getElementById('reviewSwEndYear')?.addEventListener('change', updateReviewStampWorldCommand);
document.getElementById('reviewSwPreset')?.addEventListener('change', updateReviewStampWorldCommand);
document.getElementById('reviewSwExtraFlags')?.addEventListener('input', updateReviewStampWorldCommand);

// === Per-Stamp Native PDF Style Modal (UI-07) ===
let copiedStampStyle = null;
let stampStyleCurrentRowid = null;
let stampStyleActiveTab = 'frame';
let stampStyleCurrentImageSrc = '';
let stampStyleCurrentMeta = { heading: '', denom: '', rightCol: '', desc: '' };

function defaultStampLabelStyle() {
    return { text: '', font: '', size_pt: null, color: '' };
}

function defaultStampNativeStyle() {
    return {
        background_color: '',
        border_color: '',
        border_style: '',
        no_frame: false,
        inner_border_enabled: false,
        inner_border_offset_mm: null,
        inner_border_width_mm: null,
        inner_border_style: '',
        inner_border_color: '',
        box_size_adjust_mm: null,
        feature_box_auto_expand: false,
        label_above: defaultStampLabelStyle(),
        label_below: defaultStampLabelStyle(),
        label_left: defaultStampLabelStyle(),
        label_right: defaultStampLabelStyle(),
        side_label_wrap_width_mm: null,
        side_label_max_lines: null,
        grayscale: null,
        hide_image: false,
        padding_unit: '',
        padding_h: null,
        padding_v: null,
        stretch_small: null,
        aspect_ratio: '',
        heading_padding_mm: null,
        footer_text_align: '',
        footer_text_pad_mm: null,
        image_rotation_deg: null,
        rotation_adjust_dimensions: true,
        field_visibility: {},
    };
}

function normalizeStampRotationDeg(deg) {
    if (deg === null || deg === undefined || deg === '') return null;
    const n = Number(deg);
    if (!Number.isFinite(n)) return null;
    let d = ((n % 360) + 360) % 360;
    if (d < 0.01 || Math.abs(360 - d) < 0.01) return null;
    if (Math.abs(d - 90) < 0.01) return 90;
    if (Math.abs(d - 180) < 0.01) return 180;
    if (Math.abs(d - 270) < 0.01) return 270;
    return Math.round(d * 100) / 100;
}

function formatStampRotationDeg(deg) {
    const d = normalizeStampRotationDeg(deg);
    if (d === null) return '0°';
    const text = Math.abs(d - Math.round(d)) < 1e-6 ? String(Math.round(d)) : String(d);
    return `${text}°`;
}

function rotatedStampDimsMm(w, h, deg, adjustDims) {
    const d = normalizeStampRotationDeg(deg);
    if (d === null || !adjustDims) return { w, h, changed: false };
    if (Math.abs(d - 180) < 1e-6) return { w, h, changed: false };
    if (Math.abs(d - 90) < 1e-6 || Math.abs(d - 270) < 1e-6) {
        return { w: h, h: w, changed: Math.abs(w - h) > 0.05 };
    }
    const rad = d * Math.PI / 180;
    const c = Math.abs(Math.cos(rad));
    const s = Math.abs(Math.sin(rad));
    return { w: w * c + h * s, h: w * s + h * c, changed: true };
}

function setStampStyleRotation(deg) {
    const input = document.getElementById('ssImageRotationDeg');
    const norm = normalizeStampRotationDeg(deg);
    if (input) input.value = norm === null ? '' : String(norm);
    onStampStyleFieldInput();
}

function rotateStampStyleBy(deltaDeg) {
    const cur = normalizeStampRotationDeg(parseOptNumInput('ssImageRotationDeg')) || 0;
    setStampStyleRotation(cur + deltaDeg);
}

function parseStampNativeStyle(raw) {
    const base = defaultStampNativeStyle();
    const txt = String(raw || '').trim();
    if (!txt) return base;
    try {
        const obj = JSON.parse(txt);
        if (!obj || typeof obj !== 'object') return base;
        return {
            ...base,
            ...obj,
            label_above: { ...defaultStampLabelStyle(), ...(obj.label_above || {}) },
            label_below: { ...defaultStampLabelStyle(), ...(obj.label_below || {}) },
            label_left: { ...defaultStampLabelStyle(), ...(obj.label_left || {}) },
            label_right: { ...defaultStampLabelStyle(), ...(obj.label_right || {}) },
            field_visibility: normalizeLeftEditorFieldVisibility(obj.field_visibility),
        };
    } catch (_) {
        return base;
    }
}

function summarizeStampStylePills(style) {
    const s = style || defaultStampNativeStyle();
    const pills = [];
    if (String(s.background_color || '').trim()) {
        pills.push({ text: `BG: ${s.background_color}`, swatch: s.background_color });
    }
    if (s.no_frame) {
        pills.push({ text: 'No Frame' });
    } else {
        const bParts = [String(s.border_style || '').trim(), String(s.border_color || '').trim()].filter(Boolean);
        if (bParts.length) {
            pills.push({ text: `Border: ${bParts.join(' ')}`, swatch: String(s.border_color || '').trim() || '' });
        }
    }
    if (s.inner_border_enabled) {
        const ibColor = String(s.inner_border_color || '').trim();
        pills.push({ text: `Inner Border${ibColor ? ` (${ibColor})` : ''}`, swatch: ibColor });
    }
    if (s.box_size_adjust_mm !== null && s.box_size_adjust_mm !== undefined && s.box_size_adjust_mm !== '') {
        pills.push({ text: `Box: ${s.box_size_adjust_mm > 0 ? '+' : ''}${s.box_size_adjust_mm}mm` });
    }
    if (s.feature_box_auto_expand) {
        pills.push({ text: 'Dedicated Feature (Auto-Expand)' });
    }
    const clipLbl = (t) => {
        const clean = String(t || '').trim();
        return clean.length > 26 ? `${clean.slice(0, 23)}…` : clean;
    };
    if (String(s.label_above?.text || '').trim()) pills.push({ text: `Above: "${clipLbl(s.label_above.text)}"` });
    if (String(s.label_below?.text || '').trim()) pills.push({ text: `Below: "${clipLbl(s.label_below.text)}"` });
    if (String(s.label_left?.text || '').trim()) pills.push({ text: `Left: "${clipLbl(s.label_left.text)}"` });
    if (String(s.label_right?.text || '').trim()) pills.push({ text: `Right: "${clipLbl(s.label_right.text)}"` });
    if (s.grayscale === true) pills.push({ text: 'Grayscale' });
    else if (s.grayscale === false) pills.push({ text: 'Full Color' });
    if (s.hide_image) pills.push({ text: 'Blank Mount' });
    if (s.padding_h !== null || s.padding_v !== null) {
        const u = s.padding_unit === 'PERCENT' ? '%' : 'mm';
        pills.push({ text: `Img Pad: ${s.padding_h ?? 0}/${s.padding_v ?? s.padding_h ?? 0}${u}` });
    }
    if (s.stretch_small === true) pills.push({ text: 'Stretch Small' });
    else if (s.stretch_small === false) pills.push({ text: 'No Stretch' });
    if (String(s.aspect_ratio || '').trim()) pills.push({ text: `Aspect: ${s.aspect_ratio}` });
    if (s.heading_padding_mm !== null && s.heading_padding_mm !== undefined && s.heading_padding_mm !== '') {
        pills.push({ text: `Head Pad: ${s.heading_padding_mm}mm` });
    }
    if (String(s.footer_text_align || '').trim()) pills.push({ text: `Caption: ${s.footer_text_align}` });
    if (s.footer_text_pad_mm !== null && s.footer_text_pad_mm !== undefined && s.footer_text_pad_mm !== '') {
        pills.push({ text: `Caption Pad: ${s.footer_text_pad_mm}mm` });
    }
    const rotDeg = normalizeStampRotationDeg(s.image_rotation_deg);
    if (rotDeg !== null) {
        let dimNote = '';
        if (s.rotation_adjust_dimensions === false) {
            dimNote = ' (keep size)';
        } else if (Math.abs(rotDeg - 90) < 1e-6 || Math.abs(rotDeg - 270) < 1e-6) {
            dimNote = ' (W↔H)';
        } else if (Math.abs(rotDeg - 180) >= 1e-6) {
            dimNote = ' (auto W×H)';
        }
        pills.push({ text: `Rotate: ${formatStampRotationDeg(rotDeg)}${dimNote}` });
    }
    return pills;
}

function renderStampStylePillsHtml(pills) {
    if (!pills || !pills.length) return '';
    const chips = pills.map(p => {
        const swatchColor = safeCssColor(p.swatch);
        const sw = swatchColor
            ? `<span class='stampStylePillSwatch' style='background:${html(swatchColor)};'></span>`
            : '';
        return `<span class='stampStylePill'>${sw}${html(p.text)}</span>`;
    }).join('');
    return `<div class='stampStylePillsRow'>
        <span class='stampStylePillsLabel'>Native PDF Style:</span>
        ${chips}
        <button type='button' class='stampStylePillEditBtn' onclick='openStampStyleModal()'>Edit&#8230;</button>
    </div>`;
}

function parseOptNumInput(id) {
    const el = document.getElementById(id);
    if (!el) return null;
    const raw = String(el.value || '').trim();
    if (!raw) return null;
    const n = Number(raw);
    return Number.isFinite(n) ? n : null;
}

function parseOptIntInput(id) {
    const n = parseOptNumInput(id);
    if (n === null) return null;
    const i = Math.round(n);
    return i >= 1 ? i : null;
}

function parseOptBoolSelect(id) {
    const val = String(document.getElementById(id)?.value || '').trim().toLowerCase();
    if (val === 'true') return true;
    if (val === 'false') return false;
    return null;
}

function setStampStyleStatus(msg, kind) {
    const el = document.getElementById('stampStyleModalStatus');
    if (!el) return;
    el.textContent = msg || '';
    el.classList.remove('is-error', 'is-ok');
    if (kind === 'error') el.classList.add('is-error');
    else if (kind === 'ok') el.classList.add('is-ok');
}

function syncColorPickerFromText(textId, pickerId) {
    const txt = String(document.getElementById(textId)?.value || '').trim();
    const picker = document.getElementById(pickerId);
    if (!picker) return;
    if (/^#[0-9a-fA-F]{6}$/.test(txt)) {
        picker.value = txt.toLowerCase();
    }
}

function setStampStyleColor(inputId, value) {
    const el = document.getElementById(inputId);
    if (el) el.value = value || '';
    onStampStyleFieldInput();
}

function applyStampStyleColorPicker(inputId, hexValue) {
    const el = document.getElementById(inputId);
    if (el) el.value = hexValue || '';
    onStampStyleFieldInput();
}

function switchStampStyleTab(tabName) {
    stampStyleActiveTab = tabName || 'frame';
    ['frame', 'labels', 'image'].forEach(name => {
        const btn = document.getElementById(`ssTabBtn_${name}`);
        const pane = document.getElementById(`stampStyleTab_${name}`);
        const active = name === stampStyleActiveTab;
        if (btn) {
            btn.classList.toggle('is-active', active);
            btn.setAttribute('aria-selected', active ? 'true' : 'false');
        }
        if (pane) pane.classList.toggle('is-active', active);
    });
}

function readStampStyleForm() {
    const val = id => String(document.getElementById(id)?.value || '').trim();
    const checked = id => !!document.getElementById(id)?.checked;

    const tbFont = val('ssLabelTBFont');
    const tbSize = parseOptNumInput('ssLabelTBSize');
    const tbColor = val('ssLabelTBColor');
    const lrFont = val('ssLabelLRFont');
    const lrSize = parseOptNumInput('ssLabelLRSize');
    const lrColor = val('ssLabelLRColor');

    const aboveText = val('ssLabelAboveText');
    const belowText = val('ssLabelBelowText');
    const leftText = val('ssLabelLeftText');
    const rightText = val('ssLabelRightText');

    const innerEnabled = checked('ssInnerBorderEnabled');
    return {
        background_color: val('ssBackgroundColor'),
        border_color: val('ssBorderColor'),
        border_style: val('ssBorderStyle'),
        no_frame: checked('ssNoFrame'),
        inner_border_enabled: innerEnabled,
        inner_border_offset_mm: innerEnabled ? parseOptNumInput('ssInnerBorderOffset') : null,
        inner_border_width_mm: innerEnabled ? parseOptNumInput('ssInnerBorderWidth') : null,
        inner_border_style: innerEnabled ? val('ssInnerBorderStyle') : '',
        inner_border_color: innerEnabled ? val('ssInnerBorderColor') : '',
        box_size_adjust_mm: parseOptNumInput('ssBoxSizeAdjust'),
        feature_box_auto_expand: checked('ssFeatureBoxAutoExpand'),
        label_above: aboveText ? { text: aboveText, font: tbFont, size_pt: tbSize, color: tbColor } : defaultStampLabelStyle(),
        label_below: belowText ? { text: belowText, font: tbFont, size_pt: tbSize, color: tbColor } : defaultStampLabelStyle(),
        label_left: leftText ? { text: leftText, font: lrFont, size_pt: lrSize, color: lrColor } : defaultStampLabelStyle(),
        label_right: rightText ? { text: rightText, font: lrFont, size_pt: lrSize, color: lrColor } : defaultStampLabelStyle(),
        side_label_wrap_width_mm: parseOptNumInput('ssSideLabelWrapWidth'),
        side_label_max_lines: parseOptIntInput('ssSideLabelMaxLines'),
        grayscale: parseOptBoolSelect('ssGrayscale'),
        hide_image: checked('ssHideImage'),
        padding_unit: val('ssPaddingUnit'),
        padding_h: parseOptNumInput('ssPaddingH'),
        padding_v: parseOptNumInput('ssPaddingV'),
        stretch_small: parseOptBoolSelect('ssStretchSmall'),
        aspect_ratio: val('ssAspectRatio'),
        heading_padding_mm: parseOptNumInput('ssHeadingPadding'),
        footer_text_align: val('ssFooterTextAlign'),
        footer_text_pad_mm: parseOptNumInput('ssFooterTextPad'),
        image_rotation_deg: normalizeStampRotationDeg(parseOptNumInput('ssImageRotationDeg')),
        rotation_adjust_dimensions: checked('ssRotationAdjustDims'),
    };
}

function populateStampStyleForm(style) {
    const s = style || defaultStampNativeStyle();
    const setVal = (id, v) => {
        const el = document.getElementById(id);
        if (el) el.value = (v === null || v === undefined) ? '' : String(v);
    };
    const setChk = (id, v) => {
        const el = document.getElementById(id);
        if (el) el.checked = !!v;
    };

    setVal('ssBackgroundColor', s.background_color || '');
    setVal('ssBorderColor', s.border_color || '');
    const normBorderStyle = (v) => {
        const u = String(v || '').toUpperCase();
        if (u === 'DOUBLE') return 'SOLID';
        return ['SOLID', 'DOTTED', 'DASHED', 'DOT_DASH', 'BLANK', 'CORNER'].includes(u) ? u : '';
    };
    const normFooterAlign = (v) => {
        const u = String(v || '').toUpperCase();
        if (u === 'CENTRE') return 'CENTER';
        if (u === 'CNR_CENTRE') return 'CNR_CENTER';
        if (u === 'LEFT' || u === 'RIGHT') return 'ALIGN';
        return ['ALIGN', 'CENTER', 'CNR_CENTER'].includes(u) ? u : '';
    };
    setVal('ssBorderStyle', normBorderStyle(s.border_style));
    setChk('ssNoFrame', s.no_frame);
    setChk('ssInnerBorderEnabled', s.inner_border_enabled);
    setVal('ssInnerBorderOffset', s.inner_border_offset_mm);
    setVal('ssInnerBorderWidth', s.inner_border_width_mm);
    setVal('ssInnerBorderStyle', normBorderStyle(s.inner_border_style));
    setVal('ssInnerBorderColor', s.inner_border_color || '');
    setVal('ssBoxSizeAdjust', s.box_size_adjust_mm);
    setChk('ssFeatureBoxAutoExpand', s.feature_box_auto_expand);

    const primaryTB = (s.label_above && s.label_above.text) ? s.label_above : (s.label_below || defaultStampLabelStyle());
    const primaryLR = (s.label_left && s.label_left.text) ? s.label_left : (s.label_right || defaultStampLabelStyle());
    setVal('ssLabelAboveText', s.label_above?.text || '');
    setVal('ssLabelBelowText', s.label_below?.text || '');
    setVal('ssLabelTBFont', primaryTB.font || '');
    setVal('ssLabelTBSize', primaryTB.size_pt);
    setVal('ssLabelTBColor', primaryTB.color || '');
    setVal('ssLabelLeftText', s.label_left?.text || '');
    setVal('ssLabelRightText', s.label_right?.text || '');
    setVal('ssLabelLRFont', primaryLR.font || '');
    setVal('ssLabelLRSize', primaryLR.size_pt);
    setVal('ssLabelLRColor', primaryLR.color || '');
    setVal('ssSideLabelWrapWidth', s.side_label_wrap_width_mm);
    setVal('ssSideLabelMaxLines', s.side_label_max_lines);

    setVal('ssGrayscale', s.grayscale === true ? 'true' : (s.grayscale === false ? 'false' : ''));
    setChk('ssHideImage', s.hide_image);
    setVal('ssPaddingUnit', s.padding_unit || '');
    setVal('ssPaddingH', s.padding_h);
    setVal('ssPaddingV', s.padding_v);
    setVal('ssStretchSmall', s.stretch_small === true ? 'true' : (s.stretch_small === false ? 'false' : ''));
    setVal('ssAspectRatio', s.aspect_ratio || '');
    setVal('ssHeadingPadding', s.heading_padding_mm);
    setVal('ssFooterTextAlign', normFooterAlign(s.footer_text_align));
    setVal('ssFooterTextPad', s.footer_text_pad_mm);
    const normRot = normalizeStampRotationDeg(s.image_rotation_deg);
    setVal('ssImageRotationDeg', normRot === null ? '' : normRot);
    setChk('ssRotationAdjustDims', s.rotation_adjust_dimensions !== false);

    syncColorPickerFromText('ssBackgroundColor', 'ssBackgroundColorPicker');
    syncColorPickerFromText('ssBorderColor', 'ssBorderColorPicker');
    syncColorPickerFromText('ssInnerBorderColor', 'ssInnerBorderColorPicker');
    syncColorPickerFromText('ssLabelTBColor', 'ssLabelTBColorPicker');
    syncColorPickerFromText('ssLabelLRColor', 'ssLabelLRColorPicker');
}

function mapPdfBorderStyleToCss(styleToken) {
    const t = String(styleToken || '').toUpperCase();
    if (t === 'DASHED' || t === 'DOT_DASH') return 'dashed';
    if (t === 'DOTTED') return 'dotted';
    if (t === 'CORNER') return 'corner';
    if (t === 'BLANK') return 'none';
    return 'solid';
}

function buildCornerMarksBackground(color) {
    const c = color || '#111827';
    return [
        `linear-gradient(to right, ${c} 2px, transparent 2px) 0 0 / 12px 12px no-repeat`,
        `linear-gradient(to bottom, ${c} 2px, transparent 2px) 0 0 / 12px 12px no-repeat`,
        `linear-gradient(to left, ${c} 2px, transparent 2px) 100% 0 / 12px 12px no-repeat`,
        `linear-gradient(to bottom, ${c} 2px, transparent 2px) 100% 0 / 12px 12px no-repeat`,
        `linear-gradient(to right, ${c} 2px, transparent 2px) 0 100% / 12px 12px no-repeat`,
        `linear-gradient(to top, ${c} 2px, transparent 2px) 0 100% / 12px 12px no-repeat`,
        `linear-gradient(to left, ${c} 2px, transparent 2px) 100% 100% / 12px 12px no-repeat`,
        `linear-gradient(to top, ${c} 2px, transparent 2px) 100% 100% / 12px 12px no-repeat`,
    ].join(', ');
}

function applyLabelFontToPreviewEl(el, fontCode, sizePt, color) {
    if (!el) return;
    const fc = String(fontCode || 'HN').toUpperCase();
    if (fc.startsWith('T')) el.style.fontFamily = 'Georgia, "Times New Roman", serif';
    else if (fc.startsWith('C')) el.style.fontFamily = '"Courier New", monospace';
    else el.style.fontFamily = 'system-ui, -apple-system, sans-serif';
    el.style.fontWeight = (fc.endsWith('B') || fc.endsWith('S')) ? '700' : '400';
    el.style.fontStyle = (fc.endsWith('I') || fc.endsWith('S')) ? 'italic' : 'normal';
    const px = sizePt && Number.isFinite(sizePt) ? Math.max(9, Math.min(20, sizePt * 1.6)) : 11;
    el.style.fontSize = `${px.toFixed(1)}px`;
    el.style.color = color || '#0f172a';
}

function updateStampStylePreview() {
    const s = readStampStyleForm();
    const innerWrap = document.getElementById('ssInnerBorderFields');
    if (innerWrap) innerWrap.classList.toggle('is-disabled', !s.inner_border_enabled);

    const box = document.getElementById('stampStylePrevBox');
    const inner = document.getElementById('stampStylePrevInner');
    const img = document.getElementById('stampStylePrevImg');
    const noImg = document.getElementById('stampStylePrevNoImg');

    if (box) {
        const bgCol = s.background_color || '#ffffff';
        box.style.background = bgCol;
        if (s.no_frame || s.border_style === 'BLANK') {
            box.style.border = '1px dashed rgba(148,163,184,0.45)';
        } else {
            const bCss = mapPdfBorderStyleToCss(s.border_style);
            const bCol = s.border_color || '#111827';
            if (bCss === 'corner') {
                box.style.border = '1px dashed rgba(148,163,184,0.28)';
                box.style.background = `${buildCornerMarksBackground(bCol)}, ${bgCol}`;
            } else {
                box.style.border = `2px ${bCss} ${bCol}`;
            }
        }
        const adj = Number(s.box_size_adjust_mm || 0);
        const hasInsidePrevLabels = !!(String(s.label_above?.text || '').trim() || String(s.label_below?.text || '').trim());
        box.classList.toggle('is-auto-expanded', !!s.feature_box_auto_expand && hasInsidePrevLabels);
        const pv = stampStylePreviewData;
        const curLeft = left.find(item => String(item.rowid) === String(stampStyleCurrentRowid)) || left[leftIdx];
        const fallbackW = (curLeft && Number(curLeft.colnect_width) > 0) ? Number(curLeft.colnect_width) : 36;
        const fallbackH = (curLeft && Number(curLeft.colnect_height) > 0) ? Number(curLeft.colnect_height) : 40;
        const rawEstW = pv ? Number(pv.est_width_mm || fallbackW) : fallbackW;
        const rawEstH = pv ? Number(pv.est_height_mm || fallbackH) : fallbackH;
        const rotEst = rotatedStampDimsMm(rawEstW, rawEstH, s.image_rotation_deg, s.rotation_adjust_dimensions !== false);
        const aspect = (rotEst.w > 0 && rotEst.h > 0) ? (rotEst.w / rotEst.h) : (132 / 148);
        const maxSide = Math.max(110, Math.min(196, 152 + adj * 2));
        let boxW;
        let boxH;
        if (aspect >= 1) {
            boxW = Math.max(96, Math.min(204, maxSide * 1.15));
            boxH = Math.max(66, Math.min(188, boxW / aspect));
        } else {
            boxH = Math.max(104, Math.min(204, maxSide * 1.12));
            boxW = Math.max(66, Math.min(188, boxH * aspect));
        }
        box.style.width = `${boxW.toFixed(0)}px`;
        box.style.height = `${boxH.toFixed(0)}px`;
        const padH = s.padding_h != null ? Number(s.padding_h) : 2.0;
        const padV = s.padding_v != null ? Number(s.padding_v) : 2.0;
        const padPxH = Math.max(2, Math.min(18, 3 + padH * 1.6));
        const padPxV = Math.max(2, Math.min(18, 3 + padV * 1.6));
        box.style.padding = `${padPxV.toFixed(1)}px ${padPxH.toFixed(1)}px`;
    }

    if (inner) {
        inner.style.background = 'transparent';
        if (s.inner_border_enabled) {
            const ibCss = mapPdfBorderStyleToCss(s.inner_border_style);
            const ibColor = s.inner_border_color || s.border_color || '#334155';
            if (ibCss === 'none') {
                inner.style.border = '0 solid transparent';
            } else if (ibCss === 'corner') {
                inner.style.border = '0 solid transparent';
                inner.style.background = buildCornerMarksBackground(ibColor);
            } else {
                inner.style.border = `1.5px ${ibCss} ${ibColor}`;
            }
            const offPx = Math.max(2, Math.min(14, Number(s.inner_border_offset_mm ?? 1.0) * 3));
            inner.style.padding = `${offPx.toFixed(1)}px`;
        } else {
            inner.style.border = '0 solid transparent';
            inner.style.padding = '2px';
        }
    }

    const rotDeg = normalizeStampRotationDeg(s.image_rotation_deg) || 0;
    const quickBadge = document.getElementById('ssQuickRotateReadout');
    if (quickBadge) quickBadge.textContent = formatStampRotationDeg(rotDeg);
    const pvDims = stampStylePreviewData;
    const curLeftDims = left.find(item => String(item.rowid) === String(stampStyleCurrentRowid)) || left[leftIdx];
    const fbW = (curLeftDims && Number(curLeftDims.colnect_width) > 0) ? Number(curLeftDims.colnect_width) : 36;
    const fbH = (curLeftDims && Number(curLeftDims.colnect_height) > 0) ? Number(curLeftDims.colnect_height) : 25;
    const baseEstW = pvDims ? Number(pvDims.est_width_mm || fbW) : fbW;
    const baseEstH = pvDims ? Number(pvDims.est_height_mm || fbH) : fbH;
    const rawBaseBoxW = pvDims ? Number(pvDims.base_box_width_mm || (baseEstW + 3)) : (baseEstW + 3);
    const rawBaseBoxH = pvDims ? Number(pvDims.base_box_height_mm || (baseEstH + 3)) : (baseEstH + 3);
    const extraBoxW = rawBaseBoxW - baseEstW;
    const extraBoxH = rawBaseBoxH - baseEstH;
    const adjMm = Number(s.box_size_adjust_mm || 0);
    const rdDims = rotatedStampDimsMm(baseEstW, baseEstH, rotDeg, s.rotation_adjust_dimensions !== false);
    const effBoxW = Math.max(10, rdDims.w + extraBoxW + adjMm);
    const effBoxH = Math.max(10, rdDims.h + extraBoxH + adjMm);
    const adjLabel = adjMm !== 0 ? ` (${adjMm > 0 ? '+' : ''}${adjMm.toFixed(1)} mm adjust)` : '';

    const dimsBar = document.getElementById('stampStyleDimsBar');
    if (dimsBar) {
        dimsBar.classList.toggle('is-rotated', rotDeg !== 0);
        if (rotDeg === 0) {
            dimsBar.innerHTML = `<strong>Stamp:</strong> ${baseEstW.toFixed(1)} &times; ${baseEstH.toFixed(1)} mm &nbsp;&bull;&nbsp; <strong>Frame Box:</strong> ${effBoxW.toFixed(1)} &times; ${effBoxH.toFixed(1)} mm${html(adjLabel)}`;
        } else if (s.rotation_adjust_dimensions === false) {
            dimsBar.innerHTML = `<strong>Stamp:</strong> ${baseEstW.toFixed(1)} &times; ${baseEstH.toFixed(1)} mm (kept @ ${html(formatStampRotationDeg(rotDeg))}) &nbsp;&bull;&nbsp; <strong>Frame Box:</strong> ${effBoxW.toFixed(1)} &times; ${effBoxH.toFixed(1)} mm${html(adjLabel)}`;
        } else if (Math.abs(rotDeg - 90) < 1e-6 || Math.abs(rotDeg - 270) < 1e-6) {
            dimsBar.innerHTML = `<strong>Stamp:</strong> ${baseEstW.toFixed(1)} &times; ${baseEstH.toFixed(1)} &rarr; <strong>${rdDims.w.toFixed(1)} &times; ${rdDims.h.toFixed(1)} mm</strong> (W&harr;H) &nbsp;&bull;&nbsp; <strong>Frame Box:</strong> ${effBoxW.toFixed(1)} &times; ${effBoxH.toFixed(1)} mm${html(adjLabel)}`;
        } else if (Math.abs(rotDeg - 180) < 1e-6) {
            dimsBar.innerHTML = `<strong>Stamp:</strong> ${rdDims.w.toFixed(1)} &times; ${rdDims.h.toFixed(1)} mm (180&deg;) &nbsp;&bull;&nbsp; <strong>Frame Box:</strong> ${effBoxW.toFixed(1)} &times; ${effBoxH.toFixed(1)} mm${html(adjLabel)}`;
        } else {
            dimsBar.innerHTML = `<strong>Stamp:</strong> ${baseEstW.toFixed(1)} &times; ${baseEstH.toFixed(1)} &rarr; <strong>${rdDims.w.toFixed(1)} &times; ${rdDims.h.toFixed(1)} mm</strong> (${html(formatStampRotationDeg(rotDeg))}) &nbsp;&bull;&nbsp; <strong>Frame Box:</strong> ${effBoxW.toFixed(1)} &times; ${effBoxH.toFixed(1)} mm${html(adjLabel)}`;
        }
    }

    const tab1Dims = document.getElementById('ssBoxSizingDimsReadout');
    if (tab1Dims) {
        tab1Dims.classList.toggle('is-rotated', rotDeg !== 0);
        if (rotDeg !== 0 && s.rotation_adjust_dimensions !== false && Math.abs(rotDeg - 180) >= 1e-6) {
            tab1Dims.innerHTML = `<strong>Effective Stamp Size:</strong> ${rdDims.w.toFixed(1)} &times; ${rdDims.h.toFixed(1)} mm (rotated ${html(formatStampRotationDeg(rotDeg))} from ${baseEstW.toFixed(1)} &times; ${baseEstH.toFixed(1)} mm) &nbsp;&bull;&nbsp; <strong>Final Frame Box:</strong> ${effBoxW.toFixed(1)} &times; ${effBoxH.toFixed(1)} mm${html(adjLabel)}`;
        } else {
            tab1Dims.innerHTML = `<strong>Effective Stamp Size:</strong> ${rdDims.w.toFixed(1)} &times; ${rdDims.h.toFixed(1)} mm &nbsp;&bull;&nbsp; <strong>Final Frame Box:</strong> ${effBoxW.toFixed(1)} &times; ${effBoxH.toFixed(1)} mm${html(adjLabel)}`;
        }
    }

    const rotReadout = document.getElementById('ssRotationDimsReadout');
    if (rotReadout) {
        if (rotDeg === 0) {
            rotReadout.textContent = `Current unrotated stamp size: ${baseEstW.toFixed(1)} × ${baseEstH.toFixed(1)} mm (frame box: ${effBoxW.toFixed(1)} × ${effBoxH.toFixed(1)} mm).`;
        } else {
            if (s.rotation_adjust_dimensions === false) {
                rotReadout.textContent = `Rotated ${formatStampRotationDeg(rotDeg)} — keeping original ${baseEstW.toFixed(1)} × ${baseEstH.toFixed(1)} mm stamp size (frame box: ${effBoxW.toFixed(1)} × ${effBoxH.toFixed(1)} mm).`;
            } else if (Math.abs(rotDeg - 90) < 1e-6 || Math.abs(rotDeg - 270) < 1e-6) {
                rotReadout.textContent = `Rotated ${formatStampRotationDeg(rotDeg)} — dimensions swapped: ${baseEstW.toFixed(1)} × ${baseEstH.toFixed(1)} mm → ${rdDims.w.toFixed(1)} × ${rdDims.h.toFixed(1)} mm (frame box: ${effBoxW.toFixed(1)} × ${effBoxH.toFixed(1)} mm).`;
            } else if (Math.abs(rotDeg - 180) < 1e-6) {
                rotReadout.textContent = `Rotated 180° — dimensions remain ${rdDims.w.toFixed(1)} × ${rdDims.h.toFixed(1)} mm (frame box: ${effBoxW.toFixed(1)} × ${effBoxH.toFixed(1)} mm).`;
            } else {
                rotReadout.textContent = `Rotated ${formatStampRotationDeg(rotDeg)} — bounding box updated: ${baseEstW.toFixed(1)} × ${baseEstH.toFixed(1)} mm → ${rdDims.w.toFixed(1)} × ${rdDims.h.toFixed(1)} mm (frame box: ${effBoxW.toFixed(1)} × ${effBoxH.toFixed(1)} mm).`;
            }
        }
    }

    const imgWrap = document.getElementById('stampStylePrevImgWrap');
    const showImage = !s.hide_image && b(stampStyleCurrentImageSrc);
    if (img && noImg) {
        if (showImage) {
            if (img.getAttribute('data-src') !== stampStyleCurrentImageSrc) {
                img.setAttribute('data-src', stampStyleCurrentImageSrc);
                img.src = stampStyleCurrentImageSrc;
            }
            if (imgWrap) imgWrap.style.display = 'flex';
            img.style.display = 'block';
            img.style.filter = s.grayscale === true ? 'grayscale(100%)' : 'none';
            img.style.objectFit = s.aspect_ratio === 'FIT' ? 'fill' : 'contain';
            if (rotDeg === 0) {
                img.style.transform = '';
                img.style.width = '';
                img.style.height = '';
                img.style.maxWidth = '';
                img.style.maxHeight = '';
                if (imgWrap) imgWrap.style.minHeight = '';
            } else {
                const nw = (img.naturalWidth > 0) ? img.naturalWidth : (stampStylePreviewData?.est_width_mm || 100);
                const nh = (img.naturalHeight > 0) ? img.naturalHeight : (stampStylePreviewData?.est_height_mm || 100);
                const isAutoExp = !!s.feature_box_auto_expand && !!(String(s.label_above?.text || '').trim() || String(s.label_below?.text || '').trim());
                const availW = isAutoExp
                    ? 112
                    : Math.max(36, (imgWrap && imgWrap.clientWidth > 16) ? imgWrap.clientWidth - 4 : (box ? box.clientWidth - 16 : 110));
                const availH = isAutoExp
                    ? 84
                    : Math.max(36, (imgWrap && imgWrap.clientHeight > 16) ? imgWrap.clientHeight - 4 : (box ? box.clientHeight - 16 : 110));
                const rad = rotDeg * Math.PI / 180;
                const c = Math.abs(Math.cos(rad));
                const sn = Math.abs(Math.sin(rad));
                const rw = nw * c + nh * sn;
                const rh = nw * sn + nh * c;
                const scale = (rw > 0 && rh > 0) ? Math.min(availW / rw, availH / rh) : 1;
                img.style.maxWidth = 'none';
                img.style.maxHeight = 'none';
                img.style.width = `${Math.max(12, nw * scale).toFixed(1)}px`;
                img.style.height = `${Math.max(12, nh * scale).toFixed(1)}px`;
                img.style.transform = `rotate(${rotDeg}deg)`;
                if (imgWrap) {
                    imgWrap.style.minHeight = isAutoExp ? `${Math.max(24, Math.ceil(rh * scale) + 6)}px` : '';
                }
            }
            noImg.style.display = 'none';
        } else {
            if (imgWrap) imgWrap.style.display = 'none';
            img.style.display = 'none';
            noImg.style.display = 'block';
            noImg.textContent = s.hide_image ? 'Hidden (Blank Mount Box)' : 'No Image Available';
        }
    }

    const aboveEl = document.getElementById('stampStylePrevAbove');
    const belowEl = document.getElementById('stampStylePrevBelow');
    const leftEl = document.getElementById('stampStylePrevLeft');
    const rightEl = document.getElementById('stampStylePrevRight');

    if (aboveEl) {
        const txt = String(s.label_above.text || '').trim();
        aboveEl.textContent = txt;
        aboveEl.style.display = txt ? 'block' : 'none';
        applyLabelFontToPreviewEl(aboveEl, s.label_above.font, s.label_above.size_pt, s.label_above.color);
    }
    if (belowEl) {
        const txt = String(s.label_below.text || '').trim();
        belowEl.textContent = txt;
        belowEl.style.display = txt ? 'block' : 'none';
        applyLabelFontToPreviewEl(belowEl, s.label_below.font, s.label_below.size_pt, s.label_below.color);
    }

    const headEl = document.getElementById('stampStylePrevHeading');
    if (headEl) {
        headEl.textContent = stampStyleCurrentMeta.heading || '';
        headEl.style.display = stampStyleCurrentMeta.heading ? 'block' : 'none';
        const headPadPx = Math.max(0, Math.min(16, 2 + Number(s.heading_padding_mm || 0) * 2.5));
        headEl.style.marginBottom = `${headPadPx.toFixed(1)}px`;
    }

    const capEl = document.getElementById('stampStylePrevCaption');
    if (capEl) {
        const capPadPx = Math.max(0, Math.min(16, 2 + Number(s.footer_text_pad_mm || 0) * 2.5));
        capEl.style.marginTop = `${capPadPx.toFixed(1)}px`;
        const alignMode = String(s.footer_text_align || 'ALIGN').toUpperCase();
        const denom = stampStyleCurrentMeta.denom || '';
        const rightCol = stampStyleCurrentMeta.rightCol || '';
        const desc = stampStyleCurrentMeta.desc || '';
        if (!denom && !rightCol && !desc) {
            capEl.style.display = 'none';
            capEl.innerHTML = '';
        } else {
            capEl.style.display = 'block';
            let rowHtml = '';
            if (denom || rightCol) {
                if (alignMode === 'CENTER') {
                    rowHtml = `<div style='text-align:center;font-weight:600;white-space:pre-line;'>${html([denom, rightCol].filter(Boolean).join(' · '))}</div>`;
                } else if (alignMode === 'CNR_CENTER') {
                    rowHtml = `<div class='stampStylePrevCapRow' style='padding:0 10px;'><span>${html(denom)}</span><span>${html(rightCol)}</span></div>`;
                } else {
                    rowHtml = `<div class='stampStylePrevCapRow'><span>${html(denom)}</span><span>${html(rightCol)}</span></div>`;
                }
            }
            const descHtml = desc ? `<div class='stampStylePrevCapDesc'>${html(desc)}</div>` : '';
            capEl.innerHTML = rowHtml + descHtml;
        }
    }
    if (leftEl) {
        leftEl.textContent = s.label_left.text || '';
        applyLabelFontToPreviewEl(leftEl, s.label_left.font, s.label_left.size_pt, s.label_left.color);
    }
    if (rightEl) {
        rightEl.textContent = s.label_right.text || '';
        applyLabelFontToPreviewEl(rightEl, s.label_right.font, s.label_right.size_pt, s.label_right.color);
    }
    updateStampStyleFitIndicator(s);

    const pills = summarizeStampStylePills(s);
    const badge = document.getElementById('stampStyleOverrideCountBadge');
    if (badge) {
        badge.textContent = pills.length
            ? `${pills.length} Override${pills.length === 1 ? '' : 's'} Active`
            : 'Using Album Defaults';
        badge.classList.toggle('has-overrides', pills.length > 0);
    }
    const pillsWrap = document.getElementById('stampStyleModalSummaryPills');
    if (pillsWrap) {
        if (pills.length) {
            const frag = document.createDocumentFragment();
            pills.forEach(p => {
                const pillEl = document.createElement('span');
                pillEl.className = 'stampStylePill';
                const swatchColor = safeCssColor(p.swatch);
                if (swatchColor) {
                    const swEl = document.createElement('span');
                    swEl.className = 'stampStylePillSwatch';
                    swEl.style.backgroundColor = swatchColor;
                    pillEl.appendChild(swEl);
                }
                pillEl.appendChild(document.createTextNode(String(p.text || '')));
                frag.appendChild(pillEl);
            });
            pillsWrap.replaceChildren(frag);
        } else {
            const emptyEl = document.createElement('span');
            emptyEl.style.fontSize = '11.5px';
            emptyEl.style.color = '#64748b';
            emptyEl.textContent = 'Inherits all defaults from your album config.';
            pillsWrap.replaceChildren(emptyEl);
        }
    }
}

function onStampStyleFieldInput() {
    updateStampStylePreview();
}

let stampStylePreviewData = null;

function estimateWrappedLabelHeightMm(text, sizePt, slotWidthMm) {
    const clean = String(text || '').trim();
    if (!clean) return { lines: 0, heightMm: 0 };
    const pt = (sizePt && Number.isFinite(sizePt) && sizePt > 0) ? Number(sizePt) : 6.0;
    const charW = Math.max(0.8, pt * 0.195);
    const maxChars = Math.max(1, Math.floor(Math.max(4, slotWidthMm) / charW));
    let totalLines = 0;
    for (const para of clean.split('\n')) {
        const words = para.trim().split(/\s+/).filter(Boolean);
        if (!words.length) {
            totalLines += 1;
            continue;
        }
        let lineLen = 0;
        let pLines = 1;
        for (const w of words) {
            if (lineLen === 0) {
                if (w.length > maxChars) {
                    pLines += Math.ceil(w.length / maxChars) - 1;
                    lineLen = w.length % maxChars || maxChars;
                } else {
                    lineLen = w.length;
                }
            } else if (lineLen + 1 + w.length <= maxChars) {
                lineLen += 1 + w.length;
            } else {
                pLines += 1;
                lineLen = w.length > maxChars ? (w.length % maxChars || maxChars) : w.length;
                if (w.length > maxChars) pLines += Math.ceil(w.length / maxChars) - 1;
            }
        }
        totalLines += pLines;
    }
    const lineAdvance = pt * 0.352778 * 1.18;
    return { lines: totalLines, heightMm: totalLines * lineAdvance };
}

function updateStampStyleFitIndicator(s) {
    const el = document.getElementById('stampStyleFitStatus');
    if (!el) return;
    const pv = stampStylePreviewData;
    const adj = Number(s.box_size_adjust_mm || 0);
    const rawBaseW = pv ? Number(pv.base_box_width_mm || 38) : 38;
    const rawBaseH = pv ? Number(pv.base_box_height_mm || 28) : 28;
    const rawEstW = pv ? Number(pv.est_width_mm || 36) : 36;
    const rawEstH = pv ? Number(pv.est_height_mm || 25) : 25;
    const extraW = rawBaseW - rawEstW;
    const extraH = rawBaseH - rawEstH;
    const rotEst = rotatedStampDimsMm(rawEstW, rawEstH, s.image_rotation_deg, s.rotation_adjust_dimensions !== false);
    const estW = rotEst.w;
    const estH = rotEst.h;
    const baseW = estW + extraW;
    const baseH = estH + extraH;
    const pageW = pv ? Number(pv.usable_page_width_mm || 185.9) : 185.9;
    const pageH = pv ? Number(pv.usable_page_height_mm || 249.4) : 249.4;
    const boxW = Math.max(10, baseW + adj);
    const boxH = Math.max(10, baseH + adj);
    const innerInset = s.inner_border_enabled ? (Number(s.inner_border_offset_mm ?? 1.0) + Number(s.inner_border_width_mm ?? 0.2) + 0.4) : 0.7;
    const slotW = Math.max(6, boxW - 2 * innerInset);
    const tbSize = s.label_above?.size_pt || s.label_below?.size_pt || 6.0;
    const aboveEst = estimateWrappedLabelHeightMm(s.label_above?.text, tbSize, slotW);
    const belowEst = estimateWrappedLabelHeightMm(s.label_below?.text, tbSize, slotW);
    const insideTextH = (aboveEst.heightMm > 0 ? aboveEst.heightMm + 1.0 : 0) + (belowEst.heightMm > 0 ? belowEst.heightMm + 1.0 : 0);
    const minPhotoH = s.hide_image ? 0 : 8.0;
    const availInsideH = Math.max(0, boxH - 2 * innerInset);
    const hasSide = !!(String(s.label_left?.text || '').trim() || String(s.label_right?.text || '').trim());
    const reqSideW = Number(s.side_label_wrap_width_mm || 14.0);

    el.classList.remove('is-ok', 'is-warn', 'is-error');
    const sideReserve = hasSide ? Math.min(reqSideW, pageW * 0.28) + 2.0 : 0;
    const expandedSlotW = Math.max(12, pageW - 2 * sideReserve - 2 * innerInset);
    const expandedAbove = estimateWrappedLabelHeightMm(s.label_above?.text, tbSize, expandedSlotW);
    const expandedBelow = estimateWrappedLabelHeightMm(s.label_below?.text, tbSize, expandedSlotW);
    const expandedInsideH = (expandedAbove.heightMm > 0 ? expandedAbove.heightMm + 1.0 : 0)
        + (expandedBelow.heightMm > 0 ? expandedBelow.heightMm + 1.0 : 0);
    const fullPageTextBudgetH = Math.max(10, pageH - estH - 40);

    if (expandedInsideH > fullPageTextBudgetH) {
        el.classList.add('is-warn');
        el.textContent = `Full-page limit reached: Above/Below text (~${expandedInsideH.toFixed(0)} mm even at full page width) exceeds a single page. Native PDF will expand to page margins and trim overflow lines with "..." — shorten text or reduce font size to keep every line.`;
        return;
    }

    const headingLines = stampStyleCurrentMeta.heading ? String(stampStyleCurrentMeta.heading).split('\n').length : 0;
    const captionLines = stampStyleCurrentMeta.desc ? String(stampStyleCurrentMeta.desc).split('\n').length : 0;
    const estMetaH = headingLines * 2.8 + captionLines * 2.5;
    const exceedsHeight = boxH + estMetaH > pageH - 2.0;
    const exceedsWidth = boxW > pageW - 2.0;
    const widthScale = boxW > pageW ? (pageW / boxW) : 1.0;
    const heightAfterWidthFit = Math.max(1.0, boxH * widthScale);
    const exceedsHeightAfterWidthFit = heightAfterWidthFit + estMetaH > pageH - 2.0;
    const isRotated = normalizeStampRotationDeg(s.image_rotation_deg) !== null;
    const canAutoFitHeight = !!s.feature_box_auto_expand || isRotated || (insideTextH > 0 && (insideTextH + minPhotoH) > availInsideH);
    if (exceedsHeight || exceedsWidth) {
        const adjHint = adj > 0 ? ` Reducing Box Size Adjust (+${adj.toFixed(1)} mm) will give it more breathing room.` : '';
        if (exceedsHeightAfterWidthFit && !canAutoFitHeight) {
            el.classList.add('is-error');
            el.textContent = `Exceeds usable page height (${boxW.toFixed(1)}×${boxH.toFixed(1)} mm + ~${estMetaH.toFixed(0)} mm heading/caption > ${pageW.toFixed(0)}×${pageH.toFixed(0)} mm usable page area): Native PDF will not auto-fit height without Dedicated Showcase Row — enable Dedicated Showcase Row or reduce dimensions / Box Size Adjust.${adjHint}`;
            return;
        }
        el.classList.add('is-warn');
        el.textContent = `Tall/wide frame (${boxW.toFixed(1)}×${boxH.toFixed(1)} mm + ~${estMetaH.toFixed(0)} mm heading/caption exceeds ${pageW.toFixed(0)}×${pageH.toFixed(0)} mm usable page area): Native PDF will automatically scale the frame to fit on the page.${adjHint}`;
        return;
    }

    if (s.feature_box_auto_expand) {
        const sideNote = hasSide
            ? ` Side notes auto-wrap cleanly inside the usable page frame.`
            : '';
        el.classList.add('is-ok');
        el.textContent = `Dedicated Showcase Row active: placed alone on its own centered row (box ${boxW.toFixed(1)}×${boxH.toFixed(1)} mm; photo ~${estW.toFixed(1)}×${estH.toFixed(1)} mm inside ${pageW.toFixed(0)}×${pageH.toFixed(0)} mm usable page).${sideNote}`;
        return;
    }

    if (insideTextH > 0 && (insideTextH + minPhotoH) > availInsideH) {
        const sideNote = hasSide ? ' Left/Right side notes stay inside the page border.' : '';
        el.classList.add('is-ok');
        el.textContent = `Auto-assembled unit on PDF: Above/Below text exceeds the standard ${boxW.toFixed(1)}×${boxH.toFixed(1)} mm box, so Native PDF will automatically expand this stamp on its own centered row (up to ${pageW.toFixed(0)}×${pageH.toFixed(0)} mm) while keeping the stamp photo at ~${estW.toFixed(0)}×${estH.toFixed(0)} mm.${sideNote}`;
        return;
    }

    const sideMarginAvail = Math.max(0, (pageW - boxW) / 2 - 1.0);
    if (hasSide && reqSideW > sideMarginAvail) {
        el.classList.add('is-warn');
        el.textContent = `Fits inside ${boxW.toFixed(1)}×${boxH.toFixed(1)} mm box. Side labels will automatically clamp to ${sideMarginAvail.toFixed(1)} mm so they stay inside the page border.`;
        return;
    }

    el.classList.add('is-ok');
    el.textContent = `Fits cleanly inside ${boxW.toFixed(1)}×${boxH.toFixed(1)} mm box (usable page frame: ${pageW.toFixed(0)}×${pageH.toFixed(0)} mm).`;
}

async function fetchStampPreviewText(rowid) {
    try {
        const res = await fetch(`/api/stamp-preview-text?rowid=${encodeURIComponent(rowid)}`);
        const data = await res.json();
        if (!data || !data.ok || !data.preview) return;
        if (String(stampStyleCurrentRowid) !== String(rowid)) return;
        stampStylePreviewData = data.preview;
        stampStyleCurrentMeta = {
            heading: data.preview.heading || '',
            denom: data.preview.left || '',
            rightCol: data.preview.right || '',
            desc: data.preview.centre || '',
        };
        updateStampStylePreview();
    } catch (_) {
        // Keep fast local fallback preview if endpoint is unavailable
    }
}

function openStampStyleModal() {
    const l = left[leftIdx];
    if (!l) {
        alert('No base stamp is currently selected on the left.');
        return;
    }
    stampStyleCurrentRowid = l.rowid;
    stampStyleCurrentImageSrc = b(l.image_abs)
        ? `/image?path=${encodeURIComponent(l.image_abs)}`
        : (l.stampworld_image_url || '');
    const rawDesc = String(l.colnect_name || l.description || '').trim();
    const shortDesc = rawDesc.length > 54 ? `${rawDesc.slice(0, 51)}…` : rawDesc;
    const catNum = String(l.sg_number || '').trim();
    const denomVal = String(l.denomination || l.colnect_face_value || '').trim();
    const rightVal = String(l.year || '').trim();
    stampStyleCurrentMeta = {
        heading: catNum ? `#${catNum}` : '',
        denom: denomVal,
        rightCol: rightVal,
        desc: shortDesc,
    };

    const infoEl = document.getElementById('stampStyleStampInfo');
    if (infoEl) {
        const cat = fmt(l.sg_number);
        const yr = fmt(l.year);
        const ser = fmt(l.series);
        infoEl.textContent = `Row #${l.rowid} | Catalog #${cat} | Year: ${yr} | Series: ${ser}`;
    }

    const applySeriesBtn = document.getElementById('stampStyleApplySeriesBtn');
    const hasSeries = !!String(l.series || '').trim();
    if (applySeriesBtn) {
        applySeriesBtn.disabled = !hasSeries;
        applySeriesBtn.title = hasSeries
            ? `Apply this style to every stamp in series "${l.series}"`
            : 'This stamp does not have a series name';
    }

    const pasteBtn = document.getElementById('stampStylePasteBtn');
    if (pasteBtn) pasteBtn.disabled = !copiedStampStyle;

    stampStylePreviewData = null;
    populateStampStyleForm(parseStampNativeStyle(l.native_style_json));
    switchStampStyleTab('frame');
    updateStampStylePreview();
    fetchStampPreviewText(l.rowid);
    setStampStyleStatus('Ready — changes are previewed live and saved to SQLite.', '');

    updateStampStyleDbUpgradeNotice();
    const backdrop = document.getElementById('stampStyleBackdrop');
    if (backdrop) backdrop.style.display = 'flex';
}

function closeStampStyleModal() {
    const backdrop = document.getElementById('stampStyleBackdrop');
    if (backdrop) backdrop.style.display = 'none';
}

function resetStampStyleForm() {
    populateStampStyleForm(defaultStampNativeStyle());
    updateStampStylePreview();
    setStampStyleStatus('Reset to album defaults — click Save Stamp Style to apply.', '');
}

function copyStampStyle() {
    copiedStampStyle = JSON.parse(JSON.stringify(readStampStyleForm()));
    const pasteBtn = document.getElementById('stampStylePasteBtn');
    if (pasteBtn) pasteBtn.disabled = false;
    setStampStyleStatus('Copied current style — navigate to another stamp and click Paste Style.', 'ok');
}

function pasteStampStyle() {
    if (!copiedStampStyle) return;
    populateStampStyleForm(copiedStampStyle);
    updateStampStylePreview();
    setStampStyleStatus('Pasted copied style — click Save Stamp Style to store.', 'ok');
}

async function saveStampStyle(applyToSeries) {
    const l = left.find(item => String(item.rowid) === String(stampStyleCurrentRowid)) || left[leftIdx];
    if (!l) {
        setStampStyleStatus('No stamp selected.', 'error');
        return;
    }
    const stylePayload = readStampStyleForm();
    if (applyToSeries) {
        const seriesName = String(l.series || '').trim();
        if (!seriesName) {
            setStampStyleStatus('Cannot apply to series: this stamp has no series name.', 'error');
            return;
        }
        const seriesCount = left.filter(item => String(item.series || '').trim() === seriesName && Number(item.year || 0) === Number(l.year || 0)).length;
        const ok = confirm(
            `Apply these Native PDF style settings to ALL stamps in series "${seriesName}"` +
            (seriesCount > 0 ? ` (${seriesCount} loaded stamps)` : '') +
            '?\n\nThis overwrites per-stamp Native PDF style overrides for every stamp in that series in SQLite.'
        );
        if (!ok) return;
    }

    const saveBtn = document.getElementById('stampStyleSaveBtn');
    const seriesBtn = document.getElementById('stampStyleApplySeriesBtn');
    if (saveBtn) saveBtn.disabled = true;
    if (seriesBtn) seriesBtn.disabled = true;
    setStampStyleStatus('Saving style to SQLite...', '');

    try {
        const res = await fetch('/save-stamp-style', {
            method: 'POST',
            headers: { 'Content-Type': 'application/json' },
            body: JSON.stringify({
                rowid: Number(l.rowid),
                style: stylePayload,
                apply_to_series: !!applyToSeries,
            }),
        });
        const data = await res.json();
        if (!res.ok || !data.ok) {
            if (data.upgrade_required) {
                setStampStyleStatus('Optional database update required before saving — opening backup & update dialog...', 'error');
                await checkDbUpgradeStatus(false);
                openDbUpgradeDialog();
                return;
            }
            setStampStyleStatus(data.message || 'Failed to save stamp style.', 'error');
            return;
        }
        const styleMap = new Map(
            Array.isArray(data.updated_styles)
                ? data.updated_styles.map(pair => [String(pair[0]), String(pair[1] || '')])
                : []
        );
        const affected = new Set((data.affected_rowids || [l.rowid]).map(id => String(id)));
        const fallbackJson = String(data.native_style_json || '');
        for (const item of left) {
            const key = String(item.rowid);
            if (styleMap.has(key)) {
                item.native_style_json = styleMap.get(key);
            } else if (affected.has(key)) {
                item.native_style_json = fallbackJson;
            }
        }
        const statusEl = document.getElementById('status');
        if (statusEl) statusEl.innerText = data.message || 'Saved stamp style.';
        render();
        closeStampStyleModal();
    } catch (err) {
        setStampStyleStatus(`Save failed: ${err}`, 'error');
    } finally {
        if (saveBtn) saveBtn.disabled = false;
        if (seriesBtn) seriesBtn.disabled = !String(l.series || '').trim();
    }
}

document.addEventListener('keydown', (ev) => {
    if (ev.key === 'Escape') {
        const backdrop = document.getElementById('stampStyleBackdrop');
        if (backdrop && backdrop.style.display === 'flex') {
            closeStampStyleModal();
        }
    }
});


// === Optional Database Update Dialog with Auto-Backup & Auto-Restore (DB-01) ===
window._dbUpgradeStatus = null;

function updateStampStyleDbUpgradeNotice() {
    const notice = document.getElementById('stampStyleDbUpgradeNotice');
    if (!notice) return;
    const needs = !!(window._dbUpgradeStatus && window._dbUpgradeStatus.needs_upgrade);
    notice.style.display = needs ? 'flex' : 'none';
}

async function checkDbUpgradeStatus(allowAutoOpen) {
    try {
        const res = await fetch('/api/db-upgrade-status');
        if (!res.ok) return;
        const data = await res.json();
        window._dbUpgradeStatus = data;
        const badge = document.getElementById('btnDbUpgradeBadge');
        if (data && data.needs_upgrade && Array.isArray(data.upgrades) && data.upgrades.length > 0) {
            if (badge) {
                badge.style.display = 'inline-block';
                badge.textContent = `🗄️ Optional DB Update (${data.upgrades.length})`;
            }
            updateStampStyleDbUpgradeNotice();
            if (allowAutoOpen) {
                const ids = data.upgrades.map(u => u.id).join(',');
                const dismissKey = `stamp_dismissed_db_upgrade_${data.db_path || ''}`;
                let alreadyDismissed = false;
                try {
                    alreadyDismissed = (localStorage.getItem(dismissKey) === ids);
                } catch (_) {}
                const configDialog = document.getElementById('configStaleDialog');
                const configDialogOpen = !!(configDialog && configDialog.open);
                if (!alreadyDismissed && !configDialogOpen) {
                    openDbUpgradeDialog();
                }
            }
        } else {
            if (badge) badge.style.display = 'none';
            updateStampStyleDbUpgradeNotice();
        }
    } catch (_) {
        // Silently ignore transient startup errors
    }
}

function openDbUpgradeDialog() {
    const dialog = document.getElementById('dbUpgradeDialog');
    if (!dialog) return;
    const data = window._dbUpgradeStatus;
    const subtext = document.getElementById('dbUpgradeSubtext');
    const metaLine = document.getElementById('dbUpgradeMetaLine');
    const listEl = document.getElementById('dbUpgradeList');
    const statusBox = document.getElementById('dbUpgradeStatusBox');
    const btnDo = document.getElementById('btnDoDbUpgrade');
    const btnDismiss = document.getElementById('btnDbUpgradeDismiss');

    if (statusBox) statusBox.style.display = 'none';
    if (btnDo) {
        btnDo.disabled = false;
        btnDo.style.display = '';
    }
    if (btnDismiss) btnDismiss.textContent = 'Not Now (Keep Current Database)';

    if (data) {
        const country = data.album_name || reviewCountryName || 'this country';
        const stampCount = Number(data.stamp_count || 0);
        if (subtext) {
            subtext.textContent = `An optional update is available for your ${country} stamp database. Your database works normally as-is, or you can back it up and update now.`;
        }
        if (metaLine) {
            metaLine.innerHTML = `<strong>Database:</strong> <code>${html(data.db_path || '(current database)')}</code> &bull; <strong>Current stamps:</strong> ${html(String(stampCount))} (all preserved)`;
        }
        if (listEl) {
            const upgrades = Array.isArray(data.upgrades) ? data.upgrades : [];
            listEl.innerHTML = upgrades.map(u => `
                <div style='padding:8px 10px;border-radius:6px;background:#f8fafc;border:1px solid #e2e8f0;'>
                    <div style='display:flex;align-items:center;justify-content:space-between;gap:8px;margin-bottom:4px;'>
                        <strong>${html(u.title || u.id)}</strong>
                        <span style='font-size:11px;padding:1px 7px;border-radius:999px;background:#dbeafe;color:#1d4ed8;font-weight:700;'>Optional</span>
                    </div>
                    <div style='color:#334155;line-height:1.45;'>${html(u.summary || '')}</div>
                    <div style='margin-top:4px;font-size:11px;color:#64748b;'>Table: <code>${html(u.table || 'stamps')}</code> &bull; Column(s): <code>${html((u.columns || []).join(', '))}</code></div>
                </div>
            `).join('');
        }
    }

    if (typeof dialog.showModal === 'function') {
        if (!dialog.open) dialog.showModal();
    } else {
        dialog.style.display = 'block';
    }
}

function closeDbUpgradeDialog() {
    const dialog = document.getElementById('dbUpgradeDialog');
    if (!dialog) return;
    if (typeof dialog.close === 'function') {
        if (dialog.open) dialog.close();
    } else {
        dialog.style.display = 'none';
    }
}

function dismissDbUpgradeDialog(dontAskAgain) {
    if (dontAskAgain && window._dbUpgradeStatus && Array.isArray(window._dbUpgradeStatus.upgrades)) {
        const ids = window._dbUpgradeStatus.upgrades.map(u => u.id).join(',');
        const dismissKey = `stamp_dismissed_db_upgrade_${window._dbUpgradeStatus.db_path || ''}`;
        try {
            localStorage.setItem(dismissKey, ids);
        } catch (_) {}
    }
    closeDbUpgradeDialog();
}

async function executeDbUpgrade() {
    const btnDo = document.getElementById('btnDoDbUpgrade');
    const btnDismiss = document.getElementById('btnDbUpgradeDismiss');
    const statusBox = document.getElementById('dbUpgradeStatusBox');
    const statusMsg = document.getElementById('dbUpgradeStatusMsg');

    if (btnDo) btnDo.disabled = true;
    if (statusBox) {
        statusBox.style.display = 'block';
        statusBox.style.background = '#eff6ff';
        statusBox.style.borderColor = '#bfdbfe';
        statusBox.style.color = '#1e3a8a';
    }
    if (statusMsg) {
        statusMsg.innerHTML = '⏳ Creating verified timestamped database backup, applying optional update, and verifying all stamp rows...';
    }

    try {
        const res = await fetch('/api/db-upgrade', {
            method: 'POST',
            headers: { 'Content-Type': 'application/json' },
            body: JSON.stringify({}),
        });
        const data = await res.json();
        if (!res.ok || !data.ok) {
            if (statusBox) {
                statusBox.style.background = '#fef2f2';
                statusBox.style.borderColor = '#fecaca';
                statusBox.style.color = '#991b1b';
            }
            if (statusMsg) {
                statusMsg.innerHTML = `❌ <strong>${html(data.message || 'Database update failed.')}</strong>` +
                    (data.backup_path ? `<br/><small>Backup location: <code>${html(data.backup_path)}</code></small>` : '');
            }
            if (btnDo) btnDo.disabled = false;
            return;
        }

        if (statusBox) {
            statusBox.style.background = '#f0fdf4';
            statusBox.style.borderColor = '#bbf7d0';
            statusBox.style.color = '#166534';
        }
        if (statusMsg) {
            statusMsg.innerHTML = `✅ <strong>${html(data.message || 'Database updated safely!')}</strong>` +
                (data.backup_path ? `<br/><small>Automatic backup saved at: <code>${html(data.backup_path)}</code></small>` : '') +
                `<br/><small>Verified ${html(String(data.stamp_count_after ?? 0))} / ${html(String(data.stamp_count_before ?? 0))} stamps intact. Per-stamp Native PDF styling is now ready to save!</small>`;
        }
        window._dbUpgradeStatus = { ...(window._dbUpgradeStatus || {}), needs_upgrade: false, upgrades: [] };
        const badge = document.getElementById('btnDbUpgradeBadge');
        if (badge) badge.style.display = 'none';
        updateStampStyleDbUpgradeNotice();
        if (btnDo) btnDo.style.display = 'none';
        if (btnDismiss) btnDismiss.textContent = 'Done';
        const topStatus = document.getElementById('status');
        if (topStatus) topStatus.innerText = data.message || 'Database updated safely.';
        loadDbBackupsStatus();
    } catch (err) {
        if (statusBox) {
            statusBox.style.background = '#fef2f2';
            statusBox.style.borderColor = '#fecaca';
            statusBox.style.color = '#991b1b';
        }
        if (statusMsg) {
            statusMsg.innerHTML = `❌ Request failed: ${html(String(err))}`;
        }
        if (btnDo) btnDo.disabled = false;
    }
}

// ---------- Manual Database Backup & Safe Restore (db_backups/) ----------
window._dbBackupsCache = [];
window._dbBackupsDir = '';

function formatBackupSize(bytes) {
    const n = Number(bytes || 0);
    if (n < 1024) return `${n} B`;
    if (n < 1024 * 1024) return `${(n / 1024).toFixed(1)} KB`;
    return `${(n / (1024 * 1024)).toFixed(2)} MB`;
}

function formatBackupTimestamp(epochSecs) {
    const sec = Number(epochSecs || 0);
    if (!sec) return 'Unknown date';
    try {
        return new Date(sec * 1000).toLocaleString();
    } catch (_) {
        return String(sec);
    }
}

function updateDbBackupsUi(data) {
    const backups = Array.isArray(data && data.backups) ? data.backups : [];
    window._dbBackupsCache = backups;
    if (data && data.backups_dir) {
        window._dbBackupsDir = data.backups_dir;
    }

    const badge = document.getElementById('reviewDbBackupCountBadge');
    if (badge) badge.textContent = `Backups: ${backups.length}`;

    const dirEl = document.getElementById('reviewDbBackupsDirPath');
    if (dirEl && window._dbBackupsDir) dirEl.textContent = window._dbBackupsDir;

    const modalDirEl = document.getElementById('dbRestoreFolderPath');
    if (modalDirEl && window._dbBackupsDir) modalDirEl.textContent = window._dbBackupsDir;

    const modalCountryEl = document.getElementById('dbRestoreCountryName');
    if (modalCountryEl && payload && payload.album_name) {
        modalCountryEl.textContent = payload.album_name;
    }

    renderDbBackupListInModal();
}

function renderDbBackupListInModal() {
    const container = document.getElementById('dbBackupListContainer');
    if (!container) return;
    const backups = Array.isArray(window._dbBackupsCache) ? window._dbBackupsCache : [];
    if (!backups.length) {
        container.innerHTML = `<div style='padding:12px;border:1px dashed #cbd5e1;border-radius:8px;color:#64748b;font-size:13px;'>No backups saved yet for this country. Click <strong>Backup Database Now</strong> to save your first verified snapshot.</div>`;
        return;
    }
    container.innerHTML = backups.map((b, idx) => {
        const legacyNote = b.is_legacy_location ? `<span class='dbBackupReasonPill' style='background:#fef3c7;color:#92400e;'>Legacy folder</span>` : '';
        return `
            <div class='dbBackupRow'>
                <div class='dbBackupMeta'>
                    <div class='dbBackupName'>${html(b.file_name || '')}</div>
                    <div class='dbBackupSub'>
                        <span class='dbBackupReasonPill'>${html(b.reason_label || 'Database backup')}</span>
                        ${legacyNote}
                        <span>${html(formatBackupTimestamp(b.modified_epoch_secs))}</span>
                        <span>&middot;</span>
                        <span>${html(formatBackupSize(b.size_bytes))}</span>
                    </div>
                </div>
                <button type='button' class='warn' data-backup-idx='${idx}' onclick='restoreSelectedDbBackupByIndex(${idx})'>Restore This Backup</button>
            </div>
        `;
    }).join('');
}

async function loadDbBackupsStatus() {
    try {
        const res = await fetch('/api/db-backups', { cache: 'no-store' });
        if (!res.ok) return;
        const data = await res.json();
        updateDbBackupsUi(data);
    } catch (_) {
        // Non-fatal
    }
}

async function backupDatabaseNow() {
    const btn = document.getElementById('reviewDbBackupNowBtn');
    const statusEl = document.getElementById('reviewDbBackupStatus');
    const modalStatus = document.getElementById('dbRestoreStatusBox');
    if (btn) btn.disabled = true;
    if (statusEl) {
        statusEl.textContent = 'Creating verified database backup\u2026';
    }
    try {
        const res = await fetch('/api/db-backup-now', {
            method: 'POST',
            headers: { 'Content-Type': 'application/json' },
            body: '{}',
        });
        const data = await res.json();
        updateDbBackupsUi(data);
        if (!res.ok || !data.ok) {
            const msg = (data && data.message) || 'Database backup failed.';
            if (statusEl) statusEl.textContent = `Backup failed: ${msg}`;
            if (modalStatus) {
                modalStatus.style.display = 'block';
                modalStatus.style.background = '#fef2f2';
                modalStatus.style.borderColor = '#fecaca';
                modalStatus.style.color = '#991b1b';
                modalStatus.textContent = `Backup failed: ${msg}`;
            }
            return;
        }
        const okMsg = `Verified backup saved (${formatBackupSize(data.size_bytes)}): ${data.file_name}`;
        if (statusEl) statusEl.textContent = okMsg;
        const topStatus = document.getElementById('status');
        if (topStatus) topStatus.innerText = okMsg;
        if (modalStatus) {
            modalStatus.style.display = 'block';
            modalStatus.style.background = '#f0fdf4';
            modalStatus.style.borderColor = '#bbf7d0';
            modalStatus.style.color = '#166534';
            modalStatus.textContent = okMsg;
        }
    } catch (err) {
        if (statusEl) statusEl.textContent = `Backup request failed: ${String(err)}`;
    } finally {
        if (btn) btn.disabled = false;
    }
}

async function openDbBackupsFolder() {
    const statusEl = document.getElementById('reviewDbBackupStatus');
    try {
        const res = await fetch('/api/open-db-backups-folder', { method: 'POST' });
        const data = await res.json();
        if (data && data.path) {
            window._dbBackupsDir = data.path;
            const dirEl = document.getElementById('reviewDbBackupsDirPath');
            if (dirEl) dirEl.textContent = data.path;
        }
        if (statusEl) {
            statusEl.textContent = (data && data.ok)
                ? `Opened backups folder: ${data.path || ''}`
                : ((data && data.message) || 'Could not open backups folder.');
        }
    } catch (err) {
        if (statusEl) statusEl.textContent = `Could not open backups folder: ${String(err)}`;
    }
}

async function openDbRestoreModal() {
    const dlg = document.getElementById('dbBackupRestoreDialog');
    const modalStatus = document.getElementById('dbRestoreStatusBox');
    if (modalStatus) {
        modalStatus.style.display = 'none';
        modalStatus.textContent = '';
    }
    await loadDbBackupsStatus();
    if (dlg) {
        if (typeof dlg.showModal === 'function') {
            if (!dlg.open) dlg.showModal();
        } else {
            dlg.setAttribute('open', 'open');
        }
    }
}

function closeDbRestoreModal() {
    const dlg = document.getElementById('dbBackupRestoreDialog');
    if (!dlg) return;
    if (typeof dlg.close === 'function') {
        if (dlg.open) dlg.close();
    } else {
        dlg.removeAttribute('open');
    }
}

async function restoreSelectedDbBackupByIndex(idx) {
    const backups = Array.isArray(window._dbBackupsCache) ? window._dbBackupsCache : [];
    const entry = backups[idx];
    if (!entry || !entry.path) return;
    const confirmed = window.confirm(
        `Restore database from:\n\n${entry.file_name}\n(${entry.reason_label || 'Database backup'})\n\nA fresh pre-restore safety backup of your current database will be saved automatically in db_backups/ first, and the Review screen will reload.`
    );
    if (!confirmed) return;

    const modalStatus = document.getElementById('dbRestoreStatusBox');
    const statusEl = document.getElementById('reviewDbBackupStatus');
    if (modalStatus) {
        modalStatus.style.display = 'block';
        modalStatus.style.background = '#eff6ff';
        modalStatus.style.borderColor = '#bfdbfe';
        modalStatus.style.color = '#1e3a8a';
        modalStatus.textContent = 'Saving pre-restore safety backup and restoring selected snapshot\u2026';
    }

    try {
        const res = await fetch('/api/db-restore-backup', {
            method: 'POST',
            headers: { 'Content-Type': 'application/json' },
            body: JSON.stringify({ backup_path: entry.path }),
        });
        const data = await res.json();
        updateDbBackupsUi(data);
        if (!res.ok || !data.ok) {
            const msg = (data && data.message) || 'Restore failed.';
            if (modalStatus) {
                modalStatus.style.background = '#fef2f2';
                modalStatus.style.borderColor = '#fecaca';
                modalStatus.style.color = '#991b1b';
                modalStatus.textContent = `Restore failed: ${msg}`;
            }
            if (statusEl) statusEl.textContent = `Restore failed: ${msg}`;
            return;
        }
        if (modalStatus) {
            modalStatus.style.background = '#f0fdf4';
            modalStatus.style.borderColor = '#bbf7d0';
            modalStatus.style.color = '#166534';
            modalStatus.textContent = `${data.message || 'Database restored!'} Reloading Review screen\u2026`;
        }
        if (statusEl) statusEl.textContent = data.message || 'Database restored cleanly.';
        setTimeout(() => window.location.reload(), 900);
    } catch (err) {
        if (modalStatus) {
            modalStatus.style.background = '#fef2f2';
            modalStatus.style.borderColor = '#fecaca';
            modalStatus.style.color = '#991b1b';
            modalStatus.textContent = `Restore request failed: ${String(err)}`;
        }
    }
}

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

initCollapsibleSections();
initCompareScrollSync();
initImageDragAndDrop();
render();
function openCurrentLeftSeriesNote() {
    const cur = (Array.isArray(left) && leftIdx >= 0 && leftIdx < left.length) ? left[leftIdx] : null;
    const seriesName = cur ? String(cur.series || '').trim() : '';
    if (typeof openSeriesNoteShortcut === 'function') {
        openSeriesNoteShortcut(seriesName);
    }
}

checkDbUpgradeStatus(true);
loadDbBackupsStatus();
if (typeof refreshTextBlocksBadge === 'function') {
    refreshTextBlocksBadge();
}
{footer_year_update_js}
