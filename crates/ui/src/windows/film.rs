//! The film compensation window.
//!
//! Two physical effects are compensated here. Etching undercuts copper, so the
//! artwork is grown by the undercut per side; the growth follows the copper
//! weight in the stackup unless the fabricator quotes their own number. The
//! film itself stretches with the weather and the plotter's optics, and that is
//! a scale in parts per million around a datum.
//!
//! The step is called Etch for that reason, and the chip opens this window.

use super::stable_window::{WindowSize, bound_content, keep_window_rect, sized_window};
use crate::*;

/// The stable size of the film window: the fields, the apply button and the
/// report open at 380 by 420, may be dragged down to 340 by 300 and never past
/// 560 by 680.
pub(crate) const FILM_WINDOW: WindowSize =
    WindowSize::new([380.0, 420.0], [340.0, 300.0], [560.0, 680.0]);

impl Shell {
    pub(crate) fn film_window(&mut self, ctx: &egui::Context) {
        let mut open = self.menus.show_film;
        let screen = crate::window_area(&self.layout, ctx);
        let target = FILM_WINDOW.open_rect(self.layout.windows.get("film").copied(), screen);
        let forcing = self.menus.film_rect_force.step(open, target);
        let shown = sized_window(
            self.localizer.tr("panel-film"),
            "film",
            FILM_WINDOW,
            target,
            forcing,
        )
        .open(&mut open)
        .show(ctx, |ui| {
            let height = bound_content(ui, target);
            egui::ScrollArea::vertical()
                .id_salt("film-body")
                .max_height(height)
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    self.film_fields(ui);
                    ui.add_space(8.0);
                    if ui
                        .add(
                            egui::Button::new(
                                egui::RichText::new(self.localizer.tr("action-apply-film"))
                                    .size(11.5),
                            )
                            .min_size(egui::vec2(0.0, 26.0)),
                        )
                        .clicked()
                    {
                        self.film_compensate();
                    }
                    self.film_report(ui);
                });
        });
        let keep = keep_window_rect(
            &mut self.menus.film_rect_force,
            FILM_WINDOW,
            window_rect(&shown),
            target,
            forcing,
            screen,
        );
        if self.layout.windows.get("film") != Some(&keep) {
            self.layout.windows.insert("film".to_owned(), keep);
        }
        self.menus.show_film = open;
    }

    /// The numbers the pass uses, in the order it reads them.
    fn film_fields(&mut self, ui: &mut egui::Ui) {
        let spec = &mut self.editors.film_spec;
        egui::Grid::new("film-grid")
            .num_columns(2)
            .spacing([10.0, 4.0])
            .show(ui, |ui| {
                ui.label(self.localizer.tr("film-etch-factor"))
                    .on_hover_text(self.localizer.tr("film-etch-factor-hint"));
                ui.add(
                    egui::DragValue::new(&mut spec.etch_factor)
                        .speed(0.05)
                        .range(1.5..=6.0)
                        .max_decimals(2),
                );
                ui.end_row();

                ui.label(self.localizer.tr("film-plating"))
                    .on_hover_text(self.localizer.tr("film-plating-hint"));
                let mut plating_mm = Nm::new(spec.plating_nm).to_mm();
                if ui
                    .add(
                        egui::DragValue::new(&mut plating_mm)
                            .speed(0.0005)
                            .range(0.0..=0.04)
                            .max_decimals(4)
                            .suffix(" mm"),
                    )
                    .changed()
                {
                    spec.plating_nm = Nm::from_mm(plating_mm).get();
                }
                ui.end_row();

                // The override is a checkbox: a fabricator's number, when there
                // is one, replaces the estimate rather than adding to it.
                let mut automatic = spec.per_side_nm.is_none();
                ui.checkbox(&mut automatic, self.localizer.tr("film-growth-auto"));
                if automatic {
                    spec.per_side_nm = None;
                    ui.label(
                        egui::RichText::new(self.localizer.tr("film-estimate"))
                            .size(10.5)
                            .color(self.theme.text_tertiary()),
                    );
                } else {
                    let mut growth_mm = Nm::new(spec.per_side_nm.unwrap_or_default()).to_mm();
                    if ui
                        .add(
                            egui::DragValue::new(&mut growth_mm)
                                .speed(0.0005)
                                .range(0.0..=0.2)
                                .max_decimals(4)
                                .suffix(" mm"),
                        )
                        .changed()
                    {
                        spec.per_side_nm = Some(Nm::from_mm(growth_mm).get());
                    }
                }
                ui.end_row();

                ui.label(self.localizer.tr("film-scale-x"));
                ui.add(
                    egui::DragValue::new(&mut spec.scale_x_ppm)
                        .speed(1.0)
                        .range(-1000..=1000)
                        .suffix(" ppm"),
                );
                ui.end_row();

                ui.label(self.localizer.tr("film-scale-y"));
                ui.add(
                    egui::DragValue::new(&mut spec.scale_y_ppm)
                        .speed(1.0)
                        .range(-1000..=1000)
                        .suffix(" ppm"),
                );
                ui.end_row();

                ui.label(self.localizer.tr("film-datum"));
                egui::ComboBox::from_id_salt("film-datum")
                    .selected_text(match spec.datum {
                        etcharion_ops::Datum::Origin => self.localizer.tr("film-datum-origin"),
                        etcharion_ops::Datum::BoardCentre => self.localizer.tr("film-datum-board"),
                    })
                    .width(160.0)
                    .show_ui(ui, |ui| {
                        for (datum, key) in [
                            (etcharion_ops::Datum::Origin, "film-datum-origin"),
                            (etcharion_ops::Datum::BoardCentre, "film-datum-board"),
                        ] {
                            if ui
                                .selectable_label(spec.datum == datum, self.localizer.tr(key))
                                .clicked()
                            {
                                spec.datum = datum;
                            }
                        }
                    });
                ui.end_row();
            });
    }

    /// What the last pass did, including what it could not do.
    fn film_report(&mut self, ui: &mut egui::Ui) {
        // The pass rewrites the geometry, so what the document already carries
        // is the first thing to say: applying again stacks on top of it.
        if let Some(note) = &self.ui.documents.film
            && note.total() > 0
        {
            ui.add_space(6.0);
            ui.label(
                egui::RichText::new(format!(
                    "{} {:.1} µm",
                    self.localizer.tr("film-already"),
                    note.total() as f64 / 1_000.0
                ))
                .size(10.5)
                .color(self.theme.accent_strong()),
            )
            .on_hover_text(self.localizer.tr("film-already-hint"));
        }
        let Some(summary) = self.editors.film.clone() else {
            return;
        };
        ui.add_space(6.0);
        ui.label(
            egui::RichText::new(format!(
                "{} objects · {} apertures",
                summary.objects, summary.apertures
            ))
            .size(10.5)
            .color(self.theme.text_secondary()),
        );
        for (name, growth) in &summary.per_side {
            ui.label(
                egui::RichText::new(format!(
                    "{name} · {:.1} µm {}",
                    *growth as f64 / 1_000.0,
                    self.localizer.tr("film-per-side")
                ))
                .size(10.5)
                .monospace()
                .color(self.theme.text_secondary()),
            );
        }
        if summary.regions_grown > 0 {
            ui.label(
                egui::RichText::new(format!(
                    "{} {}",
                    summary.regions_grown,
                    self.localizer.tr("film-regions-grown")
                ))
                .size(10.5)
                .color(self.theme.text_secondary()),
            );
        }
        if summary.regions_not_grown > 0 {
            ui.label(
                egui::RichText::new(format!(
                    "{} {}",
                    summary.regions_not_grown,
                    self.localizer.tr("film-regions-not-grown")
                ))
                .size(10.5)
                .color(self.theme.warn()),
            );
        }
        if summary.clear_shrunk > 0 {
            ui.label(
                egui::RichText::new(format!(
                    "{} {}",
                    summary.clear_shrunk,
                    self.localizer.tr("film-clear-shrunk")
                ))
                .size(10.5)
                .color(self.theme.text_secondary()),
            );
        }
        if summary.clear_removed > 0 {
            ui.label(
                egui::RichText::new(format!(
                    "{} {}",
                    summary.clear_removed,
                    self.localizer.tr("film-clear-removed")
                ))
                .size(10.5)
                .color(self.theme.text_secondary()),
            );
        }
        if summary.clear_kept > 0 {
            ui.label(
                egui::RichText::new(format!(
                    "{} {}",
                    summary.clear_kept,
                    self.localizer.tr("film-clear-kept")
                ))
                .size(10.5)
                .color(self.theme.warn()),
            );
        }
        for (shape, count) in &summary.skipped {
            ui.label(
                egui::RichText::new(format!(
                    "{count} {shape} · {}",
                    self.localizer.tr("film-not-grown")
                ))
                .size(10.5)
                .color(self.theme.warn()),
            );
        }
    }
}
