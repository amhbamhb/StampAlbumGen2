//! Database migration utilities.
//!
//! This module contains functions for migrating database schemas and data.

use log::{debug, error, info, warn};
use rusqlite::{Connection, Result, params};
use std::collections::HashSet;
use std::path::{Path, PathBuf};

const LATEST_SCHEMA_VERSION: i64 = 4;

// Type alias for a migration entry: (version, name, function)
type MigrationEntry = (i64, &'static str, fn(&Connection) -> Result<()>);

const CANONICAL_STAMPS_COLUMNS: [(&str, &str); 65] = [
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
const OPTIONAL_STAMPS_COLUMNS: [(&str, &str); 1] = [("native_style_json", "TEXT DEFAULT ''")];

const COLNECT_STAMPS_MIGRATION_COLUMNS: [(&str, &str); 41] = [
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

fn ensure_columns(conn: &Connection, table_name: &str, columns: &[(&str, &str)]) -> Result<()> {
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
    }

    conn.execute(
        "CREATE INDEX IF NOT EXISTS idx_colnect_stamps_sg_number ON colnect_stamps (sg_number)",
        [],
    )?;

    Ok(())
}

/// Robust migration helper: recreate `stamps` table with canonical schema while preserving data.
pub fn migrate_stamps_table(conn: &Connection) -> Result<()> {
    debug!("Starting stamps table migration");
    // We'll execute statements inside an explicit BEGIN/COMMIT to avoid needing
    // a mutable transaction object borrowed from `conn`.
    conn.execute_batch("BEGIN IMMEDIATE;")?;

    // Desired final schema columns and types (same as earlier, plus uniq_key)
    // include image_width_px and image_height_px so the canonical schema contains them
    let mut desired_cols: Vec<String> = CANONICAL_STAMPS_COLUMNS
        .iter()
        .map(|(name, definition)| format!("{} {}", name, definition))
        .collect();

    // Also keep a simple list of desired column NAMES for matching existing columns.
    let mut desired_col_names: Vec<&str> = CANONICAL_STAMPS_COLUMNS
        .iter()
        .map(|(name, _)| *name)
        .collect();

    for (opt_name, opt_def) in OPTIONAL_STAMPS_COLUMNS {
        if table_has_column(conn, "stamps", opt_name) {
            desired_cols.push(format!("{} {}", opt_name, opt_def));
            desired_col_names.push(opt_name);
        }
    }

    // Create new table
    let create_sql = format!(
        "CREATE TABLE IF NOT EXISTS stamps_new ({})",
        desired_cols.join(",")
    );
    conn.execute(&create_sql, [])?;

    // Get existing columns from old table
    let mut stmt = conn.prepare("PRAGMA table_info(stamps)")?;
    let mut rows = stmt.query([])?;
    let mut existing_cols: Vec<String> = Vec::new();
    while let Ok(Some(r)) = rows.next() {
        let name: String = r.get(1)?;
        existing_cols.push(name);
    }
    debug!("Existing stamps columns: {:?}", existing_cols);
    // Determine which columns we can copy
    // Determine which columns exist in both the old table and our desired schema
    let common_cols: Vec<String> = existing_cols
        .iter()
        .filter(|c| desired_col_names.contains(&c.as_str()))
        .cloned()
        .collect();
    // always include id if present and available
    let copy_cols = if existing_cols.contains(&"id".to_string()) {
        // ensure id is first
        let mut v = vec!["id".to_string()];
        for col in &common_cols {
            if col != "id" {
                v.push(col.clone());
            }
        }
        v
    } else {
        common_cols.clone()
    };
    debug!("Copying columns into stamps_new: {:?}", copy_cols);

    // Determine how many rows exist in the original stamps table before attempting copy.
    // If the original table is empty, it's safe to continue the migration even if
    // the copy produces 0 rows (there was nothing to copy).
    let original_count: i64 = conn.query_row("SELECT COUNT(*) FROM stamps", [], |r| r.get(0))?;

    if !copy_cols.is_empty() {
        let cols_list = copy_cols.join(",");
        let insert_sql = format!(
            "INSERT INTO stamps_new ({0}) SELECT {0} FROM stamps",
            cols_list
        );
        conn.execute(&insert_sql, [])?;
        debug!("Data copied into stamps_new");
    }

    // Safety check: if stamps_new is empty after the copy, abort the migration
    // to avoid accidentally dropping the live `stamps` table and losing data.
    let new_count: i64 = conn.query_row("SELECT COUNT(*) FROM stamps_new", [], |r| r.get(0))?;
    if new_count == 0 && original_count > 0 {
        // If stamps_new ended up empty but the original table actually had rows,
        // abort to avoid data loss. If the original was empty, proceed.
        error!(
            "Migration aborted: stamps_new contains 0 rows after attempted copy. Rolling back to avoid data loss."
        );
        // Roll back the explicit transaction we started earlier and return an error
        let _ = conn.execute_batch("ROLLBACK;");
        return Err(rusqlite::Error::InvalidQuery);
    }

    // For rows where uniq_key is null/empty, backfill it
    conn.execute("UPDATE stamps_new SET uniq_key = lower(coalesce(country,'')) || '|' || coalesce(series,'') || '|' || coalesce(sg_number,'') WHERE uniq_key IS NULL OR uniq_key = ''", [])?;

    // Check for duplicates on uniq_key
    let dup_groups: i64 = conn.query_row("SELECT COUNT(*) FROM (SELECT uniq_key FROM stamps_new GROUP BY uniq_key HAVING COUNT(*) > 1)", [], |r| r.get(0))?;
    if dup_groups == 0 {
        conn.execute(
            "CREATE UNIQUE INDEX IF NOT EXISTS stamps_unique_uniq_key ON stamps_new(uniq_key)",
            [],
        )?;
        debug!("Created UNIQUE index on stamps_new.uniq_key");
    } else {
        error!(
            "Migration found {} duplicate uniq_key groups. UNIQUE index not created.",
            dup_groups
        );
    }

    // Drop old table and rename
    conn.execute("DROP TABLE IF EXISTS stamps", [])?;
    conn.execute("ALTER TABLE stamps_new RENAME TO stamps", [])?;

    conn.execute_batch("COMMIT;")?;
    debug!("Stamps table migration completed successfully");
    Ok(())
}

/// Migration to fix rows where block metadata (design/engraving/perforation)
/// were stored as concatenated block text. This function heuristically
/// detects suspect rows, parses their `context` / combined text using the
/// collector helper `extract_block_metadata`, normalizes currency tokens and
/// updates only the missing or obviously-wrong columns. It's safe to run
/// multiple times and uses a transaction.
pub fn migrate_fix_block_metadata(conn: &Connection) -> Result<()> {
    debug!("Starting migration: fix block metadata and normalize currency");
    conn.execute_batch("BEGIN IMMEDIATE;")?;

    // Small helper: normalize currency tokens similarly to the collector
    // Return Some(normalized_currency) for recognized currency-like tokens,
    // otherwise return None. Previously this helper returned the uppercased
    // input for unrecognized tokens which caused nearly every non-empty
    // block line to be misclassified as a currency because the returned
    // string differed from the original. Using Option prevents that.
    fn normalize_currency_token_inner(s: &str) -> Option<String> {
        let t = s.trim();
        if t.is_empty() {
            return None;
        }
        let low = t.to_lowercase();
        if low == "sell"
            || low == "usd"
            || low == "$"
            || low == "us$"
            || low.contains("usd")
            || low.contains("us$")
            || low.contains("dollar")
            || low.contains("cent")
        {
            Some("USD".to_string())
        } else if low == "gbp"
            || low == "£"
            || low == "pound"
            || low.contains("pound")
            || low.contains("gbp")
        {
            Some("GBP".to_string())
        } else if low == "eur"
            || low == "€"
            || low == "euro"
            || low.contains("euro")
            || low.contains("eur")
        {
            Some("EUR".to_string())
        } else {
            None
        }
    }

    // Process rows where block metadata may be embedded. We select rows where
    // either the `context` is non-empty (collector often stored blocks there)
    // or any of the design/engraving/perforation columns look like they
    // contain a labelled block (contain a ':' character). This covers cases
    // where earlier collectors accidentally wrote the whole block into one
    // column (e.g. "Design: X\nEngraving: Y\nPerforation: Z").
    let mut stmt = conn.prepare(
        "SELECT id, context, design, engraving, perforation, currency FROM stamps WHERE (context != '' AND context IS NOT NULL) OR (design LIKE '%:%') OR (engraving LIKE '%:%') OR (perforation LIKE '%:%')"
    )?;
    let mut rows = stmt.query([])?;
    let mut updates = 0;
    while let Ok(Some(row)) = rows.next() {
        let id: i64 = row.get(0)?;
        let context: String = row.get(1)?;
        let existing_design: String = row.get(2)?;
        let existing_engraving: String = row.get(3)?;
        let existing_perforation: String = row.get(4)?;
        let existing_currency: String = row.get(5)?;

        // Consolidate potential sources of the block text. Prefer `context`
        // when available because it's the canonical place collectors stored
        // block text, but also include the other fields in case the block was
        // accidentally stored there.
        let mut combined = String::new();
        if !context.trim().is_empty() {
            combined.push_str(&context);
        }
        if !existing_design.trim().is_empty() {
            if !combined.is_empty() {
                combined.push('|');
            }
            combined.push_str(&existing_design);
        }
        if !existing_engraving.trim().is_empty() {
            if !combined.is_empty() {
                combined.push('|');
            }
            combined.push_str(&existing_engraving);
        }
        if !existing_perforation.trim().is_empty() {
            if !combined.is_empty() {
                combined.push('|');
            }
            combined.push_str(&existing_perforation);
        }

        // Split the combined block on pipe and newlines so each labelled line
        // becomes an individual part we can classify. Collect into owned
        // Strings to avoid borrowing from a temporary created by `replace`.
        let parts: Vec<String> = combined
            .replace('\r', "")
            .split(&['|', '\n'][..])
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .collect();
        let mut design = String::new();
        let mut engraving = String::new();
        let mut perforation = String::new();
        let mut currency = String::new();

        for part in parts.iter() {
            let p = part.as_str().trim();
            if p.is_empty() {
                continue;
            }
            // Check if it looks like currency
            // Only treat the part as a currency when the helper recognizes it
            // as a known currency token (e.g. "sell" -> "USD"). This avoids
            // misclassifying generic labelled lines like "Design: X" as
            // currency due to case-normalization differences.
            if let Some(norm_curr) = normalize_currency_token_inner(p) {
                currency = norm_curr;
                continue;
            }
            // Check for perforation patterns
            if p.to_lowercase().contains("perf")
                || p.contains("×")
                || p.chars()
                    .all(|c| c.is_numeric() || c == '×' || c == '.' || c == ' ')
            {
                if perforation.is_empty() {
                    // If the part contains a colon like "Perforation: 12" prefer
                    // the RHS after the colon.
                    if let Some(idx) = p.find(':') {
                        perforation = p[idx + 1..].trim().to_string();
                    } else {
                        perforation = p.to_string();
                    }
                }
                continue;
            }
            // Check for engraving patterns
            if p.to_lowercase().contains("eng")
                || p.to_lowercase().contains("litho")
                || p.to_lowercase().contains("recess")
            {
                if engraving.is_empty() {
                    if let Some(idx) = p.find(':') {
                        engraving = p[idx + 1..].trim().to_string();
                    } else {
                        engraving = p.to_string();
                    }
                }
                continue;
            }
            // Assume it's design if we haven't categorized it
            if design.is_empty() {
                if let Some(idx) = p.find(':') {
                    design = p[idx + 1..].trim().to_string();
                } else {
                    design = p.to_string();
                }
            }
        }

        // Decide whether to replace fields. We will replace design/engraving/
        // perforation when the existing value looks like a concatenated block
        // (contains ':' or newlines) or is empty. For currency, normalize even
        // if a token was present (e.g. "Sell" -> "USD").
        let replace_design = (!design.is_empty())
            && (existing_design.is_empty()
                || existing_design.contains(':')
                || existing_design.contains('\n')
                || existing_design.trim() == context.trim());
        let replace_engraving = (!engraving.is_empty())
            && (existing_engraving.is_empty()
                || existing_engraving.contains(':')
                || existing_engraving.contains('\n')
                || existing_engraving.trim() == context.trim());
        let replace_perforation = (!perforation.is_empty())
            && (existing_perforation.is_empty()
                || existing_perforation.contains(':')
                || existing_perforation.contains('\n')
                || existing_perforation.trim() == context.trim());

        // For currency: prefer an explicitly-extracted token from the block parts
        // if available; otherwise, attempt to normalize an existing currency
        // value (e.g. "Sell" -> "USD"). If neither yields a recognized token
        // preserve the existing value.
        let new_currency = if !currency.is_empty() {
            currency.clone()
        } else if let Some(norm) = normalize_currency_token_inner(&existing_currency) {
            norm
        } else {
            existing_currency.clone()
        };

        let replace_currency = new_currency.to_lowercase() != existing_currency.to_lowercase();

        let new_design = if replace_design {
            design
        } else {
            existing_design
        };
        let new_engraving = if replace_engraving {
            engraving
        } else {
            existing_engraving
        };
        let new_perforation = if replace_perforation {
            perforation
        } else {
            existing_perforation
        };

        if replace_design || replace_engraving || replace_perforation || replace_currency {
            conn.execute(
                "UPDATE stamps SET design = ?, engraving = ?, perforation = ?, currency = ? WHERE id = ?",
                params![new_design, new_engraving, new_perforation, new_currency, id],
            )?;
            updates += 1;
        }
    }

    conn.execute_batch("COMMIT;")?;
    debug!(
        "Migration completed: updated {} rows with block metadata",
        updates
    );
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

/// Creates a verified, self-contained timestamped SQLite backup right next to `db_path`
/// (`<filename>.bak.<YYYYMMDDHHMMSS>`). Uses SQLite `VACUUM INTO` so it works safely on
/// active connections across Windows and Linux without locking or partial WAL files.
pub fn create_timestamped_db_backup(
    conn: &Connection,
    db_path: &Path,
) -> std::result::Result<PathBuf, String> {
    let parent = db_path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    let file_name = db_path
        .file_name()
        .and_then(|s| s.to_str())
        .ok_or_else(|| format!("Invalid database filename: {}", db_path.display()))?;
    let ts = crate::time_utils::formatted_now("%Y%m%d%H%M%S");
    let mut backup_path = parent.join(format!("{file_name}.bak.{ts}"));
    let mut suffix = 1usize;
    while backup_path.exists() {
        backup_path = parent.join(format!("{file_name}.bak.{ts}_{suffix}"));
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

fn apply_optional_db_upgrades_inner(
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
            }
        }

        if let Some(hook) = inject_failure_hook {
            hook(conn)?;
        }

        // Verify row count, column presence, and integrity BEFORE committing
        let count_after: i64 = conn
            .query_row("SELECT COUNT(*) FROM stamps", [], |r| r.get(0))
            .map_err(|e| format!("Failed verifying stamp count after upgrade: {}", e))?;
        if count_after != stamp_count_before {
            return Err(format!(
                "Safety check failed: stamp count changed from {} to {}",
                stamp_count_before, count_after
            ));
        }
        if !table_has_column(conn, "stamps", "native_style_json") {
            return Err(
                "Safety check failed: native_style_json column not present after upgrade"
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

#[cfg(test)]
mod tests {
    use super::{ensure_schema_migrations_table, run_pending_schema_migrations};
    use rusqlite::Connection;

    fn column_names(conn: &Connection, table_name: &str) -> Vec<String> {
        let pragma = format!("PRAGMA table_info({})", table_name);
        let mut stmt = conn.prepare(&pragma).expect("prepare pragma");
        stmt.query_map([], |row| row.get::<_, String>(1))
            .expect("query table info")
            .collect::<std::result::Result<Vec<_>, _>>()
            .expect("collect columns")
    }

    #[test]
    fn run_pending_schema_migrations_adds_missing_columns_and_records_versions() {
        let conn = Connection::open_in_memory().expect("in-memory db");
        conn.execute(
            "CREATE TABLE stamps (
                id INTEGER PRIMARY KEY,
                country TEXT,
                series TEXT,
                year INTEGER,
                sg_number TEXT,
                image_path TEXT,
                stampworld_image_url TEXT
            )",
            [],
        )
        .expect("create legacy stamps");
        conn.execute(
            "CREATE TABLE colnect_stamps (
                id INTEGER PRIMARY KEY,
                sg_number TEXT,
                colnect_id TEXT UNIQUE
            )",
            [],
        )
        .expect("create legacy colnect_stamps");
        conn.execute("CREATE TABLE us1847_series (id INTEGER PRIMARY KEY)", [])
            .expect("create legacy us1847_series");
        conn.execute("CREATE TABLE us1847_stamps (id INTEGER PRIMARY KEY)", [])
            .expect("create legacy us1847_stamps");

        ensure_schema_migrations_table(&conn).expect("create schema migrations table");
        run_pending_schema_migrations(&conn).expect("run migrations");

        let versions: i64 = conn
            .query_row("SELECT COUNT(*) FROM schema_migrations", [], |row| {
                row.get(0)
            })
            .expect("count migrations");
        assert_eq!(versions, 4);

        let stamps_columns = column_names(&conn, "stamps");
        assert!(stamps_columns.iter().any(|name| name == "uniq_key"));
        assert!(stamps_columns.iter().any(|name| name == "issue_location"));
        assert!(stamps_columns.iter().any(|name| name == "quantity_printed"));

        let colnect_columns = column_names(&conn, "colnect_stamps");
        assert!(colnect_columns.iter().any(|name| name == "series"));
        assert!(colnect_columns.iter().any(|name| name == "is_processed"));

        let us1847_series_columns = column_names(&conn, "us1847_series");
        assert!(
            us1847_series_columns
                .iter()
                .any(|name| name == "design_size_portrait")
        );

        let us1847_stamp_columns = column_names(&conn, "us1847_stamps");
        assert!(us1847_stamp_columns.iter().any(|name| name == "color"));
    }

    #[test]
    fn run_pending_schema_migrations_rebuilds_unexpected_stamps_schema() {
        let conn = Connection::open_in_memory().expect("in-memory db");
        conn.execute(
            "CREATE TABLE stamps (
                id INTEGER PRIMARY KEY,
                country TEXT,
                series TEXT,
                year INTEGER,
                sg_number TEXT,
                odd_legacy_column TEXT
            )",
            [],
        )
        .expect("create divergent stamps");
        conn.execute(
            "CREATE TABLE colnect_stamps (
                id INTEGER PRIMARY KEY,
                sg_number TEXT,
                colnect_id TEXT UNIQUE
            )",
            [],
        )
        .expect("create legacy colnect_stamps");
        conn.execute("CREATE TABLE us1847_series (id INTEGER PRIMARY KEY)", [])
            .expect("create legacy us1847_series");
        conn.execute("CREATE TABLE us1847_stamps (id INTEGER PRIMARY KEY)", [])
            .expect("create legacy us1847_stamps");

        ensure_schema_migrations_table(&conn).expect("create schema migrations table");
        run_pending_schema_migrations(&conn).expect("run migrations");

        let stamps_columns = column_names(&conn, "stamps");
        assert!(
            !stamps_columns
                .iter()
                .any(|name| name == "odd_legacy_column")
        );
        assert!(stamps_columns.iter().any(|name| name == "quantity_printed"));
        assert!(stamps_columns.iter().any(|name| name == "uniq_key"));
    }

    #[test]
    fn run_pending_schema_migrations_repairs_preapplied_but_drifted_schema() {
        let conn = Connection::open_in_memory().expect("in-memory db");
        conn.execute(
            "CREATE TABLE stamps (
                id INTEGER PRIMARY KEY,
                country TEXT,
                series TEXT,
                year INTEGER,
                sg_number TEXT,
                image_path TEXT
            )",
            [],
        )
        .expect("create legacy stamps");
        conn.execute(
            "CREATE TABLE colnect_stamps (
                id INTEGER PRIMARY KEY,
                sg_number TEXT,
                colnect_id TEXT UNIQUE
            )",
            [],
        )
        .expect("create legacy colnect_stamps");
        conn.execute("CREATE TABLE us1847_series (id INTEGER PRIMARY KEY)", [])
            .expect("create legacy us1847_series");
        conn.execute("CREATE TABLE us1847_stamps (id INTEGER PRIMARY KEY)", [])
            .expect("create legacy us1847_stamps");

        ensure_schema_migrations_table(&conn).expect("create schema migrations table");
        conn.execute(
            "INSERT INTO schema_migrations(version, name) VALUES
                (1, 'stamps_schema_alignment'),
                (2, 'stamps_uniq_key_and_indexes'),
                (3, 'colnect_schema_alignment'),
                (4, 'us1847_compat_columns')",
            [],
        )
        .expect("seed schema versions");

        run_pending_schema_migrations(&conn).expect("run migrations with pre-applied versions");

        let stamps_columns = column_names(&conn, "stamps");
        assert!(stamps_columns.iter().any(|name| name == "catalog_code"));
        assert!(stamps_columns.iter().any(|name| name == "uniq_key"));

        let colnect_columns = column_names(&conn, "colnect_stamps");
        assert!(colnect_columns.iter().any(|name| name == "series"));

        let us1847_stamp_columns = column_names(&conn, "us1847_stamps");
        assert!(us1847_stamp_columns.iter().any(|name| name == "color"));
    }

    #[test]
    fn optional_db_upgrade_creates_verified_backup_and_preserves_all_stamps() {
        let dir = tempfile::tempdir().expect("tempdir");
        let db_file = dir.path().join("Canada.db");
        let db_str = db_file.to_string_lossy().to_string();

        let mut conn = Connection::open(&db_file).expect("open db");
        conn.execute_batch(
            "CREATE TABLE stamps (
                id INTEGER PRIMARY KEY,
                country TEXT,
                series TEXT,
                year INTEGER,
                sg_number TEXT
            );
            INSERT INTO stamps (country, series, year, sg_number) VALUES ('Canada', 'Centennial', 1967, '454');
            INSERT INTO stamps (country, series, year, sg_number) VALUES ('Canada', 'Centennial', 1967, '455');",
        )
        .expect("seed db");

        let before = super::inspect_db_upgrade_status(&conn, &db_str);
        assert!(before.needs_upgrade);
        assert_eq!(before.stamp_count, 2);
        assert_eq!(before.upgrades.len(), 1);
        assert!(before.upgrades[0].optional);
        // Inspection must remain strictly read-only
        assert!(!super::table_has_column(
            &conn,
            "stamps",
            "native_style_json"
        ));

        let outcome = super::apply_optional_db_upgrades_with_backup_and_restore(&mut conn, &db_str);
        assert!(outcome.ok, "upgrade should succeed: {}", outcome.message);
        assert!(!outcome.restored_from_backup);
        assert_eq!(outcome.stamp_count_before, 2);
        assert_eq!(outcome.stamp_count_after, 2);
        let bak_path = outcome.backup_path.expect("backup path created");
        assert!(std::path::Path::new(&bak_path).exists());
        assert!(super::table_has_column(
            &conn,
            "stamps",
            "native_style_json"
        ));

        // Backup file should preserve original pre-upgrade rows intact
        let bak_conn = Connection::open(&bak_path).expect("open backup");
        let bak_count: i64 = bak_conn
            .query_row("SELECT COUNT(*) FROM stamps", [], |r| r.get(0))
            .expect("backup row count");
        assert_eq!(bak_count, 2);
        assert!(!super::table_has_column(
            &bak_conn,
            "stamps",
            "native_style_json"
        ));

        // Second inspection reports up-to-date
        let after = super::inspect_db_upgrade_status(&conn, &db_str);
        assert!(!after.needs_upgrade);
    }

    #[test]
    fn optional_db_upgrade_auto_restores_from_backup_on_failure() {
        let dir = tempfile::tempdir().expect("tempdir");
        let db_file = dir.path().join("GreatBritain.db");
        let db_str = db_file.to_string_lossy().to_string();

        let mut conn = Connection::open(&db_file).expect("open db");
        conn.execute_batch(
            "CREATE TABLE stamps (
                id INTEGER PRIMARY KEY,
                country TEXT,
                series TEXT,
                year INTEGER,
                sg_number TEXT
            );
            INSERT INTO stamps (country, series, year, sg_number) VALUES ('Great Britain', 'Penny Black', 1840, '1');",
        )
        .expect("seed db");

        fn simulate_failure(_conn: &Connection) -> std::result::Result<(), String> {
            Err("simulated mid-upgrade disk/schema error".to_string())
        }

        let outcome =
            super::apply_optional_db_upgrades_inner(&mut conn, &db_str, Some(simulate_failure));
        assert!(!outcome.ok);
        assert!(outcome.restored_from_backup);
        assert!(outcome.backup_path.is_some());
        assert_eq!(outcome.stamp_count_before, 1);
        assert_eq!(outcome.stamp_count_after, 1);
        assert!(
            outcome
                .message
                .contains("automatically restored from backup")
        );

        // Database must be cleanly restored to its exact pre-upgrade state with zero data loss
        assert!(!super::table_has_column(
            &conn,
            "stamps",
            "native_style_json"
        ));
        assert!(super::check_sqlite_integrity(&conn).expect("integrity"));
        let sg: String = conn
            .query_row("SELECT sg_number FROM stamps WHERE id = 1", [], |r| {
                r.get(0)
            })
            .expect("restored row");
        assert_eq!(sg, "1");
    }
}
