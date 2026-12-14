//! Deterministic 404 slug-fallback URL generation for StampWorld country pages.

/// Encodes a StampWorld site slug using hyphen separation and percent-encoding
/// for `!` and `/` characters.
fn encode_stampworld_site(s: &str) -> String {
    s.replace(' ', "-").replace('!', "%21").replace('/', "%2F")
}

/// Builds deterministic alternate StampWorld base URLs by inserting `!` before
/// the first and/or last hyphen in `site_name`. Returns an empty list if
/// `site_name` already contains `!` or has no hyphens.
pub(super) fn build_slug_fallback_urls(
    site_name: &str,
    start_year: i32,
    end_year: i32,
) -> Vec<String> {
    if site_name.contains('!') {
        return Vec::new();
    }

    let mut variants = Vec::new();

    // First-hyphen insertion
    if let Some((first, rest)) = site_name.split_once('-') {
        let variant = format!("{}!{}", first, rest);
        if variant != site_name {
            let encoded = encode_stampworld_site(&variant);
            let alt_base = format!(
                "https://www.stampworld.com/en/stamps/{}/Postage%20stamps/{}-{}?page=",
                encoded, start_year, end_year
            );
            variants.push(alt_base);
        }
    }

    // Last-hyphen insertion
    if let Some(pos) = site_name.rfind('-') {
        let (head, tail) = site_name.split_at(pos);
        if tail.len() > 1 {
            let tail_rest = &tail[1..];
            let variant = format!("{}!{}", head, tail_rest);
            if variant != site_name {
                let encoded = encode_stampworld_site(&variant);
                let alt_base = format!(
                    "https://www.stampworld.com/en/stamps/{}/Postage%20stamps/{}-{}?page=",
                    encoded, start_year, end_year
                );
                if !variants.contains(&alt_base) {
                    variants.push(alt_base);
                }
            }
        }
    }

    variants
}
