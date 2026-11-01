//! The layer list panel.

use crate::*;

impl Shell {
    pub(crate) fn layer_panel(&mut self, ui: &mut egui::Ui) {
        self.panel_header(ui, "panel-data-layers", &format!("{}", self.layers.len()));
        let filter_field = ui.add(
            egui::TextEdit::singleline(&mut self.layer_filter)
                .hint_text(self.localizer.tr("panel-filter"))
                .desired_width(f32::INFINITY),
        );
        if self.cursor.focus_filter {
            filter_field.request_focus();
            self.cursor.focus_filter = false;
        }
        ui.add_space(2.0);
        let filter = self.layer_filter.trim().to_lowercase();
        // The list scrolls inside the panel: the rows never grow over the
        // status panel under it.
        egui::ScrollArea::vertical()
            .id_salt("layer-list")
            .max_height(ui.available_height())
            .auto_shrink([false, false])
            .show(ui, |ui| {
                for kind in [
                    LayerKind::Copper,
                    LayerKind::SolderMask,
                    LayerKind::Silkscreen,
                    LayerKind::Paste,
                    LayerKind::Drill,
                    LayerKind::Outline,
                    LayerKind::Mechanical,
                    LayerKind::Other,
                ] {
                    let indices = self
                        .layers
                        .iter()
                        .enumerate()
                        .filter(|(_, layer)| layer.kind() == kind)
                        .filter(|(_, layer)| {
                            filter.is_empty() || layer.name.to_lowercase().contains(&filter)
                        })
                        .map(|(index, _)| index)
                        .collect::<Vec<_>>();
                    if indices.is_empty() {
                        continue;
                    }

                    ui.add_space(2.0);
                    ui.label(
                        egui::RichText::new(format!("{:?}", kind).to_uppercase())
                            .size(10.5)
                            .color(egui::Color32::from_gray(140)),
                    );
                    for index in indices {
                        let active = self.active_layer == Some(index);
                        let action = widgets::layer_row(ui, &self.layers[index], active);
                        if action.toggle {
                            self.layers[index].visible = !self.layers[index].visible;
                        }
                        if action.select {
                            self.active_layer = Some(index);
                        }
                    }
                }
            });
        self.layer_properties(ui);
    }
}
