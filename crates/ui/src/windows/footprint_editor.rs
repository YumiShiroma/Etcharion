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

                let choice = footprint_footer(ui, self.theme, &self.localizer);
                if choice.add_pad {
                    self.editors.footprint_pads.push([0.0, 0.0, 0.6]);
                }
                if choice.cancel {
                    close = true;
                }
                if choice.save {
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

/// What the footprint editor's footer asked for this frame.
#[derive(Default)]
struct FootprintChoice {
    add_pad: bool,
    save: bool,
    cancel: bool,
}

/// The editor's footer: Add pad on the left, Cancel and the primary Add to
/// library on the right, over the same separator as the other dialogs.
fn footprint_footer(ui: &mut egui::Ui, theme: Theme, localizer: &Localizer) -> FootprintChoice {
    let mut choice = FootprintChoice::default();
    ui.add_space(12.0);
    ui.separator();
    ui.add_space(6.0);
    ui.horizontal(|ui| {
        if ui
            .add(
                egui::Button::new(egui::RichText::new(localizer.tr("action-add-pad")).size(11.5))
                    .min_size(egui::vec2(0.0, 28.0)),
            )
            .clicked()
        {
            choice.add_pad = true;
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if crate::widgets::bordered_button(
                ui,
                egui::Button::new(
                    egui::RichText::new(localizer.tr("action-add-library"))
                        .size(12.0)
                        .color(theme.accent_strong()),
                )
                .fill(theme.accent_soft())
                .min_size(egui::vec2(126.0, 28.0)),
                egui::Stroke::new(1.0, theme.accent_line()),
                4,
            )
            .clicked()
            {
                choice.save = true;
            }
            if ui
                .add(
                    egui::Button::new(egui::RichText::new(localizer.tr("cancel")).size(12.0))
                        .min_size(egui::vec2(86.0, 28.0)),
                )
                .clicked()
            {
                choice.cancel = true;
            }
        });
    });
    choice
}
