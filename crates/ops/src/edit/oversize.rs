//! Oversize and undersize: grow or shrink what is selected.
//!
//! The command is dimensional, not positional: a trace gets a wider or narrower
//! stroke, a pad gets a larger or smaller aperture. Because an aperture is shared
//! by every flash of its D-code, a resized pad gets an aperture of its own — the
//! new size is looked up among the existing ones first so a repeated command does
//! not litter the table.
//!
//! The result lands either in place or on a new layer. The second form is the
//! reference's "destination" choice: the resized copies go to a layer of their
//! own at exactly the source coordinates, and the source keeps its size, so the
//! two versions can be compared or used separately.

use super::*;
use etcharion_model::{Aperture, ApertureShape};
use std::collections::BTreeMap;

/// Scales one dimension by the percentage and adds the millimetre change.
struct Size {
    grow: Nm,
    percent: f64,
}

impl Size {
    fn scaled(&self, value: Nm) -> Nm {
        let scaled = value.get() as f64 * self.percent / 100.0;
        Nm::new((scaled.round() as i64).max(1))
    }

    fn of(&self, value: Nm) -> Nm {
        Nm::new((self.scaled(value).get() + self.grow.get()).max(1_000))
    }
}

/// The size a shape takes after the command.
///
/// `grow` is the change of the dimension itself — a pad of 0.8 mm told to grow by
/// −0.05 mm is 0.75 mm across, not 0.7 — and `percent` scales that original size.
/// Both are applied, so a dialog that uses one can leave the other neutral.
pub(super) fn resized(shape: &ApertureShape, grow: Nm, percent: f64) -> Option<ApertureShape> {
    let size = Size { grow, percent };
    Some(match shape {
        ApertureShape::Circle { diameter } => ApertureShape::Circle {
            diameter: size.of(*diameter),
        },
        ApertureShape::Rectangle {
            width,
            height,
            rotation,
            corner,
            mirror,
            corner_size,
        } => ApertureShape::Rectangle {
            width: size.of(*width),
            height: size.of(*height),
            rotation: *rotation,
            corner: *corner,
            mirror: *mirror,
            corner_size: if corner_size.get() > 0 {
                size.of(*corner_size)
            } else {
                *corner_size
            },
        },
        ApertureShape::Obround {
            width,
            height,
            rotation,
        } => ApertureShape::Obround {
            width: size.of(*width),
            height: size.of(*height),
            rotation: *rotation,
        },
        ApertureShape::RoundedRectangle {
            width,
            height,
            radius,
            rotation,
        } => ApertureShape::RoundedRectangle {
            width: size.of(*width),
            height: size.of(*height),
            radius: size.of(*radius),
            rotation: *rotation,
        },
        ApertureShape::Polygon {
            diameter,
            vertices,
            rotation,
        } => ApertureShape::Polygon {
            diameter: size.of(*diameter),
            vertices: *vertices,
            rotation: *rotation,
        },
        ApertureShape::Donut {
            width,
            height,
            thickness,
            rotation,
        } => ApertureShape::Donut {
            width: size.of(*width),
            height: size.of(*height),
            thickness: size.of(*thickness),
            rotation: *rotation,
        },
        ApertureShape::Thermal {
            outer,
            inner,
            spokes,
            spoke_angle,
            gap,
            rotation,
        } => ApertureShape::Thermal {
            outer: size.of(*outer),
            inner: size.of(*inner),
            spokes: *spokes,
            spoke_angle: *spoke_angle,
            gap: size.of(*gap),
            rotation: *rotation,
        },
        ApertureShape::DPack {
            width,
            height,
            gap_x,
            gap_y,
            columns,
            rows,
            corner,
            rotation,
        } => ApertureShape::DPack {
            width: size.of(*width),
            height: size.of(*height),
            gap_x: size.of(*gap_x),
            gap_y: size.of(*gap_y),
            columns: *columns,
            rows: *rows,
            corner: size.of(*corner),
            rotation: *rotation,
        },
        ApertureShape::HomePlate {
            width,
            height,
            cut,
            corner_radius,
            rotation,
            variant,
        } => ApertureShape::HomePlate {
            width: size.of(*width),
            height: size.of(*height),
            cut: size.of(*cut),
            corner_radius: size.of(*corner_radius),
            rotation: *rotation,
            variant: *variant,
        },
        ApertureShape::Outline { points } => ApertureShape::Outline {
            points: resized_outline(points, grow, percent)?,
        },
        _ => return None,
    })
}

/// Scales an outline about its own bounding-box centre, then applies the
/// dimensional change as an offset of half that amount on every side.
///
/// The other shapes are centred on their flash origin, so scaling them leaves
/// the pad centre where it was; an outline carries its own vertices and may
/// sit off-centre, so it scales about its centre too. A negative change erodes
/// the ring; a shape that closes leaves no opening and returns `None`.
fn resized_outline(points: &[Point], grow: Nm, percent: f64) -> Option<Vec<Point>> {
    if points.len() < 3 {
        return None;
    }
    let mut min_x = points[0].x.get();
    let mut max_x = min_x;
    let mut min_y = points[0].y.get();
    let mut max_y = min_y;
    for point in points.iter().skip(1) {
        min_x = min_x.min(point.x.get());
        max_x = max_x.max(point.x.get());
        min_y = min_y.min(point.y.get());
        max_y = max_y.max(point.y.get());
    }
    let centre_x = (min_x + max_x) as f64 / 2.0;
    let centre_y = (min_y + max_y) as f64 / 2.0;
    let scale = percent / 100.0;
    let mut outline = points
        .iter()
        .map(|point| {
            let x = centre_x + (point.x.get() as f64 - centre_x) * scale;
            let y = centre_y + (point.y.get() as f64 - centre_y) * scale;
            Point::new(Nm::new(x.round() as i64), Nm::new(y.round() as i64))
        })
        .collect::<Vec<_>>();
    let offset = (grow.get() as f64 / 2.0).round() as i64;
    if offset != 0 {
        let mut islands = if offset > 0 {
            etcharion_geom::grow(&outline, Nm::new(offset))
        } else {
            etcharion_geom::shrink(&outline, Nm::new(offset.checked_neg()?))
        }
        .ok()?;
        islands.sort_by_key(|island| std::cmp::Reverse(etcharion_geom::area(&island.outer)));
        outline = islands.into_iter().next()?.outer;
    }
    Some(outline)
}

/// The resized copies and the aperture table that defines them.
struct Copies {
    /// Object index in the source layer and its resized state.
    after: Vec<(usize, Snapshot)>,
    /// The source's table plus any aperture the resize had to add.
    apertures: BTreeMap<u32, Aperture>,
}

/// Measures every selected object and leaves the geometry untouched.
fn measure(
    board: &Board,
    layer_index: usize,
    objects: &[usize],
    grow: Nm,
    percent: f64,
) -> Result<Copies, EditError> {
    let layer = board
        .layers
        .get(layer_index)
        .ok_or(EditError::NoLayer(layer_index))?;
    let mut apertures = layer.apertures.clone();
    let mut after = Vec::new();
    for &index in objects {
        let (_, before) = capture_in(board, layer_index, index)?;
        let object = match before.object.kind {
            ObjectKind::Trace | ObjectKind::Arc | ObjectKind::Polygon => {
                let width = (before.object.width.get() as f64 * percent / 100.0).round() as i64
                    + grow.get();
                GraphicObject {
                    width: Nm::new(width.max(1_000)),
                    ..before.object
                }
            }
            ObjectKind::Flash => {
                let Some(current) = layer.apertures.get(&before.object.aperture) else {
                    continue;
                };
                let Some(shape) = resized(&current.shape, grow, percent) else {
                    continue;
                };
                let code = match apertures
                    .values()
                    .find(|aperture| aperture.shape == shape)
                    .map(|aperture| aperture.code)
                {
                    Some(code) => code,
                    None => etcharion_model::alloc_aperture(&mut apertures, shape),
                };
                GraphicObject {
                    aperture: code,
                    ..before.object
                }
            }
            ObjectKind::Region => continue,
        };
        after.push((
            index,
            Snapshot {
                object,
                points: before.points,
                holes: before.holes,
            },
        ));
    }
    Ok(Copies { after, apertures })
}

/// Grows (`grow` positive) or shrinks the selected traces and pads in place.
///
/// # Errors
///
/// Returns [`EditError::NoLayer`] or [`EditError::NoObject`] when a target is
/// missing.
pub fn oversize(
    board: &mut Board,
    history: &mut History,
    layer_index: usize,
    objects: &[usize],
    grow: Nm,
    percent: f64,
) -> Result<usize, EditError> {
    let Copies { after, apertures } = measure(board, layer_index, objects, grow, percent)?;
    board.layers[layer_index].apertures = apertures;
    let mut changes = Vec::with_capacity(after.len());
    for (index, snapshot) in after {
        let (_, before) = capture_in(board, layer_index, index)?;
        let layer = &mut board.layers[layer_index];
        snapshot.restore(layer, index);
        changes.push(Change {
            layer: layer_index,
            object: index,
            before,
            after: snapshot,
        });
    }
    let count = changes.len();
    history.push(Commit {
        label: "oversize".to_owned(),
        changes,
        ..Commit::default()
    });
    Ok(count)
}

/// Copies the selected objects, resized, onto a new layer at the same
/// coordinates.
///
/// The source layer keeps its geometry and its size; the copy carries the type,
/// side and colours of the source, and only the apertures its objects use. The
/// whole operation is one commit, so undo removes the layer in one step.
///
/// Returns the new layer's index, or `None` when nothing in the selection can be
/// resized — no layer is created for an empty result.
///
/// # Errors
///
/// Returns [`EditError::NoLayer`] or [`EditError::NoObject`] when a target is
/// missing.
pub fn oversize_to_new_layer(
    board: &mut Board,
    history: &mut History,
    layer_index: usize,
    objects: &[usize],
    grow: Nm,
    percent: f64,
    name: &str,
) -> Result<Option<usize>, EditError> {
    let source = board
        .layers
        .get(layer_index)
        .ok_or(EditError::NoLayer(layer_index))?;
    let (ty, side, colors) = (source.ty, source.side, source.colors);
    let Copies { after, apertures } = measure(board, layer_index, objects, grow, percent)?;
    if after.is_empty() {
        return Ok(None);
    }

    let mut layer = Layer::with_type(unique_name(board, name), ty, side);
    layer.colors = colors;
    for (_, snapshot) in &after {
        if snapshot.object.aperture != 0
            && let Some(aperture) = apertures.get(&snapshot.object.aperture)
        {
            layer.apertures.insert(aperture.code, aperture.clone());
        }
        let holes = snapshot.holes.iter().map(Vec::as_slice).collect::<Vec<_>>();
        layer.add_object_with_polarity(
            snapshot.object.kind,
            snapshot.object.aperture,
            snapshot.object.width,
            &snapshot.points,
            &holes,
            snapshot.object.clear,
        );
    }

    let index = board.layers.len();
    board.push(layer.clone());
    history.push(Commit::layers(
        "oversize",
        vec![LayerEdit {
            index,
            before: None,
            after: Some(layer),
        }],
    ));
    Ok(Some(index))
}

/// A layer name no other layer wears: the base, then `base 2`, `base 3`…
fn unique_name(board: &Board, base: &str) -> String {
    let base = match base.trim() {
        "" => "Resized layer",
        trimmed => trimmed,
    };
    let taken = |candidate: &str| {
        board
            .layers
            .iter()
            .any(|layer| layer.name.eq_ignore_ascii_case(candidate))
    };
    if !taken(base) {
        return base.to_owned();
    }
    let mut number = 2;
    loop {
        let candidate = format!("{base} {number}");
        if !taken(&candidate) {
            return candidate;
        }
        number += 1;
    }
}
