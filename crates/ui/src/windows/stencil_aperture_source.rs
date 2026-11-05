//! The source column of the stencil paste editor.

use super::stencil_aperture::{PasteScope, PasteSelect, ShowPads};
use super::stencil_shape::{card, section, stencil_choices, value_row};
use crate::*;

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
                    (layer.name.clone(), code)
                });
        ui.horizontal(|ui| match &source {
            Some((name, _)) => {
                ui.label(
                    egui::RichText::new(name)
                        .size(10.5)
                        .monospace()
                        .color(self.theme.text()),
                );
            }
            None => {
                ui.label(
                    egui::RichText::new(self.localizer.tr("stencil-paste-no-pad"))
                        .size(10.5)
                        .color(self.theme.warn()),
                );
            }
        });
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
                (ShowPads::All, "stencil-paste-all-pads"),
            ] {
                if ui
                    .selectable_label(self.ui.stencil_paste.show == show, self.localizer.tr(key))
                    .clicked()
                {
                    self.ui.stencil_paste.show = show;
                }
            }
        });
        if self.ui.stencil_paste.select == PasteSelect::Library {
            self.stencil_library_choice(ui);
        }
        let title = self.localizer.tr("stencil-paste-selected");
        let layer = source.as_ref().map(|(name, _)| name.clone());
        let code = source.as_ref().map(|(_, code)| *code);
        card(ui, self.theme, &title, |ui| {
            if let (Some(layer), Some(code)) = (layer, code) {
                value_row(ui, self.theme, &self.localizer.tr("panel-layer"), &layer);
                value_row(
                    ui,
                    self.theme,
                    &self.localizer.tr("panel-dcode"),
                    &format!("D{code}"),
                );
            } else {
                ui.label(
                    egui::RichText::new(self.localizer.tr("stencil-paste-no-pad"))
                        .size(10.0)
                        .color(self.theme.warn()),
                );
            }
        });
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
        self.stencil_paste_target_row(ui);
    }

    pub(super) fn stencil_paste_target_row(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.label(
                egui::RichText::new(self.localizer.tr("stencil-paste-target"))
                    .size(10.0)
                    .color(self.theme.text_secondary()),
            );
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
                .width(130.0)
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
        });
        if self.ui.stencil_paste.target.is_none() {
            ui.add(
                egui::TextEdit::singleline(&mut self.ui.stencil_paste.new_name)
                    .desired_width(130.0),
            );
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
