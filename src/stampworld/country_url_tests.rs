use super::*;

#[test]
fn multiword_names_and_explicit_mappings_build_the_expected_urls() {
    for (country, slug) in [
        ("South Korea", "South-Korea"),
        (
            "North Korean Occ. South Korea",
            "North-Korean-Occ.-South-Korea",
        ),
        ("British Canada", "British-Canada"),
    ] {
        let expected = format!("https://www.stampworld.com/en/stamps/{slug}/");
        assert_eq!(country_page_url(country), expected);
        assert_eq!(slug_from_url(&expected).expect("valid URL"), slug);
        assert_eq!(
            listing_url(country, 0, 9999, &HashMap::new()),
            format!("{expected}?page=")
        );
        assert_eq!(
            listing_url(country, 1840, 2026, &HashMap::new()),
            format!("{expected}Postage%20stamps/1840-2026?page=")
        );
        assert_eq!(
            listing_url_from_country_url(&expected, 1840, 2026).expect("explicit URL"),
            format!("{expected}Postage%20stamps/1840-2026?page=")
        );
    }
    let mappings = HashMap::from([("Local name".into(), "British-Canada".into())]);
    assert_eq!(
        listing_url("Local name", 0, 9999, &mappings),
        "https://www.stampworld.com/en/stamps/British-Canada/?page="
    );
    assert_eq!(
        country_page_url(" South   Korea "),
        country_page_url("South Korea")
    );
}

#[test]
fn invalid_urls_cannot_be_saved_as_country_paths() {
    for url in [
        "https://evil.example/en/stamps/Korea/",
        "http://www.stampworld.com/en/stamps/Korea/",
        "https://www.stampworld.com/en/stamps/Korea/?page=2",
        "https://www.stampworld.com/en/stamps/Korea/Postage%20stamps/1970-1980",
        "https://www.stampworld.com/en/stamps/Korea%2Fother/",
        "https://user@www.stampworld.com/en/stamps/Korea/",
        "https://www.stampworld.com:444/en/stamps/Korea/",
        "https://www.stampworld.com/en/stamps/Korea/#stamp",
        "https://www.stampworld.com/en/stamps/Korea%5Cother/",
        "https://www.stampworld.com/en/stamps/Korea%00/",
    ] {
        assert!(slug_from_url(url).is_err(), "{url}");
    }
}

#[test]
fn saved_mappings_survive_reload_and_preserve_other_settings() {
    let temp = tempfile::tempdir().expect("test directory");
    let path = temp.path().join(MAPPINGS_FILE);
    std::fs::write(
        &path,
        "[other]\nsetting = 42\n[slug_overrides]\nSwitzerland = 'Switzerland'\n",
    )
    .expect("existing settings");
    save_mapping_at(&path, "South Korea", Some("South-Korea")).expect("save");
    let mappings =
        crate::config::try_load_slug_overrides(path.to_str().expect("test path")).expect("reload");
    assert_eq!(mappings["South Korea"], "South-Korea");
    assert_eq!(mappings["Switzerland"], "Switzerland");
    save_mapping_at(&path, "South Korea", None).expect("reset");
    let text = std::fs::read_to_string(&path).expect("saved file");
    assert!(text.contains("setting = 42"));
    assert!(!text.contains("South Korea"));
    std::fs::write(&path, "invalid = [").expect("invalid file");
    assert!(save_mapping_at(&path, "South Korea", Some("South-Korea")).is_err());
    assert_eq!(
        std::fs::read_to_string(path).expect("unchanged"),
        "invalid = ["
    );
}

#[test]
fn first_save_creates_a_mapping_file_and_invalid_table_is_not_overwritten() {
    let temp = tempfile::tempdir().expect("test directory");
    let path = temp.path().join(MAPPINGS_FILE);
    save_mapping_at(&path, "Local display name", Some("British-Canada")).expect("first save");
    let mappings =
        crate::config::try_load_slug_overrides(path.to_str().expect("test path")).expect("reload");
    assert_eq!(
        listing_url("Local display name", 0, 9999, &mappings),
        "https://www.stampworld.com/en/stamps/British-Canada/?page="
    );
    std::fs::write(&path, "slug_overrides = 42").expect("invalid table");
    assert!(save_mapping_at(&path, "South Korea", Some("South-Korea")).is_err());
    assert_eq!(
        std::fs::read_to_string(path).expect("unchanged"),
        "slug_overrides = 42"
    );
}
