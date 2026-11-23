//! Net attributes on graphic objects.

use super::*;

/// Sets or clears the `.N` net on the given objects as one undo step.
///
/// The attribute is X2 metadata: it labels the object, it does not rebuild the
/// copper. An empty name clears it. A move or copy keeps the attribute because
/// `Snapshot` restores it.
///
/// # Errors
///
/// Returns [`EditError::NoLayer`] or [`EditError::NoObject`] when a target is
/// missing.
pub fn set_net(
    board: &mut Board,
    history: &mut History,
    targets: &[(usize, usize)],
    net: Option<&str>,
) -> Result<usize, EditError> {
    let name = net.map(str::trim).filter(|name| !name.is_empty());
    // Two passes: a target that is missing must leave every other object as it
    // was, so nothing is written until every target has been captured and its
    // attribute set built. `transform_targets` uses the same shape.
    let mut prepared = Vec::with_capacity(targets.len());
    for &(layer_index, object_index) in targets {
        let (layer, before) = capture_in(board, layer_index, object_index)?;
        let mut attributes = layer
            .object_attributes(&before.object)
            .cloned()
            .unwrap_or_default();
        match name {
            Some(name) => {
                attributes.insert(".N".to_owned(), name.to_owned());
            }
            None => {
                attributes.remove(".N");
            }
        }
        prepared.push((layer_index, object_index, attributes, before));
    }
    let mut changes = Vec::with_capacity(prepared.len());
    for (layer_index, object_index, attributes, before) in prepared {
        let layer = &mut board.layers[layer_index];
        let code = layer.intern_attributes(&attributes);
        layer.assign_attributes(object_index, code);
        let after = Snapshot::capture(layer, object_index).ok_or(EditError::NoObject {
            layer: layer_index,
            object: object_index,
        })?;
        changes.push(Change {
            layer: layer_index,
            object: object_index,
            before,
            after,
        });
    }
    let count = changes.len();
    history.push(Commit {
        label: "set net".to_owned(),
        changes,
        ..Commit::default()
    });
    Ok(count)
}

#[cfg(test)]
mod tests {
    use super::*;
    use etcharion_model::{Aperture, ApertureShape, LayerSide};

    #[test]
    fn a_net_is_set_and_undone() {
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
            &[Point::new(Nm::ZERO, Nm::ZERO)],
            &[],
        );
        let mut board = Board::new();
        board.push(layer);
        let mut history = History::new(4);

        assert_eq!(
            set_net(&mut board, &mut history, &[(0, 0)], Some("GND")).expect("set"),
            1
        );
        let object = board.layers[0].objects[0];
        assert_eq!(
            board.layers[0]
                .object_attributes(&object)
                .and_then(|attributes| attributes.get(".N"))
                .map(String::as_str),
            Some("GND")
        );

        history.undo(&mut board).expect("undo");
        let object = board.layers[0].objects[0];
        assert!(
            board.layers[0]
                .object_attributes(&object)
                .and_then(|attributes| attributes.get(".N"))
                .is_none()
        );
        history.redo(&mut board).expect("redo");
        let object = board.layers[0].objects[0];
        assert_eq!(
            board.layers[0]
                .object_attributes(&object)
                .and_then(|attributes| attributes.get(".N"))
                .map(String::as_str),
            Some("GND")
        );

        translate(
            &mut board,
            &mut history,
            0,
            &[0],
            Nm::new(1_000_000),
            Nm::ZERO,
        )
        .expect("move");
        let object = board.layers[0].objects[0];
        assert_eq!(
            board.layers[0]
                .object_attributes(&object)
                .and_then(|attributes| attributes.get(".N"))
                .map(String::as_str),
            Some("GND"),
            "a move keeps the net"
        );
    }

    #[test]
    fn a_refused_net_leaves_the_board_identical_and_records_no_step() {
        let mut layer = Layer::new("F.Cu", LayerKind::Copper, LayerSide::Top);
        layer.add_object(
            ObjectKind::Flash,
            10,
            Nm::ZERO,
            &[Point::new(Nm::ZERO, Nm::ZERO)],
            &[],
        );
        let mut board = Board::new();
        board.push(layer);
        let mut history = History::new(4);
        let before = format!("{board:?}");

        let result = set_net(&mut board, &mut history, &[(0, 0), (0, 9)], Some("GND"));

        assert!(matches!(
            result,
            Err(EditError::NoObject {
                layer: 0,
                object: 9
            })
        ));
        assert_eq!(
            format!("{board:?}"),
            before,
            "the valid target must not be written when a later one is missing"
        );
        assert_eq!(history.depth(), 0, "a refused command writes no step");
    }
}
