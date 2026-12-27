//! The film compensation window.
//!
//! Two physical effects are compensated here. Etching undercuts copper, so
//! copper artwork is grown by the undercut per side; the film itself stretches
//! with the weather and the plotter's optics, so the whole board geometry is
//! scaled per axis around a datum. The window shows both formulas and the live
//! per-layer growth before the pass changes anything.

use super::stable_window::{WindowSize, bound_content, keep_window_rect, sized_window};
use crate::*;

/// The stable size of the film window: the fields, the live formula, the apply
/// button and the report open at 460 by 620, may be dragged down to 380 by 420
/// and never past 640 by 760.
pub(crate) const FILM_WINDOW: WindowSize =
    WindowSize::new([460.0, 620.0], [380.0, 420.0], [640.0, 760.0]);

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
                    self.film_etch_section(ui);
                    ui.add_space(8.0);
                    ui.separator();
                    ui.add_space(6.0);
                    self.film_scale_section(ui);
                    ui.add_space(10.0);
                    let mut apply = false;
                    let mut reset = false;
                    ui.horizontal(|ui| {
                        if ui
                            .add(
                                egui::Button::new(
                                    egui::RichText::new(self.localizer.tr("action-apply-film"))
                                        .size(11.5),
                                )
                                .min_size(egui::vec2(150.0, 28.0)),
                            )
                            .clicked()
                        {
                            apply = true;
                        }
                        if ui
                            .add(
                                egui::Button::new(
                                    egui::RichText::new(self.localizer.tr("film-defaults"))
                                        .size(11.5),
                                )
                                .min_size(egui::vec2(0.0, 28.0)),
                            )
                            .clicked()
                        {
                            reset = true;
                        }
                    });
                    if reset {
                        self.editors.film_spec = etcharion_ops::FilmSpec::default();
                    }
                    if apply {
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

    /// The copper growth section: inputs, live formula and affected geometry.
    fn film_etch_section(&mut self, ui: &mut egui::Ui) {
        self.film_heading(ui, "film-section-etch");
        ui.label(
            egui::RichText::new(self.localizer.tr("film-etch-intro"))
                .size(10.5)
                .color(self.theme.text_tertiary()),
        );
        ui.add_space(4.0);
        {
            let spec = &mut self.editors.film_spec;
            egui::Grid::new("film-etch-grid")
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
                });
        }
        self.film_growth_controls(ui);
        self.film_plan_list(ui);
        ui.add_space(2.0);
        ui.label(
            egui::RichText::new(self.localizer.tr("film-etch-geometry"))
                .size(10.5)
                .color(self.theme.text_tertiary()),
        );
    }

    /// The override checkbox and manual per-side growth.
    fn film_growth_controls(&mut self, ui: &mut egui::Ui) {
        let spec = &mut self.editors.film_spec;
        let mut automatic = spec.per_side_nm.is_none();
        if ui
            .checkbox(&mut automatic, self.localizer.tr("film-growth-auto"))
            .changed()
        {
            spec.per_side_nm = if automatic {
                None
            } else {
                Some(spec.per_side_nm.unwrap_or(15_000))
            };
        }
        if !automatic {
            ui.horizontal(|ui| {
                ui.label(self.localizer.tr("film-manual-growth"));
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
            });
        }
    }

    /// The live stackup formula and per-layer growth.
    fn film_plan_list(&self, ui: &mut egui::Ui) {
        let spec = &self.editors.film_spec;
        let plan = etcharion_ops::film_plan(&self.board, spec);
        if plan.is_empty() {
            ui.label(
                egui::RichText::new(self.localizer.tr("film-no-copper"))
                    .size(10.5)
                    .color(self.theme.warn()),
            );
            return;
        }
        ui.add_space(2.0);
        ui.label(
            egui::RichText::new(self.localizer.tr("film-plan-title"))
                .size(10.5)
                .color(self.theme.text_tertiary()),
        );
        for entry in plan {
            let growth = entry.per_side_nm as f64 / 1_000.0;
            let copper = entry.thickness_nm as f64 / 1_000.0;
            let plating = entry.plating_nm as f64 / 1_000.0;
            let factor = spec.etch_factor;
            let line = if entry.manual {
                let estimate = (entry.thickness_nm + entry.plating_nm) as f64 / 1_000.0 / factor;
                self.localizer.tr_args(
                    "film-plan-manual",
                    &[
                        ("layer", entry.name.clone()),
                        ("growth", format!("{growth:.1}")),
                        ("estimate", format!("{estimate:.1}")),
                    ],
                )
            } else if entry.outer {
                self.localizer.tr_args(
                    "film-plan-outer",
                    &[
                        ("layer", entry.name.clone()),
                        ("copper", format!("{copper:.1}")),
                        ("plating", format!("{plating:.1}")),
                        ("factor", format!("{factor:.2}")),
                        ("growth", format!("{growth:.1}")),
                    ],
                )
            } else {
                self.localizer.tr_args(
                    "film-plan-inner",
                    &[
                        ("layer", entry.name.clone()),
                        ("copper", format!("{copper:.1}")),
                        ("factor", format!("{factor:.2}")),
                        ("growth", format!("{growth:.1}")),
                    ],
                )
            };
            ui.label(
                egui::RichText::new(line)
                    .size(10.5)
                    .monospace()
                    .color(self.theme.text_secondary()),
            );
            if !entry.from_stackup {
                ui.label(
                    egui::RichText::new(self.localizer.tr("film-plan-fallback"))
                        .size(10.5)
                        .color(self.theme.warn()),
                );
            }
        }
    }

    /// The film scale section: axis factors, datum and the live size preview.
    fn film_scale_section(&mut self, ui: &mut egui::Ui) {
        self.film_heading(ui, "film-section-scale");
        ui.label(
            egui::RichText::new(self.localizer.tr("film-scale-intro"))
                .size(10.5)
                .color(self.theme.text_tertiary()),
        );
        ui.add_space(4.0);
        {
            let spec = &mut self.editors.film_spec;
            egui::Grid::new("film-scale-grid")
                .num_columns(2)
                .spacing([10.0, 4.0])
                .show(ui, |ui| {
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
                    crate::dropdown("film-datum")
                        .selected_text(match spec.datum {
                            etcharion_ops::Datum::Origin => self.localizer.tr("film-datum-origin"),
                            etcharion_ops::Datum::BoardCentre => {
                                self.localizer.tr("film-datum-board")
                            }
                        })
                        .width(170.0)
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
        self.film_scale_preview(ui);
    }

    /// The live multiplier, datum and board size the scale would produce.
    fn film_scale_preview(&self, ui: &mut egui::Ui) {
        let spec = &self.editors.film_spec;
        if spec.scale_x_ppm == 0 && spec.scale_y_ppm == 0 {
            ui.label(
                egui::RichText::new(self.localizer.tr("film-scale-none"))
                    .size(10.5)
                    .color(self.theme.text_tertiary()),
            );
            return;
        }
        let sx = 1.0 + spec.scale_x_ppm as f64 / 1_000_000.0;
        let sy = 1.0 + spec.scale_y_ppm as f64 / 1_000_000.0;
        let datum = self.localizer.tr(match spec.datum {
            etcharion_ops::Datum::Origin => "film-datum-origin",
            etcharion_ops::Datum::BoardCentre => "film-datum-board",
        });
        let line = self.localizer.tr_args(
            "film-scale-summary",
            &[
                ("sx", format!("{sx:.6}")),
                ("sy", format!("{sy:.6}")),
                ("datum", datum),
            ],
        );
        ui.label(
            egui::RichText::new(line)
                .size(10.5)
                .monospace()
                .color(self.theme.text_secondary()),
        );
        if let Some(bounds) = self
            .board
            .outline_bounds()
            .or_else(|| self.board.drawing_bounds())
        {
            let width = bounds.width().to_mm();
            let height = bounds.height().to_mm();
            let line = self.localizer.tr_args(
                "film-scale-size",
                &[
                    ("w0", format!("{width:.3}")),
                    ("h0", format!("{height:.3}")),
                    ("w1", format!("{:.3}", width * sx)),
                    ("h1", format!("{:.3}", height * sy)),
                ],
            );
            ui.label(
                egui::RichText::new(line)
                    .size(10.5)
                    .monospace()
                    .color(self.theme.text_secondary()),
            );
        }
        ui.label(
            egui::RichText::new(self.localizer.tr("film-scale-geometry"))
                .size(10.5)
                .color(self.theme.text_tertiary()),
        );
    }

    fn film_heading(&self, ui: &mut egui::Ui, key: &str) {
        ui.label(
            egui::RichText::new(self.localizer.tr(key).to_uppercase())
                .size(11.0)
                .strong()
                .color(self.theme.accent_strong()),
        );
        ui.add_space(2.0);
    }

    /// What the last pass did, including what it could not do.
    fn film_report(&mut self, ui: &mut egui::Ui) {
        // The pass rewrites the geometry, so what the document already carries
        // is the first thing to say: applying again stacks on top of it.
        if let Some(note) = &self.ui.documents.film
            && note.has_compensation()
        {
            ui.add_space(8.0);
            if note.total() != 0 {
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
            if note.scale_x_ppm != 0 || note.scale_y_ppm != 0 {
                let line = self.localizer.tr_args(
                    "film-already-scale",
                    &[
                        ("x", note.scale_x_ppm.to_string()),
                        ("y", note.scale_y_ppm.to_string()),
                    ],
                );
                ui.label(
                    egui::RichText::new(line)
                        .size(10.5)
                        .color(self.theme.accent_strong()),
                )
                .on_hover_text(self.localizer.tr("film-already-hint"));
            }
        }
        let Some(summary) = self.editors.film.clone() else {
            return;
        };
        ui.add_space(8.0);
        self.film_heading(ui, "film-report-title");
        let line = self.localizer.tr_args(
            "film-report-objects",
            &[
                ("objects", summary.objects.to_string()),
                ("apertures", summary.apertures.to_string()),
            ],
        );
        ui.label(
            egui::RichText::new(line)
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
        if let (Some(before), Some(after)) = (summary.bounds_before, summary.bounds_after) {
            let line = self.localizer.tr_args(
                "film-report-bounds",
                &[
                    (
                        "w0",
                        format!("{:.3}", Nm::new(before[2] - before[0]).to_mm()),
                    ),
                    (
                        "h0",
                        format!("{:.3}", Nm::new(before[3] - before[1]).to_mm()),
                    ),
                    ("w1", format!("{:.3}", Nm::new(after[2] - after[0]).to_mm())),
                    ("h1", format!("{:.3}", Nm::new(after[3] - after[1]).to_mm())),
                ],
            );
            ui.label(
                egui::RichText::new(line)
                    .size(10.5)
                    .monospace()
                    .color(self.theme.text_secondary()),
            );
        }
        self.film_report_warnings(ui, &summary);
    }

    fn film_report_warnings(&self, ui: &mut egui::Ui, summary: &etcharion_ops::FilmSummary) {
        for (count, key, warn) in [
            (summary.regions_grown, "film-regions-grown", false),
            (summary.regions_not_grown, "film-regions-not-grown", true),
            (summary.clear_shrunk, "film-clear-shrunk", false),
            (summary.clear_removed, "film-clear-removed", false),
            (summary.clear_kept, "film-clear-kept", true),
        ] {
            if count > 0 {
                ui.label(
                    egui::RichText::new(format!("{count} {}", self.localizer.tr(key)))
                        .size(10.5)
                        .color(if warn {
                            self.theme.warn()
                        } else {
                            self.theme.text_secondary()
                        }),
                );
            }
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
