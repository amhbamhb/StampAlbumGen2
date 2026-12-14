use std::collections::HashMap;

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct CatalogFamilyOption {
    pub code: String,
    pub label: String,
    pub count: u64,
}

const DEFAULT_CATALOG_FAMILIES: &[(&str, &str, u64)] = &[
    ("afa", "AFA number", 117_404),
    ("afm", "Afinsa-Mundifil", 17_227),
    ("ank", "ANK", 8_320),
    ("barefoot", "Barefoot", 18_178),
    ("belaruspost", "Belarus post Inc.", 2_534),
    ("belgium", "Belgium", 26_789),
    ("bertossa", "Bertossa", 2_689),
    ("bolaffi", "Bolaffi", 2_354),
    ("bw", "Brusden-White", 1_319),
    ("bustamante", "Bustamante", 2_952),
    ("campbellpaterson", "Campbell Paterson", 6_975),
    ("cps", "Chilean Philatelic Society", 3_018),
    ("css", "China Stamp Society", 3_271),
    ("ciardi", "Ciardi", 7_451),
    ("col", "Colnect codes", 449_649),
    ("croatianpost", "Croatian post Inc.", 1_648),
    ("dainippon", "Dai Nippon", 1_610),
    ("durland", "Durland", 7_995),
    ("edifil", "Edifil", 15_019),
    ("facit", "Facit", 7_964),
    ("farahbakhsh", "Farahbakhsh", 4_292),
    ("forbin", "Forbin", 9_104),
    ("gotigjalil", "G\u{00f6}tig and Jalil", 5_772),
    ("gz", "Gz (Cefiloza)", 9_869),
    ("hectormena", "Hector Mena", 202),
    ("hibernian", "Hibernian", 3_104),
    ("iscmalaysia", "ISC Malaysia", 5_179),
    ("isfila", "\u{0130}sfila", 2_269),
    ("ipf", "Israel Philatelic Federation", 2_256),
    ("karamitsos", "Karamitsos", 5_526),
    ("lapefinland", "LaPe Finland", 5_046),
    ("leotemprano", "Leo Temprano", 3_336),
    ("markapmr", "Markapmr.ru", 1_681),
    ("maury", "Maury", 1_759),
    ("mi", "Michel", 1_127_690),
    ("ngo", "Ngo", 1_753),
    ("nilepost", "Nile Post", 164),
    ("nor", "Norgeskatalogen", 3_079),
    ("nvp", "NVPH", 18_985),
    ("philaindia", "Phila-India", 95),
    ("phh", "Philatelia Hungarica Catalog", 24_475),
    ("pofis", "POFIS", 14_009),
    ("pol", "Polish Stamps Catalog (Fischer)", 13_603),
    ("rhm", "RHM", 6_129),
    ("romfilatelia", "Romfilatelia", 7_453),
    ("sakura", "Sakura", 14_636),
    ("sassone", "Sassone", 18_783),
    ("sevenseas", "Seven Seas Stamps", 15_554),
    ("sfk", "SFK Serbia", 2_820),
    ("siddiqui", "Siddiqui Catalogue", 1_644),
    ("slovenika", "Slovenika", 2_270),
    ("soloviev", "Soloviev", 7_516),
    ("safrican", "South African Stamp Catalog", 3_640),
    ("sn", "Scott Number", 814_800),
    ("sg", "Stanley Gibbons", 706_535),
    ("sw", "StampWorld", 0),
    ("thaistamp", "Thai Stamp Catalogue", 3_615),
    ("ukrposhta", "Ukrposhta", 3_707),
    ("un", "Unificato", 169_470),
    ("vandam", "Van Dam", 2_619),
    ("wad", "WADP Numbering System - WNS", 91_196),
    ("wsp", "World Stamps Project", 3_152),
    ("yang", "Yang", 871),
    ("yt", "Yvert et Tellier", 927_763),
    ("zagorskiy", "Zagorskiy", 14_287),
    ("zimbrul", "Zimbrul Carpatin", 1_567),
    ("zonnebloem", "Zonnebloem", 4_948),
    ("zum", "Zumstein", 8_605),
];

pub fn default_catalog_family_options() -> Vec<CatalogFamilyOption> {
    DEFAULT_CATALOG_FAMILIES
        .iter()
        .map(|(code, label, count)| CatalogFamilyOption {
            code: (*code).to_string(),
            label: (*label).to_string(),
            count: *count,
        })
        .collect()
}

pub fn parse_configured_catalog_family_options(entries: &[String]) -> Vec<CatalogFamilyOption> {
    let mut parsed = Vec::new();
    for raw in entries {
        let line = raw.trim();
        if line.is_empty() {
            continue;
        }
        let mut parts = line.split('|').map(str::trim);
        let code = parts.next().unwrap_or_default().to_ascii_lowercase();
        let label = parts.next().unwrap_or_default();
        if code.is_empty() || label.is_empty() {
            continue;
        }
        let count = parts
            .next()
            .map(|c| c.replace(',', "").parse::<u64>().unwrap_or(0))
            .unwrap_or(0);
        parsed.push(CatalogFamilyOption {
            code,
            label: label.to_string(),
            count,
        });
    }
    parsed
}

pub fn build_catalog_family_registry(configured: &[String]) -> Vec<CatalogFamilyOption> {
    let mut merged: HashMap<String, CatalogFamilyOption> =
        HashMap::with_capacity(DEFAULT_CATALOG_FAMILIES.len() + configured.len());
    for item in default_catalog_family_options() {
        merged.insert(item.code.clone(), item);
    }
    for item in parse_configured_catalog_family_options(configured) {
        merged.insert(item.code.clone(), item);
    }
    let mut out: Vec<CatalogFamilyOption> = merged.into_values().collect();
    out.sort_by(|a, b| {
        b.count
            .cmp(&a.count)
            .then_with(|| a.label.to_lowercase().cmp(&b.label.to_lowercase()))
            .then_with(|| a.code.cmp(&b.code))
    });
    out
}

pub fn normalize_catalog_type(code: &str) -> String {
    let normalized = code.trim().to_ascii_lowercase();
    match normalized.as_str() {
        "stampworld" | "sw" => "sw".to_string(),
        "stanleygibbons" | "stanley_gibbons" | "sg" => "sg".to_string(),
        // Colnect stores "Pol" for the Polish Fischer catalog; UI uses "fischer"
        "pol" | "fischer" => "pol".to_string(),
        // Colnect stores "Nor" for Norgeskatalogen; UI uses "norgeskatalogen"
        "nor" | "norgeskatalogen" => "nor".to_string(),
        // Colnect stores "Zum" for Zumstein; UI uses "zumstein"
        "zum" | "zumstein" => "zum".to_string(),
        _ => normalized,
    }
}

pub fn catalog_display_name(code: &str) -> &'static str {
    match normalize_catalog_type(code).as_str() {
        // Major international catalogs
        "sn" => "Scott",
        "sg" => "Stanley Gibbons",
        "sw" => "StampWorld",
        "mi" => "Michel",
        "yt" => "Yvert et Tellier",
        "un" => "Unificato",
        "col" => "Colnect",
        "wad" => "WADP",
        // Regional / national catalogs
        "afa" => "AFA",
        "afm" => "Afinsa-Mundifil",
        "ank" => "ANK",
        "barefoot" => "Barefoot",
        "belaruspost" => "Belarus Post",
        "belgium" => "Belgium",
        "bertossa" => "Bertossa",
        "bolaffi" => "Bolaffi",
        "bw" => "Brusden-White",
        "bustamante" => "Bustamante",
        "campbellpaterson" => "Campbell Paterson",
        "cps" => "Chilean Philatelic Society",
        "css" => "China Stamp Society",
        "ciardi" => "Ciardi",
        "croatianpost" => "Croatian Post",
        "dainippon" => "Dai Nippon",
        "durland" => "Durland",
        "edifil" => "Edifil",
        "facit" => "Facit",
        "farahbakhsh" => "Farahbakhsh",
        "forbin" => "Forbin",
        "gotigjalil" => "Götig and Jalil",
        "gz" => "Gz (Cefiloza)",
        "hectormena" => "Hector Mena",
        "hibernian" => "Hibernian",
        "iscmalaysia" => "ISC Malaysia",
        "isfila" => "İsfila",
        "ipf" => "Israel Philatelic Federation",
        "karamitsos" => "Karamitsos",
        "lapefinland" => "LaPe Finland",
        "leotemprano" => "Leo Temprano",
        "markapmr" => "Markapmr.ru",
        "maury" => "Maury",
        "ngo" => "Ngo",
        "nilepost" => "Nile Post",
        "nor" => "Norgeskatalogen",
        "nvp" => "NVPH",
        "philaindia" => "Phila-India",
        "phh" => "Philatelia Hungarica",
        "pofis" => "POFIS",
        "pol" => "Fischer",
        "rhm" => "RHM",
        "romfilatelia" => "Romfilatelia",
        "sakura" => "Sakura",
        "sassone" => "Sassone",
        "sevenseas" => "Seven Seas",
        "sfk" => "SFK Serbia",
        "siddiqui" => "Siddiqui",
        "slovenika" => "Slovenika",
        "soloviev" => "Soloviev",
        "safrican" => "South African",
        "thaistamp" => "Thai Stamp",
        "ukrposhta" => "Ukrposhta",
        "vandam" => "Van Dam",
        "wsp" => "World Stamps Project",
        "yang" => "Yang",
        "zagorskiy" => "Zagorskiy",
        "zimbrul" => "Zimbrul Carpatin",
        "zonnebloem" => "Zonnebloem",
        "zum" => "Zumstein",
        _ => "Catalog",
    }
}

pub fn normalize_catalog_number(raw: &str) -> String {
    let mut value = raw.trim();
    if let Some((_, rest)) = value.split_once(':') {
        value = rest.trim();
    }

    // Colnect numbers often start with a country code prefix like "NO 1" or
    // "CA. 454". Remove a leading 2-3 letter prefix with optional trailing dot.
    let mut parts = value.split_whitespace();
    if let Some(first) = parts.next() {
        let code = first.trim_end_matches('.');
        if (2..=3).contains(&code.len()) && code.chars().all(|c| c.is_ascii_alphabetic()) {
            let rest = value[first.len()..].trim_start();
            if !rest.is_empty() {
                return rest.to_string();
            }
        }
    }

    value.to_string()
}

pub fn sort_sg_text(sg_number: &str) -> String {
    normalize_catalog_number(sg_number).to_ascii_lowercase()
}

pub fn parse_issue_day_value(raw: &str) -> u32 {
    let trimmed = raw.trim();
    let Some(start) = trimmed.find(|c: char| c.is_ascii_digit()) else {
        return 0;
    };
    let digits: String = trimmed[start..]
        .chars()
        .take_while(|c| c.is_ascii_digit())
        .collect();
    digits.parse::<u32>().unwrap_or(0)
}

pub fn infer_initial_catalog_code<'a, I>(rows: I) -> String
where
    I: IntoIterator<Item = (&'a str, &'a str)>,
{
    let mut counts: Vec<(String, usize)> = Vec::new();
    let mut bump = |code: String| {
        if code.is_empty() {
            return;
        }
        if let Some((_, count)) = counts.iter_mut().find(|(k, _)| *k == code) {
            *count += 1;
        } else {
            counts.push((code, 1));
        }
    };

    for (catalog_code, stampworld_image_url) in rows {
        let explicit = normalize_catalog_type(catalog_code);
        if !explicit.is_empty() {
            bump(explicit);
            continue;
        }
        if !stampworld_image_url.trim().is_empty() {
            bump("sw".to_string());
        }
    }

    let mut best_code = String::new();
    let mut best_count = 0usize;
    for (code, count) in counts {
        if count > best_count {
            best_count = count;
            best_code = code;
        }
    }
    best_code
}

pub fn parse_catalog_codes(raw: &str) -> Vec<(String, String)> {
    raw.split([',', '|'])
        .filter_map(|part| {
            let trimmed = part.trim();
            let (catalog_type, code) = trimmed.split_once(':')?;
            let catalog_type = normalize_catalog_type(catalog_type);
            let code = code.trim();
            if catalog_type.is_empty() || code.is_empty() {
                return None;
            }
            Some((catalog_type, code.to_string()))
        })
        .collect()
}

pub fn preferred_catalog_entry(raw: &str, default_catalog_code: &str) -> Option<(String, String)> {
    let pairs = parse_catalog_codes(raw);
    if pairs.is_empty() {
        return None;
    }

    let preferred = normalize_catalog_type(default_catalog_code);
    if let Some((catalog_type, code)) = pairs
        .iter()
        .find(|(catalog_type, _)| *catalog_type == preferred)
    {
        return Some((catalog_type.clone(), code.clone()));
    }

    pairs.into_iter().next()
}

pub fn preferred_catalog_number(raw: &str, default_catalog_code: &str) -> Option<String> {
    preferred_catalog_entry(raw, default_catalog_code)
        .map(|(_, code)| normalize_catalog_number(&code))
}

pub fn infer_catalog_type_for_number(
    raw_catalog_codes: &str,
    displayed_number: &str,
    fallback_catalog_code: &str,
) -> String {
    let normalized_display = normalize_catalog_number(displayed_number);
    for (catalog_type, code) in parse_catalog_codes(raw_catalog_codes) {
        if normalize_catalog_number(&code) == normalized_display {
            return catalog_type;
        }
    }
    normalize_catalog_type(fallback_catalog_code)
}

#[cfg(test)]
#[path = "catalog_tests.rs"]
mod tests;
