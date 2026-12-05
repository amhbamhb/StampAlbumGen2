use super::*;

#[test]
fn supplied_iso_file_has_246_unique_codes_and_names() {
    let map = parse_iso_codes(include_str!("../../ISOCountryCodes.csv")).expect("ISO data");
    assert_eq!(map.len(), 246 * 2);
    for (name, code) in [
        ("South Korea", "kr"),
        ("North Korea", "kp"),
        ("Åland Islands", "ax"),
        ("Netherlands Antilles", "an"),
        ("U.S. Virgin Islands", "vi"),
    ] {
        assert_eq!(map.get(&normalize(name)).map(String::as_str), Some(code));
        assert_eq!(map.get(code).map(String::as_str), Some(code));
    }
}

#[test]
fn malformed_or_duplicate_iso_rows_are_rejected() {
    for text in [
        "",
        "CA\t",
        "CAN\tCanada",
        "CA\tCanada\nCA\tCanada",
        "CA\tCanada\nUS\tCanada",
    ] {
        assert!(parse_iso_codes(text).is_err(), "{text:?}");
    }
}

#[test]
fn partial_overrides_keep_iso_coverage_and_invalid_overrides_do_not_apply() {
    let mut map = bundled_map().expect("bundled map");
    merge_overrides(
        &mut map,
        HashMap::from([("Local name".into(), "KR".into())]),
    )
    .expect("override");
    assert_eq!(map["local name"], "kr");
    assert_eq!(map["canada"], "ca");
    assert_eq!(map["uk"], "gb");
    let before = map.clone();
    assert!(merge_overrides(&mut map, HashMap::from([("bad".into(), "../".into())])).is_err());
    assert_eq!(map, before);
    assert!(merge_overrides(&mut map, HashMap::from([("CA".into(), "US".into())])).is_err());
    assert_eq!(map, before);
}
