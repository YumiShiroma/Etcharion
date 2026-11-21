//! Add circle, ellipse and arc: three round primitives drawn click by click.
//!
//! All three follow the tool-first order: arm the tool, click the points, then
//! confirm with the right button. The circle takes a centre and a point on the
//! rim, the ellipse a centre and a point on each axis, and the arc the start,
//! the end and a point on the curve. Esc cancels the whole gesture; a
//! right-click places only a complete one. The width is the aperture the closed
//! contour is stroked with, shared by all three and remembered between runs.

use crate::icons::Icon;
use crate::*;
use etcharion_model::{Point, circle_ring, ellipse_ring};

/// Which round primitive the armed tool draws.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum RoundKind {
    /// A closed circle.
    #[default]
    Circle,
    /// A closed axis-aligned ellipse.
    Ellipse,
    /// An open arc through three points.
    Arc,
}

impl RoundKind {
    /// How many clicks a complete gesture needs.
    pub(crate) const fn needed(self) -> usize {
        match self {
            Self::Circle => 2,
            Self::Ellipse | Self::Arc => 3,
        }
    }

    /// The menu and status name.
    pub(crate) const fn label_key(self) -> &'static str {
        match self {
            Self::Circle => "action-add-circle",
            Self::Ellipse => "action-add-ellipse",
            Self::Arc => "action-add-arc",
        }
    }

    /// What the next click does.
    pub(crate) const fn click_key(self) -> &'static str {
        match self {
            Self::Circle => "circle-click",
            Self::Ellipse => "ellipse-click",
            Self::Arc => "arc-click",
        }
    }

    /// The report after the shape lands.
    pub(crate) const fn placed_key(self) -> &'static str {
        match self {
            Self::Circle => "status-circle-placed",
            Self::Ellipse => "status-ellipse-placed",
            Self::Arc => "status-arc-placed",
        }
    }

    /// The menu picture: the closest existing icon for each shape.
    pub(crate) const fn icon(self) -> Icon {
        match self {
            Self::Circle => Icon::Aperture,
            Self::Ellipse => Icon::Polygon,
            Self::Arc => Icon::Draw,
        }
    }

    /// The sentence the menu shows on hover.
    pub(crate) const fn hint_key(self) -> &'static str {
        match self {
            Self::Circle => "circle-hint",
            Self::Ellipse => "ellipse-hint",
            Self::Arc => "arc-hint",
        }
    }
}

/// The armed round tool: its kind, its layer and the points picked so far.
pub(crate) struct RoundUi {
    /// Which primitive is being drawn.
    pub(crate) kind: RoundKind,
    /// Layer the shape lands on, when the tool is armed.
    pub(crate) layer: Option<usize>,
    /// The points clicked so far, in world millimetres.
    pub(crate) points: Vec<[f32; 2]>,
    /// Stroke width of the contour, millimetres. Chosen before drawing and
    /// remembered between runs.
    pub(crate) width_mm: f32,
    /// The aperture the width came from, when it came from one.
    pub(crate) aperture: Option<u32>,
}

impl Default for RoundUi {
    fn default() -> Self {
        Self {
            kind: RoundKind::default(),
            layer: None,
            points: Vec::new(),
            width_mm: 0.2,
            aperture: None,
        }
    }
}

impl Shell {
    /// Arms one of the round tools on the selection's layer, or the active one.
    pub(crate) fn arm_round(&mut self, kind: RoundKind) {
        let layer = self
            .selection
            .map(|hit| hit.layer)
            .or(self.active_layer)
            .filter(|index| *index < self.board.layers.len());
        let Some(layer) = layer else {
            self.saved = Some(self.localizer.tr("round-needs-layer"));
            return;
        };
        self.leave_polygon();
        let tool = crate::tool_strip::StripTool::from_round(kind);
        let width_mm = self
            .layout
            .tool_widths
            .get(tool.key())
            .copied()
            .unwrap_or(self.ui.round.width_mm);
        let aperture = self.layout.tool_apertures.get(tool.key()).copied();
        self.ui.round = RoundUi {
            kind,
            layer: Some(layer),
            points: Vec::new(),
            width_mm,
            aperture,
        };
        self.pending = None;
        self.tool_mode = ToolMode::Select;
        self.saved = Some(self.round_status());
        self.refresh_overlay();
    }

    /// Leaves the tool without placing anything; the width survives.
    pub(crate) fn leave_round(&mut self) {
        if self.ui.round.layer.is_none() {
            return;
        }
        let width_mm = self.ui.round.width_mm;
        self.ui.round = RoundUi {
            width_mm,
            ..RoundUi::default()
        };
        self.refresh_overlay();
    }

    /// Whether one of the round tools is armed.
    pub(crate) fn round_armed(&self) -> bool {
        self.ui.round.layer.is_some()
    }

    /// A left click: adds one point of the gesture.
    pub(crate) fn round_click(&mut self, world: [f32; 2]) {
        if self.ui.round.points.len() < self.ui.round.kind.needed() {
            self.ui.round.points.push(world);
        }
        self.saved = Some(self.round_status());
        self.refresh_overlay();
    }

    /// The right button: confirms a complete gesture, refuses an incomplete one.
    pub(crate) fn finish_round(&mut self) {
        if self.ui.round.points.len() < self.ui.round.kind.needed() {
            self.saved = Some(self.localizer.tr("round-incomplete"));
            return;
        }
        self.place_round();
    }

    /// Turns the picked points into one ops commit.
    fn place_round(&mut self) {
        if self.panel_read_only() {
            return;
        }
        let Some(layer) = self.ui.round.layer else {
            return;
        };
        let kind = self.ui.round.kind;
        let world = &self.ui.round.points;
        let width = Nm::from_mm(f64::from(self.ui.round.width_mm));
        let aperture = self.ui.round.aperture;
        let centre = mm(world[0]);
        let result = match kind {
            RoundKind::Circle => {
                let radius = distance_mm(world[0], world[1]);
                if radius <= 0.0 {
                    self.saved = Some(self.localizer.tr("round-degenerate"));
                    return;
                }
                etcharion_ops::add_circle(
                    &mut self.board,
                    &mut self.history,
                    layer,
                    centre,
                    Nm::from_mm(radius),
                    width,
                    aperture,
                )
            }
            RoundKind::Ellipse => {
                let radius_x = f64::from((world[1][0] - world[0][0]).abs());
                let radius_y = f64::from((world[2][1] - world[0][1]).abs());
                if radius_x <= 0.0 || radius_y <= 0.0 {
                    self.saved = Some(self.localizer.tr("round-degenerate"));
                    return;
                }
                etcharion_ops::add_ellipse(
                    &mut self.board,
                    &mut self.history,
                    layer,
                    centre,
                    Nm::from_mm(radius_x),
                    Nm::from_mm(radius_y),
                    width,
                    aperture,
                )
            }
            RoundKind::Arc => etcharion_ops::add_arc(
                &mut self.board,
                &mut self.history,
                layer,
                mm(world[0]),
                mm(world[1]),
                mm(world[2]),
                width,
                aperture,
            ),
        };
        match result {
            Ok(count) => {
                let width_mm = self.ui.round.width_mm;
                self.ui.round = RoundUi {
                    width_mm,
                    ..RoundUi::default()
                };
                self.rebuild();
                self.saved = Some(format!(
                    "{count} · {}",
                    self.localizer.tr(kind.placed_key())
                ));
            }
            Err(error) => {
                self.saved = Some(format!("{}: {error}", self.localizer.tr(kind.label_key())));
            }
        }
    }

    /// One line for the status panel: the tool, the layer, the width, the click
    /// it waits for, the count and the two ways out.
    pub(crate) fn round_status(&self) -> String {
        let kind = self.ui.round.kind;
        let layer = self
            .ui
            .round
            .layer
            .and_then(|index| self.board.layers.get(index))
            .map_or_else(String::new, |row| row.name.clone());
        let count = self.ui.round.points.len();
        let points = self.localizer.tr_args(
            "round-points",
            &[
                ("count", count.to_string()),
                ("need", kind.needed().to_string()),
            ],
        );
        format!(
            "{} · «{layer}» · {:.2} mm · {points} · {} · {} · {}",
            self.localizer.tr(kind.label_key()),
            self.ui.round.width_mm,
            self.localizer.tr(kind.click_key()),
            self.localizer.tr("status-confirm-right"),
            self.localizer.tr("status-cancel-esc")
        )
    }

    /// The shape that would be placed, including the rubber point to the cursor.
    pub(crate) fn round_preview(&self, lines: &mut Vec<([f32; 2], [f32; 2])>) {
        if !self.round_armed() || self.ui.round.points.is_empty() {
            return;
        }
        match self.ui.round.kind {
            RoundKind::Circle => self.preview_circle(lines),
            RoundKind::Ellipse => self.preview_ellipse(lines),
            RoundKind::Arc => self.preview_arc(lines),
        }
    }

    /// The circle from the centre to the next point, or the finished one.
    fn preview_circle(&self, lines: &mut Vec<([f32; 2], [f32; 2])>) {
        let centre = self.ui.round.points[0];
        let rim = self.ui.round.points.get(1).copied().or(self.cursor.world);
        let Some(rim) = rim else {
            return;
        };
        let radius = distance_mm(centre, rim);
        if radius <= 0.0 {
            return;
        }
        let ring = circle_ring(mm(centre), Nm::from_mm(radius));
        push_closed(&ring, lines);
        lines.push((centre, rim));
    }

    /// The ellipse from the centre, the x-axis point and the y-axis point.
    fn preview_ellipse(&self, lines: &mut Vec<([f32; 2], [f32; 2])>) {
        let centre = self.ui.round.points[0];
        let cursor = self.cursor.world;
        let first = self.ui.round.points.get(1).copied().or(cursor);
        let Some(first) = first else {
            return;
        };
        let second = self.ui.round.points.get(2).copied().or(cursor);
        let radius_x = f64::from((first[0] - centre[0]).abs());
        let radius_y = second.map_or(radius_x, |point| f64::from((point[1] - centre[1]).abs()));
        if radius_x <= 0.0 || radius_y <= 0.0 {
            return;
        }
        let ring = ellipse_ring(mm(centre), Nm::from_mm(radius_x), Nm::from_mm(radius_y));
        push_closed(&ring, lines);
        lines.push((centre, first));
        if let Some(second) = second {
            lines.push((centre, second));
        }
    }

    /// The arc from the start and the end through the third point.
    fn preview_arc(&self, lines: &mut Vec<([f32; 2], [f32; 2])>) {
        let start = self.ui.round.points[0];
        let Some(end) = self.ui.round.points.get(1).copied() else {
            if let Some(cursor) = self.cursor.world {
                lines.push((start, cursor));
            }
            return;
        };
        let through = self.ui.round.points.get(2).copied().or(self.cursor.world);
        let Some(through) = through else {
            lines.push((start, end));
            return;
        };
        match etcharion_model::arc_geometry::through(mm(start), mm(end), mm(through)) {
            Some((points, _)) => push_open(&points, lines),
            None => lines.push((start, end)),
        }
    }
}

/// The point in world millimetres as model nanometres.
fn mm(point: [f32; 2]) -> Point {
    Point::new(
        Nm::from_mm(f64::from(point[0])),
        Nm::from_mm(f64::from(point[1])),
    )
}

/// The distance between two world points, in millimetres.
fn distance_mm(a: [f32; 2], b: [f32; 2]) -> f64 {
    let dx = f64::from(b[0] - a[0]);
    let dy = f64::from(b[1] - a[1]);
    dx.hypot(dy)
}

/// Pushes a ring as line segments in millimetres, closing it.
fn push_closed(points: &[Point], lines: &mut Vec<([f32; 2], [f32; 2])>) {
    push_open(points, lines);
    if let (Some(first), Some(last)) = (points.first(), points.last()) {
        lines.push((world(*last), world(*first)));
    }
}

/// Pushes a point run as line segments in millimetres.
fn push_open(points: &[Point], lines: &mut Vec<([f32; 2], [f32; 2])>) {
    for pair in points.windows(2) {
        lines.push((world(pair[0]), world(pair[1])));
    }
}

/// A model point in world millimetres.
fn world(point: Point) -> [f32; 2] {
    [
        point.x.get() as f32 / 1_000_000.0,
        point.y.get() as f32 / 1_000_000.0,
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_circle_needs_a_centre_and_a_rim_point() {
        assert_eq!(RoundKind::Circle.needed(), 2);
        assert_eq!(RoundKind::Ellipse.needed(), 3);
        assert_eq!(RoundKind::Arc.needed(), 3);
    }

    #[test]
    fn the_round_trip_between_world_and_model_is_in_nanometres() {
        let point = mm([1.5, -2.25]);
        assert_eq!(point.x, Nm::new(1_500_000));
        assert_eq!(point.y, Nm::new(-2_250_000));
        assert_eq!(world(point), [1.5, -2.25]);
    }
}
