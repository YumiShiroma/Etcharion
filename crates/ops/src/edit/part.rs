//! Quick part: a component built from the pads that stand for its pins.
//!
//! The pads are already on the board; the command only records the component —
//! its designator, side, pin positions and the centre of the rectangle around
//! the picked pads. Moving the pads later does not move the component, which is
//! the same trade the reference makes: a quick part marks a placement, it does
//! not own the copper.

use super::*;

/// Creates a component from the picked pads and returns its index.
///
/// # Errors
///
/// Returns [`EditError::EmptyReference`] for a blank designator,
/// [`EditError::DuplicateReference`] when another component wears it, and
/// [`EditError::NoLayer`], [`EditError::NoObject`] or [`EditError::NotAFlash`]
/// when a pick is not a pad.
pub fn quick_part(
    board: &mut Board,
    history: &mut History,
    pins: &[(usize, usize)],
    side: LayerSide,
    reference: &str,
) -> Result<usize, EditError> {
    let reference = reference.trim();
    if reference.is_empty() {
        return Err(EditError::EmptyReference);
    }
    if board
        .components
        .iter()
        .any(|component| component.reference.eq_ignore_ascii_case(reference))
    {
        return Err(EditError::DuplicateReference(reference.to_owned()));
    }

    let mut component_pins = Vec::with_capacity(pins.len());
    let mut min = (i64::MAX, i64::MAX);
    let mut max = (i64::MIN, i64::MIN);
    for &(layer, object) in pins {
        let row = board.layers.get(layer).ok_or(EditError::NoLayer(layer))?;
        let picked = row
            .objects
            .get(object)
            .ok_or(EditError::NoObject { layer, object })?;
        if picked.kind != ObjectKind::Flash {
            return Err(EditError::NotAFlash { layer, object });
        }
        let centre = row
            .object_points(picked)
            .first()
            .copied()
            .ok_or(EditError::NoObject { layer, object })?;
        if let Some(bounds) = row.object_bounds_geometry(picked) {
            min.0 = min.0.min(bounds.min().x.get());
            min.1 = min.1.min(bounds.min().y.get());
            max.0 = max.0.max(bounds.max().x.get());
            max.1 = max.1.max(bounds.max().y.get());
        }
        component_pins.push(ComponentPin::new(
            format!("{}", component_pins.len() + 1),
            centre,
        ));
    }
    if component_pins.is_empty() {
        return Err(EditError::NoObject {
            layer: 0,
            object: 0,
        });
    }
    let position = if min.0 <= max.0 {
        Point::new(
            Nm::new(min.0 + (max.0 - min.0) / 2),
            Nm::new(min.1 + (max.1 - min.1) / 2),
        )
    } else {
        Point::ORIGIN
    };

    let mut properties = std::collections::BTreeMap::new();
    if min.0 <= max.0 {
        // The rectangle of the pads, which is what the board draws: the pins
        // alone would be centres without a size.
        properties.insert(
            "outline".to_owned(),
            format!("{},{},{},{}", min.0, min.1, max.0, max.1),
        );
    }
    let component = Component {
        reference: reference.to_owned(),
        value: String::new(),
        footprint: String::new(),
        side,
        position,
        rotation: etcharion_model::Deg::ZERO,
        pins: component_pins,
        properties,
    };
    let index = board.components.len();
    board.components.push(component.clone());
    history.push(Commit::component_added("quick part", index, component));
    Ok(index)
}

/// Removes the component at `index` and returns whether the list changed.
///
/// Only `board.components` shrinks: the pads a part was built from are flashes
/// on their layer, and no layer, aperture, colour or layer count is touched, so
/// the history holds one [`ComponentEdit::Removed`] and undo reinserts the same
/// component at the same index.
///
/// An index past the end is a no-op, not an error: a row drawn in one frame can
/// be stale by the time its command runs.
pub fn delete_component(board: &mut Board, history: &mut History, index: usize) -> bool {
    let Some(component) = board.components.get(index).cloned() else {
        return false;
    };
    board.components.remove(index);
    history.push(Commit::component_removed("delete part", index, component));
    true
}

/// Removes every named component as one undo step and returns how many went.
///
/// The indices are read as the operator picked them. They are de-duplicated and
/// removed from the highest down, so each removal leaves the lower indices it
/// still has to use untouched; the commit records them in that same order, and
/// undo inserts them back smallest first at their original positions. An index
/// past the end is skipped, like [`delete_component`].
pub fn delete_components(board: &mut Board, history: &mut History, indices: &[usize]) -> usize {
    let mut targets: Vec<usize> = indices
        .iter()
        .copied()
        .filter(|index| *index < board.components.len())
        .collect();
    targets.sort_unstable();
    targets.dedup();
    if targets.is_empty() {
        return 0;
    }
    let mut edits = Vec::with_capacity(targets.len());
    for index in targets.iter().rev() {
        let component = board.components.remove(*index);
        edits.push(ComponentEdit::Removed {
            index: *index,
            component,
        });
    }
    let removed = edits.len();
    history.push(Commit {
        label: "delete parts".to_owned(),
        components: edits,
        ..Commit::default()
    });
    removed
}
