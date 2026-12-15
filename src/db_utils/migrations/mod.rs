//! Database migration utilities.
//!
//! This module contains functions for migrating database schemas and data,
//! backing up and restoring SQLite databases, and applying optional upgrades.

mod backup;
mod legacy_repair;
mod optional_upgrades;
mod schema;

pub use backup::{
    BulkBackupSummary, DB_BACKUPS_DIR_NAME, DbBackupEntry, DbRestoreOutcome,
    backup_all_country_databases_for_update, create_timestamped_db_backup,
    create_timestamped_db_backup_with_reason, db_backups_dir_for_db, list_db_backups,
    restore_db_from_backup, restore_db_from_verified_backup_live,
};
pub use legacy_repair::{migrate_fix_block_metadata, migrate_stamps_table};
pub use optional_upgrades::{
    DbUpgradeOutcome, DbUpgradeStatus, PendingDbUpgradeItem,
    apply_optional_db_upgrades_with_backup_and_restore, inspect_db_upgrade_status,
};
pub use schema::{
    check_sqlite_integrity, ensure_schema_migrations_table, has_pending_required_migrations,
    run_pending_schema_migrations, table_has_column,
};

#[cfg(test)]
use backup::collect_dir_paths_recording_errors;
#[cfg(test)]
use optional_upgrades::apply_optional_db_upgrades_inner;

#[cfg(test)]
mod tests;
