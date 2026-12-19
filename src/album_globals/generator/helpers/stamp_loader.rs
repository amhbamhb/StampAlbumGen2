//! SQLite stamp loading, year/selection filtering, and Colnect metadata hydration.

use crate::album_globals::structs::{GenericAttrs, Stamp};
use crate::colnect::db::{ColnectInfo, get_colnect_info, get_colnect_info_by_id};
use crate::db_utils::StampStub;
use rusqlite::{Connection, OptionalExtension, Result as SqlResult};
use std::collections::HashMap;

const STAMP_STUB_SELECT_COLUMNS: &str = "year, month, month_num, day, sg_number, type,
                    denomination, color, description, stamps_issued, mint_condition,
                    unused, used, letter_fdc, currency, image_path,
                    remote_image_url, original_image_url, image_width_px, image_height_px,
                    watermark, design, engraving, perforation, series, context,
                    issue_location, quantity_printed";

const COLNECT_META_SELECT_COLUMNS: &str = "COALESCE(colnect_id, ''),
                    COALESCE(catalog_code, ''),
                    COALESCE(colnect_name, ''),
                    COALESCE(colnect_catalog_codes, ''),
                    COALESCE(colnect_width, ''),
                    COALESCE(colnect_height, ''),
                    COALESCE(colnect_format, ''),
                    COALESCE(colnect_emission, ''),
                    COALESCE(colnect_printing, ''),
                    COALESCE(colnect_paper, ''),
                    COALESCE(colnect_gum, ''),
                    COALESCE(colnect_expiry_date, ''),
                    COALESCE(colnect_print_run, ''),
                    COALESCE(colnect_face_value, ''),
                    COALESCE(colnect_currency, ''),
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
                    COALESCE(colnect_ord_sg, '')";

fn row_to_stamp_stub(row: &rusqlite::Row<'_>) -> SqlResult<StampStub> {
    Ok(StampStub {
        year: row.get::<_, Option<i32>>(0)?.unwrap_or_default(),
        month: row.get::<_, Option<String>>(1)?.unwrap_or_default(),
        month_num: row.get::<_, Option<i32>>(2)?.unwrap_or_default(),
        day: row.get::<_, Option<String>>(3)?.unwrap_or_default(),
        sg_number: row.get::<_, Option<String>>(4)?.unwrap_or_default(),
        r#type: row.get::<_, Option<String>>(5)?.unwrap_or_default(),
        stamp_type: String::new(),
        denomination: row.get::<_, Option<String>>(6)?.unwrap_or_default(),
        color: row.get::<_, Option<String>>(7)?.unwrap_or_default(),
        description: row.get::<_, Option<String>>(8)?.unwrap_or_default(),
        desc: String::new(),
        catalog_num: String::new(),
        stamps_issued: row.get::<_, Option<String>>(9)?.unwrap_or_default(),
        mint_condition: row.get::<_, Option<String>>(10)?.unwrap_or_default(),
        unused: row.get::<_, Option<String>>(11)?.unwrap_or_default(),
        used: row.get::<_, Option<String>>(12)?.unwrap_or_default(),
        letter_fdc: row.get::<_, Option<String>>(13)?.unwrap_or_default(),
        currency: row.get::<_, Option<String>>(14)?.unwrap_or_default(),
        image_path: row.get::<_, Option<String>>(15)?.unwrap_or_default(),
        remote_image_url: row.get::<_, Option<String>>(16)?.unwrap_or_default(),
        original_image_url: row.get::<_, Option<String>>(17)?.unwrap_or_default(),
        image_width_px: row.get::<_, Option<i32>>(18)?,
        image_height_px: row.get::<_, Option<i32>>(19)?,
        watermark: row.get::<_, Option<String>>(20)?.unwrap_or_default(),
        design: row.get::<_, Option<String>>(21)?.unwrap_or_default(),
        engraving: row.get::<_, Option<String>>(22)?.unwrap_or_default(),
        perforation: row.get::<_, Option<String>>(23)?.unwrap_or_default(),
        series: row.get::<_, Option<String>>(24)?.unwrap_or_default(),
        context: row.get::<_, Option<String>>(25)?.unwrap_or_default(),
        issue_location: row.get::<_, Option<String>>(26)?.unwrap_or_default(),
        quantity_printed: row.get::<_, Option<String>>(27)?.unwrap_or_default(),
        multi_perf: false,
    })
}

fn row_to_stored_colnect_meta_at(
    row: &rusqlite::Row<'_>,
    offset: usize,
    has_native_style: bool,
) -> SqlResult<StoredColnectMeta> {
    Ok(StoredColnectMeta {
        colnect_id: row.get(offset)?,
        catalog_code: row.get(offset + 1)?,
        colnect_name: row.get(offset + 2)?,
        colnect_catalog_codes: row.get(offset + 3)?,
        colnect_width: row.get(offset + 4)?,
        colnect_height: row.get(offset + 5)?,
        colnect_format: row.get(offset + 6)?,
        colnect_emission: row.get(offset + 7)?,
        colnect_printing: row.get(offset + 8)?,
        colnect_paper: row.get(offset + 9)?,
        colnect_gum: row.get(offset + 10)?,
        colnect_expiry_date: row.get(offset + 11)?,
        colnect_print_run: row.get(offset + 12)?,
        colnect_face_value: row.get(offset + 13)?,
        colnect_currency: row.get(offset + 14)?,
        colnect_colors: row.get(offset + 15)?,
        colnect_parent_item: row.get(offset + 16)?,
        colnect_variant: row.get(offset + 17)?,
        colnect_overprint_variant: row.get(offset + 18)?,
        colnect_score: row.get(offset + 19)?,
        colnect_accuracy: row.get(offset + 20)?,
        colnect_list: row.get(offset + 21)?,
        colnect_quantity: row.get(offset + 22)?,
        colnect_condition: row.get(offset + 23)?,
        colnect_public_note: row.get(offset + 24)?,
        colnect_private_note: row.get(offset + 25)?,
        colnect_ord_sg: row.get(offset + 26)?,
        native_style_json: if has_native_style {
            row.get(offset + 27)?
        } else {
            String::new()
        },
    })
}

#[derive(Debug, Default, Clone)]
pub(crate) struct StoredColnectMeta {
    pub(crate) colnect_id: String,
    pub(crate) catalog_code: String,
    pub(crate) colnect_name: String,
    pub(crate) colnect_catalog_codes: String,
    pub(crate) colnect_width: String,
    pub(crate) colnect_height: String,
    pub(crate) colnect_format: String,
    pub(crate) colnect_emission: String,
    pub(crate) colnect_printing: String,
    pub(crate) colnect_paper: String,
    pub(crate) colnect_gum: String,
    pub(crate) colnect_expiry_date: String,
    pub(crate) colnect_print_run: String,
    pub(crate) colnect_face_value: String,
    pub(crate) colnect_currency: String,
    pub(crate) colnect_colors: String,
    pub(crate) colnect_parent_item: String,
    pub(crate) colnect_variant: String,
    pub(crate) colnect_overprint_variant: String,
    pub(crate) colnect_score: String,
    pub(crate) colnect_accuracy: String,
    pub(crate) colnect_list: String,
    pub(crate) colnect_quantity: String,
    pub(crate) colnect_condition: String,
    pub(crate) colnect_public_note: String,
    pub(crate) colnect_private_note: String,
    pub(crate) colnect_ord_sg: String,
    pub(crate) native_style_json: String,
}

pub(crate) fn empty_stamp_stub() -> StampStub {
    StampStub {
        year: 0,
        month: String::new(),
        month_num: 0,
        day: String::new(),
        sg_number: String::new(),
        r#type: String::new(),
        stamp_type: String::new(),
        denomination: String::new(),
        color: String::new(),
        description: String::new(),
        desc: String::new(),
        catalog_num: String::new(),
        stamps_issued: String::new(),
        mint_condition: String::new(),
        unused: String::new(),
        used: String::new(),
        letter_fdc: String::new(),
        currency: String::new(),
        image_path: String::new(),
        remote_image_url: String::new(),
        original_image_url: String::new(),
        image_width_px: None,
        image_height_px: None,
        watermark: String::new(),
        design: String::new(),
        engraving: String::new(),
        perforation: String::new(),
        series: String::new(),
        context: String::new(),
        issue_location: String::new(),
        quantity_printed: String::new(),
        multi_perf: false,
    }
}

fn build_stamps_select_list(conn: &Connection) -> (String, bool, bool) {
    let has_meta = crate::db_utils::migrations::table_has_column(conn, "stamps", "colnect_ord_sg");
    if !has_meta {
        return (STAMP_STUB_SELECT_COLUMNS.to_string(), false, false);
    }
    let has_native_style =
        crate::db_utils::migrations::table_has_column(conn, "stamps", "native_style_json");
    let sql = if has_native_style {
        format!(
            "{STAMP_STUB_SELECT_COLUMNS}, {COLNECT_META_SELECT_COLUMNS}, COALESCE(native_style_json, '')"
        )
    } else {
        format!("{STAMP_STUB_SELECT_COLUMNS}, {COLNECT_META_SELECT_COLUMNS}")
    };
    (sql, true, has_native_style)
}

pub(crate) fn load_stamp_stub_and_meta_by_rowid(
    conn: &Connection,
    rowid: i64,
) -> SqlResult<Option<(StampStub, StoredColnectMeta)>> {
    let (select_list, has_meta, has_native_style) = build_stamps_select_list(conn);
    let sql = format!("SELECT {select_list} FROM stamps WHERE rowid = ?1");
    conn.query_row(&sql, [rowid], |row| {
        let stub = row_to_stamp_stub(row)?;
        let meta = if has_meta {
            row_to_stored_colnect_meta_at(row, 28, has_native_style)?
        } else {
            StoredColnectMeta::default()
        };
        Ok((stub, meta))
    })
    .optional()
}

/// Bulk-loaded Colnect reference tables (`colnect_stamps` + `colnect_catalog_codes`)
/// replacing per-stamp `SELECT` + unindexed `LIKE (?1 || '%')` + 20-candidate sub-queries.
struct ColnectLookupCache {
    by_id: HashMap<String, ColnectInfo>,
    by_sg: HashMap<String, String>,
    by_sg_variants: Vec<(String, String)>,
    variants_sorted: bool,
}

impl ColnectLookupCache {
    fn load(conn: &Connection, strict_colnect: bool) -> SqlResult<Option<Self>> {
        let has_colnect_table = conn.query_row(
            "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type='table' AND name='colnect_stamps')",
            [],
            |row| row.get::<_, bool>(0),
        )?;
        if !has_colnect_table {
            return Ok(None);
        }

        let mut by_id: HashMap<String, ColnectInfo> = HashMap::new();
        let mut by_sg: HashMap<String, String> = HashMap::new();
        let mut by_sg_variants: Vec<(String, String)> = Vec::new();

        let query_res: SqlResult<()> = (|| {
            let mut stmt = conn.prepare(
                "SELECT colnect_id, sg_number, country, colnect_link, name, watermark, format,
                        emission, perforation, printing, paper, gum, themes, description,
                        issued_on, expiry_date, print_run, face_value, currency, colors,
                        designers, printers, score, accuracy, width, height, ord_mi, ord_sn,
                        ord_yt, ord_sg, parent_item, variant, overprint_variant, list,
                        quantity, condition, public_note, private_note
                 FROM colnect_stamps",
            )?;
            let rows = stmt.query_map([], |row| {
                let colnect_id: String = row.get::<_, Option<String>>(0)?.unwrap_or_default();
                let sg_number: String = row.get::<_, Option<String>>(1)?.unwrap_or_default();
                let info = ColnectInfo {
                    country: row.get(2)?,
                    colnect_link: row.get(3)?,
                    name: row.get(4)?,
                    watermark: row.get(5)?,
                    format: row.get(6)?,
                    emission: row.get(7)?,
                    perforation: row.get(8)?,
                    printing: row.get(9)?,
                    paper: row.get(10)?,
                    gum: row.get(11)?,
                    themes: row.get(12)?,
                    description: row.get(13)?,
                    issued_on: row.get(14)?,
                    expiry_date: row.get(15)?,
                    print_run: row.get(16)?,
                    face_value: row.get(17)?,
                    currency: row.get(18)?,
                    colors: row.get(19)?,
                    designers: row.get(20)?,
                    printers: row.get(21)?,
                    score: row.get(22)?,
                    accuracy: row.get(23)?,
                    width: row.get(24)?,
                    height: row.get(25)?,
                    ord_mi: row.get(26)?,
                    ord_sn: row.get(27)?,
                    ord_yt: row.get(28)?,
                    ord_sg: row.get(29)?,
                    parent_item: row.get(30)?,
                    variant: row.get(31)?,
                    overprint_variant: row.get(32)?,
                    list: row.get(33)?,
                    quantity: row.get(34)?,
                    condition: row.get(35)?,
                    public_note: row.get(36)?,
                    private_note: row.get(37)?,
                    catalog_codes: Vec::new(),
                };
                Ok((colnect_id, sg_number, info))
            })?;
            for row in rows {
                let (colnect_id, sg_number, info) = row?;
                if colnect_id.is_empty() {
                    continue;
                }
                if !sg_number.is_empty() {
                    by_sg
                        .entry(sg_number.clone())
                        .or_insert_with(|| colnect_id.clone());
                    by_sg_variants.push((sg_number, colnect_id.clone()));
                }
                by_id.entry(colnect_id).or_insert(info);
            }
            Ok(())
        })();

        if let Err(err) = query_res {
            if strict_colnect {
                return Err(err);
            }
            return Ok(None);
        }

        if !by_id.is_empty() || strict_colnect {
            let codes_res: SqlResult<()> = (|| {
                let mut code_stmt = conn
                    .prepare("SELECT colnect_id, catalog_type, code FROM colnect_catalog_codes")?;
                let code_rows = code_stmt.query_map([], |row| {
                    Ok((
                        row.get::<_, String>(0)?,
                        row.get::<_, String>(1)?,
                        row.get::<_, String>(2)?,
                    ))
                })?;
                for code_row in code_rows {
                    let (cid, catalog_type, code) = code_row?;
                    if let Some(info) = by_id.get_mut(&cid) {
                        info.catalog_codes.push((catalog_type, code));
                    }
                }
                Ok(())
            })();
            if let Err(err) = codes_res {
                if strict_colnect {
                    return Err(err);
                }
                // In non-strict mode, match previous lookup_result.ok().flatten() behavior:
                // hydrate_catalog_codes failure dropped the Colnect match rather than failing.
                return Ok(None);
            }
        }

        Ok(Some(Self {
            by_id,
            by_sg,
            by_sg_variants,
            variants_sorted: false,
        }))
    }

    fn lookup(&mut self, colnect_id: Option<&str>, sg_number: &str) -> Option<&ColnectInfo> {
        if let Some(cid) = colnect_id.filter(|id| !id.trim().is_empty()) {
            return self.by_id.get(cid);
        }
        if let Some(cid) = self.by_sg.get(sg_number) {
            return self.by_id.get(cid);
        }
        if !self.variants_sorted {
            self.by_sg_variants
                .sort_by_key(|(sg, _)| sg.chars().count());
            self.variants_sorted = true;
        }
        let mut checked = 0usize;
        for (csg, cid) in &self.by_sg_variants {
            if csg.len() <= sg_number.len() || !csg.is_char_boundary(sg_number.len()) {
                continue;
            }
            if !csg[..sg_number.len()].eq_ignore_ascii_case(sg_number) {
                continue;
            }
            checked += 1;
            let suffix = &csg[sg_number.len()..];
            if suffix.starts_with(|c: char| !c.is_ascii_digit()) {
                return self.by_id.get(cid);
            }
            if checked >= 20 {
                break;
            }
        }
        None
    }
}

fn set_attr_if_non_empty(attrs: &mut GenericAttrs, key: &str, value: &str) {
    if !value.trim().is_empty() {
        attrs.set(key, value);
    }
}

fn set_attr_if_missing(attrs: &mut GenericAttrs, key: &str, value: Option<&str>) {
    let missing = attrs.get(key).map(|v| v.trim().is_empty()).unwrap_or(true);
    if missing
        && let Some(v) = value
        && !v.trim().is_empty()
    {
        attrs.set(key, v);
    }
}

fn leading_year_from_series(series: &str) -> Option<i32> {
    let t = series.trim_start();
    if t.len() < 4 {
        return None;
    }
    let prefix: String = t.chars().take(4).collect();
    if prefix.chars().all(|c| c.is_ascii_digit()) {
        prefix.parse::<i32>().ok()
    } else {
        None
    }
}

fn append_year_filter_sql(
    where_parts: &mut Vec<String>,
    bind_years: &mut Vec<i32>,
    start_year: Option<i32>,
    end_year: Option<i32>,
    first_param_idx: usize,
) -> Option<(i32, i32)> {
    if let (Some(sy), Some(ey)) = (start_year, end_year) {
        if sy > 0 && ey < 9999 && sy <= ey {
            let p1 = first_param_idx + bind_years.len();
            let p2 = p1 + 1;
            where_parts.push(format!("year >= ?{p1} AND year <= ?{p2}"));
            bind_years.push(sy);
            bind_years.push(ey);
            return Some((sy, ey));
        }
    } else if let Some(sy) = start_year {
        if sy > 0 {
            let p1 = first_param_idx + bind_years.len();
            where_parts.push(format!("year >= ?{p1}"));
            bind_years.push(sy);
        }
    } else if let Some(ey) = end_year
        && ey < 9999
    {
        let p1 = first_param_idx + bind_years.len();
        where_parts.push(format!("(year IS NULL OR year <= ?{p1})"));
        bind_years.push(ey);
    }
    None
}

fn passes_series_leading_year(series: &str, ranged_bounds: Option<(i32, i32)>) -> bool {
    if let Some((sy, ey)) = ranged_bounds
        && let Some(series_year) = leading_year_from_series(series)
    {
        return series_year >= sy && series_year <= ey;
    }
    true
}

/// Bulk-fetch and hydrate all stamps matching optional year bounds, grouped by `series`.
///
/// Executes at most 3 SQL queries for the entire album (one `SELECT` on `stamps` including
/// stored Colnect metadata & `native_style_json`, plus one bulk `SELECT` each on
/// `colnect_stamps` and `colnect_catalog_codes` when present).
pub(crate) fn fetch_all_stamps_grouped_by_series(
    conn: &Connection,
    start_year: Option<i32>,
    end_year: Option<i32>,
    default_catalog_code: &str,
    strict_colnect: bool,
) -> SqlResult<HashMap<String, Vec<Stamp>>> {
    let (select_list, has_meta, has_native_style) = build_stamps_select_list(conn);
    let mut where_parts = vec!["series IS NOT NULL".to_string()];
    let mut bind_years: Vec<i32> = Vec::new();
    let ranged_bounds =
        append_year_filter_sql(&mut where_parts, &mut bind_years, start_year, end_year, 1);

    let sql = format!(
        "SELECT {select_list} FROM stamps WHERE {} ORDER BY year ASC, rowid ASC",
        where_parts.join(" AND ")
    );
    let mut raw_rows: Vec<(StampStub, Option<StoredColnectMeta>)> = Vec::new();
    {
        let mut stmt = conn.prepare(&sql)?;
        let params: Vec<&dyn rusqlite::ToSql> = bind_years
            .iter()
            .map(|y| y as &dyn rusqlite::ToSql)
            .collect();
        let rows = stmt.query_map(params.as_slice(), |row| {
            let stub = row_to_stamp_stub(row)?;
            let meta = if has_meta {
                Some(row_to_stored_colnect_meta_at(row, 28, has_native_style)?)
            } else {
                None
            };
            Ok((stub, meta))
        })?;
        for row in rows {
            let (stub, meta) = row?;
            if passes_series_leading_year(&stub.series, ranged_bounds) {
                raw_rows.push((stub, meta));
            }
        }
    }

    let mut colnect_cache = if !raw_rows.is_empty() {
        ColnectLookupCache::load(conn, strict_colnect)?
    } else {
        None
    };

    let mut grouped: HashMap<String, Vec<Stamp>> = HashMap::new();
    for (stub, meta) in raw_rows {
        let colnect = colnect_cache.as_mut().and_then(|cache| {
            let cid = meta.as_ref().map(|m| m.colnect_id.as_str());
            cache.lookup(cid, &stub.sg_number)
        });
        let stamp = build_stamp_from_stub_meta_and_colnect(
            &stub,
            meta.as_ref(),
            colnect,
            default_catalog_code,
        );
        grouped.entry(stub.series).or_default().push(stamp);
    }

    Ok(grouped)
}

/// Fetch stamps for a given `series` from the DB and apply optional
/// start/end year filtering. Returns a Vec<`Stamp`> suitable for the
/// generator layout pipeline.
pub fn fetch_and_filter_stamps(
    conn: &Connection,
    series: &str,
    start_year: Option<i32>,
    end_year: Option<i32>,
) -> SqlResult<Vec<Stamp>> {
    let default_catalog_code =
        crate::config::load_effective_config("config.toml").effective_default_catalog_code();
    fetch_and_filter_stamps_impl(
        conn,
        series,
        start_year,
        end_year,
        false,
        &default_catalog_code,
    )
}

#[cfg(test)]
pub(crate) fn fetch_and_filter_stamps_with_catalog(
    conn: &Connection,
    series: &str,
    start_year: Option<i32>,
    end_year: Option<i32>,
    default_catalog_code: &str,
) -> SqlResult<Vec<Stamp>> {
    fetch_and_filter_stamps_impl(
        conn,
        series,
        start_year,
        end_year,
        false,
        default_catalog_code,
    )
}

fn fetch_and_filter_stamps_impl(
    conn: &Connection,
    series: &str,
    start_year: Option<i32>,
    end_year: Option<i32>,
    strict_colnect: bool,
    default_catalog_code: &str,
) -> SqlResult<Vec<Stamp>> {
    let has_colnect_table = if strict_colnect {
        conn.query_row(
            "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type='table' AND name='colnect_stamps')",
            [],
            |row| row.get::<_, bool>(0),
        )?
    } else {
        true
    };

    let (select_list, has_meta, has_native_style) = build_stamps_select_list(conn);
    let mut where_parts = vec!["series = ?1".to_string()];
    let mut bind_years: Vec<i32> = Vec::new();
    let ranged_bounds =
        append_year_filter_sql(&mut where_parts, &mut bind_years, start_year, end_year, 2);

    if !passes_series_leading_year(series, ranged_bounds) {
        return Ok(Vec::new());
    }

    let sql = format!(
        "SELECT {select_list} FROM stamps WHERE {} ORDER BY year ASC, rowid ASC",
        where_parts.join(" AND ")
    );
    let mut raw_rows: Vec<(StampStub, Option<StoredColnectMeta>)> = Vec::new();
    {
        let mut stmt = conn.prepare(&sql)?;
        let mut params: Vec<&dyn rusqlite::ToSql> = Vec::with_capacity(1 + bind_years.len());
        params.push(&series);
        for y in &bind_years {
            params.push(y);
        }
        let rows = stmt.query_map(params.as_slice(), |row| {
            let stub = row_to_stamp_stub(row)?;
            let meta = if has_meta {
                Some(row_to_stored_colnect_meta_at(row, 28, has_native_style)?)
            } else {
                None
            };
            Ok((stub, meta))
        })?;
        for row in rows {
            raw_rows.push(row?);
        }
    }

    let mut stamp_objs: Vec<Stamp> = Vec::with_capacity(raw_rows.len());
    for (stamp, stored_colnect) in raw_rows {
        let built = build_stamp_from_stub_and_meta(
            conn,
            &stamp,
            stored_colnect.as_ref(),
            default_catalog_code,
            has_colnect_table,
            strict_colnect,
        )?;
        stamp_objs.push(built);
    }

    Ok(stamp_objs)
}

/// Build a generator [`Stamp`] from a [`StampStub`] and its stored `stamps`-table
/// Colnect metadata using the exact precedence and Colnect reference-table enrichment
/// rules used during album generation. Shared with the live Edit Stamp preview.
pub(crate) fn build_stamp_from_stub_and_meta(
    conn: &Connection,
    stamp: &StampStub,
    stored_colnect: Option<&StoredColnectMeta>,
    default_catalog_code: &str,
    has_colnect_table: bool,
    strict_colnect: bool,
) -> SqlResult<Stamp> {
    let lookup_colnect_id = stored_colnect.map(|m| m.colnect_id.as_str());
    let lookup_result = if !has_colnect_table {
        Ok(None)
    } else if let Some(cid) = lookup_colnect_id.filter(|id| !id.trim().is_empty()) {
        get_colnect_info_by_id(conn, cid)
    } else {
        get_colnect_info(conn, &stamp.sg_number)
    };
    let colnect_lookup = if strict_colnect {
        lookup_result?
    } else {
        lookup_result.ok().flatten()
    };

    Ok(build_stamp_from_stub_meta_and_colnect(
        stamp,
        stored_colnect,
        colnect_lookup.as_ref(),
        default_catalog_code,
    ))
}

fn build_stamp_from_stub_meta_and_colnect(
    stamp: &StampStub,
    stored_colnect: Option<&StoredColnectMeta>,
    colnect_lookup: Option<&ColnectInfo>,
    default_catalog_code: &str,
) -> Stamp {
    let mut attrs = GenericAttrs::new();
    attrs.set("year", &stamp.year.to_string());
    attrs.set("sg_number", &stamp.sg_number);
    attrs.set("type", &stamp.r#type);
    if !stamp.sg_number.trim().is_empty() {
        attrs.set("catalog_number", &stamp.sg_number);
    }
    attrs.set("denomination", &stamp.denomination);
    attrs.set("color", &stamp.color);
    attrs.set("description", &stamp.description);
    attrs.set("stamps_issued", &stamp.stamps_issued);
    attrs.set("issue_location", &stamp.issue_location);
    attrs.set("quantity_printed", &stamp.quantity_printed);
    attrs.set("mint_condition", &stamp.mint_condition);
    attrs.set("unused", &stamp.unused);

    if let Some(meta) = stored_colnect {
        // Record that stored `stamps.catalog_code` was already fetched from SQLite so
        // `row_emit::resolve_heading_catalog_code()` never needs a per-stamp re-query.
        attrs.set("_db_catalog_code_loaded", "1");
        set_attr_if_non_empty(&mut attrs, "db_catalog_code", &meta.catalog_code);
        set_attr_if_non_empty(&mut attrs, "catalog_code", &meta.catalog_code);
        set_attr_if_non_empty(&mut attrs, "colnect_name", &meta.colnect_name);
        set_attr_if_non_empty(
            &mut attrs,
            "colnect_catalog_codes",
            &meta.colnect_catalog_codes,
        );
        set_attr_if_non_empty(&mut attrs, "colnect_width_mm", &meta.colnect_width);
        set_attr_if_non_empty(&mut attrs, "colnect_height_mm", &meta.colnect_height);
        set_attr_if_non_empty(&mut attrs, "colnect_format", &meta.colnect_format);
        set_attr_if_non_empty(&mut attrs, "colnect_emission", &meta.colnect_emission);
        set_attr_if_non_empty(&mut attrs, "colnect_printing", &meta.colnect_printing);
        set_attr_if_non_empty(&mut attrs, "colnect_paper", &meta.colnect_paper);
        set_attr_if_non_empty(&mut attrs, "colnect_gum", &meta.colnect_gum);
        set_attr_if_non_empty(&mut attrs, "colnect_expiry_date", &meta.colnect_expiry_date);
        set_attr_if_non_empty(&mut attrs, "colnect_print_run", &meta.colnect_print_run);
        set_attr_if_non_empty(&mut attrs, "colnect_face_value", &meta.colnect_face_value);
        set_attr_if_non_empty(&mut attrs, "colnect_currency", &meta.colnect_currency);
        set_attr_if_non_empty(&mut attrs, "colnect_colors", &meta.colnect_colors);
        set_attr_if_non_empty(&mut attrs, "colnect_parent_item", &meta.colnect_parent_item);
        set_attr_if_non_empty(&mut attrs, "colnect_variant", &meta.colnect_variant);
        set_attr_if_non_empty(
            &mut attrs,
            "colnect_overprint_variant",
            &meta.colnect_overprint_variant,
        );
        set_attr_if_non_empty(&mut attrs, "colnect_score", &meta.colnect_score);
        set_attr_if_non_empty(&mut attrs, "colnect_accuracy", &meta.colnect_accuracy);
        set_attr_if_non_empty(&mut attrs, "colnect_list", &meta.colnect_list);
        set_attr_if_non_empty(&mut attrs, "colnect_quantity", &meta.colnect_quantity);
        set_attr_if_non_empty(&mut attrs, "colnect_condition", &meta.colnect_condition);
        set_attr_if_non_empty(&mut attrs, "colnect_public_note", &meta.colnect_public_note);
        set_attr_if_non_empty(
            &mut attrs,
            "colnect_private_note",
            &meta.colnect_private_note,
        );
        set_attr_if_non_empty(&mut attrs, "colnect_ord_sg", &meta.colnect_ord_sg);
        set_attr_if_non_empty(&mut attrs, "native_style_json", &meta.native_style_json);
    }

    if let Some(colnect) = colnect_lookup {
        set_attr_if_missing(&mut attrs, "colnect_country", colnect.country.as_deref());
        set_attr_if_missing(
            &mut attrs,
            "colnect_page_url",
            colnect.colnect_link.as_deref(),
        );
        set_attr_if_missing(&mut attrs, "colnect_name", colnect.name.as_deref());
        set_attr_if_missing(
            &mut attrs,
            "colnect_watermark",
            colnect.watermark.as_deref(),
        );
        set_attr_if_missing(&mut attrs, "colnect_format", colnect.format.as_deref());
        set_attr_if_missing(&mut attrs, "colnect_emission", colnect.emission.as_deref());
        set_attr_if_missing(
            &mut attrs,
            "colnect_perforation",
            colnect.perforation.as_deref(),
        );
        set_attr_if_missing(&mut attrs, "colnect_printing", colnect.printing.as_deref());
        set_attr_if_missing(&mut attrs, "colnect_paper", colnect.paper.as_deref());
        set_attr_if_missing(&mut attrs, "colnect_gum", colnect.gum.as_deref());
        set_attr_if_missing(&mut attrs, "colnect_themes", colnect.themes.as_deref());
        set_attr_if_missing(
            &mut attrs,
            "colnect_description",
            colnect.description.as_deref(),
        );
        set_attr_if_missing(
            &mut attrs,
            "colnect_issued_on",
            colnect.issued_on.as_deref(),
        );
        set_attr_if_missing(
            &mut attrs,
            "colnect_expiry_date",
            colnect.expiry_date.as_deref(),
        );
        set_attr_if_missing(
            &mut attrs,
            "colnect_print_run",
            colnect.print_run.as_deref(),
        );
        set_attr_if_missing(
            &mut attrs,
            "colnect_face_value",
            colnect.face_value.as_deref(),
        );
        set_attr_if_missing(&mut attrs, "colnect_currency", colnect.currency.as_deref());
        set_attr_if_missing(&mut attrs, "colnect_colors", colnect.colors.as_deref());
        set_attr_if_missing(
            &mut attrs,
            "colnect_designers",
            colnect.designers.as_deref(),
        );
        set_attr_if_missing(&mut attrs, "colnect_printers", colnect.printers.as_deref());
        set_attr_if_missing(&mut attrs, "colnect_score", colnect.score.as_deref());
        set_attr_if_missing(&mut attrs, "colnect_accuracy", colnect.accuracy.as_deref());
        set_attr_if_missing(&mut attrs, "colnect_width_mm", colnect.width.as_deref());
        set_attr_if_missing(&mut attrs, "colnect_height_mm", colnect.height.as_deref());
        set_attr_if_missing(&mut attrs, "colnect_ord_mi", colnect.ord_mi.as_deref());
        set_attr_if_missing(&mut attrs, "colnect_ord_sn", colnect.ord_sn.as_deref());
        set_attr_if_missing(&mut attrs, "colnect_ord_yt", colnect.ord_yt.as_deref());
        set_attr_if_missing(&mut attrs, "colnect_ord_sg", colnect.ord_sg.as_deref());
        set_attr_if_missing(
            &mut attrs,
            "colnect_parent_item",
            colnect.parent_item.as_deref(),
        );
        set_attr_if_missing(&mut attrs, "colnect_variant", colnect.variant.as_deref());
        set_attr_if_missing(
            &mut attrs,
            "colnect_overprint_variant",
            colnect.overprint_variant.as_deref(),
        );
        set_attr_if_missing(&mut attrs, "colnect_list", colnect.list.as_deref());
        set_attr_if_missing(&mut attrs, "colnect_quantity", colnect.quantity.as_deref());
        set_attr_if_missing(
            &mut attrs,
            "colnect_condition",
            colnect.condition.as_deref(),
        );
        set_attr_if_missing(
            &mut attrs,
            "colnect_public_note",
            colnect.public_note.as_deref(),
        );
        set_attr_if_missing(
            &mut attrs,
            "colnect_private_note",
            colnect.private_note.as_deref(),
        );

        if attrs
            .get("colnect_catalog_codes")
            .map(|v| v.trim().is_empty())
            .unwrap_or(true)
            && !colnect.catalog_codes.is_empty()
        {
            let codes_str = colnect
                .catalog_codes
                .iter()
                .map(|(k, v)| format!("{}: {}", k, v))
                .collect::<Vec<_>>()
                .join(" | ");
            attrs.set("colnect_catalog_codes", &codes_str);
        }

        if attrs
            .get("catalog_number")
            .map(|v| v.trim().is_empty())
            .unwrap_or(true)
        {
            let raw_codes = colnect
                .catalog_codes
                .iter()
                .map(|(k, v)| format!("{}: {}", k, v))
                .collect::<Vec<_>>()
                .join(" | ");
            if let Some((catalog_type, catalog_number)) =
                crate::catalog::preferred_catalog_entry(&raw_codes, default_catalog_code)
            {
                attrs.set(
                    "catalog_number",
                    &crate::catalog::normalize_catalog_number(&catalog_number),
                );
                attrs.set("catalog_code", &catalog_type);
                if catalog_type == "sn"
                    && attrs
                        .get("scott_number")
                        .map(|v| v.trim().is_empty())
                        .unwrap_or(true)
                {
                    attrs.set(
                        "scott_number",
                        &crate::catalog::normalize_catalog_number(&catalog_number),
                    );
                }
            }
        }

        let explicit_catalog_code = attrs
            .get("catalog_code")
            .map(|v| crate::catalog::normalize_catalog_type(v))
            .filter(|v| !v.is_empty());
        let raw_catalog_codes = attrs
            .get("colnect_catalog_codes")
            .cloned()
            .unwrap_or_default();
        let current_catalog_number = attrs.get("catalog_number").cloned().unwrap_or_default();

        if !raw_catalog_codes.trim().is_empty() {
            if let Some(explicit_code) = explicit_catalog_code.as_deref() {
                if let Some((_, preferred_number)) =
                    crate::catalog::preferred_catalog_entry(&raw_catalog_codes, explicit_code)
                {
                    attrs.set(
                        "catalog_number",
                        &crate::catalog::normalize_catalog_number(&preferred_number),
                    );
                    attrs.set("catalog_code", explicit_code);
                }
            } else if !current_catalog_number.trim().is_empty() {
                let inferred_catalog_code = crate::catalog::infer_catalog_type_for_number(
                    &raw_catalog_codes,
                    &current_catalog_number,
                    default_catalog_code,
                );
                if !inferred_catalog_code.trim().is_empty() {
                    attrs.set("catalog_code", &inferred_catalog_code);
                }
            }
        }

        if attrs
            .get("scott_number")
            .map(|v| v.trim().is_empty())
            .unwrap_or(true)
            && let Some((_, scott_code)) = colnect
                .catalog_codes
                .iter()
                .find(|(catalog_type, _)| catalog_type == "Sn")
        {
            attrs.set("scott_number", scott_code);
        }
    }

    if attrs
        .get("catalog_number")
        .map(|v| v.trim().is_empty())
        .unwrap_or(true)
        && let Some(sg_number) = attrs.get("sg_number").cloned()
    {
        attrs.set("catalog_number", &sg_number);
    }
    if attrs
        .get("catalog_code")
        .map(|v| v.trim().is_empty())
        .unwrap_or(true)
    {
        attrs.set("catalog_code", default_catalog_code);
    }

    attrs.set("used", &stamp.used);
    attrs.set("month", &stamp.month);
    attrs.set("month_num", &stamp.month_num.to_string());
    attrs.set("day", &stamp.day);
    attrs.set("currency", &stamp.currency);
    attrs.set("watermark", &stamp.watermark);
    attrs.set("design", &stamp.design);
    attrs.set("engraving", &stamp.engraving);
    attrs.set("perforation", &stamp.perforation);

    Stamp {
        attrs,
        image_path: stamp.image_path.clone(),
        image_width_px: stamp.image_width_px,
        image_height_px: stamp.image_height_px,
        est_width_mm: None,
        est_height_mm: None,
    }
}

#[cfg(test)]
#[path = "stamp_loader_tests.rs"]
mod tests;
