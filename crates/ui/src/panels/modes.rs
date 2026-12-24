//! Mode panels: DFM, panelization, apertures, components and stencils.

use crate::shared::SharedBoard;
use crate::*;

/// The Stencil panel's per-aperture override list, kept until the board moves.
///
/// The panel collected `(layer index, code, cloned layer name)` for every
/// copper aperture on every frame, collapsed or not: 8 000 entries and their
/// layer-name clones measured 1.752 ms per frame on a synthetic board. The list
/// is a property of the board, so it is built once per board identity and
/// revision, and only when the header is open; a collapsed header costs one
/// scan of the layers to know there is something to show.
#[derive(Default)]
pub(crate) struct StencilApertures {
    /// Board identity and revision the list describes.
    key: Option<(usize, u64)>,
    /// One row per copper aperture, in board layer then code order.
    rows: Arc<Vec<(usize, u32, String)>>,
    /// Rows the last [`rows`](Self::rows) built.
    pub(crate) built: usize,
}

impl StencilApertures {
    /// The rows for the board in front, rebuilt only when the board moves.
    pub(crate) fn rows(&mut self, board: &SharedBoard) -> Arc<Vec<(usize, u32, String)>> {
        let key = (board.identity(), board.revision());
        if self.key == Some(key) {
            self.built = 0;
            return Arc::clone(&self.rows);
        }
        let rows = board
            .layers
            .iter()
            .enumerate()
            .filter(|(_, layer)| {
                layer.kind() == LayerKind::Copper
                    && matches!(
                        layer.side,
                        etcharion_model::LayerSide::Top | etcharion_model::LayerSide::Bottom
                    )
            })
            .flat_map(|(index, layer)| {
                layer
                    .apertures
                    .keys()
                    .map(move |code| (index, *code, layer.name.clone()))
            })
            .collect::<Vec<_>>();
        self.built = rows.len();
        self.rows = Arc::new(rows);
        self.key = Some(key);
        Arc::clone(&self.rows)
    }
}

impl Shell {
    /// The Checklist panel on the right of DFM mode.
    ///
    /// Findings are grouped by rule: a run on a real board produces thousands
    /// of rows and most of them are the same rule repeated, so one row per rule
    /// with its count and its worst measurement is the only list that can be
    /// read. The selected finding's card is pinned to the bottom, so choosing a
    /// row does not move the list under the pointer.
    pub(crate) fn dfm_checklist(&mut self, ui: &mut egui::Ui) {
        let epoch = self.ui.dfm.report_epoch;
        let counts = self
            .dfm
            .as_ref()
            .map(|report| self.finding_counts.counts(epoch, report));
        let Some([errors, warnings, info]) = counts else {
            ui.weak(self.localizer.tr("panel-run-dfm"));
            return;
        };
        let waived = self
            .dfm
            .as_ref()
            .map_or(0, etcharion_dfm::Report::waived_instances);
        ui.label(crate::widgets::finding_summary(
            errors,
            warnings,
            info,
            waived,
            &self.localizer,
        ));
        if self.dfm_is_stale() {
            ui.horizontal(|ui| {
                ui.label(
                    egui::RichText::new(self.localizer.tr("dfm-stale"))
                        .size(10.5)
                        .color(self.theme.warn()),
                );
                if ui
                    .add(
                        egui::Button::new(
                            egui::RichText::new(self.localizer.tr("action-run-dfm")).size(10.5),
                        )
                        .frame(false),
                    )
                    .clicked()
                {
                    self.run_dfm();
                }
            });
        }
        self.dfm_waiver_header(ui);
        self.dfm_bulk_waiver_controls(ui);
        ui.separator();
        // A row the filter removed cannot leave its old rule in the card.
        self.drop_unfiltered_card();
        let mut chip = None;
        ui.horizontal_wrapped(|ui| {
            ui.label(self.localizer.tr("dfm-issues"));
            if let Some(rule) = self.ui.dfm.filter.rule.clone() {
                chip = windows::rule_chip(ui, self.theme, &rule, &self.localizer);
            }
        });
        if let Some(action) = chip {
            self.ui.dfm.refilter(action);
            self.clear_finding_selection();
        }
        let search = ui.add(
            egui::TextEdit::singleline(&mut self.ui.dfm.search)
                .hint_text(self.localizer.tr("dfm-search"))
                .desired_width(f32::INFINITY),
        );
        if std::mem::take(&mut self.ui.dfm.search_focus) {
            search.request_focus();
        }
        // The card names a row of the old list, so any query change empties it.
        if search.changed() {
            self.clear_finding_selection();
        }
        let chosen = windows::severity_buttons(
            ui,
            &self.localizer,
            &self.ui.dfm.filter,
            [errors, warnings, info],
        );
        if let Some(action) = chosen {
            self.ui.dfm.refilter(action);
            self.clear_finding_selection();
        }
        if self.ui.dfm.selected.is_some() {
            egui::Panel::bottom("dfm-finding-card")
                .frame(egui::Frame::NONE)
                .show(ui, |ui| {
                    ui.separator();
                    self.finding_inspector(ui);
                    self.dfm_waiver_controls(ui);
                });
        }
        egui::ScrollArea::vertical()
            .id_salt("dfm-findings")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                self.table_findings(ui);
            });
    }

    /// Chooses the board or the panel as the paste target.
    fn stencil_target_row(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.add_sized(
                [96.0, 20.0],
                egui::Label::new(
                    egui::RichText::new(self.localizer.tr("panel-stencil-target"))
                        .size(10.5)
                        .color(self.theme.text_secondary()),
                ),
            );
            for (target, key) in [
                (
                    crate::documents::StencilTarget::Source,
                    "panel-stencil-source",
                ),
                (
                    crate::documents::StencilTarget::Panel,
                    "panel-stencil-panel",
                ),
            ] {
                let enabled = target == crate::documents::StencilTarget::Source || self.has_panel();
                if ui
                    .add_enabled(
                        enabled,
                        egui::Button::selectable(
                            self.ui.stencil_target == target,
                            self.localizer.tr(key),
                        ),
                    )
                    .clicked()
                {
                    self.set_stencil_target(target);
                }
            }
        });
        if crate::documents::panel_in_front(self.ui.documents.active) && self.panel_is_stale() {
            ui.label(
                egui::RichText::new(self.localizer.tr("panel-stale"))
                    .size(10.5)
                    .color(self.theme.warn()),
            );
        }
    }

    /// One overridable aperture row.
    fn stencil_aperture_row(
        &mut self,
        ui: &mut egui::Ui,
        key: (usize, u32),
        layer: &str,
        code: u32,
    ) {
        let mut custom = self.ui.stencil_overrides.contains_key(&key);
        ui.horizontal(|ui| {
            if ui.checkbox(&mut custom, "").changed() {
                if custom {
                    self.ui
                        .stencil_overrides
                        .insert(key, self.layout.stencil_expansion_mm);
                } else {
                    self.ui.stencil_overrides.remove(&key);
                }
            }
            ui.label(egui::RichText::new(format!("{layer} · D{code}")).size(10.5));
            if custom {
                let mut value = self
                    .ui
                    .stencil_overrides
                    .get(&key)
                    .copied()
                    .unwrap_or(self.layout.stencil_expansion_mm);
                if ui
                    .add(
                        egui::DragValue::new(&mut value)
                            .speed(0.01)
                            .range(-0.1..=0.3)
                            .max_decimals(3)
                            .suffix(" mm"),
                    )
                    .changed()
                {
                    self.ui.stencil_overrides.insert(key, value);
                }
            } else {
                ui.label(
                    egui::RichText::new(format!(
                        "{:.3} {}",
                        self.layout.stencil_expansion_mm,
                        self.localizer.tr("panel-stencil-default")
                    ))
                    .size(10.5)
                    .color(self.theme.text_tertiary()),
                );
            }
        });
    }

    /// Per-aperture expansion: the global value unless the row is checked.
    ///
    /// The header is shown from a scan of the copper layers only; the row list
    /// and its name clones are built inside the body, so a collapsed header
    /// builds nothing even on a board with thousands of codes.
    fn stencil_aperture_overrides(&mut self, ui: &mut egui::Ui) {
        let any = self.board.layers.iter().any(|layer| {
            layer.kind() == LayerKind::Copper
                && matches!(
                    layer.side,
                    etcharion_model::LayerSide::Top | etcharion_model::LayerSide::Bottom
                )
                && !layer.apertures.is_empty()
        });
        if !any {
            return;
        }
        egui::CollapsingHeader::new(self.localizer.tr("panel-stencil-apertures"))
            .default_open(false)
            .show(ui, |ui| {
                egui::ScrollArea::vertical()
                    .id_salt("stencil-apertures")
                    .max_height(150.0)
                    .show(ui, |ui| {
                        let apertures = self.stencil_apertures.rows(&self.board);
                        for (index, code, layer) in apertures.iter() {
                            self.stencil_aperture_row(ui, (*index, *code), layer, *code);
                        }
                    });
            });
    }

    /// Left panel in Stencil mode: expansion, thickness and the build button.
    pub(crate) fn stencil_panel(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.strong(self.localizer.tr("mode-stencil"));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                self.panel_hide_button(ui, true);
                self.help_link(ui, windows::HelpTopic::Stencil);
            });
        });
        ui.separator();

        self.stencil_target_row(ui);

        egui::Grid::new("stencil-spec")
            .num_columns(2)
            .spacing([8.0, 3.0])
            .show(ui, |ui| {
                ui.label(self.localizer.tr("panel-expansion"));
                ui.add(
                    egui::DragValue::new(&mut self.layout.stencil_expansion_mm)
                        .speed(0.01)
                        .range(-0.1..=0.3)
                        .suffix(" mm"),
                );
                ui.end_row();

                ui.label(self.localizer.tr("panel-thickness"));
                ui.add(
                    egui::DragValue::new(&mut self.layout.stencil_thickness_mm)
                        .speed(0.01)
                        .range(0.02..=0.5)
                        .suffix(" mm"),
                );
                ui.end_row();

                ui.label(self.localizer.tr("panel-recipe-name"));
                ui.add(
                    egui::TextEdit::singleline(&mut self.recipe_name)
                        .desired_width(120.0)
                        .hint_text("—"),
                );
                ui.end_row();
            });

        self.stencil_aperture_overrides(ui);

        let mut remove = None;
        for recipe in &self.recipes.recipes {
            ui.horizontal(|ui| {
                if ui
                    .selectable_label(
                        (recipe.expansion_mm - self.layout.stencil_expansion_mm).abs() < 1e-4
                            && (recipe.thickness_mm - self.layout.stencil_thickness_mm).abs()
                                < 1e-4,
                        format!(
                            "{}  {:+.3} / {:.2}",
                            recipe.name, recipe.expansion_mm, recipe.thickness_mm
                        ),
                    )
                    .clicked()
                {
                    self.layout.stencil_expansion_mm = recipe.expansion_mm;
                    self.layout.stencil_thickness_mm = recipe.thickness_mm;
                    self.ui.stencil_overrides.clear();
                    for entry in &recipe.overrides {
                        if let Some(index) = self
                            .board
                            .layers
                            .iter()
                            .position(|layer| layer.name == entry.layer)
                        {
                            self.ui
                                .stencil_overrides
                                .insert((index, entry.code), entry.expansion_mm);
                        }
                    }
                }
                if ui.small_button("×").clicked() {
                    remove = Some(recipe.name.clone());
                }
            });
        }
        if let Some(name) = remove {
            let write = self.recipes.remove(&name);
            self.report_write(write);
        }
        if ui.button(self.localizer.tr("action-recipes")).clicked() {
            self.editors.show_recipe_editor = true;
        }

        if let Some(summary) = &self.editors.stencil {
            ui.separator();
            ui.label(format!(
                "{} {} · {}: {:.2}",
                summary.pads,
                self.localizer.tr_count("unit-pad", summary.pads as i64),
                self.localizer.tr("panel-min-area"),
                summary.min_area_ratio
            ));
            if summary.below_area > 0 || summary.below_aspect > 0 {
                ui.label(format!(
                    "{}: {} · {}: {}",
                    self.localizer.tr("panel-below-area"),
                    summary.below_area,
                    self.localizer.tr("panel-below-aspect"),
                    summary.below_aspect
                ));
            }
        }
        self.stencil_frame_card(ui);
        self.stencil_layers(ui);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn copper_apertures(count: u32) -> Board {
        let mut board = Board::new();
        for (name, side) in [
            ("F.Cu", etcharion_model::LayerSide::Top),
            ("B.Cu", etcharion_model::LayerSide::Bottom),
        ] {
            let mut layer = etcharion_model::Layer::new(name, LayerKind::Copper, side);
            for code in 1..=count {
                layer.apertures.insert(
                    code,
                    etcharion_model::Aperture {
                        code,
                        shape: etcharion_model::ApertureShape::Circle {
                            diameter: Nm::new(1_000_000),
                        },
                    },
                );
            }
            board.push(layer);
        }
        board
    }

    #[test]
    fn the_override_rows_are_reused_until_the_board_moves() {
        let board = SharedBoard::new(copper_apertures(3));
        let mut cache = StencilApertures::default();
        let first = cache.rows(&board);
        assert_eq!(first.len(), 6, "three codes on each of two copper layers");
        assert_eq!(first[0], (0, 1, "F.Cu".to_owned()), "layer then code order");
        assert_eq!(first[5], (1, 3, "B.Cu".to_owned()));
        assert_eq!(cache.built, 6, "a cold cache clones each layer name once");
        let again = cache.rows(&board);
        assert!(Arc::ptr_eq(&first, &again), "a redraw reuses the rows");
        assert_eq!(cache.built, 0, "a redraw clones nothing");

        let mut board = board;
        board.layers[0].apertures.remove(&2);
        let edited = cache.rows(&board);
        assert_eq!(edited.len(), 5, "the removed code leaves the list");
        assert_eq!(cache.built, 5, "an edit rebuilds the rows");
    }

    /// The measurement behind `docs/metrics-log.md` 0.0.768.
    ///
    /// Two copper layers with every D-code: the list the Stencil panel built on
    /// every frame, collapsed or not, against the cache. Debug figures are an
    /// upper bound; the test is ignored because the fixture is synthetic and
    /// the timing is a benchmark, not an invariant.
    #[test]
    #[ignore]
    fn a_wide_stencil_board_measures_its_override_list() {
        let shared = SharedBoard::new(copper_apertures(4_000));
        let mut samples = Vec::new();
        for _ in 0..10 {
            let start = std::time::Instant::now();
            let apertures = shared
                .layers
                .iter()
                .enumerate()
                .filter(|(_, layer)| {
                    layer.kind() == LayerKind::Copper
                        && matches!(
                            layer.side,
                            etcharion_model::LayerSide::Top | etcharion_model::LayerSide::Bottom
                        )
                })
                .flat_map(|(index, layer)| {
                    layer
                        .apertures
                        .keys()
                        .map(move |code| (index, *code, layer.name.clone()))
                })
                .collect::<Vec<_>>();
            samples.push(start.elapsed().as_secs_f64() * 1e3);
            std::hint::black_box(apertures);
        }
        samples.sort_by(f64::total_cmp);
        println!(
            "override list rebuilt, 2 x 4000 codes: median {:.3} ms",
            samples[5]
        );

        let mut cache = StencilApertures::default();
        let start = std::time::Instant::now();
        let cold = cache.rows(&shared);
        println!(
            "override list cold, 2 x 4000 codes: {:.3} ms, {} rows",
            start.elapsed().as_secs_f64() * 1e3,
            cold.len()
        );
        let mut samples = Vec::new();
        for _ in 0..10 {
            let start = std::time::Instant::now();
            let rows = cache.rows(&shared);
            samples.push(start.elapsed().as_secs_f64() * 1e3);
            std::hint::black_box(rows);
        }
        samples.sort_by(f64::total_cmp);
        println!(
            "override list warm, 2 x 4000 codes: median {:.5} ms, {} built",
            samples[5], cache.built
        );
    }
}
