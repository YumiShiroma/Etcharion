//! Add polygon: a filled ring (basic) or an unfilled frame (contour).
//!
//! Both modes collect points the same way — a click adds a vertex, a click on
//! the first point or the right button closes the shape — and differ in what
//! they place: basic fills the ring as a region, contour strokes it as a closed
//! polygon with the width chosen in the menu before drawing.

use crate::*;

/// Which drawing flow the tool follows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum PolygonMode {
    /// A filled ring.
    #[default]
    Basic,
    /// An unfilled frame: a closed trace along the points.
    Contour,
}

impl PolygonMode {
    /// Translation key for the status line and the menu.
    pub(crate) fn key(self) -> &'static str {
        match self {
            Self::Basic => "polygon-basic",
            Self::Contour => "polygon-contour",
        }
    }

    /// Translation key for the strip's short chip.
    pub(crate) fn chip_key(self) -> &'static str {
        match self {
            Self::Basic => "strip-polygon-basic",
            Self::Contour => "strip-polygon-contour",
        }
    }
}

/// The polygon tool's state: its layer, its mode and the ring being drawn.
pub(crate) struct PolygonUi {
    /// Layer the shape lands on.
    pub(crate) layer: Option<usize>,
    /// Basic or contour.
    pub(crate) mode: PolygonMode,
    /// The ring being drawn, in world millimetres.
    pub(crate) points: Vec<[f32; 2]>,
    /// Stroke width of a contour frame, millimetres. Chosen before drawing and
    /// remembered between runs.
    pub(crate) width_mm: f32,
    /// The aperture the width came from, when it came from one.
    pub(crate) aperture: Option<u32>,
}

impl PolygonUi {
    /// Adds a vertex, or reports that the click closed the ring.
    pub(crate) fn click(&mut self, world: [f32; 2], tolerance: f32) -> bool {
        if self.layer.is_none() {
            return false;
        }
        if self.points.len() >= 3
            && let Some(first) = self.points.first()
            && closes_ring(*first, world, tolerance)
        {
            return true;
        }
        self.points.push(world);
        false
    }
}

impl Default for PolygonUi {
    fn default() -> Self {
        Self {
            layer: None,
            mode: PolygonMode::default(),
            points: Vec::new(),
            width_mm: 0.2,
            aperture: None,
        }
    }
}

/// Whether a click closes the ring: it lands on the first point.
pub(crate) fn closes_ring(first: [f32; 2], point: [f32; 2], tolerance: f32) -> bool {
    let dx = point[0] - first[0];
    let dy = point[1] - first[1];
    (dx * dx + dy * dy).sqrt() <= tolerance
}

impl Shell {
    /// Arms the tool on the selection's layer, or the active one.
    pub(crate) fn arm_polygon(&mut self, mode: PolygonMode) {
        if self.panel_read_only() {
            return;
        }
        let key = crate::tool_strip::StripTool::Polygon(mode).key();
        let Some(armed) = crate::draw::arm(
            &self.board,
            self.selection.map(|hit| hit.layer),
            self.active_layer,
            false,
            key,
            &self.layout,
            self.ui.polygon.width_mm,
        ) else {
            self.saved = Some(self.localizer.tr("polygon-needs-layer"));
            return;
        };
        if self.refuse_locked(armed.layer) {
            return;
        }
        // A polygon must not inherit another draw tool's clicks, and a command
        // waiting for objects must not take its right button.
        self.disarm_all();
        self.ui.polygon = PolygonUi {
            layer: Some(armed.layer),
            mode,
            points: Vec::new(),
            width_mm: armed.width_mm,
            aperture: armed.aperture,
        };
        self.saved = Some(self.polygon_status());
        self.refresh_overlay();
    }

    /// Leaves the tool without placing anything.
    pub(crate) fn leave_polygon(&mut self) {
        if self.ui.polygon.layer.is_none() {
            return;
        }
        let width_mm = self.ui.polygon.width_mm;
        self.ui.polygon = PolygonUi {
            width_mm,
            ..PolygonUi::default()
        };
        self.refresh_overlay();
    }

    /// Whether the tool is armed.
    pub(crate) fn polygon_armed(&self) -> bool {
        self.ui.polygon.layer.is_some()
    }

    /// A left click: adds a vertex or closes the shape.
    pub(crate) fn polygon_click(&mut self, world: [f32; 2], tolerance: f32) {
        if self.ui.polygon.click(world, tolerance) {
            self.place_polygon();
            return;
        }
        self.saved = Some(self.polygon_status());
        self.refresh_overlay();
    }

    /// The right button: closes and places the shape.
    pub(crate) fn finish_polygon(&mut self) {
        if self.ui.polygon.points.len() < 3 {
            self.saved = Some(self.localizer.tr("polygon-needs-three"));
            return;
        }
        self.place_polygon();
    }

    /// Turns the ring into a filled region or a closed frame.
    fn place_polygon(&mut self) {
        if self.panel_read_only() {
            return;
        }
        let Some(layer) = self.ui.polygon.layer else {
            return;
        };
        if self.refuse_locked(layer) {
            return;
        }
        let ring = self.ui.polygon.points.clone();
        let mode = self.ui.polygon.mode;
        let width_mm = self.ui.polygon.width_mm;
        let aperture = self.ui.polygon.aperture;
        let result = crate::draw::commit_polygon(
            &mut self.board,
            &mut self.history,
            layer,
            mode,
            &ring,
            width_mm,
            aperture,
        );
        match result {
            Ok(count) => {
                self.ui.polygon = PolygonUi::default();
                self.rebuild();
                self.saved = Some(format!(
                    "{count} · {}",
                    self.localizer.tr("status-polygon-placed")
                ));
            }
            Err(error) => self.saved = Some(format!("add polygon: {error}")),
        }
    }

    /// The ring being drawn, including the rubber segment to the cursor.
    pub(crate) fn polygon_preview(&self, lines: &mut Vec<([f32; 2], [f32; 2])>) {
        if !self.polygon_armed() || self.ui.polygon.points.is_empty() {
            return;
        }
        let mut ring = self.ui.polygon.points.clone();
        if let Some(cursor) = self.cursor.world {
            ring.push(cursor);
        }
        for pair in ring.windows(2) {
            lines.push((pair[0], pair[1]));
        }
    }

    /// One line for the status panel.
    pub(crate) fn polygon_status(&self) -> String {
        let layer = self
            .ui
            .polygon
            .layer
            .and_then(|index| self.board.layers.get(index))
            .map_or_else(String::new, |row| row.name.clone());
        let width = if self.ui.polygon.mode == PolygonMode::Contour {
            format!(" · {:.2} mm", self.ui.polygon.width_mm)
        } else {
            String::new()
        };
        format!(
            "{} · {} «{layer}»{width} · {}",
            self.localizer.tr(self.ui.polygon.mode.key()),
            self.localizer.tr("polygon-points"),
            self.localizer.tr("polygon-close")
        )
    }
}

/// A ring in world millimetres as model points in nanometres.
#[cfg(test)]
fn ring_nm(ring: &[[f32; 2]]) -> Vec<Point> {
    ring.iter()
        .map(|[x, y]| Point::new(Nm::from_mm(f64::from(*x)), Nm::from_mm(f64::from(*y))))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_click_on_the_first_point_closes_the_ring() {
        assert!(closes_ring([1.0, 1.0], [1.1, 1.05], 0.25));
        assert!(!closes_ring([1.0, 1.0], [2.0, 1.0], 0.25));
    }

    #[test]
    fn a_ring_becomes_nanometres() {
        let ring = ring_nm(&[[0.0, 0.0], [1.5, 0.0], [1.5, 2.0]]);
        assert_eq!(ring[1].x, Nm::new(1_500_000));
        assert_eq!(ring[2].y, Nm::new(2_000_000));
    }
}
