// Optional Database Update & Auto-Backup Restore modal controller (DB-01, extracted from compare.js).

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
