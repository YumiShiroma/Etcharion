//! Layer alignment by one object on each layer.
//!
//! The reference layer keeps its place; the other layer is translated so the
//! two picked objects' bounding-box centres coincide. Translation only:
//! rotating or scaling a layer would change the geometry the user is
//! correcting, not its placement, and a rotation would have to rotate every
//! aperture in the table with it.

use super::*;

/// The shift an alignment applied, in nanometres.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AlignShift {
    /// Horizontal shift.
    pub dx: Nm,
    /// Vertical shift.
    pub dy: Nm,
}

/// Moves every object of `source` so the picked source object's bounding-box
/// centre lands on the picked reference object's centre.
///
/// Returns `None` when the centres already coincide: nothing moves, so nothing
/// is recorded in the history.
///
/// # Errors
///
/// Returns [`EditError::NoLayer`] or [`EditError::NoObject`] when a layer or a
/// picked object is missing, or when an object has no bounds to centre.
pub fn align_layer(
    board: &mut Board,
    history: &mut History,
    source: usize,
    reference: usize,
    source_object: usize,
    reference_object: usize,
) -> Result<Option<AlignShift>, EditError> {
    let source_centre = object_centre(board, source, source_object)?;
    let reference_centre = object_centre(board, reference, reference_object)?;
    let shift = AlignShift {
        dx: Nm::new(reference_centre.x.get() - source_centre.x.get()),
        dy: Nm::new(reference_centre.y.get() - source_centre.y.get()),
    };
    if shift.dx == Nm::ZERO && shift.dy == Nm::ZERO {
        return Ok(None);
    }
    let targets = (0..board.layers[source].objects.len())
        .map(|object| (source, object))
        .collect::<Vec<_>>();
    if targets.is_empty() {
        return Ok(None);
    }
    super::transform_targets(
        board,
        history,
        "align layers",
        &targets,
        false,
        super::ShapeTransform::None,
        |point| Point::new(point.x + shift.dx, point.y + shift.dy),
    )?;
    Ok(Some(shift))
}

/// Bounding-box centre of one object, the point an alignment matches.
fn object_centre(board: &Board, layer: usize, object: usize) -> Result<Point, EditError> {
    let row = board.layers.get(layer).ok_or(EditError::NoLayer(layer))?;
    let picked = row
        .objects
        .get(object)
        .ok_or(EditError::NoObject { layer, object })?;
    row.object_bounds_geometry(picked)
        .map(|bounds| bounds.centre())
        .ok_or(EditError::NoObject { layer, object })
}
