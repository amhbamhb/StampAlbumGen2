use super::{
    build_catalog_family_registry, catalog_display_name, default_catalog_family_options,
    infer_catalog_type_for_number, infer_initial_catalog_code, normalize_catalog_number,
    normalize_catalog_type, parse_configured_catalog_family_options, parse_issue_day_value,
    preferred_catalog_entry, preferred_catalog_number, sort_sg_text,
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

#[test]
fn catalog_family_registry_merges_and_sorts_by_popularity() {
    let defaults = default_catalog_family_options();
    assert_eq!(defaults.len(), 68);

    let configured = vec![
        "zz | Custom Local | 2,000,000".to_string(),
        "sg | Stanley Gibbons Custom | 999,999".to_string(),
        "invalid_without_pipe".to_string(),
        "   ".to_string(),
    ];
    let parsed = parse_configured_catalog_family_options(&configured);
    assert_eq!(parsed.len(), 2);
    assert_eq!(parsed[0].code, "zz");
    assert_eq!(parsed[0].count, 2_000_000);

    let registry = build_catalog_family_registry(&configured);
    assert_eq!(registry.len(), 69);
    assert_eq!(registry[0].code, "zz");
    assert_eq!(registry[1].code, "mi");
    let sg = registry.iter().find(|e| e.code == "sg").expect("sg entry");
    assert_eq!(sg.label, "Stanley Gibbons Custom");
    assert_eq!(sg.count, 999_999);
}

#[test]
fn sort_sg_text_and_parse_issue_day_value_handle_edge_cases() {
    assert_eq!(sort_sg_text("Sn: CA 454AI"), "454ai");
    assert_eq!(sort_sg_text("MT A28PL102"), "a28pl102");
    assert_eq!(sort_sg_text("  "), "");

    assert_eq!(parse_issue_day_value("14"), 14);
    assert_eq!(parse_issue_day_value(" 07th "), 7);
    assert_eq!(parse_issue_day_value("May 15-18"), 15);
    assert_eq!(parse_issue_day_value(""), 0);
    assert_eq!(parse_issue_day_value("unknown"), 0);
}

#[test]
fn infer_initial_catalog_code_picks_majority_and_falls_back_to_stampworld_url() {
    let rows = vec![
        ("Sn", ""),
        ("sn", ""),
        ("sg", ""),
        ("", "https://www.stampworld.com/img/1.jpg"),
    ];
    assert_eq!(infer_initial_catalog_code(rows), "sn");

    let sw_rows = vec![
        ("", "https://www.stampworld.com/img/1.jpg"),
        ("", "https://www.stampworld.com/img/2.jpg"),
        ("sg", ""),
    ];
    assert_eq!(infer_initial_catalog_code(sw_rows), "sw");

    let empty: Vec<(&str, &str)> = vec![];
    assert_eq!(infer_initial_catalog_code(empty), "");
}
