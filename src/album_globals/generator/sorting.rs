//! Stamp and series sorting comparators for album page ordering.

use super::dedupe::parse_sort_day;
use crate::album_globals::structs::Stamp;

pub(super) fn parse_catalog_sort_key(raw: &str) -> (Option<i64>, String, String) {
    let trimmed = raw.trim();
    let mut end = 0usize;
    for (idx, ch) in trimmed.char_indices() {
        if ch.is_ascii_digit() {
            end = idx + ch.len_utf8();
        } else {
            break;
        }
    }

    if end == 0 {
        (
            None,
            trimmed.to_ascii_lowercase(),
            trimmed.to_ascii_lowercase(),
        )
    } else {
        let head = trimmed[..end].parse::<i64>().ok();
        let tail = trimmed[end..].trim().to_ascii_lowercase();
        (head, tail, trimmed.to_ascii_lowercase())
    }
}

pub(super) fn cmp_catalog_code(a: &Stamp, b: &Stamp) -> std::cmp::Ordering {
    let a_code = a
        .attrs
        .get("catalog_number")
        .or_else(|| a.attrs.get("sg_number"))
        .or_else(|| a.attrs.get("scott_number"))
        .map(|s| s.as_str())
        .unwrap_or("");
    let b_code = b
        .attrs
        .get("catalog_number")
        .or_else(|| b.attrs.get("sg_number"))
        .or_else(|| b.attrs.get("scott_number"))
        .map(|s| s.as_str())
        .unwrap_or("");
    let (a_num, a_suffix, a_norm) = parse_catalog_sort_key(a_code);
    let (b_num, b_suffix, b_norm) = parse_catalog_sort_key(b_code);
    match (a_num, b_num) {
        (Some(an), Some(bn)) => {
            let num_cmp = an.cmp(&bn);
            if num_cmp != std::cmp::Ordering::Equal {
                return num_cmp;
            }
            let a_empty = a_suffix.is_empty();
            let b_empty = b_suffix.is_empty();
            if a_empty != b_empty {
                return if a_empty {
                    std::cmp::Ordering::Less
                } else {
                    std::cmp::Ordering::Greater
                };
            }
            a_suffix.cmp(&b_suffix).then_with(|| a_norm.cmp(&b_norm))
        }
        (Some(_), None) => std::cmp::Ordering::Less,
        (None, Some(_)) => std::cmp::Ordering::Greater,
        (None, None) => a_norm.cmp(&b_norm),
    }
}

pub(super) fn sort_stamps_by_mode(stamps: &mut [Stamp], mode: &str) {
    let cmp_year = |a: &Stamp, b: &Stamp| -> std::cmp::Ordering {
        let ay = a
            .attrs
            .get("year")
            .and_then(|v| v.trim().parse::<i32>().ok())
            .unwrap_or(0);
        let by = b
            .attrs
            .get("year")
            .and_then(|v| v.trim().parse::<i32>().ok())
            .unwrap_or(0);
        ay.cmp(&by)
    };

    let cmp_date = |a: &Stamp, b: &Stamp| -> std::cmp::Ordering {
        let am = a
            .attrs
            .get("month_num")
            .and_then(|v| v.trim().parse::<i32>().ok())
            .unwrap_or(0);
        let bm = b
            .attrs
            .get("month_num")
            .and_then(|v| v.trim().parse::<i32>().ok())
            .unwrap_or(0);
        let month_cmp = am.cmp(&bm);
        if month_cmp != std::cmp::Ordering::Equal {
            return month_cmp;
        }
        let ad = parse_sort_day(a.attrs.get("day"));
        let bd = parse_sort_day(b.attrs.get("day"));
        ad.cmp(&bd)
    };

    let cmp_series = |a: &Stamp, b: &Stamp| -> std::cmp::Ordering {
        let aser = a
            .attrs
            .get("series")
            .map(|s| s.to_ascii_lowercase())
            .unwrap_or_default();
        let bser = b
            .attrs
            .get("series")
            .map(|s| s.to_ascii_lowercase())
            .unwrap_or_default();
        aser.cmp(&bser)
    };

    let cmp_colnect_id = |a: &Stamp, b: &Stamp| -> std::cmp::Ordering {
        let acid = a
            .attrs
            .get("colnect_id")
            .map(|s| s.to_ascii_lowercase())
            .unwrap_or_default();
        let bcid = b
            .attrs
            .get("colnect_id")
            .map(|s| s.to_ascii_lowercase())
            .unwrap_or_default();
        acid.cmp(&bcid)
    };

    let cmp_rowid = |a: &Stamp, b: &Stamp| -> std::cmp::Ordering {
        let ar = a
            .attrs
            .get("rowid")
            .and_then(|v| v.trim().parse::<i64>().ok())
            .unwrap_or(0);
        let br = b
            .attrs
            .get("rowid")
            .and_then(|v| v.trim().parse::<i64>().ok())
            .unwrap_or(0);
        ar.cmp(&br)
    };

    stamps.sort_by(|a, b| {
        match mode {
            "rowid" => {
                let r = cmp_rowid(a, b);
                if r != std::cmp::Ordering::Equal {
                    r
                } else {
                    cmp_catalog_code(a, b)
                }
            }
            "colnect_id" => {
                let r = cmp_colnect_id(a, b);
                if r != std::cmp::Ordering::Equal {
                    r
                } else {
                    cmp_catalog_code(a, b)
                }
            }
            "catalog" => {
                let r = cmp_catalog_code(a, b);
                if r != std::cmp::Ordering::Equal {
                    r
                } else {
                    cmp_rowid(a, b)
                }
            }
            "year_catalog" => {
                let r = cmp_year(a, b);
                if r != std::cmp::Ordering::Equal {
                    return r;
                }
                let r = cmp_catalog_code(a, b);
                if r != std::cmp::Ordering::Equal {
                    r
                } else {
                    cmp_rowid(a, b)
                }
            }
            "series_catalog" => {
                let r = cmp_series(a, b);
                if r != std::cmp::Ordering::Equal {
                    return r;
                }
                let r = cmp_catalog_code(a, b);
                if r != std::cmp::Ordering::Equal {
                    r
                } else {
                    cmp_rowid(a, b)
                }
            }
            "series_date_catalog" => {
                let r = cmp_series(a, b);
                if r != std::cmp::Ordering::Equal {
                    return r;
                }
                let r = cmp_date(a, b);
                if r != std::cmp::Ordering::Equal {
                    return r;
                }
                let r = cmp_catalog_code(a, b);
                if r != std::cmp::Ordering::Equal {
                    r
                } else {
                    cmp_rowid(a, b)
                }
            }
            _ => {
                // "year_series_date_catalog" (default)
                let r = cmp_year(a, b);
                if r != std::cmp::Ordering::Equal {
                    return r;
                }
                let r = cmp_series(a, b);
                if r != std::cmp::Ordering::Equal {
                    return r;
                }
                let r = cmp_date(a, b);
                if r != std::cmp::Ordering::Equal {
                    return r;
                }
                let r = cmp_catalog_code(a, b);
                if r != std::cmp::Ordering::Equal {
                    r
                } else {
                    cmp_rowid(a, b)
                }
            }
        }
    });
}
