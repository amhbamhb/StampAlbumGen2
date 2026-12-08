use crate::config::Config;
use crate::wikipedia::models::ContentSource;

/// Build a canonical article URL for attribution notices.
pub fn build_source_article_url(topic: &str, source: &ContentSource) -> String {
    let slug = crate::wikipedia::fetchers::build_topic_slug_candidates(topic)
        .into_iter()
        .next()
        .unwrap_or_else(|| topic.trim().replace([' ', '-'], "_"));
    match source {
        ContentSource::Wikipedia => format!(
            "https://en.wikipedia.org/wiki/Postage_stamps_and_postal_history_of_{}",
            slug
        ),
        ContentSource::Grokipedia => format!(
            "https://grokipedia.com/page/Postage_stamps_and_postal_history_of_{}",
            slug
        ),
    }
}

/// Build a standard collector-friendly Markdown attribution block required by
/// Wikimedia Terms of Use (CC BY-SA 4.0) or Grokipedia (xAI Community License).
pub fn build_source_attribution_markdown(topic: &str, source: &ContentSource) -> String {
    let url = build_source_article_url(topic, source);
    let display_topic = topic.replace(['-', '_'], " ");
    let clean_topic = display_topic.trim();
    match source {
        ContentSource::Wikipedia => format!(
            "---\n\n> *Source: Adapted from Wikipedia (\"Postage stamps and postal history of {}\", `{}`), licensed under Creative Commons Attribution-ShareAlike 4.0 International (CC BY-SA 4.0 — `https://creativecommons.org/licenses/by-sa/4.0/`).*",
            clean_topic, url
        ),
        ContentSource::Grokipedia => format!(
            "---\n\n> *Source: Adapted from Grokipedia (`{}`), Powered by xAI. Licensed under the xAI Community License Agreement (and CC BY-SA 4.0 where adapted from Wikipedia — `https://creativecommons.org/licenses/by-sa/4.0/`).*",
            url
        ),
    }
}

/// Plain-text attribution line for legacy AlbumEasy `.txt` paragraph projection.
pub fn build_source_attribution_plain(topic: &str, source: &ContentSource) -> String {
    let url = build_source_article_url(topic, source);
    match source {
        ContentSource::Wikipedia => format!(
            "Source: Adapted from Wikipedia ({}), licensed under CC BY-SA 4.0 (https://creativecommons.org/licenses/by-sa/4.0/).",
            url
        ),
        ContentSource::Grokipedia => format!(
            "Source: Adapted from Grokipedia ({}), Powered by xAI — xAI Community License Agreement (and CC BY-SA 4.0 where adapted from Wikipedia).",
            url
        ),
    }
}

/// Generate AlbumEasy PAGE_TEXT_PARAGRAPH commands for content
pub fn format_content_for_album(
    content: &str,
    source: &ContentSource,
    config: &Config,
) -> Vec<String> {
    let mut lines = Vec::new();

    // Get configuration values with defaults
    let paragraph_font = config.wikipedia_paragraph_font.as_deref().unwrap_or("HN");
    let paragraph_font_size = config.wikipedia_paragraph_font_size.unwrap_or(12);
    let paragraph_alignment = config
        .wikipedia_paragraph_alignment
        .as_deref()
        .unwrap_or("JUSTIFIED");
    let paragraph_padding = config.wikipedia_paragraph_padding.unwrap_or(10.0);
    // Compute a default paragraph vspace that scales with the paragraph font size
    // if the config value is not explicitly set. This reduces excessive spacing
    // for smaller fonts and increases it for larger fonts. If a multiplier is
    // provided in config use that, otherwise fall back to 0.25.
    let paragraph_vspace = config.wikipedia_paragraph_vspace.unwrap_or(2.0);

    let paragraph_right_padding = config.wikipedia_paragraph_right_padding.unwrap_or(10.0);

    let section_title_font = config
        .wikipedia_section_title_font
        .as_deref()
        .unwrap_or("HB");
    let section_title_font_size = config.wikipedia_section_title_font_size.unwrap_or(14);

    // Add section header indicating source
    let source_name = match source {
        ContentSource::Grokipedia => "Grokipedia",
        ContentSource::Wikipedia => "Wikipedia",
    };

    lines.push(format!(
        "PAGE_TEXT ({} {} \"{} Postal History\" 3.0)",
        section_title_font, section_title_font_size, source_name
    ));

    // Process content line by line, handling section headers and paragraphs
    let content_lines: Vec<&str> = content.lines().collect();
    let mut i = 0;

    while i < content_lines.len() {
        let line = content_lines[i].trim();

        if line.is_empty() {
            i += 1;
            continue;
        }

        // Check if this is a section header (starts with #)
        if line.starts_with('#') {
            let header_text = line.trim_start_matches('#').trim();
            if !header_text.is_empty() {
                // Add section header
                lines.push(format!(
                    "PAGE_TEXT ({} {} \"{}\" 3.0)",
                    section_title_font, section_title_font_size, header_text
                ));
            }
        } else {
            // This is a paragraph - collect all consecutive non-empty lines
            let mut paragraph_lines = Vec::new();
            while i < content_lines.len() && !content_lines[i].trim().is_empty() {
                paragraph_lines.push(content_lines[i].trim());
                i += 1;
            }

            if !paragraph_lines.is_empty() {
                let paragraph_text = paragraph_lines.join(" ");

                // Start paragraph with formatting. Use the computed paragraph_vspace
                // which scales sensibly with font size when not explicitly configured.
                lines.push(format!(
                    "PAGE_TEXT_PARAGRAPH_START({} {} {} {:.1} {:.1} {:.1})",
                    paragraph_font,
                    paragraph_font_size,
                    paragraph_alignment,
                    paragraph_padding,
                    paragraph_vspace,
                    paragraph_right_padding
                ));

                // Add the paragraph content, escaping quotes
                let escaped_content = paragraph_text.replace('"', "\\\"");
                lines.push(escaped_content);

                // End paragraph
                lines.push("PAGE_TEXT_PARAGRAPH_END".to_string());
            }
        }

        i += 1;
    }

    if !content.contains("CC BY-SA 4.0") && !content.contains("xAI Community License") {
        let attribution = match source {
            ContentSource::Wikipedia => {
                "Source: Adapted from Wikipedia (https://en.wikipedia.org/), licensed under CC BY-SA 4.0 (https://creativecommons.org/licenses/by-sa/4.0/)."
            }
            ContentSource::Grokipedia => {
                "Source: Adapted from Grokipedia (https://grokipedia.com/), Powered by xAI — xAI Community License Agreement (and CC BY-SA 4.0 where adapted from Wikipedia)."
            }
        };
        lines.push(format!(
            "PAGE_TEXT_PARAGRAPH_START({} {} {} {:.1} {:.1} {:.1})",
            paragraph_font,
            paragraph_font_size,
            paragraph_alignment,
            paragraph_padding,
            paragraph_vspace,
            paragraph_right_padding
        ));
        lines.push(attribution.to_string());
        lines.push("PAGE_TEXT_PARAGRAPH_END".to_string());
    }

    lines
}

/// Legacy function for backwards compatibility
pub fn format_wikipedia_content_for_album(content: &str, config: &Config) -> Vec<String> {
    format_content_for_album(content, &ContentSource::Wikipedia, config)
}

#[cfg(test)]
#[path = "formatters_tests.rs"]
mod tests;
