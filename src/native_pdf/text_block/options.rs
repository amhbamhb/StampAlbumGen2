use super::metrics::parse_builtin_font;
use crate::native_pdf::{
    Result, colour::NamedColour, document::Bounds, renderer::PdfRuleSegment,
    stamp_text::PositionedStampText, units::mm_to_points,
};
use oxidize_pdf::text::TextEncoding;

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
