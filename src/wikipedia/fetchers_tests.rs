use super::*;
use async_trait::async_trait;
use reqwest::StatusCode;
use std::collections::HashMap;
use std::sync::Mutex;

struct MockFetcher {
    responses: HashMap<String, (StatusCode, String)>,
    seen_urls: Mutex<Vec<String>>,
}

impl MockFetcher {
    fn new(pairs: Vec<(&str, StatusCode, &str)>) -> Self {
        let mut responses = HashMap::new();
        for (url, status, body) in pairs {
            responses.insert(url.to_string(), (status, body.to_string()));
        }
        Self {
            responses,
            seen_urls: Mutex::new(Vec::new()),
        }
    }
}

#[async_trait]
impl Fetcher for MockFetcher {
    async fn fetch_text(&self, url: &str) -> Result<(StatusCode, String), reqwest::Error> {
        if let Ok(mut guard) = self.seen_urls.lock() {
            guard.push(url.to_string());
        }
        if let Some((status, body)) = self.responses.get(url) {
            return Ok((*status, body.clone()));
        }
        Ok((StatusCode::NOT_FOUND, "Page Not Found".to_string()))
    }

    async fn fetch_bytes(
        &self,
        _url: &str,
    ) -> Result<(StatusCode, reqwest::header::HeaderMap, Vec<u8>), reqwest::Error> {
        Ok((
            StatusCode::NOT_FOUND,
            reqwest::header::HeaderMap::new(),
            Vec::new(),
        ))
    }
}

#[test]
fn slug_candidates_handle_multiword_hyphens_lowercase_and_the_prefix() {
    let gb = build_topic_slug_candidates("Great Britain");
    assert_eq!(gb.first().map(String::as_str), Some("the_United_Kingdom"));
    assert!(gb.contains(&"Great_Britain".to_string()));

    let gb_hyphen = build_topic_slug_candidates("Great-Britain");
    assert_eq!(
        gb_hyphen.first().map(String::as_str),
        Some("the_United_Kingdom")
    );
    assert!(gb_hyphen.contains(&"Great_Britain".to_string()));

    let uk_lower = build_topic_slug_candidates("united kingdom");
    assert_eq!(
        uk_lower.first().map(String::as_str),
        Some("the_United_Kingdom")
    );
    assert!(uk_lower.contains(&"United_Kingdom".to_string()));

    let nl = build_topic_slug_candidates("netherlands");
    assert!(nl.contains(&"Netherlands".to_string()));
    assert!(nl.contains(&"the_Netherlands".to_string()));

    let tt = build_topic_slug_candidates("trinidad and tobago");
    assert!(tt.contains(&"Trinidad_and_Tobago".to_string()));
}

#[tokio::test]
async fn wikipedia_fetch_passes_redirects_and_resolves_multiword_and_search_fallback() {
    let uk_url = "https://en.wikipedia.org/w/api.php?action=parse&page=Postage_stamps_and_postal_history_of_the_United_Kingdom&redirects=1&format=json&prop=text";
    let uk_json = serde_json::json!({
        "parse": {
            "title": "Postage stamps and postal history of the United Kingdom",
            "text": {
                "*": "<div class='mw-content-ltr'><h2>Early History [edit]</h2><p>The Penny Black was issued in 1840 [1].</p><h2>See also</h2><p>Ignored footer text.</p></div>"
            }
        }
    })
    .to_string();

    let fetcher = MockFetcher::new(vec![(uk_url, StatusCode::OK, &uk_json)]);
    let content = fetch_wikipedia_content("united kingdom", &fetcher)
        .await
        .expect("lowercase united kingdom should resolve cleanly");
    assert!(content.contains("## Early History"));
    assert!(!content.contains("[edit]"));
    assert!(!content.contains("[1]"));
    assert!(content.contains("Penny Black was issued in 1840."));
    assert!(!content.contains("Ignored footer text"));

    // Verify search fallback when direct page titles miss
    let search_url = "https://en.wikipedia.org/w/api.php?action=query&list=search&srsearch=Postage%20stamps%20and%20postal%20history%20of%20Ceylon&srlimit=5&format=json";
    let search_json = serde_json::json!({
        "query": {
            "search": [
                { "title": "Postage stamps and postal history of Sri Lanka" }
            ]
        }
    })
    .to_string();
    let sl_url = "https://en.wikipedia.org/w/api.php?action=parse&page=Postage_stamps_and_postal_history_of_Sri_Lanka&redirects=1&format=json&prop=text";
    let sl_json = serde_json::json!({
        "parse": {
            "title": "Postage stamps and postal history of Sri Lanka",
            "text": {
                "*": "<div class='mw-content-ltr'><p>Ceylon issued its first stamps in 1857.</p></div>"
            }
        }
    })
    .to_string();

    let search_fetcher = MockFetcher::new(vec![
        (search_url, StatusCode::OK, &search_json),
        (sl_url, StatusCode::OK, &sl_json),
    ]);
    let sl_content = fetch_wikipedia_content("Ceylon", &search_fetcher)
        .await
        .expect("search fallback should resolve Ceylon -> Sri Lanka");
    assert!(sl_content.contains("Ceylon issued its first stamps in 1857."));
}

#[test]
fn wikipedia_parser_rejects_unresolved_redirect_stubs() {
    let redirect_html = "<div class='mw-content-ltr'><div class='redirectMsg'><p>Redirect to:</p><ul><li><a href='/wiki/Postage_stamps_and_postal_history_of_the_United_Kingdom'>UK</a></li></ul></div></div>";
    let err = crate::wikipedia::parsers::parse_wikipedia_html(redirect_html)
        .expect_err("redirect stub must be rejected");
    assert!(err.to_string().to_ascii_lowercase().contains("redirect"));
}
