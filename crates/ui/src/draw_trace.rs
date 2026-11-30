//! Drawing a trace click by click.
//!
//! The tool follows the same order as every command here: arm it, click the
//! points, confirm with the right button. The width is chosen before the first
//! click and remembered between runs; the layer is the active copper one, so
//! the DFM focus buttons decide where the trace lands.

use crate::*;

/// The trace being drawn.
pub(crate) struct TraceUi {
    /// Layer the trace lands on, when the tool is armed.
    pub(crate) layer: Option<usize>,
    /// Points clicked so far, in world millimetres.
    pub(crate) points: Vec<[f32; 2]>,
    /// Stroke width in millimetres.
    pub(crate) width_mm: f32,
    /// The aperture the width came from, when it came from one.
    pub(crate) aperture: Option<u32>,
}

impl TraceUi {
    /// Adds one vertex, when the tool is armed.
    pub(crate) fn click(&mut self, world: [f32; 2]) {
        if self.layer.is_some() {
            self.points.push(world);
        }
    }
}

impl Default for TraceUi {
    fn default() -> Self {
        Self {
            layer: None,
            points: Vec::new(),
            width_mm: 0.25,
            aperture: None,
        }
    }
}

impl Shell {
    /// Arms the tool on the active or selected copper layer.
    pub(crate) fn arm_trace(&mut self) {
        let tool = crate::tool_strip::StripTool::Trace;
        let Some(armed) = crate::draw::arm(
            &self.board,
            self.selection.map(|hit| hit.layer),
            self.active_layer,
            true,
            tool.key(),
            &self.layout,
            self.ui.trace.width_mm,
        ) else {
            self.saved = Some(self.localizer.tr("trace-needs-layer"));
            return;
        };
        // One draw tool at a time: the previous gesture must not keep the
        // clicks the strip and the status line now describe.
        self.leave_polygon();
        self.leave_round();
        self.leave_flash_place();
        self.leave_library_place();
        self.pending = None;
        self.ui.trace.width_mm = armed.width_mm;
        self.ui.trace.aperture = armed.aperture;
        self.ui.trace.layer = Some(armed.layer);
        self.ui.trace.points.clear();
        self.active_layer = Some(armed.layer);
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

    /// A left click: one more vertex.
    pub(crate) fn trace_click(&mut self, world: [f32; 2]) {
        self.ui.trace.click(world);
        self.saved = Some(self.trace_status());
        self.refresh_overlay();
    }

    /// The right button or Enter: place the trace.
    pub(crate) fn finish_trace(&mut self) {
        if self.panel_read_only() {
            return;
        }
        let Some(layer) = self.ui.trace.layer else {
            return;
        };
        if self.ui.trace.points.len() < 2 {
            self.saved = Some(self.localizer.tr("trace-needs-two"));
            return;
        }
        let points = self.ui.trace.points.clone();
        let width_mm = self.ui.trace.width_mm;
        let aperture = self.ui.trace.aperture;
        match crate::draw::commit_trace(
            &mut self.board,
            &mut self.history,
            layer,
            &points,
            width_mm,
            aperture,
        ) {
            Ok(0) => self.saved = Some(self.localizer.tr("trace-needs-two")),
            Ok(_) => {
                self.rebuild();
                self.saved = Some(self.localizer.tr("trace-added"));
                self.leave_trace();
            }
            Err(error) => self.saved = Some(self.edit_error_text(&error)),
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

    /// The trace so far and the rubber band to the snapped pointer, drawn over
    /// the board in the accent colour.
    ///
    /// The committed segments are solid and the segment under the pointer is
    /// dashed, so it is obvious which part is already a click and which is the
    /// one being aimed. A ring marks the snapped position and the length is
    /// printed beside it: that is what makes "am I on the grid?" answerable.
    pub(crate) fn paint_trace_preview(
        &self,
        painter: &egui::Painter,
        rect: egui::Rect,
        pixels_per_point: f32,
    ) {
        if !self.trace_armed() {
            return;
        }
        let view = crate::view::View::new(*self.camera, rect, pixels_per_point);
        let to_point = |world: [f32; 2]| {
            let [x, y] = view.pixels(world);
            egui::pos2(
                rect.min.x + x / pixels_per_point,
                rect.min.y + y / pixels_per_point,
            )
        };
        let colour = self.theme.accent();
        let points = &self.ui.trace.points;
        for pair in points.windows(2) {
            painter.line_segment(
                [to_point(pair[0]), to_point(pair[1])],
                egui::Stroke::new(2.5, colour),
            );
        }
        for point in points {
            painter.circle_filled(to_point(*point), 3.0, colour);
        }
        let Some(cursor) = self.cursor.world else {
            return;
        };
        let target = to_point(cursor);
        painter.circle_stroke(target, 5.5, egui::Stroke::new(1.6, colour));
        let Some(last) = points.last() else {
            return;
        };
        let from = to_point(*last);
        dashed_line(painter, from, target, colour);
        let dx = f64::from(cursor[0] - last[0]);
        let dy = f64::from(cursor[1] - last[1]);
        let text = format!("{:.3} mm", dx.hypot(dy));
        let middle = from + (target - from) * 0.5 + egui::vec2(0.0, -16.0);
        let width = text.len() as f32 * 6.6 + 10.0;
        painter.rect_filled(
            egui::Rect::from_center_size(middle, egui::vec2(width, 18.0)),
            4.0,
            egui::Color32::from_black_alpha(200),
        );
        painter.text(
            middle,
            egui::Align2::CENTER_CENTER,
            text,
            egui::FontId::monospace(10.5),
            colour,
        );
    }
}

/// A dashed segment, so the aimed part reads differently from a committed one.
pub(crate) fn dashed_line(
    painter: &egui::Painter,
    from: egui::Pos2,
    to: egui::Pos2,
    colour: egui::Color32,
) {
    let delta = to - from;
    let length = delta.length();
    if length < 1.0 {
        return;
    }
    let direction = delta / length;
    let (on, off) = (9.0_f32, 6.0_f32);
    let mut at = 0.0_f32;
    while at < length {
        let end = (at + on).min(length);
        painter.line_segment(
            [from + direction * at, from + direction * end],
            egui::Stroke::new(2.0, colour),
        );
        at += on + off;
    }
}
