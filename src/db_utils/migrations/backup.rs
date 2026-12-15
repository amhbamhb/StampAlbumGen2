use super::schema::check_sqlite_integrity;
use log::{info, warn};
use rusqlite::{Connection, params};
use std::path::{Path, PathBuf};

/// Subfolder inside each country album directory where timestamped SQLite backups are stored.
pub const DB_BACKUPS_DIR_NAME: &str = "db_backups";

/// Returns the dedicated backup directory (`<db_parent>/db_backups`) for `db_path`.
pub fn db_backups_dir_for_db(db_path: &Path) -> PathBuf {
    let parent = db_path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    parent.join(DB_BACKUPS_DIR_NAME)
}

fn sanitize_backup_reason(reason: &str) -> String {
    let cleaned: String = reason
        .trim()
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' || c == '.' {
                c
            } else {
                '-'
            }
        })
        .collect();
    let trimmed = cleaned.trim_matches(['-', '_', '.']);
    if trimmed.is_empty() {
        String::new()
    } else {
        trimmed.chars().take(48).collect()
    }
}

fn describe_backup_reason(file_name: &str) -> String {
    let Some((_, tail)) = file_name.split_once(".bak.") else {
        return "Database backup".to_string();
    };
    let tag = tail.split_once('.').map(|(_, rest)| rest).unwrap_or("");
    if tag.eq_ignore_ascii_case("manual") {
        "Manual backup".to_string()
    } else if let Some(ver) = tag.strip_prefix("pre-update-") {
        format!("Before program update ({ver})")
    } else if tag.eq_ignore_ascii_case("schema-upgrade") {
        "Before database schema update".to_string()
    } else if tag.eq_ignore_ascii_case("pre-restore") {
        "Safety backup before restore".to_string()
    } else if tag.is_empty() || tag.eq_ignore_ascii_case("auto") {
        "Automatic backup".to_string()
    } else {
        format!("Backup ({tag})")
    }
}

/// Creates a verified, self-contained timestamped SQLite backup inside `<db_parent>/db_backups/`
/// (`<filename>.bak.<YYYYMMDDHHMMSS>[.<reason>]`). Uses SQLite `VACUUM INTO` so it works safely
/// on active connections across Windows and Linux without locking or partial WAL files.
pub fn create_timestamped_db_backup_with_reason(
    conn: &Connection,
    db_path: &Path,
    reason: Option<&str>,
) -> std::result::Result<PathBuf, String> {
    let backups_dir = db_backups_dir_for_db(db_path);
    std::fs::create_dir_all(&backups_dir).map_err(|e| {
        format!(
            "Could not create database backups folder at {}: {}",
            backups_dir.display(),
            e
        )
    })?;
    let file_name = db_path
        .file_name()
        .and_then(|s| s.to_str())
        .ok_or_else(|| format!("Invalid database filename: {}", db_path.display()))?;
    let ts = crate::time_utils::formatted_now("%Y%m%d%H%M%S");
    let tag_suffix = reason
        .map(sanitize_backup_reason)
        .filter(|s| !s.is_empty())
        .map(|s| format!(".{s}"))
        .unwrap_or_default();
    let mut backup_path = backups_dir.join(format!("{file_name}.bak.{ts}{tag_suffix}"));
    let mut suffix = 1usize;
    while backup_path.exists() {
        backup_path = backups_dir.join(format!("{file_name}.bak.{ts}_{suffix}{tag_suffix}"));
        suffix += 1;
    }

    // Best-effort WAL checkpoint before snapshot
    let _ = conn.execute_batch("PRAGMA wal_checkpoint(TRUNCATE);");

    let backup_str = backup_path.to_string_lossy().to_string();
    let vacuum_res = conn.execute("VACUUM INTO ?1", params![backup_str]);
    if let Err(vac_err) = vacuum_res {
        warn!(
            "VACUUM INTO backup failed ({}), falling back to file copy for {}",
            vac_err,
            db_path.display()
        );
        let _ = std::fs::remove_file(&backup_path);
        std::fs::copy(db_path, &backup_path).map_err(|e| {
            format!(
                "Failed to create database backup at {}: {} (after VACUUM INTO error: {})",
                backup_path.display(),
                e,
                vac_err
            )
        })?;
    }

    // Verify the backup file itself passes SQLite integrity_check
    let verify_conn = Connection::open(&backup_path).map_err(|e| {
        format!(
            "Created backup at {}, but could not open it for verification: {}",
            backup_path.display(),
            e
        )
    })?;
    let intact = check_sqlite_integrity(&verify_conn).map_err(|e| {
        format!(
            "Integrity check on backup {} failed: {}",
            backup_path.display(),
            e
        )
    })?;
    if !intact {
        return Err(format!(
            "Backup file {} failed SQLite integrity verification; aborting database update.",
            backup_path.display()
        ));
    }

    info!(
        "Created verified database backup at {}",
        backup_path.display()
    );
    Ok(backup_path)
}

/// Creates a verified, self-contained timestamped SQLite backup inside `<db_parent>/db_backups/`.
pub fn create_timestamped_db_backup(
    conn: &Connection,
    db_path: &Path,
) -> std::result::Result<PathBuf, String> {
    create_timestamped_db_backup_with_reason(conn, db_path, Some("schema-upgrade"))
}

/// Metadata describing an existing database backup snapshot for UI display and safe restore.
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct DbBackupEntry {
    pub file_name: String,
    pub path: String,
    pub reason_label: String,
    pub size_bytes: u64,
    pub modified_epoch_secs: u64,
    pub is_legacy_location: bool,
}

/// Lists all backup snapshots for `db_path` from `<db_parent>/db_backups/` (and any older
/// legacy `<filename>.bak.*` backups directly alongside `db_path`), sorted newest first.
pub fn list_db_backups(db_path: &Path) -> Vec<DbBackupEntry> {
    let Some(file_name) = db_path.file_name().and_then(|s| s.to_str()) else {
        return Vec::new();
    };
    let prefix = format!("{file_name}.bak.");
    let parent = db_path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    let backups_dir = db_backups_dir_for_db(db_path);

    let mut entries = Vec::new();
    let scan_dirs: [(&Path, bool); 2] = [(&backups_dir, false), (parent, true)];
    for (dir, is_legacy) in scan_dirs {
        let Ok(read_dir) = std::fs::read_dir(dir) else {
            continue;
        };
        for item in read_dir.flatten() {
            let path = item.path();
            if !path.is_file() {
                continue;
            }
            let Some(name) = path.file_name().and_then(|s| s.to_str()) else {
                continue;
            };
            if !name.starts_with(&prefix) {
                continue;
            }
            let Ok(meta) = item.metadata() else {
                continue;
            };
            let modified_epoch_secs = meta
                .modified()
                .ok()
                .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                .map(|d| d.as_secs())
                .unwrap_or(0);
            entries.push(DbBackupEntry {
                file_name: name.to_string(),
                path: path.to_string_lossy().to_string(),
                reason_label: describe_backup_reason(name),
                size_bytes: meta.len(),
                modified_epoch_secs,
                is_legacy_location: is_legacy,
            });
        }
    }

    entries.sort_by(|a, b| {
        b.modified_epoch_secs
            .cmp(&a.modified_epoch_secs)
            .then_with(|| b.file_name.cmp(&a.file_name))
    });
    entries
}

/// Structured result returned when restoring a live country database from a saved backup.
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct DbRestoreOutcome {
    pub ok: bool,
    pub message: String,
    pub restored_from: Option<String>,
    pub safety_backup_path: Option<String>,
    pub stamp_count_after: i64,
}

/// Safely restores a live SQLite connection from a verified backup belonging to `db_path`.
/// Rejects arbitrary paths outside this country's `db_backups/` folder (or legacy sibling backups),
/// verifies the backup passes `PRAGMA integrity_check`, creates a fresh `pre-restore` safety backup
/// of the current database first, swaps the connection cleanly on Windows & Linux, and reopens.
pub fn restore_db_from_verified_backup_live(
    conn: &mut Connection,
    db_path: &str,
    requested_backup_path: &str,
) -> std::result::Result<DbRestoreOutcome, String> {
    if db_path.trim().is_empty() || db_path == ":memory:" {
        return Err("Cannot restore backup for an in-memory database.".to_string());
    }
    let db_path_ref = Path::new(db_path);
    let Some(db_file_name) = db_path_ref.file_name().and_then(|s| s.to_str()) else {
        return Err(format!("Invalid database path: {db_path}"));
    };
    let expected_prefix = format!("{db_file_name}.bak.");

    let requested = PathBuf::from(requested_backup_path.trim());
    if !requested.is_file() {
        return Err("The selected backup file no longer exists on disk.".to_string());
    }
    let canon_requested = std::fs::canonicalize(&requested)
        .map_err(|e| format!("Could not resolve selected backup path: {e}"))?;
    let Some(req_file_name) = canon_requested.file_name().and_then(|s| s.to_str()) else {
        return Err("Invalid backup filename.".to_string());
    };
    if !req_file_name.starts_with(&expected_prefix) {
        return Err("Selected file is not a backup of this country's database.".to_string());
    }

    let backups_dir = db_backups_dir_for_db(db_path_ref);
    let parent_dir = db_path_ref
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    let allowed_backups_dir = std::fs::canonicalize(&backups_dir).ok();
    let allowed_parent_dir = std::fs::canonicalize(parent_dir).ok();
    let req_parent = canon_requested.parent();
    let is_allowed = req_parent.is_some_and(|rp| {
        allowed_backups_dir.as_deref() == Some(rp) || allowed_parent_dir.as_deref() == Some(rp)
    });
    if !is_allowed {
        return Err(
            "Refusing to restore a file outside this country's db_backups folder.".to_string(),
        );
    }

    // Verify the chosen backup passes SQLite integrity check before altering the live DB
    {
        let check_conn = Connection::open(&canon_requested)
            .map_err(|e| format!("Could not open selected backup for verification: {e}"))?;
        let intact = check_sqlite_integrity(&check_conn)
            .map_err(|e| format!("Could not verify selected backup integrity: {e}"))?;
        if !intact {
            return Err(
                "Selected backup failed SQLite integrity verification; restore cancelled so your current database remains untouched."
                    .to_string(),
            );
        }
    }

    // Always save a fresh safety backup of the current live DB before overwriting it
    let safety_backup =
        create_timestamped_db_backup_with_reason(conn, db_path_ref, Some("pre-restore"))?;
    let safety_str = safety_backup.to_string_lossy().to_string();

    // Temporarily release the live file handle so file-level restore succeeds cleanly on Windows & Linux
    let placeholder = Connection::open_in_memory()
        .map_err(|e| format!("Could not initialize temporary SQLite handle: {e}"))?;
    let old_conn = std::mem::replace(conn, placeholder);
    drop(old_conn);

    if let Err(restore_err) = restore_db_from_backup(db_path_ref, &canon_requested) {
        if let Ok(reopened) = Connection::open(db_path_ref) {
            *conn = reopened;
        }
        return Err(format!(
            "Restore failed ({restore_err}). Your pre-restore safety backup is saved at: {safety_str}"
        ));
    }

    match Connection::open(db_path_ref) {
        Ok(reopened) => {
            *conn = reopened;
        }
        Err(reopen_err) => {
            return Err(format!(
                "Backup was copied to disk, but reopening the database failed ({reopen_err}). Pre-restore safety backup: {safety_str}"
            ));
        }
    }

    let stamp_count_after: i64 = conn
        .query_row("SELECT COUNT(*) FROM stamps", [], |r| r.get(0))
        .unwrap_or(0);

    Ok(DbRestoreOutcome {
        ok: true,
        message: format!(
            "Database restored cleanly from {} ({} stamp record(s)). A pre-restore safety backup of your previous database was saved to {}.",
            req_file_name,
            stamp_count_after,
            safety_backup
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or(&safety_str)
        ),
        restored_from: Some(canon_requested.to_string_lossy().to_string()),
        safety_backup_path: Some(safety_str),
        stamp_count_after,
    })
}

/// Summary of backing up all country databases under `albums_root` (e.g. before a program update).
#[derive(Clone, Debug, Default)]
pub struct BulkBackupSummary {
    pub backed_up: Vec<PathBuf>,
    pub failed: Vec<(PathBuf, String)>,
}

pub(crate) fn collect_dir_paths_recording_errors<I>(
    iter: I,
    dir_path: &Path,
    label: &str,
    summary: &mut BulkBackupSummary,
) -> Vec<PathBuf>
where
    I: IntoIterator<Item = std::io::Result<PathBuf>>,
{
    let mut paths = Vec::new();
    for item in iter {
        match item {
            Ok(path) => paths.push(path),
            Err(err) => {
                warn!(
                    "Pre-update DB backup encountered iteration error in {} {}: {}",
                    label,
                    dir_path.display(),
                    err
                );
                summary.failed.push((
                    dir_path.to_path_buf(),
                    format!("Could not iterate {label}: {err}"),
                ));
            }
        }
    }
    paths
}

/// Scans `albums_root` for country SQLite databases (`<albums_root>/<Country>/*.db`) and creates
/// a verified timestamped backup for each one inside `<albums_root>/<Country>/db_backups/`.
pub fn backup_all_country_databases_for_update(
    albums_root: &Path,
    target_version: &str,
) -> BulkBackupSummary {
    let mut summary = BulkBackupSummary::default();
    if !albums_root.is_dir() {
        return summary;
    }
    let clean_ver = target_version.trim().trim_start_matches('v');
    let reason = if clean_ver.is_empty() {
        "pre-update".to_string()
    } else {
        format!("pre-update-v{clean_ver}")
    };

    let country_dirs = match std::fs::read_dir(albums_root) {
        Ok(dirs) => dirs,
        Err(err) => {
            warn!(
                "Pre-update DB backup could not read albums root {}: {}",
                albums_root.display(),
                err
            );
            summary.failed.push((
                albums_root.to_path_buf(),
                format!("Could not read albums directory: {err}"),
            ));
            return summary;
        }
    };
    let country_paths = collect_dir_paths_recording_errors(
        country_dirs.map(|res| res.map(|e| e.path())),
        albums_root,
        "albums directory",
        &mut summary,
    );
    for dir_path in country_paths {
        if !dir_path.is_dir() {
            continue;
        }
        let files = match std::fs::read_dir(&dir_path) {
            Ok(f) => f,
            Err(err) => {
                warn!(
                    "Pre-update DB backup could not read country folder {}: {}",
                    dir_path.display(),
                    err
                );
                summary.failed.push((
                    dir_path.clone(),
                    format!("Could not read country directory: {err}"),
                ));
                continue;
            }
        };
        let file_paths = collect_dir_paths_recording_errors(
            files.map(|res| res.map(|e| e.path())),
            &dir_path,
            "country directory",
            &mut summary,
        );
        for file_path in file_paths {
            if !file_path.is_file() {
                continue;
            }
            let is_db = file_path
                .extension()
                .and_then(|e| e.to_str())
                .is_some_and(|ext| ext.eq_ignore_ascii_case("db"));
            if !is_db {
                continue;
            }
            match Connection::open(&file_path) {
                Ok(conn) => {
                    match create_timestamped_db_backup_with_reason(&conn, &file_path, Some(&reason))
                    {
                        Ok(bak) => summary.backed_up.push(bak),
                        Err(err) => {
                            warn!(
                                "Pre-update DB backup failed for {}: {}",
                                file_path.display(),
                                err
                            );
                            summary.failed.push((file_path, err));
                        }
                    }
                }
                Err(err) => {
                    warn!(
                        "Could not open {} for pre-update backup: {}",
                        file_path.display(),
                        err
                    );
                    summary
                        .failed
                        .push((file_path, format!("Could not open database: {err}")));
                }
            }
        }
    }
    summary
}

/// Restores `db_path` from a verified `backup_path`, removing stale `-wal`/`-shm`
/// sidecars so SQLite opens the exact backed-up snapshot cleanly.
pub fn restore_db_from_backup(
    db_path: &Path,
    backup_path: &Path,
) -> std::result::Result<(), String> {
    if !backup_path.exists() {
        return Err(format!(
            "Cannot restore database: backup file does not exist at {}",
            backup_path.display()
        ));
    }
    let mut wal_os = db_path.as_os_str().to_os_string();
    wal_os.push("-wal");
    let wal_path = PathBuf::from(wal_os);
    let mut shm_os = db_path.as_os_str().to_os_string();
    shm_os.push("-shm");
    let shm_path = PathBuf::from(shm_os);
    let _ = std::fs::remove_file(&wal_path);
    let _ = std::fs::remove_file(&shm_path);

    std::fs::copy(backup_path, db_path).map_err(|e| {
        format!(
            "Failed to restore database {} from backup {}: {}",
            db_path.display(),
            backup_path.display(),
            e
        )
    })?;

    let verify_conn = Connection::open(db_path).map_err(|e| {
        format!(
            "Restored {} from backup, but could not reopen to verify: {}",
            db_path.display(),
            e
        )
    })?;
    let intact = check_sqlite_integrity(&verify_conn).map_err(|e| {
        format!(
            "Integrity check failed after restoring {}: {}",
            db_path.display(),
            e
        )
    })?;
    if !intact {
        return Err(format!(
            "Restored database {} did not pass integrity check",
            db_path.display()
        ));
    }
    info!(
        "Successfully restored database {} from backup {}",
        db_path.display(),
        backup_path.display()
    );
    Ok(())
}
