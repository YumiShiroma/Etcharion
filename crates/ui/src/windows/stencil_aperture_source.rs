//! The source column of the stencil paste editor.

use super::stencil_aperture::{PasteScope, PasteSelect, ShowPads};
use super::stencil_shape::stencil_choices;
use crate::*;

impl Shell {
    pub(super) fn stencil_source_rows(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.label(self.localizer.tr("stencil-paste-source"));
            if let Some((layer, object)) = self.selected_paste() {
                let code = self.board.layers[layer].objects[object].aperture;
                ui.label(
                    egui::RichText::new(format!(
                        "{} · D{code} · {}",
                        self.board.layers[layer].name,
                        self.localizer.tr("stencil-paste-editing")
                    ))
                    .size(10.5)
                    .monospace(),
                );
            } else if let Some((layer, object)) = self.paste_source() {
                let code = self.board.layers[layer].objects[object].aperture;
                ui.label(
                    egui::RichText::new(format!("{} · D{code}", self.board.layers[layer].name))
                        .size(10.5)
                        .monospace(),
                );
            } else {
                ui.label(
                    egui::RichText::new(self.localizer.tr("stencil-paste-no-pad"))
                        .size(10.5)
                        .color(self.theme.warn()),
                );
            }
        });
        ui.horizontal(|ui| {
            ui.label(self.localizer.tr("stencil-paste-select"));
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
        match self.ui.stencil_paste.select {
            PasteSelect::Graphic => {
                ui.horizontal(|ui| {
                    ui.label(self.localizer.tr("stencil-paste-scope"));
                    for (scope, key) in [
                        (PasteScope::Single, "stencil-paste-single"),
                        (PasteScope::Aperture, "stencil-paste-all"),
                    ] {
                        if ui
                            .selectable_label(
                                self.ui.stencil_paste.scope == scope,
                                self.localizer.tr(key),
                            )
                            .clicked()
                        {
                            self.ui.stencil_paste.scope = scope;
                        }
                    }
                });
            }
            PasteSelect::Footprint => {
                ui.horizontal(|ui| {
                    ui.label(self.localizer.tr("stencil-paste-show"));
                    for (show, key) in [
                        (ShowPads::Single, "stencil-paste-single"),
                        (ShowPads::PairX, "stencil-paste-pair-x"),
                        (ShowPads::PairY, "stencil-paste-pair-y"),
                        (ShowPads::Quad, "stencil-paste-quad"),
                        (ShowPads::All, "stencil-paste-all-pads"),
                    ] {
                        if ui
                            .selectable_label(
                                self.ui.stencil_paste.show == show,
                                self.localizer.tr(key),
                            )
                            .clicked()
                        {
                            self.ui.stencil_paste.show = show;
                        }
                    }
                });
            }
            PasteSelect::Library => self.stencil_library_choice(ui),
        }
        self.stencil_paste_target_row(ui);
    }

    pub(super) fn stencil_paste_target_row(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.label(self.localizer.tr("stencil-paste-target"));
            let layers = self.paste_layers();
            let label = self
                .ui
                .stencil_paste
                .target
                .and_then(|index| self.board.layers.get(index))
                .map_or_else(
                    || self.localizer.tr("stencil-paste-new-layer"),
                    |layer| layer.name.clone(),
                );
            egui::ComboBox::from_id_salt("stencil-paste-target")
                .selected_text(label)
                .show_ui(ui, |ui| {
                    if ui
                        .selectable_label(
                            self.ui.stencil_paste.target.is_none(),
                            self.localizer.tr("stencil-paste-new-layer"),
                        )
                        .clicked()
                    {
                        self.ui.stencil_paste.target = None;
                    }
                    for index in layers {
                        let name = self.board.layers[index].name.clone();
                        if ui
                            .selectable_label(self.ui.stencil_paste.target == Some(index), name)
                            .clicked()
                        {
                            self.ui.stencil_paste.target = Some(index);
                        }
                    }
                });
            if self.ui.stencil_paste.target.is_none() {
                ui.add(
                    egui::TextEdit::singleline(&mut self.ui.stencil_paste.new_name)
                        .desired_width(120.0),
                );
            }
        });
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
