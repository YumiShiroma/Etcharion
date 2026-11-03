//! Drawing a trace click by click.
//!
//! The tool follows the same order as every command here: arm it, click the
//! points, confirm with the right button. The width is chosen before the first
//! click and remembered between runs; the layer is the active copper one, so
//! the DFM focus buttons decide where the trace lands.

use crate::*;
use etcharion_model::{Nm, Point};

/// The trace being drawn.
pub(crate) struct TraceUi {
    /// Layer the trace lands on, when the tool is armed.
    pub(crate) layer: Option<usize>,
    /// Points clicked so far, in world millimetres.
    pub(crate) points: Vec<[f32; 2]>,
    /// Stroke width in millimetres.
    pub(crate) width_mm: f32,
}

impl Default for TraceUi {
    fn default() -> Self {
        Self {
            layer: None,
            points: Vec::new(),
            width_mm: 0.25,
        }
    }
}

impl Shell {
    /// Arms the tool on the active or selected copper layer.
    pub(crate) fn arm_trace(&mut self) {
        let copper = |index: usize| {
            self.board
                .layers
                .get(index)
                .is_some_and(|layer| layer.kind() == LayerKind::Copper)
        };
        let layer = self
            .selection
            .map(|hit| hit.layer)
            .filter(|index| copper(*index))
            .or(self.active_layer.filter(|index| copper(*index)))
            .or_else(|| {
                self.board
                    .layers
                    .iter()
                    .position(|layer| layer.kind() == LayerKind::Copper)
            });
        let Some(layer) = layer else {
            self.saved = Some(self.localizer.tr("trace-needs-layer"));
            return;
        };
        self.pending = None;
        self.ui.trace.layer = Some(layer);
        self.ui.trace.points.clear();
        self.active_layer = Some(layer);
        self.tool_mode = ToolMode::Select;
        self.cancel_move();
        self.saved = Some(self.trace_status());
        self.refresh_overlay();
    }

    /// Leaves the tool; the width survives for the next trace.
    pub(crate) fn leave_trace(&mut self) {
        let width_mm = self.ui.trace.width_mm;
        self.ui.trace = TraceUi {
            width_mm,
            ..TraceUi::default()
        };
        self.refresh_overlay();
    }

    /// Whether the tool is armed.
    pub(crate) fn trace_armed(&self) -> bool {
        self.ui.trace.layer.is_some()
    }

    /// One click while the tool is armed.
    pub(crate) fn trace_gesture(&mut self, confirm: bool, world: [f32; 2]) {
        if confirm {
            self.finish_trace();
        } else {
            self.trace_click(world);
        }
    }

    /// A left click: one more vertex.
    pub(crate) fn trace_click(&mut self, world: [f32; 2]) {
        self.ui.trace.points.push(world);
        self.saved = Some(self.trace_status());
        self.refresh_overlay();
    }

    /// The right button or Enter: place the trace.
    pub(crate) fn finish_trace(&mut self) {
        let Some(layer) = self.ui.trace.layer else {
            return;
        };
        if self.ui.trace.points.len() < 2 {
            self.saved = Some(self.localizer.tr("trace-needs-two"));
            return;
        }
        let points = self
            .ui
            .trace
            .points
            .iter()
            .map(|world| {
                Point::new(
                    Nm::new((world[0] * 1_000_000.0) as i64),
                    Nm::new((world[1] * 1_000_000.0) as i64),
                )
            })
            .collect::<Vec<_>>();
        let width = Nm::new((self.ui.trace.width_mm as f64 * 1e6).round() as i64);
        match etcharion_ops::add_trace(&mut self.board, &mut self.history, layer, &points, width) {
            Ok(_) => {
                self.rebuild();
                self.saved = Some(self.localizer.tr("trace-added"));
                self.leave_trace();
            }
            Err(error) => self.saved = Some(error.to_string()),
        }
    }

    /// What the status line says while drawing.
    pub(crate) fn trace_status(&self) -> String {
        let layer = self
            .ui
            .trace
            .layer
            .and_then(|index| self.board.layers.get(index))
            .map_or_else(String::new, |layer| layer.name.clone());
        format!(
            "{layer} · {} {}",
            self.ui.trace.points.len(),
            self.localizer.tr("trace-points")
        )
    }

    /// The trace so far and the rubber line to the pointer.
    pub(crate) fn trace_preview(&self, lines: &mut Vec<([f32; 2], [f32; 2])>) {
        if !self.trace_armed() {
            return;
        }
        let points = &self.ui.trace.points;
        for pair in points.windows(2) {
            lines.push((pair[0], pair[1]));
        }
        if let (Some(last), Some(cursor)) = (points.last(), self.cursor.world) {
            lines.push((*last, cursor));
        }
    }
}
