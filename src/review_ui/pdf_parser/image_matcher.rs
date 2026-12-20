//! Coordinate-based StampWorld PDF image extraction and per-series matching.
//!
//! Browser-printed StampWorld PDFs frequently place multiple stamp series on a
//! single PDF page, split a single series across a page break, and store image
//! XObjects in non-visual dictionary order. This module extracts each placed
//! image's exact `(page, x, y, width, height)` bounding box from the PDF
//! content streams, orders images in visual gallery reading order (top-to-bottom
//! rows, left-to-right columns), groups them under their corresponding series
//! heading, and applies the collector matching rules:
//!
//! - Exact count (`images == rows`): pair 1-to-1 in visual reading order.
//! - Single image for multiple rows (`images == 1 && rows > 1`): assign to the
//!   first stamp row of the series and leave remaining rows unmatched.
//! - Other mismatched counts: leave unmatched rather than guessing wrong.

use super::types::PdfStampRecord;
use image::{ColorType, ImageEncoder, codecs::png::PngEncoder};
use oxidize_pdf::parser::content::{ContentOperation, ContentParser};
use oxidize_pdf::parser::objects::{PdfDictionary, PdfName, PdfObject, PdfStream};
use oxidize_pdf::parser::{PdfDocument, PdfReader};
use std::cmp::Ordering;
use std::collections::HashMap;
use std::fs::{self, File};
use std::io::{Read, Seek, Write};
use std::path::{Path, PathBuf};

/// Minimum pixel width and height for an extracted PDF image to be treated as
/// a candidate stamp illustration (filters out 1x1 spacers and tiny UI icons).
const MIN_IMAGE_PX: u32 = 20;

/// Minimum rendered size on the PDF page (in PDF points) for a stamp image.
const MIN_RENDER_PT: f64 = 12.0;

/// Maximum aspect ratio (`long / short`) for a stamp illustration; wider or
/// taller strips are almost always decorative rules, headers, or ad banners.
const MAX_STAMP_ASPECT_RATIO: f64 = 6.0;

/// Maximum Form XObject nesting depth while walking PDF content streams.
const MAX_FORM_DEPTH: usize = 8;

/// Monotonic document position `(page_index, distance_from_page_top_pt)`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DocPos {
    pub page: usize,
    pub top_y: f64,
}

impl DocPos {
    pub fn new(page: usize, top_y: f64) -> Self {
        Self { page, top_y }
    }
}

impl Eq for DocPos {}

impl Ord for DocPos {
    fn cmp(&self, other: &Self) -> Ordering {
        self.page
            .cmp(&other.page)
            .then_with(|| self.top_y.total_cmp(&other.top_y))
    }
}

impl PartialOrd for DocPos {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

/// A single reconstructed visual text line with its PDF page and top-down Y coordinate.
#[derive(Debug, Clone)]
pub struct PositionedLine {
    pub page: usize,
    pub top_y: f64,
    pub text: String,
}

/// Vertical span of a parsed StampWorld series in the PDF document.
#[derive(Debug, Clone)]
pub struct SeriesSpan {
    pub series: String,
    pub heading_pos: DocPos,
    pub first_row_pos: Option<DocPos>,
    pub last_row_pos: Option<DocPos>,
    pub record_indices: Vec<usize>,
}

/// An image extracted from a StampWorld PDF together with its page coordinates.
#[derive(Debug, Clone)]
pub struct PlacedPdfImage {
    pub page: usize,
    pub top_y: f64,
    pub bottom_y: f64,
    pub left_x: f64,
    pub right_x: f64,
    pub width_px: u32,
    pub height_px: u32,
    pub file_path: PathBuf,
}

impl PlacedPdfImage {
    pub fn center_x(&self) -> f64 {
        (self.left_x + self.right_x) * 0.5
    }

    pub fn center_y(&self) -> f64 {
        (self.top_y + self.bottom_y) * 0.5
    }

    pub fn render_width(&self) -> f64 {
        (self.right_x - self.left_x).abs()
    }

    pub fn render_height(&self) -> f64 {
        (self.bottom_y - self.top_y).abs()
    }

    pub fn center_pos(&self) -> DocPos {
        DocPos::new(self.page, self.center_y())
    }
}

/// Statistics returned by per-series image matching.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct ImageMatchStats {
    pub images_extracted: usize,
    pub images_matched: usize,
    pub series_matched_exact: usize,
    pub series_matched_first_only: usize,
    pub series_unmatched: usize,
}

/// 2D affine matrix in PDF row-vector convention `[a b 0; c d 0; e f 1]`.
#[derive(Debug, Clone, Copy)]
struct Matrix {
    a: f64,
    b: f64,
    c: f64,
    d: f64,
    e: f64,
    f: f64,
}

impl Matrix {
    const IDENTITY: Self = Self {
        a: 1.0,
        b: 0.0,
        c: 0.0,
        d: 1.0,
        e: 0.0,
        f: 0.0,
    };

    /// Computes `m * self` (applying `m` in local space before `self`).
    fn concat(self, m: Self) -> Self {
        Self {
            a: self.a * m.a + self.c * m.b,
            b: self.b * m.a + self.d * m.b,
            c: self.a * m.c + self.c * m.d,
            d: self.b * m.c + self.d * m.d,
            e: self.a * m.e + self.c * m.f + self.e,
            f: self.b * m.e + self.d * m.f + self.f,
        }
    }

    fn transform_point(self, x: f64, y: f64) -> (f64, f64) {
        (
            self.a * x + self.c * y + self.e,
            self.b * x + self.d * y + self.f,
        )
    }
}

#[derive(Debug, Clone)]
struct EncodedImage {
    width_px: u32,
    height_px: u32,
    extension: &'static str,
    bytes: Vec<u8>,
}

#[derive(Debug, Clone)]
struct RawPlacement {
    page: usize,
    top_y: f64,
    bottom_y: f64,
    left_x: f64,
    right_x: f64,
    obj_ref: (u32, u16),
}

/// Extracts all placed images from `pdf_path` in deterministic visual reading
/// order and saves them into `<pdf_parent>/<pdf_stem>/` as backup files.
pub fn extract_placed_pdf_images(
    pdf_path: &Path,
    country: &str,
    start_year: &str,
    end_year: &str,
) -> Result<Vec<PlacedPdfImage>, String> {
    let reader = PdfReader::open(pdf_path)
        .map_err(|e| format!("Failed to open PDF {}: {}", pdf_path.display(), e))?;
    let document = PdfDocument::new(reader);
    let page_count = document
        .page_count()
        .map_err(|e| format!("Failed to read PDF page count: {}", e))?;

    let stem = pdf_path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("extracted");
    let output_dir = pdf_path
        .parent()
        .unwrap_or_else(|| Path::new("."))
        .join(stem);
    fs::create_dir_all(&output_dir).map_err(|e| {
        format!(
            "Failed to create extracted image directory {}: {}",
            output_dir.display(),
            e
        )
    })?;

    let mut image_cache: HashMap<(u32, u16), Option<EncodedImage>> = HashMap::new();
    let mut results = Vec::new();

    for page_idx in 0..page_count as usize {
        let page = document
            .get_page(page_idx as u32)
            .map_err(|e| format!("Failed to load PDF page {}: {}", page_idx + 1, e))?;
        let media_box_ury = page.media_box[3];
        let resources = document
            .get_page_resources(&page)
            .map_err(|e| format!("Failed to load page {} resources: {}", page_idx + 1, e))?
            .cloned();
        let content_streams = document
            .get_page_content_streams(&page)
            .map_err(|e| format!("Failed to read page {} content: {}", page_idx + 1, e))?;

        let mut page_placements = Vec::new();
        if let Some(res_dict) = resources.as_ref() {
            let combined = ContentParser::combine_streams_owned(content_streams);
            if let Ok(ops) = ContentParser::parse_content(&combined) {
                collect_placements_from_ops(
                    &document,
                    &ops,
                    res_dict,
                    Matrix::IDENTITY,
                    page_idx,
                    media_box_ury,
                    0,
                    &mut page_placements,
                );
            }
        }

        // Deduplicate identical placements (e.g., if Chrome emits duplicate clips/layers)
        let mut deduped: Vec<RawPlacement> = Vec::new();
        for p in page_placements {
            let is_dup = deduped.iter().any(|existing| {
                existing.obj_ref == p.obj_ref
                    && (existing.left_x - p.left_x).abs() < 1.0
                    && (existing.top_y - p.top_y).abs() < 1.0
            });
            if !is_dup {
                deduped.push(p);
            }
        }

        // Decode image streams and filter by pixel dimensions
        let mut page_candidates: Vec<(RawPlacement, EncodedImage)> = Vec::new();
        for placement in deduped {
            let encoded_opt = if let Some(cached) = image_cache.get(&placement.obj_ref) {
                cached.clone()
            } else {
                let decoded = decode_image_xobject(&document, placement.obj_ref);
                image_cache.insert(placement.obj_ref, decoded.clone());
                decoded
            };
            if let Some(encoded) = encoded_opt {
                page_candidates.push((placement, encoded));
            }
        }

        // Sort into visual reading order (row-clustered top-to-bottom, left-to-right)
        sort_page_candidates_reading_order(&mut page_candidates);

        // Persist backup files in clean reading order
        for (idx, (placement, encoded)) in page_candidates.into_iter().enumerate() {
            let filename = format!(
                "{country}_{start_year}-{end_year}_{page}_img_{index}.{ext}",
                country = country,
                start_year = start_year,
                end_year = end_year,
                page = page_idx + 1,
                index = idx + 1,
                ext = encoded.extension,
            );
            let file_path = output_dir.join(filename);
            let mut file = File::create(&file_path).map_err(|e| {
                format!(
                    "Failed to write extracted image {}: {}",
                    file_path.display(),
                    e
                )
            })?;
            file.write_all(&encoded.bytes).map_err(|e| {
                format!(
                    "Failed to save extracted image {}: {}",
                    file_path.display(),
                    e
                )
            })?;
            results.push(PlacedPdfImage {
                page: placement.page,
                top_y: placement.top_y,
                bottom_y: placement.bottom_y,
                left_x: placement.left_x,
                right_x: placement.right_x,
                width_px: encoded.width_px,
                height_px: encoded.height_px,
                file_path,
            });
        }
    }

    Ok(results)
}

#[allow(clippy::too_many_arguments)]
fn collect_placements_from_ops<R: Read + Seek>(
    document: &PdfDocument<R>,
    ops: &[ContentOperation],
    resources: &PdfDictionary,
    initial_ctm: Matrix,
    page_idx: usize,
    media_box_ury: f64,
    depth: usize,
    out: &mut Vec<RawPlacement>,
) {
    if depth > MAX_FORM_DEPTH {
        return;
    }
    let mut ctm = initial_ctm;
    let mut stack: Vec<Matrix> = Vec::new();

    for op in ops {
        match op {
            ContentOperation::SaveGraphicsState => {
                stack.push(ctm);
            }
            ContentOperation::RestoreGraphicsState => {
                if let Some(prev) = stack.pop() {
                    ctm = prev;
                }
            }
            ContentOperation::SetTransformMatrix(a, b, c, d, e, f) => {
                let m = Matrix {
                    a: f64::from(*a),
                    b: f64::from(*b),
                    c: f64::from(*c),
                    d: f64::from(*d),
                    e: f64::from(*e),
                    f: f64::from(*f),
                };
                ctm = ctm.concat(m);
            }
            ContentOperation::PaintXObject(name) => {
                let Some(obj_ref) = resolve_xobject_ref(document, resources, name) else {
                    continue;
                };
                let Ok(PdfObject::Stream(stream)) = document.get_object(obj_ref.0, obj_ref.1)
                else {
                    continue;
                };
                let subtype = stream
                    .dict
                    .get("Subtype")
                    .and_then(PdfObject::as_name)
                    .map(|n| n.0.as_str());
                match subtype {
                    Some("Image") => {
                        let corners = [
                            ctm.transform_point(0.0, 0.0),
                            ctm.transform_point(1.0, 0.0),
                            ctm.transform_point(0.0, 1.0),
                            ctm.transform_point(1.0, 1.0),
                        ];
                        let min_x = corners.iter().map(|c| c.0).fold(f64::INFINITY, f64::min);
                        let max_x = corners
                            .iter()
                            .map(|c| c.0)
                            .fold(f64::NEG_INFINITY, f64::max);
                        let min_y = corners.iter().map(|c| c.1).fold(f64::INFINITY, f64::min);
                        let max_y = corners
                            .iter()
                            .map(|c| c.1)
                            .fold(f64::NEG_INFINITY, f64::max);
                        let render_w = (max_x - min_x).abs();
                        let render_h = (max_y - min_y).abs();
                        if render_w < 5.0 || render_h < 5.0 {
                            continue;
                        }
                        let top_y = (media_box_ury - max_y).max(0.0);
                        let bottom_y = (media_box_ury - min_y).max(top_y);
                        out.push(RawPlacement {
                            page: page_idx,
                            top_y,
                            bottom_y,
                            left_x: min_x,
                            right_x: max_x,
                            obj_ref,
                        });
                    }
                    Some("Form") => {
                        let form_matrix =
                            parse_matrix_from_dict(&stream.dict).unwrap_or(Matrix::IDENTITY);
                        let nested_ctm = ctm.concat(form_matrix);
                        let form_resources = stream
                            .dict
                            .get("Resources")
                            .and_then(|obj| resolve_dict(document, obj))
                            .unwrap_or_else(|| resources.clone());
                        if let Ok(decoded_bytes) = document.decode_stream(&stream)
                            && let Ok(nested_ops) = ContentParser::parse_content(&decoded_bytes)
                        {
                            collect_placements_from_ops(
                                document,
                                &nested_ops,
                                &form_resources,
                                nested_ctm,
                                page_idx,
                                media_box_ury,
                                depth + 1,
                                out,
                            );
                        }
                    }
                    _ => {}
                }
            }
            _ => {}
        }
    }
}

fn resolve_dict<R: Read + Seek>(
    document: &PdfDocument<R>,
    obj: &PdfObject,
) -> Option<PdfDictionary> {
    match obj {
        PdfObject::Dictionary(d) => Some(d.clone()),
        PdfObject::Reference(num, gen_num) => match document.get_object(*num, *gen_num) {
            Ok(PdfObject::Dictionary(d)) => Some(d),
            _ => None,
        },
        _ => None,
    }
}

fn resolve_xobject_ref<R: Read + Seek>(
    document: &PdfDocument<R>,
    resources: &PdfDictionary,
    name: &str,
) -> Option<(u32, u16)> {
    let xobj_entry = resources.get("XObject")?;
    let xobjects = resolve_dict(document, xobj_entry)?;
    match xobjects.get(name)? {
        PdfObject::Reference(num, gen_num) => Some((*num, *gen_num)),
        _ => None,
    }
}

fn parse_matrix_from_dict(dict: &PdfDictionary) -> Option<Matrix> {
    let PdfObject::Array(arr) = dict.get("Matrix")? else {
        return None;
    };
    if arr.0.len() != 6 {
        return None;
    }
    let vals: Option<Vec<f64>> = arr
        .0
        .iter()
        .map(|item| match item {
            PdfObject::Real(v) => Some(*v),
            PdfObject::Integer(v) => Some(*v as f64),
            _ => None,
        })
        .collect();
    let vals = vals?;
    Some(Matrix {
        a: vals[0],
        b: vals[1],
        c: vals[2],
        d: vals[3],
        e: vals[4],
        f: vals[5],
    })
}

fn decode_image_xobject<R: Read + Seek>(
    document: &PdfDocument<R>,
    obj_ref: (u32, u16),
) -> Option<EncodedImage> {
    let Ok(PdfObject::Stream(stream)) = document.get_object(obj_ref.0, obj_ref.1) else {
        return None;
    };
    if matches!(stream.dict.get("ImageMask"), Some(PdfObject::Boolean(true))) {
        return None;
    }
    let width = match stream.dict.get("Width") {
        Some(PdfObject::Integer(v)) if *v > 0 => u32::try_from(*v).ok()?,
        _ => return None,
    };
    let height = match stream.dict.get("Height") {
        Some(PdfObject::Integer(v)) if *v > 0 => u32::try_from(*v).ok()?,
        _ => return None,
    };
    if width < MIN_IMAGE_PX || height < MIN_IMAGE_PX {
        return None;
    }

    let first_filter = match stream.dict.get("Filter") {
        Some(PdfObject::Name(name)) => Some(name.0.as_str()),
        Some(PdfObject::Array(arr)) => arr.0.first().and_then(|f| match f {
            PdfObject::Name(n) => Some(n.0.as_str()),
            _ => None,
        }),
        _ => None,
    };

    match first_filter {
        Some("DCTDecode") => Some(EncodedImage {
            width_px: width,
            height_px: height,
            extension: "jpg",
            bytes: stream.data.clone(),
        }),
        Some("FlateDecode" | "LZWDecode") | None => {
            let bits = match stream.dict.get("BitsPerComponent") {
                Some(PdfObject::Integer(b)) if matches!(*b, 1 | 2 | 4 | 8) => *b as u8,
                _ => 8,
            };
            if bits != 8 {
                return None;
            }
            let decoded = decode_stream_resolving_dp(document, &stream)?;
            let smask = extract_smask_bytes(document, &stream.dict, width, height);
            let png_bytes = encode_raw_pixels_as_png(
                document,
                &decoded,
                width,
                height,
                stream.dict.get("ColorSpace"),
                smask.as_deref(),
            )?;
            Some(EncodedImage {
                width_px: width,
                height_px: height,
                extension: "png",
                bytes: png_bytes,
            })
        }
        _ => None,
    }
}

fn decode_stream_resolving_dp<R: Read + Seek>(
    document: &PdfDocument<R>,
    stream: &PdfStream,
) -> Option<Vec<u8>> {
    let mut dict = stream.dict.clone();
    let mut resolved_any = false;
    for key in ["DecodeParms", "DP"] {
        if let Some(obj) = dict.0.get(&PdfName(key.to_string())).cloned()
            && let Ok(resolved) = document.resolve(&obj)
        {
            dict.0.insert(PdfName(key.to_string()), resolved);
            resolved_any = true;
        }
    }
    if resolved_any {
        let patched = PdfStream {
            dict,
            data: stream.data.clone(),
        };
        document.decode_stream(&patched).ok()
    } else {
        document.decode_stream(stream).ok()
    }
}

fn extract_smask_bytes<R: Read + Seek>(
    document: &PdfDocument<R>,
    dict: &PdfDictionary,
    expected_w: u32,
    expected_h: u32,
) -> Option<Vec<u8>> {
    let PdfObject::Reference(num, gen_num) = dict.get("SMask")? else {
        return None;
    };
    let Ok(PdfObject::Stream(smask_stream)) = document.get_object(*num, *gen_num) else {
        return None;
    };
    let sw = match smask_stream.dict.get("Width") {
        Some(PdfObject::Integer(v)) => u32::try_from(*v).ok()?,
        _ => return None,
    };
    let sh = match smask_stream.dict.get("Height") {
        Some(PdfObject::Integer(v)) => u32::try_from(*v).ok()?,
        _ => return None,
    };
    if sw != expected_w || sh != expected_h {
        return None;
    }
    let decoded = decode_stream_resolving_dp(document, &smask_stream)?;
    if decoded.len() >= (expected_w as usize).saturating_mul(expected_h as usize) {
        Some(decoded)
    } else {
        None
    }
}

fn encode_raw_pixels_as_png<R: Read + Seek>(
    document: &PdfDocument<R>,
    raw: &[u8],
    width: u32,
    height: u32,
    color_space: Option<&PdfObject>,
    smask: Option<&[u8]>,
) -> Option<Vec<u8>> {
    let pixel_count = (width as usize).checked_mul(height as usize)?;
    let resolved_cs = color_space.and_then(|cs| document.resolve(cs).ok());
    let cs_name = match resolved_cs.as_ref() {
        Some(PdfObject::Name(n)) => Some(n.0.as_str()),
        Some(PdfObject::Array(arr)) => arr.0.first().and_then(|first| match first {
            PdfObject::Name(n) => Some(n.0.as_str()),
            _ => None,
        }),
        _ => None,
    };

    let (pixels, color_type) = match cs_name {
        Some("DeviceGray" | "CalGray") => {
            if raw.len() < pixel_count {
                return None;
            }
            if let Some(alpha) = smask {
                let mut rgba = Vec::with_capacity(pixel_count * 4);
                for i in 0..pixel_count {
                    let g = raw[i];
                    rgba.extend_from_slice(&[g, g, g, alpha[i]]);
                }
                (rgba, ColorType::Rgba8)
            } else {
                (raw[..pixel_count].to_vec(), ColorType::L8)
            }
        }
        Some("DeviceCMYK") => {
            let needed = pixel_count.checked_mul(4)?;
            if raw.len() < needed {
                return None;
            }
            if let Some(alpha) = smask {
                let mut rgba = Vec::with_capacity(pixel_count * 4);
                for i in 0..pixel_count {
                    let (r, g, b) =
                        cmyk_to_rgb(raw[i * 4], raw[i * 4 + 1], raw[i * 4 + 2], raw[i * 4 + 3]);
                    rgba.extend_from_slice(&[r, g, b, alpha[i]]);
                }
                (rgba, ColorType::Rgba8)
            } else {
                let mut rgb = Vec::with_capacity(pixel_count * 3);
                for i in 0..pixel_count {
                    let (r, g, b) =
                        cmyk_to_rgb(raw[i * 4], raw[i * 4 + 1], raw[i * 4 + 2], raw[i * 4 + 3]);
                    rgb.extend_from_slice(&[r, g, b]);
                }
                (rgb, ColorType::Rgb8)
            }
        }
        Some("Indexed") => {
            let palette = extract_indexed_palette(document, resolved_cs.as_ref()?)?;
            if raw.len() < pixel_count {
                return None;
            }
            if let Some(alpha) = smask {
                let mut rgba = Vec::with_capacity(pixel_count * 4);
                for i in 0..pixel_count {
                    let idx = usize::from(raw[i]) * 3;
                    let (r, g, b) = if idx + 2 < palette.len() {
                        (palette[idx], palette[idx + 1], palette[idx + 2])
                    } else {
                        (0, 0, 0)
                    };
                    rgba.extend_from_slice(&[r, g, b, alpha[i]]);
                }
                (rgba, ColorType::Rgba8)
            } else {
                let mut rgb = Vec::with_capacity(pixel_count * 3);
                for &idx_byte in &raw[..pixel_count] {
                    let idx = usize::from(idx_byte) * 3;
                    if idx + 2 < palette.len() {
                        rgb.extend_from_slice(&palette[idx..idx + 3]);
                    } else {
                        rgb.extend_from_slice(&[0, 0, 0]);
                    }
                }
                (rgb, ColorType::Rgb8)
            }
        }
        _ => {
            // Default: DeviceRGB / ICCBased RGB
            let needed = pixel_count.checked_mul(3)?;
            if raw.len() < needed {
                return None;
            }
            if let Some(alpha) = smask {
                let mut rgba = Vec::with_capacity(pixel_count * 4);
                for i in 0..pixel_count {
                    rgba.extend_from_slice(&[raw[i * 3], raw[i * 3 + 1], raw[i * 3 + 2], alpha[i]]);
                }
                (rgba, ColorType::Rgba8)
            } else {
                (raw[..needed].to_vec(), ColorType::Rgb8)
            }
        }
    };

    let mut out = Vec::new();
    let encoder = PngEncoder::new(&mut out);
    encoder
        .write_image(&pixels, width, height, color_type.into())
        .ok()?;
    Some(out)
}

fn cmyk_to_rgb(c: u8, m: u8, y: u8, k: u8) -> (u8, u8, u8) {
    let cf = f64::from(c) / 255.0;
    let mf = f64::from(m) / 255.0;
    let yf = f64::from(y) / 255.0;
    let kf = f64::from(k) / 255.0;
    let r = (255.0 * (1.0 - cf) * (1.0 - kf)).round().clamp(0.0, 255.0) as u8;
    let g = (255.0 * (1.0 - mf) * (1.0 - kf)).round().clamp(0.0, 255.0) as u8;
    let b = (255.0 * (1.0 - yf) * (1.0 - kf)).round().clamp(0.0, 255.0) as u8;
    (r, g, b)
}

fn extract_indexed_palette<R: Read + Seek>(
    document: &PdfDocument<R>,
    cs: &PdfObject,
) -> Option<Vec<u8>> {
    let PdfObject::Array(arr) = cs else {
        return None;
    };
    let lookup = arr.0.get(3)?;
    let resolved = document.resolve(lookup).ok()?;
    match resolved {
        PdfObject::String(s) => Some(s.0),
        PdfObject::Stream(stream) => decode_stream_resolving_dp(document, &stream),
        _ => None,
    }
}

/// Clusters images on a single PDF page into visual gallery rows (handles mixed
/// portrait + landscape stamps sitting side-by-side in the same row) and sorts
/// rows top-to-bottom and items within each row left-to-right.
fn sort_page_candidates_reading_order(items: &mut Vec<(RawPlacement, EncodedImage)>) {
    let boxes: Vec<(f64, f64, f64)> = items
        .iter()
        .map(|(p, _)| (p.top_y, p.bottom_y, p.left_x))
        .collect();
    let order = compute_visual_reading_order(&boxes);
    let mut indexed: Vec<Option<(RawPlacement, EncodedImage)>> =
        items.drain(..).map(Some).collect();
    for idx in order {
        if let Some(item) = indexed[idx].take() {
            items.push(item);
        }
    }
}

/// Computes visual reading-order indices for a slice of `(top_y, bottom_y, left_x)`
/// bounding boxes on the same page.
pub(crate) fn compute_visual_reading_order(boxes: &[(f64, f64, f64)]) -> Vec<usize> {
    if boxes.len() <= 1 {
        return (0..boxes.len()).collect();
    }
    let mut by_top: Vec<usize> = (0..boxes.len()).collect();
    by_top.sort_by(|&a, &b| {
        boxes[a]
            .0
            .total_cmp(&boxes[b].0)
            .then_with(|| boxes[a].2.total_cmp(&boxes[b].2))
    });

    // Build visual row clusters where any item vertically overlaps the current row band
    let mut rows: Vec<(f64, f64, Vec<usize>)> = Vec::new();
    for idx in by_top {
        let (top, bottom, _) = boxes[idx];
        let h = (bottom - top).max(1.0);
        if let Some((row_top, row_bottom, members)) = rows.last_mut() {
            let overlap = bottom.min(*row_bottom) - top.max(*row_top);
            let min_h = h.min((*row_bottom - *row_top).max(1.0));
            if overlap > 0.25 * min_h {
                *row_top = row_top.min(top);
                *row_bottom = row_bottom.max(bottom);
                members.push(idx);
                continue;
            }
        }
        rows.push((top, bottom, vec![idx]));
    }

    let mut out = Vec::with_capacity(boxes.len());
    for (_, _, mut members) in rows {
        members.sort_by(|&a, &b| {
            boxes[a]
                .2
                .total_cmp(&boxes[b].2)
                .then_with(|| boxes[a].0.total_cmp(&boxes[b].0))
        });
        out.extend(members);
    }
    out
}

/// Filters out obvious non-stamp UI graphics (tiny icons, banners, site headers/footers)
/// and assigns remaining images to their series span using PDF coordinates, then
/// applies the per-series count-matching rules to populate `records`.
pub fn assign_images_to_series(
    records: &mut [PdfStampRecord],
    spans: &[SeriesSpan],
    placed_images: &[PlacedPdfImage],
) -> ImageMatchStats {
    let mut stats = ImageMatchStats {
        images_extracted: placed_images.len(),
        ..Default::default()
    };
    if spans.is_empty() || records.is_empty() {
        return stats;
    }

    let first_heading = spans[0].heading_pos;
    let mut images_by_series: Vec<Vec<&PlacedPdfImage>> = vec![Vec::new(); spans.len()];

    for img in placed_images {
        if !is_candidate_stamp_image(img) {
            continue;
        }
        let pos = img.center_pos();
        if pos < first_heading {
            // Above the first series heading: site header / logo / country flag
            continue;
        }
        // Find the last series whose heading is at or above this image
        let Some(series_idx) = spans.iter().rposition(|span| span.heading_pos <= pos) else {
            continue;
        };
        let span = &spans[series_idx];
        // StampWorld always renders stamp thumbnails ABOVE the data table.
        // Reject images that appear clearly below the series's last data row
        // (e.g., ads or page-footer banners below the table).
        if let Some(last_row) = span.last_row_pos {
            let below_last_row = pos.page > last_row.page
                || (pos.page == last_row.page && img.top_y > last_row.top_y + 12.0);
            if below_last_row {
                continue;
            }
        }
        images_by_series[series_idx].push(img);
    }

    for (span, mut imgs) in spans.iter().zip(images_by_series) {
        if span.record_indices.is_empty() {
            continue;
        }
        // Sort across pages, and row-cluster within each page
        sort_placed_images_reading_order(&mut imgs);

        let img_count = imgs.len();
        let row_count = span.record_indices.len();

        if img_count == row_count && img_count > 0 {
            for (img, &rec_idx) in imgs.iter().zip(span.record_indices.iter()) {
                attach_matched_image(&mut records[rec_idx], img);
            }
            stats.series_matched_exact += 1;
            stats.images_matched += row_count;
        } else if img_count == 1 && row_count > 1 {
            attach_matched_image(&mut records[span.record_indices[0]], imgs[0]);
            stats.series_matched_first_only += 1;
            stats.images_matched += 1;
        } else {
            stats.series_unmatched += 1;
        }
    }

    stats
}

fn is_candidate_stamp_image(img: &PlacedPdfImage) -> bool {
    if img.width_px < MIN_IMAGE_PX || img.height_px < MIN_IMAGE_PX {
        return false;
    }
    let rw = img.render_width();
    let rh = img.render_height();
    if rw < MIN_RENDER_PT || rh < MIN_RENDER_PT {
        return false;
    }
    let aspect = (rw / rh).max(rh / rw);
    aspect <= MAX_STAMP_ASPECT_RATIO
}

fn sort_placed_images_reading_order(imgs: &mut Vec<&PlacedPdfImage>) {
    if imgs.len() <= 1 {
        return;
    }
    // Group by page ascending, then apply visual row clustering within each page
    imgs.sort_by_key(|img| img.page);
    let mut reordered = Vec::with_capacity(imgs.len());
    let mut start = 0;
    while start < imgs.len() {
        let page = imgs[start].page;
        let end = imgs[start..]
            .iter()
            .position(|img| img.page != page)
            .map_or(imgs.len(), |offset| start + offset);
        let slice = &imgs[start..end];
        let boxes: Vec<(f64, f64, f64)> = slice
            .iter()
            .map(|img| (img.top_y, img.bottom_y, img.left_x))
            .collect();
        for idx in compute_visual_reading_order(&boxes) {
            reordered.push(slice[idx]);
        }
        start = end;
    }
    *imgs = reordered;
}

fn attach_matched_image(record: &mut PdfStampRecord, img: &PlacedPdfImage) {
    record.matched_source_image = Some(img.file_path.clone());
    record.image_width_px = Some(i64::from(img.width_px));
    record.image_height_px = Some(i64::from(img.height_px));
}

#[cfg(test)]
#[path = "image_matcher_tests.rs"]
mod tests;
