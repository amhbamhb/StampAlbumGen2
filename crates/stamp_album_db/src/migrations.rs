use log::debug;
use regex::Regex;
use rusqlite::{Connection, Result, params};
use std::sync::LazyLock;

static META_DESIGN_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)design:\s*(.+)").expect("valid static design regex"));
static META_ENGRAVING_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)engraving:\s*(.+)").expect("valid static engraving regex"));
static META_PERFORATION_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)perforation:\s*([0-9]+)").expect("valid static perforation regex")
});
static META_WATERMARK_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)watermark:\s*(.+)").expect("valid static watermark regex"));

pub fn init_db(db_path: &str) -> Result<Connection> {
    if let Some(parent) = std::path::Path::new(db_path).parent()
        && !parent.as_os_str().is_empty()
        && !parent.exists()
    {
        let _ = std::fs::create_dir_all(parent);
    }
    let conn = Connection::open(db_path)?;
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
            image_width_px INTEGER,
            image_height_px INTEGER,
            watermark TEXT,
            design TEXT,
            engraving TEXT,
            perforation TEXT,
            context TEXT,
            uniq_key TEXT
        )",
        [],
    )?;
    Ok(conn)
}

// Stubs for heavy migrations; keep compatibility but avoid depending on main crate internals
pub fn migrate_stamps_table(conn: &Connection) -> Result<()> {
    debug!("Running migrate_stamps_table");
    // Check existing columns
    let mut stmt = conn.prepare("PRAGMA table_info('stamps')")?;
    let cols = stmt.query_map([], |row| row.get::<_, String>(1))?;
    let mut existing: Vec<String> = Vec::new();
    for c in cols {
        existing.push(c?);
    }

    conn.execute_batch("BEGIN IMMEDIATE;")?;
    if !existing.iter().any(|c| c == "image_width_px") {
        debug!("Adding column image_width_px");
        conn.execute("ALTER TABLE stamps ADD COLUMN image_width_px INTEGER;", [])?;
    }
    if !existing.iter().any(|c| c == "image_height_px") {
        debug!("Adding column image_height_px");
        conn.execute("ALTER TABLE stamps ADD COLUMN image_height_px INTEGER;", [])?;
    }
    conn.execute_batch("COMMIT;")?;
    debug!("migrate_stamps_table complete");
    Ok(())
}

pub fn migrate_fix_block_metadata(conn: &Connection) -> Result<()> {
    debug!("Starting migration: fix block metadata and normalize currency (db crate)");
    conn.execute_batch("BEGIN IMMEDIATE;")?;

    // Local extractor that looks for lines like "Design: ...", "Engraving: ...", "Perforation: ..."
    fn extract_block_metadata_local(details: &[String]) -> (String, String, String, String) {
        let combined = details.join("\n");
        let mut design = String::new();
        let mut engraving = String::new();
        let mut perforation = String::new();
        let mut watermark = String::new();

        if let Some(cap) = META_DESIGN_RE.captures(&combined)
            && let Some(m) = cap.get(1)
        {
            design = m.as_str().trim().to_string();
        }
        if let Some(cap) = META_ENGRAVING_RE.captures(&combined)
            && let Some(m) = cap.get(1)
        {
            engraving = m.as_str().trim().to_string();
        }
        if let Some(cap) = META_PERFORATION_RE.captures(&combined)
            && let Some(m) = cap.get(1)
        {
            perforation = m.as_str().trim().to_string();
        }
        if let Some(cap) = META_WATERMARK_RE.captures(&combined)
            && let Some(m) = cap.get(1)
        {
            watermark = m.as_str().trim().to_string();
        }

        (watermark, design, engraving, perforation)
    }

    fn normalize_currency_token_inner(s: &str) -> String {
        let t = s.trim();
        if t.is_empty() {
            return String::new();
        }
        let low = t.to_lowercase();
        if low == "sell"
            || low == "usd"
            || low == "$"
            || low == "us$"
            || low.contains("usd")
            || low.contains("us$")
        {
            return "USD".to_string();
        }
        if low == "eur" || low.contains("€") {
            return "EUR".to_string();
        }
        if low == "gbp" || low.contains("£") {
            return "GBP".to_string();
        }
        t.to_uppercase()
    }

    // Scan rows and find suspects
    let mut stmt =
        conn.prepare("SELECT id, design, engraving, perforation, context, currency FROM stamps")?;
    let mut rows = stmt.query([])?;
    let mut updates: Vec<(i64, String, String, String, String, String)> = Vec::new();
    while let Ok(Some(r)) = rows.next() {
        let id: i64 = r.get(0)?;
        let design: String = r.get::<_, Option<String>>(1)?.unwrap_or_default();
        let engraving: String = r.get::<_, Option<String>>(2)?.unwrap_or_default();
        let perforation: String = r.get::<_, Option<String>>(3)?.unwrap_or_default();
        let context: String = r.get::<_, Option<String>>(4)?.unwrap_or_default();
        let currency: String = r.get::<_, Option<String>>(5)?.unwrap_or_default();

        let suspect = |s: &str| {
            let low = s.to_lowercase();
            low.contains("design:")
                || low.contains("engraving:")
                || low.contains("perforation:")
                || s.contains('\n')
                || s.contains('\r')
        };
        if suspect(&design) || suspect(&engraving) || suspect(&perforation) {
            let mut details: Vec<String> = Vec::new();
            if !context.trim().is_empty() {
                details.push(context.clone());
            }
            if !design.trim().is_empty() {
                details.push(design.clone());
            }
            if !engraving.trim().is_empty() {
                details.push(engraving.clone());
            }
            if !perforation.trim().is_empty() {
                details.push(perforation.clone());
            }
            let (wm_new, design_new, engr_new, perf_new) = extract_block_metadata_local(&details);
            let currency_new = normalize_currency_token_inner(&currency);
            updates.push((id, wm_new, design_new, engr_new, perf_new, currency_new));
        }
    }

    let mut updated_count: i64 = 0;
    for (id, _, _, _, _, _) in updates.iter() {
        let id = *id;
        let row: (String, String, String, String, String) = conn.query_row(
            "SELECT watermark, design, engraving, perforation, currency FROM stamps WHERE id = ?1",
            params![id],
            |r| {
                Ok((
                    r.get::<_, Option<String>>(0)?.unwrap_or_default(),
                    r.get::<_, Option<String>>(1)?.unwrap_or_default(),
                    r.get::<_, Option<String>>(2)?.unwrap_or_default(),
                    r.get::<_, Option<String>>(3)?.unwrap_or_default(),
                    r.get::<_, Option<String>>(4)?.unwrap_or_default(),
                ))
            },
        )?;
        let combined = vec![row.0.clone(), row.1.clone(), row.2.clone(), row.3.clone()];
        let (wm_new, design_new, engr_new, perf_new) = extract_block_metadata_local(&combined);
        let currency_new = normalize_currency_token_inner(&row.4);

        let mut set_clauses: Vec<String> = Vec::new();
        let mut values: Vec<Box<dyn rusqlite::ToSql>> = Vec::new();
        if !wm_new.is_empty() {
            set_clauses.push("watermark = ?".to_string());
            values.push(Box::new(wm_new));
        }
        if !design_new.is_empty() {
            set_clauses.push("design = ?".to_string());
            values.push(Box::new(design_new));
        }
        if !engr_new.is_empty() {
            set_clauses.push("engraving = ?".to_string());
            values.push(Box::new(engr_new));
        }
        if !perf_new.is_empty() {
            set_clauses.push("perforation = ?".to_string());
            values.push(Box::new(perf_new));
        }
        if !currency_new.is_empty() {
            set_clauses.push("currency = ?".to_string());
            values.push(Box::new(currency_new));
        }

        if !set_clauses.is_empty() {
            let sql = format!("UPDATE stamps SET {} WHERE id = ?", set_clauses.join(", "));
            values.push(Box::new(id.to_string()));
            let refs: Vec<&dyn rusqlite::ToSql> = values
                .iter()
                .map(|b| &**b as &dyn rusqlite::ToSql)
                .collect();
            if let Ok(rows) = conn.execute(&sql, rusqlite::params_from_iter(refs)) {
                updated_count += rows as i64;
            }
        }
    }

    conn.execute_batch("COMMIT;")?;
    debug!(
        "Completed migration: fix block metadata; updated {} rows",
        updated_count
    );
    Ok(())
}
