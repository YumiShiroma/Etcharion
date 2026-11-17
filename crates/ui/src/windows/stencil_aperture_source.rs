//! The source column of the stencil paste editor.

use super::stencil_paste::{PasteScope, PasteSelect, ShowPads};
use super::stencil_shape::{shape_summary, stencil_choices};
use super::stencil_widgets::{BODY_SIZE, caption, chips, field, line_button, plain_card, section};
use crate::*;
use etcharion_model::{ApertureShape, LayerSide};

impl Shell {
    /// The size of the opening the editor was built from, in millimetres.
    ///
    /// A copper pad has one, and a paste opening carried in from a library or a
    /// previous edit has its own: showing a dash for it read as missing data.
    pub(super) fn source_size_mm(&self) -> Option<(f64, f64)> {
        let (index, object) = self.paste_source().or_else(|| self.selected_paste())?;
        let layer = self.board.layers.get(index)?;
        let code = layer.objects.get(object)?.aperture;
        aperture_size_mm(layer, code)
    }

    /// How many flashes on a layer share the edited aperture.
    ///
    /// "All with this aperture" applies to every one of them, so the count is
    /// what Apply will touch; it is the same selection `editing_positions`
    /// writes.
    pub(super) fn aperture_flash_count(&self, index: usize, code: u32) -> usize {
        let Some(layer) = self.board.layers.get(index) else {
            return 0;
        };
        let codes = self.similar_codes(index, code);
        layer
            .objects
            .iter()
            .filter(|object| object.kind == ObjectKind::Flash && codes.contains(&object.aperture))
            .count()
    }

    /// The left column: source, pads and the selected-pad card.
    pub(super) fn stencil_source_rows(&mut self, ui: &mut egui::Ui) {
        let source = self.stencil_source_info();
        section(
            ui,
            self.theme,
            &self.localizer.tr("stencil-paste-design-source"),
        );
        match &source {
            Some((_, name, code, _)) => field(ui, self.theme, name, &format!("D{code}")),
            None => caption(
                ui,
                self.theme,
                &self.localizer.tr("stencil-paste-no-pad"),
                BODY_SIZE,
            ),
        }
        self.stencil_select_chips(ui);
        ui.add_space(8.0);
        section(
            ui,
            self.theme,
            &self.localizer.tr("stencil-paste-design-pads"),
        );
        self.stencil_show_chips(ui);
        self.stencil_show_count(ui);
        ui.add_space(8.0);
        self.stencil_selected_card(ui, &source);
        ui.add_space(8.0);
        section(
            ui,
            self.theme,
            &self.localizer.tr("stencil-paste-design-apply-to"),
        );
        self.stencil_scope_chips(ui);
        self.stencil_scope_count(ui);
    }

    /// How many openings the chosen show mode draws.
    ///
    /// Only the primary opening carries dimensions, so the count is what says
    /// the other three exist and will take the same numbers.
    fn stencil_show_count(&mut self, ui: &mut egui::Ui) {
        let openings = match self.ui.stencil_paste.show {
            ShowPads::Single => return,
            ShowPads::PairX | ShowPads::PairY => 2,
            ShowPads::Quad => 4,
        };
        ui.label(
            egui::RichText::new(format!(
                "{}: {openings}",
                self.localizer.tr("stencil-paste-openings")
            ))
            .size(9.5)
            .color(self.theme.text_tertiary()),
        );
    }

    /// How many openings `Apply` will touch in the "all with aperture" scope.
    fn stencil_scope_count(&mut self, ui: &mut egui::Ui) {
        if self.ui.stencil_paste.scope != PasteScope::Aperture {
            return;
        }
        let Some((index, _, code, _)) = self.stencil_source_info() else {
            return;
        };
        let count = self.aperture_flash_count(index, code);
        ui.label(
            egui::RichText::new(format!(
                "{}: {count}",
                self.localizer.tr("stencil-paste-openings")
            ))
            .size(9.5)
            .color(self.theme.text_tertiary()),
        );
    }

    /// The source's layer index and name, its D-code and its shape.
    fn stencil_source_info(&self) -> Option<(usize, String, u32, Option<ApertureShape>)> {
        self.selected_paste()
            .or_else(|| self.paste_source())
            .map(|(index, object)| {
                let layer = &self.board.layers[index];
                let code = layer.objects[object].aperture;
                let shape = layer
                    .apertures
                    .get(&code)
                    .map(|aperture| aperture.shape.clone());
                (index, layer.name.clone(), code, shape)
            })
    }

    /// Graphic, Footprint or Library.
    fn stencil_select_chips(&mut self, ui: &mut egui::Ui) {
        let options = [
            (PasteSelect::Graphic, "stencil-paste-design-graphic"),
            (PasteSelect::Footprint, "stencil-paste-design-footprint"),
            (PasteSelect::Library, "stencil-paste-design-library"),
        ]
        .map(|(mode, key)| (self.localizer.tr(key), self.ui.stencil_paste.select == mode))
        .to_vec();
        if let Some(index) = chips(ui, self.theme, &options) {
            self.ui.stencil_paste.select = [
                PasteSelect::Graphic,
                PasteSelect::Footprint,
                PasteSelect::Library,
            ][index];
        }
    }

    /// Single, Pair X, Pair Y or Quad.
    fn stencil_show_chips(&mut self, ui: &mut egui::Ui) {
        let options = [
            (ShowPads::Single, "stencil-paste-design-show-single"),
            (ShowPads::PairX, "stencil-paste-pair-x"),
            (ShowPads::PairY, "stencil-paste-pair-y"),
            (ShowPads::Quad, "stencil-paste-quad"),
        ]
        .map(|(mode, key)| (self.localizer.tr(key), self.ui.stencil_paste.show == mode))
        .to_vec();
        if let Some(index) = chips(ui, self.theme, &options) {
            self.ui.stencil_paste.show = [
                ShowPads::Single,
                ShowPads::PairX,
                ShowPads::PairY,
                ShowPads::Quad,
            ][index];
        }
    }

    /// This pad or every pad with the aperture.
    fn stencil_scope_chips(&mut self, ui: &mut egui::Ui) {
        let options = [
            (PasteScope::Single, "stencil-paste-design-scope-single"),
            (PasteScope::Aperture, "stencil-paste-design-scope-all"),
        ]
        .map(|(scope, key)| (self.localizer.tr(key), self.ui.stencil_paste.scope == scope))
        .to_vec();
        if let Some(index) = chips(ui, self.theme, &options) {
            self.ui.stencil_paste.scope = [PasteScope::Single, PasteScope::Aperture][index];
        }
    }

    /// The selected-pad card: shape summary and the paste target line.
    fn stencil_selected_card(
        &mut self,
        ui: &mut egui::Ui,
        source: &Option<(usize, String, u32, Option<ApertureShape>)>,
    ) {
        let title = self.localizer.tr("stencil-paste-design-selected");
        let summary = source.as_ref().and_then(|(_, _, code, shape)| {
            shape
                .as_ref()
                .map(|shape| format!("D{code} · {}", shape_summary(shape)))
        });
        let target = self.stencil_target_text();
        plain_card(ui, self.theme, |ui| {
            caption(ui, self.theme, &title, 9.5);
            match &summary {
                Some(summary) => {
                    ui.add_space(3.0);
                    ui.label(
                        egui::RichText::new(summary)
                            .size(12.0)
                            .monospace()
                            .color(self.theme.text()),
                    );
                }
                None => caption(
                    ui,
                    self.theme,
                    &self.localizer.tr("stencil-paste-no-pad"),
                    9.5,
                ),
            }
            ui.add_space(4.0);
            let response = line_button(ui, self.theme, &target);
            egui::Popup::menu(&response)
                .kind(egui::PopupKind::Tooltip)
                .show(|ui| self.stencil_target_menu(ui));
        });
    }

    /// The line under the selected pad, for example `F.Paste → новый слой Stencil_1`.
    fn stencil_target_text(&self) -> String {
        let side = self
            .source_flash()
            .map_or(LayerSide::Top, |(index, _)| self.board.layers[index].side);
        let paste = match side {
            LayerSide::Bottom => "B.Paste",
            _ => "F.Paste",
        };
        match self
            .ui
            .stencil_paste
            .target
            .and_then(|index| self.board.layers.get(index))
        {
            Some(layer) => format!("{paste} {} {}", crate::fonts::ICON_ARROW_RIGHT, layer.name),
            None => format!(
                "{paste} {} {} {}",
                crate::fonts::ICON_ARROW_RIGHT,
                self.localizer.tr("stencil-paste-design-new-layer"),
                self.ui.stencil_paste.new_name
            ),
        }
    }

    /// The popup that chooses a target paste layer or names a new one.
    fn stencil_target_menu(&mut self, ui: &mut egui::Ui) {
        ui.set_min_width(210.0);
        if ui
            .selectable_label(
                self.ui.stencil_paste.target.is_none(),
                self.localizer.tr("stencil-paste-new-layer"),
            )
            .clicked()
        {
            self.ui.stencil_paste.target = None;
            ui.close();
        }
        for index in self.paste_layers() {
            let name = self.board.layers[index].name.clone();
            if ui
                .selectable_label(self.ui.stencil_paste.target == Some(index), name)
                .clicked()
            {
                self.ui.stencil_paste.target = Some(index);
                ui.close();
            }
        }
        ui.separator();
        caption(
            ui,
            self.theme,
            &self.localizer.tr("stencil-paste-design-new-name"),
            9.5,
        );
        ui.add(
            egui::TextEdit::singleline(&mut self.ui.stencil_paste.new_name).desired_width(180.0),
        );
    }

    /// The library shape chooser, drawn as the Shape row of the right card.
    pub(super) fn stencil_library_menu(&mut self, ui: &mut egui::Ui) {
        let choices = stencil_choices(self);
        let selected = self
            .ui
            .stencil_paste
            .library_index
            .min(choices.len().saturating_sub(1));
        let label = choices.get(selected).map_or_else(
            || self.localizer.tr("stencil-paste-design-library-empty"),
            |(name, _)| name.clone(),
        );
        let response = super::stencil_widgets::menu_field(
            ui,
            self.theme,
            &self.localizer.tr("stencil-paste-design-shape"),
            &label,
            false,
        );
        egui::Popup::menu(&response)
            .kind(egui::PopupKind::Tooltip)
            .show(|ui| {
                ui.set_min_width(220.0);
                for (index, (name, shape)) in choices.iter().enumerate() {
                    if ui.selectable_label(selected == index, name).clicked() {
                        self.ui.stencil_paste.library_index = index;
                        self.ui.stencil_paste.library_shape = Some(shape.clone());
                        ui.close();
                    }
                }
            });
    }
}

/// The size of an aperture's outline, in millimetres.
///
/// The outline is what the pad or the opening looks like, so its extents are its
/// size; a macro with no outline has none to report.
pub(super) fn aperture_size_mm(layer: &etcharion_model::Layer, code: u32) -> Option<(f64, f64)> {
    let rings = layer.apertures.get(&code)?.shape.outline()?;
    let mut min = (i64::MAX, i64::MAX);
    let mut max = (i64::MIN, i64::MIN);
    for point in rings.iter().flatten() {
        min = (min.0.min(point.x.get()), min.1.min(point.y.get()));
        max = (max.0.max(point.x.get()), max.1.max(point.y.get()));
    }
    (min.0 <= max.0).then(|| {
        (
            Nm::new(max.0 - min.0).to_mm(),
            Nm::new(max.1 - min.1).to_mm(),
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use etcharion_model::{Aperture, ApertureShape, Deg, Layer, LayerKind, LayerSide, Nm};

    #[test]
    fn a_pads_size_is_its_aperture_outline() {
        let mut layer = Layer::new("pad", LayerKind::Paste, LayerSide::Top);
        layer.apertures.insert(
            4,
            Aperture {
                code: 4,
                shape: ApertureShape::Rectangle {
                    width: Nm::new(600_000),
                    height: Nm::new(400_000),
                    rotation: Deg::ZERO,
                    corner: etcharion_model::CornerStyle::Square,
                    mirror: etcharion_model::Mirror::None,
                    corner_size: Nm::ZERO,
                },
            },
        );
        assert_eq!(aperture_size_mm(&layer, 4), Some((0.6, 0.4)));
        // A code the layer does not define has no size to show.
        assert_eq!(aperture_size_mm(&layer, 9), None);
    }
}
