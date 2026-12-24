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
#[cfg(test)]
pub(crate) fn delete_part(
    board: &mut crate::shared::SharedBoard,
    history: &mut etcharion_ops::History,
    index: usize,
) -> bool {
    board.edit_components(|board| etcharion_ops::delete_component(board, history, index))
}

/// Removes every named component in one undo step and returns how many went.
pub(crate) fn delete_parts(
    board: &mut crate::shared::SharedBoard,
    history: &mut etcharion_ops::History,
    indices: &[usize],
) -> usize {
    board.edit_components(|board| etcharion_ops::delete_components(board, history, indices))
}

/// Adds a part index to the set, or takes it back out.
///
/// The set is kept sorted and without duplicates, so the confirm order and the
/// status count do not depend on the click order.
pub(crate) fn toggle_part_pick(picks: &mut Vec<usize>, index: usize) {
    match picks.binary_search(&index) {
        Ok(position) => {
            picks.remove(position);
        }
        Err(position) => picks.insert(position, index),
    }
}

/// The label of one placed part in the window's list.
fn part_label(component: &etcharion_model::Component) -> String {
    format!("{}  {}", component.reference, component.value)
}

impl Shell {
    /// The component a picked pad belongs to, if the pin sits on it.
    ///
    /// A part is not in the board's pick index, so a canvas click arrives as a
    /// flash. Its centre is the pin a quick part recorded; matching that point
    /// and the layer's side names the part without a second pick index.
    pub(crate) fn part_at_hit(&self, hit: Hit) -> Option<usize> {
        let layer = self.board.layers.get(hit.layer)?;
        let object = layer.objects.get(hit.object)?;
        let point = layer.object_points(object).first().copied()?;
        self.board.components.iter().position(|component| {
            component.side == layer.side && component.pins.iter().any(|pin| pin.position == point)
        })
    }

    /// Adds a part to the armed DeletePart set, or takes it back out.
    pub(crate) fn toggle_part_pick(&mut self, index: usize) {
        toggle_part_pick(&mut self.editors.part_picks, index);
        self.refresh_overlay();
    }

    /// Deletes the collected parts as one undo step.
    ///
    /// The revision and the scene stay put: a part is not artwork, so the pads
    /// it was built from keep their flashes. Undo reinserts every component at
    /// its original index through the ordinary history path.
    pub(crate) fn delete_selected_parts(&mut self) -> bool {
        if self.panel_read_only() {
            return false;
        }
        let picks = std::mem::take(&mut self.editors.part_picks);
        if picks.is_empty() {
            return false;
        }
        let deleted = delete_parts(&mut self.board, &mut self.history, &picks);
        if deleted == 0 {
            return false;
        }
        if self
            .editors
            .component_selection
            .is_some_and(|index| picks.contains(&index))
        {
            self.editors.component_selection = None;
            self.editors.selected_pin = None;
        }
        self.saved = Some(
            self.localizer
                .tr_args("status-parts-deleted", &[("count", deleted.to_string())]),
        );
        self.refresh_overlay();
        true
    }

    /// Draws the window while it is open.
    ///
    /// Stencil has no parts: the list cannot open there, so its rows cannot
    /// put a component into the selection either.
    pub(crate) fn parts_window(&mut self, ctx: &egui::Context) {
        if self.mode == Mode::Stencil {
            self.ui.parts_open = false;
            return;
        }
        let mut open = self.ui.parts_open;
        let area = crate::window_area(&self.layout, ctx);
        let height = crate::window_height(area.height(), 360.0, 620.0);
        window_above_chrome(self.localizer.tr("parts-title"))
            .open(&mut open)
            .anchor(
                egui::Align2::CENTER_CENTER,
                crate::window_center_offset(&self.layout, ctx),
            )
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
                    .size(10.5)
                    .color(self.theme.text_tertiary()),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui
                    .button(self.localizer.tr("action-new-footprint"))
                    .clicked()
                {
                    self.editors.show_footprint_editor = true;
                }
                if ui.button(self.localizer.tr("action-symbols")).clicked() {
                    self.editors.show_symbol_editor = true;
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
                    let title = self.localizer.tr("panel-no-components");
                    let body = self.localizer.tr("parts-empty-placed-body");
                    crate::ui_kit::empty_state(ui, self.theme, &title, &body, 104.0, None);
                } else {
                    // A list of every placed part is built as its visible band
                    // and two spacers, like the dock's tables: a 10 000-part
                    // board lays out the thirty rows a viewport shows instead
                    // of all of them, and formats a label only for those.
                    let rows = self.board.components.len();
                    let pitch = ui.spacing().interact_size.y + ui.spacing().item_spacing.y;
                    let range = crate::panels::list_band(ui, pitch, rows);
                    ui.add_space(range.start as f32 * pitch);
                    for index in range.clone() {
                        let selected = self.editors.component_selection == Some(index)
                            || self.editors.part_picks.contains(&index);
                        let label = part_label(&self.board.components[index]);
                        if ui.selectable_label(selected, label).clicked() {
                            if self.pending == Some(Pending::DeletePart) {
                                self.toggle_part_pick(index);
                            } else {
                                self.editors.component_selection = Some(index);
                                self.editors.selected_pin = None;
                                self.editors.library_selection = None;
                            }
                        }
                    }
                    ui.add_space((rows - range.end) as f32 * pitch);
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
                    let title = self.localizer.tr("panel-empty-library");
                    let body = self.localizer.tr("parts-library-empty-body");
                    crate::ui_kit::empty_state(
                        ui,
                        self.theme,
                        &title,
                        &body,
                        (height - 190.0).max(96.0),
                        None,
                    );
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
            let selected = self.editors.library_selection.as_ref().and_then(|id| {
                self.board
                    .library
                    .get(id)
                    .filter(|item| item.kind == LibraryKind::Part)
                    .map(|item| (id.clone(), item.name.clone()))
            });
            let label = match &selected {
                Some((_, name)) => {
                    format!("{} {name}", self.localizer.tr("action-place"))
                }
                None => self.localizer.tr("action-place"),
            };
            let button = ui.add_enabled(selected.is_some(), egui::Button::new(label));
            let clicked = if selected.is_some() {
                button
                    .on_hover_text(self.localizer.tr("parts-place-hint"))
                    .clicked()
            } else {
                button
                    .on_disabled_hover_text(self.localizer.tr("parts-place-needs-item"))
                    .clicked()
            };
            if clicked && let Some((id, _)) = selected {
                self.arm_library_place(Some(id), "parts-place-needs-item");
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

    fn many_parts(count: usize) -> Vec<etcharion_model::Component> {
        (0..count)
            .map(|index| {
                etcharion_model::Component::new(
                    format!("R{index}"),
                    "10k 1% resistor",
                    "0603_R",
                    etcharion_model::LayerSide::Top,
                    etcharion_model::Point::ORIGIN,
                    etcharion_model::Deg::ZERO,
                )
            })
            .collect()
    }

    #[test]
    fn a_long_parts_list_builds_only_the_rows_its_viewport_shows() {
        let parts = many_parts(10_000);
        let mut harness = egui_kittest::Harness::new_ui_state(
            |ui, built: &mut usize| {
                ui.set_clip_rect(egui::Rect::from_min_size(
                    egui::pos2(0.0, 0.0),
                    egui::vec2(520.0, 524.0),
                ));
                *built = crate::panels::list_band(ui, 20.0, parts.len()).len();
            },
            0usize,
        );
        harness.run();
        let built = *harness.state();
        assert!(
            built <= 31,
            "a 524-point viewport at a 20-point pitch builds its band, not {built} rows"
        );
        assert!(built >= 26, "the band covers the viewport, built {built}");
    }

    /// The measurement behind `docs/metrics-log.md` 0.0.765.
    ///
    /// A synthetic 10 000-part list: the label every row formatted per frame
    /// before the band, against the band the 524-point viewport shows. Debug
    /// figures are an upper bound; the test is ignored because the fixture is
    /// synthetic and the timing is a benchmark, not an invariant.
    #[test]
    #[ignore]
    fn a_large_parts_list_measures_its_labels() {
        let parts = many_parts(10_000);
        let mut samples = Vec::new();
        for _ in 0..10 {
            let start = std::time::Instant::now();
            let mut bytes = 0;
            for component in &parts {
                bytes += part_label(component).len();
            }
            samples.push(start.elapsed().as_secs_f64() * 1e3);
            std::hint::black_box(bytes);
        }
        samples.sort_by(f64::total_cmp);
        println!(
            "all labels, 10k parts: median {:.3} ms, {} rows laid out",
            samples[5],
            parts.len()
        );
        let band = 30;
        let mut samples = Vec::new();
        for _ in 0..10 {
            let start = std::time::Instant::now();
            let mut bytes = 0;
            for component in &parts[..band] {
                bytes += part_label(component).len();
            }
            samples.push(start.elapsed().as_secs_f64() * 1e3);
            std::hint::black_box(bytes);
        }
        samples.sort_by(f64::total_cmp);
        println!(
            "band labels, {band} rows: median {:.5} ms, {band} rows laid out",
            samples[5]
        );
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
    fn the_part_tool_collects_a_part_and_a_second_click_takes_it_back() {
        let mut picks = Vec::new();
        toggle_part_pick(&mut picks, 2);
        toggle_part_pick(&mut picks, 0);
        assert_eq!(picks, vec![0, 2], "the set is sorted, not clicked order");
        toggle_part_pick(&mut picks, 2);
        assert_eq!(picks, vec![0], "the second click removed the part");
    }

    #[test]
    fn confirming_the_part_tool_deletes_the_set_as_one_step() {
        let mut board = crate::shared::SharedBoard::new(padded_board());
        let mut history = etcharion_ops::History::new(8);
        for (reference, pads) in [("R1", &[(0, 0)][..]), ("R2", &[(0, 0)][..])] {
            create_quick_part(&mut board, &mut history, pads, LayerSide::Top, reference)
                .expect("one pad makes a part");
        }
        let depth = history.depth();

        assert_eq!(delete_parts(&mut board, &mut history, &[0, 1]), 2);
        assert!(board.components.is_empty(), "both rows go together");
        assert_eq!(history.depth(), depth + 1, "one undo step for the set");

        history.undo(&mut board);
        assert_eq!(
            board
                .components
                .iter()
                .map(|component| component.reference.as_str())
                .collect::<Vec<_>>(),
            vec!["R1", "R2"],
            "undo restores both at their original order"
        );
    }

    #[test]
    fn an_armed_part_delete_confirms_the_picks_it_counted() {
        let mut board = crate::shared::SharedBoard::new(padded_board());
        let mut history = etcharion_ops::History::new(8);
        for reference in ["R1", "R2"] {
            create_quick_part(
                &mut board,
                &mut history,
                &[(0, 0)],
                LayerSide::Top,
                reference,
            )
            .expect("one pad makes a part");
        }
        let depth = history.depth();
        // Arming clears the board set: a part set is what the right button
        // counts, and it starts empty.
        let mut part_picks = Vec::new();
        assert_eq!(
            crate::commands::refusal(
                crate::Pending::DeletePart,
                crate::commands::confirmation_count(
                    crate::Pending::DeletePart,
                    part_picks.len(),
                    0,
                    0,
                ),
            ),
            Some("part-delete-needs-part"),
            "an empty part set is refused"
        );
        toggle_part_pick(&mut part_picks, 0);
        toggle_part_pick(&mut part_picks, 1);
        assert_eq!(
            crate::commands::confirmation_refusal(
                crate::Pending::DeletePart,
                part_picks.len(),
                0,
                0,
            ),
            None,
            "two collected parts confirm"
        );
        assert_eq!(delete_parts(&mut board, &mut history, &part_picks), 2);
        assert!(board.components.is_empty(), "both collected parts are gone");
        assert_eq!(history.depth(), depth + 1, "the set is one undo step");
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
