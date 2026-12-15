//! Turning drawn polygons into pads.
//!
//! A filled region is graphics: it carries no D-code, so it cannot be a pad until
//! an aperture exists for it. This module builds that aperture from the region's
//! own outline and swaps the region for a flash of it.

use super::*;

/// The quarter turns a rotation asks for, when it is a multiple of 90°.
pub(super) fn quarter_turns(degrees: f64) -> Option<i32> {
    let turns = (degrees / 90.0).round();
    if turns.is_finite() && (degrees - turns * 90.0).abs() <= 1e-9 {
        Some(turns as i32)
    } else {
        None
    }
}

/// Rotates one flash's aperture on the working table, returning its new code.
pub(super) fn turn_aperture(
    apertures: &mut BTreeMap<u32, Aperture>,
    code: u32,
    quarter: i32,
) -> Option<u32> {
    let original = apertures.get(&code)?.shape.clone();
    let turned = original.rotated(quarter);
    if turned == original {
        return Some(code);
    }
    if let Some(existing) = apertures.values().find(|aperture| aperture.shape == turned) {
        return Some(existing.code);
    }
    Some(etcharion_model::alloc_aperture(apertures, turned))
}

/// Mirrors one flash's aperture on the working table, returning its new code.
pub(super) fn mirror_aperture(
    apertures: &mut BTreeMap<u32, Aperture>,
    code: u32,
    axis: Mirror,
) -> Option<u32> {
    let original = apertures.get(&code)?.shape.clone();
    let mirrored = original.mirrored(axis);
    if mirrored == original {
        return Some(code);
    }
    if let Some(existing) = apertures
        .values()
        .find(|aperture| aperture.shape == mirrored)
    {
        return Some(existing.code);
    }
    Some(etcharion_model::alloc_aperture(apertures, mirrored))
}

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
        let (_, before) = capture_in(board, layer_index, index)?;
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
        let extent = Extent::of(&before.points);
        let centre = Point::new(
            Nm::new(extent.min_x + (extent.max_x - extent.min_x) / 2),
            Nm::new(extent.min_y + (extent.max_y - extent.min_y) / 2),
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
                None => etcharion_model::alloc_aperture(&mut apertures, shape),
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
