use super::legacy_repair::migrate_stamps_table;
use log::{debug, error};
use rusqlite::{Connection, Result, params};
use std::collections::HashSet;

const LATEST_SCHEMA_VERSION: i64 = 4;

// Type alias for a migration entry: (version, name, function)
type MigrationEntry = (i64, &'static str, fn(&Connection) -> Result<()>);

pub(super) const CANONICAL_STAMPS_COLUMNS: [(&str, &str); 65] = [
    ("id", "INTEGER PRIMARY KEY"),
    ("country", "TEXT"),
    ("series", "TEXT"),
    ("year", "INTEGER"),
    ("month", "TEXT"),
    ("month_num", "INTEGER"),
    ("day", "TEXT"),
    ("sg_number", "TEXT"),
    ("catalog_code", "TEXT DEFAULT ''"),
    ("type", "TEXT"),
    ("denomination", "TEXT"),
    ("color", "TEXT"),
    ("description", "TEXT"),
    ("stamps_issued", "TEXT"),
    ("mint_condition", "TEXT"),
    ("unused", "TEXT"),
    ("used", "TEXT"),
    ("letter_fdc", "TEXT"),
    ("currency", "TEXT"),
    ("image_path", "TEXT"),
    ("remote_image_url", "TEXT"),
    ("original_image_url", "TEXT"),
    ("stampworld_image_url", "TEXT DEFAULT ''"),
    ("colnect_page_url", "TEXT DEFAULT ''"),
    ("colnect_image_url", "TEXT DEFAULT ''"),
    ("colnect_id", "TEXT DEFAULT ''"),
    ("colnect_name", "TEXT DEFAULT ''"),
    ("colnect_catalog_codes", "TEXT DEFAULT ''"),
    ("colnect_country", "TEXT DEFAULT ''"),
    ("colnect_width", "TEXT DEFAULT ''"),
    ("colnect_height", "TEXT DEFAULT ''"),
    ("colnect_format", "TEXT DEFAULT ''"),
    ("colnect_emission", "TEXT DEFAULT ''"),
    ("colnect_printing", "TEXT DEFAULT ''"),
    ("colnect_paper", "TEXT DEFAULT ''"),
    ("colnect_gum", "TEXT DEFAULT ''"),
    ("colnect_ord_mi", "TEXT DEFAULT ''"),
    ("colnect_ord_sn", "TEXT DEFAULT ''"),
    ("colnect_ord_yt", "TEXT DEFAULT ''"),
    ("colnect_ord_sg", "TEXT DEFAULT ''"),
    ("colnect_expiry_date", "TEXT DEFAULT ''"),
    ("colnect_print_run", "TEXT DEFAULT ''"),
    ("colnect_face_value", "TEXT DEFAULT ''"),
    ("colnect_currency", "TEXT DEFAULT ''"),
    ("colnect_colors", "TEXT DEFAULT ''"),
    ("colnect_parent_item", "TEXT DEFAULT ''"),
    ("colnect_variant", "TEXT DEFAULT ''"),
    ("colnect_overprint_variant", "TEXT DEFAULT ''"),
    ("colnect_score", "TEXT DEFAULT ''"),
    ("colnect_accuracy", "TEXT DEFAULT ''"),
    ("colnect_list", "TEXT DEFAULT ''"),
    ("colnect_quantity", "TEXT DEFAULT ''"),
    ("colnect_condition", "TEXT DEFAULT ''"),
    ("colnect_public_note", "TEXT DEFAULT ''"),
    ("colnect_private_note", "TEXT DEFAULT ''"),
    ("image_width_px", "INTEGER"),
    ("image_height_px", "INTEGER"),
    ("watermark", "TEXT"),
    ("design", "TEXT"),
    ("engraving", "TEXT"),
    ("perforation", "TEXT"),
    ("context", "TEXT"),
    ("uniq_key", "TEXT DEFAULT ''"),
    ("issue_location", "TEXT DEFAULT ''"),
    ("quantity_printed", "TEXT DEFAULT ''"),
];

/// Optional feature columns that are NEVER silently added to existing user
/// databases without explicit user opt-in and automatic backup/restore.
pub(super) const OPTIONAL_STAMPS_COLUMNS: [(&str, &str); 1] =
    [("native_style_json", "TEXT DEFAULT ''")];

const COLNECT_STAMPS_MIGRATION_COLUMNS: [(&str, &str); 42] = [
    ("name", "TEXT"),
    ("catalog_codes", "TEXT"),
    ("country", "TEXT"),
    ("width", "TEXT"),
    ("height", "TEXT"),
    ("watermark", "TEXT"),
    ("format", "TEXT"),
    ("emission", "TEXT"),
    ("perforation", "TEXT"),
    ("printing", "TEXT"),
    ("paper", "TEXT"),
    ("gum", "TEXT"),
    ("ord_mi", "TEXT"),
    ("ord_sn", "TEXT"),
    ("ord_yt", "TEXT"),
    ("ord_sg", "TEXT"),
    ("themes", "TEXT"),
    ("colnect_link", "TEXT"),
    ("description", "TEXT"),
    ("issued_on", "TEXT"),
    ("expiry_date", "TEXT"),
    ("print_run", "TEXT"),
    ("face_value", "TEXT"),
    ("currency", "TEXT"),
    ("colors", "TEXT"),
    ("designers", "TEXT"),
    ("printers", "TEXT"),
    ("series", "TEXT"),
    ("parent_item", "TEXT"),
    ("variant", "TEXT"),
    ("overprint_variant", "TEXT"),
    ("score", "TEXT"),
    ("accuracy", "TEXT"),
    ("list", "TEXT"),
    ("quantity", "TEXT"),
    ("condition", "TEXT"),
    ("public_note", "TEXT"),
    ("private_note", "TEXT"),
    ("is_deleted", "INTEGER DEFAULT 0"),
    ("deleted_at", "TEXT DEFAULT ''"),
    ("is_processed", "INTEGER DEFAULT 0"),
    ("image_path", "TEXT DEFAULT ''"),
];

fn table_column_names(conn: &Connection, table_name: &str) -> Result<Vec<String>> {
    let pragma = format!("PRAGMA table_info({})", table_name);
    let mut stmt = conn.prepare(&pragma)?;
    let mut rows = stmt.query([])?;
    let mut columns = Vec::new();
    while let Ok(Some(row)) = rows.next() {
        columns.push(row.get::<_, String>(1)?);
    }
    Ok(columns)
}

fn table_column_name_set(conn: &Connection, table_name: &str) -> Result<HashSet<String>> {
    Ok(table_column_names(conn, table_name)?.into_iter().collect())
}

pub(super) fn ensure_columns(
    conn: &Connection,
    table_name: &str,
    columns: &[(&str, &str)],
) -> Result<()> {
    let existing = table_column_name_set(conn, table_name)?;
    for (name, definition) in columns {
        if existing.contains(*name) {
            continue;
        }
        let sql = format!(
            "ALTER TABLE {} ADD COLUMN {} {}",
            table_name, name, definition
        );
        conn.execute(&sql, [])?;
        debug!("Added missing {} column '{}'", table_name, name);
    }
    Ok(())
}

fn cleanup_legacy_stampworld_identity_duplicates(conn: &Connection) -> Result<usize> {
    let mut group_stmt = conn.prepare(
        "SELECT lower(coalesce(country, '')) AS country_key,
                trim(coalesce(stampworld_image_url, '')) AS sw_img,
                min(rowid) AS keep_rowid,
                count(*) AS cnt
         FROM stamps
         WHERE trim(coalesce(stampworld_image_url, '')) != ''
         GROUP BY lower(coalesce(country, '')), trim(coalesce(stampworld_image_url, ''))
         HAVING count(*) > 1",
    )?;

    let groups = group_stmt
        .query_map([], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, i64>(2)?,
                r.get::<_, i64>(3)?,
            ))
        })?
        .collect::<std::result::Result<Vec<_>, _>>()?;

    let mut deleted = 0usize;
    for (country_key, sw_img, keep_rowid, cnt) in groups {
        let n = conn.execute(
            "DELETE FROM stamps
             WHERE rowid != ?1
               AND lower(coalesce(country, '')) = ?2
               AND trim(coalesce(stampworld_image_url, '')) = ?3",
            rusqlite::params![keep_rowid, country_key, sw_img],
        )?;
        if n > 0 {
            deleted += n;
            debug!(
                "Deduped {} legacy row(s) for country='{}' stampworld_image_url='{}' (kept rowid={}, group_size={})",
                n, country_key, sw_img, keep_rowid, cnt
            );
        }
    }

    if deleted > 0 {
        let _ = conn.execute(
            "UPDATE stamps
             SET uniq_key = lower(coalesce(country,'')) || '|' || coalesce(series,'') || '|' || coalesce(sg_number,'')
             WHERE uniq_key IS NULL OR uniq_key = ''",
            [],
        );
    }

    Ok(deleted)
}

pub fn ensure_schema_migrations_table(conn: &Connection) -> Result<()> {
    conn.execute(
        "CREATE TABLE IF NOT EXISTS schema_migrations (
            version INTEGER PRIMARY KEY,
            name TEXT NOT NULL,
            applied_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
        )",
        [],
    )?;
    Ok(())
}

pub fn run_pending_schema_migrations(conn: &Connection) -> Result<()> {
    ensure_schema_migrations_table(conn)?;

    let mut stmt = conn.prepare("SELECT version FROM schema_migrations")?;
    let applied = stmt
        .query_map([], |row| row.get::<_, i64>(0))?
        .collect::<std::result::Result<HashSet<_>, _>>()?;

    let migrations: [MigrationEntry; 4] = [
        (
            1,
            "stamps_schema_alignment",
            migration_001_stamps_schema_alignment,
        ),
        (
            2,
            "stamps_uniq_key_and_indexes",
            migration_002_stamps_uniq_key_and_indexes,
        ),
        (
            3,
            "colnect_schema_alignment",
            migration_003_colnect_schema_alignment,
        ),
        (
            4,
            "us1847_compat_columns",
            migration_004_us1847_compat_columns,
        ),
    ];

    for (version, name, migrate) in migrations {
        if applied.contains(&version) {
            continue;
        }

        debug!("Applying schema migration {} ({})", version, name);
        migrate(conn)?;
        conn.execute(
            "INSERT INTO schema_migrations (version, name) VALUES (?1, ?2)",
            params![version, name],
        )?;
        debug!("Applied schema migration {} ({})", version, name);
    }

    // Always run runtime compatibility repair, even when all migration
    // versions were already marked as applied.
    enforce_runtime_schema_compatibility(conn)?;

    debug!("Schema is at version {}", LATEST_SCHEMA_VERSION);
    Ok(())
}

fn migration_001_stamps_schema_alignment(conn: &Connection) -> Result<()> {
    ensure_columns(conn, "stamps", &CANONICAL_STAMPS_COLUMNS[1..])?;

    let existing = table_column_name_set(conn, "stamps")?;
    let mut desired: HashSet<String> = CANONICAL_STAMPS_COLUMNS
        .iter()
        .map(|(name, _)| (*name).to_string())
        .collect();
    for (opt_name, _) in OPTIONAL_STAMPS_COLUMNS {
        if existing.contains(opt_name) {
            desired.insert(opt_name.to_string());
        }
    }

    if existing != desired {
        debug!(
            "Stamps schema still differs from canonical after additive repair. Running safe rebuild. existing={:?}, desired={:?}",
            existing, desired
        );
        migrate_stamps_table(conn)?;
    }

    Ok(())
}

fn migration_002_stamps_uniq_key_and_indexes(conn: &Connection) -> Result<()> {
    match cleanup_legacy_stampworld_identity_duplicates(conn) {
        Ok(n) if n > 0 => debug!(
            "Removed {} legacy duplicate StampWorld identity row(s) during schema migration",
            n
        ),
        Ok(_) => {}
        Err(e) => error!(
            "Failed legacy StampWorld identity dedupe during schema migration: {}",
            e
        ),
    }

    conn.execute(
        "UPDATE stamps
         SET uniq_key = lower(coalesce(country,'')) || '|' || coalesce(series,'') || '|' || coalesce(sg_number,'')
         WHERE uniq_key IS NULL OR uniq_key = ''",
        [],
    )?;

    let dup_groups: i64 = conn.query_row(
        "SELECT COUNT(*)
         FROM (
             SELECT uniq_key
             FROM stamps
             GROUP BY uniq_key
             HAVING COUNT(*) > 1
         )",
        [],
        |r| r.get(0),
    )?;

    if dup_groups == 0 {
        conn.execute(
            "CREATE UNIQUE INDEX IF NOT EXISTS stamps_unique_uniq_key ON stamps(uniq_key)",
            [],
        )?;
    } else {
        error!(
            "Found {} duplicate uniq_key group(s). UNIQUE index not created.",
            dup_groups
        );
    }

    Ok(())
}

fn migration_003_colnect_schema_alignment(conn: &Connection) -> Result<()> {
    ensure_columns(conn, "colnect_stamps", &COLNECT_STAMPS_MIGRATION_COLUMNS)
}

fn migration_004_us1847_compat_columns(conn: &Connection) -> Result<()> {
    ensure_columns(conn, "us1847_stamps", &[("color", "TEXT DEFAULT ''")])?;
    ensure_columns(
        conn,
        "us1847_series",
        &[
            ("design_size_portrait", "TEXT DEFAULT ''"),
            ("design_size_landscape", "TEXT DEFAULT ''"),
        ],
    )?;
    conn.execute(
        "UPDATE us1847_stamps SET color = '' WHERE color IS NULL",
        [],
    )?;
    Ok(())
}

fn enforce_runtime_schema_compatibility(conn: &Connection) -> Result<()> {
    ensure_columns(conn, "stamps", &CANONICAL_STAMPS_COLUMNS[1..])?;
    ensure_columns(conn, "colnect_stamps", &COLNECT_STAMPS_MIGRATION_COLUMNS)?;
    ensure_columns(conn, "us1847_stamps", &[("color", "TEXT DEFAULT ''")])?;
    ensure_columns(
        conn,
        "us1847_series",
        &[
            ("design_size_portrait", "TEXT DEFAULT ''"),
            ("design_size_landscape", "TEXT DEFAULT ''"),
        ],
    )?;

    let has_unique_uniq_key_idx: bool = conn
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type='index' AND name='stamps_unique_uniq_key')",
            [],
            |r| r.get::<_, i64>(0),
        )
        .map(|v| v != 0)
        .unwrap_or(false);

    let needs_uniq_key_backfill: bool = if has_unique_uniq_key_idx {
        conn.query_row(
            "SELECT EXISTS(SELECT 1 FROM stamps WHERE uniq_key IS NULL OR uniq_key = '' LIMIT 1)",
            [],
            |r| r.get::<_, i64>(0),
        )
        .map(|v| v != 0)
        .unwrap_or(true)
    } else {
        true
    };

    if needs_uniq_key_backfill {
        conn.execute(
            "UPDATE stamps
             SET uniq_key = lower(coalesce(country,'')) || '|' || coalesce(series,'') || '|' || coalesce(sg_number,'')
             WHERE uniq_key IS NULL OR uniq_key = ''",
            [],
        )?;
    }

    if !has_unique_uniq_key_idx {
        let dup_groups: i64 = conn.query_row(
            "SELECT COUNT(*)
             FROM (
                 SELECT uniq_key
                 FROM stamps
                 GROUP BY uniq_key
                 HAVING COUNT(*) > 1
             )",
            [],
            |r| r.get(0),
        )?;
        if dup_groups == 0 {
            conn.execute(
                "CREATE UNIQUE INDEX IF NOT EXISTS stamps_unique_uniq_key ON stamps(uniq_key)",
                [],
            )?;
        }
    }

    conn.execute(
        "CREATE INDEX IF NOT EXISTS idx_stamps_series_year_sg ON stamps (series, year, sg_number)",
        [],
    )?;
    conn.execute(
        "CREATE INDEX IF NOT EXISTS idx_stamps_year ON stamps (year)",
        [],
    )?;
    conn.execute(
        "CREATE INDEX IF NOT EXISTS idx_colnect_stamps_sg_number ON colnect_stamps (sg_number)",
        [],
    )?;

    Ok(())
}

/// Returns true if `table_name` exists and contains `column_name` (read-only).
pub fn table_has_column(conn: &Connection, table_name: &str, column_name: &str) -> bool {
    let pragma = format!("PRAGMA table_info({})", table_name);
    let Ok(mut stmt) = conn.prepare(&pragma) else {
        return false;
    };
    let Ok(rows) = stmt.query_map([], |r| r.get::<_, String>(1)) else {
        return false;
    };
    rows.flatten()
        .any(|col| col.eq_ignore_ascii_case(column_name))
}

/// Runs `PRAGMA integrity_check` and returns `Ok(true)` only when SQLite reports `"ok"`.
pub fn check_sqlite_integrity(conn: &Connection) -> Result<bool> {
    let verdict: String = conn.query_row("PRAGMA integrity_check", [], |r| r.get(0))?;
    Ok(verdict.eq_ignore_ascii_case("ok"))
}

/// Returns true if an existing database still has unapplied required migrations (versions 1..=4)
/// or missing baseline compatibility columns that `run_pending_schema_migrations` will modify.
pub fn has_pending_required_migrations(conn: &Connection) -> bool {
    let has_migrations_table: bool = conn
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type='table' AND name='schema_migrations')",
            [],
            |r| r.get::<_, i64>(0),
        )
        .map(|v| v != 0)
        .unwrap_or(false);
    if !has_migrations_table {
        return true;
    }
    let applied_count: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM schema_migrations WHERE version IN (1, 2, 3, 4)",
            [],
            |r| r.get(0),
        )
        .unwrap_or(0);
    if applied_count < 4 {
        return true;
    }
    if let Ok(existing_stamps) = table_column_name_set(conn, "stamps")
        && !existing_stamps.is_empty()
    {
        for (col, _) in &CANONICAL_STAMPS_COLUMNS[1..] {
            if !existing_stamps.contains(*col) {
                return true;
            }
        }
    }
    if let Ok(existing_colnect) = table_column_name_set(conn, "colnect_stamps")
        && !existing_colnect.is_empty()
    {
        for (col, _) in &COLNECT_STAMPS_MIGRATION_COLUMNS {
            if !existing_colnect.contains(*col) {
                return true;
            }
        }
    }
    false
}
