//! Vector geometry for rectangular and non-rectangular (shaped) stamp mounts.
//!
//! Supports hexagons, triangles (upright, inverted, right-angled with optional
//! flattened apex), diamonds, ovals/circles, trapezoids, parallelograms,
//! rounded rectangles, pentagons, octagons, arches, shields, and hearts.
//! Used by both per-stamp `NATIVE_STAMP_SHAPE` styling and legacy AlbumEasy
//! `STAMP_ADD_HEXAGON` / `STAMP_ADD_TRIANGLE` / `STAMP_ADD_DIAMOND` /
//! `STAMP_ADD_OVAL` / `STAMP_ADD_PENTAGON` / `STAMP_ADD_OCTAGON` commands.

use super::{Result, document::Bounds};
use std::f64::consts::PI;

/// Canonical shape token strings accepted by `NATIVE_STAMP_SHAPE` and `StampNativeStyle`.
pub const VALID_STAMP_SHAPES: &[&str] = &[
    "RECTANGLE",
    "ROUNDED_RECT",
    "HEXAGON",
    "HEXAGON_POINTY",
    "TRIANGLE",
    "TRIANGLE_INV",
    "DIAMOND",
    "TRAPEZOID",
    "TRAPEZOID_INV",
    "PARALLELOGRAM_R",
    "PARALLELOGRAM_L",
    "OVAL",
    "PENTAGON",
    "PENTAGON_FLAT",
    "OCTAGON",
    "OCTAGON_POINTY",
    "ARCH",
    "SHIELD",
    "HEART",
    "RT_TRIANGLE_CU_L",
    "RT_TRIANGLE_CU_R",
    "RT_TRIANGLE_CD_L",
    "RT_TRIANGLE_CD_R",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum StampShape {
    #[default]
    Rectangle,
    /// Rectangle with smooth rounded corners.
    RoundedRect,
    /// Hexagon with flat top & bottom edges (AlbumEasy `SU` / side-up).
    HexagonFlat,
    /// Hexagon with pointed top & bottom vertices (AlbumEasy `CU` / corner-up).
    HexagonPointy,
    /// Upright isosceles triangle pointing up.
    TriangleUp,
    /// Inverted isosceles triangle pointing down.
    TriangleDown,
    /// Rhombus / diamond.
    Diamond,
    /// Trapezoid narrower at the top (wider base).
    Trapezoid,
    /// Inverted trapezoid narrower at the bottom (wider top).
    TrapezoidInv,
    /// Parallelogram leaning right (top shifted right).
    ParallelogramRight,
    /// Parallelogram leaning left (top shifted left).
    ParallelogramLeft,
    /// Smooth ellipse (renders as a circle when width == height).
    Oval,
    /// Regular pentagon with a pointed top vertex (`CU`).
    PentagonPointy,
    /// Regular pentagon with a flat top edge (`SU`).
    PentagonFlat,
    /// Octagon with flat top/bottom/left/right edges (`SU`).
    OctagonFlat,
    /// Octagon with pointed top/bottom/left/right vertices (`CU`).
    OctagonPointy,
    /// Cathedral / dome-topped arch with straight sides and flat base.
    Arch,
    /// Classic heraldic shield / crest shape.
    Shield,
    /// Smooth heart silhouette (Valentine / Love stamp issues).
    Heart,
    /// Right-angled triangle with configurable corner orientation (`CU`/`CD` and `L`/`R`).
    RightTriangle { corner_up: bool, left: bool },
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StampShapeSpec {
    pub shape: StampShape,
    /// Optional flattened apex width in millimetres (for `TriangleUp` / `TriangleDown`).
    pub apex_mm: f64,
}

impl Default for StampShapeSpec {
    fn default() -> Self {
        Self {
            shape: StampShape::Rectangle,
            apex_mm: 0.0,
        }
    }
}

impl StampShape {
    pub fn parse(raw: &str) -> Result<Self> {
        match raw.trim().to_ascii_uppercase().as_str() {
            "" | "RECT" | "RECTANGLE" | "DEFAULT" => Ok(Self::Rectangle),
            "ROUNDED_RECT" | "ROUNDED" | "ROUNDED_RECTANGLE" => Ok(Self::RoundedRect),
            "HEXAGON" | "HEXAGON_FLAT" | "HEXAGON_SU" | "HEX" => Ok(Self::HexagonFlat),
            "HEXAGON_POINTY" | "HEXAGON_CU" | "HEXAGON_V" => Ok(Self::HexagonPointy),
            "TRIANGLE" | "TRIANGLE_UP" => Ok(Self::TriangleUp),
            "TRIANGLE_INV" | "TRIANGLE_DOWN" => Ok(Self::TriangleDown),
            "DIAMOND" | "RHOMBUS" => Ok(Self::Diamond),
            "TRAPEZOID" | "TRAPEZIUM" | "TRAPEZOID_UP" => Ok(Self::Trapezoid),
            "TRAPEZOID_INV" | "TRAPEZOID_DOWN" => Ok(Self::TrapezoidInv),
            "PARALLELOGRAM" | "PARALLELOGRAM_R" | "PARALLELOGRAM_RIGHT" => {
                Ok(Self::ParallelogramRight)
            }
            "PARALLELOGRAM_L" | "PARALLELOGRAM_LEFT" => Ok(Self::ParallelogramLeft),
            "OVAL" | "ELLIPSE" | "ROUND" | "CIRCLE" => Ok(Self::Oval),
            "PENTAGON" | "PENTAGON_CU" | "PENTAGON_POINTY" => Ok(Self::PentagonPointy),
            "PENTAGON_FLAT" | "PENTAGON_SU" => Ok(Self::PentagonFlat),
            "OCTAGON" | "OCTAGON_FLAT" | "OCTAGON_SU" => Ok(Self::OctagonFlat),
            "OCTAGON_POINTY" | "OCTAGON_CU" => Ok(Self::OctagonPointy),
            "ARCH" | "DOME" => Ok(Self::Arch),
            "SHIELD" | "CREST" => Ok(Self::Shield),
            "HEART" => Ok(Self::Heart),
            "RT_TRIANGLE_CU_L" => Ok(Self::RightTriangle {
                corner_up: true,
                left: true,
            }),
            "RT_TRIANGLE_CU_R" => Ok(Self::RightTriangle {
                corner_up: true,
                left: false,
            }),
            "RT_TRIANGLE_CD_L" => Ok(Self::RightTriangle {
                corner_up: false,
                left: true,
            }),
            "RT_TRIANGLE_CD_R" => Ok(Self::RightTriangle {
                corner_up: false,
                left: false,
            }),
            other => Err(format!(
                "Unsupported stamp shape '{other}'. Expected one of: {}",
                VALID_STAMP_SHAPES.join(", ")
            )),
        }
    }

    pub fn as_canonical_token(self) -> &'static str {
        match self {
            Self::Rectangle => "RECTANGLE",
            Self::RoundedRect => "ROUNDED_RECT",
            Self::HexagonFlat => "HEXAGON",
            Self::HexagonPointy => "HEXAGON_POINTY",
            Self::TriangleUp => "TRIANGLE",
            Self::TriangleDown => "TRIANGLE_INV",
            Self::Diamond => "DIAMOND",
            Self::Trapezoid => "TRAPEZOID",
            Self::TrapezoidInv => "TRAPEZOID_INV",
            Self::ParallelogramRight => "PARALLELOGRAM_R",
            Self::ParallelogramLeft => "PARALLELOGRAM_L",
            Self::Oval => "OVAL",
            Self::PentagonPointy => "PENTAGON",
            Self::PentagonFlat => "PENTAGON_FLAT",
            Self::OctagonFlat => "OCTAGON",
            Self::OctagonPointy => "OCTAGON_POINTY",
            Self::Arch => "ARCH",
            Self::Shield => "SHIELD",
            Self::Heart => "HEART",
            Self::RightTriangle {
                corner_up: true,
                left: true,
            } => "RT_TRIANGLE_CU_L",
            Self::RightTriangle {
                corner_up: true,
                left: false,
            } => "RT_TRIANGLE_CU_R",
            Self::RightTriangle {
                corner_up: false,
                left: true,
            } => "RT_TRIANGLE_CD_L",
            Self::RightTriangle {
                corner_up: false,
                left: false,
            } => "RT_TRIANGLE_CD_R",
        }
    }

    pub fn is_rectangle(self) -> bool {
        matches!(self, Self::Rectangle)
    }
}

impl StampShapeSpec {
    pub fn new(shape: StampShape) -> Self {
        Self {
            shape,
            apex_mm: 0.0,
        }
    }

    pub fn with_apex(shape: StampShape, apex_mm: f64) -> Self {
        Self {
            shape,
            apex_mm: if apex_mm.is_finite() && apex_mm > 0.0 {
                apex_mm
            } else {
                0.0
            },
        }
    }

    pub fn is_rectangle(self) -> bool {
        self.shape.is_rectangle()
    }

    /// Computes ordered counter-clockwise polygon vertices `(x_mm, y_mm)` fitted
    /// snugly inside `bounds` (in PDF coordinates where `y` increases upward).
    pub fn outline_points(self, bounds: Bounds) -> Vec<(f64, f64)> {
        let l = bounds.left;
        let r = bounds.right;
        let b = bounds.bottom;
        let t = bounds.top;
        let w = (r - l).max(0.0);
        let h = (t - b).max(0.0);
        let cx = (l + r) / 2.0;
        let cy = (b + t) / 2.0;

        match self.shape {
            StampShape::Rectangle => vec![(l, b), (r, b), (r, t), (l, t)],
            StampShape::RoundedRect => {
                let rad = (w.min(h) * 0.14).clamp(0.5, w.min(h) * 0.45);
                const ARC_STEPS: usize = 8;
                let mut pts = Vec::with_capacity((ARC_STEPS + 1) * 4);
                let corners = [
                    (r - rad, b + rad, -PI / 2.0, 0.0),
                    (r - rad, t - rad, 0.0, PI / 2.0),
                    (l + rad, t - rad, PI / 2.0, PI),
                    (l + rad, b + rad, PI, 1.5 * PI),
                ];
                for (ccx, ccy, a0, a1) in corners {
                    for step in 0..=ARC_STEPS {
                        let a = a0 + (a1 - a0) * (step as f64 / ARC_STEPS as f64);
                        pts.push((ccx + rad * a.cos(), ccy + rad * a.sin()));
                    }
                }
                pts
            }
            StampShape::HexagonFlat => {
                // Flat top & bottom edges (quarter-width chamfer on left/right).
                let dx = w * 0.25;
                vec![
                    (l, cy),
                    (l + dx, b),
                    (r - dx, b),
                    (r, cy),
                    (r - dx, t),
                    (l + dx, t),
                ]
            }
            StampShape::HexagonPointy => {
                // Pointed top & bottom vertices, vertical left & right sides.
                let dy = h * 0.25;
                vec![
                    (cx, b),
                    (r, b + dy),
                    (r, t - dy),
                    (cx, t),
                    (l, t - dy),
                    (l, b + dy),
                ]
            }
            StampShape::Diamond => vec![(cx, b), (r, cy), (cx, t), (l, cy)],
            StampShape::Trapezoid => {
                let dx = w * 0.18;
                vec![(l, b), (r, b), (r - dx, t), (l + dx, t)]
            }
            StampShape::TrapezoidInv => {
                let dx = w * 0.18;
                vec![(l + dx, b), (r - dx, b), (r, t), (l, t)]
            }
            StampShape::ParallelogramRight => {
                let dx = w * 0.18;
                vec![(l, b), (r - dx, b), (r, t), (l + dx, t)]
            }
            StampShape::ParallelogramLeft => {
                let dx = w * 0.18;
                vec![(l + dx, b), (r, b), (r - dx, t), (l, t)]
            }
            StampShape::TriangleUp => {
                let half_apex = (self.apex_mm / 2.0).clamp(0.0, w * 0.45);
                if half_apex > 0.05 {
                    vec![(l, b), (r, b), (cx + half_apex, t), (cx - half_apex, t)]
                } else {
                    vec![(l, b), (r, b), (cx, t)]
                }
            }
            StampShape::TriangleDown => {
                let half_apex = (self.apex_mm / 2.0).clamp(0.0, w * 0.45);
                if half_apex > 0.05 {
                    vec![(cx - half_apex, b), (cx + half_apex, b), (r, t), (l, t)]
                } else {
                    vec![(cx, b), (r, t), (l, t)]
                }
            }
            StampShape::RightTriangle { corner_up, left } => match (corner_up, left) {
                (true, true) => vec![(l, b), (r, b), (l, t)],
                (true, false) => vec![(l, b), (r, b), (r, t)],
                (false, true) => vec![(l, b), (r, t), (l, t)],
                (false, false) => vec![(r, b), (r, t), (l, t)],
            },
            StampShape::PentagonPointy => normalized_regular_polygon(5, PI / 2.0, bounds),
            StampShape::PentagonFlat => normalized_regular_polygon(5, -PI / 2.0, bounds),
            StampShape::OctagonFlat => {
                let cut_x = w / (2.0 + std::f64::consts::SQRT_2);
                let cut_y = h / (2.0 + std::f64::consts::SQRT_2);
                vec![
                    (l + cut_x, b),
                    (r - cut_x, b),
                    (r, b + cut_y),
                    (r, t - cut_y),
                    (r - cut_x, t),
                    (l + cut_x, t),
                    (l, t - cut_y),
                    (l, b + cut_y),
                ]
            }
            StampShape::OctagonPointy => normalized_regular_polygon(8, PI / 2.0, bounds),
            StampShape::Oval => {
                const SEGMENTS: usize = 64;
                let rx = w / 2.0;
                let ry = h / 2.0;
                (0..SEGMENTS)
                    .map(|i| {
                        let theta = 2.0 * PI * (i as f64) / (SEGMENTS as f64);
                        (cx + rx * theta.cos(), cy + ry * theta.sin())
                    })
                    .collect()
            }
            StampShape::Arch => {
                // Flat base, straight vertical lower sides, smooth elliptical dome top.
                const ARC_STEPS: usize = 32;
                let rx = w / 2.0;
                let ry = (h * 0.42).min(rx);
                let spring_y = t - ry;
                let mut pts = Vec::with_capacity(ARC_STEPS + 3);
                pts.push((l, b));
                pts.push((r, b));
                for step in 0..=ARC_STEPS {
                    let theta = PI * (step as f64 / ARC_STEPS as f64);
                    pts.push((cx + rx * theta.cos(), spring_y + ry * theta.sin()));
                }
                pts
            }
            StampShape::Shield => {
                // Classic heraldic shield: flat top, straight upper third, smooth convex curve to bottom point.
                const CURVE_STEPS: usize = 12;
                let shoulder_y = b + h * 0.52;
                let mut pts = Vec::with_capacity(CURVE_STEPS * 2 + 3);
                // Bottom point -> right curve -> right top -> left top -> left curve
                for step in 0..=CURVE_STEPS {
                    let u = step as f64 / CURVE_STEPS as f64;
                    let x = cx + (w / 2.0) * (1.0 - (1.0 - u) * (1.0 - u));
                    let y = b + (shoulder_y - b) * (u * u * 0.35 + u * 0.65);
                    pts.push((x, y));
                }
                pts.push((r, t));
                pts.push((l, t));
                for step in 0..=CURVE_STEPS {
                    let u = 1.0 - (step as f64 / CURVE_STEPS as f64);
                    let x = cx - (w / 2.0) * (1.0 - (1.0 - u) * (1.0 - u));
                    let y = b + (shoulder_y - b) * (u * u * 0.35 + u * 0.65);
                    if step < CURVE_STEPS {
                        pts.push((x, y));
                    }
                }
                pts
            }
            StampShape::Heart => {
                // Classic parametric heart normalized smoothly into bounds.
                const SEGMENTS: usize = 72;
                let raw: Vec<(f64, f64)> = (0..SEGMENTS)
                    .map(|i| {
                        let a = 2.0 * PI * (i as f64) / (SEGMENTS as f64);
                        let x = 16.0 * a.sin().powi(3);
                        let y = 13.0 * a.cos()
                            - 5.0 * (2.0 * a).cos()
                            - 2.0 * (3.0 * a).cos()
                            - (4.0 * a).cos();
                        (x, y)
                    })
                    .collect();
                normalize_points_to_bounds(raw, bounds)
            }
        }
    }

    /// Computes a concentric inward-offset outline at uniform perpendicular distance
    /// `inset_mm` from every edge (used for shaped inner borders and image clipping).
    /// Returns `None` if `inset_mm` collapses the shape.
    pub fn inset_outline_points(self, bounds: Bounds, inset_mm: f64) -> Option<Vec<(f64, f64)>> {
        if !inset_mm.is_finite() || inset_mm < 0.0 {
            return None;
        }
        if inset_mm == 0.0 {
            return Some(self.outline_points(bounds));
        }
        if matches!(
            self.shape,
            StampShape::Oval
                | StampShape::Rectangle
                | StampShape::RoundedRect
                | StampShape::Arch
                | StampShape::Shield
                | StampShape::Heart
        ) {
            let inner = bounds.inset(inset_mm, inset_mm).ok()?;
            return Some(self.outline_points(inner));
        }
        let outer = self.outline_points(bounds);
        inset_convex_ccw_polygon(&outer, inset_mm)
    }
}

fn normalize_points_to_bounds(raw: Vec<(f64, f64)>, bounds: Bounds) -> Vec<(f64, f64)> {
    let min_x = raw.iter().map(|p| p.0).fold(f64::INFINITY, f64::min);
    let max_x = raw.iter().map(|p| p.0).fold(f64::NEG_INFINITY, f64::max);
    let min_y = raw.iter().map(|p| p.1).fold(f64::INFINITY, f64::min);
    let max_y = raw.iter().map(|p| p.1).fold(f64::NEG_INFINITY, f64::max);
    let span_x = (max_x - min_x).max(1e-9);
    let span_y = (max_y - min_y).max(1e-9);
    let w = bounds.right - bounds.left;
    let h = bounds.top - bounds.bottom;
    raw.into_iter()
        .map(|(x, y)| {
            let nx = bounds.left + ((x - min_x) / span_x) * w;
            let ny = bounds.bottom + ((y - min_y) / span_y) * h;
            (nx, ny)
        })
        .collect()
}

/// Generates a regular `sides`-gon starting at `start_angle_rad` and scales it
/// linearly so its axis-aligned bounding box matches `bounds` exactly.
fn normalized_regular_polygon(
    sides: usize,
    start_angle_rad: f64,
    bounds: Bounds,
) -> Vec<(f64, f64)> {
    let raw: Vec<(f64, f64)> = (0..sides)
        .map(|i| {
            let angle = start_angle_rad + 2.0 * PI * (i as f64) / (sides as f64);
            (angle.cos(), angle.sin())
        })
        .collect();
    normalize_points_to_bounds(raw, bounds)
}

/// Shifts every edge of a counter-clockwise convex polygon inward by `inset_mm`
/// and intersects adjacent shifted edge lines.
fn inset_convex_ccw_polygon(pts: &[(f64, f64)], inset_mm: f64) -> Option<Vec<(f64, f64)>> {
    let n = pts.len();
    if n < 3 {
        return None;
    }
    let mut area2 = 0.0;
    for i in 0..n {
        let (x1, y1) = pts[i];
        let (x2, y2) = pts[(i + 1) % n];
        area2 += x1 * y2 - x2 * y1;
    }
    let sign = if area2 >= 0.0 { 1.0 } else { -1.0 };

    let mut lines: Vec<((f64, f64), (f64, f64))> = Vec::with_capacity(n);
    for i in 0..n {
        let (x1, y1) = pts[i];
        let (x2, y2) = pts[(i + 1) % n];
        let dx = x2 - x1;
        let dy = y2 - y1;
        let len = (dx * dx + dy * dy).sqrt();
        if len < 1e-9 {
            return None;
        }
        let nx = sign * (-dy / len);
        let ny = sign * (dx / len);
        lines.push(((x1 + nx * inset_mm, y1 + ny * inset_mm), (dx, dy)));
    }

    let mut result = Vec::with_capacity(n);
    for i in 0..n {
        let (p1, d1) = lines[(i + n - 1) % n];
        let (p2, d2) = lines[i];
        let cross = d1.0 * d2.1 - d1.1 * d2.0;
        if cross.abs() < 1e-9 {
            return None;
        }
        let t = ((p2.0 - p1.0) * d2.1 - (p2.1 - p1.1) * d2.0) / cross;
        let ix = p1.0 + t * d1.0;
        let iy = p1.1 + t * d1.1;
        if !ix.is_finite() || !iy.is_finite() {
            return None;
        }
        result.push((ix, iy));
    }

    let mut new_area2 = 0.0;
    for i in 0..n {
        let (x1, y1) = result[i];
        let (x2, y2) = result[(i + 1) % n];
        new_area2 += x1 * y2 - x2 * y1;
    }
    if new_area2 * area2 <= 0.0 || new_area2.abs() < 1e-6 {
        return None;
    }
    for i in 0..n {
        let odx = pts[(i + 1) % n].0 - pts[i].0;
        let ody = pts[(i + 1) % n].1 - pts[i].1;
        let ndx = result[(i + 1) % n].0 - result[i].0;
        let ndy = result[(i + 1) % n].1 - result[i].1;
        if odx * ndx + ody * ndy <= 0.0 {
            return None;
        }
    }
    Some(result)
}

#[cfg(test)]
#[path = "stamp_shape_tests.rs"]
mod tests;
