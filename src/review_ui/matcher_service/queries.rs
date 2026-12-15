use super::*;
use rusqlite::{Connection, params};
use std::collections::HashMap;

pub(in crate::review_ui) fn table_exists(conn: &Connection, table: &str) -> bool {
    conn.query_row(
        "SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = ?1 LIMIT 1",
        params![table],
        |_| Ok(()),
    )
    .is_ok()
}

fn optional_stamps_text_expr(conn: &Connection, col: &str) -> String {
    if crate::db_utils::migrations::table_has_column(conn, "stamps", col) {
        format!("COALESCE(stamps.\"{col}\", '')")
    } else {
        "''".to_string()
    }
}

fn format_stamp_issued_on(
    colnect_issued_on: &str,
    year: i32,
    month: &str,
    month_num: i32,
    day: &str,
) -> String {
    let linked = colnect_issued_on.trim();
    if !linked.is_empty() {
        return linked.to_string();
    }
    if year <= 0 {
        return String::new();
    }
    let day_trimmed = day.trim();
    if (1..=12).contains(&month_num) {
        if let Ok(day_num) = day_trimmed.parse::<u32>()
            && (1..=31).contains(&day_num)
        {
            return format!("{year:04}-{month_num:02}-{day_num:02}");
        }
        return format!("{year:04}-{month_num:02}");
    }
    let month_trimmed = month.trim();
    if !month_trimmed.is_empty() {
        if !day_trimmed.is_empty() {
            return format!("{month_trimmed} {day_trimmed}, {year}");
        }
        return format!("{month_trimmed} {year}");
    }
    year.to_string()
}

fn left_stamps_select_columns(conn: &Connection) -> String {
    let style_expr = optional_stamps_text_expr(conn, "native_style_json");
    let country_expr = optional_stamps_text_expr(conn, "country");
    let month_expr = optional_stamps_text_expr(conn, "month");
    let type_expr = optional_stamps_text_expr(conn, "type");
    let denomination_expr = optional_stamps_text_expr(conn, "denomination");
    let color_expr = optional_stamps_text_expr(conn, "color");
    let stamps_issued_expr = optional_stamps_text_expr(conn, "stamps_issued");
    let currency_expr = optional_stamps_text_expr(conn, "currency");
    let has_colnect_stamps = table_exists(conn, "colnect_stamps");
    let linked_themes_expr = if has_colnect_stamps
        && crate::db_utils::migrations::table_has_column(conn, "colnect_stamps", "themes")
    {
        "COALESCE((SELECT c.themes FROM colnect_stamps c WHERE TRIM(COALESCE(c.colnect_id, '')) != '' AND TRIM(COALESCE(c.colnect_id, '')) = TRIM(COALESCE(stamps.colnect_id, '')) LIMIT 1), '')"
    } else {
        "''"
    };
    let linked_issued_on_expr = if has_colnect_stamps
        && crate::db_utils::migrations::table_has_column(conn, "colnect_stamps", "issued_on")
    {
        "COALESCE((SELECT c.issued_on FROM colnect_stamps c WHERE TRIM(COALESCE(c.colnect_id, '')) != '' AND TRIM(COALESCE(c.colnect_id, '')) = TRIM(COALESCE(stamps.colnect_id, '')) LIMIT 1), '')"
    } else {
        "''"
    };

    format!(
        "rowid,
                COALESCE(sg_number, ''),
                COALESCE(catalog_code, ''),
                COALESCE(year, 0),
                COALESCE(month_num, 0),
                COALESCE(day, ''),
                COALESCE(series, ''),
                COALESCE(image_path, ''),
                COALESCE(stampworld_image_url, ''),
                COALESCE(description, ''),
                COALESCE(watermark, ''),
                COALESCE(design, ''),
                COALESCE(engraving, ''),
                COALESCE(perforation, ''),
                COALESCE(context, ''),
                COALESCE(colnect_page_url, ''),
                COALESCE(colnect_image_url, ''),
                COALESCE(colnect_id, ''),
                COALESCE(colnect_name, ''),
                COALESCE(colnect_catalog_codes, ''),
                COALESCE(colnect_country, ''),
                COALESCE(colnect_width, ''),
                COALESCE(colnect_height, ''),
                COALESCE(colnect_format, ''),
                COALESCE(colnect_emission, ''),
                COALESCE(colnect_printing, ''),
                COALESCE(colnect_paper, ''),
                COALESCE(colnect_gum, ''),
                COALESCE(colnect_ord_mi, ''),
                COALESCE(colnect_ord_sn, ''),
                COALESCE(colnect_ord_yt, ''),
                COALESCE(colnect_face_value, ''),
                COALESCE(colnect_currency, ''),
                COALESCE(colnect_ord_sg, ''),
                COALESCE(colnect_expiry_date, ''),
                COALESCE(colnect_print_run, ''),
                COALESCE(colnect_colors, ''),
                COALESCE(colnect_parent_item, ''),
                COALESCE(colnect_variant, ''),
                COALESCE(colnect_overprint_variant, ''),
                COALESCE(colnect_score, ''),
                COALESCE(colnect_accuracy, ''),
                COALESCE(colnect_list, ''),
                COALESCE(colnect_quantity, ''),
                COALESCE(colnect_condition, ''),
                COALESCE(colnect_public_note, ''),
                COALESCE(colnect_private_note, ''),
                {style_expr},
                {country_expr},
                {month_expr},
                {type_expr},
                {denomination_expr},
                {color_expr},
                {stamps_issued_expr},
                {currency_expr},
                {linked_themes_expr},
                {linked_issued_on_expr}"
    )
}

fn row_to_left_stamp(
    row: &rusqlite::Row<'_>,
    db_path: &str,
    album_name: &str,
) -> rusqlite::Result<LeftStamp> {
    let rowid: i64 = row.get(0)?;
    let sg_number: String = row.get(1)?;
    let year: i32 = row.get(3)?;
    let month_num: i32 = row.get(4)?;
    let day: String = row.get(5)?;
    let sort_sg_text = crate::catalog::sort_sg_text(&sg_number);
    let sort_issue_day = crate::catalog::parse_issue_day_value(&day);
    let rel_image: String = row.get(7)?;
    let image_abs = resolve_image_abs(db_path, album_name, &rel_image);
    let context: String = row.get(14)?;
    let month: String = row.get(49)?;
    let linked_themes: String = row.get(55)?;
    let linked_issued_on: String = row.get(56)?;
    let themes = if !linked_themes.trim().is_empty() {
        linked_themes
    } else {
        context.clone()
    };
    let issued_on = format_stamp_issued_on(&linked_issued_on, year, &month, month_num, &day);

    debug!(
        "load_left_stamps: rowid={} rel_image='{}' resolved_abs='{}'",
        rowid, rel_image, image_abs
    );

    Ok(LeftStamp {
        rowid,
        sg_number,
        catalog_code: row.get(2)?,
        year,
        month_num,
        day,
        series: row.get(6)?,
        image_path: rel_image,
        image_abs,
        stampworld_image_url: row.get(8)?,
        description: row.get(9)?,
        watermark: row.get(10)?,
        design: row.get(11)?,
        engraving: row.get(12)?,
        perforation: row.get(13)?,
        context,
        colnect_page_url: row.get(15)?,
        colnect_image_url: row.get(16)?,
        colnect_id: row.get(17)?,
        colnect_name: row.get(18)?,
        colnect_catalog_codes: row.get(19)?,
        colnect_country: row.get(20)?,
        colnect_width: row.get(21)?,
        colnect_height: row.get(22)?,
        colnect_format: row.get(23)?,
        colnect_emission: row.get(24)?,
        colnect_printing: row.get(25)?,
        colnect_paper: row.get(26)?,
        colnect_gum: row.get(27)?,
        colnect_ord_mi: row.get(28)?,
        colnect_ord_sn: row.get(29)?,
        colnect_ord_yt: row.get(30)?,
        colnect_face_value: row.get(31)?,
        colnect_currency: row.get(32)?,
        colnect_ord_sg: row.get(33)?,
        colnect_expiry_date: row.get(34)?,
        colnect_print_run: row.get(35)?,
        colnect_colors: row.get(36)?,
        colnect_parent_item: row.get(37)?,
        colnect_variant: row.get(38)?,
        colnect_overprint_variant: row.get(39)?,
        colnect_score: row.get(40)?,
        colnect_accuracy: row.get(41)?,
        colnect_list: row.get(42)?,
        colnect_quantity: row.get(43)?,
        colnect_condition: row.get(44)?,
        colnect_public_note: row.get(45)?,
        colnect_private_note: row.get(46)?,
        country: row.get(48)?,
        issued_on,
        themes,
        stamp_type: row.get(50)?,
        denomination: row.get(51)?,
        stamp_color: row.get(52)?,
        stamps_issued: row.get(53)?,
        currency: row.get(54)?,
        native_style_json: row.get(47)?,
        sort_sg_text,
        sort_issue_day,
        all_db_fields: Vec::new(),
    })
}

pub(in crate::review_ui) fn load_left_stamps(
    conn: &Connection,
    db_path: &str,
    album_name: &str,
    include_imageless: bool,
) -> Result<Vec<LeftStamp>, Box<dyn std::error::Error>> {
    let cols = left_stamps_select_columns(conn);
    let query = if include_imageless {
        format!("SELECT {cols} FROM stamps ORDER BY year, sg_number")
    } else {
        format!(
            "SELECT {cols}
             FROM stamps
             WHERE TRIM(COALESCE(image_path, '')) != ''
               AND LOWER(COALESCE(image_path, '')) NOT LIKE 'images/no_image%'
             ORDER BY year, sg_number"
        )
    };
    let mut stmt = conn.prepare(&query)?;

    let rows = stmt.query_map([], |row| row_to_left_stamp(row, db_path, album_name))?;

    let mut out = Vec::new();
    for r in rows {
        out.push(r?);
    }
    for stamp in &mut out {
        stamp.all_db_fields = load_stamp_all_fields(conn, stamp.rowid).unwrap_or_default();
    }
    Ok(out)
}

pub(in crate::review_ui) fn load_left_stamp_by_rowid(
    conn: &Connection,
    db_path: &str,
    album_name: &str,
    rowid: i64,
) -> Result<Option<LeftStamp>, Box<dyn std::error::Error>> {
    let cols = left_stamps_select_columns(conn);
    let by_rowid_sql = format!("SELECT {cols} FROM stamps WHERE rowid = ?1 LIMIT 1");
    let mut stmt = conn.prepare(&by_rowid_sql)?;

    let mut rows = stmt.query(params![rowid])?;
    let Some(row) = rows.next()? else {
        return Ok(None);
    };

    let mut stamp = row_to_left_stamp(row, db_path, album_name)?;
    stamp.all_db_fields = load_stamp_all_fields(conn, stamp.rowid).unwrap_or_default();
    Ok(Some(stamp))
}

fn right_candidates_select_columns(conn: &Connection) -> String {
    let has_own_image_col =
        crate::db_utils::migrations::table_has_column(conn, "colnect_stamps", "image_path");
    let own_img_select = if has_own_image_col {
        "COALESCE(c.image_path, '')"
    } else {
        "''"
    };
    let effective_img_select = if has_own_image_col {
        "COALESCE(
                    NULLIF(TRIM(COALESCE(c.image_path, '')), ''),
                    (
                        SELECT s.image_path
                        FROM stamps s
                        WHERE s.sg_number = c.sg_number
                          AND s.year = CAST(substr(COALESCE(c.issued_on, ''), 1, 4) AS INTEGER)
                          AND TRIM(COALESCE(s.image_path, '')) != ''
                        LIMIT 1
                    ),
                    ''
                 )"
    } else {
        "COALESCE((
                    SELECT s.image_path
                    FROM stamps s
                    WHERE s.sg_number = c.sg_number
                      AND s.year = CAST(substr(COALESCE(c.issued_on, ''), 1, 4) AS INTEGER)
                      AND TRIM(COALESCE(s.image_path, '')) != ''
                    LIMIT 1
                 ), '')"
    };
    format!(
        "COALESCE(c.colnect_id, ''),
                COALESCE(c.sg_number, ''),
                CAST(substr(COALESCE(c.issued_on, ''), 1, 4) AS INTEGER),
                COALESCE(c.series, ''),
                COALESCE(c.colnect_link, ''),
                COALESCE(c.description, ''),
                COALESCE(c.name, ''),
                COALESCE(c.watermark, ''),
                COALESCE(c.designers, ''),
                COALESCE(c.printers, ''),
                COALESCE(c.perforation, ''),
                COALESCE(c.themes, ''),
                COALESCE(c.catalog_codes, ''),
                COALESCE(c.country, ''),
                COALESCE(c.width, ''),
                COALESCE(c.height, ''),
                COALESCE(c.format, ''),
                COALESCE(c.emission, ''),
                COALESCE(c.printing, ''),
                COALESCE(c.paper, ''),
                COALESCE(c.gum, ''),
                COALESCE(c.ord_mi, ''),
                COALESCE(c.ord_sn, ''),
                COALESCE(c.ord_yt, ''),
                COALESCE(c.ord_sg, ''),
                COALESCE(c.expiry_date, ''),
                COALESCE(c.print_run, ''),
                COALESCE(c.face_value, ''),
                COALESCE(c.currency, ''),
                COALESCE(c.colors, ''),
                COALESCE(c.parent_item, ''),
                COALESCE(c.variant, ''),
                COALESCE(c.overprint_variant, ''),
                COALESCE(c.score, ''),
                COALESCE(c.accuracy, ''),
                COALESCE(c.list, ''),
                COALESCE(c.quantity, ''),
                COALESCE(c.condition, ''),
                COALESCE(c.public_note, ''),
                COALESCE(c.private_note, ''),
                {effective_img_select},
                COALESCE(c.issued_on, ''),
                {own_img_select}"
    )
}

fn row_to_right_candidate(
    row: &rusqlite::Row<'_>,
    db_path: &str,
    album_name: &str,
    resolve_remote_image_url: bool,
    catalog_code_pairs: Vec<CatalogCodePair>,
) -> rusqlite::Result<RightCandidate> {
    let colnect_id: String = row.get(0)?;
    let sg_number: String = row.get(1)?;
    let sort_sg_text = crate::catalog::sort_sg_text(&sg_number);
    let page_url: String = row.get(4)?;
    let image_url = if resolve_remote_image_url && !page_url.trim().is_empty() {
        crate::colnect::image_fetcher::resolve_colnect_image_url(&page_url).unwrap_or_default()
    } else {
        // Resolve Colnect image URLs lazily in the browser to avoid N network
        // requests during startup for every candidate.
        String::new()
    };
    let description = {
        let d: String = row.get(5)?;
        if d.trim().is_empty() {
            row.get::<_, String>(6)?
        } else {
            d
        }
    };
    let image_path: String = row.get(40)?;
    let own_image_path: String = row.get(42)?;
    let themes: String = row.get(11)?;

    Ok(RightCandidate {
        colnect_id,
        sg_number,
        year: row.get(2)?,
        series: row.get(3)?,
        page_url,
        image_url,
        image_path: image_path.clone(),
        own_image_path,
        image_abs: resolve_image_abs(db_path, album_name, &image_path),
        name: row.get(6)?,
        description,
        watermark: row.get(7)?,
        design: row.get(8)?,
        engraving: row.get(9)?,
        perforation: row.get(10)?,
        context: themes.clone(),
        catalog_codes_text: row.get(12)?,
        country: row.get(13)?,
        width: row.get(14)?,
        height: row.get(15)?,
        format: row.get(16)?,
        emission: row.get(17)?,
        printing: row.get(18)?,
        paper: row.get(19)?,
        gum: row.get(20)?,
        ord_mi: row.get(21)?,
        ord_sn: row.get(22)?,
        ord_yt: row.get(23)?,
        ord_sg: row.get(24)?,
        expiry_date: row.get(25)?,
        print_run: row.get(26)?,
        face_value: row.get(27)?,
        currency: row.get(28)?,
        colors: row.get(29)?,
        parent_item: row.get(30)?,
        variant: row.get(31)?,
        overprint_variant: row.get(32)?,
        score: row.get(33)?,
        accuracy: row.get(34)?,
        list: row.get(35)?,
        quantity: row.get(36)?,
        condition: row.get(37)?,
        public_note: row.get(38)?,
        private_note: row.get(39)?,
        issued_on: row.get(41)?,
        themes,
        sort_sg_text,
        sort_issue_day: 0,
        catalog_code_pairs,
    })
}

pub(in crate::review_ui) fn load_right_candidates(
    conn: &Connection,
    db_path: &str,
    album_name: &str,
) -> Result<Vec<RightCandidate>, Box<dyn std::error::Error>> {
    let mut code_stmt = conn.prepare(
        "SELECT COALESCE(colnect_id, ''), COALESCE(catalog_type, ''), COALESCE(code, '')
         FROM colnect_catalog_codes",
    )?;
    let code_rows = code_stmt.query_map([], |row| {
        Ok((
            row.get::<_, String>(0)?,
            row.get::<_, String>(1)?,
            row.get::<_, String>(2)?,
        ))
    })?;
    let mut code_map: HashMap<String, Vec<CatalogCodePair>> = HashMap::new();
    for r in code_rows {
        let (cid, ctype, code) = r?;
        if cid.trim().is_empty() || code.trim().is_empty() {
            continue;
        }
        code_map.entry(cid).or_default().push(CatalogCodePair {
            catalog_type: ctype,
            code,
        });
    }

    let select_cols = right_candidates_select_columns(conn);
    let query = format!(
        "SELECT {select_cols}
         FROM colnect_stamps c
         WHERE COALESCE(c.is_deleted, 0) = 0
                     AND COALESCE(c.is_processed, 0) = 0
         ORDER BY CAST(substr(COALESCE(c.issued_on, ''), 1, 4) AS INTEGER), c.sg_number"
    );
    let mut stmt = conn.prepare(&query)?;

    let rows = stmt.query_map([], |row| {
        let colnect_id: String = row.get(0)?;
        let pairs = code_map.get(&colnect_id).cloned().unwrap_or_default();
        row_to_right_candidate(row, db_path, album_name, false, pairs)
    })?;

    let mut out = Vec::new();
    for r in rows {
        out.push(r?);
    }
    Ok(out)
}

pub(in crate::review_ui) fn load_right_candidate_by_colnect_id(
    conn: &Connection,
    db_path: &str,
    album_name: &str,
    colnect_id: &str,
) -> Result<Option<RightCandidate>, Box<dyn std::error::Error>> {
    let mut code_stmt = conn.prepare(
        "SELECT COALESCE(catalog_type, ''), COALESCE(code, '')
         FROM colnect_catalog_codes
         WHERE COALESCE(colnect_id, '') = ?1",
    )?;
    let code_rows = code_stmt.query_map(params![colnect_id], |row| {
        Ok(CatalogCodePair {
            catalog_type: row.get(0)?,
            code: row.get(1)?,
        })
    })?;
    let mut code_pairs = Vec::new();
    for r in code_rows {
        let p = r?;
        if p.code.trim().is_empty() {
            continue;
        }
        code_pairs.push(p);
    }

    let select_cols = right_candidates_select_columns(conn);
    let query = format!(
        "SELECT {select_cols}
         FROM colnect_stamps c
         WHERE COALESCE(c.colnect_id, '') = ?1
             AND COALESCE(c.is_deleted, 0) = 0
             AND COALESCE(c.is_processed, 0) = 0
         LIMIT 1"
    );
    let mut stmt = conn.prepare(&query)?;

    let mut rows = stmt.query(params![colnect_id])?;
    let Some(row) = rows.next()? else {
        return Ok(None);
    };

    Ok(Some(row_to_right_candidate(
        row, db_path, album_name, true, code_pairs,
    )?))
}
