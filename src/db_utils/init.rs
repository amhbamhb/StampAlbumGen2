//! Database initialization utilities.
//!
//! This module contains functions for initializing and setting up the database.

use log::{debug, error};
use rusqlite::{Connection, Result};

/// Initialize the database connection and ensure the stamps table exists.
///
/// This function creates the database file if it doesn't exist, ensures the
/// parent directory exists, creates the stamps table with the proper schema,
/// and runs any necessary migrations.
pub fn init_db(db_path: &str) -> Result<Connection> {
    // Ensure parent directory for the database exists so SQLite can create the file
    if let Some(parent) = std::path::Path::new(db_path).parent()
        && !parent.as_os_str().is_empty()
        && let Err(e) = std::fs::create_dir_all(parent)
    {
        error!(
            "Failed to create parent directory for DB {}: {}",
            parent.display(),
            e
        );
        // Continue and attempt to open the DB - the original behaviour was to fail here;
        // returning the error from Connection::open will surface the problem to callers.
    }
    let existed_non_empty = std::fs::metadata(db_path)
        .map(|md| md.len() > 0)
        .unwrap_or(false);
    let conn = Connection::open(db_path)?;
    // Log the path opened and some filesystem metadata to help debug DB path mismatches
    let canonical =
        std::fs::canonicalize(db_path).unwrap_or_else(|_| std::path::PathBuf::from(db_path));
    debug!(
        "Opened database at {} (canonical: {})",
        db_path,
        canonical.display()
    );
    match std::fs::metadata(&canonical) {
        Ok(md) => debug!(
            "Database file exists. size={} bytes, readonly={}",
            md.len(),
            md.permissions().readonly()
        ),
        Err(_) => debug!("Database file does not exist yet: {}", canonical.display()),
    }

    // Check required migrations and capture a verified safety backup BEFORE executing
    // any CREATE TABLE / CREATE INDEX statements so a failed backup never leaves an
    // existing database partially modified.
    let needs_required_migration =
        existed_non_empty && crate::db_utils::migrations::has_pending_required_migrations(&conn);
    let safety_backup = if needs_required_migration {
        match crate::db_utils::migrations::create_timestamped_db_backup(
            &conn,
            std::path::Path::new(db_path),
        ) {
            Ok(bp) => Some(bp),
            Err(e) => {
                let msg = format!(
                    "Aborting database initialization: could not create required pre-migration safety backup for {}: {}",
                    db_path, e
                );
                error!("{}", msg);
                return Err(rusqlite::Error::ToSqlConversionFailure(Box::new(
                    std::io::Error::other(msg),
                )));
            }
        }
    } else {
        None
    };

    if let Err(init_err) = apply_schema_and_migrations(&conn, !existed_non_empty) {
        error!(
            "Database schema/migration failed for {}: {}",
            db_path, init_err
        );
        if let Some(ref bp) = safety_backup {
            drop(conn);
            if let Err(restore_err) = crate::db_utils::migrations::restore_db_from_backup(
                std::path::Path::new(db_path),
                bp,
            ) {
                error!(
                    "Auto-restore from backup {} failed: {}",
                    bp.display(),
                    restore_err
                );
            }
        }
        return Err(init_err);
    }
    debug!("Database schema ensured via numbered migrations.");

    Ok(conn)
}

fn apply_schema_and_migrations(conn: &Connection, is_new_db: bool) -> Result<()> {
    // Always create the table first
    conn.execute(
        "CREATE TABLE IF NOT EXISTS stamps (
            id INTEGER PRIMARY KEY,
            country TEXT,
            series TEXT,
            year INTEGER,
            month TEXT,
            month_num INTEGER,
            day TEXT,
            sg_number TEXT,
            catalog_code TEXT DEFAULT '',
            type TEXT,
            denomination TEXT,
            color TEXT,
            description TEXT,
            stamps_issued TEXT,
            mint_condition TEXT,
            unused TEXT,
            used TEXT,
            letter_fdc TEXT,
            currency TEXT,
            image_path TEXT,
            remote_image_url TEXT,
            original_image_url TEXT,
            stampworld_image_url TEXT,
            colnect_page_url TEXT,
            colnect_image_url TEXT,
            colnect_id TEXT,
            colnect_name TEXT,
            colnect_catalog_codes TEXT,
            colnect_country TEXT,
            colnect_width TEXT,
            colnect_height TEXT,
            colnect_format TEXT,
            colnect_emission TEXT,
            colnect_printing TEXT,
            colnect_paper TEXT,
            colnect_gum TEXT,
            colnect_ord_mi TEXT,
            colnect_ord_sn TEXT,
            colnect_ord_yt TEXT,
            colnect_ord_sg TEXT,
            colnect_expiry_date TEXT,
            colnect_print_run TEXT,
            colnect_face_value TEXT,
            colnect_currency TEXT,
            colnect_colors TEXT,
            colnect_parent_item TEXT,
            colnect_variant TEXT,
            colnect_overprint_variant TEXT,
            colnect_score TEXT,
            colnect_accuracy TEXT,
            colnect_list TEXT,
            colnect_quantity TEXT,
            colnect_condition TEXT,
            colnect_public_note TEXT,
            colnect_private_note TEXT,
            image_width_px INTEGER,
            image_height_px INTEGER,
            watermark TEXT,
            design TEXT,
            engraving TEXT,
            perforation TEXT,
            context TEXT,
            uniq_key TEXT DEFAULT '',
            issue_location TEXT DEFAULT '',
            quantity_printed TEXT DEFAULT '' ,
            native_style_json TEXT DEFAULT ''
        )",
        [],
    )?;

    // Composite and year indexes accelerate series/year filtering and per-stamp lookups
    conn.execute(
        "CREATE INDEX IF NOT EXISTS idx_stamps_series_year_sg ON stamps (series, year, sg_number)",
        [],
    )?;
    conn.execute(
        "CREATE INDEX IF NOT EXISTS idx_stamps_year ON stamps (year)",
        [],
    )?;

    // Create colnect_stamps table
    conn.execute(
        "CREATE TABLE IF NOT EXISTS colnect_stamps (
            id INTEGER PRIMARY KEY,
            sg_number TEXT,
            colnect_id TEXT UNIQUE,
            name TEXT,
            catalog_codes TEXT,
            country TEXT,
            width TEXT,
            height TEXT,
            watermark TEXT,
            format TEXT,
            emission TEXT,
            perforation TEXT,
            printing TEXT,
            paper TEXT,
            gum TEXT,
            ord_mi TEXT,
            ord_sn TEXT,
            ord_yt TEXT,
            ord_sg TEXT,
            themes TEXT,
            colnect_link TEXT,
            description TEXT,
            issued_on TEXT,
            expiry_date TEXT,
            print_run TEXT,
            face_value TEXT,
            currency TEXT,
            colors TEXT,
            designers TEXT,
            printers TEXT,
            series TEXT,
            parent_item TEXT,
            variant TEXT,
            overprint_variant TEXT,
            score TEXT,
            accuracy TEXT,
            list TEXT,
            quantity TEXT,
            condition TEXT,
            public_note TEXT,
            private_note TEXT,
            is_deleted INTEGER DEFAULT 0,
            deleted_at TEXT DEFAULT '',
            is_processed INTEGER DEFAULT 0,
            image_path TEXT DEFAULT ''
        )",
        [],
    )?;

    // Create index on sg_number for faster joins
    conn.execute(
        "CREATE INDEX IF NOT EXISTS idx_colnect_stamps_sg_number ON colnect_stamps (sg_number)",
        [],
    )?;

    // Create colnect_catalog_codes table for storing individual catalog codes
    conn.execute(
        "CREATE TABLE IF NOT EXISTS colnect_catalog_codes (
            id INTEGER PRIMARY KEY,
            colnect_id TEXT,
            catalog_type TEXT,
            code TEXT,
            UNIQUE(colnect_id, catalog_type)
        )",
        [],
    )?;

    // Create index on colnect_id for faster lookups
    conn.execute(
        "CREATE INDEX IF NOT EXISTS idx_colnect_catalog_codes_colnect_id ON colnect_catalog_codes (colnect_id)",
        [],
    )?;

    // Create us1847_series table
    conn.execute(
        "CREATE TABLE IF NOT EXISTS us1847_series (
            id INTEGER PRIMARY KEY,
            series_name TEXT,
            series_url TEXT UNIQUE,
            description TEXT,
            president TEXT,
            postmaster_general TEXT,
            domestic_letter_rate TEXT,
            postcard_rate TEXT,
            airmail_rate TEXT,
            printing_info TEXT,
            tagging_info TEXT,
            size_info TEXT,
            design_size_portrait TEXT,
            design_size_landscape TEXT
        )",
        [],
    )?;

    // Create us1847_stamps table
    conn.execute(
        "CREATE TABLE IF NOT EXISTS us1847_stamps (
            id INTEGER PRIMARY KEY,
            series_id INTEGER,
            scott_number TEXT,
            denomination TEXT,
            name TEXT,
            color TEXT,
            place_issued TEXT,
            issue_date TEXT,
            quantity_issued TEXT,
            designer TEXT,
            vignette TEXT,
            frame TEXT,
            lettering TEXT,
            engraver TEXT,
            image_url TEXT,
            printer TEXT,
            perforation TEXT,
            printing_details TEXT,
            tagging TEXT,
            collectible_varieties TEXT,
            usage TEXT,
            description TEXT,
            stamp_type TEXT,
            design_size TEXT,
            FOREIGN KEY(series_id) REFERENCES us1847_series(id),
            UNIQUE(scott_number)
        )",
        [],
    )?;

    // Create us1847_variations table (keeping for future use with varieties)
    conn.execute(
        "CREATE TABLE IF NOT EXISTS us1847_variations (
            id INTEGER PRIMARY KEY,
            stamp_id INTEGER,
            variation_type TEXT,
            description TEXT,
            FOREIGN KEY(stamp_id) REFERENCES us1847_stamps(id)
        )",
        [],
    )?;

    if is_new_db {
        conn.execute_batch(crate::db_utils::text_blocks::CREATE_ALBUM_TEXT_BLOCKS_SQL)?;
    }

    crate::db_utils::migrations::ensure_schema_migrations_table(conn)?;
    crate::db_utils::migrations::run_pending_schema_migrations(conn)?;
    Ok(())
}
