//! Property editors for a layer and for the selected object.
//!
//! Everything here is a command: the widget returns a new value, the shell
//! applies it through `etcharion_ops`, and the change lands in the undo history
//! like any other edit. A property field that cannot be undone would be the one
//! thing the user cannot take back.

use super::*;
use etcharion_model::{LayerKind, LayerSide};

impl Shell {
    /// Layer and object index of the current selection.
    pub(crate) fn selection_targets(&self) -> Option<(usize, usize)> {
        self.selection.map(|hit| (hit.layer, hit.object))
    }

    /// Every selected object as `(layer, object)`, primary first.
    ///
    /// Multi-selection can span layers, so commands that move geometry take the
    /// list rather than a single layer.
    pub(crate) fn selection_list(&self) -> Vec<(usize, usize)> {
        let mut hits = self.multi_selection.clone();
        if let Some(hit) = self.selection
            && !hits.contains(&hit)
        {
            hits.push(hit);
        }
        hits.into_iter()
            .map(|hit| (hit.layer, hit.object))
            .collect()
    }

    /// Whether the point lands on an object that is already selected.
    pub(crate) fn over_selection(&self, world: [f32; 2]) -> bool {
        self.pick_hits(world)
            .iter()
            .any(|hit| self.multi_selection.contains(hit) || Some(*hit) == self.selection)
    }

    /// Centre of the bounds that enclose every selected object.
    pub(crate) fn pivot_of_selection(&self, targets: &[(usize, usize)]) -> Point {
        let mut min = (i64::MAX, i64::MAX);
        let mut max = (i64::MIN, i64::MIN);
        for &(layer, object) in targets {
            let Some(bounds) = self
                .board
                .layers
                .get(layer)
                .and_then(|l| l.objects.get(object).map(|o| l.object_bounds(o)))
                .flatten()
            else {
                continue;
            };
            min.0 = min.0.min(bounds.min().x.get());
            min.1 = min.1.min(bounds.min().y.get());
            max.0 = max.0.max(bounds.max().x.get());
            max.1 = max.1.max(bounds.max().y.get());
        }
        if min.0 > max.0 {
            return Point::ORIGIN;
        }
        Point::new(
            Nm::new(min.0 + (max.0 - min.0) / 2),
            Nm::new(min.1 + (max.1 - min.1) / 2),
        )
    }

    /// Name, purpose and side of the layer under the selection.
    pub(crate) fn layer_properties(&mut self, ui: &mut egui::Ui) {
        let Some(index) = self
            .selection
            .map(|hit| hit.layer)
            .or_else(|| self.target_layer())
        else {
            return;
        };
        let Some(layer) = self.board.layers.get(index) else {
            return;
        };
        let mut name_state = layer.name.clone();
        let mut kind_state = layer.kind;
        let mut side_state = layer.side;
        let mut apply = false;

        ui.separator();
        ui.collapsing(self.localizer.tr("prop-layer"), |ui| {
            let id = egui::Id::new(("layer-name", index));
            let mut buffer = ui
                .data(|data| data.get_temp::<String>(id))
                .unwrap_or_else(|| name_state.clone());
            ui.horizontal(|ui| {
                ui.label(self.localizer.tr("prop-layer-name"));
                ui.add(
                    egui::TextEdit::singleline(&mut buffer)
                        .desired_width(ui.available_width() - 60.0),
                );
            });
            ui.data_mut(|data| data.insert_temp(id, buffer.clone()));

            egui::ComboBox::from_id_salt("layer-kind")
                .selected_text(self.localizer.tr(kind_key(kind_state)))
                .show_ui(ui, |ui| {
                    for kind in KIND_CHOICES {
                        ui.selectable_value(
                            &mut kind_state,
                            kind,
                            self.localizer.tr(kind_key(kind)),
                        );
                    }
                });
            egui::ComboBox::from_id_salt("layer-side")
                .selected_text(self.localizer.tr(side_key(side_state)))
                .show_ui(ui, |ui| {
                    for side in SIDE_CHOICES {
                        ui.selectable_value(
                            &mut side_state,
                            side,
                            self.localizer.tr(side_key(side)),
                        );
                    }
                });
            if ui.button(self.localizer.tr("prop-apply")).clicked() {
                name_state = buffer;
                apply = true;
            }
        });

        if apply
            && let Err(error) = etcharion_ops::set_layer_properties(
                &mut self.board,
                &mut self.history,
                index,
                &name_state,
                kind_state,
                side_state,
            )
        {
            self.saved = Some(format!("layer: {error}"));
        }
    }

    /// Aperture and polarity of the selected object.
    pub(crate) fn object_properties(&mut self, ui: &mut egui::Ui) {
        let Some(hit) = self.selection else {
            return;
        };
        let Some(layer) = self.board.layers.get(hit.layer) else {
            return;
        };
        let Some(object) = layer.objects.get(hit.object) else {
            return;
        };
        let codes = layer.apertures.keys().copied().collect::<Vec<_>>();
        if codes.is_empty() && object.kind != ObjectKind::Flash {
            return;
        }
        let mut aperture = object.aperture;
        let mut negative = object.clear;
        let mut aperture_changed = false;
        let mut polarity_changed = false;

        ui.separator();
        ui.collapsing(self.localizer.tr("prop-object"), |ui| {
            egui::ComboBox::from_id_salt("object-aperture")
                .selected_text(format!("D{aperture}"))
                .show_ui(ui, |ui| {
                    for code in &codes {
                        if ui
                            .selectable_value(&mut aperture, *code, format!("D{code}"))
                            .changed()
                        {
                            aperture_changed = true;
                        }
                    }
                });
            polarity_changed = ui
                .checkbox(&mut negative, self.localizer.tr("prop-negative"))
                .changed();
        });

        if aperture_changed
            && etcharion_ops::set_object_aperture(
                &mut self.board,
                &mut self.history,
                hit.layer,
                hit.object,
                aperture,
            )
            .is_ok()
        {
            self.rebuild();
        }
        if polarity_changed
            && etcharion_ops::set_object_polarity(
                &mut self.board,
                &mut self.history,
                hit.layer,
                hit.object,
                negative,
            )
            .is_ok()
        {
            self.rebuild();
        }
    }
}

/// Draws a layer visibility dot and reports a click.
pub(crate) fn visibility_toggle(ui: &mut egui::Ui, colour: egui::Color32, visible: bool) -> bool {
    let (rect, response) = ui.allocate_exact_size(egui::vec2(9.0, 9.0), egui::Sense::click());
    if visible {
        ui.painter().circle_filled(rect.center(), 3.5, colour);
    } else {
        ui.painter().circle_stroke(
            rect.center(),
            3.0,
            egui::Stroke::new(1.0, colour.gamma_multiply(0.5)),
        );
    }
    response.clicked()
}

/// The net editor of one component pin.
pub(crate) fn pin_net_editor(
    ui: &mut egui::Ui,
    theme: Theme,
    localizer: &Localizer,
    pin: &mut etcharion_model::ComponentPin,
) {
    let mut net = pin.net.clone().unwrap_or_default();
    ui.separator();
    ui.label(
        egui::RichText::new(localizer.tr("panel-pin-net").to_uppercase())
            .size(9.0)
            .color(theme.text_tertiary()),
    );
    if ui
        .add(egui::TextEdit::singleline(&mut net).desired_width(ui.available_width()))
        .changed()
    {
        let trimmed = net.trim();
        pin.net = if trimmed.is_empty() {
            None
        } else {
            Some(trimmed.to_owned())
        };
    }
    if ui.button(localizer.tr("action-clear")).clicked() {
        pin.net = None;
    }
}

const KIND_CHOICES: [LayerKind; 8] = [
    LayerKind::Copper,
    LayerKind::SolderMask,
    LayerKind::Silkscreen,
    LayerKind::Paste,
    LayerKind::Drill,
    LayerKind::Outline,
    LayerKind::Mechanical,
    LayerKind::Other,
];

const SIDE_CHOICES: [LayerSide; 4] = [
    LayerSide::Top,
    LayerSide::Bottom,
    LayerSide::Inner,
    LayerSide::None,
];

fn kind_key(kind: LayerKind) -> &'static str {
    match kind {
        LayerKind::Copper => "layer-kind-copper",
        LayerKind::SolderMask => "layer-kind-mask",
        LayerKind::Silkscreen => "layer-kind-silk",
        LayerKind::Paste => "layer-kind-paste",
        LayerKind::Drill => "layer-kind-drill",
        LayerKind::Outline => "layer-kind-outline",
        LayerKind::Mechanical => "layer-kind-mechanical",
        LayerKind::Other => "layer-kind-other",
    }
}

fn side_key(side: LayerSide) -> &'static str {
    match side {
        LayerSide::Top => "layer-side-top",
        LayerSide::Bottom => "layer-side-bottom",
        LayerSide::Inner => "layer-side-inner",
        LayerSide::None => "layer-side-none",
    }
}
