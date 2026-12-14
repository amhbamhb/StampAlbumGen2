//! Stamp normalization, date key extraction, and deduplication fingerprints.

use crate::album_globals::structs::Stamp;
use crate::album_utils::clean_text;

pub(super) fn json_escape(s: &str) -> String {
    s.replace('\\', "\\\\")
        .replace('"', "\\\"")
        .replace('\n', "\\n")
        .replace('\r', "\\r")
}

pub(super) fn normalize_denom(v: &str) -> String {
    v.to_ascii_lowercase()
        .replace([' ', '\t', '\n', '\r'], "")
        .replace("\u{a0}", "")
}

pub(super) fn normalize_digits(v: &str) -> String {
    v.chars().filter(|c| c.is_ascii_digit()).collect()
}

pub(super) fn parse_sort_day(v: Option<&String>) -> i32 {
    let Some(raw) = v else {
        return 0;
    };

    let trimmed = raw.trim();
    let digits: String = trimmed.chars().take_while(|c| c.is_ascii_digit()).collect();
    digits.parse::<i32>().unwrap_or(0)
}

pub(super) fn stamp_date_key(stamp: &Stamp) -> String {
    let year = stamp
        .attrs
        .get("year")
        .map(|s| normalize_digits(s))
        .unwrap_or_default();
    let month = stamp
        .attrs
        .get("month_num")
        .map(|s| normalize_digits(s))
        .unwrap_or_default();
    let day = stamp
        .attrs
        .get("day")
        .map(|s| normalize_digits(s))
        .unwrap_or_default();
    if !year.is_empty() {
        format!(
            "{}-{:0>2}-{:0>2}",
            year,
            if month.is_empty() { "0" } else { &month },
            if day.is_empty() { "0" } else { &day }
        )
    } else {
        String::new()
    }
}

pub(super) fn stamp_dedupe_fingerprints(stamp: &Stamp) -> Vec<String> {
    let year = stamp
        .attrs
        .get("year")
        .map(|s| normalize_digits(s))
        .unwrap_or_default();
    let date = stamp_date_key(stamp);
    let denom = normalize_denom(
        stamp
            .attrs
            .get("denomination")
            .map(|s| s.as_str())
            .unwrap_or(""),
    );
    let issued = normalize_digits(
        stamp
            .attrs
            .get("stamps_issued")
            .map(|s| s.as_str())
            .unwrap_or(""),
    );

    let mut keys = Vec::new();
    if !year.is_empty() && !date.is_empty() && !denom.is_empty() && !issued.is_empty() {
        keys.push(format!(
            "y:{}|d:{}|den:{}|iss:{}",
            year, date, denom, issued
        ));
    }
    if !year.is_empty() && !denom.is_empty() && !issued.is_empty() {
        keys.push(format!("y:{}|den:{}|iss:{}", year, denom, issued));
    }
    keys
}

pub(super) fn strip_bracket_tags(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut in_tag = false;
    for ch in input.chars() {
        if ch == '[' {
            in_tag = true;
            continue;
        }
        if in_tag {
            if ch == ']' {
                in_tag = false;
            }
            continue;
        }
        out.push(ch);
    }
    out
}

pub(super) fn normalize_for_text_dedupe(input: &str) -> String {
    let cleaned = clean_text(&strip_bracket_tags(input)).to_ascii_lowercase();
    let mut out = String::with_capacity(cleaned.len());
    let mut prev_space = false;
    for ch in cleaned.chars() {
        let keep = ch.is_ascii_alphanumeric() || ch.is_ascii_whitespace();
        let normalized = if keep { ch } else { ' ' };
        if normalized.is_ascii_whitespace() {
            if !prev_space {
                out.push(' ');
                prev_space = true;
            }
        } else {
            out.push(normalized);
            prev_space = false;
        }
    }
    out.trim().to_string()
}

pub(super) fn is_effectively_duplicate_text(base_text: &str, candidate_text: &str) -> bool {
    let base = normalize_for_text_dedupe(base_text);
    let candidate = normalize_for_text_dedupe(candidate_text);
    if base.is_empty() || candidate.is_empty() {
        return false;
    }
    if base == candidate {
        return true;
    }
    // Avoid false positives on short labels/phrases.
    if base.len() < 32 || candidate.len() < 32 {
        return false;
    }
    base.contains(&candidate) || candidate.contains(&base)
}

pub fn is_real_image_path(image_path: &str) -> bool {
    let p = image_path.trim().to_ascii_lowercase();
    !p.is_empty() && !p.contains("no_image")
}
