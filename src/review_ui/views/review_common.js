// Shared Review UI client helpers used by both bootstrap (Start Screen) and compare (Review) views.
// Built with safe DOM APIs (textContent / createElement) — no innerHTML sinks.

function copyTextToClipboard(text) {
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

function reviewEnsureCopyableAlertDialog(cfg) {
    if (document.getElementById(cfg.dialogId)) return;
    const dlg = document.createElement('dialog');
    dlg.id = cfg.dialogId;
    dlg.style.maxWidth = '760px';
    dlg.style.width = '92vw';

    const wrap = document.createElement('div');
    wrap.style.display = 'flex';
    wrap.style.flexDirection = 'column';
    wrap.style.gap = '10px';

    const titleEl = document.createElement('h3');
    titleEl.id = cfg.titleId;
    titleEl.style.margin = '0';
    titleEl.textContent = 'Message';

    const textEl = document.createElement('textarea');
    textEl.id = cfg.textId;
    textEl.readOnly = true;
    textEl.style.width = '100%';
    textEl.style.minHeight = '180px';
    textEl.style.resize = 'vertical';
    textEl.style.padding = '8px';
    textEl.style.border = '1px solid #c8d5e2';
    textEl.style.borderRadius = '8px';
    textEl.style.fontFamily = 'monospace';
    textEl.style.fontSize = '12px';

    const btnRow = document.createElement('div');
    btnRow.style.display = 'flex';
    btnRow.style.gap = '8px';
    btnRow.style.justifyContent = 'flex-end';

    const copyBtn = document.createElement('button');
    copyBtn.id = cfg.copyBtnId;
    copyBtn.type = 'button';
    if (cfg.copyBtnClass) copyBtn.className = cfg.copyBtnClass;
    copyBtn.textContent = 'Copy';

    const closeBtn = document.createElement('button');
    closeBtn.id = cfg.closeBtnId;
    closeBtn.type = 'button';
    if (cfg.closeBtnClass) closeBtn.className = cfg.closeBtnClass;
    closeBtn.textContent = 'Close';

    btnRow.append(copyBtn, closeBtn);
    wrap.append(titleEl, textEl, btnRow);
    dlg.appendChild(wrap);
    document.body.appendChild(dlg);

    closeBtn.addEventListener('click', () => dlg.close());
    copyBtn.addEventListener('click', async () => {
        const text = textEl.value || '';
        try {
            await copyTextToClipboard(text);
        } catch (_) {}
    });
}

function reviewShowCopyableAlert(cfg, message, title) {
    reviewEnsureCopyableAlertDialog(cfg);
    const dlg = document.getElementById(cfg.dialogId);
    const titleEl = document.getElementById(cfg.titleId);
    const textEl = document.getElementById(cfg.textId);
    if (!dlg || !textEl || !titleEl) return;
    titleEl.textContent = title || 'Message';
    textEl.value = String(message || '');
    if (!dlg.open) dlg.showModal();
    textEl.focus();
    textEl.select();
}

async function reviewFetchBackendHealth(timeoutMs) {
    const controller = typeof AbortController !== 'undefined' ? new AbortController() : null;
    const timeoutId = controller ? setTimeout(() => controller.abort(), timeoutMs || 4000) : null;
    try {
        const res = await fetch('/health', {
            cache: 'no-store',
            signal: controller ? controller.signal : undefined
        });
        if (!res.ok) throw new Error('HTTP ' + res.status);
        const j = await res.json();
        if (!j || j.ok !== true) throw new Error('invalid health response');
        return j;
    } finally {
        if (timeoutId) clearTimeout(timeoutId);
    }
}

function createBackendHealthMonitor(options) {
    const pollMs = options.pollMs || 15000;
    const failureThreshold = options.failureThreshold || 2;
    const defaultMessage = options.defaultMessage || '{backend_not_responding_message}';
    let timer = null;
    let failures = 0;
    let inFlight = false;
    let markedDisconnected = false;
    let recoveredReloadPending = false;
    let listenersAttached = false;

    function setBanner(visible, title, text, recovered) {
        const banner = document.getElementById(options.bannerId);
        const titleEl = document.getElementById(options.titleId);
        const textEl = document.getElementById(options.textId);
        const metaEl = document.getElementById(options.metaId);
        if (!banner || !titleEl || !textEl || !metaEl) return;
        titleEl.textContent = title || 'Connection lost, retrying...';
        textEl.textContent = text || defaultMessage;
        metaEl.textContent = visible ? ('Checks every ' + Math.round(pollMs / 1000) + 's') : '';
        banner.classList.toggle('show', !!visible);
        banner.classList.toggle('recovered', !!recovered);
    }

    async function check() {
        if (options.shouldSkip && options.shouldSkip()) {
            if (options.resetFailuresOnSkip) failures = 0;
            return;
        }
        if (inFlight) return;
        inFlight = true;
        try {
            await reviewFetchBackendHealth(4000);
            failures = 0;
            if (markedDisconnected && !recoveredReloadPending) {
                recoveredReloadPending = true;
                setBanner(true, 'Connection restored', 'The backend is responding again. Reloading this page now.', true);
                setTimeout(() => {
                    if (options.onRecoveredReload) {
                        options.onRecoveredReload();
                    } else {
                        window.location.reload();
                    }
                }, 900);
            } else if (!recoveredReloadPending) {
                setBanner(false, '', '', false);
            }
            markedDisconnected = false;
        } catch (_) {
            failures += 1;
            if (failures >= failureThreshold) {
                markedDisconnected = true;
                recoveredReloadPending = false;
                setBanner(true, 'Connection lost, retrying...', defaultMessage, false);
            }
        } finally {
            inFlight = false;
        }
    }

    function start() {
        if (timer) clearInterval(timer);
        check();
        timer = setInterval(() => {
            if (typeof document !== 'undefined' && document.hidden) return;
            check();
        }, pollMs);
        if (!listenersAttached) {
            listenersAttached = true;
            window.addEventListener('online', check);
            document.addEventListener('visibilitychange', () => {
                if (!document.hidden) check();
            });
        }
    }

    function retry() {
        if (options.shouldSkip && options.shouldSkip()) return;
        check();
    }

    function reset(clearBanner) {
        failures = 0;
        markedDisconnected = false;
        recoveredReloadPending = false;
        if (clearBanner) setBanner(false, '', '', false);
    }

    return { setBanner, check, start, retry, reset };
}

function createRuntimeLogController(options) {
    const intervalMs = options.intervalMs || 1200;
    let timer = null;
    let inFlight = false;
    let listenersAttached = false;

    function isVisible() {
        const cb = document.getElementById(options.checkboxId);
        return cb ? !!cb.checked : true;
    }

    function stopTimer() {
        if (timer) {
            clearInterval(timer);
            timer = null;
        }
    }

    function syncTimer() {
        const tabVisible = typeof document === 'undefined' || !document.hidden;
        if (isVisible() && tabVisible) {
            if (!timer) {
                timer = setInterval(refresh, intervalMs);
            }
        } else {
            stopTimer();
        }
    }

    function applyVisibility() {
        const body = document.getElementById(options.bodyId);
        if (body) {
            body.style.display = isVisible() ? '' : 'none';
        }
        syncTimer();
    }

    function toggle() {
        applyVisibility();
        try {
            localStorage.setItem(options.storageKey, isVisible() ? '1' : '0');
        } catch (_) {}
        if (isVisible()) {
            refresh();
        }
    }

    async function refresh() {
        if (inFlight) return;
        try {
            if (options.shouldSkip && options.shouldSkip()) return;
            if (!isVisible()) return;
            inFlight = true;
            const r = await fetch('/runtime-log');
            const j = await r.json();
            const box = document.getElementById(options.textareaId);
            if (!box) return;
            const lines = Array.isArray(j?.lines) ? j.lines : [];
            const atBottom = (box.scrollTop + box.clientHeight + 20) >= box.scrollHeight;
            const nextValue = lines.join('\n');
            if (box.value !== nextValue) {
                box.value = nextValue;
            }
            if (atBottom) box.scrollTop = box.scrollHeight;
            if (options.onAfterRefresh) {
                await options.onAfterRefresh();
            }
        } catch (_) {
        } finally {
            inFlight = false;
        }
    }

    function start() {
        stopTimer();
        if (!listenersAttached && typeof document !== 'undefined') {
            listenersAttached = true;
            document.addEventListener('visibilitychange', () => {
                syncTimer();
                if (!document.hidden && isVisible()) {
                    refresh();
                }
            });
        }
        if (isVisible()) {
            refresh();
        }
        syncTimer();
    }

    async function copy() {
        const box = document.getElementById(options.textareaId);
        const statusEl = document.getElementById(options.statusId || 'status');
        if (!box) return;
        try {
            await copyTextToClipboard(box.value || '');
            if (statusEl) statusEl.textContent = 'Runtime log copied to clipboard.';
        } catch (e) {
            if (statusEl) statusEl.textContent = 'Failed to copy runtime log: ' + e;
        }
    }

    return { isVisible, applyVisibility, toggle, refresh, start, copy };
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
            statusEl.textContent = 'Unable to load site accounts: ' + err.message;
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
        statusEl.textContent = '';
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
        statusEl.textContent = 'Saving site account credentials...';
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
                statusEl.textContent = data.message || 'Saved successfully!';
            }
            setTimeout(() => {
                closeSiteAccountsDialog();
            }, 800);
        } else {
            if (statusEl) {
                statusEl.style.color = 'red';
                statusEl.textContent = (data && data.message) ? data.message : 'Failed to save credentials.';
            }
        }
    } catch (err) {
        if (statusEl) {
            statusEl.style.color = 'red';
            statusEl.textContent = 'Error: ' + err.message;
        }
    }
}
