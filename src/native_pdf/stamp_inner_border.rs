use super::{
    Result, colour::NamedColour, document::Bounds, stamp_shape::StampShapeSpec, units::mm_to_points,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InnerBorderStyle {
    Solid,
    Dotted,
    Dashed,
    DotDash,
    Blank,
    Corner(u8),
}

impl InnerBorderStyle {
    pub fn parse(value: &str) -> Result<Self> {
        match value {
            "SOLID" => Ok(Self::Solid),
            "DOTTED" => Ok(Self::Dotted),
            "DASHED" => Ok(Self::Dashed),
            "DOT_DASH" => Ok(Self::DotDash),
            "BLANK" => Ok(Self::Blank),
            "CORNER" => Ok(Self::Corner(15)),
            _ => Err("Border style must be SOLID, DOTTED, DASHED, DOT_DASH, BLANK or CORNER; SIDES is a separate mask command".into()),
        }
    }

    pub fn dash_points(self) -> Vec<f64> {
        match self {
            Self::Dotted => vec![1.0],
            Self::Dashed => vec![3.0, 2.0, 3.0, 2.0],
            Self::DotDash => vec![3.0, 2.0, 1.0, 2.0],
            Self::Solid | Self::Blank | Self::Corner(_) => Vec::new(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BorderStyleState {
    pub style: InnerBorderStyle,
    sides: u8,
    // Preserve prior SOLID-only PDF streams; selector/dash modes use separate sides.
    segmented: bool,
}

impl BorderStyleState {
    pub fn new(style: InnerBorderStyle) -> Self {
        Self {
            style,
            sides: 15,
            segmented: false,
        }
    }

    pub fn apply(&mut self, arguments: &[&str]) -> Result<()> {
        let mode = *arguments.first().ok_or("Border style requires a mode")?;
        if matches!(mode, "CORNER" | "SIDES") {
            let names = if mode == "CORNER" {
                ["TL", "TR", "BL", "BR"]
            } else {
                ["L", "R", "T", "B"]
            };
            let mut mask = 0;
            for selector in &arguments[1..] {
                let index = names
                    .iter()
                    .position(|name| name == selector)
                    .ok_or_else(|| {
                        format!(
                            "Invalid {mode} selector {selector}; expected {}",
                            names.join("/")
                        )
                    })?;
                let bit = 1 << index;
                mask |= bit;
            }
            if mode == "SIDES" {
                self.sides = mask;
            } else {
                self.style = InnerBorderStyle::Corner(if arguments.len() == 1 { 15 } else { mask });
            }
            self.segmented = true;
        } else {
            if arguments.len() != 1 {
                return Err("Ordinary border styles do not accept selectors".into());
            }
            self.style = InnerBorderStyle::parse(mode)?;
            if !matches!(
                self.style,
                InnerBorderStyle::Solid | InnerBorderStyle::Blank
            ) {
                self.segmented = true;
            }
        }
        Ok(())
    }

    pub fn uses_legacy_rectangle(self) -> bool {
        self.style == InnerBorderStyle::Solid && self.sides == 15 && !self.segmented
    }

    pub fn outer_paths(
        self,
        bounds: Bounds,
        thickness_mm: f64,
        colour: NamedColour,
    ) -> Result<InnerBorderPaths> {
        if !thickness_mm.is_finite()
            || !mm_to_points(thickness_mm).is_finite()
            || thickness_mm < 0.0
        {
            return Err("Stamp border requires finite nonnegative thickness".into());
        }
        Ok(InnerBorderPaths::at(bounds, thickness_mm, self, colour))
    }
}

#[derive(Clone, Copy, Debug)]
pub struct StampInnerBorder {
    padding_mm: f64,
    thickness_mm: f64,
    pub colour: NamedColour,
    pub state: BorderStyleState,
}

#[derive(Clone, Debug)]
pub struct InnerBorderPaths {
    pub thickness_mm: f64,
    pub style: InnerBorderStyle,
    pub colour: NamedColour,
    pub segments: [(f64, f64, f64, f64); 4],
    pub closed_polygon: Option<Vec<(f64, f64)>>,
    state: BorderStyleState,
    corners: [[(f64, f64); 3]; 4],
}

impl InnerBorderPaths {
    pub fn for_closed_polygon(
        points: Vec<(f64, f64)>,
        thickness_mm: f64,
        state: BorderStyleState,
        colour: NamedColour,
    ) -> Self {
        Self {
            thickness_mm,
            style: state.style,
            colour,
            segments: [(0.0, 0.0, 0.0, 0.0); 4],
            closed_polygon: Some(points),
            state,
            corners: [[(0.0, 0.0); 3]; 4],
        }
    }

    /// Returns `true` when this border should be stroked as a single unbroken closed
    /// polygon path (all sides enabled, not `Blank`, and not `Corner` marks).
    pub fn uses_full_closed_polygon(&self) -> bool {
        self.closed_polygon.is_some()
            && self.state.sides == 0b1111
            && !matches!(
                self.style,
                InnerBorderStyle::Blank | InnerBorderStyle::Corner(_)
            )
    }

    fn at(bounds: Bounds, thickness_mm: f64, state: BorderStyleState, colour: NamedColour) -> Self {
        let half = thickness_mm / 2.0;
        let Bounds {
            left: l,
            right: r,
            top: t,
            bottom: b,
        } = bounds;
        // AlbumEasy's rectangular CORNER command has fixed 2 mm joined legs.
        let leg = 2.0;
        Self {
            thickness_mm,
            style: state.style,
            colour,
            closed_polygon: None,
            state,
            segments: [
                (l, b - half, l, t + half),
                (r, b - half, r, t + half),
                (l - half, t, r + half, t),
                (l - half, b, r + half, b),
            ],
            corners: [
                [(l, t - leg), (l, t), (l + leg, t)],
                [(r - leg, t), (r, t), (r, t - leg)],
                [(l, b + leg), (l, b), (l + leg, b)],
                [(r - leg, b), (r, b), (r, b + leg)],
            ],
        }
    }

    pub fn stroke_paths(&self) -> Vec<Vec<(f64, f64)>> {
        if let Some(poly) = &self.closed_polygon {
            return polygon_stroke_paths(poly, self.state);
        }
        match self.style {
            InnerBorderStyle::Blank => Vec::new(),
            InnerBorderStyle::Corner(mask) => self
                .corners
                .iter()
                .enumerate()
                .filter(|(index, _)| mask & (1 << index) != 0)
                .map(|(_, points)| points.to_vec())
                .collect(),
            _ => self
                .segments
                .iter()
                .enumerate()
                .filter(|(index, _)| self.state.sides & (1 << index) != 0)
                .map(|(_, &(x1, y1, x2, y2))| vec![(x1, y1), (x2, y2)])
                .collect(),
        }
    }
}

fn polygon_stroke_paths(poly: &[(f64, f64)], state: BorderStyleState) -> Vec<Vec<(f64, f64)>> {
    let n = poly.len();
    if n < 3 || matches!(state.style, InnerBorderStyle::Blank) {
        return Vec::new();
    }
    let min_x = poly.iter().map(|p| p.0).fold(f64::INFINITY, f64::min);
    let max_x = poly.iter().map(|p| p.0).fold(f64::NEG_INFINITY, f64::max);
    let min_y = poly.iter().map(|p| p.1).fold(f64::INFINITY, f64::min);
    let max_y = poly.iter().map(|p| p.1).fold(f64::NEG_INFINITY, f64::max);
    let cx = (min_x + max_x) / 2.0;
    let cy = (min_y + max_y) / 2.0;

    if let InnerBorderStyle::Corner(mask) = state.style {
        // Draw corner chevrons at real polygon vertices (skipping smooth curve intermediate samples).
        let mut out = Vec::new();
        let leg_cap = 2.5_f64;
        for i in 0..n {
            let prev = poly[(i + n - 1) % n];
            let curr = poly[i];
            let next = poly[(i + 1) % n];
            let v1 = (prev.0 - curr.0, prev.1 - curr.1);
            let v2 = (next.0 - curr.0, next.1 - curr.1);
            let l1 = (v1.0 * v1.0 + v1.1 * v1.1).sqrt();
            let l2 = (v2.0 * v2.0 + v2.1 * v2.1).sqrt();
            if l1 < 1e-6 || l2 < 1e-6 {
                continue;
            }
            let cos_angle = ((v1.0 * v2.0 + v1.1 * v2.1) / (l1 * l2)).clamp(-1.0, 1.0);
            // Smooth curves have cos_angle near -1 (nearly 180°); real corners turn >= ~18°.
            if n > 12 && cos_angle < -0.95 {
                continue;
            }
            let is_top = curr.1 >= cy;
            let is_right = curr.0 >= cx;
            let quad_bit = match (is_top, is_right) {
                (true, false) => 1 << 0,  // C1 / top-left
                (true, true) => 1 << 1,   // C2 / top-right
                (false, false) => 1 << 2, // C3 / bottom-left
                (false, true) => 1 << 3,  // C4 / bottom-right
            };
            if mask != 0b1111 && (mask & quad_bit) == 0 {
                continue;
            }
            let d1 = (l1 * 0.28).min(leg_cap);
            let d2 = (l2 * 0.28).min(leg_cap);
            let p1 = (curr.0 + v1.0 / l1 * d1, curr.1 + v1.1 / l1 * d1);
            let p2 = (curr.0 + v2.0 / l2 * d2, curr.1 + v2.1 / l2 * d2);
            out.push(vec![p1, curr, p2]);
        }
        if out.is_empty() {
            // Smooth curve with no sharp vertices (e.g. Oval): place 4 diagonal corner arcs.
            let step = (n / 4).max(1);
            for (q_idx, start) in [n * 3 / 8, n / 8, n * 5 / 8, n * 7 / 8]
                .into_iter()
                .enumerate()
            {
                if mask & (1 << q_idx) == 0 {
                    continue;
                }
                let span = (step / 4).max(1);
                let mut arc = Vec::with_capacity(span * 2 + 1);
                for offset in 0..=(span * 2) {
                    let idx = (start + n - span + offset) % n;
                    arc.push(poly[idx]);
                }
                out.push(arc);
            }
        }
        return out;
    }

    if state.sides == 0b1111 {
        let mut closed = poly.to_vec();
        closed.push(poly[0]);
        return vec![closed];
    }

    // Filter edges by outward normal orientation matching `state.sides` bits:
    // bit 0 = left, bit 1 = right, bit 2 = top, bit 3 = bottom.
    let mut area2 = 0.0;
    for i in 0..n {
        area2 += poly[i].0 * poly[(i + 1) % n].1 - poly[(i + 1) % n].0 * poly[i].1;
    }
    let sign = if area2 >= 0.0 { 1.0 } else { -1.0 };
    let mut out = Vec::new();
    for i in 0..n {
        let a = poly[i];
        let b = poly[(i + 1) % n];
        let dx = b.0 - a.0;
        let dy = b.1 - a.1;
        let len = (dx * dx + dy * dy).sqrt();
        if len < 1e-6 {
            continue;
        }
        // Outward normal for CCW polygon (sign=+1) is (dy/len, -dx/len).
        let nx = sign * (dy / len);
        let ny = sign * (-dx / len);
        let mut edge_mask = 0u8;
        if nx < -0.25 {
            edge_mask |= 1 << 0; // left
        }
        if nx > 0.25 {
            edge_mask |= 1 << 1; // right
        }
        if ny > 0.25 {
            edge_mask |= 1 << 2; // top
        }
        if ny < -0.25 {
            edge_mask |= 1 << 3; // bottom
        }
        if (state.sides & edge_mask) != 0 {
            out.push(vec![a, b]);
        }
    }
    out
}

impl StampInnerBorder {
    pub fn new(
        padding_mm: f64,
        thickness_mm: f64,
        style: InnerBorderStyle,
        colour: NamedColour,
    ) -> Result<Self> {
        if [padding_mm, thickness_mm]
            .iter()
            .any(|value| !value.is_finite() || !mm_to_points(*value).is_finite() || *value < 0.0)
        {
            return Err("STAMP_INNER_BORDER requires nonnegative finite padding and thickness; (0 0) cancels".into());
        }
        Ok(Self {
            padding_mm,
            thickness_mm,
            colour,
            state: BorderStyleState::new(style),
        })
    }

    /// Distance from the outer border centreline to the inner edge of the inner
    /// border stroke, when an active visible inner border is drawn.
    pub fn inner_edge_inset_mm(self, outer_thickness_mm: f64) -> Option<f64> {
        if (self.thickness_mm == 0.0 && self.padding_mm == 0.0)
            || matches!(self.state.style, InnerBorderStyle::Blank)
        {
            return None;
        }
        if !outer_thickness_mm.is_finite() || outer_thickness_mm < 0.0 {
            return None;
        }
        Some(self.padding_mm + outer_thickness_mm / 2.0 + self.thickness_mm)
    }

    pub fn layout(
        self,
        bounds: Bounds,
        outer_thickness_mm: f64,
    ) -> Result<Option<InnerBorderPaths>> {
        self.layout_shaped(bounds, outer_thickness_mm, StampShapeSpec::default())
    }

    pub fn layout_shaped(
        self,
        bounds: Bounds,
        outer_thickness_mm: f64,
        shape: StampShapeSpec,
    ) -> Result<Option<InnerBorderPaths>> {
        if self.thickness_mm == 0.0 && self.padding_mm == 0.0 {
            return Ok(None);
        }
        if !outer_thickness_mm.is_finite() || outer_thickness_mm < 0.0 {
            return Err("Inner border requires finite nonnegative outer thickness".into());
        }
        // AlbumEasy measures the gap between stroke edges, not their centrelines.
        let inset = self.padding_mm + (outer_thickness_mm + self.thickness_mm) / 2.0;
        if matches!(self.state.style, InnerBorderStyle::Blank) {
            return Ok(None);
        }
        if !shape.is_rectangle() {
            let points = shape
                .inset_outline_points(bounds, inset)
                .ok_or("Inner border exceeds shaped stamp frame")?;
            return Ok(Some(InnerBorderPaths::for_closed_polygon(
                points,
                self.thickness_mm,
                self.state,
                self.colour,
            )));
        }
        let inner = bounds
            .inset(inset, inset)
            .map_err(|error| format!("Inner border exceeds stamp frame: {error}"))?;
        Ok(Some(InnerBorderPaths::at(
            inner,
            self.thickness_mm,
            self.state,
            self.colour,
        )))
    }
}
