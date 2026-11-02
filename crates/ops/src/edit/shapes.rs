//! Filled shapes placed as regions.
//!
//! Text and drawn polygons arrive as outlines with holes; both land on a layer
//! as region objects in one commit, so a whole word is one undo step.

use super::*;

/// Appends filled regions in one commit and returns how many were added.
///
/// The commit records the appended objects and the layer's previous length, so
/// nothing is copied: a word on a 44 000-object layer costs one object per
/// contour.
///
/// # Errors
///
/// Returns [`EditError::NoLayer`] when the layer is missing.
pub fn add_regions(
    board: &mut Board,
    history: &mut History,
    layer_index: usize,
    shapes: &[(Vec<Point>, Vec<Vec<Point>>)],
    label: &str,
) -> Result<usize, EditError> {
    let layer = board
        .layers
        .get(layer_index)
        .ok_or(EditError::NoLayer(layer_index))?;
    if shapes.is_empty() {
        return Ok(0);
    }
    let base_len = layer.objects.len();
    let mut added = Vec::with_capacity(shapes.len());
    let layer = &mut board.layers[layer_index];
    for (outer, holes) in shapes {
        let hole_rings = holes.iter().map(Vec::as_slice).collect::<Vec<_>>();
        let object = layer.add_object(ObjectKind::Region, 0, Nm::ZERO, outer, &hole_rings);
        added.push(Added {
            layer: layer_index,
            object,
            points: outer.clone(),
            holes: holes.clone(),
        });
    }
    let count = added.len();
    history.push(Commit {
        label: label.to_owned(),
        base_len: vec![(layer_index, base_len)],
        added,
        ..Commit::default()
    });
    Ok(count)
}

/// Appends a stroked polyline in one commit.
///
/// The contour drawing mode places a closed frame this way: a line along the
/// points instead of a filled region.
///
/// # Errors
///
/// Returns [`EditError::NoLayer`] when the layer is missing.
pub fn add_trace(
    board: &mut Board,
    history: &mut History,
    layer_index: usize,
    points: &[Point],
    width: Nm,
) -> Result<usize, EditError> {
    let layer = board
        .layers
        .get(layer_index)
        .ok_or(EditError::NoLayer(layer_index))?;
    if points.len() < 2 {
        return Ok(0);
    }
    let base_len = layer.objects.len();
    let layer = &mut board.layers[layer_index];
    let object = layer.add_object(ObjectKind::Trace, 0, width, points, &[]);
    history.push(Commit {
        label: "add polygon".to_owned(),
        base_len: vec![(layer_index, base_len)],
        added: vec![Added {
            layer: layer_index,
            object,
            points: points.to_vec(),
            holes: Vec::new(),
        }],
        ..Commit::default()
    });
    Ok(1)
}

/// Appends one closed stroked polygon in a single commit.
///
/// The ring is stored without a repeated first point; every reader closes it.
///
/// # Errors
///
/// Returns [`EditError::NoLayer`] when the layer is missing.
pub fn add_polygon(
    board: &mut Board,
    history: &mut History,
    layer_index: usize,
    ring: &[Point],
    width: Nm,
) -> Result<usize, EditError> {
    let layer = board
        .layers
        .get(layer_index)
        .ok_or(EditError::NoLayer(layer_index))?;
    if ring.len() < 3 {
        return Ok(0);
    }
    let base_len = layer.objects.len();
    let layer = &mut board.layers[layer_index];
    let object = layer.add_object(ObjectKind::Polygon, 0, width, ring, &[]);
    history.push(Commit {
        label: "add polygon".to_owned(),
        base_len: vec![(layer_index, base_len)],
        added: vec![Added {
            layer: layer_index,
            object,
            points: ring.to_vec(),
            holes: Vec::new(),
        }],
        ..Commit::default()
    });
    Ok(1)
}
