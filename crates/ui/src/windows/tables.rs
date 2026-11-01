//! The tables window.

use crate::*;

impl Shell {
    pub(crate) fn tables_window(&mut self, ctx: &egui::Context) {
        let mut open = self.show_tables;
        egui::Window::new(self.localizer.tr("action-tables"))
            .open(&mut open)
            .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
            .default_size([520.0, 420.0])
            .show(ctx, |ui| {
                self.tables_body(ui);
            });
        self.show_tables = open;
    }

    /// Tabs and the table under them.
    fn tables_body(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.selectable_value(&mut self.tables_tab, 0, self.localizer.tr("tab-layers"));
            ui.selectable_value(&mut self.tables_tab, 1, self.localizer.tr("tab-apertures"));
        });
        ui.separator();

        egui::ScrollArea::vertical().show(ui, |ui| {
            if self.tables_tab == 0 {
                egui::Grid::new("layers").striped(true).show(ui, |ui| {
                    for layer in &self.layers {
                        ui.label(&layer.name);
                        ui.label(format!("{:?}", layer.kind()));
                        ui.label(format!("{:?}", layer.side));
                        ui.label(format!("{}", layer.objects));
                        ui.end_row();
                    }
                });
            } else {
                egui::Grid::new("apertures").striped(true).show(ui, |ui| {
                    for layer in &self.layers {
                        for (code, count) in &layer.apertures {
                            ui.label(&layer.name);
                            ui.label(format!("D{code}"));
                            ui.label(format!("{count}"));
                            ui.end_row();
                        }
                    }
                });
            }
        });
    }
}
