//! Quick part: a component built from the pads the user picks.
//!
//! The tool follows the pack's order — arm it, pick the pads that stand for the
//! pins, confirm with the right button — then asks for the side and the
//! designator. A designator that is already used opens a warning, and closing
//! the warning renames the field to the next free number, exactly as the
//! reference does. The tool stays armed after Apply, so a row of parts is a
//! row of selections, not a row of re-armings.

use super::stable_window::{RectForce, WindowSize, bound_content, keep_window_rect, sized_window};
use crate::*;
use etcharion_model::{Component, LayerSide};

/// The stable size of the Quick part dialog: the pin count, three form rows and
/// the footer open at 392 by 260, and its warning is drawn in the same frame.
/// A drag may reach 520 by 420 and never below 360 by 220, where the designator
/// field still fits beside its label.
pub(crate) const QUICK_WINDOW: WindowSize =
    WindowSize::new([392.0, 260.0], [360.0, 220.0], [520.0, 420.0]);

/// The quick-part dialog and the pads it will use.
pub(crate) struct QuickUi {
    /// The dialog is open.
    pub(crate) open: bool,
    /// The "designator is taken" warning is open.
    pub(crate) warning: bool,
    /// Forces the dialog's computed rect while egui's differs.
    pub(crate) rect_force: RectForce,
    /// Which side carries the part; remembered between openings.
    pub(crate) side: LayerSide,
    /// The designator field.
    pub(crate) reference: String,
    /// Picked pads, in pick order.
    pub(crate) pins: Vec<(usize, usize)>,
    /// The designator the last part was created with: the next dialog proposes
    /// the next free number of the same prefix.
    pub(crate) last: Option<String>,
}

impl Default for QuickUi {
    fn default() -> Self {
        Self {
            open: false,
            warning: false,
            rect_force: RectForce::default(),
            side: LayerSide::Top,
            reference: String::new(),
            pins: Vec::new(),
            last: None,
        }
    }
}

/// Whether a designator can be given to the component at `index`.
///
/// Empty is refused, and so is a designator another component already wears;
/// the component keeps its own name when it is edited and saved unchanged.
pub(crate) fn reference_available(components: &[Component], index: usize, text: &str) -> bool {
    let text = text.trim();
    !text.is_empty()
        && !components.iter().enumerate().any(|(other, component)| {
            other != index && component.reference.eq_ignore_ascii_case(text)
        })
}

/// The designator a fresh dialog proposes: the next free number after the last
/// part, `R1` when nothing has been created yet.
pub(crate) fn proposed_reference(last: Option<&str>, components: &[Component]) -> String {
    next_free_reference(last.unwrap_or("R"), components)
}

/// The next free designator after `base`: `R11` becomes `R12` when `R11` is
/// taken, a bare prefix starts at 1.
pub(crate) fn next_free_reference(base: &str, components: &[Component]) -> String {
    let base = base.trim();
    let split = base
        .char_indices()
        .rev()
        .take_while(|(_, character)| character.is_ascii_digit())
        .last()
        .map_or(base.len(), |(index, _)| index);
    let (prefix, digits) = base.split_at(split);
    let mut number = digits.parse::<u32>().unwrap_or(0);
    loop {
        number += 1;
        let candidate = format!("{prefix}{number}");
        if !components
            .iter()
            .any(|component| component.reference.eq_ignore_ascii_case(&candidate))
        {
            return candidate;
        }
    }
}

/// Creates the component from the picked pads without rebuilding the board.
///
/// The append goes through [`crate::shared::SharedBoard::edit_components`], so the revision
/// every per-board cache keys on does not move: the pads, the copper, the net
/// answers and the aperture rows are the same before and after. Only
/// `board.components` grows, which is what the overlay and the Parts table
/// read. This is the seam the Apply path uses, and a test pins it.
pub(crate) fn create_quick_part(
    board: &mut crate::shared::SharedBoard,
    history: &mut etcharion_ops::History,
    pins: &[(usize, usize)],
    side: LayerSide,
    reference: &str,
) -> Result<usize, etcharion_ops::EditError> {
    board.edit_components(|board| etcharion_ops::quick_part(board, history, pins, side, reference))
}

/// Makes a newly created part visible in the overlay.
///
/// The View menu's "Part centroids" is the master switch for every frame and
/// crosshair, and each side has its own switch, so a part created while either
/// was off appeared only in the list. Creating one turns both on for its side.
pub(crate) fn reveal_part(layout: &mut crate::layout::Layout, side: LayerSide) {
    layout.show_part_centroids = true;
    match side {
        LayerSide::Bottom => layout.show_bottom_parts = true,
        _ => layout.show_top_parts = true,
    }
}

impl Shell {
    /// Opens the dialog for the picked pads.
    pub(crate) fn begin_quick_part(&mut self) {
        // Only pads can be pins; a trace in the selection is refused here, not
        // after the dialog has claimed it as one.
        self.ui.quick.pins = self
            .selection_list()
            .into_iter()
            .filter(|(layer, object)| {
                self.board
                    .layers
                    .get(*layer)
                    .and_then(|row| row.objects.get(*object))
                    .is_some_and(|object| object.kind == ObjectKind::Flash)
            })
            .collect();
        if self.ui.quick.pins.is_empty() {
            self.saved = Some(self.localizer.tr("quick-needs-flash"));
            return;
        }
        // The proposal follows the part the user created last: a POT1 is
        // followed by POT2, and a hand-typed R11 by R12.
        self.ui.quick.reference =
            proposed_reference(self.ui.quick.last.as_deref(), &self.board.components);
        self.ui.quick.open = true;
        self.ui.quick.warning = false;
    }

    /// The side, the designator and the pad count.
    pub(crate) fn quick_window(&mut self, ctx: &egui::Context) {
        if self.ui.quick.warning {
            self.quick_warning(ctx);
            return;
        }
        let mut open = self.ui.quick.open;
        let mut apply = false;
        let mut cancel = false;
        let screen = ctx.content_rect();
        let target = QUICK_WINDOW.open_rect(self.layout.windows.get("quick").copied(), screen);
        let forcing = self.ui.quick.rect_force.step(open, target);
        let quiet = self.theme.text_tertiary();
        let window = sized_window(
            self.localizer.tr("action-quick-part"),
            "quick",
            QUICK_WINDOW,
            target,
            forcing,
        )
        .open(&mut open);
        let shown = window.show(ctx, |ui| {
            bound_content(ui, target);
            ui.label(
                egui::RichText::new(format!(
                    "{}: {}",
                    self.localizer.tr("quick-pins"),
                    self.ui.quick.pins.len()
                ))
                .size(11.0)
                .color(quiet),
            );
            ui.add_space(10.0);
            egui::Grid::new("quick-grid")
                .num_columns(2)
                .spacing([16.0, 8.0])
                .show(ui, |ui| {
                    ui.add_sized(
                        [104.0, 24.0],
                        egui::Label::new(
                            egui::RichText::new(self.localizer.tr("quick-side"))
                                .size(12.0)
                                .color(quiet),
                        ),
                    );
                    ui.horizontal(|ui| {
                        for side in [LayerSide::Top, LayerSide::Bottom] {
                            if ui
                                .selectable_label(
                                    self.ui.quick.side == side,
                                    self.localizer.tr(crate::object_info::side_key(side)),
                                )
                                .clicked()
                            {
                                self.ui.quick.side = side;
                            }
                        }
                    });
                    ui.end_row();

                    ui.add_sized(
                        [104.0, 24.0],
                        egui::Label::new(
                            egui::RichText::new(self.localizer.tr("quick-reference"))
                                .size(12.0)
                                .color(quiet),
                        ),
                    );
                    ui.add(
                        egui::TextEdit::singleline(&mut self.ui.quick.reference)
                            .hint_text("R11")
                            .desired_width(200.0),
                    );
                    ui.end_row();

                    ui.add_sized(
                        [104.0, 24.0],
                        egui::Label::new(
                            egui::RichText::new(self.localizer.tr("quick-pins"))
                                .size(12.0)
                                .color(quiet),
                        ),
                    );
                    ui.label(
                        egui::RichText::new(format!("{}", self.ui.quick.pins.len()))
                            .size(12.0)
                            .monospace(),
                    );
                    ui.end_row();
                });
            (apply, cancel) = self.quick_buttons(ui);
        });
        let keep = keep_window_rect(
            &mut self.ui.quick.rect_force,
            QUICK_WINDOW,
            window_rect(&shown),
            target,
            forcing,
            screen,
        );
        if self.layout.windows.get("quick") != Some(&keep) {
            self.layout.windows.insert("quick".to_owned(), keep);
        }
        if apply && self.apply_quick_part() {
            cancel = true;
        }
        if cancel {
            open = false;
        }
        self.ui.quick.open = open && !cancel;
    }

    /// Apply and Cancel of the quick-part dialog.
    fn quick_buttons(&mut self, ui: &mut egui::Ui) -> (bool, bool) {
        let label = self.localizer.tr("action-apply");
        crate::widgets::dialog_footer(ui, &self.theme, &self.localizer, &label, 96.0)
    }

    /// The warning that closes into the next free designator.
    ///
    /// It is drawn in the same window, at the same rect, as the form: only the
    /// rows change, so closing it returns to the form the user was looking at.
    fn quick_warning(&mut self, ctx: &egui::Context) {
        let mut open = true;
        let mut close = false;
        let taken = self.ui.quick.reference.clone();
        let screen = ctx.content_rect();
        let target = QUICK_WINDOW.open_rect(self.layout.windows.get("quick").copied(), screen);
        let forcing = self.ui.quick.rect_force.step(open, target);
        let window = sized_window(
            self.localizer.tr("action-quick-part"),
            "quick",
            QUICK_WINDOW,
            target,
            forcing,
        )
        .open(&mut open);
        let shown = window.show(ctx, |ui| {
            bound_content(ui, target);
            ui.label(
                egui::RichText::new(format!("{} «{taken}»", self.localizer.tr("quick-taken")))
                    .size(12.0)
                    .color(self.theme.warn()),
            );
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui
                        .add(
                            egui::Button::new(
                                egui::RichText::new(self.localizer.tr("action-ok")).size(12.0),
                            )
                            .min_size(egui::vec2(86.0, 26.0)),
                        )
                        .clicked()
                    {
                        close = true;
                    }
                });
            });
        });
        let keep = keep_window_rect(
            &mut self.ui.quick.rect_force,
            QUICK_WINDOW,
            window_rect(&shown),
            target,
            forcing,
            screen,
        );
        if self.layout.windows.get("quick") != Some(&keep) {
            self.layout.windows.insert("quick".to_owned(), keep);
        }
        if close || !open {
            // Closing the warning renames the field instead of losing the part.
            self.ui.quick.reference = next_free_reference(&taken, &self.board.components);
            self.ui.quick.warning = false;
        }
    }

    /// Creates the component; false keeps the dialog open.
    fn apply_quick_part(&mut self) -> bool {
        if self.panel_read_only() {
            return false;
        }
        let reference = self.ui.quick.reference.trim().to_owned();
        if reference.is_empty() {
            self.saved = Some(self.localizer.tr("quick-empty"));
            return false;
        }
        if self
            .board
            .components
            .iter()
            .any(|component| component.reference.eq_ignore_ascii_case(&reference))
        {
            self.ui.quick.warning = true;
            return false;
        }
        let pins = self.ui.quick.pins.clone();
        let side = self.ui.quick.side;
        let created =
            create_quick_part(&mut self.board, &mut self.history, &pins, side, &reference);
        match created {
            Ok(_) => {
                // Creating a part asks to see it: switch on the part overlay
                // and the side it belongs to, even when both were hidden.
                reveal_part(&mut self.layout, side);
                self.ui.quick.last = Some(reference.clone());
                self.ui.quick.open = false;
                self.selection = None;
                self.multi_selection.clear();
                // A component changes nothing the scene or the pick index see.
                self.refresh_overlay();
                self.saved = Some(format!("{reference} · {}", pins.len()));
                // The tool stays armed for the next part, as the reference does.
                self.arm_pending(Pending::QuickPart);
                true
            }
            Err(error) => {
                self.saved = Some(format!("quick part: {error}"));
                false
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use etcharion_model::{
        Aperture, ApertureShape, Board, Component, Layer, LayerKind, Nm, ObjectKind, Point,
    };

    fn part(reference: &str) -> Component {
        Component::new(
            reference,
            "",
            "",
            LayerSide::Top,
            etcharion_model::Point::ORIGIN,
            etcharion_model::Deg::ZERO,
        )
    }

    #[test]
    fn a_part_append_leaves_the_geometry_cache_key_alone() {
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
        for x in [0, 2_000_000] {
            layer.add_object(
                ObjectKind::Flash,
                10,
                Nm::ZERO,
                &[Point::new(Nm::new(x), Nm::ZERO)],
                &[],
            );
        }
        let mut board = Board::new();
        board.push(layer);
        let mut board = crate::shared::SharedBoard::new(board);
        let mut history = etcharion_ops::History::new(8);
        let before = board.revision();
        let index = create_quick_part(
            &mut board,
            &mut history,
            &[(0, 0), (0, 1)],
            LayerSide::Top,
            "R1",
        )
        .expect("two pads make a part");
        assert_eq!(index, 0);
        assert_eq!(board.components.len(), 1, "the row the table shows");
        assert_eq!(
            board.revision(),
            before,
            "the nets, the apertures and the scene key on this and must survive"
        );
        assert_eq!(history.depth(), 1, "one part is one undo step");

        history.undo(&mut board);
        assert!(board.components.is_empty(), "undo removes only the part");
        assert!(
            board.revision() > before,
            "undo travels through the board and moves the key"
        );

        history.redo(&mut board);
        assert_eq!(board.components.len(), 1, "redo brings the same part back");
    }

    #[test]
    fn creating_a_part_turns_on_the_overlay_and_its_side() {
        let mut layout = crate::layout::Layout {
            show_part_centroids: false,
            show_top_parts: false,
            show_bottom_parts: false,
            ..crate::layout::Layout::default()
        };

        reveal_part(&mut layout, LayerSide::Bottom);

        assert!(layout.show_part_centroids, "the part overlay is visible");
        assert!(layout.show_bottom_parts, "the bottom side is visible");
        assert!(!layout.show_top_parts, "the other side stays off");

        layout.show_part_centroids = false;
        reveal_part(&mut layout, LayerSide::Top);
        assert!(layout.show_part_centroids);
        assert!(layout.show_top_parts);
    }

    #[test]
    fn a_taken_designator_moves_to_the_next_number() {
        let components = vec![part("R11"), part("R12")];
        assert_eq!(next_free_reference("R11", &components), "R13");
    }

    #[test]
    fn a_bare_prefix_starts_at_one() {
        let components = vec![part("C1")];
        assert_eq!(next_free_reference("C", &components), "C2");
        assert_eq!(next_free_reference("", &components), "1");
    }

    #[test]
    fn the_dialog_proposes_the_next_number_of_the_last_part() {
        let components = vec![part("POT1")];
        assert_eq!(proposed_reference(Some("POT1"), &components), "POT2");
        let mut components = components;
        components.push(part("POT2"));
        assert_eq!(proposed_reference(Some("POT2"), &components), "POT3");
        assert_eq!(
            proposed_reference(None, &components),
            "R1",
            "before any part the proposal starts at R1"
        );
    }

    #[test]
    fn a_designator_is_free_when_only_its_own_part_wears_it() {
        let components = vec![part("R1"), part("C2")];
        assert!(reference_available(&components, 0, "R1"));
        assert!(reference_available(&components, 0, "R5"));
        assert!(!reference_available(&components, 0, "c2"));
        assert!(!reference_available(&components, 1, "  "));
    }

    #[test]
    fn a_gap_in_the_numbers_is_reused() {
        let components = vec![part("R1"), part("R3")];
        assert_eq!(next_free_reference("R1", &components), "R2");
    }
}
