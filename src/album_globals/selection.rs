use super::{Stamp, generator::helpers::fetch_all_stamps_grouped_by_series};
use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};

/// PDF-only metadata selection. Empty lists mean All; an empty value means unknown.
#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ColnectPdfFilters {
    #[serde(default)]
    pub emission: Vec<String>,
    #[serde(default)]
    pub format: Vec<String>,
}

fn normalized(value: &str) -> String {
    value.trim().to_lowercase()
}

impl ColnectPdfFilters {
    /// Reject excessively large selections before loading country data.
    pub fn validate(&self) -> Result<(), String> {
        for values in [&self.emission, &self.format] {
            if values.len() > 100 || values.iter().any(|value| value.len() > 512) {
                return Err(
                    "PDF filters support at most 100 values per field, each at most 512 bytes."
                        .into(),
                );
            }
        }
        Ok(())
    }

    /// Whether both fields include all records.
    pub fn is_all(&self) -> bool {
        self.emission.is_empty() && self.format.is_empty()
    }

    /// Match OR within a field and AND across fields, independent of display toggles.
    pub fn matches(&self, stamp: &Stamp) -> bool {
        [
            (&self.emission, "colnect_emission"),
            (&self.format, "colnect_format"),
        ]
        .iter()
        .all(|(values, key)| {
            let actual = normalized(stamp.attrs.get(key).map(String::as_str).unwrap_or(""));
            values.is_empty() || values.iter().any(|value| normalized(value) == actual)
        })
    }
}

/// Dynamic values resolved from records eligible for this country's album output.
#[derive(Debug, Serialize)]
pub struct ColnectPdfOptions {
    pub emission: Vec<String>,
    pub format: Vec<String>,
}

pub(crate) type PreparedPdfStamps = HashMap<String, Vec<Stamp>>;

fn load_stamps(
    conn: &Connection,
    start_year: Option<i32>,
    end_year: Option<i32>,
) -> rusqlite::Result<PreparedPdfStamps> {
    let default_catalog_code =
        crate::config::load_effective_config("config.toml").effective_default_catalog_code();
    let all_series = crate::db_utils::get_all_series(conn, None)?;
    let mut grouped = fetch_all_stamps_grouped_by_series(
        conn,
        start_year,
        end_year,
        &default_catalog_code,
        true,
    )?;
    let mut prepared = HashMap::with_capacity(all_series.len());
    for series in all_series {
        let stamps = grouped.remove(&series).unwrap_or_default();
        prepared.insert(series, stamps);
    }
    Ok(prepared)
}

fn record_option_value(values: &mut BTreeMap<String, String>, raw: &str) {
    let value = raw.trim();
    let entry = values
        .entry(normalized(value))
        .or_insert_with(|| value.to_string());
    // Stable display spelling even when source records differ only in case.
    if value < entry.as_str() {
        *entry = value.to_string();
    }
}

struct ColnectOptionIndex {
    by_id: HashMap<String, (String, String)>,
    by_sg: HashMap<String, (String, String)>,
    /// Lazily sorted by `sg_number.len()` ascending for SG variant prefix fallback
    /// (e.g. `944` -> `944a`), matching `crate::colnect::db::get_colnect_info`.
    by_sg_variants: Vec<(String, String, String)>,
    variants_sorted: bool,
}

impl ColnectOptionIndex {
    fn load(conn: &Connection) -> rusqlite::Result<Self> {
        let mut stmt = conn.prepare(
            "SELECT COALESCE(colnect_id, ''),
                    COALESCE(sg_number, ''),
                    COALESCE(emission, ''),
                    COALESCE(format, '')
             FROM colnect_stamps",
        )?;
        let rows = stmt.query_map([], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, String>(3)?,
            ))
        })?;

        let mut by_id = HashMap::new();
        let mut by_sg = HashMap::new();
        let mut by_sg_variants = Vec::new();
        for row in rows {
            let (colnect_id, sg_number, emission, format) = row?;
            if !colnect_id.is_empty() {
                by_id
                    .entry(colnect_id)
                    .or_insert_with(|| (emission.clone(), format.clone()));
            }
            if !sg_number.is_empty() {
                by_sg
                    .entry(sg_number.clone())
                    .or_insert_with(|| (emission.clone(), format.clone()));
                by_sg_variants.push((sg_number, emission, format));
            }
        }

        Ok(Self {
            by_id,
            by_sg,
            by_sg_variants,
            variants_sorted: false,
        })
    }

    fn lookup(&mut self, colnect_id: &str, sg_number: &str) -> Option<(&str, &str)> {
        if !colnect_id.trim().is_empty() {
            return self
                .by_id
                .get(colnect_id)
                .map(|(em, fmt)| (em.as_str(), fmt.as_str()));
        }
        if let Some((em, fmt)) = self.by_sg.get(sg_number) {
            return Some((em.as_str(), fmt.as_str()));
        }
        if !self.variants_sorted {
            self.by_sg_variants
                .sort_by_key(|(sg, _, _)| sg.chars().count());
            self.variants_sorted = true;
        }
        let mut checked = 0usize;
        for (csg, em, fmt) in &self.by_sg_variants {
            if csg.len() <= sg_number.len() || !csg.is_char_boundary(sg_number.len()) {
                continue;
            }
            if !csg[..sg_number.len()].eq_ignore_ascii_case(sg_number) {
                continue;
            }
            checked += 1;
            let suffix = &csg[sg_number.len()..];
            if suffix.starts_with(|c: char| !c.is_ascii_digit()) {
                return Some((em.as_str(), fmt.as_str()));
            }
            if checked >= 20 {
                break;
            }
        }
        None
    }
}

/// Look up current-country choices using the same metadata precedence as generation.
///
/// Uses a targeted SQL scan over `stamps` (plus a single bulk load of `colnect_stamps`
/// only when at least one stamp needs fallback metadata), avoiding the full per-series /
/// per-stamp hydration of `load_stamps()`.
pub fn colnect_pdf_options(conn: &Connection) -> rusqlite::Result<ColnectPdfOptions> {
    let has_colnect_table = conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type='table' AND name='colnect_stamps')",
        [],
        |row| row.get::<_, bool>(0),
    )?;

    let mut stamp_rows = Vec::new();
    let mut needs_colnect_fallback = false;
    {
        let mut stmt = conn.prepare(
            "SELECT COALESCE(colnect_id, ''),
                    COALESCE(sg_number, ''),
                    COALESCE(colnect_emission, ''),
                    COALESCE(colnect_format, '')
             FROM stamps
             WHERE series IS NOT NULL",
        )?;
        let rows = stmt.query_map([], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, String>(3)?,
            ))
        })?;
        for row in rows {
            let (colnect_id, sg_number, emission, format) = row?;
            if emission.trim().is_empty() || format.trim().is_empty() {
                needs_colnect_fallback = true;
            }
            stamp_rows.push((colnect_id, sg_number, emission, format));
        }
    }

    // Preserve broken-reference-schema detection when `colnect_stamps` is present
    // (mirrors `hydrate_catalog_codes` in full stamp loading).
    if has_colnect_table && !stamp_rows.is_empty() {
        let _ = conn.prepare("SELECT 1 FROM colnect_catalog_codes LIMIT 1")?;
    }

    let mut colnect_index = if has_colnect_table && needs_colnect_fallback {
        Some(ColnectOptionIndex::load(conn)?)
    } else {
        None
    };

    let mut emissions = BTreeMap::new();
    let mut formats = BTreeMap::new();
    for (colnect_id, sg_number, stored_emission, stored_format) in &stamp_rows {
        let mut emission = stored_emission.trim();
        let mut format = stored_format.trim();
        if (emission.is_empty() || format.is_empty())
            && let Some(index) = colnect_index.as_mut()
            && let Some((fb_emission, fb_format)) = index.lookup(colnect_id, sg_number)
        {
            if emission.is_empty() && !fb_emission.trim().is_empty() {
                emission = fb_emission.trim();
            }
            if format.is_empty() && !fb_format.trim().is_empty() {
                format = fb_format.trim();
            }
        }
        record_option_value(&mut emissions, emission);
        record_option_value(&mut formats, format);
    }

    Ok(ColnectPdfOptions {
        emission: emissions.into_values().collect(),
        format: formats.into_values().collect(),
    })
}

pub(crate) fn prepare_pdf_stamps(
    conn: &Connection,
    filters: &ColnectPdfFilters,
    start_year: Option<i32>,
    end_year: Option<i32>,
) -> Result<PreparedPdfStamps, String> {
    filters.validate()?;
    let mut prepared = load_stamps(conn, start_year, end_year)
        .map_err(|error| format!("Failed to load PDF selection: {error}"))?;
    for stamps in prepared.values_mut() {
        stamps.retain(|stamp| filters.matches(stamp));
    }
    if prepared.values().all(Vec::is_empty) {
        return Err(
            "No stamps match these PDF filters and years. Previous output was not changed.".into(),
        );
    }
    Ok(prepared)
}

#[cfg(test)]
#[path = "selection_tests.rs"]
mod tests;
