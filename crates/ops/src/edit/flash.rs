//! Turning drawn polygons into pads.
//!
//! A filled region is graphics: it carries no D-code, so it cannot be a pad until
//! an aperture exists for it. This module builds that aperture from the region's
//! own outline and swaps the region for a flash of it.

use super::*;

/// Turns drawn polygons into flashes of an aperture built from their outline.
///
/// The objects that need this are graphics: a filled region carries no D-code,
/// so it cannot be a pad until an aperture exists for it. Each region becomes a
/// flash whose aperture is its own outline, taken relative to the region's
/// centre; identical outlines share one aperture. A trace is a line and stays
/// one — it has no area to turn into a pad.
///
/// The change is one commit. Undo restores the regions; the aperture the command
/// created stays in the layer's table, unused and harmless, because the commit
/// records objects rather than the D-code table.
///
/// # Errors
///
/// Returns [`EditError::NoLayer`] or [`EditError::NoObject`] when a target is
/// missing.
pub fn draw_to_flash(
    board: &mut Board,
    history: &mut History,
    layer_index: usize,
    objects: &[usize],
) -> Result<usize, EditError> {
    let layer = board
        .layers
        .get(layer_index)
        .ok_or(EditError::NoLayer(layer_index))?;
    let mut changes = Vec::new();
    let mut apertures = layer.apertures.clone();
    for &index in objects {
        let before = Snapshot::capture(layer, index).ok_or(EditError::NoObject {
            layer: layer_index,
            object: index,
        })?;
        // A region gets an aperture built from its outline. A line that already
        // carries one — a draw command with a round tool — becomes a flash of
        // that same aperture; a line without one has nothing to flash with.
        let is_region = before.object.kind == ObjectKind::Region;
        if !is_region && before.object.aperture == 0 {
            continue;
        }
        if before.points.is_empty() || (is_region && before.points.len() < 3) {
            continue;
        }
        let (mut min_x, mut min_y) = (i64::MAX, i64::MAX);
        let (mut max_x, mut max_y) = (i64::MIN, i64::MIN);
        for point in &before.points {
            min_x = min_x.min(point.x.get());
            min_y = min_y.min(point.y.get());
            max_x = max_x.max(point.x.get());
            max_y = max_y.max(point.y.get());
        }
        let centre = Point::new(
            Nm::new(min_x + (max_x - min_x) / 2),
            Nm::new(min_y + (max_y - min_y) / 2),
        );
        let code = if is_region {
            let outline = before
                .points
                .iter()
                .map(|point| {
                    Point::new(
                        Nm::new(point.x.get() - centre.x.get()),
                        Nm::new(point.y.get() - centre.y.get()),
                    )
                })
                .collect::<Vec<_>>();
            let shape = etcharion_model::ApertureShape::Outline { points: outline };
            match apertures
                .values()
                .find(|aperture| aperture.shape == shape)
                .map(|aperture| aperture.code)
            {
                Some(code) => code,
                None => {
                    let code = apertures.keys().next_back().copied().unwrap_or(9) + 1;
                    apertures.insert(
                        code,
                        etcharion_model::Aperture {
                            code,
                            shape: shape.clone(),
                        },
                    );
                    code
                }
            }
        } else {
            before.object.aperture
        };
        let after = Snapshot {
            object: GraphicObject {
                kind: ObjectKind::Flash,
                aperture: code,
                width: Nm::ZERO,
                clear: before.object.clear,
                ..before.object
            },
            points: vec![centre],
            holes: Vec::new(),
        };
        changes.push(Change {
            layer: layer_index,
            object: index,
            before,
            after,
        });
    }

    let layer = &mut board.layers[layer_index];
    layer.apertures = apertures;
    for change in &changes {
        change.after.restore(layer, change.object);
    }
    let count = changes.len();
    history.push(Commit {
        label: "draw to flash".to_owned(),
        changes,
        ..Commit::default()
    });
    Ok(count)
}

/// Places one flash of a D-code that is already defined on the layer.
///
/// The pad is appended and the commit records only that object and the layer's
/// previous length, so placing a pad on a million-object layer copies nothing.
/// Returns the new object's index.
///
/// # Errors
///
/// Returns [`EditError::NoLayer`] when the layer is missing and
/// [`EditError::NoAperture`] when the D-code is not defined on it.
pub fn place_flash(
    board: &mut Board,
    history: &mut History,
    layer_index: usize,
    code: u32,
    at: Point,
) -> Result<usize, EditError> {
    let layer = board
        .layers
        .get(layer_index)
        .ok_or(EditError::NoLayer(layer_index))?;
    if !layer.apertures.contains_key(&code) {
        return Err(EditError::NoAperture {
            layer: layer_index,
            code,
        });
    }
    let base_len = layer.objects.len();
    let layer = &mut board.layers[layer_index];
    let object = layer.add_object(ObjectKind::Flash, code, Nm::ZERO, &[at], &[]);
    let index = layer.objects.len() - 1;
    history.push(Commit {
        label: "add flash".to_owned(),
        base_len: vec![(layer_index, base_len)],
        added: vec![Added {
            layer: layer_index,
            object,
            points: vec![at],
            holes: Vec::new(),
        }],
        ..Commit::default()
    });
    Ok(index)
}
