//! Clear polarity: the `%LPC*%` areas that cut copper out of a layer.
//!
//! A Gerber film is painted in order, and a clear object erases what the
//! objects before it painted. Exporters use that for a polygon pour: the pour
//! arrives as one region, and the clearance around every pad and track arrives
//! as a clear region after it.
//!
//! The renderer keeps objects by kind rather than by file order, so it cannot
//! paint an erase at the right moment. The reader resolves the polarity instead
//! and hands the model the copper that remains: a clear area is subtracted from
//! the regions drawn before it, and the clear objects themselves are dropped.
//!
//! Only regions are cut. A pad inside a clearance area is a mistake in the file
//! rather than a pattern worth a boolean, and a track clears its own path.

use etcharion_geom::boolean::boolean;
use etcharion_geom::{BooleanOp, Compound, stroke};
use etcharion_model::{GraphicObject, Layer, ObjectKind, Point, Ring};

/// One object, copied out of the layer so the layer can be rebuilt.
struct Description {
    kind: ObjectKind,
    aperture: u32,
    width: etcharion_model::Nm,
    points: Vec<Point>,
    holes: Vec<Ring>,
    clear: bool,
    attributes: u32,
}

/// What resolving the polarity did.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Resolved {
    /// Regions that lost part of themselves to a clear area.
    pub cut: usize,
    /// Traces and pads a clear area covers: geometry the file erases and this
    /// reader does not remove. Not zero means the layer is only partly
    /// understood.
    pub over_artwork: usize,
}

/// Subtracts every clear area from the regions drawn before it.
pub(crate) fn resolve(layer: &mut Layer) -> Resolved {
    let clears = layer
        .objects
        .iter()
        .enumerate()
        .filter(|(_, object)| object.clear)
        .map(|(index, object)| (index, clear_rings(layer, object)))
        .filter(|(_, rings)| !rings.is_empty())
        .collect::<Vec<_>>();
    if clears.is_empty() {
        return Resolved::default();
    }
    let over_artwork = clear_over_artwork(layer, &clears);

    let mut fresh = shell(layer);
    let mut changed = 0;
    for (index, description) in describe(layer).into_iter().enumerate() {
        if description.clear {
            continue;
        }
        let cut = description.kind == ObjectKind::Region
            && cut_region(&description, &clears, index, &mut fresh);
        if !cut {
            add(
                &mut fresh,
                &description,
                &description.points,
                &description.holes,
            );
        }
        changed += usize::from(cut);
    }
    *layer = fresh;
    Resolved {
        cut: changed,
        over_artwork,
    }
}

/// Counts the traces and pads a clear area covers.
///
/// A clearance is drawn *around* what it protects, so a point of a trace or a
/// pad lying inside one means the file erases that copper — which this reader
/// cuts out of regions only. The count is the honest measure of what is left
/// undone, and it is zero for every file of the corpus.
fn clear_over_artwork(layer: &Layer, clears: &[(usize, Vec<Ring>)]) -> usize {
    let mut covered = 0;
    for (index, object) in layer.objects.iter().enumerate() {
        if object.clear || object.kind == ObjectKind::Region {
            continue;
        }
        let points = layer.object_points(object);
        let hit = clears.iter().any(|(at, rings)| {
            *at > index
                && points
                    .iter()
                    .any(|point| rings.iter().any(|ring| inside(ring, point)))
        });
        covered += usize::from(hit);
    }
    covered
}

/// True when the point lies inside the ring, by the even-odd rule.
fn inside(ring: &[Point], point: &Point) -> bool {
    let mut inside = false;
    let mut previous = ring.last();
    for current in ring {
        if let Some(previous) = previous {
            let crosses = (current.y.get() > point.y.get()) != (previous.y.get() > point.y.get());
            if crosses {
                let x = (previous.x.get().saturating_sub(current.x.get())) as f64
                    * (point.y.get().saturating_sub(current.y.get())) as f64
                    / (previous.y.get().saturating_sub(current.y.get())) as f64
                    + current.x.get() as f64;
                if (point.x.get() as f64) < x {
                    inside = !inside;
                }
            }
        }
        previous = Some(current);
    }
    inside
}

/// Adds the region with the clear areas that follow it cut away.
///
/// Returns false when there was nothing to cut, so the caller adds the region
/// as it was.
fn cut_region(
    description: &Description,
    clears: &[(usize, Vec<Ring>)],
    index: usize,
    fresh: &mut Layer,
) -> bool {
    if description.points.len() < 3 {
        return false;
    }
    let (min, max) = extent(&description.points);
    let clip = clears
        .iter()
        .filter(|(at, _)| *at > index)
        .flat_map(|(_, rings)| rings.iter())
        .filter(|ring| overlaps(ring, min, max))
        .map(|ring| open(ring))
        .collect::<Vec<Ring>>();
    if clip.is_empty() {
        return false;
    }
    let mut subject = vec![open(&description.points)];
    subject.extend(description.holes.iter().map(|hole| open(hole)));
    let Ok(result) = boolean(&subject, &clip, BooleanOp::Subtract) else {
        return false;
    };
    for compound in &result {
        add_compound(fresh, description, compound);
    }
    true
}

/// A ring as the kernel reads it: a repeated closing point is not a vertex.
fn open(ring: &[Point]) -> Ring {
    let mut ring = ring.to_vec();
    if ring.len() > 1 && ring.first() == ring.last() {
        ring.pop();
    }
    ring
}

/// Adds one outer ring and its holes as a region.
fn add_compound(fresh: &mut Layer, description: &Description, compound: &Compound) {
    if compound.outer.len() < 3 {
        return;
    }
    add(fresh, description, &compound.outer, &compound.holes);
}

fn add(fresh: &mut Layer, description: &Description, points: &[Point], holes: &[Ring]) {
    // A flash carries one point, a trace two; only an empty one is wrong.
    if points.is_empty() {
        return;
    }
    let refs = holes.iter().map(Vec::as_slice).collect::<Vec<_>>();
    fresh.add_object_with_polarity(
        description.kind,
        description.aperture,
        description.width,
        points,
        &refs,
        false,
    );
    if let Some(object) = fresh.objects.last_mut() {
        object.attributes = description.attributes;
    }
}

/// The rings a clear object erases.
fn clear_rings(layer: &Layer, object: &GraphicObject) -> Vec<Ring> {
    match object.kind {
        ObjectKind::Region => {
            let points = layer.object_points(object);
            if points.len() < 3 {
                return Vec::new();
            }
            let mut rings = vec![points.to_vec()];
            rings.extend(layer.object_holes(object).map(<[Point]>::to_vec));
            rings
        }
        ObjectKind::Trace | ObjectKind::Arc | ObjectKind::Polygon => {
            let points = layer.object_points(object);
            if points.len() < 2 {
                return Vec::new();
            }
            stroke(points, object.width)
                .map(|compounds| compounds.into_iter().map(|c| c.outer).collect())
                .unwrap_or_default()
        }
        ObjectKind::Flash => {
            let Some(aperture) = layer.apertures.get(&object.aperture) else {
                return Vec::new();
            };
            let Some(centre) = layer.object_points(object).first().copied() else {
                return Vec::new();
            };
            aperture
                .shape
                .outline()
                .unwrap_or_default()
                .into_iter()
                .map(|ring| {
                    ring.into_iter()
                        .map(|point| {
                            Point::new(
                                etcharion_model::Nm::new(
                                    centre.x.get().saturating_add(point.x.get()),
                                ),
                                etcharion_model::Nm::new(
                                    centre.y.get().saturating_add(point.y.get()),
                                ),
                            )
                        })
                        .collect()
                })
                .collect()
        }
    }
}

/// Copies every object out, so the layer can be rebuilt from scratch.
fn describe(layer: &Layer) -> Vec<Description> {
    layer
        .objects
        .iter()
        .map(|object| Description {
            kind: object.kind,
            aperture: object.aperture,
            width: object.width,
            points: layer.object_points(object).to_vec(),
            holes: layer.object_holes(object).map(<[Point]>::to_vec).collect(),
            clear: object.clear,
            attributes: object.attributes,
        })
        .collect()
}

/// An empty layer with the same identity, colours and tools.
fn shell(layer: &Layer) -> Layer {
    let mut fresh = Layer::with_type(layer.name.clone(), layer.ty, layer.side);
    fresh.colors = layer.colors;
    fresh.polarity = layer.polarity;
    fresh.apertures = layer.apertures.clone();
    fresh.drill_tools = layer.drill_tools.clone();
    fresh.attributes = layer.attributes.clone();
    fresh.attribute_sets = layer.attribute_sets.clone();
    fresh
}

fn extent(points: &[Point]) -> ([i64; 2], [i64; 2]) {
    let mut min = [i64::MAX, i64::MAX];
    let mut max = [i64::MIN, i64::MIN];
    for point in points {
        min[0] = min[0].min(point.x.get());
        min[1] = min[1].min(point.y.get());
        max[0] = max[0].max(point.x.get());
        max[1] = max[1].max(point.y.get());
    }
    (min, max)
}

fn overlaps(ring: &[Point], min: [i64; 2], max: [i64; 2]) -> bool {
    let (low, high) = extent(ring);
    low[0] <= max[0] && high[0] >= min[0] && low[1] <= max[1] && high[1] >= min[1]
}
