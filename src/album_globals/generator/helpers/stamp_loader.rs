//! SQLite stamp loading, year/selection filtering, and Colnect metadata hydration.

use crate::album_globals::structs::{GenericAttrs, Stamp};
use crate::colnect::db::{get_colnect_info, get_colnect_info_by_id};
use crate::db_utils::get_stamps_by_series;
use rusqlite::{Connection, OptionalExtension, Result as SqlResult};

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

fn row_to_stored_colnect_meta(row: &rusqlite::Row<'_>) -> SqlResult<StoredColnectMeta> {
    Ok(StoredColnectMeta {
        colnect_id: row.get(0)?,
        catalog_code: row.get(1)?,
        colnect_name: row.get(2)?,
        colnect_catalog_codes: row.get(3)?,
        colnect_width: row.get(4)?,
        colnect_height: row.get(5)?,
        colnect_format: row.get(6)?,
        colnect_emission: row.get(7)?,
        colnect_printing: row.get(8)?,
        colnect_paper: row.get(9)?,
        colnect_gum: row.get(10)?,
        colnect_expiry_date: row.get(11)?,
        colnect_print_run: row.get(12)?,
        colnect_face_value: row.get(13)?,
        colnect_currency: row.get(14)?,
        colnect_colors: row.get(15)?,
        colnect_parent_item: row.get(16)?,
        colnect_variant: row.get(17)?,
        colnect_overprint_variant: row.get(18)?,
        colnect_score: row.get(19)?,
        colnect_accuracy: row.get(20)?,
        colnect_list: row.get(21)?,
        colnect_quantity: row.get(22)?,
        colnect_condition: row.get(23)?,
        colnect_public_note: row.get(24)?,
        colnect_private_note: row.get(25)?,
        colnect_ord_sg: row.get(26)?,
        native_style_json: String::new(),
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

pub(crate) fn empty_stamp_stub() -> crate::db_utils::StampStub {
    crate::db_utils::StampStub {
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

pub(crate) fn load_stamp_stub_and_meta_by_rowid(
    conn: &Connection,
    rowid: i64,
) -> SqlResult<Option<(crate::db_utils::StampStub, StoredColnectMeta)>> {
    let stub_opt = conn
        .query_row(
            "SELECT year, month, month_num, day, sg_number, type, denomination, color, description,
                    stamps_issued, mint_condition, unused, used, letter_fdc, currency, image_path,
                    remote_image_url, original_image_url, image_width_px, image_height_px,
                    watermark, design, engraving, perforation, series, context, issue_location,
                    quantity_printed
             FROM stamps WHERE rowid = ?1",
            [rowid],
            |row| {
                Ok(crate::db_utils::StampStub {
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
            },
        )
        .optional()?;
    let Some(stub) = stub_opt else {
        return Ok(None);
    };
    let meta_sql = format!("SELECT {COLNECT_META_SELECT_COLUMNS} FROM stamps WHERE rowid = ?1");
    let mut meta = conn
        .query_row(&meta_sql, [rowid], row_to_stored_colnect_meta)
        .optional()
        .unwrap_or(None)
        .unwrap_or_default();
    if let Ok(Some(style_json)) = conn
        .query_row(
            "SELECT COALESCE(native_style_json, '') FROM stamps WHERE rowid = ?1",
            [rowid],
            |row| row.get::<_, String>(0),
        )
        .optional()
    {
        meta.native_style_json = style_json;
    }
    Ok(Some((stub, meta)))
}

fn load_stored_colnect_meta(
    conn: &Connection,
    stamp: &crate::db_utils::StampStub,
) -> SqlResult<Option<StoredColnectMeta>> {
    let meta_sql = format!(
        "SELECT {COLNECT_META_SELECT_COLUMNS}
         FROM stamps
         WHERE series = ?1
           AND year = ?2
           AND sg_number = ?3
         ORDER BY CASE WHEN image_path = ?4 THEN 0 ELSE 1 END, rowid DESC
         LIMIT 1"
    );
    conn.query_row(
        &meta_sql,
        [
            &stamp.series,
            &stamp.year.to_string(),
            &stamp.sg_number,
            &stamp.image_path,
        ],
        row_to_stored_colnect_meta,
    )
    .optional()
    .map(|opt| {
        opt.map(|mut meta| {
            if let Ok(Some(style_json)) = conn
                .query_row(
                    "SELECT COALESCE(native_style_json, '')
                     FROM stamps
                     WHERE series = ?1
                       AND year = ?2
                       AND sg_number = ?3
                     ORDER BY CASE WHEN image_path = ?4 THEN 0 ELSE 1 END, rowid DESC
                     LIMIT 1",
                    [
                        &stamp.series,
                        &stamp.year.to_string(),
                        &stamp.sg_number,
                        &stamp.image_path,
                    ],
                    |row| row.get::<_, String>(0),
                )
                .optional()
            {
                meta.native_style_json = style_json;
            }
            meta
        })
    })
}

fn set_attr_if_non_empty(attrs: &mut GenericAttrs, key: &str, value: &str) {
    if !value.trim().is_empty() {
        attrs.set(key, value);
    }
}

fn set_attr_if_missing(attrs: &mut GenericAttrs, key: &str, value: Option<String>) {
    let missing = attrs.get(key).map(|v| v.trim().is_empty()).unwrap_or(true);
    if missing
        && let Some(v) = value
        && !v.trim().is_empty()
    {
        attrs.set(key, &v);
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

pub(crate) fn fetch_and_filter_stamps_for_selection_with_catalog(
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
        true,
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
    // Fast path: when a single target year is requested, ask the DB helper
    // for that year directly to avoid loading full-series history.
    let mut stamps = if let (Some(sy), Some(ey)) = (start_year, end_year) {
        if sy > 0 && ey == sy {
            get_stamps_by_series(conn, series, &sy.to_string())?
        } else {
            get_stamps_by_series(conn, series, "0")?
        }
    } else {
        get_stamps_by_series(conn, series, "0")?
    };

    // Apply inclusive year filtering like the canonical generator.
    if let (Some(sy), Some(ey)) = (start_year, end_year) {
        if sy > 0 && ey < 9999 && sy <= ey {
            stamps.retain(|st| st.year >= sy && st.year <= ey);
        }
    } else if let Some(sy) = start_year {
        if sy > 0 {
            stamps.retain(|st| st.year >= sy);
        }
    } else if let Some(ey) = end_year
        && ey < 9999
    {
        stamps.retain(|st| st.year <= ey);
    }

    // Guard against mixed/legacy records where the series title carries an
    // explicit year (e.g. "1970 ...") that conflicts with row.year.
    // In ranged runs, trust the explicit series year for inclusion checks.
    if let (Some(sy), Some(ey)) = (start_year, end_year)
        && sy > 0
        && ey < 9999
        && sy <= ey
    {
        stamps.retain(|st| {
            if let Some(series_year) = leading_year_from_series(&st.series) {
                series_year >= sy && series_year <= ey
            } else {
                true
            }
        });
    }

    // Convert DB StampStub into the generator's Stamp type using the shared builder.
    let mut stamp_objs: Vec<Stamp> = Vec::new();
    for stamp in stamps {
        let stored_result = load_stored_colnect_meta(conn, &stamp);
        let stored_colnect = if strict_colnect {
            stored_result?
        } else {
            stored_result.ok().flatten()
        };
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

/// Build a generator [`Stamp`] from a [`crate::db_utils::StampStub`] and its stored
/// `stamps`-table Colnect metadata using the exact precedence and Colnect reference-table
/// enrichment rules used during album generation. Shared with the live Edit Stamp preview.
pub(crate) fn build_stamp_from_stub_and_meta(
    conn: &Connection,
    stamp: &crate::db_utils::StampStub,
    stored_colnect: Option<&StoredColnectMeta>,
    default_catalog_code: &str,
    has_colnect_table: bool,
    strict_colnect: bool,
) -> SqlResult<Stamp> {
    let mut attrs = GenericAttrs::new();
    attrs.set("year", &stamp.year.to_string());
    attrs.set("sg_number", &stamp.sg_number);
    attrs.set("type", &stamp.r#type);
    // Pin catalog_number to the stamps-table sg_number before any Colnect
    // enrichment runs. This ensures user edits made in the Review UI are
    // the source of truth for the STAMP_HEADING catalog number.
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

    let lookup_colnect_id = stored_colnect.map(|m| m.colnect_id.clone());
    if let Some(meta) = stored_colnect {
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

    // Enrich missing attributes from Colnect reference tables.
    let lookup_result = if !has_colnect_table {
        Ok(None)
    } else if let Some(cid) = lookup_colnect_id.filter(|id| !id.trim().is_empty()) {
        get_colnect_info_by_id(conn, &cid)
    } else {
        get_colnect_info(conn, &stamp.sg_number)
    };
    let colnect_lookup = if strict_colnect {
        lookup_result?
    } else {
        lookup_result.ok().flatten()
    };

    if let Some(colnect) = colnect_lookup {
        set_attr_if_missing(&mut attrs, "colnect_country", colnect.country);
        set_attr_if_missing(&mut attrs, "colnect_page_url", colnect.colnect_link);
        set_attr_if_missing(&mut attrs, "colnect_name", colnect.name);
        set_attr_if_missing(&mut attrs, "colnect_watermark", colnect.watermark);
        set_attr_if_missing(&mut attrs, "colnect_format", colnect.format);
        set_attr_if_missing(&mut attrs, "colnect_emission", colnect.emission);
        set_attr_if_missing(&mut attrs, "colnect_perforation", colnect.perforation);
        set_attr_if_missing(&mut attrs, "colnect_printing", colnect.printing);
        set_attr_if_missing(&mut attrs, "colnect_paper", colnect.paper);
        set_attr_if_missing(&mut attrs, "colnect_gum", colnect.gum);
        set_attr_if_missing(&mut attrs, "colnect_themes", colnect.themes);
        set_attr_if_missing(&mut attrs, "colnect_description", colnect.description);
        set_attr_if_missing(&mut attrs, "colnect_issued_on", colnect.issued_on);
        set_attr_if_missing(&mut attrs, "colnect_expiry_date", colnect.expiry_date);
        set_attr_if_missing(&mut attrs, "colnect_print_run", colnect.print_run);
        set_attr_if_missing(&mut attrs, "colnect_face_value", colnect.face_value);
        set_attr_if_missing(&mut attrs, "colnect_currency", colnect.currency);
        set_attr_if_missing(&mut attrs, "colnect_colors", colnect.colors);
        set_attr_if_missing(&mut attrs, "colnect_designers", colnect.designers);
        set_attr_if_missing(&mut attrs, "colnect_printers", colnect.printers);
        set_attr_if_missing(&mut attrs, "colnect_score", colnect.score);
        set_attr_if_missing(&mut attrs, "colnect_accuracy", colnect.accuracy);
        set_attr_if_missing(&mut attrs, "colnect_width_mm", colnect.width);
        set_attr_if_missing(&mut attrs, "colnect_height_mm", colnect.height);
        set_attr_if_missing(&mut attrs, "colnect_ord_mi", colnect.ord_mi);
        set_attr_if_missing(&mut attrs, "colnect_ord_sn", colnect.ord_sn);
        set_attr_if_missing(&mut attrs, "colnect_ord_yt", colnect.ord_yt);
        set_attr_if_missing(&mut attrs, "colnect_ord_sg", colnect.ord_sg);
        set_attr_if_missing(&mut attrs, "colnect_parent_item", colnect.parent_item);
        set_attr_if_missing(&mut attrs, "colnect_variant", colnect.variant);
        set_attr_if_missing(
            &mut attrs,
            "colnect_overprint_variant",
            colnect.overprint_variant,
        );
        set_attr_if_missing(&mut attrs, "colnect_list", colnect.list);
        set_attr_if_missing(&mut attrs, "colnect_quantity", colnect.quantity);
        set_attr_if_missing(&mut attrs, "colnect_condition", colnect.condition);
        set_attr_if_missing(&mut attrs, "colnect_public_note", colnect.public_note);
        set_attr_if_missing(&mut attrs, "colnect_private_note", colnect.private_note);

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

    Ok(Stamp {
        attrs,
        image_path: stamp.image_path.clone(),
        image_width_px: stamp.image_width_px,
        image_height_px: stamp.image_height_px,
        est_width_mm: None,
        est_height_mm: None,
    })
}
