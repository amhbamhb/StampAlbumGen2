use crate::native_pdf::{Result, units::points_to_mm};
use oxidize_pdf::text::{Font, fonts::get_standard_font_metrics, measure_text};

// ---------------------------------------------------------------------------
// Font family & metrics helpers
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum FontFamily {
    Helvetica,
    Times,
    Courier,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct FontSpec {
    pub(super) family: FontFamily,
    pub(super) bold: bool,
    pub(super) italic: bool,
}

pub(super) fn parse_builtin_font(token: &str) -> Option<FontSpec> {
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
    pub(super) fn resolve(self, bold: bool, italic: bool, code: bool) -> Self {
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

    pub(super) fn token(self) -> &'static str {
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

    pub(super) fn pdf_font(self) -> Font {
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
pub(super) struct FontMetricsMm {
    pub(super) ascent_mm: f64,
    pub(super) natural_line_advance_mm: f64,
}

pub(super) fn font_metrics_mm(spec: FontSpec, size_pt: f64) -> Result<FontMetricsMm> {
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

pub(super) fn measure_width_mm(text: &str, spec: FontSpec, size_pt: f64) -> f64 {
    points_to_mm(measure_text(text, &spec.pdf_font(), size_pt))
}
