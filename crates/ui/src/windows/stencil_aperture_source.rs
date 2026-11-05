//! The source column of the stencil paste editor.

use super::stencil_aperture::{PasteScope, PasteSelect, ShowPads};
use super::stencil_shape::{card, section, shape_summary, stencil_choices, value_row};
use crate::*;
use etcharion_model::ApertureShape;

impl Shell {
    pub(super) fn stencil_source_rows(&mut self, ui: &mut egui::Ui) {
        section(
            ui,
            self.theme,
            &self.localizer.tr("stencil-paste-source-title"),
        );
        let source =
            self.selected_paste()
                .or_else(|| self.paste_source())
                .map(|(layer, object)| {
                    let layer = &self.board.layers[layer];
                    let code = layer.objects[object].aperture;
                    let shape = layer
                        .apertures
                        .get(&code)
                        .map(|aperture| aperture.shape.clone());
                    (layer.name.clone(), code, shape)
                });
        match &source {
            Some((name, code, _)) => value_row(ui, self.theme, name, &format!("D{code}")),
            None => {
                ui.label(
                    egui::RichText::new(self.localizer.tr("stencil-paste-no-pad"))
                        .size(10.5)
                        .color(self.theme.warn()),
                );
            }
        }
        ui.horizontal(|ui| {
            for (mode, key) in [
                (PasteSelect::Graphic, "stencil-paste-graphic"),
                (PasteSelect::Footprint, "stencil-paste-footprint"),
                (PasteSelect::Library, "stencil-paste-library"),
            ] {
                if ui
                    .selectable_label(self.ui.stencil_paste.select == mode, self.localizer.tr(key))
                    .clicked()
                {
                    self.ui.stencil_paste.select = mode;
                }
            }
        });
        section(
            ui,
            self.theme,
            &self.localizer.tr("stencil-paste-section-pads"),
        );
        ui.horizontal(|ui| {
            for (show, key) in [
                (ShowPads::Single, "stencil-paste-single"),
                (ShowPads::PairX, "stencil-paste-pair-x"),
                (ShowPads::PairY, "stencil-paste-pair-y"),
                (ShowPads::Quad, "stencil-paste-quad"),
            ] {
                if ui
                    .selectable_label(self.ui.stencil_paste.show == show, self.localizer.tr(key))
                    .clicked()
                {
                    self.ui.stencil_paste.show = show;
                }
            }
        });
        self.stencil_selected_card(ui, &source);
        if self.ui.stencil_paste.select == PasteSelect::Library {
            self.stencil_library_choice(ui);
        }
        section(ui, self.theme, &self.localizer.tr("stencil-paste-scope"));
        ui.horizontal(|ui| {
            for (scope, key) in [
                (PasteScope::Single, "stencil-paste-single"),
                (PasteScope::Aperture, "stencil-paste-all"),
            ] {
                if ui
                    .selectable_label(self.ui.stencil_paste.scope == scope, self.localizer.tr(key))
                    .clicked()
                {
                    self.ui.stencil_paste.scope = scope;
                }
            }
        });
    }

    /// The selected-pad card under the pads row.
    fn stencil_selected_card(
        &mut self,
        ui: &mut egui::Ui,
        source: &Option<(String, u32, Option<ApertureShape>)>,
    ) {
        let title = self.localizer.tr("stencil-paste-selected");
        let summary = source.as_ref().and_then(|(_, code, shape)| {
            shape
                .as_ref()
                .map(|shape| format!("D{code} · {}", shape_summary(shape)))
        });
        let target = self.stencil_target_text();
        card(ui, self.theme, &title, |ui| {
            match &summary {
                Some(summary) => {
                    ui.label(
                        egui::RichText::new(summary)
                            .size(12.0)
                            .monospace()
                            .color(self.theme.text()),
                    );
                }
                None => {
                    ui.label(
                        egui::RichText::new(self.localizer.tr("stencil-paste-no-pad"))
                            .size(10.0)
                            .color(self.theme.warn()),
                    );
                }
            }
            ui.horizontal(|ui| {
                ui.label(
                    egui::RichText::new(target)
                        .size(9.5)
                        .color(self.theme.text_tertiary()),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let layers = self.paste_layers();
                    ui.menu_button("…", |ui| {
                        if ui
                            .selectable_label(
                                self.ui.stencil_paste.target.is_none(),
                                self.localizer.tr("stencil-paste-new-layer"),
                            )
                            .clicked()
                        {
                            self.ui.stencil_paste.target = None;
                            ui.close();
                        }
                        for index in layers {
                            let name = self.board.layers[index].name.clone();
                            if ui
                                .selectable_label(self.ui.stencil_paste.target == Some(index), name)
                                .clicked()
                            {
                                self.ui.stencil_paste.target = Some(index);
                                ui.close();
                            }
                        }
                    });
                });
            });
            if self.ui.stencil_paste.target.is_none() {
                ui.add(
                    egui::TextEdit::singleline(&mut self.ui.stencil_paste.new_name)
                        .frame(egui::Frame::NONE)
                        .desired_width(120.0),
                );
            }
        });
    }

    /// The target line inside the selected-pad card.
    fn stencil_target_text(&self) -> String {
        let name = self
            .ui
            .stencil_paste
            .target
            .and_then(|index| self.board.layers.get(index))
            .map_or_else(
                || self.ui.stencil_paste.new_name.clone(),
                |layer| layer.name.clone(),
            );
        if self.ui.stencil_paste.target.is_some() {
            name
        } else {
            format!("→ {} {name}", self.localizer.tr("stencil-paste-new-layer"))
        }
    }

    pub(super) fn stencil_library_choice(&mut self, ui: &mut egui::Ui) {
        let choices = stencil_choices(self);
        let selected = self
            .ui
            .stencil_paste
            .library_index
            .min(choices.len().saturating_sub(1));
        let label = choices.get(selected).map_or_else(
            || self.localizer.tr("stencil-paste-no-library"),
            |(name, _)| name.clone(),
        );
        egui::ComboBox::from_id_salt("stencil-paste-library")
            .selected_text(label)
            .width(230.0)
            .show_ui(ui, |ui| {
                for (index, (name, _)) in choices.iter().enumerate() {
                    if ui.selectable_label(selected == index, name).clicked() {
                        self.ui.stencil_paste.library_index = index;
                        self.ui.stencil_paste.library_shape =
                            choices.get(index).map(|(_, shape)| shape.clone());
                    }
                }
            });
    }
}
