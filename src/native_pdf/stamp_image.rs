//! Proof-only placement for one stamp image with measured heading and caption.

use super::{
    Result,
    colour::NamedColour,
    document::{Bounds, PageLayout},
    stamp_box::StampBoxGeometry,
    text::{MeasuredText, PositionedTextLine},
    units::{mm_to_points, points_to_mm},
};
use oxidize_pdf::Image;
use std::collections::HashMap;
use std::path::PathBuf;

pub(super) const STAMP_IMAGE_LABEL_GAP_MM: f64 = 1.0;

/// Image input for a complete text/frame row item; physical size comes from the stamp.
#[derive(Clone, Debug)]
pub struct StampImageRowItem {
    pub stamp: super::stamp_text::StampTextItem,
    pub image_path: PathBuf,
    pub image_scale_pt_per_pixel: f64,
    pub options: StampImageOptions,
    pub frame_style: Option<StampFrameStyle>,
    pub labels: Option<StampImageLabels>,
}

#[derive(Clone, Copy, Debug)]
pub struct StampFrameStyle {
    pub outline: bool,
    pub background: Option<NamedColour>,
    pub inner_border: Option<super::stamp_inner_border::StampInnerBorder>,
    pub outer_style: Option<super::stamp_inner_border::BorderStyleState>,
    pub inner_style: Option<super::stamp_inner_border::BorderStyleState>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ImagePaddingUnit {
    Millimetres,
    Percent,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ImageAspectRatio {
    Preserve,
    Fit,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StampImageOptions {
    pub padding_unit: ImagePaddingUnit,
    pub padding_horizontal: f64,
    pub padding_vertical: f64,
    pub stretch_small: bool,
    pub aspect_ratio: ImageAspectRatio,
    pub grayscale: bool,
    pub visible: bool,
    pub rotation_deg: f64,
    pub rotation_fill_rgb: Option<[u8; 3]>,
    pub shaped_matte_fill_rgb: Option<[u8; 3]>,
}

#[derive(Clone, Debug, Default)]
pub struct StampImageLabels {
    pub above: Option<StampTextSettings>,
    pub below: Option<StampTextSettings>,
    pub left: Option<StampSideLabelSettings>,
    pub right: Option<StampSideLabelSettings>,
    pub wrap_width_mm: Option<f64>,
    pub max_lines: Option<usize>,
    pub(crate) inner_border_inset_mm: f64,
    pub(crate) clamp_to_page_bounds: bool,
    pub(crate) max_image_size_mm: Option<(f64, f64)>,
}

#[derive(Clone, Debug)]
pub struct NativePageBackgroundImage {
    pub image_path: PathBuf,
    pub bounds: Bounds,
}

impl Default for StampImageOptions {
    fn default() -> Self {
        Self {
            padding_unit: ImagePaddingUnit::Millimetres,
            padding_horizontal: 0.0,
            padding_vertical: 0.0,
            stretch_small: false,
            aspect_ratio: ImageAspectRatio::Preserve,
            grayscale: false,
            visible: true,
            rotation_deg: 0.0,
            rotation_fill_rgb: None,
            shaped_matte_fill_rgb: None,
        }
    }
}

impl StampImageOptions {
    /// Populate `rotation_fill_rgb` from the stamp frame background colour when not
    /// explicitly set so arbitrary-angle rotated corners match the stamp mount.
    pub fn with_default_rotation_fill(mut self, background: Option<NamedColour>) -> Self {
        if self.rotation_fill_rgb.is_none() {
            self.rotation_fill_rgb = background.map(named_colour_to_rgb_u8);
        }
        self
    }

    /// Populate `shaped_matte_fill_rgb` for non-rectangular stamp mounts so solid
    /// black/white scan corners baked into catalog JPEGs blend seamlessly into the
    /// active stamp mount background colour.
    pub fn with_shaped_matte_fill(mut self, background: Option<NamedColour>) -> Self {
        self.shaped_matte_fill_rgb = background.map(named_colour_to_rgb_u8);
        self
    }
}

fn named_colour_to_rgb_u8(colour: NamedColour) -> [u8; 3] {
    let [r, g, b] = colour.rgb();
    [
        (r * 255.0).round().clamp(0.0, 255.0) as u8,
        (g * 255.0).round().clamp(0.0, 255.0) as u8,
        (b * 255.0).round().clamp(0.0, 255.0) as u8,
    ]
}

#[derive(Clone, Debug)]
pub struct StampTextSettings {
    pub text: String,
    pub font: String,
    pub size_pt: f64,
    pub colour: NamedColour,
}

#[derive(Clone, Debug)]
pub struct StampSideLabelSettings {
    pub text: String,
    pub font: String,
    pub size_pt: Option<f64>,
    pub colour: NamedColour,
}

impl StampSideLabelSettings {
    pub fn new(
        text: impl Into<String>,
        font: impl Into<String>,
        size_pt: Option<f64>,
        colour: NamedColour,
    ) -> Self {
        Self {
            text: text.into(),
            font: font.into(),
            size_pt,
            colour,
        }
    }
}

impl StampTextSettings {
    pub fn new(
        text: impl Into<String>,
        font: impl Into<String>,
        size_pt: f64,
        colour: NamedColour,
    ) -> Self {
        Self {
            text: text.into(),
            font: font.into(),
            size_pt,
            colour,
        }
    }
}

/// Measure an inside (`above`/`below`) stamp image label, automatically word-wrapping
/// any line wider than `max_width_mm` so multi-word notes wrap cleanly inside the box.
pub(crate) fn measure_wrapped_label(
    settings: &StampTextSettings,
    max_width_mm: f64,
) -> Result<MeasuredText> {
    let text = MeasuredText::new(&settings.font, settings.size_pt, &settings.text)
        .map_err(|error| format!("native_pdf.stamp_image label: {error}"))?;
    if max_width_mm.is_finite()
        && max_width_mm > 0.0
        && text
            .lines
            .iter()
            .any(|line| line.width_mm > max_width_mm + 1e-6)
    {
        Ok(text.wrapped_to_width(max_width_mm).unwrap_or(text))
    } else {
        Ok(text)
    }
}

pub(crate) fn measured_text_height_mm(text: &MeasuredText) -> f64 {
    text.ascent_mm
        + text.descent_mm
        + text.lines.len().saturating_sub(1) as f64 * text.line_advance_mm
}

/// Backwards-compatible name for proof callers.
pub type StampTextProofSettings = StampTextSettings;

/// Explicit geometry and image policy for rendering one native stamp image.
///
/// The source is measured at `image_scale_pt_per_pixel`; image policy controls
/// padding, enlargement, aspect ratio, grayscale, and visibility.
#[derive(Clone, Debug)]
pub struct StampImageSettings {
    pub image_path: PathBuf,
    pub box_bounds: Bounds,
    pub image_scale_pt_per_pixel: f64,
    pub options: StampImageOptions,
    pub image_padding_horizontal_mm: f64,
    pub image_padding_vertical_mm: f64,
    pub text_gap_mm: f64,
    pub heading: Option<StampTextSettings>,
    pub caption: Option<StampTextSettings>,
    pub labels: Option<StampImageLabels>,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct PreparedImageCacheKey {
    path: PathBuf,
    grayscale: bool,
    rotation_deg_bits: u64,
    rotation_fill_rgb: Option<[u8; 3]>,
    shaped_matte_fill_rgb: Option<[u8; 3]>,
}

/// Occurrence-counted cache for prepared `oxidize_pdf::Image` payloads.
///
/// Images that appear only once are never stored in the cache (zero extra RAM).
/// Images that appear `K >= 2` times are decoded/transformed once, cloned for
/// uses `1..K`, and moved out on the final use.
#[derive(Default)]
pub(crate) struct PreparedImageCache {
    remaining_uses: HashMap<PreparedImageCacheKey, usize>,
    entries: HashMap<PreparedImageCacheKey, Image>,
    #[cfg(test)]
    load_count: usize,
}

impl PreparedImageCache {
    pub(crate) fn record_use(&mut self, settings: &StampImageSettings) {
        let key = settings.cache_key();
        *self.remaining_uses.entry(key).or_insert(0) += 1;
    }

    fn take_or_load<F>(&mut self, key: PreparedImageCacheKey, loader: F) -> Result<Image>
    where
        F: FnOnce() -> Result<Image>,
    {
        let remaining = self.remaining_uses.get_mut(&key).map(|count| {
            *count = count.saturating_sub(1);
            *count
        });
        if let Some(0) = remaining {
            self.remaining_uses.remove(&key);
            if let Some(cached) = self.entries.remove(&key) {
                return Ok(cached);
            }
            #[cfg(test)]
            {
                self.load_count += 1;
            }
            return loader();
        }
        if let Some(cached) = self.entries.get(&key) {
            return Ok(cached.clone());
        }
        #[cfg(test)]
        {
            self.load_count += 1;
        }
        let image = loader()?;
        if remaining.is_some_and(|r| r > 0) {
            self.entries.insert(key, image.clone());
        }
        Ok(image)
    }
}

impl StampImageSettings {
    fn cache_key(&self) -> PreparedImageCacheKey {
        let rotation_deg = super::stamp_style::normalize_rotation_deg(self.options.rotation_deg);
        let rotation_deg_bits = rotation_deg.map_or(0u64, |d| {
            if d == 0.0 {
                0.0f64.to_bits()
            } else {
                d.to_bits()
            }
        });
        PreparedImageCacheKey {
            path: self.image_path.clone(),
            grayscale: self.options.grayscale,
            rotation_deg_bits,
            rotation_fill_rgb: rotation_deg.and(self.options.rotation_fill_rgb),
            shaped_matte_fill_rgb: self.options.shaped_matte_fill_rgb,
        }
    }

    /// Uses the mounting frame for text anchors while fitting the illustration
    /// inside the physical stamp area. The source image scale is unchanged.
    pub fn with_stamp_box(mut self, geometry: &StampBoxGeometry) -> Self {
        self.box_bounds = geometry.frame_bounds();
        self.image_padding_horizontal_mm = geometry.horizontal_clearance_mm();
        self.image_padding_vertical_mm = geometry.vertical_clearance_mm();
        self
    }

    fn validate_numbers(&self) -> Result<()> {
        if !self.image_scale_pt_per_pixel.is_finite()
            || self.image_scale_pt_per_pixel <= 0.0
            || !mm_to_points(self.image_scale_pt_per_pixel).is_finite()
        {
            return Err(
                "native_pdf.stamp_image.image_scale_pt_per_pixel must be finite and positive"
                    .into(),
            );
        }
        for (key, value) in [
            (
                "native_pdf.stamp_image.image_padding_horizontal_mm",
                self.image_padding_horizontal_mm,
            ),
            (
                "native_pdf.stamp_image.image_padding_vertical_mm",
                self.image_padding_vertical_mm,
            ),
            ("native_pdf.stamp_image.text_gap_mm", self.text_gap_mm),
        ] {
            if !value.is_finite() || value < 0.0 || !mm_to_points(value).is_finite() {
                return Err(format!("{key} must be finite and nonnegative"));
            }
        }
        for (key, value) in [
            (
                "native_pdf.stamp_image.options.padding_horizontal",
                self.options.padding_horizontal,
            ),
            (
                "native_pdf.stamp_image.options.padding_vertical",
                self.options.padding_vertical,
            ),
        ] {
            if !value.is_finite() || value < 0.0 {
                return Err(format!("{key} must be finite and nonnegative"));
            }
        }
        self.box_bounds
            .inset(0.0, 0.0)
            .map_err(|error| format!("native_pdf.stamp_image.box_bounds: {error}"))?;
        Ok(())
    }

    pub(crate) fn prepare(&self, page: &PageLayout) -> Result<PreparedStampImage> {
        self.prepare_with_cache(page, None)
    }

    pub(crate) fn prepare_with_cache(
        &self,
        page: &PageLayout,
        cache: Option<&mut PreparedImageCache>,
    ) -> Result<PreparedStampImage> {
        self.validate_numbers()?;
        if !contains(page.content_bounds, self.box_bounds) {
            return Err(format!(
                "native_pdf.stamp_image.box_bounds ({:.3}, {:.3})-({:.3}, {:.3}) must fit within page content bounds ({:.3}, {:.3})-({:.3}, {:.3})",
                self.box_bounds.left,
                self.box_bounds.bottom,
                self.box_bounds.right,
                self.box_bounds.top,
                page.content_bounds.left,
                page.content_bounds.bottom,
                page.content_bounds.right,
                page.content_bounds.top,
            ));
        }

        match self
            .image_path
            .extension()
            .and_then(|extension| extension.to_str())
            .map(str::to_ascii_lowercase)
            .as_deref()
        {
            Some("png" | "jpg" | "jpeg") => {}
            _ => {
                return Err(
                    "native_pdf.stamp_image.image_path must reference a PNG or JPEG image".into(),
                );
            }
        }
        let rotation_deg = super::stamp_style::normalize_rotation_deg(self.options.rotation_deg);
        let is_png = self
            .image_path
            .extension()
            .and_then(|extension| extension.to_str())
            .is_some_and(|extension| extension.eq_ignore_ascii_case("png"));
        let needs_matte_fill = self.options.shaped_matte_fill_rgb.is_some();
        let load_image = || -> Result<Image> {
            if self.options.grayscale || rotation_deg.is_some() || is_png || needs_matte_fill {
                let decoded = image::open(&self.image_path).map_err(|error| {
                    format!(
                        "Cannot load native stamp image {}: {error}",
                        self.image_path.display()
                    )
                })?;
                let decoded = if let Some(matte_rgb) = self.options.shaped_matte_fill_rgb {
                    let matte_applied = prepare_shaped_matte_and_grayscale(
                        decoded,
                        self.options.grayscale,
                        matte_rgb,
                    );
                    apply_grayscale_and_rotation(
                        matte_applied,
                        false,
                        rotation_deg,
                        self.options.rotation_fill_rgb,
                    )
                } else {
                    apply_grayscale_and_rotation(
                        decoded,
                        self.options.grayscale,
                        rotation_deg,
                        self.options.rotation_fill_rgb,
                    )
                };
                if self.options.grayscale && rotation_deg.is_none() && !needs_matte_fill {
                    let grayscale = decoded.to_luma8();
                    Image::from_gray_data(grayscale.into_raw(), decoded.width(), decoded.height())
                        .map_err(|error| {
                            format!(
                                "Cannot prepare grayscale native stamp image {}: {error}",
                                self.image_path.display()
                            )
                        })
                } else {
                    Image::from_rgba_data(
                        decoded.to_rgba8().into_raw(),
                        decoded.width(),
                        decoded.height(),
                    )
                    .map_err(|error| {
                        format!(
                            "Cannot prepare native stamp image {}: {error}",
                            self.image_path.display()
                        )
                    })
                }
            } else {
                Image::from_file(&self.image_path).map_err(|error| {
                    format!(
                        "Cannot load native stamp image {}: {error}",
                        self.image_path.display()
                    )
                })
            }
        };
        let image = if let Some(cache) = cache {
            cache.take_or_load(self.cache_key(), load_image)?
        } else {
            load_image()?
        };

        let box_width = self.box_bounds.right - self.box_bounds.left;
        let box_height = self.box_bounds.top - self.box_bounds.bottom;
        let (option_padding_horizontal_mm, option_padding_vertical_mm) =
            match self.options.padding_unit {
                ImagePaddingUnit::Millimetres => (
                    self.options.padding_horizontal,
                    self.options.padding_vertical,
                ),
                ImagePaddingUnit::Percent => (
                    box_width * self.options.padding_horizontal / 100.0,
                    box_height * self.options.padding_vertical / 100.0,
                ),
            };
        let image_area = self
            .box_bounds
            .inset(
                self.image_padding_horizontal_mm + option_padding_horizontal_mm,
                self.image_padding_vertical_mm + option_padding_vertical_mm,
            )
            .map_err(|error| format!("native_pdf.stamp_image padding: {error}"))?;
        let natural_width_mm =
            points_to_mm(f64::from(image.width()) * self.image_scale_pt_per_pixel);
        let natural_height_mm =
            points_to_mm(f64::from(image.height()) * self.image_scale_pt_per_pixel);
        if ![natural_width_mm, natural_height_mm]
            .iter()
            .all(|value| value.is_finite() && *value > 0.0 && mm_to_points(*value).is_finite())
        {
            return Err("native_pdf.stamp_image source dimensions overflow PDF coordinates".into());
        }
        // Labels live inside the box (clearing any active inner border), independent of
        // extra image padding so increasing image padding creates more label whitespace
        // rather than shrinking the label slot.
        let inner_inset = self
            .labels
            .as_ref()
            .map(|l| l.inner_border_inset_mm)
            .unwrap_or(0.0);
        let label_inset_h = self
            .image_padding_horizontal_mm
            .max(inner_inset)
            .max(option_padding_horizontal_mm.min(0.7));
        let label_inset_v = self
            .image_padding_vertical_mm
            .max(inner_inset)
            .max(option_padding_vertical_mm.min(0.7));
        let label_area = self
            .box_bounds
            .inset(label_inset_h, label_inset_v)
            .unwrap_or(image_area);

        // Reserve vertical room between `label_area` and the image when above/below labels
        // are present, unless a small image is explicitly forced to stretch-to-fit the whole box.
        let image_is_small_in_area = natural_width_mm <= (image_area.right - image_area.left)
            && natural_height_mm <= (image_area.top - image_area.bottom);
        let skip_label_reserve = matches!(self.options.aspect_ratio, ImageAspectRatio::Fit)
            && image_is_small_in_area
            && self.options.stretch_small;
        let label_slot_width = (label_area.right - label_area.left).max(0.0);
        let image_fit_area = if !skip_label_reserve
            && let Some(labels) = self.labels.as_ref()
            && (labels.above.is_some() || labels.below.is_some())
        {
            let measure_reserve = |opt: Option<&StampTextSettings>| -> Result<f64> {
                let Some(settings) = opt else {
                    return Ok(0.0);
                };
                let measured = measure_wrapped_label(settings, label_slot_width)?;
                Ok(measured_text_height_mm(&measured) + STAMP_IMAGE_LABEL_GAP_MM)
            };
            let mut above_reserve = measure_reserve(labels.above.as_ref())?;
            let mut below_reserve = measure_reserve(labels.below.as_ref())?;
            if labels.clamp_to_page_bounds {
                let label_h = (label_area.top - label_area.bottom).max(0.0);
                let min_img_h = labels
                    .max_image_size_mm
                    .map(|(_, ch)| ch.min(label_h * 0.5))
                    .unwrap_or((label_h * 0.35).min(25.0))
                    .max(5.0)
                    .min(label_h);
                let max_total_reserve = (label_h - min_img_h).max(0.0);
                let total_reserve = above_reserve + below_reserve;
                if total_reserve > max_total_reserve && total_reserve > 1e-6 {
                    let scale = max_total_reserve / total_reserve;
                    above_reserve *= scale;
                    below_reserve *= scale;
                }
            }
            let candidate_bottom = (label_area.bottom + below_reserve).max(image_area.bottom);
            let candidate_top = (label_area.top - above_reserve).min(image_area.top);
            if candidate_top > candidate_bottom + 1.0 {
                Bounds {
                    left: image_area.left,
                    right: image_area.right,
                    bottom: candidate_bottom,
                    top: candidate_top,
                }
            } else {
                image_area
            }
        } else {
            image_area
        };
        let available_width_mm = image_fit_area.right - image_fit_area.left;
        let available_height_mm = image_fit_area.top - image_fit_area.bottom;
        let (cap_width_mm, cap_height_mm) = self
            .labels
            .as_ref()
            .and_then(|l| l.max_image_size_mm)
            .map(|(cw, ch)| {
                (
                    available_width_mm.min(cw.max(1.0)),
                    available_height_mm.min(ch.max(1.0)),
                )
            })
            .unwrap_or((available_width_mm, available_height_mm));
        let image_is_small = natural_width_mm <= cap_width_mm && natural_height_mm <= cap_height_mm;
        let (image_width_mm, image_height_mm) = match self.options.aspect_ratio {
            ImageAspectRatio::Preserve => {
                let fit_scale =
                    (cap_width_mm / natural_width_mm).min(cap_height_mm / natural_height_mm);
                let scale = if image_is_small && !self.options.stretch_small {
                    1.0
                } else {
                    fit_scale
                };
                (natural_width_mm * scale, natural_height_mm * scale)
            }
            ImageAspectRatio::Fit if image_is_small && !self.options.stretch_small => {
                (natural_width_mm, natural_height_mm)
            }
            ImageAspectRatio::Fit => (cap_width_mm, cap_height_mm),
        };
        if !image_width_mm.is_finite()
            || !image_height_mm.is_finite()
            || image_width_mm <= 0.0
            || image_height_mm <= 0.0
            || image_width_mm > available_width_mm + 1e-9
            || image_height_mm > available_height_mm + 1e-9
        {
            return Err("native_pdf.stamp_image cannot fit the image into its box".into());
        }
        let image_bounds = Bounds {
            left: (image_fit_area.left + image_fit_area.right - image_width_mm) / 2.0,
            right: (image_fit_area.left + image_fit_area.right + image_width_mm) / 2.0,
            bottom: (image_fit_area.bottom + image_fit_area.top - image_height_mm) / 2.0,
            top: (image_fit_area.bottom + image_fit_area.top + image_height_mm) / 2.0,
        };
        let heading = self
            .heading
            .as_ref()
            .map(|text| position_text(text, self.box_bounds, self.text_gap_mm, true, page))
            .transpose()?;
        let caption = self
            .caption
            .as_ref()
            .map(|text| position_text(text, self.box_bounds, self.text_gap_mm, false, page))
            .transpose()?;
        let labels = self
            .labels
            .as_ref()
            .map(|labels| {
                let above = labels
                    .above
                    .as_ref()
                    .map(|text| {
                        position_image_label(
                            text,
                            Bounds {
                                left: label_area.left,
                                bottom: image_bounds.top + STAMP_IMAGE_LABEL_GAP_MM,
                                right: label_area.right,
                                top: label_area.top,
                            },
                            page,
                            labels.clamp_to_page_bounds,
                        )
                    })
                    .transpose()?;
                let below = labels
                    .below
                    .as_ref()
                    .map(|text| {
                        position_image_label(
                            text,
                            Bounds {
                                left: label_area.left,
                                bottom: label_area.bottom,
                                right: label_area.right,
                                top: image_bounds.bottom - STAMP_IMAGE_LABEL_GAP_MM,
                            },
                            page,
                            labels.clamp_to_page_bounds,
                        )
                    })
                    .transpose()?;
                let left = labels
                    .left
                    .as_ref()
                    .map(|text| {
                        position_side_image_label(
                            text,
                            self.box_bounds,
                            page,
                            true,
                            labels.wrap_width_mm,
                            labels.max_lines,
                            labels.clamp_to_page_bounds,
                        )
                    })
                    .transpose()?;
                let right = labels
                    .right
                    .as_ref()
                    .map(|text| {
                        position_side_image_label(
                            text,
                            self.box_bounds,
                            page,
                            false,
                            labels.wrap_width_mm,
                            labels.max_lines,
                            labels.clamp_to_page_bounds,
                        )
                    })
                    .transpose()?;
                Ok::<_, String>([above, below, left, right].into_iter().flatten().collect())
            })
            .transpose()?
            .unwrap_or_default();

        Ok(PreparedStampImage {
            image: self.options.visible.then_some(image),
            image_bounds,
            heading,
            caption,
            labels,
        })
    }
}

/// Backwards-compatible name for existing geometry-proof callers.
pub type StampImageProofSettings = StampImageSettings;

pub(crate) struct PreparedStampImage {
    pub image: Option<Image>,
    pub image_bounds: Bounds,
    pub heading: Option<PreparedStampText>,
    pub caption: Option<PreparedStampText>,
    pub labels: Vec<PreparedStampText>,
}

pub(crate) struct PreparedStampText {
    pub font: oxidize_pdf::text::Font,
    pub size_pt: f64,
    pub colour: NamedColour,
    pub lines: Vec<PositionedTextLine>,
}

fn contains(outer: Bounds, inner: Bounds) -> bool {
    const EPSILON: f64 = 1e-4;
    inner.left >= outer.left - EPSILON
        && inner.bottom >= outer.bottom - EPSILON
        && inner.right <= outer.right + EPSILON
        && inner.top <= outer.top + EPSILON
}

fn position_text(
    settings: &StampTextSettings,
    bounds: Bounds,
    gap_mm: f64,
    above: bool,
    page: &PageLayout,
) -> Result<PreparedStampText> {
    let text = MeasuredText::new(&settings.font, settings.size_pt, &settings.text)
        .map_err(|error| format!("native_pdf.stamp_image text: {error}"))?;
    let available_width = bounds.right - bounds.left;
    if text
        .lines
        .iter()
        .any(|line| line.width_mm > available_width)
    {
        return Err("native_pdf.stamp_image heading/caption exceeds the stamp box width".into());
    }
    let mut lines = Vec::with_capacity(text.lines.len());
    for (index, line) in text.lines.iter().enumerate() {
        let baseline_mm = if above {
            bounds.top
                + gap_mm
                + text.descent_mm
                + (text.lines.len() - index - 1) as f64 * text.line_advance_mm
        } else {
            bounds.bottom - gap_mm - text.ascent_mm - index as f64 * text.line_advance_mm
        };
        lines.push(PositionedTextLine {
            text: line.text.clone(),
            left_mm: (bounds.left + bounds.right - line.width_mm) / 2.0,
            baseline_mm,
            width_mm: line.width_mm,
        });
    }
    let first = lines
        .first()
        .ok_or("native_pdf.stamp_image text has no lines")?;
    let last = lines
        .last()
        .ok_or("native_pdf.stamp_image text has no lines")?;
    let text_bounds = Bounds {
        left: lines
            .iter()
            .map(|line| line.left_mm)
            .fold(f64::INFINITY, f64::min),
        right: lines
            .iter()
            .map(|line| line.left_mm + line.width_mm)
            .fold(f64::NEG_INFINITY, f64::max),
        bottom: last.baseline_mm - text.descent_mm,
        top: first.baseline_mm + text.ascent_mm,
    };
    if !contains(page.content_bounds, text_bounds) {
        return Err(
            "native_pdf.stamp_image heading/caption must fit within the page content area".into(),
        );
    }
    Ok(PreparedStampText {
        font: text.font,
        size_pt: text.size_pt,
        colour: settings.colour,
        lines,
    })
}

fn position_image_label_positioned(
    settings: &StampTextSettings,
    slot: Bounds,
    page: &PageLayout,
    clamp_to_slot: bool,
) -> Result<super::stamp_text::PositionedStampText> {
    let slot_width = slot.right - slot.left;
    let slot_height = slot.top - slot.bottom;
    let mut text = measure_wrapped_label(settings, slot_width)?;
    let mut height_mm = measured_text_height_mm(&text);
    if clamp_to_slot && height_mm > slot_height + 1e-6 && text.lines.len() > 1 {
        let single_h = text.ascent_mm + text.descent_mm;
        if slot_height + 1e-6 >= single_h {
            let max_lines = if text.line_advance_mm > 0.0 {
                1 + ((slot_height - single_h) / text.line_advance_mm)
                    .floor()
                    .max(0.0) as usize
            } else {
                1
            };
            let keep = max_lines.max(1).min(text.lines.len());
            if keep < text.lines.len() {
                text.lines.truncate(keep);
                if let Some(last) = text.lines.last_mut() {
                    let mut trimmed = last.text.trim_end().to_string();
                    let ellipsis = "...";
                    loop {
                        let candidate = format!("{trimmed}{ellipsis}");
                        if let Ok(m) =
                            MeasuredText::new(&settings.font, settings.size_pt, &candidate)
                            && let Some(line) = m.lines.first()
                            && (line.width_mm <= slot_width + 1e-6 || trimmed.is_empty())
                        {
                            last.text = line.text.clone();
                            last.width_mm = line.width_mm;
                            break;
                        }
                        if trimmed.pop().is_none() {
                            break;
                        }
                    }
                }
                log::warn!(
                    "Native PDF: stamp inside label exceeded full-page slot height ({:.1} mm > {:.1} mm); trimmed to {} line(s) to stay inside page borders.",
                    height_mm,
                    slot_height.max(0.0),
                    keep
                );
                height_mm = measured_text_height_mm(&text);
            }
        }
    }
    let width_mm = text
        .lines
        .iter()
        .map(|line| line.width_mm)
        .fold(0.0, f64::max);
    if width_mm > slot_width + 1e-6 || height_mm > slot_height + 1e-6 {
        return Err(format!(
            "native_pdf.stamp_image label does not fit in the whitespace beside the image (needs {:.1}x{:.1} mm, available {:.1}x{:.1} mm). Shorten the text, lower font size, or adjust Box Size Adjust.",
            width_mm,
            height_mm,
            slot_width.max(0.0),
            slot_height.max(0.0),
        ));
    }

    let center = (slot.left + slot.right) / 2.0;
    let top = slot.top - (slot_height - height_mm) / 2.0;
    let lines = text
        .lines
        .iter()
        .enumerate()
        .map(|(index, line)| PositionedTextLine {
            text: line.text.clone(),
            left_mm: center - line.width_mm / 2.0,
            baseline_mm: top - text.ascent_mm - index as f64 * text.line_advance_mm,
            width_mm: line.width_mm,
        })
        .collect();
    let bounds = Bounds {
        left: center - width_mm / 2.0,
        right: center + width_mm / 2.0,
        top,
        bottom: top - height_mm,
    };
    if !contains(slot, bounds) || !contains(page.content_bounds, bounds) {
        return Err("native_pdf.stamp_image label exceeds its available frame area".into());
    }
    Ok(super::stamp_text::PositionedStampText {
        measured: text,
        colour: settings.colour,
        lines,
        bounds,
    })
}

fn position_image_label(
    settings: &StampTextSettings,
    slot: Bounds,
    page: &PageLayout,
    clamp_to_slot: bool,
) -> Result<PreparedStampText> {
    let placed = position_image_label_positioned(settings, slot, page, clamp_to_slot)?;
    Ok(PreparedStampText {
        font: placed.measured.font,
        size_pt: placed.measured.size_pt,
        colour: placed.colour,
        lines: placed.lines,
    })
}

fn position_side_image_label_positioned(
    settings: &StampSideLabelSettings,
    frame: Bounds,
    page: &PageLayout,
    left_side: bool,
    wrap_width_mm: Option<f64>,
    max_lines: Option<usize>,
    clamp_to_page_bounds: bool,
) -> Result<super::stamp_text::PositionedStampText> {
    let size_pt = settings
        .size_pt
        .ok_or("native_pdf.stamp_image side-label font size was not resolved from TOML")?;
    let mut text = MeasuredText::new(&settings.font, size_pt, &settings.text)
        .map_err(|error| format!("native_pdf.stamp_image side label: {error}"))?;
    let avail_side_w = if left_side {
        (frame.left - STAMP_IMAGE_LABEL_GAP_MM - page.content_bounds.left).max(0.0)
    } else {
        (page.content_bounds.right - (frame.right + STAMP_IMAGE_LABEL_GAP_MM)).max(0.0)
    };
    let effective_wrap_w = if clamp_to_page_bounds {
        match wrap_width_mm.filter(|w| w.is_finite() && *w > 0.0) {
            Some(w) => Some(w.min(avail_side_w)),
            None if avail_side_w > 0.0 => Some(avail_side_w),
            None => None,
        }
    } else {
        wrap_width_mm.filter(|w| w.is_finite() && *w > 0.0)
    };
    if let Some(wrap_w) = effective_wrap_w
        && wrap_w > 0.0
    {
        text = text.wrapped_to_width(wrap_w).unwrap_or(text);
    }
    if let Some(limit) = max_lines
        && limit > 0
        && text.lines.len() > limit
    {
        text.lines.truncate(limit);
    }
    if clamp_to_page_bounds {
        let page_avail_h = (page.content_bounds.top - page.content_bounds.bottom).max(0.0);
        if measured_text_height_mm(&text) > page_avail_h
            && text.lines.len() > 1
            && text.line_advance_mm > 0.0
        {
            let usable = (page_avail_h - text.ascent_mm - text.descent_mm).max(0.0);
            let max_fit_lines = ((usable / text.line_advance_mm).floor() as usize + 1).max(1);
            text.lines.truncate(max_fit_lines);
        }
    }
    let width_mm = text
        .lines
        .iter()
        .map(|line| line.width_mm)
        .fold(0.0, f64::max);
    let height_mm = measured_text_height_mm(&text);
    let frame_height = frame.top - frame.bottom;
    let anchor = if left_side {
        frame.left - STAMP_IMAGE_LABEL_GAP_MM
    } else {
        frame.right + STAMP_IMAGE_LABEL_GAP_MM
    };
    let mut top = frame.top - (frame_height - height_mm) / 2.0;
    if clamp_to_page_bounds {
        if top > page.content_bounds.top {
            top = page.content_bounds.top;
        }
        if top - height_mm < page.content_bounds.bottom {
            top = (page.content_bounds.bottom + height_mm).min(page.content_bounds.top);
        }
    }
    let lines: Vec<_> = text
        .lines
        .iter()
        .enumerate()
        .map(|(index, line)| PositionedTextLine {
            text: line.text.clone(),
            left_mm: if left_side {
                anchor - line.width_mm
            } else {
                anchor
            },
            baseline_mm: top - text.ascent_mm - index as f64 * text.line_advance_mm,
            width_mm: line.width_mm,
        })
        .collect();
    let bounds = Bounds {
        left: if left_side { anchor - width_mm } else { anchor },
        right: if left_side { anchor } else { anchor + width_mm },
        top,
        bottom: top - height_mm,
    };
    if !contains(page.content_bounds, bounds) {
        return Err(
            "native_pdf.stamp_image side label exceeds page content bounds (no space remains between the stamp frame and page border; lower font size or narrow the box)."
                .into(),
        );
    }
    Ok(super::stamp_text::PositionedStampText {
        measured: text,
        colour: settings.colour,
        lines,
        bounds,
    })
}

fn position_side_image_label(
    settings: &StampSideLabelSettings,
    frame: Bounds,
    page: &PageLayout,
    left_side: bool,
    wrap_width_mm: Option<f64>,
    max_lines: Option<usize>,
    clamp_to_page_bounds: bool,
) -> Result<PreparedStampText> {
    let placed = position_side_image_label_positioned(
        settings,
        frame,
        page,
        left_side,
        wrap_width_mm,
        max_lines,
        clamp_to_page_bounds,
    )?;
    Ok(PreparedStampText {
        font: placed.measured.font,
        size_pt: placed.measured.size_pt,
        colour: placed.colour,
        lines: placed.lines,
    })
}

/// Positions per-stamp inside (`above`/`below`) and outside (`left`/`right`) labels
/// on a stamp box that has no embedded image (`STAMP_ADD`).
pub(crate) fn prepare_box_labels(
    box_bounds: Bounds,
    labels: &StampImageLabels,
    inner_inset_mm: f64,
    page: &PageLayout,
) -> Result<Vec<super::stamp_text::PositionedStampText>> {
    let inset = inner_inset_mm.max(0.7);
    let inner_area = box_bounds.inset(inset, inset).unwrap_or(box_bounds);
    let inner_width = (inner_area.right - inner_area.left).max(0.0);
    let inner_height = (inner_area.top - inner_area.bottom).max(0.0);
    let mut above_h = if let Some(above_settings) = labels.above.as_ref() {
        measured_text_height_mm(&measure_wrapped_label(above_settings, inner_width)?)
    } else {
        0.0
    };
    let mut below_h = if let Some(below_settings) = labels.below.as_ref() {
        measured_text_height_mm(&measure_wrapped_label(below_settings, inner_width)?)
    } else {
        0.0
    };
    if labels.clamp_to_page_bounds && above_h > 0.0 && below_h > 0.0 {
        let avail = (inner_height - STAMP_IMAGE_LABEL_GAP_MM).max(0.0);
        if above_h + below_h > avail && above_h + below_h > 1e-6 {
            let scale = avail / (above_h + below_h);
            above_h *= scale;
            below_h *= scale;
        }
    }
    let mut out = Vec::new();
    if let Some(above_settings) = labels.above.as_ref() {
        let slot = Bounds {
            left: inner_area.left,
            right: inner_area.right,
            top: inner_area.top,
            bottom: (inner_area.top - above_h).max(inner_area.bottom),
        };
        out.push(position_image_label_positioned(
            above_settings,
            slot,
            page,
            labels.clamp_to_page_bounds,
        )?);
    }
    if let Some(below_settings) = labels.below.as_ref() {
        let slot = Bounds {
            left: inner_area.left,
            right: inner_area.right,
            bottom: inner_area.bottom,
            top: (inner_area.bottom + below_h).min(inner_area.top),
        };
        out.push(position_image_label_positioned(
            below_settings,
            slot,
            page,
            labels.clamp_to_page_bounds,
        )?);
    }
    if let Some(left_settings) = labels.left.as_ref() {
        out.push(position_side_image_label_positioned(
            left_settings,
            box_bounds,
            page,
            true,
            labels.wrap_width_mm,
            labels.max_lines,
            labels.clamp_to_page_bounds,
        )?);
    }
    if let Some(right_settings) = labels.right.as_ref() {
        out.push(position_side_image_label_positioned(
            right_settings,
            box_bounds,
            page,
            false,
            labels.wrap_width_mm,
            labels.max_lines,
            labels.clamp_to_page_bounds,
        )?);
    }
    Ok(out)
}

/// Replaces uniform dark (black) or light (white) exterior scan matte corners —
/// as well as semi-transparent PNG edges — with `target_rgb` using a corner-seeded
/// flood fill. Used on non-rectangular stamp mounts (diamond, hexagon, triangle,
/// oval, etc.) so solid black/white scan corners baked into catalog JPEGs blend
/// seamlessly into the collector's chosen stamp box background colour.
pub fn replace_exterior_matte_with_fill(
    decoded: image::DynamicImage,
    target_rgb: [u8; 3],
) -> image::DynamicImage {
    prepare_shaped_matte_and_grayscale(decoded, false, target_rgb)
}

/// Detects the exterior scan matte mask from the original artwork, optionally
/// converts ONLY the stamp artwork to grayscale, and then composites `target_rgb`
/// onto the exterior matte (so a grayscale stamp on a coloured mount like `linen`
/// keeps its coloured mount corners!).
pub fn prepare_shaped_matte_and_grayscale(
    decoded: image::DynamicImage,
    grayscale: bool,
    target_rgb: [u8; 3],
) -> image::DynamicImage {
    let orig = decoded.to_rgba8();
    let (w, h) = orig.dimensions();
    let mut out = if grayscale {
        let mut g = orig.clone();
        for px in g.pixels_mut() {
            let l = (0.299 * f32::from(px[0]) + 0.587 * f32::from(px[1]) + 0.114 * f32::from(px[2]))
                .round()
                .clamp(0.0, 255.0) as u8;
            px[0] = l;
            px[1] = l;
            px[2] = l;
        }
        g
    } else {
        orig.clone()
    };
    if w < 4 || h < 4 {
        return image::DynamicImage::ImageRgba8(out);
    }

    // 1. Composite any transparent/semi-transparent pixels over target_rgb first.
    let mut has_transparency = false;
    for px in out.pixels_mut() {
        let a = px[3];
        if a < 255 {
            has_transparency = true;
            let af = f32::from(a) / 255.0;
            let inv = 1.0 - af;
            px[0] = (f32::from(px[0]) * af + f32::from(target_rgb[0]) * inv)
                .round()
                .clamp(0.0, 255.0) as u8;
            px[1] = (f32::from(px[1]) * af + f32::from(target_rgb[1]) * inv)
                .round()
                .clamp(0.0, 255.0) as u8;
            px[2] = (f32::from(px[2]) * af + f32::from(target_rgb[2]) * inv)
                .round()
                .clamp(0.0, 255.0) as u8;
            px[3] = 255;
        }
    }
    if has_transparency {
        return image::DynamicImage::ImageRgba8(out);
    }

    // 2. Detect uniform neutral dark (black) or light (white) scan matte from corners.
    //    Prefer dark corners even when only 1 corner is dark (e.g. right-triangle scans
    //    where 3 corners are white stamp perforations and 1 corner is black exterior matte).
    let corner_coords = [(0, 0), (w - 1, 0), (0, h - 1), (w - 1, h - 1)];
    let is_neutral_dark = |p: [u8; 3]| -> bool {
        let max_c = p[0].max(p[1]).max(p[2]);
        let min_c = p[0].min(p[1]).min(p[2]);
        max_c <= 48 && (max_c - min_c) <= 22
    };
    let is_neutral_light = |p: [u8; 3]| -> bool {
        let max_c = p[0].max(p[1]).max(p[2]);
        let min_c = p[0].min(p[1]).min(p[2]);
        min_c >= 224 && (max_c - min_c) <= 18
    };

    let mut dark_corners: Vec<((u32, u32), [u8; 3])> = Vec::new();
    let mut light_corners: Vec<((u32, u32), [u8; 3])> = Vec::new();
    for &(cx, cy) in &corner_coords {
        let p = orig.get_pixel(cx, cy).0;
        let rgb = [p[0], p[1], p[2]];
        if is_neutral_dark(rgb) {
            dark_corners.push(((cx, cy), rgb));
        } else if is_neutral_light(rgb) {
            light_corners.push(((cx, cy), rgb));
        }
    }

    let (seed_corners, is_dark_matte) = if !dark_corners.is_empty() {
        (dark_corners, true)
    } else if light_corners.len() >= 2 {
        (light_corners, false)
    } else {
        return image::DynamicImage::ImageRgba8(out);
    };

    let count = seed_corners.len() as u32;
    let matte_rgb = [
        (seed_corners
            .iter()
            .map(|(_, c)| u32::from(c[0]))
            .sum::<u32>()
            / count) as u8,
        (seed_corners
            .iter()
            .map(|(_, c)| u32::from(c[1]))
            .sum::<u32>()
            / count) as u8,
        (seed_corners
            .iter()
            .map(|(_, c)| u32::from(c[2]))
            .sum::<u32>()
            / count) as u8,
    ];

    let max_diff = |a: [u8; 3], b: [u8; 3]| -> u8 {
        a[0].abs_diff(b[0])
            .max(a[1].abs_diff(b[1]))
            .max(a[2].abs_diff(b[2]))
    };

    if max_diff(matte_rgb, target_rgb) <= 6 {
        return image::DynamicImage::ImageRgba8(out);
    }

    let matches_matte = |rgb: [u8; 3]| -> bool {
        let max_c = rgb[0].max(rgb[1]).max(rgb[2]);
        let min_c = rgb[0].min(rgb[1]).min(rgb[2]);
        if (max_c - min_c) > 26 {
            return false;
        }
        if is_dark_matte {
            max_diff(rgb, matte_rgb) <= 38 && max_c <= 56
        } else {
            max_diff(rgb, matte_rgb) <= 24 && min_c >= 220
        }
    };

    let total = (w as usize).saturating_mul(h as usize);
    let mut visited = vec![0u8; total];
    let mut queue = std::collections::VecDeque::new();
    let idx_of = |x: u32, y: u32| -> usize { (y as usize) * (w as usize) + (x as usize) };

    // Seed ONLY from matching matte corners so white foreground stamp edges on
    // right-triangle or light-paper scans are never seeded as matte.
    for &((cx, cy), _) in &seed_corners {
        let idx = idx_of(cx, cy);
        if visited[idx] == 0 {
            visited[idx] = 1;
            queue.push_back((cx, cy));
        }
    }

    let mut flooded_count = 0usize;
    while let Some((x, y)) = queue.pop_front() {
        flooded_count += 1;
        let neighbors = [
            x.checked_sub(1).map(|nx| (nx, y)),
            (x + 1 < w).then_some((x + 1, y)),
            y.checked_sub(1).map(|ny| (x, ny)),
            (y + 1 < h).then_some((x, y + 1)),
        ];
        for (nx, ny) in neighbors.into_iter().flatten() {
            let nidx = idx_of(nx, ny);
            if visited[nidx] != 0 {
                continue;
            }
            let p = orig.get_pixel(nx, ny).0;
            if matches_matte([p[0], p[1], p[2]]) {
                visited[nidx] = 1;
                queue.push_back((nx, ny));
            }
        }
    }

    // Safety guard against ambiguous scans:
    // - If a light-matte flood covers >55% of the image (white stamp paper merged
    //   into white background) or a dark-matte flood covers >78%, leave untouched.
    // - Skip tiny specks (<0.5% of image area) for single-corner dark detections.
    let max_flood_pct = if is_dark_matte { 78 } else { 55 };
    if flooded_count.saturating_mul(100) > total.saturating_mul(max_flood_pct) {
        return image::DynamicImage::ImageRgba8(out);
    }
    if seed_corners.len() == 1 && flooded_count.saturating_mul(200) < total {
        return image::DynamicImage::ImageRgba8(out);
    }

    for y in 0..h {
        for x in 0..w {
            if visited[idx_of(x, y)] == 1 {
                out.put_pixel(
                    x,
                    y,
                    image::Rgba([target_rgb[0], target_rgb[1], target_rgb[2], 255]),
                );
            }
        }
    }

    // Soft 1-pixel anti-aliasing fringe pass on immediate neighbors of flooded pixels.
    let mut fringe_updates: Vec<(u32, u32, [u8; 3])> = Vec::new();
    for y in 0..h {
        for x in 0..w {
            if visited[idx_of(x, y)] != 0 {
                continue;
            }
            let touches_flood = [
                x.checked_sub(1).map(|nx| (nx, y)),
                (x + 1 < w).then_some((x + 1, y)),
                y.checked_sub(1).map(|ny| (x, ny)),
                (y + 1 < h).then_some((x, y + 1)),
            ]
            .into_iter()
            .flatten()
            .any(|(nx, ny)| visited[idx_of(nx, ny)] == 1);
            if !touches_flood {
                continue;
            }
            let p_orig = orig.get_pixel(x, y).0;
            let orig_rgb = [p_orig[0], p_orig[1], p_orig[2]];
            let max_c = orig_rgb[0].max(orig_rgb[1]).max(orig_rgb[2]);
            let min_c = orig_rgb[0].min(orig_rgb[1]).min(orig_rgb[2]);
            if (max_c - min_c) > 30 {
                continue;
            }
            let dist = max_diff(orig_rgb, matte_rgb);
            if dist <= 120 {
                let p_cur = out.get_pixel(x, y).0;
                let t = (1.0 - (f32::from(dist) / 120.0)).clamp(0.0, 1.0);
                let blended = [
                    (f32::from(p_cur[0]) * (1.0 - t) + f32::from(target_rgb[0]) * t)
                        .round()
                        .clamp(0.0, 255.0) as u8,
                    (f32::from(p_cur[1]) * (1.0 - t) + f32::from(target_rgb[1]) * t)
                        .round()
                        .clamp(0.0, 255.0) as u8,
                    (f32::from(p_cur[2]) * (1.0 - t) + f32::from(target_rgb[2]) * t)
                        .round()
                        .clamp(0.0, 255.0) as u8,
                ];
                fringe_updates.push((x, y, blended));
            }
        }
    }
    for (x, y, rgb) in fringe_updates {
        out.put_pixel(x, y, image::Rgba([rgb[0], rgb[1], rgb[2], 255]));
    }

    image::DynamicImage::ImageRgba8(out)
}

pub(crate) fn apply_grayscale_and_rotation(
    mut decoded: image::DynamicImage,
    grayscale: bool,
    rotation_deg: Option<f64>,
    rotation_fill_rgb: Option<[u8; 3]>,
) -> image::DynamicImage {
    if grayscale {
        decoded = image::DynamicImage::ImageLuma8(decoded.to_luma8());
    }
    if let Some(deg) = rotation_deg {
        let [r, g, b] = rotation_fill_rgb.unwrap_or([255, 255, 255]);
        decoded = rotate_dynamic_image(decoded, deg, [r, g, b, 255]);
    }
    decoded
}

pub(crate) fn rotate_dynamic_image(
    decoded: image::DynamicImage,
    rotation_deg: f64,
    fill_rgba: [u8; 4],
) -> image::DynamicImage {
    let Some(deg) = super::stamp_style::normalize_rotation_deg(rotation_deg) else {
        return decoded;
    };
    if (deg - 90.0).abs() < 1e-6 {
        return decoded.rotate90();
    }
    if (deg - 180.0).abs() < 1e-6 {
        return decoded.rotate180();
    }
    if (deg - 270.0).abs() < 1e-6 {
        return decoded.rotate270();
    }

    let src = decoded.to_rgba8();
    let sw = src.width();
    let sh = src.height();
    if sw == 0 || sh == 0 {
        return decoded;
    }

    let rad = deg.to_radians();
    let cos_a = rad.cos();
    let sin_a = rad.sin();
    let dw = ((sw as f64) * cos_a.abs() + (sh as f64) * sin_a.abs())
        .ceil()
        .max(1.0) as u32;
    let dh = ((sw as f64) * sin_a.abs() + (sh as f64) * cos_a.abs())
        .ceil()
        .max(1.0) as u32;

    let src_cx = (sw as f64) / 2.0;
    let src_cy = (sh as f64) / 2.0;
    let dst_cx = (dw as f64) / 2.0;
    let dst_cy = (dh as f64) / 2.0;

    let sample = |px: i64, py: i64| -> [f64; 4] {
        if px >= 0 && py >= 0 && (px as u32) < sw && (py as u32) < sh {
            let p = src.get_pixel(px as u32, py as u32).0;
            [p[0] as f64, p[1] as f64, p[2] as f64, p[3] as f64]
        } else {
            [
                fill_rgba[0] as f64,
                fill_rgba[1] as f64,
                fill_rgba[2] as f64,
                fill_rgba[3] as f64,
            ]
        }
    };

    let mut dst = image::RgbaImage::from_pixel(dw, dh, image::Rgba(fill_rgba));
    for y in 0..dh {
        let uy = (y as f64) + 0.5 - dst_cy;
        for x in 0..dw {
            let ux = (x as f64) + 0.5 - dst_cx;
            let sx = ux * cos_a + uy * sin_a + src_cx - 0.5;
            let sy = -ux * sin_a + uy * cos_a + src_cy - 0.5;
            if sx < -1.0 || sy < -1.0 || sx > (sw as f64) || sy > (sh as f64) {
                continue;
            }
            let x0 = sx.floor() as i64;
            let y0 = sy.floor() as i64;
            let fx = sx - (x0 as f64);
            let fy = sy - (y0 as f64);
            let p00 = sample(x0, y0);
            let p10 = sample(x0 + 1, y0);
            let p01 = sample(x0, y0 + 1);
            let p11 = sample(x0 + 1, y0 + 1);
            let w00 = (1.0 - fx) * (1.0 - fy);
            let w10 = fx * (1.0 - fy);
            let w01 = (1.0 - fx) * fy;
            let w11 = fx * fy;
            let mut out = [0u8; 4];
            for ch in 0..4 {
                let v = p00[ch] * w00 + p10[ch] * w10 + p01[ch] * w01 + p11[ch] * w11;
                out[ch] = v.round().clamp(0.0, 255.0) as u8;
            }
            dst.put_pixel(x, y, image::Rgba(out));
        }
    }
    image::DynamicImage::ImageRgba8(dst)
}

#[cfg(test)]
#[path = "stamp_image_tests.rs"]
mod tests;
