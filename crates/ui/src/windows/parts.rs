//! Parts: the placed components and the footprint library.
//!
//! The Component mode used to own this column; the pipeline is CAM → DFM →
//! Panel → Stencil, and placement is a CAM job, so the list is a window opened
//! from Tools instead of a mode of its own. Picking a part here shows its pins
//! and lets the inspector edit a pin's net, which is what the mode did.

use crate::*;
use etcharion_model::LibraryKind;

/// Deletes the part at `index` through the component-only seam.
///
/// The revision every per-board cache keys on stays put: a part is not
/// artwork, so the pads, the traces, the scene and the net answers are the same
/// before and after. Returns whether the list changed; an index past the end is
/// a no-op.
pub(crate) fn delete_part(
    board: &mut crate::shared::SharedBoard,
    history: &mut etcharion_ops::History,
    index: usize,
) -> bool {
    board.edit_components(|board| etcharion_ops::delete_component(board, history, index))
}

impl Shell {
    /// Deletes the selected part, clears the selection and leaves layers alone.
    ///
    /// The deletion goes through [`delete_part`], so it adds no geometry
    /// revision and no cache is rebuilt; only the Parts row and the overlay the
    /// selection framed go away. Undo reinserts the same component through the
    /// ordinary history path.
    pub(crate) fn delete_selected_part(&mut self) -> bool {
        let Some(index) = self.editors.component_selection else {
            return false;
        };
        if self.panel_read_only() {
            return false;
        }
        let deleted = delete_part(&mut self.board, &mut self.history, index);
        if deleted {
            self.editors.component_selection = None;
            self.editors.selected_pin = None;
            self.refresh_overlay();
        }
        deleted
    }

    /// Draws the window while it is open.
    pub(crate) fn parts_window(&mut self, ctx: &egui::Context) {
        let mut open = self.ui.parts_open;
        let height = (ctx.content_rect().height() - 180.0).clamp(360.0, 620.0);
        egui::Window::new(self.localizer.tr("parts-title"))
            .open(&mut open)
            .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
            .fixed_size(egui::vec2(540.0, height))
            .collapsible(false)
            .resizable(false)
            .show(ctx, |ui| {
                let content = (height - 40.0).max(300.0);
                let body = (content - 96.0).max(160.0);
                ui.set_min_size(egui::vec2(520.0, content));
                self.parts_head(ui);
                ui.add_space(4.0);
                ui.scope(|ui| {
                    ui.set_min_height(body);
                    self.parts_body(ui, body);
                });
                ui.add_space(4.0);
                self.parts_actions(ui);
            });
        self.ui.parts_open = open;
    }

    fn parts_head(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.label(
                egui::RichText::new(format!("{}", self.board.components.len()))
                    .size(12.0)
                    .monospace()
                    .color(self.theme.text_secondary()),
            );
            ui.label(
                egui::RichText::new(self.localizer.tr("panel-placed"))
                    .size(9.5)
                    .color(self.theme.text_tertiary()),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.button(self.localizer.tr("action-add-sample")).clicked() {
                    let pads = [
                        etcharion_ops::FootprintPad {
                            x_nm: -500_000,
                            y_nm: 0,
                            diameter_nm: 600_000,
                        },
                        etcharion_ops::FootprintPad {
                            x_nm: 500_000,
                            y_nm: 0,
                            diameter_nm: 600_000,
                        },
                    ];
                    let id = self.add_footprint_item("0603", &pads);
                    self.editors.library_selection = Some(id);
                    self.editors.component_selection = None;
                }
                if ui
                    .button(self.localizer.tr("action-new-footprint"))
                    .clicked()
                {
                    self.editors.show_footprint_editor = true;
                }
            });
        });
    }

    /// The placed parts and the footprint library, in one scrolling column.
    fn parts_body(&mut self, ui: &mut egui::Ui, height: f32) {
        egui::ScrollArea::vertical()
            .id_salt("parts-window")
            .max_height(height)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                if self.board.components.is_empty() {
                    ui.weak(self.localizer.tr("panel-no-components"));
                } else {
                    for (index, component) in self.board.components.iter().enumerate() {
                        let selected = self.editors.component_selection == Some(index);
                        let label = format!("{}  {}", component.reference, component.value);
                        if ui.selectable_label(selected, label).clicked() {
                            self.editors.component_selection = Some(index);
                            self.editors.selected_pin = None;
                            self.editors.library_selection = None;
                        }
                    }
                }
                ui.separator();
                let needle = widgets::library_search(ui, &self.localizer);
                ui.separator();
                let items = self
                    .board
                    .library
                    .by_kind(LibraryKind::Part)
                    .into_iter()
                    .filter(|item| widgets::item_matches(item, &needle))
                    .map(|item| (item.id.clone(), item.name.clone()))
                    .collect::<Vec<_>>();
                if items.is_empty() {
                    ui.weak(self.localizer.tr("panel-empty-library"));
                    return;
                }
                if let Some(id) =
                    widgets::library_list(ui, &items, self.editors.library_selection.as_deref())
                {
                    self.editors.library_selection = Some(id);
                    self.editors.component_selection = None;
                }
            });
    }

    fn parts_actions(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            let item = self
                .editors
                .library_selection
                .as_ref()
                .and_then(|id| self.board.library.get(id))
                .map(|item| item.name.clone());
            let label = format!(
                "{} {}",
                self.localizer.tr("action-apply"),
                item.as_deref().unwrap_or("")
            );
            if ui
                .add_enabled(
                    item.is_some(),
                    egui::Button::new(label.trim_end().to_owned()),
                )
                .on_hover_text(self.localizer.tr("parts-place-hint"))
                .clicked()
            {
                self.apply_library_item();
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.button(self.localizer.tr("aperture-close")).clicked() {
                    self.ui.parts_open = false;
                }
            });
        });
    }
}

#[cfg(test)]
mod tests {
    use super::super::quick::create_quick_part;
    use super::*;
    use etcharion_model::{
        Aperture, ApertureShape, Board, Layer, LayerKind, LayerSide, Nm, ObjectKind, Point,
    };

    /// A board with one copper layer and one pad.
    fn padded_board() -> Board {
        let mut layer = Layer::new("F.Cu", LayerKind::Copper, LayerSide::Top);
        layer.apertures.insert(
            10,
            Aperture {
                code: 10,
                shape: ApertureShape::Circle {
                    diameter: Nm::new(1_000_000),
                },
            },
        );
        layer.add_object(
            ObjectKind::Flash,
            10,
            Nm::ZERO,
            &[Point::new(Nm::new(1_000_000), Nm::new(2_000_000))],
            &[],
        );
        let mut board = Board::new();
        board.push(layer);
        board
    }

    #[test]
    fn deleting_a_part_leaves_the_revision_and_the_pad_alone() {
        let mut board = crate::shared::SharedBoard::new(padded_board());
        let mut history = etcharion_ops::History::new(8);
        let revision = board.revision();
        let index = create_quick_part(&mut board, &mut history, &[(0, 0)], LayerSide::Top, "R1")
            .expect("one pad makes a part");
        let pad = board.layers[0].objects[0];

        assert!(delete_part(&mut board, &mut history, index));
        assert!(board.components.is_empty(), "the row and its label go");
        assert_eq!(
            board.revision(),
            revision,
            "no per-board cache keys on a component removal"
        );
        assert_eq!(board.layers[0].objects[0], pad, "the pad stays a pad");

        history.undo(&mut board);
        assert_eq!(board.components.len(), 1, "undo restores the part");
        assert_eq!(board.components[0].reference, "R1");
        history.redo(&mut board);
        assert!(board.components.is_empty(), "redo removes it again");
    }

    #[test]
    fn deleting_a_stale_index_changes_nothing() {
        let mut board = crate::shared::SharedBoard::new(padded_board());
        let mut history = etcharion_ops::History::new(8);
        assert!(!delete_part(&mut board, &mut history, 3));
        assert!(board.components.is_empty());
        assert_eq!(history.depth(), 0, "no undo step for a no-op");
    }
}
