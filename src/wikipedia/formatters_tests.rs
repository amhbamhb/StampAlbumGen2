use super::*;

#[test]
fn attribution_helpers_include_canonical_urls_and_required_licenses() {
    let wiki_md = build_source_attribution_markdown("Great Britain", &ContentSource::Wikipedia);
    assert!(wiki_md.contains(
        "https://en.wikipedia.org/wiki/Postage_stamps_and_postal_history_of_the_United_Kingdom"
    ));
    assert!(wiki_md.contains("CC BY-SA 4.0"));
    assert!(wiki_md.contains("https://creativecommons.org/licenses/by-sa/4.0/"));

    let grok_md = build_source_attribution_markdown("United States", &ContentSource::Grokipedia);
    assert!(grok_md.contains(
        "https://grokipedia.com/page/Postage_stamps_and_postal_history_of_the_United_States"
    ));
    assert!(grok_md.contains("Powered by xAI"));
    assert!(grok_md.contains("xAI Community License Agreement"));
    assert!(grok_md.contains("CC BY-SA 4.0"));

    let wiki_plain = build_source_attribution_plain("Canada", &ContentSource::Wikipedia);
    assert!(wiki_plain.contains("CC BY-SA 4.0"));
    assert!(wiki_plain.contains("Postage_stamps_and_postal_history_of_Canada"));

    let grok_plain = build_source_attribution_plain("Canada", &ContentSource::Grokipedia);
    assert!(grok_plain.contains("Powered by xAI"));
    assert!(grok_plain.contains("xAI Community License Agreement"));
}

#[test]
fn format_content_for_album_appends_attribution_once() {
    let cfg = Config::default();
    let wiki_lines = format_content_for_album(
        "# History\n\nEarly issues.",
        &ContentSource::Wikipedia,
        &cfg,
    );
    let joined = wiki_lines.join("\n");
    assert!(joined.contains("CC BY-SA 4.0"));
    assert_eq!(joined.matches("CC BY-SA 4.0").count(), 1);

    let grok_lines = format_content_for_album(
        "# History\n\nEarly issues.",
        &ContentSource::Grokipedia,
        &cfg,
    );
    let grok_joined = grok_lines.join("\n");
    assert!(grok_joined.contains("Powered by xAI"));
    assert!(grok_joined.contains("xAI Community License Agreement"));
}
