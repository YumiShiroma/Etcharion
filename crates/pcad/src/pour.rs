//! Filling a P-CAD pour: its outline minus the clearance around what it covers.
//!
//! P-CAD writes a pour as an outline and a spacing rule; the fill itself is
//! computed by the tool. A viewer has to do the same, or the plane arrives as a
//! solid slab that swallows the traces it was poured around.

use etcharion_model::{ApertureShape, Board, Layer, Nm, ObjectKind, Point};

pub(crate) fn add_pours(
    board: &mut Board,
    tree: &crate::Tree,
    definitions: &[crate::LayerDef],
    unfilled: &mut usize,
) {
    let Some(design) = tree.find("pcbDesign") else {
        return;
    };
    let Some(items) = design.items() else {
        return;
    };
    for contents in items.iter().filter(|item| is(item, "layerContents")) {
        let Some(children) = contents.items() else {
            continue;
        };
        let number = children
            .iter()
            .find(|item| is(item, "layerNumRef"))
            .and_then(|item| item.number(1))
            .unwrap_or(0.0) as u32;
        let Some(position) = definitions.iter().position(|layer| layer.number == number) else {
            continue;
        };
        let Some(layer) = board.layers.get_mut(position) else {
            continue;
        };
        let pours = pour_outlines(children);
        if pours.is_empty() {
            continue;
        }
        // The clearance set costs far more than the pours themselves, and it
        // depends only on the spacing, so each distinct spacing is built once.
        let mut built: std::collections::BTreeMap<i64, Vec<Vec<Point>>> =
            std::collections::BTreeMap::new();
        for (_, spacing) in &pours {
            built
                .entry(spacing.get())
                .or_insert_with(|| clip_rings(layer, *spacing));
        }
        for (outline, spacing) in pours {
            let subject_len = outline.len();
            let outline = open(&outline);
            let clip = built
                .get(&spacing.get())
                .map(|rings| rings.iter().map(|ring| open(ring)).collect::<Vec<_>>())
                .unwrap_or_default();
            let (min, max) = box_of(&outline);
            let clip = clip
                .into_iter()
                .filter(|ring| overlaps(ring, min, max))
                .collect::<Vec<_>>();
            let Ok(compounds) = etcharion_geom::boolean::boolean(
                &[outline],
                &clip,
                etcharion_geom::BooleanOp::Subtract,
            ) else {
                *unfilled += 1;
                continue;
            };
            if std::env::var_os("ETCHARION_DEBUG_PCAD").is_some() {
                let holes: usize = compounds.iter().map(|compound| compound.holes.len()).sum();
                eprintln!(
                    "pcad pour on {}: outline {} pts, clip {} rings, {} compounds, {holes} holes",
                    layer.name,
                    subject_len,
                    clip.len(),
                    compounds.len()
                );
            }
            for compound in compounds {
                if compound.outer.len() < 3 {
                    continue;
                }
                let holes = compound.holes.iter().map(Vec::as_slice).collect::<Vec<_>>();
                layer.add_object(ObjectKind::Region, 0, Nm::ZERO, &compound.outer, &holes);
            }
        }
    }
}

/// Millimetres to nanometres.
fn mm(value: f64) -> Nm {
    Nm::new((value * 1_000_000.0).round() as i64)
}

/// A node's point in nanometres.
fn mm_point(node: &crate::Node) -> Point {
    Point::new(
        mm(node.number(1).unwrap_or(0.0)),
        mm(node.number(2).unwrap_or(0.0)),
    )
}

/// True when the node's head is `name`.
fn is(node: &crate::Node, name: &str) -> bool {
    node.items()
        .and_then(|items| items.first())
        .and_then(crate::Node::atom)
        == Some(name)
}

fn pour_outlines(children: &[crate::Node]) -> Vec<(Vec<Point>, Nm)> {
    let mut pours = Vec::new();
    for child in children {
        let Some(fields) = child.items() else {
            continue;
        };
        let Some(head) = fields.first().and_then(crate::Node::atom) else {
            continue;
        };
        if !head.starts_with("copperPour") {
            continue;
        }
        let spacing = fields
            .iter()
            .find(|field| is(field, "pourSpacing"))
            .and_then(|field| field.number(1))
            .map_or(Nm::new(200_000), mm);
        for part in fields.iter().filter(|part| is(part, "pcbPoly")) {
            let outline = part
                .items()
                .map(|items| {
                    items
                        .iter()
                        .filter(|point| is(point, "pt"))
                        .map(mm_point)
                        .collect::<Vec<_>>()
                })
                .unwrap_or_default();
            if outline.len() >= 3 {
                pours.push((outline, spacing));
            }
        }
    }
    pours
}

fn clip_rings(layer: &Layer, spacing: Nm) -> Vec<Vec<Point>> {
    let mut clip = Vec::new();
    for object in &layer.objects {
        match object.kind {
            ObjectKind::Region => {}
            ObjectKind::Trace | ObjectKind::Arc | ObjectKind::Polygon => {
                let width = Nm::new(object.width.get() + 2 * spacing.get());
                if let Ok(compounds) = etcharion_geom::stroke(layer.object_points(object), width) {
                    clip.extend(compounds.into_iter().map(|compound| compound.outer));
                }
            }
            ObjectKind::Flash => {
                let Some(aperture) = layer.apertures.get(&object.aperture) else {
                    continue;
                };
                let Some(centre) = layer.object_points(object).first().copied() else {
                    continue;
                };
                // A round pad grows into a bigger circle, which is one ring and
                // no boolean; every other shape is offset properly.
                if let ApertureShape::Circle { diameter } = aperture.shape {
                    let grown = ApertureShape::Circle {
                        diameter: Nm::new(diameter.get() + 2 * spacing.get()),
                    };
                    if let Some(ring) = grown.outline().and_then(|rings| rings.into_iter().next()) {
                        clip.push(
                            ring.iter()
                                .map(|point| {
                                    Point::new(
                                        Nm::new(point.x.get() + centre.x.get()),
                                        Nm::new(point.y.get() + centre.y.get()),
                                    )
                                })
                                .collect(),
                        );
                    }
                    continue;
                }
                let Some(rings) = aperture.shape.outline() else {
                    continue;
                };
                for ring in rings {
                    let moved = ring
                        .iter()
                        .map(|point| {
                            Point::new(
                                Nm::new(point.x.get() + centre.x.get()),
                                Nm::new(point.y.get() + centre.y.get()),
                            )
                        })
                        .collect::<Vec<_>>();
                    if let Ok(compounds) = etcharion_geom::grow(&moved, spacing) {
                        clip.extend(compounds.into_iter().map(|compound| compound.outer));
                    }
                }
            }
        }
    }
    clip
}

fn open(ring: &[Point]) -> Vec<Point> {
    let mut ring = ring.to_vec();
    if ring.len() > 1 && ring.first() == ring.last() {
        ring.pop();
    }
    ring
}

fn box_of(ring: &[Point]) -> ([i64; 2], [i64; 2]) {
    let mut min = [i64::MAX, i64::MAX];
    let mut max = [i64::MIN, i64::MIN];
    for point in ring {
        min[0] = min[0].min(point.x.get());
        min[1] = min[1].min(point.y.get());
        max[0] = max[0].max(point.x.get());
        max[1] = max[1].max(point.y.get());
    }
    (min, max)
}

fn overlaps(ring: &[Point], min: [i64; 2], max: [i64; 2]) -> bool {
    let (low, high) = box_of(ring);
    low[0] <= max[0] && high[0] >= min[0] && low[1] <= max[1] && high[1] >= min[1]
}
