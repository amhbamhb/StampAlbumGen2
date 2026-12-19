// PDF Action Log & Convert-to-.stampalbum modal controller (extracted from compare.js).

const pdfActionLogEntries = [];
let currentAlbumFormatStatus = (typeof payload !== 'undefined' && payload && payload.album_format_status)
    ? payload.album_format_status
    : null;
window.__lastExportTxtReport = null;

function applyAlbumFormatStatus(status) {
    if (!status || typeof status !== 'object') return;
    currentAlbumFormatStatus = status;
    const badge = document.getElementById('reviewStampalbumStatusBadge');
    const convertBtn = document.getElementById('reviewConvertStampalbumBtn');
    const exportBtn = document.getElementById('reviewExportTxtBtn');
    const usingStampalbum = status.using_stampalbum === true;
    const canConvert = status.can_convert_to_stampalbum === true;
    const canExport = status.can_export_txt === true;
    const detail = String(status.status_detail || '');

    if (badge) {
        badge.textContent = String(status.status_label || (usingStampalbum ? 'Using .stampalbum' : 'Legacy .txt'));
        badge.classList.toggle('using-stampalbum', usingStampalbum);
        badge.classList.toggle('legacy-txt', !usingStampalbum);
        badge.title = detail;
    }
    if (convertBtn) {
        convertBtn.disabled = !canConvert;
        convertBtn.title = canConvert
            ? 'Convert this album\'s legacy .txt file into .stampalbum format for Native PDF (preserves the original .txt file).'
            : (detail || 'This country is already using .stampalbum going forward.');
    }
    if (exportBtn) {
        exportBtn.disabled = !canExport;
        exportBtn.title = canExport
            ? 'Export a legacy AlbumEasy .txt copy from the current .stampalbum (native .stampalbum values will be omitted; this country continues using .stampalbum).'
            : 'Click Generate PDF Now first to create the .stampalbum file before exporting a legacy .txt copy.';
    }
    if (usingStampalbum && typeof pdfGenerationDefaults === 'object' && pdfGenerationDefaults) {
        pdfGenerationDefaults.pdfRenderer = 'native_pdf';
        updatePdfActionLogUi();
    }
}

async function refreshAlbumFormatStatus() {
    try {
        const res = await fetch('/api/album-format-status?_ts=' + Date.now(), { cache: 'no-store' });
        if (!res.ok) return;
        const status = await res.json();
        applyAlbumFormatStatus(status);
    } catch (_) {
        // Non-fatal: keep server-rendered initial status if offline.
    }
}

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

async function generatePdfNowReview(opts) {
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
    const needsFilterRefresh = typeof reviewPdfFilters.ensureReady === 'function'
        ? (!reviewPdfFilters.ready || reviewPdfFilters.dirty)
        : true;
    if (needsFilterRefresh) {
        appendPdfActionLog('Refreshing country PDF filters...');
        setPdfUiState(true, 'Refreshing country PDF filters...');
    }
    try {
        if (typeof reviewPdfFilters.ensureReady === 'function') {
            await reviewPdfFilters.ensureReady();
        } else {
            await reviewPdfFilters.refresh();
        }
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
                filters: reviewPdfFilters.getSelection(),
                render_existing_stampalbum: !!(opts && opts.renderExistingStampalbum)
            })
        });
        const j = await res.json();
        appendPdfActionLogLines(j.action_log);
        if (j.album_format_status) applyAlbumFormatStatus(j.album_format_status);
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
        if (j.album_format_status) applyAlbumFormatStatus(j.album_format_status);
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
        if (currentAlbumFormatStatus) {
            applyAlbumFormatStatus(currentAlbumFormatStatus);
        } else if (btn) {
            btn.disabled = false;
        }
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
        generatePdfNowReview({ renderExistingStampalbum: true });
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

    const canEditSource = Boolean(report && report.source_path) && (!report.ok || errorCount > 0);
    const editFooterBtn = document.getElementById('convertModalEditSourceBtn');
    if (editFooterBtn) {
        editFooterBtn.classList.toggle('initiallyHidden', !canEditSource);
    }
    closeConvertSourceEditor();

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
                const lineNum = Number.isInteger(item.line) && item.line > 0 ? item.line : null;
                const loc = (lineNum != null ? 'Line ' + lineNum : 'Album Check') +
                    (item.command ? ' • ' + item.command : '');
                const suggHtml = item.suggestion
                    ? '<div class="convertSuggestion"><strong>Suggestion:</strong> ' + convertEscapeHtml(item.suggestion) + '</div>'
                    : '';
                const editBtnHtml = canEditSource
                    ? '<div class="convertIssueActions"><button type="button" class="btn-config" onclick="openConvertSourceEditor(' +
                        (lineNum != null ? String(lineNum) : 'null') +
                        ')">' +
                        (lineNum != null ? 'Edit Line ' + convertEscapeHtml(lineNum) + ' in .txt&#8230;' : 'Edit Source .txt&#8230;') +
                        '</button></div>'
                    : '';
                return '<div class="convertIssueCard ' + cls + '">' +
                    '<div class="convertIssueHead"><span class="convertStatusPill ' + cls + '">' + pill + '</span><span>' + convertEscapeHtml(loc) + '</span></div>' +
                    '<div>' + convertEscapeHtml(item.message || '') + '</div>' +
                    suggHtml +
                    editBtnHtml +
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
                const meta = describeConvertChange(ch);
                const beforeHtml = ch.before != null
                    ? '<div class="convertChangeCode before">- ' + convertEscapeHtml(ch.before) + '</div>'
                    : '';
                const afterHtml = ch.after != null
                    ? '<div class="convertChangeCode after">+ ' + convertEscapeHtml(ch.after) + '</div>'
                    : '';
                return '<div class="convertChangeCard">' +
                    '<div class="convertChangeHead"><span>Line ' + convertEscapeHtml(ch.line) + ' &bull; ' + convertEscapeHtml(meta.label) + '</span>' +
                    '<span class="convertChangeTag ' + meta.tagClass + '">' + convertEscapeHtml(meta.tagText) + '</span></div>' +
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

function describeConvertChange(ch) {
    const kind = String((ch && ch.kind) || '');
    if (kind === 'header_added') {
        return { label: 'Format Header Added', tagText: 'No Action Needed', tagClass: 'safe' };
    }
    if (kind === 'upgraded_to_native') {
        return { label: 'Upgraded to Native PDF Feature', tagText: 'Enhanced in Native PDF — No Action Needed', tagClass: 'safe' };
    }
    if (kind === 'normalized_legacy_args') {
        return { label: 'Auto-Fixed Legacy Syntax', tagText: 'Auto-Fixed — No Action Needed', tagClass: 'safe' };
    }
    if (kind === 'tagged_legacy_comment') {
        return { label: 'Old .txt Comment Kept for Reference', tagText: 'Informational Only — No Action Needed', tagClass: 'info' };
    }
    if (kind === 'expanded_stamp_style') {
        return { label: 'Applied Per-Stamp Native Style', tagText: 'Applied Automatically', tagClass: 'safe' };
    }
    if (kind === 'commented_unsupported') {
        return { label: 'Unsupported Legacy Command Disabled', tagText: 'Review Suggested', tagClass: 'warn' };
    }
    return { label: kind || 'Updated', tagText: 'Automatic', tagClass: 'info' };
}

function setConvertSourceEditorStatus(message, isError) {
    const el = document.getElementById('convertSourceEditorStatus');
    if (!el) return;
    if (!message) {
        el.classList.add('initiallyHidden');
        el.classList.remove('err');
        el.textContent = '';
        return;
    }
    el.classList.remove('initiallyHidden');
    el.classList.toggle('err', !!isError);
    el.textContent = String(message);
}

function syncConvertSourceLineNumbers() {
    const ta = document.getElementById('convertSourceTextarea');
    const gutter = document.getElementById('convertSourceLineNumbers');
    if (!ta || !gutter) return;
    const count = Math.max(1, String(ta.value || '').split('\n').length);
    const nums = [];
    for (let i = 1; i <= count; i++) nums.push(String(i));
    gutter.textContent = nums.join('\n');
    gutter.scrollTop = ta.scrollTop;
}

function syncConvertSourceEditorScroll() {
    const ta = document.getElementById('convertSourceTextarea');
    const gutter = document.getElementById('convertSourceLineNumbers');
    if (ta && gutter) gutter.scrollTop = ta.scrollTop;
}

function jumpConvertSourceToLine(lineNo) {
    const ta = document.getElementById('convertSourceTextarea');
    if (!ta || !Number.isInteger(lineNo) || lineNo < 1) return;
    const lines = String(ta.value || '').split('\n');
    const clamped = Math.min(lineNo, lines.length);
    let startOffset = 0;
    for (let i = 0; i < clamped - 1; i++) {
        startOffset += lines[i].length + 1;
    }
    const endOffset = startOffset + (lines[clamped - 1] ? lines[clamped - 1].length : 0);
    if (typeof ta.focus === 'function') ta.focus();
    if (typeof ta.setSelectionRange === 'function') {
        ta.setSelectionRange(startOffset, endOffset);
    }
    const approxLineHeight = 17.4;
    ta.scrollTop = Math.max(0, (clamped - 4) * approxLineHeight);
    syncConvertSourceEditorScroll();
}

function closeConvertSourceEditor() {
    const wrap = document.getElementById('convertSourceEditorWrap');
    if (wrap) wrap.classList.add('initiallyHidden');
    setConvertSourceEditorStatus('', false);
}

async function openConvertSourceEditor(targetLine) {
    const wrap = document.getElementById('convertSourceEditorWrap');
    const ta = document.getElementById('convertSourceTextarea');
    const metaEl = document.getElementById('convertSourceEditorMeta');
    if (!wrap || !ta) return;
    wrap.classList.remove('initiallyHidden');
    setConvertSourceEditorStatus('Loading source .txt file...', false);
    try {
        const res = await fetch('/api/album-convert-source?_ts=' + Date.now(), { cache: 'no-store' });
        const j = await res.json();
        if (!j.ok) {
            setConvertSourceEditorStatus(j.message || 'Could not load source .txt file.', true);
            return;
        }
        ta.value = String(j.content || '');
        syncConvertSourceLineNumbers();
        const lineSuffix = Number.isInteger(targetLine) && targetLine > 0 ? (' — jumped to Line ' + targetLine) : '';
        if (metaEl) metaEl.textContent = String(j.file_name || '') + lineSuffix;
        if (Number.isInteger(targetLine) && targetLine > 0) {
            jumpConvertSourceToLine(targetLine);
            setConvertSourceEditorStatus('Showing Line ' + targetLine + '. Fix the line below, then click Save & Re-Convert.', false);
        } else {
            setConvertSourceEditorStatus('Loaded ' + (j.line_count || 0) + ' lines. Make your edit, then click Save & Re-Convert.', false);
        }
    } catch (e) {
        setConvertSourceEditorStatus('Could not load source .txt: ' + e, true);
    }
}

async function saveAndReconvertSourceTxt() {
    const ta = document.getElementById('convertSourceTextarea');
    const saveBtn = document.getElementById('convertSourceSaveReconvertBtn');
    if (!ta) return;
    if (saveBtn) {
        saveBtn.disabled = true;
        saveBtn.textContent = 'Saving...';
    }
    setConvertSourceEditorStatus('Backing up original .txt and saving edits...', false);
    try {
        const res = await fetch('/api/album-convert-source', {
            method: 'POST',
            headers: { 'Content-Type': 'application/json' },
            body: JSON.stringify({ content: String(ta.value || '') })
        });
        const j = await res.json();
        if (!j.ok) {
            setConvertSourceEditorStatus(j.message || 'Failed to save edits.', true);
            return;
        }
        setConvertSourceEditorStatus((j.message || 'Saved.') + ' Re-running conversion...', false);
        await convertToStampalbumReview();
    } catch (e) {
        setConvertSourceEditorStatus('Save request failed: ' + e, true);
    } finally {
        if (saveBtn) {
            saveBtn.disabled = false;
            saveBtn.textContent = 'Save & Re-Convert';
        }
    }
}

async function openCountryFolderFromModal() {
    try {
        await fetch('/api/open-country-folder', {
            method: 'POST',
            headers: { 'Content-Type': 'application/json' },
            body: '{}'
        });
    } catch (_) {
        // Non-fatal
    }
}

function openExportTxtModal() {
    const backdrop = document.getElementById('exportTxtModalBackdrop');
    if (!backdrop) return;
    const cb = document.getElementById('exportTxtAckCheckbox');
    const confirmBtn = document.getElementById('exportTxtConfirmBtn');
    const preWrap = document.getElementById('exportTxtPreExportWrap');
    const feedbackBanner = document.getElementById('exportTxtFeedbackBanner');
    const resultWrap = document.getElementById('exportTxtResultWrap');
    const copyBtn = document.getElementById('exportTxtCopyBtn');
    const openFolderBtn = document.getElementById('exportTxtOpenFolderBtn');
    const badge = document.getElementById('exportTxtStatusBadge');
    if (cb) cb.checked = false;
    if (confirmBtn) {
        confirmBtn.disabled = true;
        confirmBtn.textContent = 'Export .txt';
    }
    if (preWrap) preWrap.classList.remove('initiallyHidden');
    if (feedbackBanner) {
        feedbackBanner.classList.add('initiallyHidden');
        feedbackBanner.classList.remove('err');
        feedbackBanner.innerHTML = '';
    }
    if (resultWrap) resultWrap.classList.add('initiallyHidden');
    if (copyBtn) copyBtn.classList.add('initiallyHidden');
    if (openFolderBtn) openFolderBtn.classList.add('initiallyHidden');
    if (badge) {
        badge.classList.remove('ok', 'warn', 'err');
        badge.classList.add('ok');
        badge.textContent = 'Stays on .stampalbum';
    }
    backdrop.style.display = 'flex';
}

function closeExportTxtModal() {
    const backdrop = document.getElementById('exportTxtModalBackdrop');
    if (backdrop) backdrop.style.display = 'none';
}

function onExportTxtAckChange() {
    const cb = document.getElementById('exportTxtAckCheckbox');
    const confirmBtn = document.getElementById('exportTxtConfirmBtn');
    if (confirmBtn) {
        confirmBtn.disabled = !(cb && cb.checked);
    }
}

function buildExportTxtSummaryPlainText(report) {
    const r = report || {};
    const lines = [];
    lines.push('StampAlbumGen2 — Export Legacy AlbumEasy .txt Summary');
    lines.push('Status: ' + (r.message || (r.ok ? 'Exported' : 'Failed')));
    if (r.source_path) lines.push('Source (.stampalbum active): ' + r.source_path);
    if (r.output_path) lines.push('Exported (.txt legacy copy): ' + r.output_path);
    if (r.backup_path) lines.push('Previous .txt backed up to: ' + r.backup_path);
    lines.push(
        'Stats: ' +
        (r.preserved_commands || 0) + ' preserved, ' +
        (r.mapped_commands || 0) + ' mapped to AlbumEasy, ' +
        (r.omitted_native_commands || 0) + ' native-only omitted'
    );
    const changes = Array.isArray(r.changes) ? r.changes : [];
    if (changes.length > 0) {
        lines.push('');
        lines.push('Omitted Native Features & Changes:');
        for (const ch of changes) {
            lines.push('- Line ' + ch.line + ' [' + ch.kind + ']: ' + (ch.note || ''));
            if (ch.before != null) lines.push('  Before: ' + ch.before);
            if (ch.after != null) lines.push('  After:  ' + ch.after);
        }
    }
    return lines.join('\n');
}

async function copyExportTxtSummaryReport() {
    const text = buildExportTxtSummaryPlainText(window.__lastExportTxtReport);
    const btn = document.getElementById('exportTxtCopyBtn');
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

function exportTxtFileBasename(fullPath) {
    const s = String(fullPath || '');
    const parts = s.split(/[\\/]/);
    return parts[parts.length - 1] || s;
}

function renderExportTxtResult(report) {
    window.__lastExportTxtReport = report || {};
    const modalEl = document.getElementById('exportTxtModal');
    const preWrap = document.getElementById('exportTxtPreExportWrap');
    const feedbackBanner = document.getElementById('exportTxtFeedbackBanner');
    const resultWrap = document.getElementById('exportTxtResultWrap');
    const copyBtn = document.getElementById('exportTxtCopyBtn');
    const openFolderBtn = document.getElementById('exportTxtOpenFolderBtn');
    const badge = document.getElementById('exportTxtStatusBadge');
    const msgEl = document.getElementById('exportTxtSummaryMsg');
    const filesEl = document.getElementById('exportTxtFiles');
    const statsEl = document.getElementById('exportTxtStats');
    const countEl = document.getElementById('exportTxtChangesCount');
    const changesEl = document.getElementById('exportTxtChanges');

    if (resultWrap) resultWrap.classList.remove('initiallyHidden');
    if (copyBtn) copyBtn.classList.remove('initiallyHidden');
    if (openFolderBtn) openFolderBtn.classList.toggle('initiallyHidden', !report.ok);
    if (preWrap && report.ok) preWrap.classList.add('initiallyHidden');

    if (feedbackBanner) {
        feedbackBanner.classList.remove('initiallyHidden', 'err');
        if (report.ok) {
            const outBase = exportTxtFileBasename(report.output_path || 'album.txt');
            const backupLine = report.backup_path
                ? '<li>Your previous <code>.txt</code> file was safely backed up as <code>' + convertEscapeHtml(exportTxtFileBasename(report.backup_path)) + '</code>.</li>'
                : '<li>No previous <code>.txt</code> file existed, so no backup was needed.</li>';
            const omittedCount = Number(report.omitted_native_commands || 0);
            const omittedLine = omittedCount > 0
                ? '<li><strong>' + convertEscapeHtml(omittedCount) + ' Native PDF–only item(s)</strong> were commented out (<code># [OMITTED-NATIVE]</code>) so legacy AlbumEasy can open the file without errors — remember, it will not look identical to your Native PDF album.</li>'
                : '<li>All commands were compatible with legacy AlbumEasy syntax.</li>';
            feedbackBanner.innerHTML =
                '<div class="exportTxtFeedbackTitle">&#10003; Export Complete — Saved <code>' + convertEscapeHtml(outBase) + '</code></div>' +
                '<div>Your legacy AlbumEasy <code>.txt</code> compatibility copy is ready in your country folder.</div>' +
                '<ul class="exportTxtFeedbackList">' +
                backupLine +
                omittedLine +
                '<li><strong>Your country is still using <code>.stampalbum</code> going forward</strong> — your <code>.stampalbum</code> file was not modified.</li>' +
                '</ul>';
        } else {
            feedbackBanner.classList.add('err');
            feedbackBanner.innerHTML =
                '<div class="exportTxtFeedbackTitle">Export Could Not Complete</div>' +
                '<div>' + convertEscapeHtml(report.message || 'An error occurred while exporting the legacy .txt file.') + '</div>';
        }
    }

    if (badge) {
        badge.classList.remove('ok', 'warn', 'err');
        if (!report.ok) {
            badge.classList.add('err');
            badge.textContent = 'Export Failed';
        } else {
            badge.classList.add('ok');
            badge.textContent = '\u2713 Export Complete';
        }
    }
    if (msgEl) msgEl.textContent = report.message || '';
    if (filesEl) {
        if (report.source_path || report.output_path) {
            filesEl.style.display = '';
            const backupHtml = report.backup_path
                ? '<div style="margin-top:3px;"><strong>Previous .txt Backup:</strong> <code>' + convertEscapeHtml(report.backup_path) + '</code></div>'
                : '';
            filesEl.innerHTML =
                '<div><strong>Active Source (.stampalbum):</strong> <code>' + convertEscapeHtml(report.source_path || '—') + '</code></div>' +
                '<div style="margin-top:3px;"><strong>Exported Legacy Copy (.txt):</strong> <code>' + convertEscapeHtml(report.output_path || '—') + '</code></div>' +
                backupHtml;
        } else {
            filesEl.style.display = 'none';
            filesEl.innerHTML = '';
        }
    }
    if (statsEl) {
        statsEl.innerHTML =
            '<div class="convertStatCard"><div class="convertStatLabel">Commands Preserved</div><div class="convertStatValue">' + convertEscapeHtml(report.preserved_commands || 0) + '</div></div>' +
            '<div class="convertStatCard"><div class="convertStatLabel">Mapped to AlbumEasy</div><div class="convertStatValue">' + convertEscapeHtml(report.mapped_commands || 0) + '</div></div>' +
            '<div class="convertStatCard"><div class="convertStatLabel">Native Features Omitted</div><div class="convertStatValue">' + convertEscapeHtml(report.omitted_native_commands || 0) + '</div></div>';
    }
    const changes = Array.isArray(report.changes) ? report.changes : [];
    if (countEl) countEl.textContent = String(changes.length);
    if (changesEl) {
        if (changes.length === 0) {
            changesEl.innerHTML = '<div class="convertChangeCard">No changes were required.</div>';
        } else {
            const maxShown = 80;
            const visible = changes.slice(0, maxShown);
            const cards = visible.map(ch => {
                const label = ch.kind === 'omitted_native'
                    ? 'Omitted Native Feature'
                    : (ch.kind === 'mapped_to_albumeasy' ? 'Mapped to AlbumEasy' : ch.kind);
                const tagClass = ch.kind === 'omitted_native' ? 'warn' : 'safe';
                const tagText = ch.kind === 'omitted_native' ? 'Omitted in .txt' : 'Converted';
                const beforeHtml = ch.before != null
                    ? '<div class="convertChangeCode before">- ' + convertEscapeHtml(ch.before) + '</div>'
                    : '';
                const afterHtml = ch.after != null
                    ? '<div class="convertChangeCode after">+ ' + convertEscapeHtml(ch.after) + '</div>'
                    : '';
                return '<div class="convertChangeCard">' +
                    '<div class="convertChangeHead"><span>Line ' + convertEscapeHtml(ch.line) + ' &bull; ' + convertEscapeHtml(label) + '</span>' +
                    '<span class="convertChangeTag ' + tagClass + '">' + convertEscapeHtml(tagText) + '</span></div>' +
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
            changesEl.innerHTML = cards.join('');
        }
    }
    if (modalEl) modalEl.scrollTop = 0;
}

async function runExportStampalbumToTxt() {
    const cb = document.getElementById('exportTxtAckCheckbox');
    const confirmBtn = document.getElementById('exportTxtConfirmBtn');
    const statusWrap = document.getElementById('pdfStatusWrap');
    const spinnerEl = document.getElementById('pdfStatusSpinner');
    const statusEl = document.getElementById('pdfStatus');
    let exportedOk = false;
    if (!cb || !cb.checked) {
        onExportTxtAckChange();
        return;
    }
    if (confirmBtn) {
        confirmBtn.disabled = true;
        confirmBtn.textContent = 'Exporting...';
    }
    if (statusWrap) statusWrap.style.display = 'flex';
    if (spinnerEl) spinnerEl.style.display = 'inline-block';
    if (statusEl) {
        statusEl.classList.remove('pdfStatusDone', 'pdfStatusFail');
        statusEl.innerText = 'Exporting legacy AlbumEasy .txt copy from .stampalbum...';
    }
    try {
        appendPdfActionLog('--- Starting Export .stampalbum to Legacy .txt ---');
        const res = await fetch('/export-stampalbum-to-txt', {
            method: 'POST',
            headers: { 'Content-Type': 'application/json' },
            body: JSON.stringify({ acknowledged: true })
        });
        const j = await res.json();
        exportedOk = !!j.ok;
        appendPdfActionLogLines(j.action_log);
        if (j.album_format_status) applyAlbumFormatStatus(j.album_format_status);
        if (typeof refreshRuntimeLogCompare === 'function') refreshRuntimeLogCompare();
        if (!j.ok) togglePdfActionLogPanel(true);
        if (spinnerEl) spinnerEl.style.display = 'none';
        if (statusEl) {
            statusEl.classList.add(j.ok ? 'pdfStatusDone' : 'pdfStatusFail');
            statusEl.innerText = j.message || (j.ok ? 'Exported legacy .txt copy.' : 'Export failed.');
        }
        if (typeof persistPdfUiState === 'function') {
            persistPdfUiState(
                j.message || (j.ok ? 'Exported legacy .txt copy.' : 'Export failed.'),
                j.ok ? 'done' : 'fail'
            );
        }
        renderExportTxtResult(j);
    } catch (e) {
        if (spinnerEl) spinnerEl.style.display = 'none';
        if (statusEl) {
            statusEl.classList.add('pdfStatusFail');
            statusEl.innerText = 'Export to .txt failed: ' + e;
        }
        renderExportTxtResult({
            ok: false,
            message: 'Export to legacy .txt request failed: ' + e,
            source_path: null,
            output_path: null,
            backup_path: null,
            preserved_commands: 0,
            mapped_commands: 0,
            omitted_native_commands: 0,
            changes: []
        });
    } finally {
        if (confirmBtn) {
            confirmBtn.textContent = exportedOk ? 'Export Again' : 'Export .txt';
            confirmBtn.disabled = !(cb && cb.checked);
        }
    }
}

document.addEventListener('keydown', function (ev) {
    if (ev.key === 'Escape') {
        const backdrop = document.getElementById('convertStampalbumModalBackdrop');
        if (backdrop && backdrop.style.display === 'flex') {
            closeConvertStampalbumModal();
        }
        const exportBackdrop = document.getElementById('exportTxtModalBackdrop');
        if (exportBackdrop && exportBackdrop.style.display === 'flex') {
            closeExportTxtModal();
        }
    }
});
