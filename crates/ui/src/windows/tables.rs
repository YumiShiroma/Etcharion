//! The tables window.

use crate::*;

impl Shell {
    pub(crate) fn tables_window(&mut self, ctx: &egui::Context) {
        let mut open = self.menus.show_tables;
        let window = floating_window(
            self.layout.windows.get("tables").copied(),
            "tables",
            self.localizer.tr("action-tables"),
            [520.0, 420.0],
        );
        let shown = window.open(&mut open).show(ctx, |ui| {
            self.tables_body(ui);
        });
        if let Some(rect) = window_rect(&shown)
            && self.layout.windows.get("tables") != Some(&rect)
        {
            self.layout.windows.insert("tables".to_owned(), rect);
        }
        self.menus.show_tables = open;
    }

    /// Tabs and the table under them.
    fn tables_body(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.selectable_value(
                &mut self.menus.tables_tab,
                0,
                self.localizer.tr("tab-layers"),
            );
            ui.selectable_value(
                &mut self.menus.tables_tab,
                1,
                self.localizer.tr("tab-apertures"),
            );
        });
        ui.separator();

        egui::ScrollArea::vertical().show(ui, |ui| {
            if self.menus.tables_tab == 0 {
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
