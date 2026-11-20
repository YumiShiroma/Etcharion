//! The footprint editor window.

use crate::*;

impl Shell {
    /// Builds a footprint from pad rows and stores it in the project library.
    pub(crate) fn footprint_editor(&mut self, ctx: &egui::Context) {
        let mut open = self.editors.show_footprint_editor;
        let mut close = false;
        window_above_chrome(self.localizer.tr("action-new-footprint"))
            .open(&mut open)
            .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
            .default_size([420.0, 380.0])
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label(self.localizer.tr("stackup-name"));
                    ui.add(
                        egui::TextEdit::singleline(&mut self.editors.footprint_name)
                            .desired_width(180.0),
                    );
                });
                ui.separator();

                egui::Grid::new("footprint-pads")
                    .num_columns(4)
                    .striped(true)
                    .show(ui, |ui| {
                        ui.label("X");
                        ui.label("Y");
                        ui.label(self.localizer.tr("panel-diameter"));
                        ui.label("");
                        ui.end_row();
                        let mut remove = None;
                        for (index, pad) in self.editors.footprint_pads.iter_mut().enumerate() {
                            ui.add(
                                egui::DragValue::new(&mut pad[0])
                                    .speed(0.01)
                                    .range(-50.0..=50.0)
                                    .suffix(" mm"),
                            );
                            ui.add(
                                egui::DragValue::new(&mut pad[1])
                                    .speed(0.01)
                                    .range(-50.0..=50.0)
                                    .suffix(" mm"),
                            );
                            ui.add(
                                egui::DragValue::new(&mut pad[2])
                                    .speed(0.01)
                                    .range(0.05..=10.0)
                                    .suffix(" mm"),
                            );
                            if ui.small_button(fonts::ICON_MINUS).clicked() {
                                remove = Some(index);
                            }
                            ui.end_row();
                        }
                        if let Some(index) = remove {
                            self.editors.footprint_pads.remove(index);
                        }
                    });

                if ui.button(self.localizer.tr("action-add-pad")).clicked() {
                    self.editors.footprint_pads.push([0.0, 0.0, 0.6]);
                }

                ui.separator();
                if ui.button(self.localizer.tr("action-add-library")).clicked() {
                    let pads = self
                        .editors
                        .footprint_pads
                        .iter()
                        .map(|pad| etcharion_ops::FootprintPad {
                            x_nm: Nm::from_mm(f64::from(pad[0])).get(),
                            y_nm: Nm::from_mm(f64::from(pad[1])).get(),
                            diameter_nm: Nm::from_mm(f64::from(pad[2])).get(),
                        })
                        .collect::<Vec<_>>();
                    let name = if self.editors.footprint_name.trim().is_empty() {
                        "Footprint".to_owned()
                    } else {
                        self.editors.footprint_name.trim().to_owned()
                    };
                    let id = self.add_footprint_item(&name, &pads);
                    self.editors.library_selection = Some(id);
                    self.ui.parts_open = true;
                    close = true;
                }
            });
        self.editors.show_footprint_editor = open && !close;
    }
}
