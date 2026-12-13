use super::backup::{create_timestamped_db_backup, restore_db_from_backup};
use super::schema::{check_sqlite_integrity, ensure_schema_migrations_table, table_has_column};
use log::error;
use rusqlite::{Connection, params};
use std::path::{Path, PathBuf};

/// User-friendly description of a single optional schema upgrade available for a country DB.
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct PendingDbUpgradeItem {
    pub id: String,
    pub version: i64,
    pub title: String,
    pub summary: String,
    pub table: String,
    pub columns: Vec<String>,
    pub optional: bool,
}

/// Read-only inspection result telling the Review UI whether optional DB upgrades exist.
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct DbUpgradeStatus {
    pub needs_upgrade: bool,
    pub db_path: String,
    pub stamp_count: i64,
    pub upgrades: Vec<PendingDbUpgradeItem>,
}

/// Structured result of running an optional database upgrade with auto-backup & auto-restore.
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct DbUpgradeOutcome {
    pub ok: bool,
    pub message: String,
    pub backup_path: Option<String>,
    pub restored_from_backup: bool,
    pub stamp_count_before: i64,
    pub stamp_count_after: i64,
    pub applied_upgrades: Vec<String>,
}

/// Inspects a country SQLite database WITHOUT modifying it and reports any optional
/// schema updates available in friendly English.
pub fn inspect_db_upgrade_status(conn: &Connection, db_path: &str) -> DbUpgradeStatus {
    let stamp_count: i64 = conn
        .query_row("SELECT COUNT(*) FROM stamps", [], |r| r.get(0))
        .unwrap_or(0);
    let mut upgrades = Vec::new();

    let has_stamps_table: bool = conn
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type='table' AND name='stamps')",
            [],
            |r| r.get::<_, i64>(0),
        )
        .map(|v| v != 0)
        .unwrap_or(false);

    if has_stamps_table && !table_has_column(conn, "stamps", "native_style_json") {
        upgrades.push(PendingDbUpgradeItem {
            id: "native_stamp_style_column".to_string(),
            version: 5,
            title: "Per-Stamp Native PDF Styling".to_string(),
            summary: "Adds one optional column (native_style_json) to the stamps table so you can save custom frames, backgrounds, side/image labels, and grayscale settings per stamp directly in your country database. None of your existing stamps, images, or Colnect matches are changed or removed.".to_string(),
            table: "stamps".to_string(),
            columns: vec!["native_style_json".to_string()],
            optional: true,
        });
    }

    if has_stamps_table && !crate::db_utils::text_blocks::album_text_blocks_table_exists(conn) {
        upgrades.push(PendingDbUpgradeItem {
            id: "album_text_blocks_table".to_string(),
            version: 6,
            title: "Album Text Blocks & Rich Notes".to_string(),
            summary: "Adds one optional table (album_text_blocks) so you can author multi-column country introductions, postal history pages, series notes, and appendices directly in Review UI. None of your existing stamps, images, or Colnect matches are changed or removed.".to_string(),
            table: "album_text_blocks".to_string(),
            columns: vec![
                "id".to_string(),
                "country".to_string(),
                "title".to_string(),
                "anchor_type".to_string(),
                "anchor_key".to_string(),
                "body_markdown".to_string(),
                "style_json".to_string(),
            ],
            optional: true,
        });
    }

    DbUpgradeStatus {
        needs_upgrade: !upgrades.is_empty(),
        db_path: db_path.to_string(),
        stamp_count,
        upgrades,
    }
}

fn is_file_backed_db_path(db_path: &str) -> bool {
    let trimmed = db_path.trim();
    !trimmed.is_empty() && trimmed != ":memory:" && Path::new(trimmed).exists()
}

/// Safely applies optional database upgrades with:
/// 1. Pre-upgrade integrity check and row-count snapshot,
/// 2. Verified timestamped backup file (`<db>.bak.<timestamp>`) for file-backed DBs,
/// 3. Transactional schema update (`BEGIN IMMEDIATE ... COMMIT`),
/// 4. Post-upgrade integrity, row-count, and column verification, and
/// 5. Automatic rollback + file restore from backup if ANY step fails.
pub fn apply_optional_db_upgrades_with_backup_and_restore(
    conn: &mut Connection,
    db_path: &str,
) -> DbUpgradeOutcome {
    apply_optional_db_upgrades_inner(conn, db_path, None)
}

/// Internal runner allowing unit tests to inject a simulated failure hook after backup
/// creation to verify automatic rollback and restore from backup.
type UpgradeFailureHook = fn(&Connection) -> std::result::Result<(), String>;

pub(super) fn apply_optional_db_upgrades_inner(
    conn: &mut Connection,
    db_path: &str,
    inject_failure_hook: Option<UpgradeFailureHook>,
) -> DbUpgradeOutcome {
    let status = inspect_db_upgrade_status(conn, db_path);
    if !status.needs_upgrade {
        return DbUpgradeOutcome {
            ok: true,
            message: format!(
                "Your database is already up to date ({} stamps verified) — no changes were needed.",
                status.stamp_count
            ),
            backup_path: None,
            restored_from_backup: false,
            stamp_count_before: status.stamp_count,
            stamp_count_after: status.stamp_count,
            applied_upgrades: Vec::new(),
        };
    }

    let stamp_count_before = status.stamp_count;
    match check_sqlite_integrity(conn) {
        Ok(true) => {}
        Ok(false) => {
            return DbUpgradeOutcome {
                ok: false,
                message: "Aborted database update because the existing database did not pass SQLite integrity verification. No changes were made.".to_string(),
                backup_path: None,
                restored_from_backup: false,
                stamp_count_before,
                stamp_count_after: stamp_count_before,
                applied_upgrades: Vec::new(),
            };
        }
        Err(e) => {
            return DbUpgradeOutcome {
                ok: false,
                message: format!(
                    "Aborted database update because pre-update integrity check could not run: {}. No changes were made.",
                    e
                ),
                backup_path: None,
                restored_from_backup: false,
                stamp_count_before,
                stamp_count_after: stamp_count_before,
                applied_upgrades: Vec::new(),
            };
        }
    }

    let file_backed = is_file_backed_db_path(db_path);
    let backup_path: Option<PathBuf> = if file_backed {
        match create_timestamped_db_backup(conn, Path::new(db_path)) {
            Ok(bp) => Some(bp),
            Err(e) => {
                return DbUpgradeOutcome {
                    ok: false,
                    message: format!(
                        "Could not create a safety backup before updating the database ({}). No changes were made to your database.",
                        e
                    ),
                    backup_path: None,
                    restored_from_backup: false,
                    stamp_count_before,
                    stamp_count_after: stamp_count_before,
                    applied_upgrades: Vec::new(),
                };
            }
        }
    } else {
        None
    };

    let backup_path_str = backup_path
        .as_ref()
        .map(|p| p.to_string_lossy().to_string());

    let apply_result: std::result::Result<Vec<String>, String> = (|| {
        ensure_schema_migrations_table(conn)
            .map_err(|e| format!("Could not ensure schema_migrations table: {}", e))?;
        conn.execute_batch("BEGIN IMMEDIATE;")
            .map_err(|e| format!("Could not start safe database transaction: {}", e))?;

        let mut applied = Vec::new();
        let mut applied_style_col = false;
        let mut applied_text_blocks = false;
        for item in &status.upgrades {
            if item.id == "native_stamp_style_column" {
                if !table_has_column(conn, "stamps", "native_style_json") {
                    conn.execute(
                        "ALTER TABLE stamps ADD COLUMN native_style_json TEXT DEFAULT ''",
                        [],
                    )
                    .map_err(|e| {
                        format!("Failed adding optional column native_style_json: {}", e)
                    })?;
                }
                conn.execute(
                    "INSERT OR IGNORE INTO schema_migrations (version, name) VALUES (?1, ?2)",
                    params![item.version, item.id],
                )
                .map_err(|e| format!("Failed recording schema migration version: {}", e))?;
                applied.push(item.title.clone());
                applied_style_col = true;
            } else if item.id == "album_text_blocks_table" {
                conn.execute_batch(crate::db_utils::text_blocks::CREATE_ALBUM_TEXT_BLOCKS_SQL)
                    .map_err(|e| {
                        format!("Failed creating optional table album_text_blocks: {}", e)
                    })?;
                conn.execute(
                    "INSERT OR IGNORE INTO schema_migrations (version, name) VALUES (?1, ?2)",
                    params![item.version, item.id],
                )
                .map_err(|e| format!("Failed recording schema migration version: {}", e))?;
                applied.push(item.title.clone());
                applied_text_blocks = true;
            }
        }

        if let Some(hook) = inject_failure_hook {
            hook(conn)?;
        }

        // Verify row count, schema presence, and integrity BEFORE committing
        let count_after: i64 = conn
            .query_row("SELECT COUNT(*) FROM stamps", [], |r| r.get(0))
            .map_err(|e| format!("Failed verifying stamp count after upgrade: {}", e))?;
        if count_after != stamp_count_before {
            return Err(format!(
                "Safety check failed: stamp count changed from {} to {}",
                stamp_count_before, count_after
            ));
        }
        if applied_style_col && !table_has_column(conn, "stamps", "native_style_json") {
            return Err(
                "Safety check failed: native_style_json column not present after upgrade"
                    .to_string(),
            );
        }
        if applied_text_blocks
            && !crate::db_utils::text_blocks::album_text_blocks_table_exists(conn)
        {
            return Err(
                "Safety check failed: album_text_blocks table not present after upgrade"
                    .to_string(),
            );
        }
        let intact = check_sqlite_integrity(conn)
            .map_err(|e| format!("Pre-commit integrity check failed: {}", e))?;
        if !intact {
            return Err("Pre-commit SQLite integrity check returned an error".to_string());
        }

        conn.execute_batch("COMMIT;")
            .map_err(|e| format!("Failed committing database upgrade transaction: {}", e))?;

        // Post-commit verification
        let post_count: i64 = conn
            .query_row("SELECT COUNT(*) FROM stamps", [], |r| r.get(0))
            .map_err(|e| format!("Post-commit stamp count verification failed: {}", e))?;
        if post_count != stamp_count_before {
            return Err(format!(
                "Post-commit safety check failed: stamp count {} != {}",
                post_count, stamp_count_before
            ));
        }
        let post_intact = check_sqlite_integrity(conn)
            .map_err(|e| format!("Post-commit integrity check failed: {}", e))?;
        if !post_intact {
            return Err("Post-commit SQLite integrity check failed".to_string());
        }

        Ok(applied)
    })();

    match apply_result {
        Ok(applied_upgrades) => {
            let backup_note = backup_path_str
                .as_ref()
                .map(|bp| format!(" A safety backup was saved at: {}", bp))
                .unwrap_or_default();
            DbUpgradeOutcome {
                ok: true,
                message: format!(
                    "Database updated safely! Verified all {} stamp(s) intact.{}",
                    stamp_count_before, backup_note
                ),
                backup_path: backup_path_str,
                restored_from_backup: false,
                stamp_count_before,
                stamp_count_after: stamp_count_before,
                applied_upgrades,
            }
        }
        Err(err_msg) => {
            error!(
                "Optional DB upgrade failed for {}: {}. Rolling back and restoring backup.",
                db_path, err_msg
            );
            let _ = conn.execute_batch("ROLLBACK;");

            let mut restored_ok = false;
            let mut restore_note = String::new();
            if let Some(ref bp) = backup_path {
                // Temporarily release the live file handle so file-level restore succeeds cleanly on Windows & Linux.
                if let Ok(placeholder) = Connection::open_in_memory() {
                    let old_conn = std::mem::replace(conn, placeholder);
                    drop(old_conn);
                    match restore_db_from_backup(Path::new(db_path), bp) {
                        Ok(()) => match Connection::open(db_path) {
                            Ok(reopened) => {
                                *conn = reopened;
                                restored_ok = true;
                                restore_note = format!(
                                    " No data was lost — your database was automatically restored from backup: {}",
                                    bp.display()
                                );
                            }
                            Err(reopen_err) => {
                                restore_note = format!(
                                    " Backup was restored to disk ({}), but reopening failed: {}",
                                    bp.display(),
                                    reopen_err
                                );
                            }
                        },
                        Err(restore_err) => {
                            if let Ok(reopened) = Connection::open(db_path) {
                                *conn = reopened;
                            }
                            restore_note = format!(
                                " Transaction was rolled back, and your original safety backup remains untouched at {} (auto-restore note: {}).",
                                bp.display(),
                                restore_err
                            );
                        }
                    }
                }
            } else {
                restored_ok = true;
                restore_note =
                    " Transaction was rolled back cleanly; no data was lost.".to_string();
            }

            let count_now: i64 = conn
                .query_row("SELECT COUNT(*) FROM stamps", [], |r| r.get(0))
                .unwrap_or(stamp_count_before);

            DbUpgradeOutcome {
                ok: false,
                message: format!(
                    "Database update could not be completed ({}).{}",
                    err_msg, restore_note
                ),
                backup_path: backup_path_str,
                restored_from_backup: restored_ok,
                stamp_count_before,
                stamp_count_after: count_now,
                applied_upgrades: Vec::new(),
            }
        }
    }
}
