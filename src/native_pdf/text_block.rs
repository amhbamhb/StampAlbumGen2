//! Unified Native PDF rich text block engine (`NATIVE_TEXT_BLOCK_START/END`)
//! and shared justified/auto-paginating paragraph layout for `PAGE_TEXT_PARAGRAPH_START`.

use super::{
    Result,
    colour::NamedColour,
    document::Bounds,
    renderer::PdfRuleSegment,
    stamp_text::PositionedStampText,
    text::{MeasuredText, PositionedTextLine},
    units::{mm_to_points, points_to_mm},
};
use oxidize_pdf::text::{Font, TextEncoding, fonts::get_standard_font_metrics, measure_text};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TextBlockAlign {
    Left,
    Center,
    Right,
    Justified,
}

impl TextBlockAlign {
    pub fn parse(value: &str) -> Result<Self> {
        match value.trim().to_ascii_uppercase().as_str() {
            "LEFT" => Ok(Self::Left),
            "CENTER" | "CENTRE" => Ok(Self::Center),
            "RIGHT" => Ok(Self::Right),
            "JUSTIFIED" | "JUSTIFY" => Ok(Self::Justified),
            _ => Err(format!(
                "Invalid text block align `{value}`; expected LEFT, CENTER, RIGHT, or JUSTIFIED"
            )),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TextBlockFormat {
    Markdown,
    Plain,
}

impl TextBlockFormat {
    pub fn parse(value: &str) -> Result<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "markdown" | "md" => Ok(Self::Markdown),
            "plain" | "text" => Ok(Self::Plain),
            _ => Err(format!(
                "Invalid text block format `{value}`; expected markdown or plain"
            )),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ColumnFlow {
    Balanced,
    Sequential,
    Manual,
}

impl ColumnFlow {
    pub fn parse(value: &str) -> Result<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "balanced" => Ok(Self::Balanced),
            "sequential" => Ok(Self::Sequential),
            "manual" => Ok(Self::Manual),
            _ => Err(format!(
                "Invalid column_flow `{value}`; expected balanced, sequential, or manual"
            )),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct TextBlockStyle {
    pub font: String,
    pub size_pt: f64,
    pub align: TextBlockAlign,
    pub color: NamedColour,
    pub line_spacing: f64,
    pub format: TextBlockFormat,
    pub pad_l_mm: f64,
    pub pad_r_mm: f64,
    pub vspace_mm: f64,
    /// Normalized column width ratios summing to `1.0` (1 to 3 columns).
    pub column_ratios: Vec<f64>,
    pub column_gap_mm: f64,
    pub column_flow: ColumnFlow,
    pub column_rule_mm: f64,
    pub column_rule_color: NamedColour,
    pub title_span: bool,
    pub box_border_mm: f64,
    pub box_border_color: NamedColour,
    pub box_fill: Option<NamedColour>,
    pub box_pad_mm: f64,
    pub keep_together: bool,
}

impl TextBlockStyle {
    pub fn default_with_color(default_color: NamedColour) -> Self {
        Self {
            font: "TN".to_string(),
            size_pt: 11.0,
            align: TextBlockAlign::Left,
            color: default_color,
            line_spacing: 1.25,
            format: TextBlockFormat::Markdown,
            pad_l_mm: 0.0,
            pad_r_mm: 0.0,
            vspace_mm: 4.0,
            column_ratios: vec![1.0],
            column_gap_mm: 6.0,
            column_flow: ColumnFlow::Balanced,
            column_rule_mm: 0.0,
            column_rule_color: NamedColour::from_rgb(211, 211, 211), // lightgrey
            title_span: false,
            box_border_mm: 0.0,
            box_border_color: NamedColour::from_rgb(128, 128, 128), // grey
            box_fill: None,
            box_pad_mm: 4.0,
            keep_together: false,
        }
    }

    pub fn has_box(&self) -> bool {
        self.box_border_mm > 0.0 || self.box_fill.is_some()
    }
}

#[derive(Clone, Debug)]
pub struct RenderedPageSlice {
    pub text: Vec<PositionedStampText>,
    pub backgrounds: Vec<(Bounds, NamedColour)>,
    pub frames: Vec<(Bounds, f64, NamedColour)>,
    pub rules: Vec<PdfRuleSegment>,
    pub bottom_y_mm: f64,
}

#[derive(Clone, Debug)]
pub struct TextBlockLayout {
    pub slices: Vec<RenderedPageSlice>,
    pub starts_on_new_page: bool,
    pub final_cursor_y_mm: f64,
}

/// Sanitize arbitrary UTF-8 text into WinAnsi-encodable characters without panicking.
pub fn sanitize_for_winansi_text(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        if ch == '\n' || ch == '\r' {
            out.push('\n');
            continue;
        }
        if ch.is_control() {
            out.push(' ');
            continue;
        }
        let mut buf = [0u8; 4];
        let s = ch.encode_utf8(&mut buf);
        if TextEncoding::WinAnsiEncoding.encode_strict(s).is_ok() {
            out.push(ch);
        } else {
            let replacement = match ch {
                '\u{2010}' | '\u{2011}' | '\u{2012}' | '\u{2212}' => "-",
                '\u{00A0}' | '\u{2009}' | '\u{202F}' | '\u{2002}' | '\u{2003}' => " ",
                '\u{2032}' => "'",
                '\u{2033}' => "\"",
                '\u{00D7}' => "x",
                '\u{2192}' => "->",
                '\u{2190}' => "<-",
                _ => "?",
            };
            out.push_str(replacement);
        }
    }
    out
}

/// Parse `key=value` options inside `NATIVE_TEXT_BLOCK_START (...)`.
///
/// Supports unquoted values (`font=TN`, `columns=60:40`, `box_fill=#F8FAFC`) as well as
/// quoted values containing spaces or parentheses (`color="rgb(30, 74, 122)"`).
pub fn parse_header_options(raw_args: &str, default_color: NamedColour) -> Result<TextBlockStyle> {
    let mut style = TextBlockStyle::default_with_color(default_color);
    let pairs = tokenize_key_value_pairs(raw_args)?;
    for (raw_key, raw_value) in pairs {
        let key = raw_key.to_ascii_lowercase();
        let value = raw_value.trim();
        if value.is_empty() {
            return Err(format!(
                "NATIVE_TEXT_BLOCK_START option `{raw_key}` requires a value"
            ));
        }
        match key.as_str() {
            "font" => {
                let upper = value.to_ascii_uppercase();
                if parse_builtin_font(&upper).is_none() {
                    return Err(format!(
                        "Unsupported text block font `{value}`; expected a built-in font token (HN/HB/HI/HS/TN/TB/TI/TS/CN/CB/CI/CS)"
                    ));
                }
                style.font = upper;
            }
            "size" => {
                let v = parse_finite_f64(value, "size")?;
                if v <= 0.0 || !mm_to_points(v).is_finite() {
                    return Err("NATIVE_TEXT_BLOCK_START `size` must be positive points".into());
                }
                style.size_pt = v;
            }
            "align" => {
                style.align = TextBlockAlign::parse(value)?;
            }
            "color" | "colour" => {
                style.color = NamedColour::parse(value)?;
            }
            "line_spacing" => {
                let v = parse_finite_f64(value, "line_spacing")?;
                if !(1.0..=2.5).contains(&v) {
                    return Err(
                        "NATIVE_TEXT_BLOCK_START `line_spacing` must be between 1.0 and 2.5".into(),
                    );
                }
                style.line_spacing = v;
            }
            "format" => {
                style.format = TextBlockFormat::parse(value)?;
            }
            "pad_l" => {
                style.pad_l_mm = parse_nonneg_f64(value, "pad_l")?;
            }
            "pad_r" => {
                style.pad_r_mm = parse_nonneg_f64(value, "pad_r")?;
            }
            "vspace" => {
                style.vspace_mm = parse_nonneg_f64(value, "vspace")?;
            }
            "columns" => {
                style.column_ratios = parse_column_ratios(value)?;
            }
            "column_gap" => {
                style.column_gap_mm = parse_nonneg_f64(value, "column_gap")?;
            }
            "column_flow" => {
                style.column_flow = ColumnFlow::parse(value)?;
            }
            "column_rule" => {
                style.column_rule_mm = parse_nonneg_f64(value, "column_rule")?;
            }
            "column_rule_color" | "column_rule_colour" => {
                style.column_rule_color = NamedColour::parse(value)?;
            }
            "title_span" => {
                style.title_span = parse_bool(value, "title_span")?;
            }
            "box_border" => {
                style.box_border_mm = parse_nonneg_f64(value, "box_border")?;
            }
            "box_border_color" | "box_border_colour" => {
                style.box_border_color = NamedColour::parse(value)?;
            }
            "box_fill" => {
                if value.eq_ignore_ascii_case("none") {
                    style.box_fill = None;
                } else {
                    style.box_fill = Some(NamedColour::parse(value)?);
                }
            }
            "box_pad" => {
                style.box_pad_mm = parse_nonneg_f64(value, "box_pad")?;
            }
            "keep_together" => {
                style.keep_together = parse_bool(value, "keep_together")?;
            }
            _ => {
                return Err(format!(
                    "Unknown NATIVE_TEXT_BLOCK_START option `{raw_key}`"
                ));
            }
        }
    }
    Ok(style)
}

fn tokenize_key_value_pairs(input: &str) -> Result<Vec<(String, String)>> {
    let mut pairs = Vec::new();
    let mut chars = input.chars().peekable();
    while let Some(&ch) = chars.peek() {
        if ch.is_whitespace() {
            chars.next();
            continue;
        }
        let mut key = String::new();
        while let Some(&c) = chars.peek() {
            if c == '=' || c.is_whitespace() {
                break;
            }
            key.push(c);
            chars.next();
        }
        if key.is_empty() {
            return Err("Invalid option syntax in NATIVE_TEXT_BLOCK_START".into());
        }
        match chars.next() {
            Some('=') => {}
            _ => {
                return Err(format!(
                    "Expected `key=value` option in NATIVE_TEXT_BLOCK_START near `{key}`"
                ));
            }
        }
        let value = match chars.peek().copied() {
            Some(quote @ ('"' | '\'')) => {
                chars.next();
                let mut val = String::new();
                let mut closed = false;
                while let Some(c) = chars.next() {
                    if c == '\\' {
                        if let Some(escaped) = chars.next() {
                            val.push(escaped);
                        } else {
                            return Err(format!(
                                "Unterminated escape in NATIVE_TEXT_BLOCK_START option `{key}`"
                            ));
                        }
                    } else if c == quote {
                        closed = true;
                        break;
                    } else {
                        val.push(c);
                    }
                }
                if !closed {
                    return Err(format!(
                        "Unterminated quoted value for NATIVE_TEXT_BLOCK_START option `{key}`"
                    ));
                }
                if chars.peek().is_some_and(|next| !next.is_whitespace()) {
                    return Err(format!(
                        "Unexpected characters after quoted value for `{key}`"
                    ));
                }
                val
            }
            Some(_) => {
                let mut val = String::new();
                let mut paren_depth = 0usize;
                while let Some(&c) = chars.peek() {
                    if c.is_whitespace() && paren_depth == 0 {
                        break;
                    }
                    if c == '(' {
                        paren_depth += 1;
                    } else if c == ')' {
                        if paren_depth == 0 {
                            return Err(format!(
                                "Unexpected `)` in NATIVE_TEXT_BLOCK_START option `{key}`"
                            ));
                        }
                        paren_depth -= 1;
                    }
                    val.push(c);
                    chars.next();
                }
                if paren_depth != 0 {
                    return Err(format!(
                        "Unbalanced parentheses in NATIVE_TEXT_BLOCK_START option `{key}`"
                    ));
                }
                val
            }
            None => {
                return Err(format!(
                    "NATIVE_TEXT_BLOCK_START option `{key}` is missing a value"
                ));
            }
        };
        pairs.push((key, value));
    }
    Ok(pairs)
}

fn parse_finite_f64(value: &str, key: &str) -> Result<f64> {
    let parsed: f64 = value
        .parse()
        .map_err(|_| format!("Invalid number `{value}` for `{key}`"))?;
    if !parsed.is_finite() {
        return Err(format!("Option `{key}` must be a finite number"));
    }
    Ok(parsed)
}

fn parse_nonneg_f64(value: &str, key: &str) -> Result<f64> {
    let parsed = parse_finite_f64(value, key)?;
    if parsed < 0.0 || !mm_to_points(parsed).is_finite() {
        return Err(format!("Option `{key}` must be non-negative millimetres"));
    }
    Ok(parsed)
}

fn parse_bool(value: &str, key: &str) -> Result<bool> {
    match value.trim().to_ascii_lowercase().as_str() {
        "true" | "yes" | "on" | "1" => Ok(true),
        "false" | "no" | "off" | "0" => Ok(false),
        _ => Err(format!(
            "Invalid boolean `{value}` for `{key}`; expected true or false"
        )),
    }
}

fn parse_column_ratios(value: &str) -> Result<Vec<f64>> {
    let trimmed = value.trim();
    if !trimmed.contains(':') {
        let count: usize = trimmed.parse().map_err(|_| {
            format!("Invalid columns `{value}`; expected 1, 2, 3, or ratios like 60:40")
        })?;
        if !(1..=3).contains(&count) {
            return Err("NATIVE_TEXT_BLOCK_START `columns` must be 1, 2, or 3".into());
        }
        return Ok(vec![1.0 / count as f64; count]);
    }
    let parts: Vec<&str> = trimmed.split(':').collect();
    if !(2..=3).contains(&parts.len()) {
        return Err(
            "Column ratio list must specify 2 or 3 columns (e.g. 60:40 or 30:40:30)".into(),
        );
    }
    let mut raw = Vec::with_capacity(parts.len());
    let mut sum = 0.0;
    for part in parts {
        let n = parse_finite_f64(part.trim(), "columns")?;
        if n <= 0.0 {
            return Err("Column width ratios must be positive numbers".into());
        }
        sum += n;
        raw.push(n);
    }
    if (sum - 100.0).abs() > 0.5 {
        return Err(format!(
            "Column width ratios must sum to 100 (got {sum:.1})"
        ));
    }
    Ok(raw.into_iter().map(|n| n / sum).collect())
}

// ---------------------------------------------------------------------------
// Font family & metrics helpers
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum FontFamily {
    Helvetica,
    Times,
    Courier,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct FontSpec {
    family: FontFamily,
    bold: bool,
    italic: bool,
}

fn parse_builtin_font(token: &str) -> Option<FontSpec> {
    let (family, bold, italic) = match token {
        "HN" => (FontFamily::Helvetica, false, false),
        "HB" => (FontFamily::Helvetica, true, false),
        "HI" => (FontFamily::Helvetica, false, true),
        "HS" => (FontFamily::Helvetica, true, true),
        "TN" => (FontFamily::Times, false, false),
        "TB" => (FontFamily::Times, true, false),
        "TI" => (FontFamily::Times, false, true),
        "TS" => (FontFamily::Times, true, true),
        "CN" => (FontFamily::Courier, false, false),
        "CB" => (FontFamily::Courier, true, false),
        "CI" => (FontFamily::Courier, false, true),
        "CS" => (FontFamily::Courier, true, true),
        _ => return None,
    };
    Some(FontSpec {
        family,
        bold,
        italic,
    })
}

impl FontSpec {
    fn resolve(self, bold: bool, italic: bool, code: bool) -> Self {
        if code {
            Self {
                family: FontFamily::Courier,
                bold,
                italic,
            }
        } else {
            Self {
                family: self.family,
                bold: self.bold || bold,
                italic: self.italic || italic,
            }
        }
    }

    fn token(self) -> &'static str {
        match (self.family, self.bold, self.italic) {
            (FontFamily::Helvetica, false, false) => "HN",
            (FontFamily::Helvetica, true, false) => "HB",
            (FontFamily::Helvetica, false, true) => "HI",
            (FontFamily::Helvetica, true, true) => "HS",
            (FontFamily::Times, false, false) => "TN",
            (FontFamily::Times, true, false) => "TB",
            (FontFamily::Times, false, true) => "TI",
            (FontFamily::Times, true, true) => "TS",
            (FontFamily::Courier, false, false) => "CN",
            (FontFamily::Courier, true, false) => "CB",
            (FontFamily::Courier, false, true) => "CI",
            (FontFamily::Courier, true, true) => "CS",
        }
    }

    fn pdf_font(self) -> Font {
        match (self.family, self.bold, self.italic) {
            (FontFamily::Helvetica, false, false) => Font::Helvetica,
            (FontFamily::Helvetica, true, false) => Font::HelveticaBold,
            (FontFamily::Helvetica, false, true) => Font::HelveticaOblique,
            (FontFamily::Helvetica, true, true) => Font::HelveticaBoldOblique,
            (FontFamily::Times, false, false) => Font::TimesRoman,
            (FontFamily::Times, true, false) => Font::TimesBold,
            (FontFamily::Times, false, true) => Font::TimesItalic,
            (FontFamily::Times, true, true) => Font::TimesBoldItalic,
            (FontFamily::Courier, false, false) => Font::Courier,
            (FontFamily::Courier, true, false) => Font::CourierBold,
            (FontFamily::Courier, false, true) => Font::CourierOblique,
            (FontFamily::Courier, true, true) => Font::CourierBoldOblique,
        }
    }
}

#[derive(Clone, Copy, Debug)]
struct FontMetricsMm {
    ascent_mm: f64,
    natural_line_advance_mm: f64,
}

fn font_metrics_mm(spec: FontSpec, size_pt: f64) -> Result<FontMetricsMm> {
    let font = spec.pdf_font();
    let metrics = get_standard_font_metrics(&font)
        .ok_or("Text font has no verified standard-font metrics")?;
    let ascent_mm = points_to_mm(metrics.to_user_space(metrics.ascender, size_pt));
    let descent_mm = -points_to_mm(metrics.to_user_space(metrics.descender, size_pt));
    let natural_line_advance_mm = points_to_mm(size_pt).max(ascent_mm + descent_mm);
    if !ascent_mm.is_finite() || !descent_mm.is_finite() || !natural_line_advance_mm.is_finite() {
        return Err("Text size overflows native text measurements".into());
    }
    Ok(FontMetricsMm {
        ascent_mm,
        natural_line_advance_mm,
    })
}

fn measure_width_mm(text: &str, spec: FontSpec, size_pt: f64) -> f64 {
    points_to_mm(measure_text(text, &spec.pdf_font(), size_pt))
}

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

// ---------------------------------------------------------------------------
// Span-aware wrapping, WordCluster tokenization, and VisualLine representation
// ---------------------------------------------------------------------------

#[derive(Clone, Debug)]
struct StyledFragment {
    text: String,
    font_spec: FontSpec,
    size_pt: f64,
    colour: NamedColour,
    width_mm: f64,
    ascent_mm: f64,
}

#[derive(Clone, Debug)]
struct WordCluster {
    fragments: Vec<StyledFragment>,
    width_mm: f64,
    /// Space width following this cluster in natural flow.
    space_after_mm: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum LineAlign {
    Left,
    Center,
    Right,
    Justified,
}

#[derive(Clone, Debug)]
enum VisualKind {
    Text {
        clusters: Vec<WordCluster>,
        prefix: Option<StyledFragment>,
        indent_left_mm: f64,
        indent_right_mm: f64,
        align: LineAlign,
        blockquote_bar: bool,
        ascent_mm: f64,
    },
    HorizontalRule {
        thickness_mm: f64,
        colour: NamedColour,
    },
    ColumnBreak,
}

#[derive(Clone, Debug)]
struct VisualLine {
    kind: VisualKind,
    height_mm: f64,
    space_before_mm: f64,
    space_after_mm: f64,
    is_heading: bool,
    block_id: usize,
}

fn build_word_clusters(
    spans: &[InlineSpan],
    base_font: FontSpec,
    size_pt: f64,
    colour: NamedColour,
    force_bold: bool,
    force_italic: bool,
) -> Result<Vec<WordCluster>> {
    let mut clusters: Vec<WordCluster> = Vec::new();
    let mut current_frags: Vec<StyledFragment> = Vec::new();
    let mut current_width = 0.0;
    let mut last_space_mm = measure_width_mm(" ", base_font, size_pt);

    let flush_cluster = |frags: &mut Vec<StyledFragment>,
                         width: &mut f64,
                         space_mm: f64,
                         out: &mut Vec<WordCluster>| {
        if !frags.is_empty() {
            out.push(WordCluster {
                fragments: std::mem::take(frags),
                width_mm: *width,
                space_after_mm: space_mm,
            });
            *width = 0.0;
        }
    };

    for span in spans {
        let spec = base_font.resolve(
            span.bold || force_bold,
            span.italic || force_italic,
            span.code,
        );
        let eff_size = if span.code { size_pt * 0.94 } else { size_pt };
        let metrics = font_metrics_mm(spec, eff_size)?;
        let space_w = measure_width_mm(" ", spec, eff_size);
        let mut token = String::new();
        for ch in span.text.chars() {
            if ch.is_whitespace() {
                if !token.is_empty() {
                    let w = measure_width_mm(&token, spec, eff_size);
                    current_width += w;
                    current_frags.push(StyledFragment {
                        text: std::mem::take(&mut token),
                        font_spec: spec,
                        size_pt: eff_size,
                        colour,
                        width_mm: w,
                        ascent_mm: metrics.ascent_mm,
                    });
                    last_space_mm = space_w;
                }
                flush_cluster(
                    &mut current_frags,
                    &mut current_width,
                    last_space_mm,
                    &mut clusters,
                );
            } else {
                token.push(ch);
            }
        }
        if !token.is_empty() {
            let w = measure_width_mm(&token, spec, eff_size);
            current_width += w;
            current_frags.push(StyledFragment {
                text: token,
                font_spec: spec,
                size_pt: eff_size,
                colour,
                width_mm: w,
                ascent_mm: metrics.ascent_mm,
            });
            last_space_mm = space_w;
        }
    }
    flush_cluster(
        &mut current_frags,
        &mut current_width,
        last_space_mm,
        &mut clusters,
    );
    Ok(clusters)
}

fn split_overlong_cluster(cluster: WordCluster, avail_w: f64) -> Result<Vec<WordCluster>> {
    if cluster.width_mm <= avail_w {
        return Ok(vec![cluster]);
    }
    let mut result = Vec::new();
    let mut cur_frags: Vec<StyledFragment> = Vec::new();
    let mut cur_w = 0.0;
    let space_after = cluster.space_after_mm;

    for frag in cluster.fragments {
        let mut piece = String::new();
        let mut piece_w = 0.0;
        for ch in frag.text.chars() {
            let mut next_piece = piece.clone();
            next_piece.push(ch);
            let next_piece_w = measure_width_mm(&next_piece, frag.font_spec, frag.size_pt);
            if cur_w + next_piece_w > avail_w {
                if !piece.is_empty() {
                    cur_frags.push(StyledFragment {
                        text: std::mem::take(&mut piece),
                        font_spec: frag.font_spec,
                        size_pt: frag.size_pt,
                        colour: frag.colour,
                        width_mm: piece_w,
                        ascent_mm: frag.ascent_mm,
                    });
                    cur_w += piece_w;
                }
                if !cur_frags.is_empty() {
                    result.push(WordCluster {
                        fragments: std::mem::take(&mut cur_frags),
                        width_mm: cur_w,
                        space_after_mm: 0.0,
                    });
                    cur_w = 0.0;
                }
                let mut buf = [0u8; 4];
                let ch_s = ch.encode_utf8(&mut buf);
                let single_w = measure_width_mm(ch_s, frag.font_spec, frag.size_pt);
                if single_w > avail_w {
                    return Err("Text block column width is narrower than a single glyph".into());
                }
                piece.push(ch);
                piece_w = single_w;
            } else {
                piece = next_piece;
                piece_w = next_piece_w;
            }
        }
        if !piece.is_empty() {
            cur_frags.push(StyledFragment {
                text: piece,
                font_spec: frag.font_spec,
                size_pt: frag.size_pt,
                colour: frag.colour,
                width_mm: piece_w,
                ascent_mm: frag.ascent_mm,
            });
            cur_w += piece_w;
        }
    }
    if !cur_frags.is_empty() {
        result.push(WordCluster {
            fragments: cur_frags,
            width_mm: cur_w,
            space_after_mm: space_after,
        });
    }
    Ok(result)
}

fn wrap_clusters_to_lines(
    clusters: Vec<WordCluster>,
    avail_w: f64,
) -> Result<Vec<Vec<WordCluster>>> {
    if !avail_w.is_finite() || avail_w <= 1.0 {
        return Err("Text block column width leaves no room for text".into());
    }
    let mut expanded = Vec::with_capacity(clusters.len());
    for cluster in clusters {
        if cluster.width_mm > avail_w {
            expanded.extend(split_overlong_cluster(cluster, avail_w)?);
        } else {
            expanded.push(cluster);
        }
    }
    let mut lines: Vec<Vec<WordCluster>> = Vec::new();
    let mut cur_line: Vec<WordCluster> = Vec::new();
    let mut cur_w = 0.0;
    for cluster in expanded {
        if cur_line.is_empty() {
            cur_w = cluster.width_mm;
            cur_line.push(cluster);
        } else {
            let gap = cur_line.last().map(|c| c.space_after_mm).unwrap_or(0.0);
            if cur_w + gap + cluster.width_mm <= avail_w + 1e-6 {
                cur_w += gap + cluster.width_mm;
                cur_line.push(cluster);
            } else {
                lines.push(std::mem::take(&mut cur_line));
                cur_w = cluster.width_mm;
                cur_line.push(cluster);
            }
        }
    }
    if !cur_line.is_empty() {
        lines.push(cur_line);
    }
    Ok(lines)
}

fn wrap_block_item(
    item: &TextBlockItem,
    block_id: usize,
    style: &TextBlockStyle,
    base_font: FontSpec,
    base_line_h: f64,
    col_w: f64,
    paragraph_gap_factor: f64,
) -> Result<Vec<VisualLine>> {
    match item {
        TextBlockItem::ColumnBreak => Ok(vec![VisualLine {
            kind: VisualKind::ColumnBreak,
            height_mm: 0.0,
            space_before_mm: 0.0,
            space_after_mm: 0.0,
            is_heading: false,
            block_id,
        }]),
        TextBlockItem::HorizontalRule => Ok(vec![VisualLine {
            kind: VisualKind::HorizontalRule {
                thickness_mm: 0.25,
                colour: NamedColour::from_rgb(160, 160, 160),
            },
            height_mm: 0.3,
            space_before_mm: base_line_h * 0.55,
            space_after_mm: base_line_h * 0.55,
            is_heading: false,
            block_id,
        }]),
        TextBlockItem::Heading { level, spans } => {
            let (scale, before_f, after_f) = match level {
                1 => (1.45, 0.75, 0.35),
                2 => (1.25, 0.65, 0.28),
                _ => (1.10, 0.50, 0.22),
            };
            let h_size = style.size_pt * scale;
            let h_spec = base_font.resolve(true, false, false);
            let h_metrics = font_metrics_mm(h_spec, h_size)?;
            let line_h = h_metrics.natural_line_advance_mm * style.line_spacing;
            let clusters = build_word_clusters(spans, base_font, h_size, style.color, true, false)?;
            let wrapped = wrap_clusters_to_lines(clusters, col_w)?;
            let h_align = match style.align {
                TextBlockAlign::Center => LineAlign::Center,
                TextBlockAlign::Right => LineAlign::Right,
                TextBlockAlign::Left | TextBlockAlign::Justified => LineAlign::Left,
            };
            let count = wrapped.len();
            let mut out = Vec::with_capacity(count);
            for (idx, line_clusters) in wrapped.into_iter().enumerate() {
                let ascent = max_cluster_ascent(&line_clusters, h_metrics.ascent_mm);
                out.push(VisualLine {
                    kind: VisualKind::Text {
                        clusters: line_clusters,
                        prefix: None,
                        indent_left_mm: 0.0,
                        indent_right_mm: 0.0,
                        align: h_align,
                        blockquote_bar: false,
                        ascent_mm: ascent,
                    },
                    height_mm: line_h,
                    space_before_mm: if idx == 0 {
                        base_line_h * before_f
                    } else {
                        0.0
                    },
                    space_after_mm: if idx + 1 == count {
                        base_line_h * after_f
                    } else {
                        0.0
                    },
                    is_heading: true,
                    block_id,
                });
            }
            Ok(out)
        }
        TextBlockItem::Paragraph { spans } => {
            let metrics = font_metrics_mm(base_font, style.size_pt)?;
            let line_h = metrics.natural_line_advance_mm * style.line_spacing;
            let clusters =
                build_word_clusters(spans, base_font, style.size_pt, style.color, false, false)?;
            let wrapped = wrap_clusters_to_lines(clusters, col_w)?;
            let count = wrapped.len();
            let mut out = Vec::with_capacity(count);
            for (idx, line_clusters) in wrapped.into_iter().enumerate() {
                let is_last = idx + 1 == count;
                let align = resolve_line_align(style.align, is_last);
                let ascent = max_cluster_ascent(&line_clusters, metrics.ascent_mm);
                out.push(VisualLine {
                    kind: VisualKind::Text {
                        clusters: line_clusters,
                        prefix: None,
                        indent_left_mm: 0.0,
                        indent_right_mm: 0.0,
                        align,
                        blockquote_bar: false,
                        ascent_mm: ascent,
                    },
                    height_mm: line_h,
                    space_before_mm: if idx == 0 {
                        base_line_h * paragraph_gap_factor
                    } else {
                        0.0
                    },
                    space_after_mm: 0.0,
                    is_heading: false,
                    block_id,
                });
            }
            Ok(out)
        }
        TextBlockItem::BulletItem { spans } => {
            let indent = (style.size_pt * 0.45).clamp(3.8, 7.0);
            let avail_w = col_w - indent;
            if avail_w <= 2.0 {
                return Err("Text block column width is too narrow for list items".into());
            }
            let metrics = font_metrics_mm(base_font, style.size_pt)?;
            let line_h = metrics.natural_line_advance_mm * style.line_spacing;
            let bullet_text = sanitize_for_winansi_text("\u{2022}");
            let bullet_w = measure_width_mm(&bullet_text, base_font, style.size_pt);
            let clusters =
                build_word_clusters(spans, base_font, style.size_pt, style.color, false, false)?;
            let wrapped = wrap_clusters_to_lines(clusters, avail_w)?;
            let count = wrapped.len();
            let mut out = Vec::with_capacity(count);
            for (idx, line_clusters) in wrapped.into_iter().enumerate() {
                let is_last = idx + 1 == count;
                let align = resolve_line_align(style.align, is_last);
                let ascent = max_cluster_ascent(&line_clusters, metrics.ascent_mm);
                let prefix = if idx == 0 {
                    Some(StyledFragment {
                        text: bullet_text.clone(),
                        font_spec: base_font,
                        size_pt: style.size_pt,
                        colour: style.color,
                        width_mm: bullet_w,
                        ascent_mm: metrics.ascent_mm,
                    })
                } else {
                    None
                };
                out.push(VisualLine {
                    kind: VisualKind::Text {
                        clusters: line_clusters,
                        prefix,
                        indent_left_mm: indent,
                        indent_right_mm: 0.0,
                        align,
                        blockquote_bar: false,
                        ascent_mm: ascent,
                    },
                    height_mm: line_h,
                    space_before_mm: if idx == 0 { base_line_h * 0.18 } else { 0.0 },
                    space_after_mm: 0.0,
                    is_heading: false,
                    block_id,
                });
            }
            Ok(out)
        }
        TextBlockItem::NumberedItem { label, spans } => {
            let label_clean = sanitize_for_winansi_text(label);
            let label_w = measure_width_mm(&label_clean, base_font, style.size_pt);
            let indent = (label_w + 1.8).max((style.size_pt * 0.55).clamp(5.0, 9.0));
            let avail_w = col_w - indent;
            if avail_w <= 2.0 {
                return Err("Text block column width is too narrow for numbered lists".into());
            }
            let metrics = font_metrics_mm(base_font, style.size_pt)?;
            let line_h = metrics.natural_line_advance_mm * style.line_spacing;
            let clusters =
                build_word_clusters(spans, base_font, style.size_pt, style.color, false, false)?;
            let wrapped = wrap_clusters_to_lines(clusters, avail_w)?;
            let count = wrapped.len();
            let mut out = Vec::with_capacity(count);
            for (idx, line_clusters) in wrapped.into_iter().enumerate() {
                let is_last = idx + 1 == count;
                let align = resolve_line_align(style.align, is_last);
                let ascent = max_cluster_ascent(&line_clusters, metrics.ascent_mm);
                let prefix = if idx == 0 {
                    Some(StyledFragment {
                        text: label_clean.clone(),
                        font_spec: base_font,
                        size_pt: style.size_pt,
                        colour: style.color,
                        width_mm: label_w,
                        ascent_mm: metrics.ascent_mm,
                    })
                } else {
                    None
                };
                out.push(VisualLine {
                    kind: VisualKind::Text {
                        clusters: line_clusters,
                        prefix,
                        indent_left_mm: indent,
                        indent_right_mm: 0.0,
                        align,
                        blockquote_bar: false,
                        ascent_mm: ascent,
                    },
                    height_mm: line_h,
                    space_before_mm: if idx == 0 { base_line_h * 0.18 } else { 0.0 },
                    space_after_mm: 0.0,
                    is_heading: false,
                    block_id,
                });
            }
            Ok(out)
        }
        TextBlockItem::Blockquote { spans } => {
            let indent_l = 5.0;
            let indent_r = 2.0;
            let avail_w = col_w - indent_l - indent_r;
            if avail_w <= 2.0 {
                return Err("Text block column width is too narrow for blockquotes".into());
            }
            let q_spec = base_font.resolve(false, true, false);
            let metrics = font_metrics_mm(q_spec, style.size_pt)?;
            let line_h = metrics.natural_line_advance_mm * style.line_spacing;
            let clusters =
                build_word_clusters(spans, base_font, style.size_pt, style.color, false, true)?;
            let wrapped = wrap_clusters_to_lines(clusters, avail_w)?;
            let count = wrapped.len();
            let mut out = Vec::with_capacity(count);
            for (idx, line_clusters) in wrapped.into_iter().enumerate() {
                let is_last = idx + 1 == count;
                let align = resolve_line_align(style.align, is_last);
                let ascent = max_cluster_ascent(&line_clusters, metrics.ascent_mm);
                out.push(VisualLine {
                    kind: VisualKind::Text {
                        clusters: line_clusters,
                        prefix: None,
                        indent_left_mm: indent_l,
                        indent_right_mm: indent_r,
                        align,
                        blockquote_bar: true,
                        ascent_mm: ascent,
                    },
                    height_mm: line_h,
                    space_before_mm: if idx == 0 { base_line_h * 0.45 } else { 0.0 },
                    space_after_mm: if is_last { base_line_h * 0.45 } else { 0.0 },
                    is_heading: false,
                    block_id,
                });
            }
            Ok(out)
        }
    }
}

fn resolve_line_align(align: TextBlockAlign, is_last_line: bool) -> LineAlign {
    match align {
        TextBlockAlign::Left => LineAlign::Left,
        TextBlockAlign::Center => LineAlign::Center,
        TextBlockAlign::Right => LineAlign::Right,
        TextBlockAlign::Justified => {
            if is_last_line {
                LineAlign::Left
            } else {
                LineAlign::Justified
            }
        }
    }
}

fn max_cluster_ascent(clusters: &[WordCluster], fallback: f64) -> f64 {
    clusters
        .iter()
        .flat_map(|c| c.fragments.iter())
        .map(|f| f.ascent_mm)
        .fold(fallback, f64::max)
}

// ---------------------------------------------------------------------------
// Multi-column pagination, balanced flow, orphan protection, & box rendering
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug)]
struct ColumnRect {
    left: f64,
    width: f64,
}

#[derive(Clone, Debug)]
struct PlacedLine {
    col_left: f64,
    col_width: f64,
    top_y: f64,
    line: VisualLine,
}

#[derive(Clone, Debug)]
struct PagePlan {
    box_top: f64,
    columns_top: f64,
    content_bottom: f64,
    box_bottom: f64,
    /// Number of columns actually populated on this page (for column_rule).
    populated_cols: usize,
    placed: Vec<PlacedLine>,
}

/// Lay out a unified `NATIVE_TEXT_BLOCK_START/END` block starting at `start_y_mm` within
/// `content_bounds`, automatically paginating onto continuation pages as needed.
pub fn layout_text_block(
    style: &TextBlockStyle,
    body: &str,
    content_bounds: Bounds,
    start_y_mm: f64,
) -> Result<TextBlockLayout> {
    layout_text_block_inner(style, body, content_bounds, start_y_mm, 0.45)
}

/// Lay out a legacy `PAGE_TEXT_PARAGRAPH_START/END` block using true `JUSTIFIED` alignment
/// and automatic multi-page continuation while preserving classic single-spaced line advance.
#[allow(clippy::too_many_arguments)]
pub fn layout_legacy_paragraph(
    font: &str,
    size_pt: f64,
    align: TextBlockAlign,
    color: NamedColour,
    left_pad_mm: f64,
    right_pad_mm: f64,
    vspace_mm: f64,
    body: &str,
    content_bounds: Bounds,
    start_y_mm: f64,
) -> Result<TextBlockLayout> {
    let upper_font = font.trim().to_ascii_uppercase();
    if parse_builtin_font(&upper_font).is_none() {
        return Err("Text font must be a supported built-in AlbumEasy font token".into());
    }
    if !size_pt.is_finite() || size_pt <= 0.0 {
        return Err("Text size must be finite and positive points".into());
    }
    let mut style = TextBlockStyle::default_with_color(color);
    style.font = upper_font;
    style.size_pt = size_pt;
    style.align = align;
    style.line_spacing = 1.0;
    style.format = TextBlockFormat::Plain;
    style.pad_l_mm = left_pad_mm;
    style.pad_r_mm = right_pad_mm;
    style.vspace_mm = vspace_mm;
    style.column_ratios = vec![1.0];
    layout_text_block_inner(&style, body, content_bounds, start_y_mm, 0.0)
}

fn layout_text_block_inner(
    style: &TextBlockStyle,
    body: &str,
    content_bounds: Bounds,
    start_y_mm: f64,
    paragraph_gap_factor: f64,
) -> Result<TextBlockLayout> {
    let mut blocks = parse_body(body, style.format);
    if blocks.is_empty() {
        return Ok(TextBlockLayout {
            slices: Vec::new(),
            starts_on_new_page: false,
            final_cursor_y_mm: start_y_mm,
        });
    }

    let base_font = parse_builtin_font(&style.font)
        .ok_or("Text font must be a supported built-in AlbumEasy font token")?;
    let base_metrics = font_metrics_mm(base_font, style.size_pt)?;
    let base_line_h = base_metrics.natural_line_advance_mm * style.line_spacing;

    let outer_left = content_bounds.left + style.pad_l_mm;
    let outer_right = content_bounds.right - style.pad_r_mm;
    let outer_w = outer_right - outer_left;
    if !outer_w.is_finite() || outer_w <= 2.0 {
        return Err("Text block padding leaves no text width".into());
    }

    let box_pad = if style.has_box() {
        style.box_pad_mm
    } else {
        0.0
    };
    let inner_left = outer_left + box_pad;
    let inner_right = outer_right - box_pad;
    let inner_w = inner_right - inner_left;
    if !inner_w.is_finite() || inner_w <= 2.0 {
        return Err("Text block box padding leaves no text width".into());
    }

    let num_cols = style.column_ratios.len();
    let total_gap = style.column_gap_mm * (num_cols.saturating_sub(1) as f64);
    let cols_net_w = inner_w - total_gap;
    if cols_net_w <= (num_cols as f64) * 4.0 {
        return Err("Text block columns and gap leave no usable column width".into());
    }
    let mut cols = Vec::with_capacity(num_cols);
    let mut x_cursor = inner_left;
    for &ratio in &style.column_ratios {
        let w = cols_net_w * ratio;
        cols.push(ColumnRect {
            left: x_cursor,
            width: w,
        });
        x_cursor += w + style.column_gap_mm;
    }

    // Optional full-width spanned H1 title before columns
    let spanned_title_lines = if style.title_span
        && num_cols > 1
        && matches!(
            blocks.first(),
            Some(TextBlockItem::Heading { level: 1, .. })
        ) {
        let first = blocks.remove(0);
        wrap_block_item(
            &first,
            0,
            style,
            base_font,
            base_line_h,
            inner_w,
            paragraph_gap_factor,
        )?
    } else {
        Vec::new()
    };

    let at_page_top = start_y_mm >= content_bounds.top - 0.5;
    let first_attempt = plan_all_pages(
        style,
        &blocks,
        &spanned_title_lines,
        base_font,
        base_line_h,
        inner_left,
        inner_w,
        &cols,
        box_pad,
        content_bounds,
        start_y_mm,
        paragraph_gap_factor,
    );

    let (starts_on_new_page, plans) = match first_attempt {
        Ok(plans) if style.keep_together && !at_page_top && plans.len() > 1 => {
            let fresh_plans = plan_all_pages(
                style,
                &blocks,
                &spanned_title_lines,
                base_font,
                base_line_h,
                inner_left,
                inner_w,
                &cols,
                box_pad,
                content_bounds,
                content_bounds.top,
                paragraph_gap_factor,
            )?;
            if fresh_plans.len() < plans.len() {
                (true, fresh_plans)
            } else {
                (false, plans)
            }
        }
        Ok(plans) => {
            // If the first page slice ended up empty (because nothing fit in the tiny remainder
            // at the bottom of the starting page), treat the layout as starting on a fresh page.
            if plans.len() > 1 && plans[0].placed.is_empty() {
                (true, plans.into_iter().skip(1).collect())
            } else {
                (false, plans)
            }
        }
        Err(_) if !at_page_top => {
            let fresh_plans = plan_all_pages(
                style,
                &blocks,
                &spanned_title_lines,
                base_font,
                base_line_h,
                inner_left,
                inner_w,
                &cols,
                box_pad,
                content_bounds,
                content_bounds.top,
                paragraph_gap_factor,
            )?;
            (true, fresh_plans)
        }
        Err(err) => return Err(err),
    };

    let outer_bounds_x = (outer_left, outer_right);
    let total_slices = plans.len();
    let mut slices = Vec::with_capacity(total_slices);
    for (slice_idx, plan) in plans.into_iter().enumerate() {
        slices.push(render_page_plan(
            &plan,
            style,
            &cols,
            outer_bounds_x,
            slice_idx,
            total_slices,
        )?);
    }

    let final_bottom = slices.last().map(|s| s.bottom_y_mm).unwrap_or(start_y_mm);
    let final_cursor_y_mm = (final_bottom - style.vspace_mm).max(content_bounds.bottom);

    Ok(TextBlockLayout {
        slices,
        starts_on_new_page,
        final_cursor_y_mm,
    })
}

#[allow(clippy::too_many_arguments)]
fn plan_all_pages(
    style: &TextBlockStyle,
    blocks: &[TextBlockItem],
    spanned_title: &[VisualLine],
    base_font: FontSpec,
    base_line_h: f64,
    inner_left: f64,
    inner_w: f64,
    cols: &[ColumnRect],
    box_pad: f64,
    content_bounds: Bounds,
    first_page_start_y: f64,
    paragraph_gap_factor: f64,
) -> Result<Vec<PagePlan>> {
    let full_page_h = content_bounds.top - content_bounds.bottom;
    if full_page_h <= box_pad * 2.0 + 1.0 {
        return Err("Page content height is too small for text block".into());
    }

    if style.column_flow == ColumnFlow::Manual && cols.len() > 1 {
        return plan_manual_columns(
            style,
            blocks,
            spanned_title,
            base_font,
            base_line_h,
            inner_left,
            inner_w,
            cols,
            box_pad,
            content_bounds,
            first_page_start_y,
            paragraph_gap_factor,
        );
    }

    // Wrap all blocks into VisualLines.
    // For equal-width columns (1, 2, 3, 50:50), all columns share the same wrap width.
    // For unequal ratios (e.g. 60:40) in sequential/balanced flow, use the narrowest column width
    // if single-wrap or wrap per-column dynamically when column widths differ.
    let equal_cols = cols
        .windows(2)
        .all(|pair| (pair[0].width - pair[1].width).abs() < 1e-4);

    if equal_cols {
        let mut all_lines = Vec::new();
        for (idx, item) in blocks.iter().enumerate() {
            let mut wrapped = wrap_block_item(
                item,
                idx + 1,
                style,
                base_font,
                base_line_h,
                cols[0].width,
                paragraph_gap_factor,
            )?;
            // In sequential/balanced flow, ignore ColumnBreak markers (treat as no-op)
            wrapped.retain(|l| !matches!(l.kind, VisualKind::ColumnBreak));
            all_lines.extend(wrapped);
        }
        plan_equal_width_pages(
            style,
            &all_lines,
            spanned_title,
            inner_left,
            inner_w,
            cols,
            box_pad,
            content_bounds,
            first_page_start_y,
        )
    } else {
        plan_unequal_width_pages(
            style,
            blocks,
            spanned_title,
            base_font,
            base_line_h,
            inner_left,
            inner_w,
            cols,
            box_pad,
            content_bounds,
            first_page_start_y,
            paragraph_gap_factor,
        )
    }
}

#[allow(clippy::too_many_arguments)]
fn plan_equal_width_pages(
    style: &TextBlockStyle,
    lines: &[VisualLine],
    spanned_title: &[VisualLine],
    inner_left: f64,
    inner_w: f64,
    cols: &[ColumnRect],
    box_pad: f64,
    content_bounds: Bounds,
    first_page_start_y: f64,
) -> Result<Vec<PagePlan>> {
    let mut plans = Vec::new();
    let mut cursor = 0usize;
    let mut title_pending = !spanned_title.is_empty();
    let mut page_start_y = first_page_start_y;
    let mut is_first_page = true;

    while cursor < lines.len() || title_pending {
        let box_top = page_start_y;
        let inner_top = box_top - box_pad;
        let min_inner_bottom = content_bounds.bottom + box_pad;
        let avail_h = inner_top - min_inner_bottom;

        // Place optional spanned title on the first page that has room for it
        let mut placed = Vec::new();
        let mut columns_top = inner_top;
        if title_pending {
            let title_h = measure_lines_height(spanned_title);
            let min_needed = title_h + lines.first().map(|l| l.height_mm).unwrap_or(0.0);
            if min_needed > avail_h {
                if is_first_page && first_page_start_y < content_bounds.top - 0.5 {
                    plans.push(PagePlan {
                        box_top,
                        columns_top: inner_top,
                        content_bottom: inner_top,
                        box_bottom: box_top,
                        populated_cols: 0,
                        placed: Vec::new(),
                    });
                    page_start_y = content_bounds.top;
                    is_first_page = false;
                    continue;
                }
                if title_h > avail_h {
                    return Err("Spanned heading exceeds available page height".into());
                }
            }
            let mut y = inner_top;
            let mut prev_after = 0.0_f64;
            for (idx, line) in spanned_title.iter().enumerate() {
                if idx > 0 {
                    y -= prev_after.max(line.space_before_mm);
                }
                placed.push(PlacedLine {
                    col_left: inner_left,
                    col_width: inner_w,
                    top_y: y,
                    line: line.clone(),
                });
                y -= line.height_mm;
                prev_after = line.space_after_mm;
            }
            columns_top = y - prev_after;
            title_pending = false;
        }

        let col_avail_h = columns_top - min_inner_bottom;
        let prev_cursor = cursor;
        let mut populated_cols = 0usize;
        let mut lowest_y = columns_top;

        if cursor < lines.len() {
            if col_avail_h <= 0.0 {
                if is_first_page
                    && first_page_start_y < content_bounds.top - 0.5
                    && placed.is_empty()
                {
                    plans.push(PagePlan {
                        box_top,
                        columns_top,
                        content_bottom: columns_top,
                        box_bottom: box_top,
                        populated_cols: 0,
                        placed,
                    });
                    page_start_y = content_bounds.top;
                    is_first_page = false;
                    continue;
                }
                return Err("Text block exceeds available page height".into());
            }

            let target_h = if cols.len() > 1 && style.column_flow == ColumnFlow::Balanced {
                let (full_end, _) = simulate_equal_columns(lines, cursor, cols.len(), col_avail_h);
                if full_end >= lines.len() {
                    // Remaining lines all fit on this page: binary-search minimum balanced height!
                    let mut lo = lines[cursor].height_mm;
                    let mut hi = col_avail_h;
                    for _ in 0..22 {
                        let mid = (lo + hi) * 0.5;
                        let (end_idx, _) = simulate_equal_columns(lines, cursor, cols.len(), mid);
                        if end_idx >= lines.len() {
                            hi = mid;
                        } else {
                            lo = mid;
                        }
                    }
                    hi
                } else {
                    col_avail_h
                }
            } else {
                col_avail_h
            };

            let (next_cursor, col_slices) =
                simulate_equal_columns(lines, cursor, cols.len(), target_h);

            if next_cursor == prev_cursor {
                if is_first_page
                    && first_page_start_y < content_bounds.top - 0.5
                    && placed.is_empty()
                {
                    plans.push(PagePlan {
                        box_top,
                        columns_top,
                        content_bottom: columns_top,
                        box_bottom: box_top,
                        populated_cols: 0,
                        placed,
                    });
                    page_start_y = content_bounds.top;
                    is_first_page = false;
                    continue;
                }
                return Err("Text block line exceeds full page height".into());
            }

            for (col_idx, range) in col_slices.into_iter().enumerate() {
                if range.is_empty() {
                    continue;
                }
                populated_cols = populated_cols.max(col_idx + 1);
                let col = cols[col_idx];
                let mut y = columns_top;
                let mut prev_after = 0.0_f64;
                for (local_i, line_idx) in range.enumerate() {
                    let line = &lines[line_idx];
                    if local_i > 0 {
                        y -= prev_after.max(line.space_before_mm);
                    }
                    placed.push(PlacedLine {
                        col_left: col.left,
                        col_width: col.width,
                        top_y: y,
                        line: line.clone(),
                    });
                    y -= line.height_mm;
                    prev_after = line.space_after_mm;
                }
                lowest_y = lowest_y.min(y);
            }
            cursor = next_cursor;
        }

        let box_bottom = (lowest_y - box_pad).max(content_bounds.bottom);
        plans.push(PagePlan {
            box_top,
            columns_top,
            content_bottom: lowest_y,
            box_bottom,
            populated_cols,
            placed,
        });

        page_start_y = content_bounds.top;
        is_first_page = false;
    }

    Ok(plans)
}

/// Simulate filling `num_cols` columns of height `max_h` starting at `start_idx`,
/// applying heading orphan protection (heading + at least 2 lines of the following block).
fn simulate_equal_columns(
    lines: &[VisualLine],
    start_idx: usize,
    num_cols: usize,
    max_h: f64,
) -> (usize, Vec<std::ops::Range<usize>>) {
    let mut cursor = start_idx;
    let mut ranges = Vec::with_capacity(num_cols);
    for _ in 0..num_cols {
        let col_start = cursor;
        let mut used_h = 0.0_f64;
        let mut prev_after = 0.0_f64;
        while cursor < lines.len() {
            let line = &lines[cursor];
            let gap = if cursor == col_start {
                0.0
            } else {
                prev_after.max(line.space_before_mm)
            };
            // Heading orphan protection: if starting a heading and the column is non-empty,
            // ensure the heading plus up to 2 lines of the next non-heading block fit.
            if line.is_heading
                && cursor > col_start
                && (cursor == 0 || lines[cursor - 1].block_id != line.block_id)
            {
                let needed = heading_group_min_height(lines, cursor).min(max_h);
                if used_h + gap + needed > max_h + 1e-6 {
                    break;
                }
            }
            if used_h + gap + line.height_mm > max_h + 1e-6 {
                break;
            }
            used_h += gap + line.height_mm;
            prev_after = line.space_after_mm;
            cursor += 1;
        }
        ranges.push(col_start..cursor);
    }
    (cursor, ranges)
}

fn heading_group_min_height(lines: &[VisualLine], heading_start: usize) -> f64 {
    let heading_block = lines[heading_start].block_id;
    let mut idx = heading_start;
    let mut h = 0.0_f64;
    let mut prev_after = 0.0_f64;
    while idx < lines.len() && lines[idx].block_id == heading_block {
        if idx > heading_start {
            h += prev_after.max(lines[idx].space_before_mm);
        }
        h += lines[idx].height_mm;
        prev_after = lines[idx].space_after_mm;
        idx += 1;
    }
    // Include up to 2 lines of the immediately following non-heading block
    if idx < lines.len() && !lines[idx].is_heading {
        let next_block = lines[idx].block_id;
        let mut count = 0usize;
        while idx < lines.len() && lines[idx].block_id == next_block && count < 2 {
            h += prev_after.max(lines[idx].space_before_mm);
            h += lines[idx].height_mm;
            prev_after = lines[idx].space_after_mm;
            idx += 1;
            count += 1;
        }
    }
    h
}

fn measure_lines_height(lines: &[VisualLine]) -> f64 {
    let mut h = 0.0;
    let mut prev_after = 0.0_f64;
    for (idx, line) in lines.iter().enumerate() {
        if idx > 0 {
            h += prev_after.max(line.space_before_mm);
        }
        h += line.height_mm;
        prev_after = line.space_after_mm;
    }
    h
}

/// Manual column flow (`column_flow=manual`): each `:::column` marker advances to the next
/// column, wrapping each section to its exact column width (supporting `60:40`, `30:40:30`, etc.).
#[allow(clippy::too_many_arguments)]
fn plan_manual_columns(
    style: &TextBlockStyle,
    blocks: &[TextBlockItem],
    spanned_title: &[VisualLine],
    base_font: FontSpec,
    base_line_h: f64,
    inner_left: f64,
    inner_w: f64,
    cols: &[ColumnRect],
    box_pad: f64,
    content_bounds: Bounds,
    first_page_start_y: f64,
    paragraph_gap_factor: f64,
) -> Result<Vec<PagePlan>> {
    // Split blocks into manual column sections at `ColumnBreak` markers.
    let mut sections: Vec<Vec<(usize, &TextBlockItem)>> = vec![Vec::new()];
    for (idx, item) in blocks.iter().enumerate() {
        if matches!(item, TextBlockItem::ColumnBreak) {
            sections.push(Vec::new());
        } else if let Some(last) = sections.last_mut() {
            last.push((idx + 1, item));
        }
    }

    // Group sections into page rows of up to `cols.len()` sections each.
    let mut plans = Vec::new();
    let mut title_pending = !spanned_title.is_empty();
    let mut page_start_y = first_page_start_y;
    let mut is_first_page = true;

    for chunk in sections.chunks(cols.len()) {
        // Wrap each section to its assigned column width
        let mut col_lines: Vec<Vec<VisualLine>> = Vec::with_capacity(chunk.len());
        for (col_idx, sec) in chunk.iter().enumerate() {
            let mut wrapped_sec = Vec::new();
            for &(block_id, item) in sec {
                wrapped_sec.extend(wrap_block_item(
                    item,
                    block_id,
                    style,
                    base_font,
                    base_line_h,
                    cols[col_idx].width,
                    paragraph_gap_factor,
                )?);
            }
            col_lines.push(wrapped_sec);
        }

        let mut cursors = vec![0usize; col_lines.len()];
        loop {
            let any_remaining = cursors
                .iter()
                .enumerate()
                .any(|(i, &c)| c < col_lines[i].len());
            if !any_remaining && !title_pending {
                break;
            }

            let box_top = page_start_y;
            let inner_top = box_top - box_pad;
            let min_inner_bottom = content_bounds.bottom + box_pad;
            let avail_h = inner_top - min_inner_bottom;

            let mut placed = Vec::new();
            let mut columns_top = inner_top;

            if title_pending {
                let title_h = measure_lines_height(spanned_title);
                if title_h > avail_h {
                    if is_first_page && first_page_start_y < content_bounds.top - 0.5 {
                        plans.push(PagePlan {
                            box_top,
                            columns_top: inner_top,
                            content_bottom: inner_top,
                            box_bottom: box_top,
                            populated_cols: 0,
                            placed: Vec::new(),
                        });
                        page_start_y = content_bounds.top;
                        is_first_page = false;
                        continue;
                    }
                    return Err("Spanned heading exceeds available page height".into());
                }
                let mut y = inner_top;
                let mut prev_after = 0.0_f64;
                for (idx, line) in spanned_title.iter().enumerate() {
                    if idx > 0 {
                        y -= prev_after.max(line.space_before_mm);
                    }
                    placed.push(PlacedLine {
                        col_left: inner_left,
                        col_width: inner_w,
                        top_y: y,
                        line: line.clone(),
                    });
                    y -= line.height_mm;
                    prev_after = line.space_after_mm;
                }
                columns_top = y - prev_after;
                title_pending = false;
            }

            let col_avail_h = columns_top - min_inner_bottom;
            let mut progressed = false;
            let mut populated_cols = 0usize;
            let mut lowest_y = columns_top;

            for (col_idx, lines) in col_lines.iter().enumerate() {
                let start = cursors[col_idx];
                if start >= lines.len() {
                    continue;
                }
                let (next_c, ranges) = simulate_equal_columns(lines, start, 1, col_avail_h);
                if next_c > start {
                    progressed = true;
                    populated_cols = populated_cols.max(col_idx + 1);
                    let col = cols[col_idx];
                    let mut y = columns_top;
                    let mut prev_after = 0.0_f64;
                    if let Some(range) = ranges.first() {
                        for (local_i, line_idx) in range.clone().enumerate() {
                            let line = &lines[line_idx];
                            if local_i > 0 {
                                y -= prev_after.max(line.space_before_mm);
                            }
                            placed.push(PlacedLine {
                                col_left: col.left,
                                col_width: col.width,
                                top_y: y,
                                line: line.clone(),
                            });
                            y -= line.height_mm;
                            prev_after = line.space_after_mm;
                        }
                    }
                    lowest_y = lowest_y.min(y);
                    cursors[col_idx] = next_c;
                }
            }

            if !progressed && any_remaining {
                if is_first_page
                    && first_page_start_y < content_bounds.top - 0.5
                    && placed.is_empty()
                {
                    plans.push(PagePlan {
                        box_top,
                        columns_top,
                        content_bottom: columns_top,
                        box_bottom: box_top,
                        populated_cols: 0,
                        placed,
                    });
                    page_start_y = content_bounds.top;
                    is_first_page = false;
                    continue;
                }
                return Err("Text block manual column exceeds available page height".into());
            }

            let box_bottom = (lowest_y - box_pad).max(content_bounds.bottom);
            plans.push(PagePlan {
                box_top,
                columns_top,
                content_bottom: lowest_y,
                box_bottom,
                populated_cols,
                placed,
            });
            page_start_y = content_bounds.top;
            is_first_page = false;
        }
    }

    Ok(plans)
}

/// Sequential or balanced flow across unequal column widths (e.g., `columns=60:40`),
/// wrapping blocks dynamically to each column's exact width.
#[allow(clippy::too_many_arguments)]
fn plan_unequal_width_pages(
    style: &TextBlockStyle,
    blocks: &[TextBlockItem],
    spanned_title: &[VisualLine],
    base_font: FontSpec,
    base_line_h: f64,
    inner_left: f64,
    inner_w: f64,
    cols: &[ColumnRect],
    box_pad: f64,
    content_bounds: Bounds,
    first_page_start_y: f64,
    paragraph_gap_factor: f64,
) -> Result<Vec<PagePlan>> {
    // Filter out ColumnBreak in non-manual modes
    let active_blocks: Vec<(usize, &TextBlockItem)> = blocks
        .iter()
        .enumerate()
        .filter(|(_, item)| !matches!(item, TextBlockItem::ColumnBreak))
        .map(|(i, item)| (i + 1, item))
        .collect();

    // Pre-wrap each block for each distinct column width so binary search is instantaneous.
    let mut wrapped_per_col: Vec<Vec<Vec<VisualLine>>> = Vec::with_capacity(cols.len());
    for col in cols {
        let mut per_block = Vec::with_capacity(active_blocks.len());
        for &(block_id, item) in &active_blocks {
            per_block.push(wrap_block_item(
                item,
                block_id,
                style,
                base_font,
                base_line_h,
                col.width,
                paragraph_gap_factor,
            )?);
        }
        wrapped_per_col.push(per_block);
    }

    let mut plans = Vec::new();
    let mut block_cursor = 0usize;
    let mut title_pending = !spanned_title.is_empty();
    let mut page_start_y = first_page_start_y;
    let mut is_first_page = true;

    while block_cursor < active_blocks.len() || title_pending {
        let box_top = page_start_y;
        let inner_top = box_top - box_pad;
        let min_inner_bottom = content_bounds.bottom + box_pad;
        let avail_h = inner_top - min_inner_bottom;

        let mut placed = Vec::new();
        let mut columns_top = inner_top;

        if title_pending {
            let title_h = measure_lines_height(spanned_title);
            if title_h > avail_h {
                if is_first_page && first_page_start_y < content_bounds.top - 0.5 {
                    plans.push(PagePlan {
                        box_top,
                        columns_top: inner_top,
                        content_bottom: inner_top,
                        box_bottom: box_top,
                        populated_cols: 0,
                        placed: Vec::new(),
                    });
                    page_start_y = content_bounds.top;
                    is_first_page = false;
                    continue;
                }
                return Err("Spanned heading exceeds available page height".into());
            }
            let mut y = inner_top;
            let mut prev_after = 0.0_f64;
            for (idx, line) in spanned_title.iter().enumerate() {
                if idx > 0 {
                    y -= prev_after.max(line.space_before_mm);
                }
                placed.push(PlacedLine {
                    col_left: inner_left,
                    col_width: inner_w,
                    top_y: y,
                    line: line.clone(),
                });
                y -= line.height_mm;
                prev_after = line.space_after_mm;
            }
            columns_top = y - prev_after;
            title_pending = false;
        }

        let col_avail_h = columns_top - min_inner_bottom;
        let prev_cursor = block_cursor;
        let mut populated_cols = 0usize;
        let mut lowest_y = columns_top;

        if block_cursor < active_blocks.len() {
            let target_h = if style.column_flow == ColumnFlow::Balanced {
                let (end_b, _) =
                    simulate_unequal_columns(&wrapped_per_col, block_cursor, col_avail_h);
                if end_b >= active_blocks.len() {
                    let mut lo = base_line_h;
                    let mut hi = col_avail_h;
                    for _ in 0..22 {
                        let mid = (lo + hi) * 0.5;
                        let (e, _) = simulate_unequal_columns(&wrapped_per_col, block_cursor, mid);
                        if e >= active_blocks.len() {
                            hi = mid;
                        } else {
                            lo = mid;
                        }
                    }
                    hi
                } else {
                    col_avail_h
                }
            } else {
                col_avail_h
            };

            let (next_b, col_block_ranges) =
                simulate_unequal_columns(&wrapped_per_col, block_cursor, target_h);

            if next_b == prev_cursor {
                if is_first_page
                    && first_page_start_y < content_bounds.top - 0.5
                    && placed.is_empty()
                {
                    plans.push(PagePlan {
                        box_top,
                        columns_top,
                        content_bottom: columns_top,
                        box_bottom: box_top,
                        populated_cols: 0,
                        placed,
                    });
                    page_start_y = content_bounds.top;
                    is_first_page = false;
                    continue;
                }
                // Fall back to line-splitting this oversized block in column 0
                let fallback_lines = &wrapped_per_col[0][block_cursor];
                let (end_l, _) = simulate_equal_columns(fallback_lines, 0, 1, col_avail_h);
                if end_l == 0 {
                    return Err("Text block exceeds full page height".into());
                }
                let col = cols[0];
                let mut y = columns_top;
                let mut prev_after = 0.0_f64;
                for (i, line) in fallback_lines.iter().take(end_l).enumerate() {
                    if i > 0 {
                        y -= prev_after.max(line.space_before_mm);
                    }
                    placed.push(PlacedLine {
                        col_left: col.left,
                        col_width: col.width,
                        top_y: y,
                        line: line.clone(),
                    });
                    y -= line.height_mm;
                    prev_after = line.space_after_mm;
                }
                lowest_y = lowest_y.min(y);
                populated_cols = 1;
                block_cursor += 1;
            } else {
                for (col_idx, range) in col_block_ranges.into_iter().enumerate() {
                    if range.is_empty() {
                        continue;
                    }
                    populated_cols = populated_cols.max(col_idx + 1);
                    let col = cols[col_idx];
                    let mut y = columns_top;
                    let mut prev_after = 0.0_f64;
                    let mut first_in_col = true;
                    for b_idx in range {
                        for line in &wrapped_per_col[col_idx][b_idx] {
                            if !first_in_col {
                                y -= prev_after.max(line.space_before_mm);
                            }
                            first_in_col = false;
                            placed.push(PlacedLine {
                                col_left: col.left,
                                col_width: col.width,
                                top_y: y,
                                line: line.clone(),
                            });
                            y -= line.height_mm;
                            prev_after = line.space_after_mm;
                        }
                    }
                    lowest_y = lowest_y.min(y);
                }
                block_cursor = next_b;
            }
        }

        let box_bottom = (lowest_y - box_pad).max(content_bounds.bottom);
        plans.push(PagePlan {
            box_top,
            columns_top,
            content_bottom: lowest_y,
            box_bottom,
            populated_cols,
            placed,
        });
        page_start_y = content_bounds.top;
        is_first_page = false;
    }

    Ok(plans)
}

fn simulate_unequal_columns(
    wrapped_per_col: &[Vec<Vec<VisualLine>>],
    start_block: usize,
    max_h: f64,
) -> (usize, Vec<std::ops::Range<usize>>) {
    let total_blocks = wrapped_per_col.first().map(|v| v.len()).unwrap_or(0);
    let mut cursor = start_block;
    let mut ranges = Vec::with_capacity(wrapped_per_col.len());
    for col_blocks in wrapped_per_col {
        let col_start = cursor;
        let mut used_h = 0.0_f64;
        let mut prev_after = 0.0_f64;
        while cursor < total_blocks {
            let blines = &col_blocks[cursor];
            if blines.is_empty() {
                cursor += 1;
                continue;
            }
            let gap = if cursor == col_start {
                0.0
            } else {
                prev_after.max(blines[0].space_before_mm)
            };
            let bh = measure_lines_height(blines);
            // Heading orphan protection: keep heading with next block if column already has content
            if blines[0].is_heading && cursor > col_start && cursor + 1 < total_blocks {
                let next_lines = &col_blocks[cursor + 1];
                let next_head_h = if !next_lines.is_empty() {
                    let g2 = blines
                        .last()
                        .map(|l| l.space_after_mm)
                        .unwrap_or(0.0)
                        .max(next_lines[0].space_before_mm);
                    g2 + measure_lines_height(&next_lines[..next_lines.len().min(2)])
                } else {
                    0.0
                };
                if used_h + gap + (bh + next_head_h).min(max_h) > max_h + 1e-6 {
                    break;
                }
            }
            if used_h + gap + bh > max_h + 1e-6 {
                break;
            }
            used_h += gap + bh;
            prev_after = blines.last().map(|l| l.space_after_mm).unwrap_or(0.0);
            cursor += 1;
        }
        ranges.push(col_start..cursor);
    }
    (cursor, ranges)
}

// ---------------------------------------------------------------------------
// PagePlan -> PDF primitives (`PositionedStampText`, backgrounds, frames, rules)
// ---------------------------------------------------------------------------

struct StyledTextGroup {
    token: &'static str,
    size_pt: f64,
    colour: NamedColour,
    lines: Vec<PositionedTextLine>,
    bounds: Bounds,
}

#[allow(clippy::too_many_arguments)]
fn push_positioned_run(
    groups: &mut Vec<StyledTextGroup>,
    spec: FontSpec,
    size_pt: f64,
    colour: NamedColour,
    text: String,
    left_mm: f64,
    baseline_mm: f64,
    width_mm: f64,
    top_mm: f64,
    bottom_mm: f64,
) {
    if text.trim().is_empty() {
        return;
    }
    let token = spec.token();
    let line = PositionedTextLine {
        text,
        left_mm,
        baseline_mm,
        width_mm,
    };
    let line_bounds = Bounds {
        left: left_mm,
        right: left_mm + width_mm,
        top: top_mm,
        bottom: bottom_mm,
    };
    if let Some(group) = groups
        .iter_mut()
        .find(|g| g.token == token && (g.size_pt - size_pt).abs() < 1e-6 && g.colour == colour)
    {
        group.bounds.left = group.bounds.left.min(line_bounds.left);
        group.bounds.right = group.bounds.right.max(line_bounds.right);
        group.bounds.top = group.bounds.top.max(line_bounds.top);
        group.bounds.bottom = group.bounds.bottom.min(line_bounds.bottom);
        group.lines.push(line);
    } else {
        groups.push(StyledTextGroup {
            token,
            size_pt,
            colour,
            lines: vec![line],
            bounds: line_bounds,
        });
    }
}

fn render_page_plan(
    plan: &PagePlan,
    style: &TextBlockStyle,
    cols: &[ColumnRect],
    outer_bounds_x: (f64, f64),
    slice_idx: usize,
    total_slices: usize,
) -> Result<RenderedPageSlice> {
    let mut groups: Vec<StyledTextGroup> = Vec::new();
    let mut backgrounds = Vec::new();
    let mut frames = Vec::new();
    let mut rules: Vec<PdfRuleSegment> = Vec::new();

    // 1. Callout box background & frame (complete on single-page; open bottom/top on splits)
    if style.has_box() && plan.box_top > plan.box_bottom {
        let box_bounds = Bounds {
            left: outer_bounds_x.0,
            right: outer_bounds_x.1,
            top: plan.box_top,
            bottom: plan.box_bottom,
        };
        if let Some(fill) = style.box_fill {
            backgrounds.push((box_bounds, fill));
        }
        if style.box_border_mm > 0.0 {
            let bw = style.box_border_mm;
            let bc = style.box_border_color;
            if total_slices <= 1 {
                frames.push((box_bounds, bw, bc));
            } else {
                // Left and right vertical borders on every slice
                rules.push((
                    (box_bounds.left, box_bounds.top),
                    (box_bounds.left, box_bounds.bottom),
                    bw,
                    bc,
                ));
                rules.push((
                    (box_bounds.right, box_bounds.top),
                    (box_bounds.right, box_bounds.bottom),
                    bw,
                    bc,
                ));
                // Top border only on first slice
                if slice_idx == 0 {
                    rules.push((
                        (box_bounds.left, box_bounds.top),
                        (box_bounds.right, box_bounds.top),
                        bw,
                        bc,
                    ));
                }
                // Bottom border only on final slice
                if slice_idx + 1 == total_slices {
                    rules.push((
                        (box_bounds.left, box_bounds.bottom),
                        (box_bounds.right, box_bounds.bottom),
                        bw,
                        bc,
                    ));
                }
            }
        }
    }

    // 2. Vertical column rules centered in each gutter between populated columns
    if style.column_rule_mm > 0.0 && cols.len() > 1 && plan.populated_cols > 1 {
        let rule_top = plan.columns_top;
        let rule_bottom = plan.content_bottom;
        if rule_top > rule_bottom {
            for col in cols
                .iter()
                .take((plan.populated_cols - 1).min(cols.len() - 1))
            {
                let x = col.left + col.width + style.column_gap_mm * 0.5;
                rules.push((
                    (x, rule_top),
                    (x, rule_bottom),
                    style.column_rule_mm,
                    style.column_rule_color,
                ));
            }
        }
    }

    // 3. Emit text runs, horizontal rules, and continuous blockquote accent bars
    let mut active_quote_bar: Option<(f64, f64, f64)> = None; // (x, top_y, bottom_y)
    let flush_quote_bar = |bar: &mut Option<(f64, f64, f64)>,
                           rules_out: &mut Vec<PdfRuleSegment>| {
        if let Some((x, top_y, bottom_y)) = bar.take()
            && top_y > bottom_y
        {
            rules_out.push((
                (x, top_y),
                (x, bottom_y),
                0.5,
                NamedColour::from_rgb(130, 140, 155),
            ));
        }
    };

    for placed in &plan.placed {
        let line_top = placed.top_y;
        let line_bottom = line_top - placed.line.height_mm;
        match &placed.line.kind {
            VisualKind::ColumnBreak => {
                flush_quote_bar(&mut active_quote_bar, &mut rules);
            }
            VisualKind::HorizontalRule {
                thickness_mm,
                colour,
            } => {
                flush_quote_bar(&mut active_quote_bar, &mut rules);
                let y = (line_top + line_bottom) * 0.5;
                rules.push((
                    (placed.col_left, y),
                    (placed.col_left + placed.col_width, y),
                    *thickness_mm,
                    *colour,
                ));
            }
            VisualKind::Text {
                clusters,
                prefix,
                indent_left_mm,
                indent_right_mm,
                align,
                blockquote_bar,
                ascent_mm,
            } => {
                if *blockquote_bar {
                    let bar_x = placed.col_left + 1.5;
                    match active_quote_bar {
                        Some((prev_x, prev_top, _)) if (prev_x - bar_x).abs() < 0.1 => {
                            active_quote_bar = Some((prev_x, prev_top, line_bottom));
                        }
                        _ => {
                            flush_quote_bar(&mut active_quote_bar, &mut rules);
                            active_quote_bar = Some((bar_x, line_top, line_bottom));
                        }
                    }
                } else {
                    flush_quote_bar(&mut active_quote_bar, &mut rules);
                }

                let baseline_mm = line_top - *ascent_mm;
                let text_left = placed.col_left + *indent_left_mm;
                let avail_w = placed.col_width - *indent_left_mm - *indent_right_mm;

                if let Some(pref) = prefix {
                    let pref_left = placed.col_left + 1.0;
                    push_positioned_run(
                        &mut groups,
                        pref.font_spec,
                        pref.size_pt,
                        pref.colour,
                        pref.text.clone(),
                        pref_left,
                        baseline_mm,
                        pref.width_mm,
                        line_top,
                        line_bottom,
                    );
                }

                if clusters.is_empty() {
                    continue;
                }

                let natural_w: f64 = clusters.iter().map(|c| c.width_mm).sum::<f64>()
                    + clusters
                        .iter()
                        .take(clusters.len().saturating_sub(1))
                        .map(|c| c.space_after_mm)
                        .sum::<f64>();

                let use_justified = *align == LineAlign::Justified
                    && clusters.len() >= 2
                    && natural_w >= avail_w * 0.55
                    && natural_w < avail_w;

                if use_justified {
                    let extra_per_gap = (avail_w - natural_w) / (clusters.len() - 1) as f64;
                    let mut x = text_left;
                    for (idx, cluster) in clusters.iter().enumerate() {
                        for frag in &cluster.fragments {
                            push_positioned_run(
                                &mut groups,
                                frag.font_spec,
                                frag.size_pt,
                                frag.colour,
                                frag.text.clone(),
                                x,
                                baseline_mm,
                                frag.width_mm,
                                line_top,
                                line_bottom,
                            );
                            x += frag.width_mm;
                        }
                        if idx + 1 < clusters.len() {
                            x += cluster.space_after_mm + extra_per_gap;
                        }
                    }
                } else {
                    let start_x = match align {
                        LineAlign::Left | LineAlign::Justified => text_left,
                        LineAlign::Center => text_left + (avail_w - natural_w) * 0.5,
                        LineAlign::Right => text_left + (avail_w - natural_w),
                    };
                    // Coalesce contiguous runs with the same style on this line for clean PDF text extraction
                    let mut run_spec: Option<(FontSpec, f64, NamedColour, f64, String, f64)> = None;
                    let mut x = start_x;
                    for (c_idx, cluster) in clusters.iter().enumerate() {
                        for frag in &cluster.fragments {
                            match &mut run_spec {
                                Some((spec, sz, col, _, buf, w))
                                    if *spec == frag.font_spec
                                        && (*sz - frag.size_pt).abs() < 1e-6
                                        && *col == frag.colour =>
                                {
                                    buf.push_str(&frag.text);
                                    *w += frag.width_mm;
                                }
                                _ => {
                                    if let Some((spec, sz, col, rx, buf, w)) = run_spec.take() {
                                        push_positioned_run(
                                            &mut groups,
                                            spec,
                                            sz,
                                            col,
                                            buf,
                                            rx,
                                            baseline_mm,
                                            w,
                                            line_top,
                                            line_bottom,
                                        );
                                    }
                                    run_spec = Some((
                                        frag.font_spec,
                                        frag.size_pt,
                                        frag.colour,
                                        x,
                                        frag.text.clone(),
                                        frag.width_mm,
                                    ));
                                }
                            }
                            x += frag.width_mm;
                        }
                        if c_idx + 1 < clusters.len() {
                            let next_first = clusters[c_idx + 1].fragments.first();
                            let same_style = matches!(
                                (&run_spec, next_first),
                                (Some((spec, sz, col, _, _, _)), Some(nf))
                                    if *spec == nf.font_spec
                                        && (*sz - nf.size_pt).abs() < 1e-6
                                        && *col == nf.colour
                            );
                            if same_style && let Some((_, _, _, _, buf, w)) = &mut run_spec {
                                buf.push(' ');
                                *w += cluster.space_after_mm;
                            } else if let Some((spec, sz, col, rx, buf, w)) = run_spec.take() {
                                push_positioned_run(
                                    &mut groups,
                                    spec,
                                    sz,
                                    col,
                                    buf,
                                    rx,
                                    baseline_mm,
                                    w,
                                    line_top,
                                    line_bottom,
                                );
                            }
                            x += cluster.space_after_mm;
                        }
                    }
                    if let Some((spec, sz, col, rx, buf, w)) = run_spec.take() {
                        push_positioned_run(
                            &mut groups,
                            spec,
                            sz,
                            col,
                            buf,
                            rx,
                            baseline_mm,
                            w,
                            line_top,
                            line_bottom,
                        );
                    }
                }
            }
        }
    }
    flush_quote_bar(&mut active_quote_bar, &mut rules);

    let mut text = Vec::with_capacity(groups.len());
    for group in groups {
        let sample = group.lines.first().map(|l| l.text.as_str()).unwrap_or("x");
        let measured = MeasuredText::new(group.token, group.size_pt, sample)?;
        text.push(PositionedStampText {
            measured,
            colour: group.colour,
            lines: group.lines,
            bounds: group.bounds,
        });
    }

    Ok(RenderedPageSlice {
        text,
        backgrounds,
        frames,
        rules,
        bottom_y_mm: plan.box_bottom,
    })
}

#[cfg(test)]
#[path = "text_block_tests.rs"]
mod tests;
