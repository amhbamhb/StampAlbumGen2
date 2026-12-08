use scraper::{Html, Selector};

fn clean_wiki_inline_artifacts(raw: &str) -> String {
    let mut cleaned = raw.replace("[edit]", "").replace("[ edit ]", "");
    // Remove common bracketed numeric/note citations like "[1]", "[ 12 ]", "[a]", "[citation needed]"
    if let Ok(re) = regex::Regex::new(r"\s*\[\s*(?:\d+|[a-z]|citation needed|note \d+)\s*\]") {
        cleaned = re.replace_all(&cleaned, "").to_string();
    }
    // Collapse repeated whitespace while preserving clean single spaces
    cleaned
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .replace(" .", ".")
        .replace(" ,", ",")
        .replace(" ;", ";")
        .replace(" :", ":")
}

fn is_redirect_stub_text(text: &str) -> bool {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return true;
    }
    let lower = trimmed.to_ascii_lowercase();
    (lower.starts_with("redirect to:") || lower.starts_with("redirect:")) && trimmed.len() < 160
}

/// Parse Grokipedia HTML and extract clean text content
pub fn parse_grokipedia_html(html: &str) -> Result<String, Box<dyn std::error::Error>> {
    let document = Html::parse_document(html);

    let content_selector =
        Selector::parse("article").map_err(|e| format!("Failed parsing article selector: {e}"))?;
    let paragraph_selector = Selector::parse("p, h1, h2, h3, h4, h5, h6")
        .map_err(|e| format!("Failed parsing paragraph selector: {e}"))?;
    let mut content = String::new();

    if let Some(article) = document.select(&content_selector).next() {
        for element in article.select(&paragraph_selector) {
            let tag_name = element.value().name();
            let raw_text = element.text().collect::<Vec<_>>().join(" ");
            let text = clean_wiki_inline_artifacts(&raw_text);

            if !text.is_empty() {
                if tag_name.starts_with('h') && tag_name.len() == 2 {
                    let level = tag_name
                        .chars()
                        .nth(1)
                        .and_then(|c| c.to_digit(10))
                        .unwrap_or(1)
                        .clamp(1, 3);
                    content.push_str(&format!("{} {}\n\n", "#".repeat(level as usize), text));
                } else {
                    content.push_str(&format!("{}\n\n", text));
                }
            }
        }
    }

    if content.is_empty() || is_redirect_stub_text(&content) {
        return Err("No content found in Grokipedia HTML".into());
    }

    Ok(content)
}

/// Parse Wikipedia HTML and extract clean text content with sections
pub fn parse_wikipedia_html(html: &str) -> Result<String, Box<dyn std::error::Error>> {
    let document = Html::parse_document(html);

    // Reject unresolved Wikipedia redirect stub pages explicitly
    if let Ok(redirect_selector) = Selector::parse(".redirectMsg")
        && document.select(&redirect_selector).next().is_some()
    {
        return Err("Wikipedia returned an unresolved redirect stub page".into());
    }

    let content_selector = Selector::parse(".mw-content-ltr")
        .map_err(|e| format!("Failed parsing Wikipedia content selector: {e}"))?;
    let section_selector = Selector::parse("h2, h3, h4, h5, h6, p")
        .map_err(|e| format!("Failed parsing Wikipedia section selector: {e}"))?;
    let mut content = String::new();

    if let Some(content_div) = document.select(&content_selector).next() {
        for element in content_div.select(&section_selector) {
            let tag_name = element.value().name();
            let raw_text = element.text().collect::<Vec<_>>().join(" ");
            let text = clean_wiki_inline_artifacts(&raw_text);

            // Skip empty elements, standalone citation brackets, or redirect boilerplate
            if text.is_empty()
                || (text.starts_with('[') && text.ends_with(']'))
                || text.eq_ignore_ascii_case("Redirect to:")
            {
                continue;
            }

            // Skip edit links and common bottom-of-page Wikipedia navigation headings
            let lower = text.to_ascii_lowercase();
            if lower.contains("edit") && text.len() < 20 {
                continue;
            }
            if tag_name.starts_with('h')
                && matches!(
                    lower.as_str(),
                    "see also" | "references" | "external links" | "further reading" | "notes"
                )
            {
                break;
            }

            if tag_name.starts_with('h') && tag_name.len() == 2 {
                let level = tag_name
                    .chars()
                    .nth(1)
                    .and_then(|c| c.to_digit(10))
                    .unwrap_or(2)
                    .clamp(2, 3);
                content.push_str(&format!("{} {}\n\n", "#".repeat(level as usize), text));
            } else {
                content.push_str(&format!("{}\n\n", text));
            }
        }
    }

    if content.is_empty() || is_redirect_stub_text(&content) {
        return Err("No content found in Wikipedia HTML".into());
    }

    Ok(content)
}
