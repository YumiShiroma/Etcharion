//! The copper growth and the clear-feature shrink.
//!
//! Etching eats copper sideways by a fixed amount per side, so the film carries
//! every dark feature wider and every clear one narrower by that amount. The
//! aperture table is grown first, then the objects that read it; a shape the
//! growth does not know is counted by name rather than left silent.

use etcharion_model::{Board, Layer, LayerKind, Nm, ObjectKind, ObjectSpec, Point};

use super::aperture;
use super::{FilmSpec, FilmSummary};
use crate::shapes::{ObjectScratch, rewrite_object};

/// Copper thickness assumed when the stackup does not name it.
const DEFAULT_COPPER_NM: i64 = 35_000;

/// Grows copper on every copper layer and records what it skipped.
pub(super) fn grow_copper(board: &mut Board, spec: &FilmSpec, summary: &mut FilmSummary) {
    // The stackup is read before the layers are borrowed mutably.
    let thickness = (0..board.layers.len())
        .map(|index| board_thickness(board, index).0)
        .collect::<Vec<_>>();
    for (index, layer) in board.layers.iter_mut().enumerate() {
        if layer.kind() != LayerKind::Copper {
            continue;
        }
        let growth = per_side(thickness[index], layer, spec);
        summary.layers += 1;
        summary.per_side.push((layer.name.clone(), growth));
        if growth == 0 {
            continue;
        }
        // Clear features first: they read the aperture as it was drawn, and the
        // growth below widens every aperture on the layer — except the ones the
        // clear pass has just made, which are already at their final size.
        let clear_codes = shrink_clear(layer, growth, summary);
        grow_apertures(layer, growth, summary, &clear_codes);
        grow_dark(layer, growth, summary);
    }
}

/// Widens every aperture on a copper layer by the growth.
///
/// `skip` holds the codes the clear pass created: a clear opening is already
/// drawn smaller by the growth, and growing it again would cancel that.
fn grow_apertures(layer: &mut Layer, growth: i64, summary: &mut FilmSummary, skip: &[u32]) {
    let codes = layer
        .apertures
        .keys()
        .copied()
        .filter(|code| !skip.contains(code))
        .collect::<Vec<_>>();
    for code in codes {
        let Some(aperture) = layer.apertures.get(&code).cloned() else {
            continue;
        };
        match aperture::grow(&aperture.shape, growth) {
            Some(shape) => {
                layer
                    .apertures
                    .insert(code, etcharion_model::Aperture { code, shape });
                summary.apertures += 1;
            }
            // The growth is never zero here, so a `None` is a shape it cannot
            // grow: reported by name rather than left silent.
            None => {
                *summary
                    .skipped
                    .entry(aperture::name(&aperture.shape).to_owned())
                    .or_default() += 1;
            }
        }
    }
}

/// Grows the copper the dark objects cover.
fn grow_dark(layer: &mut Layer, growth: i64, summary: &mut FilmSummary) {
    let mut scratch = ObjectScratch::default();
    for index in 0..layer.objects.len() {
        let object = layer.objects[index];
        if object.len == 0 || object.clear {
            continue;
        }
        if object.kind == ObjectKind::Region {
            grow_region(layer, index, &object, growth, summary);
            continue;
        }
        let width = if matches!(
            object.kind,
            ObjectKind::Trace | ObjectKind::Arc | ObjectKind::Polygon
        ) {
            Nm::new((object.width.get() + growth * 2).max(1))
        } else {
            object.width
        };
        rewrite_object(
            layer,
            index,
            ObjectSpec {
                kind: object.kind,
                aperture: object.aperture,
                width,
                clear: object.clear,
            },
            std::convert::identity,
            &mut scratch,
        );
        summary.objects += 1;
    }
}
/// Grows one filled region by the copper growth, shrinking its holes.
///
/// A hole in copper is a place the etchant closes in on, so the plot draws it
/// smaller by the same growth; a hole narrower than twice the growth vanishes.
/// The kernel can produce more than one island when the outline touches itself;
/// the largest one is kept so the object stays a single ring.
fn grow_region(
    layer: &mut Layer,
    index: usize,
    object: &etcharion_model::GraphicObject,
    growth: i64,
    summary: &mut FilmSummary,
) {
    let points = layer.object_points(object).to_vec();
    let Some(mut island) = largest_island(etcharion_geom::grow(&points, Nm::new(growth))) else {
        summary.regions_not_grown += 1;
        return;
    };
    let mut holes = std::mem::take(&mut island.holes);
    for hole in layer.object_holes(object) {
        match etcharion_geom::shrink(hole, Nm::new(growth)) {
            // The hole survives: it is not copper, so it shrinks.
            Ok(compounds) => {
                if let Some(shrunk) = largest_island(Ok(compounds)) {
                    holes.push(shrunk.outer);
                }
            }
            // A kernel refusal leaves the hole as drawn rather than lost.
            Err(_) => holes.push(hole.to_vec()),
        }
    }
    let slices = holes.iter().map(Vec::as_slice).collect::<Vec<_>>();
    layer.replace_object(
        index,
        ObjectSpec {
            kind: object.kind,
            aperture: object.aperture,
            width: object.width,
            clear: object.clear,
        },
        &island.outer,
        &slices,
    );
    summary.regions_grown += 1;
}

/// Shrinks a clear feature by the growth: what it cuts grows after the etch.
fn shrink_clear(layer: &mut Layer, growth: i64, summary: &mut FilmSummary) -> Vec<u32> {
    let mut created = Vec::new();
    let mut scratch = ObjectScratch::default();
    for index in 0..layer.objects.len() {
        let object = layer.objects[index];
        if object.len == 0 || !object.clear {
            continue;
        }
        if let Some(code) = shrink_one_clear(layer, index, &object, growth, summary, &mut scratch) {
            created.push(code);
        }
    }
    created
}

/// Shrinks one clear feature by the growth: what it cuts grows after the etch.
fn shrink_one_clear(
    layer: &mut Layer,
    index: usize,
    object: &etcharion_model::GraphicObject,
    growth: i64,
    summary: &mut FilmSummary,
    scratch: &mut ObjectScratch,
) -> Option<u32> {
    let spec = ObjectSpec {
        kind: object.kind,
        aperture: object.aperture,
        width: object.width,
        clear: object.clear,
    };
    match object.kind {
        ObjectKind::Trace | ObjectKind::Arc | ObjectKind::Polygon => {
            let width = object.width.get() - growth * 2;
            if width <= 0 {
                // A stroke thinner than the undercut leaves no slot at all.
                layer.replace_object(index, spec, &[], &[]);
                summary.clear_removed += 1;
                return None;
            }
            rewrite_object(
                layer,
                index,
                ObjectSpec {
                    width: Nm::new(width),
                    ..spec
                },
                std::convert::identity,
                scratch,
            );
            summary.clear_shrunk += 1;
            None
        }
        ObjectKind::Region => {
            shrink_clear_region(layer, index, object, spec, growth, summary);
            None
        }
        // A clear flash is a hole cut by a pad-shaped aperture. The aperture is
        // shared with the dark objects on the layer, so the shrunk one gets a
        // code of its own and only this object moves to it.
        _ => match layer.apertures.get(&object.aperture) {
            Some(aperture) => match aperture::shrink(&aperture.shape, growth) {
                aperture::Shrunk::Shape(shape) => {
                    let code = layer.alloc_aperture(shape);
                    let points = layer.object_points(object).to_vec();
                    layer.replace_object(
                        index,
                        ObjectSpec {
                            aperture: code,
                            ..spec
                        },
                        &points,
                        &[],
                    );
                    summary.clear_shrunk += 1;
                    Some(code)
                }
                // The opening closed up: nothing is cut any more.
                aperture::Shrunk::Gone => {
                    layer.replace_object(index, spec, &[], &[]);
                    summary.clear_removed += 1;
                    None
                }
                aperture::Shrunk::Unsupported => {
                    summary.clear_kept += 1;
                    None
                }
            },
            None => {
                summary.clear_kept += 1;
                None
            }
        },
    }
}

/// Erodes a clear region; its holes are non-clear islands inside it, so they
/// grow as the surrounding opening shrinks. A clear region with holes uses the
/// boolean kernel to keep the islands cut out of the eroded opening.
fn shrink_clear_region(
    layer: &mut Layer,
    index: usize,
    object: &etcharion_model::GraphicObject,
    spec: ObjectSpec,
    growth: i64,
    summary: &mut FilmSummary,
) {
    let points = layer.object_points(object).to_vec();
    let holes = layer
        .object_holes(object)
        .map(<[Point]>::to_vec)
        .collect::<Vec<_>>();
    let Some(outer) = largest_island(etcharion_geom::shrink(&points, Nm::new(growth))) else {
        // The clearance closed up: nothing left to cut.
        layer.replace_object(index, spec, &[], &[]);
        summary.clear_removed += 1;
        return;
    };
    if holes.is_empty() {
        let slices = outer.holes.iter().map(Vec::as_slice).collect::<Vec<_>>();
        layer.replace_object(index, spec, &outer.outer, &slices);
        summary.clear_shrunk += 1;
        return;
    }
    let mut clip = Vec::new();
    for hole in &holes {
        match etcharion_geom::grow(hole, Nm::new(growth)) {
            Ok(compounds) => {
                for compound in compounds {
                    clip.push(compound.outer);
                    clip.extend(compound.holes);
                }
            }
            // A kernel refusal leaves the hole as drawn rather than lost.
            Err(_) => clip.push(hole.to_vec()),
        }
    }
    match etcharion_geom::boolean::boolean(
        &[outer.outer],
        &clip,
        etcharion_geom::BooleanOp::Subtract,
    ) {
        Ok(compounds) => match largest_compound(compounds) {
            Some(island) => {
                let slices = island.holes.iter().map(Vec::as_slice).collect::<Vec<_>>();
                layer.replace_object(index, spec, &island.outer, &slices);
                summary.clear_shrunk += 1;
            }
            None => {
                layer.replace_object(index, spec, &[], &[]);
                summary.clear_removed += 1;
            }
        },
        // Leave the clear feature as drawn and report it; losing it would cut
        // the wrong copper.
        Err(_) => summary.clear_kept += 1,
    }
}

/// The biggest compound of a kernel result, if there is one.
fn largest_island(
    result: Result<Vec<etcharion_geom::Compound>, etcharion_geom::GeomError>,
) -> Option<etcharion_geom::Compound> {
    largest_compound(result.ok()?)
}

fn largest_compound(
    mut compounds: Vec<etcharion_geom::Compound>,
) -> Option<etcharion_geom::Compound> {
    compounds.sort_by_key(|compound| std::cmp::Reverse(etcharion_geom::area(&compound.outer)));
    compounds.into_iter().next()
}

/// Copper thickness of one layer, from the stackup when it is named there.
///
/// Returns the thickness and whether it came from the stackup; `false` marks
/// the 35 µm fallback so the window can say the stackup did not name the layer.
pub(super) fn board_thickness(board: &Board, index: usize) -> (i64, bool) {
    board
        .stackup
        .layers
        .iter()
        .find(|row| {
            row.layer_index == Some(index) && row.kind == etcharion_model::StackupKind::Copper
        })
        .map_or((DEFAULT_COPPER_NM, false), |row| (row.thickness_nm, true))
}

/// Nanometres of growth per side for one copper layer.
pub(super) fn per_side(thickness_nm: i64, layer: &Layer, spec: &FilmSpec) -> i64 {
    if let Some(override_nm) = spec.per_side_nm {
        return override_nm;
    }
    if !(spec.etch_factor.is_finite() && spec.etch_factor > 0.0) {
        return 0;
    }
    let outer = layer.side != etcharion_model::LayerSide::Inner;
    let total = thickness_nm + if outer { spec.plating_nm } else { 0 };
    (total as f64 / spec.etch_factor).round() as i64
}
