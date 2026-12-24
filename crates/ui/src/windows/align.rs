//! Align layers: choose two layers, then pick one object on each.
//!
//! The reference layer keeps its place; the other layer is translated so the
//! two picked objects' bounding-box centres coincide. The dialog comes first,
//! the picks second and the right button confirms, like every other tool.

use crate::*;

/// The dialog, the chosen layers and the two picks.
#[derive(Default)]
pub(crate) struct AlignUi {
    /// Whether the layer dialog is open.
    pub(crate) open: bool,
    /// Layer whose position is authoritative.
    pub(crate) reference: Option<usize>,
    /// Layer translated onto the reference.
    pub(crate) source: Option<usize>,
    /// Object picked on the reference layer.
    pub(crate) reference_object: Option<usize>,
    /// Object picked on the source layer.
    pub(crate) source_object: Option<usize>,
}

impl Shell {
    /// Opens the dialog with the active layer as the reference.
    pub(crate) fn open_align(&mut self) {
        if self.panel_read_only() {
            return;
        }
        if self.board.layers.len() < 2 {
            self.saved = Some(self.localizer.tr("align-needs-two"));
            return;
        }
        // Choosing the command drops every other arm and what was selected
        // before it; the two objects are picked after the layers are chosen.
        self.disarm_all();
        self.clear_selection();
        let unlocked: Vec<usize> = (0..self.board.layers.len())
            .filter(|index| !self.layer_locked(*index))
            .collect();
        if unlocked.len() < 2 {
            self.saved = Some(self.localizer.tr("align-needs-two"));
            return;
        }
        let reference = self
            .active_layer
            .filter(|index| unlocked.contains(index))
            .unwrap_or(unlocked[0]);
        let source = unlocked
            .iter()
            .copied()
            .find(|index| *index != reference)
            .unwrap_or(unlocked[0]);
        self.ui.align.reference = Some(reference);
        self.ui.align.source = Some(source);
        self.ui.align.reference_object = None;
        self.ui.align.source_object = None;
        self.ui.align.open = true;
    }

    /// The dialog: reference layer, layer to move, and the start button.
    pub(crate) fn align_window(&mut self, ctx: &egui::Context) {
        let mut open = self.ui.align.open;
        let mut start = false;
        let mut cancel = false;
        let quiet = self.theme.text_tertiary();
        let layers = self
            .board
            .layers
            .iter()
            .enumerate()
            .filter(|(index, _)| !self.layer_locked(*index))
            .map(|(index, layer)| (index, layer.name.clone()))
            .collect::<Vec<_>>();
        window_above_chrome(self.localizer.tr("align-title"))
            .open(&mut open)
            .anchor(
                egui::Align2::CENTER_CENTER,
                crate::window_center_offset(&self.layout, ctx),
            )
            .default_width(392.0)
            .resizable(false)
            .show(ctx, |ui| {
                ui.set_min_width(376.0);
                egui::Grid::new("align-grid")
                    .num_columns(2)
                    .spacing([16.0, 8.0])
                    .show(ui, |ui| {
                        for (label, key, current) in [
                            (
                                "align-reference",
                                "align-reference",
                                &mut self.ui.align.reference,
                            ),
                            ("align-source", "align-source", &mut self.ui.align.source),
                        ] {
                            ui.add_sized(
                                [116.0, 26.0],
                                egui::Label::new(
                                    egui::RichText::new(self.localizer.tr(key))
                                        .size(12.0)
                                        .color(quiet),
                                ),
                            );
                            let selected = current
                                .and_then(|index| layers.iter().find(|(row, _)| *row == index))
                                .map_or_else(|| "—".to_owned(), |(_, name)| name.clone());
                            egui::ComboBox::from_id_salt(label)
                                .selected_text(egui::RichText::new(selected).size(12.0))
                                .width(200.0)
                                .show_ui(ui, |ui| {
                                    for (index, name) in &layers {
                                        ui.selectable_value(
                                            current,
                                            Some(*index),
                                            egui::RichText::new(name).size(12.0),
                                        );
                                    }
                                });
                            ui.end_row();
                        }
                    });
                ui.add_space(10.0);
                ui.label(
                    egui::RichText::new(self.localizer.tr("align-hint"))
                        .size(11.0)
                        .color(quiet),
                );
                let label = self.localizer.tr("action-pick-objects");
                let (primary, cancelled) =
                    crate::widgets::dialog_footer(ui, &self.theme, &self.localizer, &label, 132.0);
                if primary {
                    start = true;
                }
                if cancelled {
                    cancel = true;
                }
            });
        if start {
            if self.ui.align.reference.is_some()
                && self.ui.align.source.is_some()
                && self.ui.align.reference != self.ui.align.source
            {
                self.ui.align.open = false;
                self.arm_command(Command::Align);
                self.saved = Some(self.align_prompt());
            } else {
                self.saved = Some(self.localizer.tr("align-same-layer"));
            }
        }
        if cancel {
            open = false;
        }
        self.ui.align.open = open && !cancel;
    }

    /// Whether both layers have their object.
    pub(crate) fn align_ready(&self) -> bool {
        self.ui.align.reference_object.is_some()
            && self.ui.align.source_object.is_some()
            && self.ui.align.reference.is_some()
            && self.ui.align.source.is_some()
    }

    /// What the next click should pick, for the status line.
    pub(crate) fn align_prompt(&self) -> String {
        let name = |index: Option<usize>| {
            index
                .and_then(|index| self.board.layers.get(index))
                .map_or_else(String::new, |layer| layer.name.clone())
        };
        if self.ui.align.reference_object.is_none() {
            format!(
                "{} «{}»",
                self.localizer.tr("align-step-reference"),
                name(self.ui.align.reference)
            )
        } else {
            format!(
                "{} «{}»",
                self.localizer.tr("align-step-source"),
                name(self.ui.align.source)
            )
        }
    }

    /// Collects one pick: the reference object first, the source object second.
    pub(crate) fn align_pick(&mut self, hit: Hit) {
        let (Some(reference), Some(source)) = (self.ui.align.reference, self.ui.align.source)
        else {
            return;
        };
        if self.ui.align.reference_object.is_none() {
            if hit.layer != reference {
                self.saved = Some(self.align_wrong_layer(reference));
                return;
            }
            self.ui.align.reference_object = Some(hit.object);
            self.selection = Some(hit);
            self.multi_selection.clear();
            self.saved = Some(self.align_prompt());
            return;
        }
        if hit.layer != source {
            self.saved = Some(self.align_wrong_layer(source));
            return;
        }
        self.ui.align.source_object = Some(hit.object);
        let reference_hit = Hit {
            layer: reference,
            object: self.ui.align.reference_object.unwrap_or(hit.object),
        };
        self.selection = Some(hit);
        self.multi_selection = vec![reference_hit];
        self.saved = Some(self.localizer.tr("status-confirm-right"));
    }

    /// The layer name the pick was expected on.
    fn align_wrong_layer(&self, layer: usize) -> String {
        let name = self
            .board
            .layers
            .get(layer)
            .map_or_else(String::new, |row| row.name.clone());
        format!("{} «{name}»", self.localizer.tr("align-pick-on"))
    }

    /// Moves the source layer once both objects are picked.
    pub(crate) fn apply_align(&mut self) {
        if self.panel_read_only() {
            return;
        }
        let (Some(reference), Some(source), Some(reference_object), Some(source_object)) = (
            self.ui.align.reference,
            self.ui.align.source,
            self.ui.align.reference_object,
            self.ui.align.source_object,
        ) else {
            self.saved = Some(self.localizer.tr("align-pick-more"));
            return;
        };
        if self.refuse_locked(source) || self.refuse_locked(reference) {
            return;
        }
        match etcharion_ops::align_layer(
            &mut self.board,
            &mut self.history,
            source,
            reference,
            source_object,
            reference_object,
        ) {
            Ok(Some(shift)) => {
                let source_name = self.board.layers[source].name.clone();
                let reference_name = self.board.layers[reference].name.clone();
                self.finish_align();
                self.rebuild();
                self.saved = Some(format!(
                    "{source_name} → {reference_name} · Δ {:.3} × {:.3} mm",
                    shift.dx.to_mm(),
                    shift.dy.to_mm()
                ));
            }
            Ok(None) => {
                self.finish_align();
                self.refresh_overlay();
                self.saved = Some(self.localizer.tr("align-already"));
            }
            Err(error) => {
                self.saved = Some(format!("align: {error}"));
            }
        }
    }

    /// Drops the picks and their frames.
    fn finish_align(&mut self) {
        self.ui.align.reference_object = None;
        self.ui.align.source_object = None;
        self.selection = None;
        self.multi_selection.clear();
    }
}
