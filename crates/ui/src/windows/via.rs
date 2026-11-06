//! Placing a through via at the selected pad.

use crate::*;
use etcharion_model::{Nm, Point};

/// The via dialog and its position.
pub(crate) struct ViaUi {
    /// Whether the dialog is open.
    pub(crate) open: bool,
    /// Pad diameter in millimetres.
    pub(crate) pad_mm: f32,
    /// Drill diameter in millimetres.
    pub(crate) drill_mm: f32,
    /// Position in nanometres.
    pub(crate) at: Option<[i64; 2]>,
    /// Copper layers that receive a pad.
    pub(crate) layers: Vec<usize>,
}

impl Default for ViaUi {
    fn default() -> Self {
        Self {
            open: false,
            pad_mm: 0.6,
            drill_mm: 0.3,
            at: None,
            layers: Vec::new(),
        }
    }
}

impl Shell {
    /// Opens the via dialog at the centre of the selected object.
    pub(crate) fn open_via_repair(&mut self) {
        if self.panel_read_only() {
            return;
        }
        let Some(hit) = self.selected_hits().first().copied() else {
            self.saved = Some(self.localizer.tr("via-needs-selection"));
            return;
        };
        let Some(layer) = self.board.layers.get(hit.layer) else {
            return;
        };
        let Some(object) = layer.objects.get(hit.object) else {
            return;
        };
        let Some(bounds) = layer.object_bounds_geometry(object) else {
            return;
        };
        let centre = bounds.centre();
        self.ui.via.at = Some([centre.x.get(), centre.y.get()]);
        self.ui.via.layers = self
            .board
            .layers
            .iter()
            .enumerate()
            .filter(|(_, layer)| layer.kind() == LayerKind::Copper)
            .map(|(index, _)| index)
            .collect();
        self.ui.via.open = true;
    }

    /// The via dialog.
    pub(crate) fn via_window(&mut self, ctx: &egui::Context) {
        if !self.ui.via.open {
            return;
        }
        let mut open = true;
        let mut apply = false;
        let mut cancel = false;
        let title = self.localizer.tr("via-title");
        let pad = self.localizer.tr("via-pad");
        let drill = self.localizer.tr("via-drill");
        let at = self.localizer.tr("via-at");
        let cancel_label = self.localizer.tr("cancel");
        let apply_label = self.localizer.tr("dfm-waive-apply");
        let position = self.ui.via.at;
        egui::Window::new(title)
            .open(&mut open)
            .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
            .default_width(360.0)
            .resizable(false)
            .collapsible(false)
            .show(ctx, |ui| {
                if let Some([x, y]) = position {
                    ui.label(format!(
                        "{at}: {:.3} · {:.3} mm",
                        x as f64 / 1e6,
                        y as f64 / 1e6
                    ));
                }
                ui.label(self.localizer.tr("via-layers"));
                let layers = self
                    .board
                    .layers
                    .iter()
                    .enumerate()
                    .filter(|(_, layer)| layer.kind() == LayerKind::Copper)
                    .map(|(index, layer)| (index, layer.name.clone()))
                    .collect::<Vec<_>>();
                ui.horizontal_wrapped(|ui| {
                    for (index, name) in layers {
                        let mut on = self.ui.via.layers.contains(&index);
                        if ui.checkbox(&mut on, name).changed() {
                            if on {
                                self.ui.via.layers.push(index);
                            } else {
                                self.ui.via.layers.retain(|layer| *layer != index);
                            }
                        }
                    }
                });
                ui.label(
                    egui::RichText::new(self.localizer.tr("via-through-hint"))
                        .size(9.0)
                        .color(self.theme.text_tertiary()),
                );
                egui::Grid::new("via-size")
                    .num_columns(2)
                    .spacing([10.0, 4.0])
                    .show(ui, |ui| {
                        ui.label(pad);
                        ui.add(
                            egui::DragValue::new(&mut self.ui.via.pad_mm)
                                .speed(0.01)
                                .range(0.05..=5.0)
                                .max_decimals(3)
                                .suffix(" mm"),
                        );
                        ui.end_row();
                        ui.label(drill);
                        ui.add(
                            egui::DragValue::new(&mut self.ui.via.drill_mm)
                                .speed(0.01)
                                .range(0.05..=3.0)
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
        self.ui.via.open = open && !cancel;
        if apply {
            let Some([x, y]) = position else {
                self.ui.via.open = false;
                return;
            };
            let at = Point::new(Nm::new(x), Nm::new(y));
            match etcharion_ops::place_via(
                &mut self.board,
                &mut self.history,
                at,
                Nm::new((self.ui.via.pad_mm as f64 * 1e6).round() as i64),
                Nm::new((self.ui.via.drill_mm as f64 * 1e6).round() as i64),
                &self.ui.via.layers,
            ) {
                Ok(_) => {
                    self.rebuild();
                    self.saved = Some(self.localizer.tr("via-placed"));
                    self.ui.via.open = false;
                }
                Err(error) => self.saved = Some(error.to_string()),
            }
        }
    }
}
