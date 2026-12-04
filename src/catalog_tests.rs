use super::{
    catalog_display_name, infer_catalog_type_for_number, normalize_catalog_number,
    normalize_catalog_type, preferred_catalog_entry, preferred_catalog_number,
};

#[test]
fn strips_country_prefix_from_catalog_number() {
    assert_eq!(normalize_catalog_number("MT A28PL102"), "A28PL102");
    assert_eq!(normalize_catalog_number("Sn: CA 454ai"), "454ai");
    assert_eq!(normalize_catalog_number("NO 1"), "1");
    assert_eq!(normalize_catalog_number("Sn: NO. 1"), "1");
    assert_eq!(normalize_catalog_number("A 12"), "A 12");
}

#[test]
fn prefers_requested_catalog_family() {
    let raw = "Mi: CH 964, Sn: CH 540, Sg: CH 824";
    assert_eq!(preferred_catalog_number(raw, "sn").as_deref(), Some("540"));
    assert_eq!(preferred_catalog_number(raw, "sg").as_deref(), Some("824"));
    assert_eq!(preferred_catalog_entry(raw, "mi").unwrap().0, "mi");
}

#[test]
fn infers_catalog_type_from_normalized_number() {
    let raw = "Sn: CA 454ai | Mi: CA 123 | Sg: CA 98";
    assert_eq!(infer_catalog_type_for_number(raw, "454ai", "sg"), "sn");
    assert_eq!(infer_catalog_type_for_number(raw, "98", "sn"), "sg");
}

#[test]
fn pol_and_aliases_normalize_and_display_correctly() {
    // Colnect stores "Pol"; UI alias is "fischer"
    assert_eq!(normalize_catalog_type("Pol"), "pol");
    assert_eq!(normalize_catalog_type("fischer"), "pol");
    assert_eq!(catalog_display_name("pol"), "Fischer");
    assert_eq!(catalog_display_name("Pol"), "Fischer");
    assert_eq!(catalog_display_name("fischer"), "Fischer");
}

#[test]
fn nor_and_zum_aliases_display_correctly() {
    assert_eq!(normalize_catalog_type("Nor"), "nor");
    assert_eq!(normalize_catalog_type("norgeskatalogen"), "nor");
    assert_eq!(catalog_display_name("nor"), "Norgeskatalogen");
    assert_eq!(normalize_catalog_type("Zum"), "zum");
    assert_eq!(normalize_catalog_type("zumstein"), "zum");
    assert_eq!(catalog_display_name("zum"), "Zumstein");
}

#[test]
fn all_known_catalog_codes_have_non_catalog_display_names() {
    let known = [
        "sn",
        "sg",
        "sw",
        "mi",
        "yt",
        "un",
        "col",
        "wad",
        "afa",
        "afm",
        "ank",
        "barefoot",
        "belaruspost",
        "belgium",
        "bertossa",
        "bolaffi",
        "bw",
        "bustamante",
        "campbellpaterson",
        "cps",
        "css",
        "ciardi",
        "croatianpost",
        "dainippon",
        "durland",
        "edifil",
        "facit",
        "farahbakhsh",
        "forbin",
        "gotigjalil",
        "gz",
        "hectormena",
        "hibernian",
        "iscmalaysia",
        "isfila",
        "ipf",
        "karamitsos",
        "lapefinland",
        "leotemprano",
        "markapmr",
        "maury",
        "ngo",
        "nilepost",
        "nor",
        "nvp",
        "philaindia",
        "phh",
        "pofis",
        "pol",
        "rhm",
        "romfilatelia",
        "sakura",
        "sassone",
        "sevenseas",
        "sfk",
        "siddiqui",
        "slovenika",
        "soloviev",
        "safrican",
        "thaistamp",
        "ukrposhta",
        "vandam",
        "wsp",
        "yang",
        "zagorskiy",
        "zimbrul",
        "zonnebloem",
        "zum",
    ];
    for code in known {
        let name = catalog_display_name(code);
        assert_ne!(
            name, "Catalog",
            "catalog_display_name(\"{}\") returned the fallback \"Catalog\"",
            code
        );
    }
}
