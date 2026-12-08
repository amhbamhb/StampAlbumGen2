use crate::stampworld::fetch::Fetcher;

const MINOR_TITLE_WORDS: &[&str] = &[
    "of", "and", "the", "in", "on", "for", "to", "de", "du", "la", "des",
];

fn title_case_word(word: &str, is_first: bool) -> String {
    let lower = word.to_ascii_lowercase();
    if !is_first && MINOR_TITLE_WORDS.contains(&lower.as_str()) {
        return lower;
    }
    let mut chars = lower.chars();
    match chars.next() {
        Some(first) => {
            let mut out = String::new();
            for c in first.to_uppercase() {
                out.push(c);
            }
            out.push_str(chars.as_str());
            out
        }
        None => String::new(),
    }
}

fn push_unique(list: &mut Vec<String>, candidate: String) {
    if !candidate.is_empty() && !list.iter().any(|existing| existing == &candidate) {
        list.push(candidate);
    }
}

fn percent_encode_query_component(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for b in raw.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char);
            }
            b' ' => out.push_str("%20"),
            _ => out.push_str(&format!("%{:02X}", b)),
        }
    }
    out
}

/// Build ordered URL slug candidates for `Postage_stamps_and_postal_history_of_<slug>`.
///
/// Handles hyphenated names (`Great-Britain`), lowercase multi-word queries (`united kingdom`),
/// countries whose Wikipedia/Grokipedia page includes `the_` (`the_United_Kingdom`,
/// `the_United_States`, `the_Netherlands`), and common philatelic aliases (`UK`, `USA`, `USSR`).
pub fn build_topic_slug_candidates(topic: &str) -> Vec<String> {
    let cleaned = topic.replace(['-', '_'], " ");
    let words: Vec<&str> = cleaned.split_whitespace().collect();
    if words.is_empty() {
        return Vec::new();
    }

    let normalized_lower = words
        .iter()
        .map(|w| w.to_ascii_lowercase())
        .collect::<Vec<_>>()
        .join(" ");

    let title_words: Vec<String> = words
        .iter()
        .enumerate()
        .map(|(i, w)| title_case_word(w, i == 0))
        .collect();
    let title_slug = title_words.join("_");
    let orig_slug = words.join("_");

    let mut candidates = Vec::new();

    // Known high-frequency philatelic aliases whose canonical page uses "the_..."
    match normalized_lower.as_str() {
        "great britain" | "uk" | "gb" | "united kingdom" | "the united kingdom" => {
            push_unique(&mut candidates, "the_United_Kingdom".to_string());
            push_unique(&mut candidates, "Great_Britain".to_string());
        }
        "usa"
        | "us"
        | "u.s."
        | "u.s.a."
        | "united states"
        | "united states of america"
        | "the united states" => {
            push_unique(&mut candidates, "the_United_States".to_string());
            push_unique(&mut candidates, "United_States".to_string());
        }
        "ussr" | "soviet union" | "the soviet union" => {
            push_unique(&mut candidates, "the_Soviet_Union".to_string());
        }
        _ => {}
    }

    // 1. Smart Title-Case slug (e.g. "United_Kingdom", "Trinidad_and_Tobago", "Canada")
    push_unique(&mut candidates, title_slug.clone());

    // 2. "the_<TitleCase>" variant for countries like the Netherlands, the Philippines,
    //    the Bahamas, the Czech Republic, the Gambia, the Falkland Islands, etc.
    let starts_with_the = title_slug.to_ascii_lowercase().starts_with("the_");
    if starts_with_the {
        // Also try lowercase leading "the_" (Wikipedia uses `of_the_...`, not `of_The_...`)
        let rest = &title_slug[4..];
        push_unique(&mut candidates, format!("the_{rest}"));
        push_unique(&mut candidates, rest.to_string());
    } else {
        push_unique(&mut candidates, format!("the_{title_slug}"));
    }

    // 3. Original casing underscore slug (preserves unusual casing like `eSwatini`)
    push_unique(&mut candidates, orig_slug);

    candidates
}

/// Fetch content from Grokipedia
pub async fn fetch_grokipedia_content(
    topic: &str,
    fetcher: &dyn Fetcher,
) -> Result<String, Box<dyn std::error::Error>> {
    let candidates = build_topic_slug_candidates(topic);
    if candidates.is_empty() {
        return Err("Topic cannot be empty".into());
    }

    let mut last_err = format!("Grokipedia page not found for {}", topic);

    for slug in candidates {
        let slug_enc = percent_encode_query_component(&slug);
        let url = format!(
            "https://grokipedia.com/page/Postage_stamps_and_postal_history_of_{}",
            slug_enc
        );
        log::info!("Fetching Grokipedia content for '{}' -> {}", topic, url);

        let (status, body) = match fetcher.fetch_text(&url).await {
            Ok(pair) => pair,
            Err(e) => {
                last_err = format!("Grokipedia request error for {}: {}", slug, e);
                continue;
            }
        };

        if !status.is_success() {
            last_err = format!("Grokipedia returned {} for {}", status, topic);
            continue;
        }

        if body.contains("Page Not Found") || body.contains("404 Not Found") {
            last_err = format!("Grokipedia page not found for {}", topic);
            continue;
        }

        match crate::wikipedia::parsers::parse_grokipedia_html(&body) {
            Ok(parsed) => return Ok(parsed),
            Err(e) => {
                last_err = format!("Grokipedia parse failed for {}: {}", slug, e);
            }
        }
    }

    Err(last_err.into())
}

async fn fetch_wikipedia_by_page_title(
    page_title: &str,
    fetcher: &dyn Fetcher,
) -> Result<String, Box<dyn std::error::Error>> {
    let encoded_page = percent_encode_query_component(&page_title.replace(' ', "_"));
    let url = format!(
        "https://en.wikipedia.org/w/api.php?action=parse&page={}&redirects=1&format=json&prop=text",
        encoded_page
    );
    log::info!("Fetching Wikipedia page '{}' -> {}", page_title, url);

    let (status, body) = fetcher.fetch_text(&url).await?;
    if !status.is_success() {
        return Err(format!("Wikipedia returned {} for {}", status, page_title).into());
    }

    let j: serde_json::Value = serde_json::from_str(&body)?;
    if let Some(err_info) = j
        .get("error")
        .and_then(|e| e.get("info"))
        .and_then(|v| v.as_str())
    {
        return Err(format!("Wikipedia API error for {}: {}", page_title, err_info).into());
    }

    if let Some(text) = j
        .get("parse")
        .and_then(|p| p.get("text"))
        .and_then(|t| t.get("*"))
        .and_then(|v| v.as_str())
    {
        crate::wikipedia::parsers::parse_wikipedia_html(text)
    } else {
        Err(format!("No content found in Wikipedia response for {}", page_title).into())
    }
}

async fn search_wikipedia_postal_history_title(
    topic: &str,
    fetcher: &dyn Fetcher,
) -> Option<String> {
    let clean_topic = topic.replace(['-', '_'], " ");
    let query = format!(
        "Postage stamps and postal history of {}",
        clean_topic.trim()
    );
    let encoded = percent_encode_query_component(&query);
    let url = format!(
        "https://en.wikipedia.org/w/api.php?action=query&list=search&srsearch={}&srlimit=5&format=json",
        encoded
    );
    log::info!("Searching Wikipedia for postal history article: {}", url);

    let (status, body) = fetcher.fetch_text(&url).await.ok()?;
    if !status.is_success() {
        return None;
    }
    let j: serde_json::Value = serde_json::from_str(&body).ok()?;
    let hits = j
        .get("query")
        .and_then(|q| q.get("search"))
        .and_then(|s| s.as_array())?;

    // Prefer an exact "Postage stamps and postal history of ..." article title
    for hit in hits {
        if let Some(title) = hit.get("title").and_then(|t| t.as_str()) {
            let lower = title.to_ascii_lowercase();
            if lower.starts_with("postage stamps and postal history of")
                || lower.contains("postal history of")
            {
                return Some(title.to_string());
            }
        }
    }
    None
}

/// Fetch content from Wikipedia (full page with sections, following redirects and
/// normalizing multi-word / lowercase / `"the_"` country titles).
pub async fn fetch_wikipedia_content(
    topic: &str,
    fetcher: &dyn Fetcher,
) -> Result<String, Box<dyn std::error::Error>> {
    let candidates = build_topic_slug_candidates(topic);
    if candidates.is_empty() {
        return Err("Topic cannot be empty".into());
    }

    let mut last_err = format!("No content found in Wikipedia response for {}", topic);

    for slug in candidates {
        let page_title = format!("Postage_stamps_and_postal_history_of_{}", slug);
        match fetch_wikipedia_by_page_title(&page_title, fetcher).await {
            Ok(content) => return Ok(content),
            Err(e) => {
                log::debug!("Wikipedia candidate '{}' failed: {}", page_title, e);
                last_err = e.to_string();
            }
        }
    }

    // Fallback: ask Wikipedia's MediaWiki search API for the canonical postal history title
    if let Some(found_title) = search_wikipedia_postal_history_title(topic, fetcher).await {
        log::info!("Wikipedia search resolved '{}' -> '{}'", topic, found_title);
        match fetch_wikipedia_by_page_title(&found_title, fetcher).await {
            Ok(content) => return Ok(content),
            Err(e) => last_err = e.to_string(),
        }
    }

    Err(last_err.into())
}

#[cfg(test)]
#[path = "fetchers_tests.rs"]
mod tests;
