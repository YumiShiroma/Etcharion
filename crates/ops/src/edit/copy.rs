//! Copy: duplicate one object or a whole collected set in place.

use super::*;

/// Copies an object in place and returns the index of the copy.
///
/// The copy is the last object of the layer; selecting it lets the user drag it
/// away. Undo truncates the layer back to its previous length.
///
/// # Errors
///
/// Returns [`EditError`] when the layer or the object is missing.
pub fn duplicate(
    board: &mut Board,
    history: &mut History,
    layer_index: usize,
    object: usize,
) -> Result<usize, EditError> {
    let (layer, before) = capture_in(board, layer_index, object)?;
    let base_len = layer.objects.len();
    let attributes = before.object.attributes;

    let layer = &mut board.layers[layer_index];
    let holes = before.holes.iter().map(Vec::as_slice).collect::<Vec<_>>();
    let copy = layer.add_object_with_polarity(
        before.object.kind,
        before.object.aperture,
        before.object.width,
        &before.points,
        &holes,
        before.object.clear,
    );
    let index = layer.objects.len() - 1;
    if attributes != 0 {
        layer.assign_attributes(index, attributes);
    }
    // The copy shares the points, so the hint still describes it.
    layer.set_arc(index, before.object.arc);

    history.push(Commit {
        label: "copy".to_owned(),
        base_len: vec![(layer_index, base_len)],
        added: vec![Added {
            layer: layer_index,
            object: copy,
            points: before.points,
            holes: before.holes,
        }],
        ..Commit::default()
    });
    Ok(index)
}

/// Copies several objects in place as one undo step.
///
/// The copies are appended layer by layer, and the returned list names each
/// copy in the order the targets were given. One commit records every layer's
/// base length together with the copies, so undo removes the whole set and
/// redo puts it back without splitting it into one step per object.
///
/// # Errors
///
/// Returns [`EditError`] when a layer or object is missing.
pub fn duplicate_many(
    board: &mut Board,
    history: &mut History,
    targets: &[(usize, usize)],
) -> Result<Vec<(usize, usize)>, EditError> {
    let mut before_list = Vec::with_capacity(targets.len());
    for &(layer_index, object) in targets {
        let (_, before) = capture_in(board, layer_index, object)?;
        before_list.push((layer_index, before));
    }
    let mut base_len: Vec<(usize, usize)> = Vec::new();
    for &(layer_index, _) in &before_list {
        if !base_len.iter().any(|(layer, _)| *layer == layer_index) {
            base_len.push((layer_index, board.layers[layer_index].objects.len()));
        }
    }
    let mut added = Vec::with_capacity(before_list.len());
    let mut copies = Vec::with_capacity(before_list.len());
    for (layer_index, before) in before_list {
        let attributes = before.object.attributes;
        let layer = &mut board.layers[layer_index];
        let holes = before.holes.iter().map(Vec::as_slice).collect::<Vec<_>>();
        let copy = layer.add_object_with_polarity(
            before.object.kind,
            before.object.aperture,
            before.object.width,
            &before.points,
            &holes,
            before.object.clear,
        );
        let index = layer.objects.len() - 1;
        if attributes != 0 {
            layer.assign_attributes(index, attributes);
        }
        layer.set_arc(index, before.object.arc);
        added.push(Added {
            layer: layer_index,
            object: copy,
            points: before.points,
            holes: before.holes,
        });
        copies.push((layer_index, index));
    }
    history.push(Commit {
        label: "copy".to_owned(),
        base_len,
        added,
        ..Commit::default()
    });
    Ok(copies)
}
