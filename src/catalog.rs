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
