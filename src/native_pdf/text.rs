use super::{
    Result,
    document::Bounds,
    units::{mm_to_points, points_to_mm},
};
use oxidize_pdf::text::{Font, TextEncoding, fonts::get_standard_font_metrics, measure_text};

#[derive(Clone, Copy, Debug)]
pub enum TextPosition {
    Left,
    Centre,
    Right,
    LeftRight,
    RightLeft,
}

impl TextPosition {
    /// Retains the original header command's public parsing contract.
    pub fn parse(token: &str) -> Result<Self> {
        Self::parse_for(token, "album_pages_header_position")
    }

    pub fn parse_for(token: &str, key: &str) -> Result<Self> {
        match token {
            "L" => Ok(Self::Left),
            "C" => Ok(Self::Centre),
            "R" => Ok(Self::Right),
            "LR" => Ok(Self::LeftRight),
            "RL" => Ok(Self::RightLeft),
            _ => Err(format!("{key} must be L, C, R, LR or RL")),
        }
    }

    pub(crate) fn line_left(self, page_number: usize, left: f64, right: f64, width: f64) -> f64 {
        let position = match (self, page_number.is_multiple_of(2)) {
            (Self::LeftRight, false) | (Self::RightLeft, true) => Self::Left,
            (Self::LeftRight, true) | (Self::RightLeft, false) => Self::Right,
            _ => self,
        };
        match position {
            Self::Left => left,
            Self::Right => right - width,
            _ => (left + right - width) / 2.0,
        }
    }
}

#[derive(Clone, Debug)]
pub struct MeasuredLine {
    pub text: String,
    pub width_mm: f64,
}

#[derive(Clone, Debug)]
pub struct PositionedTextLine {
    pub text: String,
    pub left_mm: f64,
    pub baseline_mm: f64,
    pub width_mm: f64,
}

/// Collector-facing config context used to pinpoint the exact TOML section and
/// setting name when header, footer, or title text validation fails.
#[derive(Clone, Copy, Debug)]
pub(crate) struct TextFieldContext<'a> {
    pub label: &'a str,
    pub font_section: &'a str,
    pub font_key: &'a str,
    pub size_section: &'a str,
    pub size_key: &'a str,
    pub text_section: &'a str,
    pub text_key: &'a str,
    pub empty_hint: &'a str,
}

#[derive(Debug)]
enum TextValidationError {
    InvalidFont,
    InvalidSize,
    EmptyText,
    ControlChar,
    UnsupportedChars(Vec<String>),
    MissingFontMetrics,
    Overflow,
}

fn collect_unsupported_winansi_codepoints(text: &str) -> Vec<String> {
    let mut codes = Vec::new();
    let mut buf = [0u8; 4];
    for ch in text.chars() {
        if ch == '\n' || ch == '\r' {
            continue;
        }
        let encoded = ch.encode_utf8(&mut buf);
        if TextEncoding::WinAnsiEncoding
            .encode_strict(encoded)
            .is_err()
        {
            let code = format!("U+{:04X}", ch as u32);
            if !codes.contains(&code) {
                codes.push(code);
                if codes.len() >= 3 {
                    break;
                }
            }
        }
    }
    codes
}

impl TextValidationError {
    fn to_generic_message(&self) -> String {
        match self {
            Self::InvalidFont => "Font must be a supported PDF font code (HN, HB, HI, HS for Helvetica; TN, TB, TI, TS for Times; CN, CB, CI, CS for Courier)".into(),
            Self::InvalidSize => "Font size must be a positive number in points (for example, 8 or 10)".into(),
            Self::EmptyText => "Text cannot be blank — enter some text or disable this option".into(),
            Self::ControlChar => "Text contains a tab or unsupported control character — replace tabs with regular spaces (line breaks are allowed)".into(),
            Self::UnsupportedChars(codes) if codes.is_empty() => {
                "Text contains character(s) not supported by built-in PDF fonts — replace emojis or special symbols with standard Western European letters, numbers, or punctuation".into()
            }
            Self::UnsupportedChars(codes) => format!(
                "Text contains character(s) not supported by built-in PDF fonts ({}) — replace emojis or special symbols with standard Western European letters, numbers, or punctuation",
                codes.join(", ")
            ),
            Self::MissingFontMetrics => "Selected PDF font has no built-in font metrics".into(),
            Self::Overflow => "Font size is too large for PDF text measurements — choose a smaller point size".into(),
        }
    }

    fn to_setting_message(&self, ctx: TextFieldContext<'_>) -> String {
        match self {
            Self::InvalidFont => format!(
                "{} setting [{}] -> {} is not a supported PDF font code. Use HN, HB, HI, HS (Helvetica), TN, TB, TI, TS (Times), or CN, CB, CI, CS (Courier) in Review UI -> Config Editor or config.toml.",
                ctx.label, ctx.font_section, ctx.font_key
            ),
            Self::InvalidSize => format!(
                "{} setting [{}] -> {} must be a positive font size in points (for example, 8 or 10). Update [{}] in Review UI -> Config Editor or config.toml.",
                ctx.label, ctx.size_section, ctx.size_key, ctx.size_section
            ),
            Self::EmptyText => format!(
                "{} setting [{}] -> {} cannot be blank. {} (in Review UI -> Config Editor or config.toml).",
                ctx.label, ctx.text_section, ctx.text_key, ctx.empty_hint
            ),
            Self::ControlChar => format!(
                "{} setting [{}] -> {} contains a tab or unsupported control character. Replace tabs with regular spaces (line breaks are allowed) in [{}] (in Review UI -> Config Editor or config.toml).",
                ctx.label, ctx.text_section, ctx.text_key, ctx.text_section
            ),
            Self::UnsupportedChars(codes) if codes.is_empty() => format!(
                "{} setting [{}] -> {} contains character(s) not supported by built-in PDF fonts. Replace emojis or special symbols with standard Western European letters, numbers, or punctuation in [{}] (in Review UI -> Config Editor or config.toml).",
                ctx.label, ctx.text_section, ctx.text_key, ctx.text_section
            ),
            Self::UnsupportedChars(codes) => format!(
                "{} setting [{}] -> {} contains character(s) not supported by built-in PDF fonts ({}). Replace emojis or special symbols with standard Western European letters, numbers, or punctuation in [{}] (in Review UI -> Config Editor or config.toml).",
                ctx.label,
                ctx.text_section,
                ctx.text_key,
                codes.join(", "),
                ctx.text_section
            ),
            Self::MissingFontMetrics => format!(
                "{} setting [{}] -> {} has no built-in PDF font metrics. Choose a standard font code such as HN, HB, TN, or TB.",
                ctx.label, ctx.font_section, ctx.font_key
            ),
            Self::Overflow => format!(
                "{} setting [{}] -> {} is too large for PDF text measurements. Choose a smaller font size in points (for example, 8 to 24).",
                ctx.label, ctx.size_section, ctx.size_key
            ),
        }
    }
}

/// Intersects actual per-line AFM boxes, not the larger reserved hint rectangle.
pub(crate) fn text_lines_overlap(
    a: &[PositionedTextLine],
    a_bounds: Bounds,
    b: &[PositionedTextLine],
    b_bounds: Bounds,
) -> Result<bool> {
    let a_first = a
        .first()
        .ok_or("Native text has no positioned lines")?
        .baseline_mm;
    let a_last = a
        .last()
        .ok_or("Native text has no positioned lines")?
        .baseline_mm;
    let b_first = b
        .first()
        .ok_or("Native text has no positioned lines")?
        .baseline_mm;
    let b_last = b
        .last()
        .ok_or("Native text has no positioned lines")?
        .baseline_mm;
    Ok(a.iter().any(|a| {
        b.iter().any(|b| {
            !a.text.trim().is_empty()
                && !b.text.trim().is_empty()
                && a.left_mm < b.left_mm + b.width_mm
                && b.left_mm < a.left_mm + a.width_mm
                && a.baseline_mm - (a_last - a_bounds.bottom)
                    < b.baseline_mm + (b_bounds.top - b_first)
                && b.baseline_mm - (b_last - b_bounds.bottom)
                    < a.baseline_mm + (a_bounds.top - a_first)
        })
    }))
}

/// Standard-font measurements shared by layout and drawing; no wrapping fallback.
#[derive(Clone, Debug)]
pub struct MeasuredText {
    pub font: Font,
    pub size_pt: f64,
    pub lines: Vec<MeasuredLine>,
    pub ascent_mm: f64,
    pub descent_mm: f64,
    pub line_advance_mm: f64,
}

impl MeasuredText {
    pub fn new(token: &str, size_pt: f64, text: &str) -> Result<Self> {
        Self::parse_and_measure(token, size_pt, text).map_err(|err| err.to_generic_message())
    }

    pub(crate) fn new_for_setting(
        token: &str,
        size_pt: f64,
        text: &str,
        ctx: TextFieldContext<'_>,
    ) -> Result<Self> {
        Self::parse_and_measure(token, size_pt, text).map_err(|err| err.to_setting_message(ctx))
    }

    fn parse_and_measure(
        token: &str,
        size_pt: f64,
        text: &str,
    ) -> std::result::Result<Self, TextValidationError> {
        let font = match token {
            "HN" => Font::Helvetica,
            "HB" => Font::HelveticaBold,
            "HI" => Font::HelveticaOblique,
            "HS" => Font::HelveticaBoldOblique,
            "TN" => Font::TimesRoman,
            "TB" => Font::TimesBold,
            "TI" => Font::TimesItalic,
            "TS" => Font::TimesBoldItalic,
            "CN" => Font::Courier,
            "CB" => Font::CourierBold,
            "CI" => Font::CourierOblique,
            "CS" => Font::CourierBoldOblique,
            _ => return Err(TextValidationError::InvalidFont),
        };
        Self::new_with_font_checked(font, size_pt, text)
    }

    pub fn with_text(&self, text: &str) -> Result<Self> {
        Self::new_with_font_checked(self.font.clone(), self.size_pt, text)
            .map_err(|err| err.to_generic_message())
    }

    /// Word wrapping preserves explicit lines; repeated spaces are normalized.
    /// An overlong word breaks at character boundaries, never by reducing font size.
    pub fn wrapped_to_width(&self, width_mm: f64) -> Result<Self> {
        if !width_mm.is_finite() || width_mm <= 0.0 {
            return Err("Text wrap width must be finite and positive".into());
        }
        let space_pt = measure_text(" ", &self.font, self.size_pt);
        let mut measured_lines = Vec::with_capacity(self.lines.len());
        let mut char_buf = [0u8; 4];

        let push_measured =
            |out: &mut Vec<MeasuredLine>, text: String, font: &Font, size_pt: f64| {
                let width_mm = if text.is_empty() {
                    0.0
                } else {
                    points_to_mm(measure_text(&text, font, size_pt))
                };
                out.push(MeasuredLine { text, width_mm });
            };

        for source in &self.lines {
            let mut line = String::new();
            let mut line_pt = 0.0f64;
            for word in source.text.split_whitespace() {
                let word_pt = measure_text(word, &self.font, self.size_pt);
                let candidate_pt = if line.is_empty() {
                    word_pt
                } else {
                    line_pt + space_pt + word_pt
                };
                if points_to_mm(candidate_pt) <= width_mm {
                    if !line.is_empty() {
                        line.push(' ');
                    }
                    line.push_str(word);
                    line_pt = candidate_pt;
                    continue;
                }
                if !line.is_empty() {
                    push_measured(
                        &mut measured_lines,
                        std::mem::take(&mut line),
                        &self.font,
                        self.size_pt,
                    );
                    line_pt = 0.0;
                }
                // Fast path: if the word itself fits on a fresh line, place it directly
                // without dropping into char-by-char measurement.
                if points_to_mm(word_pt) <= width_mm {
                    line.push_str(word);
                    line_pt = word_pt;
                    continue;
                }
                for character in word.chars() {
                    let ch_str = character.encode_utf8(&mut char_buf);
                    let ch_pt = measure_text(ch_str, &self.font, self.size_pt);
                    if points_to_mm(line_pt + ch_pt) > width_mm {
                        if line.is_empty() {
                            return Err("Text wrap width is narrower than a single glyph".into());
                        }
                        push_measured(
                            &mut measured_lines,
                            std::mem::take(&mut line),
                            &self.font,
                            self.size_pt,
                        );
                        line_pt = 0.0;
                        if points_to_mm(ch_pt) > width_mm {
                            return Err("Text wrap width is narrower than a single glyph".into());
                        }
                    }
                    line.push(character);
                    line_pt += ch_pt;
                }
            }
            push_measured(&mut measured_lines, line, &self.font, self.size_pt);
        }

        if measured_lines
            .iter()
            .any(|l| !l.width_mm.is_finite() || !mm_to_points(l.width_mm).is_finite())
        {
            return Err(TextValidationError::Overflow.to_generic_message());
        }

        Ok(Self {
            font: self.font.clone(),
            size_pt: self.size_pt,
            lines: measured_lines,
            ascent_mm: self.ascent_mm,
            descent_mm: self.descent_mm,
            line_advance_mm: self.line_advance_mm,
        })
    }

    fn new_with_font_checked(
        font: Font,
        size_pt: f64,
        text: &str,
    ) -> std::result::Result<Self, TextValidationError> {
        if !size_pt.is_finite() || size_pt <= 0.0 {
            return Err(TextValidationError::InvalidSize);
        }
        let text = text.replace("\r\n", "\n");
        if text.trim().is_empty() {
            return Err(TextValidationError::EmptyText);
        }
        if text.chars().any(|c| c.is_control() && c != '\n') {
            return Err(TextValidationError::ControlChar);
        }
        if TextEncoding::WinAnsiEncoding
            .encode_strict(&text.replace('\n', ""))
            .is_err()
        {
            return Err(TextValidationError::UnsupportedChars(
                collect_unsupported_winansi_codepoints(&text),
            ));
        }
        let metrics =
            get_standard_font_metrics(&font).ok_or(TextValidationError::MissingFontMetrics)?;
        let ascent_mm = points_to_mm(metrics.to_user_space(metrics.ascender, size_pt));
        let descent_mm = -points_to_mm(metrics.to_user_space(metrics.descender, size_pt));
        let line_advance_mm = points_to_mm(size_pt).max(ascent_mm + descent_mm);
        let lines = text
            .split('\n')
            .map(|line| MeasuredLine {
                text: line.into(),
                width_mm: points_to_mm(measure_text(line, &font, size_pt)),
            })
            .collect::<Vec<_>>();
        if ![ascent_mm, descent_mm, line_advance_mm]
            .iter()
            .all(|v| v.is_finite())
            || lines
                .iter()
                .any(|line| !line.width_mm.is_finite() || !mm_to_points(line.width_mm).is_finite())
        {
            return Err(TextValidationError::Overflow);
        }
        Ok(Self {
            font,
            size_pt,
            lines,
            ascent_mm,
            descent_mm,
            line_advance_mm,
        })
    }
}

#[cfg(test)]
#[path = "text_tests.rs"]
mod tests;
