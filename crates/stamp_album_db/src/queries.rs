use crate::models::{StampCountrySeriesRow, StampStub};
use rusqlite::{Connection, Result, params};

/// Return stamps for a given series and optional positive year (`"0"` or empty returns all years).
pub fn get_stamps_by_series(conn: &Connection, series: &str, year: &str) -> Result<Vec<StampStub>> {
    let target_year = year.trim().parse::<i32>().ok().filter(|&y| y > 0);
    let base_select = "SELECT year, month, month_num, day, sg_number, type, '' as stamp_type, denomination, color, description, '' as desc, '' as catalog_num, stamps_issued, mint_condition, unused, used, letter_fdc, currency, image_path, remote_image_url, original_image_url, image_width_px, image_height_px, watermark, design, engraving, perforation, series, context, issue_location, quantity_printed, 0 as multi_perf FROM stamps";
    let row_mapper = |row: &rusqlite::Row<'_>| -> Result<StampStub> {
        Ok(StampStub {
            year: row.get::<_, Option<i32>>(0)?.unwrap_or_default(),
            month: row.get::<_, Option<String>>(1)?.unwrap_or_default(),
            month_num: row.get::<_, Option<i32>>(2)?.unwrap_or_default(),
            day: row.get::<_, Option<String>>(3)?.unwrap_or_default(),
            sg_number: row.get::<_, Option<String>>(4)?.unwrap_or_default(),
            r#type: row.get::<_, Option<String>>(5)?.unwrap_or_default(),
            stamp_type: row.get::<_, Option<String>>(6)?.unwrap_or_default(),
            denomination: row.get::<_, Option<String>>(7)?.unwrap_or_default(),
            color: row.get::<_, Option<String>>(8)?.unwrap_or_default(),
            description: row.get::<_, Option<String>>(9)?.unwrap_or_default(),
            desc: row.get::<_, Option<String>>(10)?.unwrap_or_default(),
            catalog_num: row.get::<_, Option<String>>(11)?.unwrap_or_default(),
            stamps_issued: row.get::<_, Option<String>>(12)?.unwrap_or_default(),
            mint_condition: row.get::<_, Option<String>>(13)?.unwrap_or_default(),
            unused: row.get::<_, Option<String>>(14)?.unwrap_or_default(),
            used: row.get::<_, Option<String>>(15)?.unwrap_or_default(),
            letter_fdc: row.get::<_, Option<String>>(16)?.unwrap_or_default(),
            currency: row.get::<_, Option<String>>(17)?.unwrap_or_default(),
            image_path: row.get::<_, Option<String>>(18)?.unwrap_or_default(),
            remote_image_url: row.get::<_, Option<String>>(19)?.unwrap_or_default(),
            original_image_url: row.get::<_, Option<String>>(20)?.unwrap_or_default(),
            image_width_px: row.get::<_, Option<i32>>(21)?,
            image_height_px: row.get::<_, Option<i32>>(22)?,
            watermark: row.get::<_, Option<String>>(23)?.unwrap_or_default(),
            design: row.get::<_, Option<String>>(24)?.unwrap_or_default(),
            engraving: row.get::<_, Option<String>>(25)?.unwrap_or_default(),
            perforation: row.get::<_, Option<String>>(26)?.unwrap_or_default(),
            series: row.get::<_, Option<String>>(27)?.unwrap_or_default(),
            context: row.get::<_, Option<String>>(28)?.unwrap_or_default(),
            issue_location: row.get::<_, Option<String>>(29)?.unwrap_or_default(),
            quantity_printed: row.get::<_, Option<String>>(30)?.unwrap_or_default(),
            multi_perf: row.get::<_, i32>(31)? != 0,
        })
    };
    let mut results = Vec::new();
    if let Some(y) = target_year {
        let mut stmt = conn.prepare(&format!(
            "{base_select} WHERE series = ?1 AND year = ?2 ORDER BY year, sg_number"
        ))?;
        let stamp_iter = stmt.query_map(params![series, y], row_mapper)?;
        for s in stamp_iter {
            results.push(s?);
        }
    } else {
        let mut stmt = conn.prepare(&format!(
            "{base_select} WHERE series = ?1 ORDER BY year, sg_number"
        ))?;
        let stamp_iter = stmt.query_map(params![series], row_mapper)?;
        for s in stamp_iter {
            results.push(s?);
        }
    }
    Ok(results)
}

/// Return all series names.
pub fn get_all_series(conn: &Connection) -> Result<Vec<String>> {
    let mut stmt = conn.prepare(
        "SELECT DISTINCT series FROM stamps WHERE series IS NOT NULL AND series != '' ORDER BY series"
    )?;
    let rows = stmt.query_map([], |r| r.get::<_, String>(0))?;
    let mut res = Vec::new();
    for s in rows {
        res.push(s?);
    }
    Ok(res)
}

pub fn get_stamps_by_country_series(
    conn: &Connection,
    country: &str,
    series: &str,
) -> Result<Vec<StampCountrySeriesRow>> {
    let mut stmt = conn.prepare(
        "SELECT id, country, series, year, month, month_num, day, description, image_path, remote_image_url, perforation, context FROM stamps WHERE country = ?1 AND series = ?2 ORDER BY year, sg_number"
    )?;
    let stamp_iter = stmt.query_map(params![country, series], |row| {
        Ok((
            row.get(0)?,              // id
            row.get(1)?,              // country
            row.get(2)?,              // series
            row.get(3)?,              // year
            row.get(4)?,              // month
            row.get::<_, i32>(5)?,    // month_num
            row.get(6)?,              // day
            row.get::<_, String>(7)?, // description
            row.get(8)?,              // image_path
            row.get(9)?,              // remote_image_url
            row.get(10)?,             // perforation
            row.get(11)?,             // context
        ))
    })?;
    let mut results = Vec::new();
    for stamp in stamp_iter {
        results.push(stamp?);
    }
    Ok(results)
}
