//! Add polygon: basic and contour drawing.
//!
//! Basic mode draws one ring and places it filled. Contour mode draws the outer
//! ring first and then holes inside it: a ring closes when its first point is
//! clicked again, and the right button places what has been closed so far.
//! Both land as one region object with its holes, in one commit.

use crate::*;

/// Which drawing flow the tool follows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum PolygonMode {
    /// One ring, placed when it closes.
    #[default]
    Basic,
    /// An outer ring and any number of holes.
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
}

/// The polygon tool's state: its layer, its mode and the rings being drawn.
#[derive(Default)]
pub(crate) struct PolygonUi {
    /// Layer the region lands on.
    pub(crate) layer: Option<usize>,
    /// Basic or contour.
    pub(crate) mode: PolygonMode,
    /// The ring being drawn, in world millimetres.
    pub(crate) points: Vec<[f32; 2]>,
    /// The closed outer ring of a contour.
    pub(crate) outer: Option<Vec<[f32; 2]>>,
    /// Closed holes of a contour.
    pub(crate) holes: Vec<Vec<[f32; 2]>>,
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
        let layer = self
            .selection
            .map(|hit| hit.layer)
            .or(self.active_layer)
            .filter(|index| *index < self.board.layers.len());
        let Some(layer) = layer else {
            self.saved = Some(self.localizer.tr("polygon-needs-layer"));
            return;
        };
        self.polygon = PolygonUi {
            layer: Some(layer),
            mode,
            ..PolygonUi::default()
        };
        self.tool_mode = ToolMode::Select;
        self.saved = Some(self.polygon_status());
        self.refresh_overlay();
    }

    /// Leaves the tool without placing anything.
    pub(crate) fn leave_polygon(&mut self) {
        if self.polygon.layer.is_none() {
            return;
        }
        self.polygon = PolygonUi::default();
        self.refresh_overlay();
    }

    /// Whether the tool is armed.
    pub(crate) fn polygon_armed(&self) -> bool {
        self.polygon.layer.is_some()
    }

    /// A left click: adds a vertex or closes the ring.
    pub(crate) fn polygon_click(&mut self, world: [f32; 2], tolerance: f32) {
        if self.polygon.points.len() >= 3
            && let Some(first) = self.polygon.points.first()
            && closes_ring(*first, world, tolerance)
        {
            self.close_ring();
            return;
        }
        self.polygon.points.push(world);
        self.saved = Some(self.polygon_status());
        self.refresh_overlay();
    }

    /// Closes the ring being drawn; places it in basic mode.
    fn close_ring(&mut self) {
        if self.polygon.points.len() < 3 {
            self.saved = Some(self.localizer.tr("polygon-needs-three"));
            return;
        }
        let ring = std::mem::take(&mut self.polygon.points);
        if self.polygon.mode == PolygonMode::Basic || self.polygon.outer.is_none() {
            self.polygon.outer = Some(ring);
        } else {
            self.polygon.holes.push(ring);
        }
        if self.polygon.mode == PolygonMode::Basic {
            self.place_polygon();
            return;
        }
        self.saved = Some(self.polygon_status());
        self.refresh_overlay();
    }

    /// The right button: places what has been closed so far.
    pub(crate) fn finish_polygon(&mut self) {
        if self.polygon.points.len() >= 3 {
            let ring = std::mem::take(&mut self.polygon.points);
            if self.polygon.mode == PolygonMode::Basic || self.polygon.outer.is_none() {
                self.polygon.outer = Some(ring);
            } else {
                self.polygon.holes.push(ring);
            }
        }
        if self.polygon.outer.is_some() {
            self.place_polygon();
        } else {
            self.saved = Some(self.localizer.tr("polygon-needs-three"));
        }
    }

    /// Turns the rings into one filled region with holes.
    fn place_polygon(&mut self) {
        let (Some(layer), Some(outer)) = (self.polygon.layer, self.polygon.outer.take()) else {
            return;
        };
        let holes = std::mem::take(&mut self.polygon.holes);
        let shape = (
            ring_nm(&outer),
            holes.iter().map(|hole| ring_nm(hole)).collect(),
        );
        match etcharion_ops::add_regions(
            &mut self.board,
            &mut self.history,
            layer,
            &[shape],
            "add polygon",
        ) {
            Ok(count) => {
                self.polygon = PolygonUi::default();
                self.rebuild();
                self.saved = Some(format!(
                    "{count} · {}",
                    self.localizer.tr("status-polygon-placed")
                ));
            }
            Err(error) => self.saved = Some(format!("add polygon: {error}")),
        }
    }

    /// The lines of the rings being drawn, including the rubber segment to the
    /// cursor.
    pub(crate) fn polygon_preview(&self, lines: &mut Vec<([f32; 2], [f32; 2])>) {
        if !self.polygon_armed() {
            return;
        }
        let mut rings = Vec::new();
        if let Some(outer) = &self.polygon.outer {
            rings.push((outer.clone(), true));
            for hole in &self.polygon.holes {
                rings.push((hole.clone(), true));
            }
        }
        if !self.polygon.points.is_empty() {
            let mut open = self.polygon.points.clone();
            if let Some(cursor) = self.cursor.world {
                open.push(cursor);
            }
            rings.push((open, false));
        }
        for (ring, closed) in rings {
            for pair in ring.windows(2) {
                lines.push((pair[0], pair[1]));
            }
            if closed && let (Some(first), Some(last)) = (ring.first(), ring.last()) {
                lines.push((*last, *first));
            }
        }
    }

    /// One line for the status panel.
    pub(crate) fn polygon_status(&self) -> String {
        let layer = self
            .polygon
            .layer
            .and_then(|index| self.board.layers.get(index))
            .map_or_else(String::new, |row| row.name.clone());
        let step = if self.polygon.outer.is_some() {
            self.localizer.tr("polygon-place")
        } else {
            self.localizer.tr("polygon-close")
        };
        format!(
            "{} · {} «{layer}» · {}",
            self.localizer.tr(self.polygon.mode.key()),
            self.localizer.tr("polygon-points"),
            step
        )
    }
}

/// A ring in world millimetres as model points in nanometres.
fn ring_nm(ring: &[[f32; 2]]) -> Vec<Point> {
    ring.iter()
        .map(|[x, y]| {
            Point::new(
                Nm::new((f64::from(*x) * 1e6).round() as i64),
                Nm::new((f64::from(*y) * 1e6).round() as i64),
            )
        })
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
