use super::{Stamp, generator::helpers::fetch_and_filter_stamps_for_selection_with_catalog};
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
    let mut prepared = HashMap::new();
    for series in crate::db_utils::get_all_series(conn, None)? {
        let stamps = fetch_and_filter_stamps_for_selection_with_catalog(
            conn,
            &series,
            start_year,
            end_year,
            &default_catalog_code,
        )?;
        prepared.insert(series, stamps);
    }
    Ok(prepared)
}

/// Look up current-country choices using the same metadata precedence as generation.
pub fn colnect_pdf_options(conn: &Connection) -> rusqlite::Result<ColnectPdfOptions> {
    let prepared = load_stamps(conn, None, None)?;
    let collect = |key: &str| {
        let mut values = BTreeMap::new();
        for stamp in prepared.values().flatten() {
            let value = stamp.attrs.get(key).map(|v| v.trim()).unwrap_or("");
            let entry = values
                .entry(normalized(value))
                .or_insert_with(|| value.to_string());
            // Stable display spelling even when source records differ only in case.
            if value < entry.as_str() {
                *entry = value.to_string();
            }
        }
        values.into_values().collect()
    };
    Ok(ColnectPdfOptions {
        emission: collect("colnect_emission"),
        format: collect("colnect_format"),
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
