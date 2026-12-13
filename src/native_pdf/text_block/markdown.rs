use super::options::{TextBlockFormat, sanitize_for_winansi_text};

// ---------------------------------------------------------------------------
// Practical Markdown AST & parser
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InlineSpan {
    pub text: String,
    pub bold: bool,
    pub italic: bool,
    pub code: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TextBlockItem {
    Heading {
        level: u8,
        spans: Vec<InlineSpan>,
    },
    Paragraph {
        spans: Vec<InlineSpan>,
    },
    BulletItem {
        spans: Vec<InlineSpan>,
    },
    NumberedItem {
        label: String,
        spans: Vec<InlineSpan>,
    },
    Blockquote {
        spans: Vec<InlineSpan>,
    },
    HorizontalRule,
    ColumnBreak,
}

pub fn parse_body(body: &str, format: TextBlockFormat) -> Vec<TextBlockItem> {
    match format {
        TextBlockFormat::Markdown => parse_markdown(body),
        TextBlockFormat::Plain => parse_plain(body),
    }
}

fn parse_plain(body: &str) -> Vec<TextBlockItem> {
    let normalized = body.replace("\r\n", "\n");
    let mut items = Vec::new();
    for raw_line in normalized.split('\n') {
        let trimmed = raw_line.trim();
        if trimmed.is_empty() {
            continue;
        }
        if trimmed.eq_ignore_ascii_case(":::column") {
            items.push(TextBlockItem::ColumnBreak);
            continue;
        }
        let line_text = if let Some(unescaped) = trimmed.strip_prefix("\\:::column") {
            format!(":::column{unescaped}")
        } else {
            raw_line.trim_end().to_string()
        };
        let cleaned = sanitize_for_winansi_text(&line_text);
        if !cleaned.trim().is_empty() {
            items.push(TextBlockItem::Paragraph {
                spans: vec![InlineSpan {
                    text: cleaned,
                    bold: false,
                    italic: false,
                    code: false,
                }],
            });
        }
    }
    items
}

fn parse_markdown(body: &str) -> Vec<TextBlockItem> {
    let normalized = body.replace("\r\n", "\n");
    let mut items: Vec<TextBlockItem> = Vec::new();
    let mut para_buf: Vec<String> = Vec::new();
    let mut quote_buf: Vec<String> = Vec::new();

    let flush_para = |buf: &mut Vec<String>, out: &mut Vec<TextBlockItem>| {
        if !buf.is_empty() {
            let joined = buf.join(" ");
            buf.clear();
            let spans = parse_inline_spans(&joined);
            if !spans.is_empty() {
                out.push(TextBlockItem::Paragraph { spans });
            }
        }
    };

    let flush_quote = |buf: &mut Vec<String>, out: &mut Vec<TextBlockItem>| {
        if !buf.is_empty() {
            let joined = buf.join(" ");
            buf.clear();
            let spans = parse_inline_spans(&joined);
            if !spans.is_empty() {
                out.push(TextBlockItem::Blockquote { spans });
            }
        }
    };

    for raw_line in normalized.split('\n') {
        let trimmed = raw_line.trim();
        if trimmed.is_empty() {
            flush_para(&mut para_buf, &mut items);
            flush_quote(&mut quote_buf, &mut items);
            continue;
        }

        // Manual column split marker (or escaped literal `\:::column`)
        if trimmed.eq_ignore_ascii_case(":::column") {
            flush_para(&mut para_buf, &mut items);
            flush_quote(&mut quote_buf, &mut items);
            items.push(TextBlockItem::ColumnBreak);
            continue;
        }
        if let Some(rest) = trimmed.strip_prefix("\\:::column") {
            flush_quote(&mut quote_buf, &mut items);
            para_buf.push(format!(":::column{rest}"));
            continue;
        }

        // Thematic horizontal rule (`---` or `***`)
        if is_horizontal_rule(trimmed) {
            flush_para(&mut para_buf, &mut items);
            flush_quote(&mut quote_buf, &mut items);
            items.push(TextBlockItem::HorizontalRule);
            continue;
        }

        // ATX headings (#, ##, ###)
        if let Some((level, heading_text)) = parse_atx_heading(trimmed) {
            flush_para(&mut para_buf, &mut items);
            flush_quote(&mut quote_buf, &mut items);
            let spans = parse_inline_spans(heading_text);
            if !spans.is_empty() {
                items.push(TextBlockItem::Heading { level, spans });
            }
            continue;
        }

        // Blockquote (`> ...` or bare `>`)
        if let Some(after_gt) = trimmed.strip_prefix('>') {
            flush_para(&mut para_buf, &mut items);
            let content = after_gt.trim();
            if content.is_empty() {
                flush_quote(&mut quote_buf, &mut items);
            } else {
                quote_buf.push(content.to_string());
            }
            continue;
        }
        flush_quote(&mut quote_buf, &mut items);

        // Unordered list (`- ` or `* `)
        if let Some(rest) = trimmed
            .strip_prefix("- ")
            .or_else(|| trimmed.strip_prefix("* "))
        {
            flush_para(&mut para_buf, &mut items);
            let spans = parse_inline_spans(rest.trim());
            if !spans.is_empty() {
                items.push(TextBlockItem::BulletItem { spans });
            }
            continue;
        }

        // Ordered list (`1. `, `2. `, etc.)
        if let Some((label, rest)) = parse_ordered_list_item(trimmed) {
            flush_para(&mut para_buf, &mut items);
            let spans = parse_inline_spans(rest.trim());
            if !spans.is_empty() {
                items.push(TextBlockItem::NumberedItem { label, spans });
            }
            continue;
        }

        para_buf.push(trimmed.to_string());
    }

    flush_para(&mut para_buf, &mut items);
    flush_quote(&mut quote_buf, &mut items);
    items
}

fn is_horizontal_rule(trimmed: &str) -> bool {
    let compact: String = trimmed.chars().filter(|c| !c.is_whitespace()).collect();
    compact.len() >= 3 && (compact.chars().all(|c| c == '-') || compact.chars().all(|c| c == '*'))
}

fn parse_atx_heading(trimmed: &str) -> Option<(u8, &str)> {
    let hashes = trimmed.bytes().take_while(|&b| b == b'#').count();
    if !(1..=3).contains(&hashes) {
        return None;
    }
    let rest = trimmed.get(hashes..)?;
    if !rest.starts_with(' ') && !rest.starts_with('\t') {
        return None;
    }
    let text = rest.trim().trim_end_matches('#').trim();
    if text.is_empty() {
        return None;
    }
    Some((hashes as u8, text))
}

fn parse_ordered_list_item(trimmed: &str) -> Option<(String, &str)> {
    let digits_len = trimmed.bytes().take_while(|b| b.is_ascii_digit()).count();
    if digits_len == 0 || digits_len > 6 {
        return None;
    }
    let after_digits = trimmed.get(digits_len..)?;
    let rest = after_digits.strip_prefix(". ")?;
    Some((format!("{}.", &trimmed[..digits_len]), rest))
}

/// Parse inline Markdown spans (`***bold italic***`, `**bold**`, `*italic*`, `` `code` ``,
/// and backslash escapes like `\*`, `\#`, `\\`).
pub fn parse_inline_spans(text: &str) -> Vec<InlineSpan> {
    let mut out = Vec::new();
    parse_inline_recursive(text, false, false, 0, &mut out);
    // Merge adjacent spans with identical styling and sanitize for WinAnsi.
    let mut merged: Vec<InlineSpan> = Vec::new();
    for span in out {
        let cleaned = sanitize_for_winansi_text(&span.text);
        if cleaned.is_empty() {
            continue;
        }
        if let Some(last) = merged.last_mut()
            && last.bold == span.bold
            && last.italic == span.italic
            && last.code == span.code
        {
            last.text.push_str(&cleaned);
        } else {
            merged.push(InlineSpan {
                text: cleaned,
                bold: span.bold,
                italic: span.italic,
                code: span.code,
            });
        }
    }
    merged
}

fn parse_inline_recursive(
    input: &str,
    bold: bool,
    italic: bool,
    depth: u8,
    out: &mut Vec<InlineSpan>,
) {
    let mut literal = String::new();
    let bytes = input.as_bytes();
    let mut i = 0usize;

    let flush_lit = |lit: &mut String, out: &mut Vec<InlineSpan>| {
        if !lit.is_empty() {
            out.push(InlineSpan {
                text: std::mem::take(lit),
                bold,
                italic,
                code: false,
            });
        }
    };

    while i < bytes.len() {
        let rest = &input[i..];

        // Backslash escape for Markdown punctuation
        if rest.starts_with('\\') && i + 1 < bytes.len() {
            let next_char = rest[1..].chars().next();
            if let Some(ch) = next_char
                && matches!(ch, '\\' | '*' | '#' | '`' | '_' | '>' | '-' | ':')
            {
                literal.push(ch);
                i += 1 + ch.len_utf8();
                continue;
            }
        }

        // Inline code span: `...`
        if rest.starts_with('`')
            && let Some(end_rel) = rest[1..].find('`')
            && end_rel > 0
        {
            flush_lit(&mut literal, out);
            let code_text = &rest[1..1 + end_rel];
            out.push(InlineSpan {
                text: code_text.to_string(),
                bold,
                italic,
                code: true,
            });
            i += 2 + end_rel;
            continue;
        }

        // Emphasis delimiters (bounded recursion depth)
        if depth < 4 {
            if rest.starts_with("***")
                && let Some(end_rel) = find_closing_delimiter(&rest[3..], "***")
            {
                flush_lit(&mut literal, out);
                parse_inline_recursive(&rest[3..3 + end_rel], true, true, depth + 1, out);
                i += 6 + end_rel;
                continue;
            }
            if rest.starts_with("**")
                && !rest.starts_with("***")
                && let Some(end_rel) = find_closing_delimiter(&rest[2..], "**")
            {
                flush_lit(&mut literal, out);
                parse_inline_recursive(&rest[2..2 + end_rel], true, italic, depth + 1, out);
                i += 4 + end_rel;
                continue;
            }
            if rest.starts_with('*')
                && !rest.starts_with("**")
                && rest[1..].chars().next().is_some_and(|c| !c.is_whitespace())
                && let Some(end_rel) = find_closing_single_star(&rest[1..])
            {
                flush_lit(&mut literal, out);
                parse_inline_recursive(&rest[1..1 + end_rel], bold, true, depth + 1, out);
                i += 2 + end_rel;
                continue;
            }
        }

        if let Some(ch) = rest.chars().next() {
            literal.push(ch);
            i += ch.len_utf8();
        } else {
            break;
        }
    }

    flush_lit(&mut literal, out);
}

fn find_closing_delimiter(slice: &str, delim: &str) -> Option<usize> {
    let mut search_from = 0usize;
    while let Some(rel) = slice[search_from..].find(delim) {
        let pos = search_from + rel;
        let escaped = pos > 0 && slice.as_bytes().get(pos - 1) == Some(&b'\\');
        if !escaped && pos > 0 {
            return Some(pos);
        }
        search_from = pos + delim.len();
    }
    None
}

fn find_closing_single_star(slice: &str) -> Option<usize> {
    let bytes = slice.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() {
        if bytes[i] == b'\\' && i + 1 < bytes.len() {
            i += 2;
            continue;
        }
        if bytes[i] == b'*' {
            // Skip `**` (bold inside italic is handled by recursion)
            if i + 1 < bytes.len() && bytes[i + 1] == b'*' {
                i += 2;
                continue;
            }
            if i > 0 && !slice[..i].ends_with(char::is_whitespace) {
                return Some(i);
            }
        }
        if let Some(ch) = slice[i..].chars().next() {
            i += ch.len_utf8();
        } else {
            break;
        }
    }
    None
}
