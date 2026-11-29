//! The order of the layer stack, including the two part overlays.
//!
//! A board layer lives in `board.layers`, and the renderer draws it in that
//! order. The part overlays live in the layout instead: they are views of the
//! components, not file data, so their place in the list is remembered by
//! [`PartsOrder`] and never reaches an exporter. A row is moved by taking it out
//! of the stack and putting it back at the target row's slot; a board layer then
//! becomes one `move_layer`, and the two anchors are read off the result.

use serde::{Deserialize, Serialize};

use crate::*;

/// One row of the layer stack: a board layer or a part overlay.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum StackRow {
    /// The board layer at this index.
    Layer(usize),
    /// The top-side part overlay.
    TopParts,
    /// The bottom-side part overlay.
    BottomParts,
}

/// Where the two part overlays sit in the stack.
///
/// An anchor is the number of board layers above the overlay, so it survives a
/// restart without naming a layer that may have been renamed. `None` keeps the
/// default copper edge: top parts above the first top copper, bottom parts below
/// the last bottom copper.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct PartsOrder {
    /// Board layers above the top part row.
    #[serde(default)]
    pub(crate) top: Option<usize>,
    /// Board layers above the bottom part row.
    #[serde(default)]
    pub(crate) bottom: Option<usize>,
}

/// The stack after one row moved.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct StackMove {
    /// The board layers to exchange, when the moved row was a layer.
    pub(crate) layer: Option<(usize, usize)>,
    /// The part anchors the resulting stack leaves.
    pub(crate) order: PartsOrder,
}

/// The anchors a stack draws with, falling back to the copper edges.
///
/// A missing top or bottom copper puts that overlay at the near end of the
/// stack, so a part row never disappears just because a side has no copper.
fn anchors(layers: &[LayerRow], order: PartsOrder) -> (usize, usize) {
    let top = layers
        .iter()
        .position(|layer| layer.ty == etcharion_model::LayerType::Top)
        .unwrap_or(0);
    let bottom = layers
        .iter()
        .rposition(|layer| layer.ty == etcharion_model::LayerType::Bottom)
        .map_or(layers.len(), |index| index + 1);
    // A stored anchor is clamped rather than rejected: layers may have been
    // deleted since the layout was written, and the overlay still needs a row.
    (
        order.top.unwrap_or(top).min(layers.len()),
        order.bottom.unwrap_or(bottom).min(layers.len()),
    )
}

/// The stack with the part overlays at their remembered or default edges.
///
/// The board layers keep their own order; only the overlays are inserted. A
/// part row switched off is absent, and so is its anchor from the plan.
pub(crate) fn stack_rows(
    layers: &[LayerRow],
    top_parts: bool,
    bottom_parts: bool,
    order: PartsOrder,
) -> Vec<StackRow> {
    let (top, bottom) = anchors(layers, order);
    let mut rows = Vec::with_capacity(layers.len() + 2);
    for index in 0..=layers.len() {
        if top_parts && top == index {
            rows.push(StackRow::TopParts);
        }
        if bottom_parts && bottom == index {
            rows.push(StackRow::BottomParts);
        }
        if index < layers.len() {
            rows.push(StackRow::Layer(index));
        }
    }
    rows
}

/// How many rows are file layers, which is what the panel header counts.
pub(crate) fn file_layer_count(layers: &[LayerRow]) -> usize {
    layers.len()
}

/// Moves one row to the slot of another, the way the drag and its drop read.
///
/// The stack semantics are the drag's: taking a row out and putting it back at
/// the target's position lands it after the target when it came from above and
/// before it when it came from below. A layer becomes a board `move_layer`; the
/// part anchors are then read from the resulting list, so a layer dragged past
/// an overlay carries the same picture on screen and on the board.
pub(crate) fn move_row(
    rows: &[StackRow],
    from: usize,
    to: usize,
    order: PartsOrder,
) -> Option<StackMove> {
    if from >= rows.len() || to >= rows.len() || from == to {
        return None;
    }
    let mut next = rows.to_vec();
    let moved = next.remove(from);
    next.insert(to, moved);
    let layer = match moved {
        StackRow::Layer(index) => {
            let to = next
                .iter()
                .filter_map(|row| match row {
                    StackRow::Layer(row) => Some(*row),
                    _ => None,
                })
                .position(|row| row == index)?;
            Some((index, to))
        }
        _ => None,
    };
    // Every overlay still in the plan states its new anchor explicitly: the
    // list the user arranged is the list the next start has to rebuild.
    let mut order = order;
    let mut above = 0;
    for row in &next {
        match row {
            StackRow::Layer(_) => above += 1,
            StackRow::TopParts => order.top = Some(above),
            StackRow::BottomParts => order.bottom = Some(above),
        }
    }
    Some(StackMove { layer, order })
}

/// The outline rows of a plan, in stack order.
///
/// The board outline is a board layer, but it is also the edge of the job: the
/// panel pins its row while a search narrows the stack. A file with more than
/// one outline layer keeps every one of them here; the panel pins the first.
pub(crate) fn outline_rows(rows: &[StackRow], layers: &[LayerRow]) -> Vec<StackRow> {
    rows.iter()
        .copied()
        .filter(|row| match row {
            StackRow::Layer(index) => layers.get(*index).is_some_and(LayerRow::is_outline),
            StackRow::TopParts | StackRow::BottomParts => false,
        })
        .collect()
}

/// The row under a pointer, for a drop.
///
/// The rows are the full rectangles the panel drew, not the content inside
/// them, so a release anywhere on a row finds it.
pub(crate) fn drop_target(
    rows: &[(StackRow, egui::Rect)],
    pointer: Option<egui::Pos2>,
) -> Option<StackRow> {
    let pointer = pointer?;
    rows.iter()
        .find(|(_, rect)| rect.contains(pointer))
        .map(|(row, _)| *row)
}

/// The move a release makes: a row dropped on itself, or nowhere, moves nothing.
pub(crate) fn drag_move(from: StackRow, to: Option<StackRow>) -> Option<(StackRow, StackRow)> {
    to.filter(|to| *to != from).map(|to| (from, to))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layer_row::stencil_indices;
    use etcharion_model::LayerKind;

    fn row(name: &str, ty: etcharion_model::LayerType) -> LayerRow {
        let layer = etcharion_model::Layer::with_type(name, ty, etcharion_model::LayerSide::None);
        LayerRow::for_layer(&layer, true)
    }

    fn layers() -> Vec<LayerRow> {
        vec![
            row("Top silk", etcharion_model::LayerType::SilkscreenTop),
            row("Top", etcharion_model::LayerType::Top),
            row("In1", etcharion_model::LayerType::Internal),
            row("Bottom", etcharion_model::LayerType::Bottom),
            row("Mechanical", etcharion_model::LayerType::Graphic),
        ]
    }

    #[test]
    fn part_rows_sit_above_top_copper_and_below_bottom_copper() {
        let layers = layers();
        assert_eq!(
            stack_rows(&layers, true, true, PartsOrder::default()),
            [
                StackRow::Layer(0),
                StackRow::TopParts,
                StackRow::Layer(1),
                StackRow::Layer(2),
                StackRow::Layer(3),
                StackRow::BottomParts,
                StackRow::Layer(4),
            ]
        );
        // A side switched off keeps the layer order untouched.
        assert_eq!(
            stack_rows(&layers, false, false, PartsOrder::default()),
            (0..layers.len()).map(StackRow::Layer).collect::<Vec<_>>()
        );
    }

    #[test]
    fn a_missing_copper_edge_puts_the_part_row_at_the_near_end() {
        let layers = [
            row("Top silk", etcharion_model::LayerType::SilkscreenTop),
            row("Mechanical", etcharion_model::LayerType::Graphic),
        ];
        assert_eq!(
            stack_rows(&layers, true, true, PartsOrder::default()),
            [
                StackRow::TopParts,
                StackRow::Layer(0),
                StackRow::Layer(1),
                StackRow::BottomParts,
            ]
        );
    }

    #[test]
    fn a_moved_part_row_sits_between_the_same_layers_after_a_layout_round_trip() {
        let layers = layers();
        let order = PartsOrder::default();
        let rows = stack_rows(&layers, true, true, order);
        // Drop the top part row on In1: it lands below In1, between In1 and
        // Bottom.
        let step = move_row(&rows, 1, 3, order).expect("the part row moves");
        assert_eq!(step.layer, None, "an overlay is not a board layer");
        assert_eq!(step.order.top, Some(3));

        let layout = crate::Layout {
            parts_order: step.order,
            ..crate::Layout::default()
        };
        let json = serde_json::to_string(&layout).expect("the layout writes");
        let back: crate::Layout = serde_json::from_str(&json).expect("the layout reads");
        assert_eq!(
            stack_rows(&layers, true, true, back.parts_order),
            [
                StackRow::Layer(0),
                StackRow::Layer(1),
                StackRow::Layer(2),
                StackRow::TopParts,
                StackRow::Layer(3),
                StackRow::BottomParts,
                StackRow::Layer(4),
            ]
        );
    }

    #[test]
    fn moving_a_layer_past_a_part_row_keeps_both_in_the_arranged_order() {
        let layers = layers();
        let rows = stack_rows(&layers, true, true, PartsOrder::default());
        // Drag the first copper layer (row 2) above the top part row (row 1).
        let step = move_row(&rows, 2, 1, PartsOrder::default()).expect("the layer moves");
        assert_eq!(step.layer, Some((1, 1)), "the layer order did not change");
        assert_eq!(step.order.top, Some(2), "the overlay moved below the layer");
        assert_eq!(
            stack_rows(&layers, true, true, step.order)[..3],
            [StackRow::Layer(0), StackRow::Layer(1), StackRow::TopParts]
        );
    }

    #[test]
    fn part_rows_never_count_as_file_layers() {
        let layers = layers();
        let rows = stack_rows(&layers, true, true, PartsOrder::default());
        assert_eq!(rows.len(), layers.len() + 2);
        assert_eq!(
            rows.iter()
                .filter(|row| matches!(row, StackRow::Layer(_)))
                .count(),
            file_layer_count(&layers)
        );
    }

    #[test]
    fn a_press_and_a_release_on_another_row_make_one_move() {
        let plan = [StackRow::Layer(0), StackRow::Layer(1), StackRow::Layer(2)];
        let pair = drag_move(StackRow::Layer(0), Some(StackRow::Layer(2))).expect("a move");
        assert_eq!(pair, (StackRow::Layer(0), StackRow::Layer(2)));
        let from = plan.iter().position(|row| *row == pair.0).expect("from");
        let to = plan.iter().position(|row| *row == pair.1).expect("to");
        assert_eq!(
            move_row(&plan, from, to, PartsOrder::default())
                .expect("the row moves")
                .layer,
            Some((0, 2))
        );
    }

    #[test]
    fn a_press_and_a_release_on_the_same_row_move_nothing() {
        assert_eq!(
            drag_move(StackRow::Layer(1), Some(StackRow::Layer(1))),
            None
        );
        assert_eq!(drag_move(StackRow::Layer(1), None), None);
    }

    #[test]
    fn a_release_reorders_the_board_and_one_undo_restores_it() {
        let mut board = etcharion_model::Board::new();
        for name in ["top", "border", "bot"] {
            let kind = if name == "border" {
                LayerKind::Outline
            } else {
                LayerKind::Copper
            };
            board.push(etcharion_model::Layer::new(
                name,
                kind,
                etcharion_model::LayerSide::None,
            ));
        }
        let before = board
            .layers
            .iter()
            .map(|layer| layer.name.clone())
            .collect::<Vec<_>>();
        let (from_row, to_row) =
            drag_move(StackRow::Layer(1), Some(StackRow::Layer(2))).expect("a move");
        assert_eq!((from_row, to_row), (StackRow::Layer(1), StackRow::Layer(2)));
        let from = before
            .iter()
            .position(|name| name == "border")
            .expect("border");
        let to = 2;
        assert!(from != to);
        let mut history = etcharion_ops::History::new(64);
        etcharion_ops::move_layer(&mut board, &mut history, from, to).expect("the layer moves");
        assert_eq!(
            board
                .layers
                .iter()
                .map(|layer| layer.name.clone())
                .collect::<Vec<_>>(),
            ["top", "bot", "border"]
        );
        history.undo(&mut board);
        assert_eq!(
            board
                .layers
                .iter()
                .map(|layer| layer.name.clone())
                .collect::<Vec<_>>(),
            before
        );
    }

    #[test]
    fn a_board_with_one_outline_lists_one_outline_row_and_without_lists_none() {
        let mut border = etcharion_model::Layer::new(
            "border",
            LayerKind::Outline,
            etcharion_model::LayerSide::None,
        );
        border.add_object(
            etcharion_model::ObjectKind::Trace,
            0,
            etcharion_model::Nm::ZERO,
            &[
                etcharion_model::Point::new(etcharion_model::Nm::ZERO, etcharion_model::Nm::ZERO),
                etcharion_model::Point::new(
                    etcharion_model::Nm::new(1_000_000),
                    etcharion_model::Nm::ZERO,
                ),
            ],
            &[],
        );
        let layers = vec![
            row("top", etcharion_model::LayerType::Top),
            LayerRow::for_layer(&border, true),
            row("bot", etcharion_model::LayerType::Bottom),
        ];
        let plan = stack_rows(&layers, false, false, PartsOrder::default());
        let outlines = outline_rows(&plan, &layers);
        assert_eq!(outlines, [StackRow::Layer(1)], "one outline row");
        assert_eq!(layers[1].objects, 1, "the row keeps its count");
        assert_eq!(
            stencil_indices(&layers),
            vec![0, 1, 2],
            "Stencil keeps the cut edge beside the copper"
        );

        let plain = vec![
            row("top", etcharion_model::LayerType::Top),
            row("bot", etcharion_model::LayerType::Bottom),
        ];
        let plan = stack_rows(&plain, false, false, PartsOrder::default());
        assert!(outline_rows(&plan, &plain).is_empty(), "no outline, no row");
    }

    #[test]
    fn the_drop_lands_on_the_row_rect_not_only_its_content() {
        use egui::pos2;
        let rows = [
            (
                StackRow::Layer(0),
                egui::Rect::from_min_max(pos2(0.0, 0.0), pos2(300.0, 20.0)),
            ),
            (
                StackRow::Layer(1),
                egui::Rect::from_min_max(pos2(0.0, 22.0), pos2(300.0, 42.0)),
            ),
        ];
        assert_eq!(
            drop_target(&rows, Some(pos2(290.0, 32.0))),
            Some(StackRow::Layer(1))
        );
        assert_eq!(drop_target(&rows, Some(pos2(290.0, 21.0))), None);
        assert_eq!(drop_target(&rows, None), None);
    }
}
