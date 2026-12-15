//! Copy: duplicate one object or a whole collected set in place.

use super::*;
use etcharion_model::ApertureShape;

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
    copy_many_to(board, history, targets, None, Nm::ZERO, Nm::ZERO)
}

/// One object captured before a copy, with the aperture shape and attributes
/// it carries so a copy onto another layer can remap them.
struct CopySource {
    layer: usize,
    before: Snapshot,
    shape: Option<ApertureShape>,
    drill: Option<DrillTool>,
    attributes: Option<BTreeMap<String, String>>,
}

/// Copies objects to their own layers, or all onto `destination`, shifted by
/// `dx`/`dy`, as one undo step.
///
/// A copy that changes layer keeps the aperture shape: an identical aperture
/// already on the destination is reused, otherwise one is allocated there and
/// the copy points at the new D-code. Attributes and the drill tool follow the
/// shape. A copy on the original layer keeps its D-code.
///
/// # Errors
///
/// Returns [`EditError`] when a layer or object is missing.
pub fn copy_many_to(
    board: &mut Board,
    history: &mut History,
    targets: &[(usize, usize)],
    destination: Option<usize>,
    dx: Nm,
    dy: Nm,
) -> Result<Vec<(usize, usize)>, EditError> {
    if let Some(index) = destination
        && board.layers.get(index).is_none()
    {
        return Err(EditError::NoLayer(index));
    }
    let mut sources = Vec::with_capacity(targets.len());
    for &(layer_index, object) in targets {
        let (layer, before) = capture_in(board, layer_index, object)?;
        let shape = (before.object.aperture != 0)
            .then(|| {
                layer
                    .apertures
                    .get(&before.object.aperture)
                    .map(|aperture| aperture.shape.clone())
            })
            .flatten();
        let drill = layer.drill_tools.get(&before.object.aperture).copied();
        let attributes = layer.object_attributes(&before.object).cloned();
        sources.push(CopySource {
            layer: layer_index,
            before,
            shape,
            drill,
            attributes,
        });
    }
    let mut base_len: Vec<(usize, usize)> = Vec::new();
    for source in &sources {
        let target = destination.unwrap_or(source.layer);
        if !base_len.iter().any(|(layer, _)| *layer == target) {
            base_len.push((target, board.layers[target].objects.len()));
        }
    }
    let mut added = Vec::with_capacity(sources.len());
    let mut copies = Vec::with_capacity(sources.len());
    for source in sources {
        let target = destination.unwrap_or(source.layer);
        let code = copy_code(&mut board.layers[target], target, source.layer, &source);
        let points: Vec<Point> = source
            .before
            .points
            .iter()
            .map(|point| Point::new(point.x + dx, point.y + dy))
            .collect();
        let holes: Vec<Vec<Point>> = source
            .before
            .holes
            .iter()
            .map(|ring| {
                ring.iter()
                    .map(|point| Point::new(point.x + dx, point.y + dy))
                    .collect()
            })
            .collect();
        let arc = source.before.object.arc.map(|spec| ArcSpec {
            centre: Point::new(spec.centre.x + dx, spec.centre.y + dy),
            clockwise: spec.clockwise,
        });
        let layer = &mut board.layers[target];
        let hole_refs: Vec<&[Point]> = holes.iter().map(Vec::as_slice).collect();
        let mut copy = layer.add_object_with_polarity(
            source.before.object.kind,
            code,
            source.before.object.width,
            &points,
            &hole_refs,
            source.before.object.clear,
        );
        let index = layer.objects.len() - 1;
        if let Some(attributes) = source.attributes {
            let id = layer.intern_attributes(&attributes);
            layer.assign_attributes(index, id);
            copy.attributes = id;
        }
        layer.set_arc(index, arc);
        copy.arc = arc;
        added.push(Added {
            layer: target,
            object: copy,
            points,
            holes,
        });
        copies.push((target, index));
    }
    history.push(Commit {
        label: "copy".to_owned(),
        base_len,
        added,
        ..Commit::default()
    });
    Ok(copies)
}

/// The D-code a copy uses on `target`, allocating or reusing an aperture by
/// shape when the copy leaves its source layer.
fn copy_code(
    target: &mut Layer,
    target_layer: usize,
    source_layer: usize,
    source: &CopySource,
) -> u32 {
    let old = source.before.object.aperture;
    if old == 0 || source_layer == target_layer {
        return old;
    }
    let Some(shape) = &source.shape else {
        return old;
    };
    let existing = target
        .apertures
        .values()
        .find(|aperture| aperture.shape == *shape)
        .map(|aperture| aperture.code);
    let code = existing.unwrap_or_else(|| target.alloc_aperture(shape.clone()));
    if let Some(drill) = source.drill
        && !target.drill_tools.contains_key(&code)
    {
        target.drill_tools.insert(code, drill);
    }
    code
}
