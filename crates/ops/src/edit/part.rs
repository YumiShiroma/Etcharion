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
    let before = board.components.clone();
    let index = board.components.len();
    board.components.push(component);
    history.push(Commit::components(
        "quick part",
        before,
        board.components.clone(),
    ));
    Ok(index)
}
