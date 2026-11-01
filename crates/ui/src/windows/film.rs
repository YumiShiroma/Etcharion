//! The film compensation window.
//!
//! Etch and film shrink move copper by a few micrometres, so the panel that
//! offers the correction sits behind `Tools -> Film compensation` rather than in
//! the inspector, where it was one more group competing with the fields.

use crate::*;

impl Shell {
    pub(crate) fn film_window(&mut self, ctx: &egui::Context) {
        let mut open = self.show_film;
        egui::Window::new(self.localizer.tr("panel-film"))
            .open(&mut open)
            .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
            .default_width(330.0)
            .show(ctx, |ui| {
                egui::Grid::new("film-grid")
                    .num_columns(2)
                    .spacing([10.0, 4.0])
                    .show(ui, |ui| {
                        ui.label(self.localizer.tr("panel-offset"));
                        ui.add(
                            egui::DragValue::new(&mut self.film_offset_mm)
                                .speed(0.005)
                                .range(-0.5..=0.5)
                                .suffix(" mm"),
                        );
                        ui.end_row();

                        ui.label(self.localizer.tr("panel-scale"));
                        ui.add(
                            egui::DragValue::new(&mut self.film_scale)
                                .speed(0.0001)
                                .range(0.9..=1.1),
                        );
                        ui.end_row();
                    });
                ui.add_space(8.0);
                if ui
                    .add(
                        egui::Button::new(
                            egui::RichText::new(self.localizer.tr("action-apply-film")).size(11.5),
                        )
                        .min_size(egui::vec2(0.0, 26.0)),
                    )
                    .clicked()
                {
                    let offset = (f64::from(self.film_offset_mm) * 1e6) as i64;
                    let scale = f64::from(self.film_scale);
                    self.film_compensate(offset, scale);
                }
                if let Some(summary) = &self.film {
                    ui.add_space(6.0);
                    ui.label(
                        egui::RichText::new(format!(
                            "{} objects · {} apertures",
                            summary.objects, summary.apertures
                        ))
                        .size(10.5)
                        .color(self.theme.text_secondary()),
                    );
                    if summary.regions_not_grown > 0 {
                        ui.label(
                            egui::RichText::new(format!(
                                "{} regions scaled only",
                                summary.regions_not_grown
                            ))
                            .size(10.5)
                            .color(self.theme.warn()),
                        );
                    }
                }
            });
        self.show_film = open;
    }
}
