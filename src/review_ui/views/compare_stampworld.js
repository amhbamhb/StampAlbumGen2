// StampWorld pull, folder, and file import controller (extracted from compare.js).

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

// Site Accounts dialog helpers (readSiteAccountResponse, loadAccountAuthStatus,
// openSiteAccountsDialog, closeSiteAccountsDialog, submitSiteAccounts) live in review_common.js.

function copyReviewStampWorldCommand() {
    const cmd = document.getElementById('reviewSwCmd')?.innerText || '';
    const status = document.getElementById('status');
    if (!cmd.trim()) {
        if (status) status.innerText = 'No command available to copy.';
        return;
    }

    copyTextToClipboard(cmd).catch(() => {});

    if (status) status.innerText = 'Suggested command copied to clipboard.';
}

async function refreshLeftStampsReview() {
    const btn = document.getElementById('refreshLeftStampsBtn');
    const status = document.getElementById('reviewSwImportStatus');
    if (btn) btn.disabled = true;
    if (status) status.textContent = 'Refreshing stamps\u2026';
    try {
        const ok = await reloadLeftRowsFromServer();
        if (status) {
            status.textContent = ok
                ? `\u2714 Refreshed (${left.length} stamp${left.length === 1 ? '' : 's'})`
                : '\u2718 Refresh failed';
        }
        if (ok) {
            logRuntimeCompare(`Left stamps refreshed: ${left.length} stamp(s) loaded.`);
        }
    } catch (error) {
        if (status) status.textContent = '\u2718 Refresh error: ' + (error?.message || error);
        logRuntimeCompare('Left stamps refresh error: ' + error);
    } finally {
        if (btn) btn.disabled = false;
    }
}

async function importReviewStampworldFile() {
    const button = document.getElementById('reviewSwImportBtn');
    const refreshBtn = document.getElementById('refreshLeftStampsBtn');
    const status = document.getElementById('reviewSwImportStatus');
    if (button) button.disabled = true;
    if (refreshBtn) refreshBtn.disabled = true;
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
                throw new Error('Import completed, but refreshing the stamp list failed. Click Refresh Stamps to reload.');
            }
        }
    } catch (error) {
        if (status) status.textContent = 'Import failed: ' + error.message;
        logRuntimeCompare('StampWorld import failed: ' + error.message);
    } finally {
        if (button) button.disabled = false;
        if (refreshBtn) refreshBtn.disabled = false;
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
