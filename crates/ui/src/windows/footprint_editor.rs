//! The footprint editor window.

use crate::*;

impl Shell {
    /// Builds a footprint from pad, pin and symbol rows and stores it.
    pub(crate) fn footprint_editor(&mut self, ctx: &egui::Context) {
        let mut open = self.editors.show_footprint_editor;
        let mut close = false;
        let symbols = self.symbol_choices();
        let diameter_label = self.localizer.tr("panel-diameter");
        let pin_label = self.localizer.tr("footprint-pin");
        let pin_name_label = self.localizer.tr("footprint-pin-name");
        window_above_chrome(self.localizer.tr("action-new-footprint"))
            .open(&mut open)
            .anchor(
                egui::Align2::CENTER_CENTER,
                crate::window_center_offset(&self.layout, ctx),
            )
            .default_size([640.0, 440.0])
            .show(ctx, |ui| {
                self.footprint_editor_fields(ui, &symbols);
                ui.separator();
                self.footprint_editor_grid(ui, &diameter_label, &pin_label, &pin_name_label);
                let choice = footprint_footer(ui, self.theme, &self.localizer);
                if choice.add_pad {
                    self.footprint_add_pad();
                }
                if choice.cancel {
                    close = true;
                }
                if choice.save {
                    self.save_footprint_draft();
                    close = true;
                }
            });
        self.editors.show_footprint_editor = open && !close;
    }

    /// The symbol items the footprint editor can link to.
    fn symbol_choices(&self) -> Vec<(String, String)> {
        self.board
            .library
            .by_kind(etcharion_model::LibraryKind::Symbol)
            .into_iter()
            .map(|item| (item.id.clone(), item.name.clone()))
            .collect()
    }

    /// Name and symbol reference at the top of the footprint editor.
    fn footprint_editor_fields(&mut self, ui: &mut egui::Ui, symbols: &[(String, String)]) {
        ui.horizontal(|ui| {
            ui.label(self.localizer.tr("stackup-name"));
            ui.add(
                egui::TextEdit::singleline(&mut self.editors.footprint_name).desired_width(220.0),
            );
        });
        ui.horizontal(|ui| {
            ui.label(self.localizer.tr("footprint-symbol"));
            let selected = symbols
                .iter()
                .find(|(id, _)| *id == self.editors.footprint_symbol)
                .map_or_else(
                    || self.localizer.tr("library-none"),
                    |(_, name)| name.clone(),
                );
            egui::ComboBox::from_id_salt("footprint-symbol")
                .selected_text(selected)
                .show_ui(ui, |ui| {
                    ui.selectable_value(
                        &mut self.editors.footprint_symbol,
                        String::new(),
                        self.localizer.tr("library-none"),
                    );
                    for (id, name) in symbols {
                        ui.selectable_value(&mut self.editors.footprint_symbol, id.clone(), name);
                    }
                });
        });
    }

    /// Pad, pin and pin-name rows, keeping one pin row per pad.
    fn footprint_editor_grid(
        &mut self,
        ui: &mut egui::Ui,
        diameter_label: &str,
        pin_label: &str,
        pin_name_label: &str,
    ) {
        while self.editors.footprint_pins.len() < self.editors.footprint_pads.len() {
            let number = (self.editors.footprint_pins.len() + 1).to_string();
            self.editors.footprint_pins.push([number, String::new()]);
        }
        self.editors
            .footprint_pins
            .truncate(self.editors.footprint_pads.len());

        egui::Grid::new("footprint-pads")
            .num_columns(6)
            .striped(true)
            .show(ui, |ui| {
                ui.label("X");
                ui.label("Y");
                ui.label(diameter_label);
                ui.label(pin_label);
                ui.label(pin_name_label);
                ui.label("");
                ui.end_row();
                let mut remove = None;
                let rows = self.editors.footprint_pads.len();
                for index in 0..rows {
                    let pad = &mut self.editors.footprint_pads[index];
                    let pin = &mut self.editors.footprint_pins[index];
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
                    ui.add(egui::TextEdit::singleline(&mut pin[0]).desired_width(46.0));
                    ui.add(egui::TextEdit::singleline(&mut pin[1]).desired_width(110.0));
                    if ui.small_button(fonts::ICON_MINUS).clicked() {
                        remove = Some(index);
                    }
                    ui.end_row();
                }
                if let Some(index) = remove {
                    self.editors.footprint_pads.remove(index);
                    self.editors.footprint_pins.remove(index);
                }
            });
    }

    /// Adds one pad and its blank pin row to the draft.
    fn footprint_add_pad(&mut self) {
        self.editors.footprint_pads.push([0.0, 0.0, 0.6]);
        let number = (self.editors.footprint_pins.len() + 1).to_string();
        self.editors.footprint_pins.push([number, String::new()]);
    }

    /// Turns the draft into a library footprint and selects it.
    fn save_footprint_draft(&mut self) {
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
        let pins = self
            .editors
            .footprint_pins
            .iter()
            .enumerate()
            .filter_map(|(pad, pin)| {
                let number = pin[0].trim();
                let name = pin[1].trim();
                if number.is_empty() && name.is_empty() {
                    return None;
                }
                Some(etcharion_ops::FootprintPin {
                    number: if number.is_empty() {
                        (pad + 1).to_string()
                    } else {
                        number.to_owned()
                    },
                    name: name.to_owned(),
                    pad,
                })
            })
            .collect::<Vec<_>>();
        let name = if self.editors.footprint_name.trim().is_empty() {
            "Footprint".to_owned()
        } else {
            self.editors.footprint_name.trim().to_owned()
        };
        let symbol = if self.editors.footprint_symbol.trim().is_empty() {
            None
        } else {
            Some(self.editors.footprint_symbol.trim().to_owned())
        };
        let id = self.add_footprint_item(&name, &pads, &pins, symbol.as_deref());
        self.editors.library_selection = Some(id);
        self.ui.parts_open = true;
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
