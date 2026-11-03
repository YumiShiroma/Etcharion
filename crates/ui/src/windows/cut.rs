//! Cutting a selected trace at a distance from its start.

use crate::*;
use etcharion_model::{Nm, Point};

/// The cut dialog and the trace it targets.
pub(crate) struct CutUi {
    /// Whether the dialog is open.
    pub(crate) open: bool,
    /// Layer and object.
    pub(crate) layer: usize,
    /// Object index.
    pub(crate) object: usize,
    /// Trace length in millimetres.
    pub(crate) length_mm: f32,
    /// Cut position from the start, in millimetres.
    pub(crate) position_mm: f32,
    /// Removed gap in millimetres.
    pub(crate) gap_mm: f32,
}

impl Default for CutUi {
    fn default() -> Self {
        Self {
            open: false,
            layer: 0,
            object: 0,
            length_mm: 0.0,
            position_mm: 0.0,
            gap_mm: 0.2,
        }
    }
}

impl Shell {
    /// Opens the cut dialog for one selected trace.
    pub(crate) fn open_cut_repair(&mut self) {
        let hits = self.selected_hits();
        let [hit] = hits.as_slice() else {
            self.saved = Some(self.localizer.tr("cut-needs-selection"));
            return;
        };
        let Some(layer) = self.board.layers.get(hit.layer) else {
            return;
        };
        let Some(object) = layer.objects.get(hit.object) else {
            return;
        };
        if !matches!(object.kind, ObjectKind::Trace | ObjectKind::Arc) {
            self.saved = Some(self.localizer.tr("cut-needs-trace"));
            return;
        }
        let length = polyline_length(layer.object_points(object)) as f64 / 1e6;
        if length <= 0.0 {
            return;
        }
        self.ui.cut.layer = hit.layer;
        self.ui.cut.object = hit.object;
        self.ui.cut.length_mm = length as f32;
        self.ui.cut.position_mm = (length / 2.0) as f32;
        self.ui.cut.open = true;
    }

    /// The cut dialog.
    pub(crate) fn cut_window(&mut self, ctx: &egui::Context) {
        if !self.ui.cut.open {
            return;
        }
        let mut open = true;
        let mut apply = false;
        let mut cancel = false;
        let title = self.localizer.tr("cut-title");
        let position_label = self.localizer.tr("cut-position");
        let gap_label = self.localizer.tr("cut-gap");
        let length_label = self.localizer.tr("cut-length");
        let layer_name = self
            .board
            .layers
            .get(self.ui.cut.layer)
            .map_or_else(String::new, |layer| layer.name.clone());
        let cancel_label = self.localizer.tr("cancel");
        let apply_label = self.localizer.tr("dfm-waive-apply");
        let length = self.ui.cut.length_mm;
        egui::Window::new(title)
            .open(&mut open)
            .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
            .default_width(380.0)
            .resizable(false)
            .collapsible(false)
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label(self.localizer.tr("connect-layer"));
                    ui.label(layer_name);
                });
                ui.horizontal(|ui| {
                    ui.label(length_label);
                    ui.label(format!("{length:.3} mm"));
                });
                egui::Grid::new("cut-position")
                    .num_columns(2)
                    .spacing([10.0, 4.0])
                    .show(ui, |ui| {
                        ui.label(position_label);
                        ui.add(
                            egui::DragValue::new(&mut self.ui.cut.position_mm)
                                .speed(0.05)
                                .range(0.0..=length)
                                .max_decimals(3)
                                .suffix(" mm"),
                        );
                        ui.end_row();
                        ui.label(gap_label);
                        ui.add(
                            egui::DragValue::new(&mut self.ui.cut.gap_mm)
                                .speed(0.01)
                                .range(0.01..=2.0)
                                .max_decimals(3)
                                .suffix(" mm"),
                        );
                        ui.end_row();
                    });
                ui.separator();
                ui.horizontal(|ui| {
                    if ui.button(cancel_label).clicked() {
                        cancel = true;
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.button(apply_label).clicked() {
                            apply = true;
                        }
                    });
                });
            });
        self.ui.cut.open = open && !cancel;
        if apply {
            let Some(layer) = self.board.layers.get(self.ui.cut.layer) else {
                self.ui.cut.open = false;
                return;
            };
            let Some(object) = layer.objects.get(self.ui.cut.object) else {
                self.ui.cut.open = false;
                return;
            };
            let Some(at) = point_along(
                layer.object_points(object),
                (self.ui.cut.position_mm as f64 * 1e6).round() as i64,
            ) else {
                self.ui.cut.open = false;
                return;
            };
            let gap = Nm::new((self.ui.cut.gap_mm as f64 * 1e6).round() as i64);
            match etcharion_ops::cut_trace(
                &mut self.board,
                &mut self.history,
                self.ui.cut.layer,
                self.ui.cut.object,
                at,
                gap,
            ) {
                Ok(_) => {
                    self.rebuild();
                    self.saved = Some(self.localizer.tr("cut-done"));
                    self.ui.cut.open = false;
                }
                Err(error) => self.saved = Some(error.to_string()),
            }
        }
    }
}

/// The point at `distance` nanometres from the start of a polyline.
fn point_along(points: &[Point], distance: i64) -> Option<Point> {
    let mut remaining = distance.max(0);
    for pair in points.windows(2) {
        let dx = pair[1].x.get() - pair[0].x.get();
        let dy = pair[1].y.get() - pair[0].y.get();
        let length = (dx as f64).hypot(dy as f64).round() as i64;
        if remaining <= length && length > 0 {
            let t = remaining as f64 / length as f64;
            return Some(Point::new(
                Nm::new(pair[0].x.get() + (dx as f64 * t).round() as i64),
                Nm::new(pair[0].y.get() + (dy as f64 * t).round() as i64),
            ));
        }
        remaining -= length;
    }
    points.last().copied()
}

fn polyline_length(points: &[Point]) -> i64 {
    points
        .windows(2)
        .map(|pair| {
            let dx = (pair[1].x.get() - pair[0].x.get()) as f64;
            let dy = (pair[1].y.get() - pair[0].y.get()) as f64;
            dx.hypot(dy).round() as i64
        })
        .sum()
}
