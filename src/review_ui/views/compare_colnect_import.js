// Colnect file import & candidate refresh controller (extracted from compare.js).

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
