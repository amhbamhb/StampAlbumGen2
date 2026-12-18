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
        style: InnerBorderStyle,
        colour: NamedColour,
    ) -> Self {
        Self {
            thickness_mm,
            style,
            colour,
            segments: [(0.0, 0.0, 0.0, 0.0); 4],
            closed_polygon: Some(points),
            state: BorderStyleState::new(style),
            corners: [[(0.0, 0.0); 3]; 4],
        }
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
                self.state.style,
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
