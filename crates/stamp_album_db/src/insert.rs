use crate::models::StampInsert;
use log::error;
use regex::Regex;
use rusqlite::{Connection, OptionalExtension, Result, params};
use std::sync::LazyLock;
use uuid::Uuid;

static NON_NUMERIC_ISSUED_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"[^0-9\.,]").expect("valid static non-numeric issued regex"));

// The long-argument `insert_stamp` implementation has been consolidated
// into `insert_stamp_from_struct` to provide a single-struct API and avoid
// high-arity function signatures that trigger clippy warnings.

pub fn insert_stamp_from_struct(conn: &Connection, si: &StampInsert) -> Result<bool> {
    let country = si.country.as_str();
    let series = si.series.as_str();
    let year = si.year;
    let month = si.month.as_str();
    let _month_num = si.month_num.as_str();
    let day = si.day.as_str();
    let sg_number = si.sg_number.as_str();
    let type_ = si.type_.as_str();
    let denomination = si.denomination.as_str();
    let color = si.color.as_str();
    let description = si.description.as_str();
    let stamps_issued = si.stamps_issued.as_str();
    let mint_condition = si.mint_condition.as_str();
    let unused = si.unused.as_str();
    let used = si.used.as_str();
    let letter_fdc = si.letter_fdc.as_str();
    let currency = si.currency.as_str();
    let image_path = si.image_path.as_str();
    let remote_image_url = si.remote_image_url.as_str();
    let original_image_url = si.original_image_url.as_str();
    let watermark = si.watermark.as_str();
    let design = si.design.as_str();
    let engraving = si.engraving.as_str();
    let perforation = si.perforation.as_str();
    let context = si.context.as_str();

    let inferred_stampworld_image_url = if is_stampworld_image_url(remote_image_url) {
        remote_image_url.trim().to_string()
    } else {
        String::new()
    };

    let inferred_colnect_page_url = if is_colnect_page_url(remote_image_url) {
        remote_image_url.trim().to_string()
    } else if is_colnect_page_url(original_image_url) {
        original_image_url.trim().to_string()
    } else {
        String::new()
    };

    let inferred_colnect_image_url = if is_colnect_image_url(remote_image_url) {
        remote_image_url.trim().to_string()
    } else {
        String::new()
    };

    let inferred_catalog_code = if !inferred_stampworld_image_url.trim().is_empty() {
        "sw".to_string()
    } else {
        String::new()
    };

    // Generate a unique key for each match/import event
    let random_id = Uuid::new_v4().to_string();
    let uniq_key = format!(
        "{}|{}|{}|{}",
        country.to_lowercase(),
        series,
        sg_number,
        random_id
    );

    // Normalize stamps_issued
    let mut stamps_issued_normalized = stamps_issued.trim().to_string();
    if stamps_issued_normalized.starts_with('(') && stamps_issued_normalized.ends_with(')') {
        stamps_issued_normalized =
            stamps_issued_normalized[1..stamps_issued_normalized.len() - 1].to_string();
    }
    stamps_issued_normalized = NON_NUMERIC_ISSUED_RE
        .replace_all(&stamps_issued_normalized, "")
        .to_string();
    if stamps_issued_normalized.contains('.') && !stamps_issued_normalized.contains(',') {
        stamps_issued_normalized = stamps_issued_normalized.replace('.', ",");
    }

    // Lookup existing entry with encapsulated helper
    let existing = load_existing_stamp(
        conn,
        "country = ?1 AND series = ?2 AND sg_number = ?3",
        &[&country, &series, &sg_number],
    )?
    .or_else(|| {
        if inferred_stampworld_image_url.trim().is_empty() {
            None
        } else {
            load_existing_stamp(
                conn,
                "country = ?1 AND TRIM(COALESCE(stampworld_image_url, '')) = ?2",
                &[&country, &inferred_stampworld_image_url],
            )
            .ok()
            .flatten()
        }
    })
    .or_else(|| {
        if !is_real_image_candidate(image_path) {
            None
        } else {
            load_existing_stamp(
                conn,
                "country = ?1 AND TRIM(COALESCE(image_path, '')) = ?2",
                &[&country, &image_path],
            )
            .ok()
            .flatten()
        }
    });

    if let Some((
        existing_rowid,
        existing_image_path,
        existing_remote_url,
        existing_original_url,
        existing_description,
        existing_stamps_issued,
        existing_mint_condition,
        existing_unused,
        existing_used,
        existing_letter_fdc,
        existing_currency,
        existing_watermark,
        existing_design,
        existing_engraving,
        existing_perforation,
        existing_context,
        existing_catalog_code,
        existing_stampworld_image_url,
        existing_colnect_page_url,
        existing_colnect_image_url,
    )) = existing
    {
        if !inferred_stampworld_image_url.trim().is_empty()
            && let Err(e) = cleanup_stampworld_identity_duplicates(
                conn,
                existing_rowid,
                country,
                &inferred_stampworld_image_url,
            )
        {
            error!(
                "Failed duplicate StampWorld identity cleanup for rowid={} sw_img='{}': {}",
                existing_rowid, inferred_stampworld_image_url, e
            );
        }

        let mut update_needed = false;
        let mut update_sql = "UPDATE stamps SET ".to_string();
        let mut params_vec = Vec::new();

        macro_rules! add_update_if_missing {
            ($field:expr, $existing:expr, $new_val:expr) => {
                if $existing.trim().is_empty() && !$new_val.trim().is_empty() {
                    if update_needed {
                        update_sql.push_str(", ");
                    }
                    update_sql.push_str(&format!("{} = ?{}", $field, params_vec.len() + 1));
                    params_vec.push($new_val.to_string());
                    update_needed = true;
                }
            };
        }

        if is_real_image_candidate(image_path)
            && (existing_image_path.trim().is_empty()
                || is_placeholder_image_path(&existing_image_path))
        {
            if update_needed {
                update_sql.push_str(", ");
            }
            update_sql.push_str(&format!("image_path = ?{}", params_vec.len() + 1));
            params_vec.push(image_path.to_string());
            update_needed = true;
        }

        let existing_remote_is_colnect_page =
            existing_remote_url.contains("colnect.com/stamps/stamp/");
        if !remote_image_url.trim().is_empty()
            && (existing_remote_url.trim().is_empty() || existing_remote_is_colnect_page)
        {
            if update_needed {
                update_sql.push_str(", ");
            }
            update_sql.push_str(&format!("remote_image_url = ?{}", params_vec.len() + 1));
            params_vec.push(remote_image_url.to_string());
            update_needed = true;
        }

        add_update_if_missing!(
            "stampworld_image_url",
            &existing_stampworld_image_url,
            &inferred_stampworld_image_url
        );
        add_update_if_missing!(
            "catalog_code",
            &existing_catalog_code,
            &inferred_catalog_code
        );
        add_update_if_missing!(
            "colnect_page_url",
            &existing_colnect_page_url,
            &inferred_colnect_page_url
        );
        add_update_if_missing!(
            "colnect_image_url",
            &existing_colnect_image_url,
            &inferred_colnect_image_url
        );
        add_update_if_missing!(
            "original_image_url",
            &existing_original_url,
            original_image_url
        );
        add_update_if_missing!("description", &existing_description, description);
        add_update_if_missing!(
            "stamps_issued",
            &existing_stamps_issued,
            &stamps_issued_normalized
        );
        add_update_if_missing!("mint_condition", &existing_mint_condition, mint_condition);
        add_update_if_missing!("unused", &existing_unused, unused);
        add_update_if_missing!("used", &existing_used, used);
        add_update_if_missing!("letter_fdc", &existing_letter_fdc, letter_fdc);
        add_update_if_missing!("currency", &existing_currency, currency);
        add_update_if_missing!("watermark", &existing_watermark, watermark);
        add_update_if_missing!("design", &existing_design, design);
        add_update_if_missing!("engraving", &existing_engraving, engraving);
        add_update_if_missing!("perforation", &existing_perforation, perforation);
        add_update_if_missing!("context", &existing_context, context);

        if update_needed {
            update_sql.push_str(" WHERE rowid = ?");
            params_vec.push(existing_rowid.to_string());

            let mut update_stmt = conn.prepare(&update_sql)?;
            update_stmt.execute(rusqlite::params_from_iter(params_vec))?;
            return Ok(true);
        } else {
            return Ok(false);
        }
    }

    let month_num_val: i32 = si.month_num.parse().unwrap_or(0);
    let insert_sql = "INSERT INTO stamps (country, series, year, month, month_num, day, sg_number, type, denomination, color, description, stamps_issued, mint_condition, unused, used, letter_fdc, currency, image_path, remote_image_url, original_image_url, watermark, design, engraving, perforation, context, uniq_key, catalog_code, stampworld_image_url, colnect_page_url, colnect_image_url) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19, ?20, ?21, ?22, ?23, ?24, ?25, ?26, ?27, ?28, ?29, ?30)";

    conn.execute(
        insert_sql,
        params![
            country,
            series,
            year,
            month,
            month_num_val,
            day,
            sg_number,
            type_,
            denomination,
            color,
            description,
            stamps_issued_normalized,
            mint_condition,
            unused,
            used,
            letter_fdc,
            currency,
            image_path,
            remote_image_url,
            original_image_url,
            watermark,
            design,
            engraving,
            perforation,
            context,
            uniq_key,
            inferred_catalog_code,
            inferred_stampworld_image_url,
            inferred_colnect_page_url,
            inferred_colnect_image_url
        ],
    )?;

    Ok(true)
}

/// Legacy positional wrapper delegating to [`insert_stamp_from_struct`].
#[allow(clippy::too_many_arguments)]
pub fn insert_stamp(
    conn: &Connection,
    country: &str,
    series: &str,
    year: i32,
    month: &str,
    month_num: &str,
    day: &str,
    sg_number: &str,
    type_: &str,
    denomination: &str,
    color: &str,
    description: &str,
    stamps_issued: &str,
    mint_condition: &str,
    unused: &str,
    used: &str,
    letter_fdc: &str,
    currency: &str,
    image_path: &str,
    remote_image_url: &str,
    original_image_url: &str,
    watermark: &str,
    design: &str,
    engraving: &str,
    perforation: &str,
    context: &str,
) -> Result<bool> {
    let (month_clean, inferred_month_num) = normalize_month_name(month);
    let resolved_month_num = if month_num.trim().is_empty() {
        inferred_month_num.to_string()
    } else {
        month_num.trim().to_string()
    };
    let si = StampInsert {
        country: country.to_string(),
        series: series.to_string(),
        year,
        month: month_clean.to_string(),
        month_num: resolved_month_num,
        day: day.to_string(),
        sg_number: sg_number.to_string(),
        type_: type_.to_string(),
        denomination: denomination.to_string(),
        color: color.to_string(),
        description: description.to_string(),
        stamps_issued: stamps_issued.to_string(),
        mint_condition: mint_condition.to_string(),
        unused: unused.to_string(),
        used: used.to_string(),
        letter_fdc: letter_fdc.to_string(),
        currency: currency.to_string(),
        image_path: image_path.to_string(),
        remote_image_url: remote_image_url.to_string(),
        original_image_url: original_image_url.to_string(),
        watermark: watermark.to_string(),
        design: design.to_string(),
        engraving: engraving.to_string(),
        perforation: perforation.to_string(),
        context: context.to_string(),
    };
    insert_stamp_from_struct(conn, &si)
}

fn normalize_month_name(month: &str) -> (&'static str, i32) {
    match month.trim().to_lowercase().as_str() {
        "january" | "jan" => ("January", 1),
        "february" | "feb" => ("February", 2),
        "march" | "mar" => ("March", 3),
        "april" | "apr" => ("April", 4),
        "may" => ("May", 5),
        "june" | "jun" => ("June", 6),
        "july" | "jul" => ("July", 7),
        "august" | "aug" => ("August", 8),
        "september" | "sep" | "sept" => ("September", 9),
        "october" | "oct" => ("October", 10),
        "november" | "nov" => ("November", 11),
        "december" | "dec" => ("December", 12),
        _ => ("", 0),
    }
}

/// Encapsulated private query helper function
type ExistingStamp = (
    i64,
    String,
    String,
    String,
    String,
    String,
    String,
    String,
    String,
    String,
    String,
    String,
    String,
    String,
    String,
    String,
    String,
    String,
    String,
    String,
);

fn load_existing_stamp(
    conn: &Connection,
    predicate: &str,
    bind: &[&dyn rusqlite::ToSql],
) -> Result<Option<ExistingStamp>> {
    let existing_select = "SELECT rowid, image_path, remote_image_url, original_image_url, description, stamps_issued, mint_condition, unused, used, letter_fdc, currency, watermark, design, engraving, perforation, context, COALESCE(catalog_code, ''), COALESCE(stampworld_image_url, ''), COALESCE(colnect_page_url, ''), COALESCE(colnect_image_url, '') FROM stamps WHERE {predicate} LIMIT 1";
    let sql = existing_select.replace("{predicate}", predicate);
    let mut stmt = conn.prepare(&sql)?;
    stmt.query_row(bind, |row| {
        Ok((
            row.get::<_, i64>(0)?,
            row.get::<_, Option<String>>(1)?.unwrap_or_default(),
            row.get::<_, Option<String>>(2)?.unwrap_or_default(),
            row.get::<_, Option<String>>(3)?.unwrap_or_default(),
            row.get::<_, Option<String>>(4)?.unwrap_or_default(),
            row.get::<_, Option<String>>(5)?.unwrap_or_default(),
            row.get::<_, Option<String>>(6)?.unwrap_or_default(),
            row.get::<_, Option<String>>(7)?.unwrap_or_default(),
            row.get::<_, Option<String>>(8)?.unwrap_or_default(),
            row.get::<_, Option<String>>(9)?.unwrap_or_default(),
            row.get::<_, Option<String>>(10)?.unwrap_or_default(),
            row.get::<_, Option<String>>(11)?.unwrap_or_default(),
            row.get::<_, Option<String>>(12)?.unwrap_or_default(),
            row.get::<_, Option<String>>(13)?.unwrap_or_default(),
            row.get::<_, Option<String>>(14)?.unwrap_or_default(),
            row.get::<_, Option<String>>(15)?.unwrap_or_default(),
            row.get::<_, Option<String>>(16)?.unwrap_or_default(),
            row.get::<_, Option<String>>(17)?.unwrap_or_default(),
            row.get::<_, Option<String>>(18)?.unwrap_or_default(),
            row.get::<_, Option<String>>(19)?.unwrap_or_default(),
        ))
    })
    .optional()
}

// Lightweight helper stubs used by insert logic. These mirror small
// utilities from the main crate but kept local so the DB crate builds.
fn is_stampworld_image_url(url: &str) -> bool {
    url.contains("stampworld") || url.contains("/stamps/")
}

fn is_colnect_page_url(url: &str) -> bool {
    url.contains("colnect.com/stamps/stamp/")
}

fn is_colnect_image_url(url: &str) -> bool {
    url.contains("colnect.com") && url.contains("/images/")
}

fn is_real_image_candidate(path: &str) -> bool {
    let t = path.trim();
    !t.is_empty() && !t.starts_with("data:")
}

fn is_placeholder_image_path(path: &str) -> bool {
    path.to_lowercase().contains("no_image")
}

fn cleanup_stampworld_identity_duplicates(
    _conn: &Connection,
    _existing_rowid: i64,
    _country: &str,
    _url: &str,
) -> Result<()> {
    // no-op placeholder for now
    Ok(())
}
