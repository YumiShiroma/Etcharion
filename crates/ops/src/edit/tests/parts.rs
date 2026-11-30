//! Quick parts: the pads they are built from, and what the history holds.

use super::super::*;
use super::support::board;
use etcharion_model::{Aperture, ApertureShape, Board, LayerSide, Nm, ObjectKind, Point};

/// A board with one trace and two pads on the copper layer.
///
/// The pads are objects 1 and 2, the positions a quick part is built from.
fn padded_board() -> Board {
    let mut board = board();
    board.layers[0].apertures.insert(
        20,
        Aperture {
            code: 20,
            shape: ApertureShape::Circle {
                diameter: Nm::new(500_000),
            },
        },
    );
    for (x, y) in [(1_000_000, 2_000_000), (3_000_000, 2_000_000)] {
        board.layers[0].add_object(
            ObjectKind::Flash,
            20,
            Nm::ZERO,
            &[Point::new(Nm::new(x), Nm::new(y))],
            &[],
        );
    }
    board
}

/// A board with one flash, which a part is built from.
fn one_pad_board() -> Board {
    let mut board = board();
    board.layers[0].apertures.insert(
        20,
        Aperture {
            code: 20,
            shape: ApertureShape::Circle {
                diameter: Nm::new(500_000),
            },
        },
    );
    board.layers[0].add_object(
        ObjectKind::Flash,
        20,
        Nm::ZERO,
        &[Point::new(Nm::new(1_000_000), Nm::new(2_000_000))],
        &[],
    );
    board
}

/// The record and points of one object, which is what "still there" means.
fn geometry(board: &Board, index: usize) -> (etcharion_model::GraphicObject, Vec<Point>) {
    let layer = &board.layers[0];
    let object = layer.objects[index];
    (object, layer.object_points(&object).to_vec())
}

/// Component entries a step actually records.
fn recorded_entries(commit: &Commit) -> usize {
    let mut entries = 0;
    for edit in &commit.components {
        entries += match edit {
            ComponentEdit::Added { .. } => 1,
            ComponentEdit::Changed { .. } => 2,
            ComponentEdit::Removed { .. } => 1,
        };
    }
    entries
}

#[test]
fn a_second_quick_part_keeps_the_first_part_and_every_pad() {
    let mut board = padded_board();
    let pads = [geometry(&board, 1), geometry(&board, 2)];
    let mut history = History::new(10);

    let first = quick_part(
        &mut board,
        &mut history,
        &[(0, 1), (0, 2)],
        LayerSide::Top,
        "R1",
    )
    .unwrap();
    let second = quick_part(
        &mut board,
        &mut history,
        &[(0, 1), (0, 2)],
        LayerSide::Top,
        "R2",
    )
    .unwrap();

    assert_eq!(board.components.len(), 2, "both parts exist");
    assert_eq!(board.components[first].reference, "R1");
    assert_eq!(board.components[second].reference, "R2");
    assert_eq!(
        board.components[second].pins[1].position,
        Point::new(Nm::new(3_000_000), Nm::new(2_000_000)),
        "the second part carries the pads it was built from"
    );
    assert_eq!(
        [geometry(&board, 1), geometry(&board, 2)],
        pads,
        "creating parts never rewrites the pads they name"
    );
    assert_eq!(board.layers[0].objects.len(), 3, "no pad was removed");
}

#[test]
fn undoing_a_quick_part_leaves_the_pads_and_redo_restores_the_place() {
    let mut board = padded_board();
    let pads = [geometry(&board, 1), geometry(&board, 2)];
    let mut history = History::new(10);
    quick_part(&mut board, &mut history, &[(0, 1)], LayerSide::Top, "R1").unwrap();
    quick_part(
        &mut board,
        &mut history,
        &[(0, 1), (0, 2)],
        LayerSide::Top,
        "R2",
    )
    .unwrap();

    history.undo(&mut board).unwrap();
    assert_eq!(board.components.len(), 1, "one step removes one part");
    assert_eq!(board.components[0].reference, "R1");
    assert_eq!(
        [geometry(&board, 1), geometry(&board, 2)],
        pads,
        "undo touches no pad"
    );

    history.redo(&mut board).unwrap();
    assert_eq!(board.components.len(), 2);
    assert_eq!(
        board.components[1].reference, "R2",
        "redo puts the part back where it was in the list"
    );
    assert_eq!(
        board.components[1].pins.len(),
        2,
        "with the pins it was built from"
    );
}

#[test]
fn a_renamed_designator_undoes_without_touching_its_neighbours() {
    let mut board = padded_board();
    let mut history = History::new(10);
    quick_part(&mut board, &mut history, &[(0, 1)], LayerSide::Top, "R1").unwrap();
    quick_part(&mut board, &mut history, &[(0, 2)], LayerSide::Top, "R2").unwrap();

    let before = board.components[1].clone();
    board.components[1].reference = "R7".to_owned();
    let after = board.components[1].clone();
    history.push(Commit::component_changed(
        "part designator",
        1,
        before,
        after,
    ));

    history.undo(&mut board).unwrap();
    assert_eq!(board.components[1].reference, "R2");
    assert_eq!(board.components[0].reference, "R1", "the neighbour stays");
    history.redo(&mut board).unwrap();
    assert_eq!(board.components[1].reference, "R7");
    assert_eq!(board.components.len(), 2, "the list keeps its length");
}

#[test]
fn a_confirmation_that_fails_on_a_later_pick_adds_no_component() {
    let mut board = padded_board();
    let pads = [geometry(&board, 1), geometry(&board, 2)];
    let mut history = History::new(10);

    let error = quick_part(
        &mut board,
        &mut history,
        &[(0, 1), (0, 0)],
        LayerSide::Top,
        "R1",
    )
    .unwrap_err();

    assert!(matches!(
        error,
        EditError::NotAFlash {
            layer: 0,
            object: 0
        }
    ));
    assert!(board.components.is_empty(), "no half-added component");
    assert_eq!(history.depth(), 0, "nothing to undo");
    assert_eq!(
        [geometry(&board, 1), geometry(&board, 2)],
        pads,
        "the first pin's pad is untouched too"
    );
}

#[test]
fn five_hundred_quick_parts_hold_one_component_each_in_the_history() {
    let mut board = padded_board();
    let pads = [geometry(&board, 1), geometry(&board, 2)];
    let mut history = History::new(500);
    let started = std::time::Instant::now();
    for number in 1..=500 {
        let reference = format!("R{number}");
        quick_part(
            &mut board,
            &mut history,
            &[(0, 1), (0, 2)],
            LayerSide::Top,
            &reference,
        )
        .unwrap();
    }
    let elapsed = started.elapsed();

    assert_eq!(board.components.len(), 500);
    assert_eq!(
        [geometry(&board, 1), geometry(&board, 2)],
        pads,
        "five hundred parts leave both pads where they were"
    );
    let entries: usize = history.undo.iter().map(recorded_entries).sum();
    assert_eq!(history.depth(), 500, "one undo step per part");
    assert_eq!(
        entries, 500,
        "each part records its own component and index, not two lists"
    );
    assert!(
        entries < 500 * 2,
        "the history is linear in the number of parts, not quadratic"
    );
    // 500 whole lists twice would be 500 * 501 entries, which is the number the
    // old commit held; print the real one next to the time it took.
    println!("500 quick parts: {entries} component entries, {elapsed:?} wall clock");
}

#[test]
fn deleting_a_part_leaves_the_flash_it_was_built_from_identical() {
    let mut board = one_pad_board();
    let flash = geometry(&board, 1);
    let layers = board.layers.len();
    let mut history = History::new(10);
    quick_part(&mut board, &mut history, &[(0, 1)], LayerSide::Top, "R1").unwrap();

    assert!(delete_component(&mut board, &mut history, 0));
    assert!(
        board.components.is_empty(),
        "the row the table shows is gone"
    );
    assert_eq!(
        geometry(&board, 1),
        flash,
        "the flash keeps its record and point"
    );
    assert_eq!(
        board.layers.len(),
        layers,
        "no layer was inserted or removed"
    );
    assert_eq!(
        board.layers[0].objects.len(),
        2,
        "nothing was deleted from copper"
    );
    assert_eq!(
        recorded_entries(&history.undo[0]),
        1,
        "a delete records the one component it removed"
    );

    history.undo(&mut board).unwrap();
    assert_eq!(board.components.len(), 1, "undo restores the part");
    assert_eq!(geometry(&board, 1), flash, "and still touches no flash");
}

#[test]
fn undo_restores_a_deleted_part_at_its_index_and_redo_removes_it_again() {
    let mut board = padded_board();
    let mut history = History::new(10);
    quick_part(&mut board, &mut history, &[(0, 1)], LayerSide::Top, "R1").unwrap();
    quick_part(
        &mut board,
        &mut history,
        &[(0, 1), (0, 2)],
        LayerSide::Top,
        "R2",
    )
    .unwrap();
    let before = board.components.clone();
    let second = board.components[1].clone();

    assert!(delete_component(&mut board, &mut history, 0));
    assert_eq!(board.components.len(), 1);
    assert_eq!(
        board.components[0], second,
        "the neighbour moves down and nothing else changes"
    );

    history.undo(&mut board).unwrap();
    assert_eq!(
        board.components, before,
        "undo puts the part back at the same index with the same pins"
    );

    history.redo(&mut board).unwrap();
    assert_eq!(
        board.components,
        vec![second],
        "redo removes the same entry again"
    );
}

#[test]
fn deleting_an_index_past_the_end_changes_nothing() {
    let mut board = padded_board();
    let mut history = History::new(10);
    quick_part(&mut board, &mut history, &[(0, 1)], LayerSide::Top, "R1").unwrap();

    assert!(!delete_component(&mut board, &mut history, 9));
    assert_eq!(board.components.len(), 1, "the part stays");
    assert_eq!(history.depth(), 1, "no step was recorded");
    assert!(
        !delete_component(&mut board, &mut history, 1),
        "the end is no index either"
    );
    assert_eq!(history.depth(), 1);
}

#[test]
fn deleting_several_parts_is_one_step_and_undo_restores_their_order() {
    let mut board = padded_board();
    let mut history = History::new(10);
    for (pads, reference) in [
        (&[(0, 1)][..], "R1"),
        (&[(0, 2)][..], "R2"),
        (&[(0, 1), (0, 2)][..], "R3"),
    ] {
        quick_part(&mut board, &mut history, pads, LayerSide::Top, reference).unwrap();
    }
    let before = board.components.clone();
    let depth = history.depth();

    assert_eq!(
        delete_components(&mut board, &mut history, &[0, 2, 2, 9]),
        2,
        "duplicates and an index past the end are ignored"
    );
    assert_eq!(
        board.components,
        vec![before[1].clone()],
        "the middle part keeps its place"
    );
    assert_eq!(history.depth(), depth + 1, "both removals are one step");

    history.undo(&mut board).unwrap();
    assert_eq!(
        board.components, before,
        "undo puts every part back at its original index"
    );
}
