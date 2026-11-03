//! Connecting two copper objects with a trace.

use crate::*;
use etcharion_model::{Nm, Point};

/// The connect dialog and its endpoints.
pub(crate) struct ConnectUi {
    /// Whether the dialog is open.
    pub(crate) open: bool,
    /// Copper layer the trace lands on.
    pub(crate) layer: usize,
    /// Trace width in millimetres.
    pub(crate) width_mm: f32,
    /// Start in nanometres.
    pub(crate) from: [i64; 2],
    /// End in nanometres.
    pub(crate) to: [i64; 2],
}

impl Default for ConnectUi {
    fn default() -> Self {
        Self {
            open: false,
            layer: 0,
            width_mm: 0.25,
            from: [0, 0],
            to: [0, 0],
        }
    }
}

impl Shell {
    /// Opens Connect for exactly two objects on one copper layer.
    pub(crate) fn open_connect_repair(&mut self) {
        let hits = self.selected_hits();
        if hits.len() != 2 {
            self.saved = Some(self.localizer.tr("connect-two"));
            return;
        }
        if hits[0].layer != hits[1].layer {
            self.saved = Some(self.localizer.tr("connect-same-layer"));
            return;
        }
        let Some(layer) = self.board.layers.get(hits[0].layer) else {
            return;
        };
        if layer.kind() != LayerKind::Copper {
            self.saved = Some(self.localizer.tr("connect-copper"));
            return;
        }
        let points = |hit: &Hit| {
            let object = layer.objects.get(hit.object)?;
            let points = layer.object_points(object);
            if points.len() > 512 {
                layer
                    .object_bounds_geometry(object)
                    .map(|bounds| vec![bounds.centre()])
            } else {
                Some(points.to_vec())
            }
        };
        let (Some(from), Some(to)) = (points(&hits[0]), points(&hits[1])) else {
            return;
        };
        let (from, to) = nearest_pair(&from, &to).unwrap_or((from[0], to[0]));
        self.ui.connect.layer = hits[0].layer;
        self.ui.connect.from = [from.x.get(), from.y.get()];
        self.ui.connect.to = [to.x.get(), to.y.get()];
        self.ui.connect.open = true;
    }

    /// The connect dialog.
    pub(crate) fn connect_window(&mut self, ctx: &egui::Context) {
        if !self.ui.connect.open {
            return;
        }
        let mut open = true;
        let mut apply = false;
        let mut cancel = false;
        let title = self.localizer.tr("connect-title");
        let width_label = self.localizer.tr("connect-width");
        let layer_label = self.localizer.tr("connect-layer");
        let hint = self.localizer.tr("connect-hint");
        let layer_name = self
            .board
            .layers
            .get(self.ui.connect.layer)
            .map_or_else(String::new, |layer| layer.name.clone());
        let cancel_label = self.localizer.tr("cancel");
        let apply_label = self.localizer.tr("dfm-waive-apply");
        egui::Window::new(title)
            .open(&mut open)
            .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
            .default_width(380.0)
            .resizable(false)
            .collapsible(false)
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label(layer_label);
                    ui.label(layer_name);
                });
                ui.horizontal(|ui| {
                    ui.label(width_label);
                    ui.add(
                        egui::DragValue::new(&mut self.ui.connect.width_mm)
                            .speed(0.01)
                            .range(0.05..=5.0)
                            .max_decimals(3)
                            .suffix(" mm"),
                    );
                });
                ui.label(
                    egui::RichText::new(hint)
                        .size(9.5)
                        .color(self.theme.text_tertiary()),
                );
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
        self.ui.connect.open = open && !cancel;
        if apply {
            let width = Nm::new((self.ui.connect.width_mm as f64 * 1e6).round() as i64);
            let points = [
                Point::new(
                    Nm::new(self.ui.connect.from[0]),
                    Nm::new(self.ui.connect.from[1]),
                ),
                Point::new(
                    Nm::new(self.ui.connect.to[0]),
                    Nm::new(self.ui.connect.to[1]),
                ),
            ];
            match etcharion_ops::add_trace(
                &mut self.board,
                &mut self.history,
                self.ui.connect.layer,
                &points,
                width,
            ) {
                Ok(_) => {
                    self.rebuild();
                    self.saved = Some(self.localizer.tr("connect-done"));
                    self.ui.connect.open = false;
                }
                Err(error) => self.saved = Some(error.to_string()),
            }
        }
    }
}

/// The closest pair of points between two rings or polylines.
fn nearest_pair(a: &[Point], b: &[Point]) -> Option<(Point, Point)> {
    let mut best = f64::MAX;
    let mut pair = None;
    for left in a {
        for right in b {
            let dx = (left.x.get() - right.x.get()) as f64;
            let dy = (left.y.get() - right.y.get()) as f64;
            let distance = dx * dx + dy * dy;
            if distance < best {
                best = distance;
                pair = Some((*left, *right));
            }
        }
    }
    pair
}
