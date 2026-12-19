/// Cleans problematic Unicode and formatting from text for AlbumEasy output.
///
/// Preserves exact legacy behavior in a single O(n) pass with zero regex
/// compilation or `.unwrap()` calls:
/// - Strips UTF-8 encoding artifacts `'â'` / `'Â'`
/// - Converts Unicode fractions (`½`, `¼`, ...) to ASCII (`1/2`, `1/4`, ...),
///   inserting a space when immediately preceded by a digit (e.g. `11⅝` -> `11 5/8`)
/// - Replaces `"` with `'`
/// - Collapses runs of Unicode whitespace (`\n`, `\r`, `\t`, spaces) to a single `' '`
///   and trims leading/trailing whitespace
/// - Replaces remaining non-ASCII characters (except `£`, `€`, `$`, `¥`) with `' '`
pub fn clean_text(s: &str) -> String {
    if s.is_empty() {
        return String::new();
    }

    let mut out = String::with_capacity(s.len());
    let mut seen_non_ws = false;
    let mut pending_space = false;
    let mut prev_was_digit = false;

    for c in s.chars() {
        // Strip UTF-8 encoding artifacts ('Â' / 'â') before fraction/currency handling.
        if matches!(c, 'â' | 'Â') {
            continue;
        }

        // Convert Unicode fractions to ASCII, adding a space after a preceding digit.
        let frac = match c {
            '½' => Some("1/2"),
            '¼' => Some("1/4"),
            '¾' => Some("3/4"),
            '⅓' => Some("1/3"),
            '⅔' => Some("2/3"),
            '⅛' => Some("1/8"),
            '⅜' => Some("3/8"),
            '⅝' => Some("5/8"),
            '⅞' => Some("7/8"),
            _ => None,
        };
        if let Some(rep) = frac {
            if pending_space {
                out.push(' ');
                pending_space = false;
            }
            seen_non_ws = true;
            if prev_was_digit {
                out.push(' ');
            }
            out.push_str(rep);
            prev_was_digit = true;
            continue;
        }

        // Collapse all Unicode whitespace runs to a single space (and trim ends).
        if c.is_whitespace() {
            if seen_non_ws {
                pending_space = true;
            }
            prev_was_digit = false;
            continue;
        }

        if pending_space {
            out.push(' ');
            pending_space = false;
        }
        seen_non_ws = true;
        prev_was_digit = c.is_ascii_digit();

        match c {
            '"' => out.push('\''),
            '£' | '€' | '$' | '¥' => out.push(c),
            _ if c.is_ascii() => out.push(c),
            _ => out.push(' '),
        }
    }

    out
}

/// Sanitizes a filename by replacing filesystem-incompatible characters
pub fn sanitize_filename(filename: &str) -> String {
    filename
        .chars()
        .map(|c| {
            match c {
                '*' => 's',  // star -> s
                '?' => 'q',  // question -> q
                '<' => 'l',  // less -> l
                '>' => 'g',  // greater -> g
                ':' => 'c',  // colon -> c
                '"' => 'd',  // double quote -> d
                '|' => 'p',  // pipe -> p
                '\\' => 'b', // backslash -> b
                '/' => 'f',  // forward slash -> f
                _ if c.is_ascii_alphanumeric() || c == '.' || c == '-' || c == '_' => c,
                _ => '_', // replace other non-alphanumeric with underscore
            }
        })
        .collect()
}

#[cfg(test)]
#[path = "text_utils_tests.rs"]
mod tests;
