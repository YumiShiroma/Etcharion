//! Assembling a P-CAD design into a [`Board`].

use etcharion_model::{
    Aperture, ApertureShape, Board, Component, Deg, Layer, LayerKind, LayerSide, Nm, ObjectKind,
    Point,
};

use crate::layers::{LayerType, read_layers};
use crate::{read_apertures, read_footprints, read_library, read_patterns, read_vias};

/// Builds a board from the parsed design.
///
/// The layers and their aperture dictionary come from the design's own records;
/// vias are placed as flashes on the copper they pass through, which is what a
/// viewer needs before the traces are mapped.
#[must_use]
pub fn to_board(tree: &crate::Tree) -> Board {
    let mut board = Board::new();
    let definitions = read_layers(tree);
    let apertures = read_apertures(tree);
    let styles = read_library(tree);

    // Copper first, so the vias have somewhere to land.
    for definition in &definitions {
        let kind = match definition.kind {
            LayerType::Signal | LayerType::Plane => LayerKind::Copper,
            LayerType::NonSignal => kind_of(&definition.name),
        };
        let side = match definition.kind {
            LayerType::Signal | LayerType::Plane => {
                if definition.number == 1 {
                    LayerSide::Top
                } else {
                    LayerSide::Bottom
                }
            }
            LayerType::NonSignal => LayerSide::None,
        };
        let mut layer = Layer::new(&definition.name, kind, side);
        if kind == LayerKind::Copper {
            for aperture in apertures.values() {
                layer.apertures.insert(
                    aperture.code,
                    Aperture {
                        code: aperture.code,
                        shape: aperture.shape.clone(),
                    },
                );
            }
        }
        board.push(layer);
    }

    // Vias become flashes on every copper layer.
    let copper: Vec<usize> = board
        .layers
        .iter()
        .enumerate()
        .filter(|(_, layer)| layer.kind() == LayerKind::Copper)
        .map(|(index, _)| index)
        .collect();
    for (code, via) in (10_000..).zip(read_vias(tree)) {
        let shape = style_shape(&styles, &via.style);
        let point = Point::new(
            Nm::new((via.at[0] * 1_000_000.0).round() as i64),
            Nm::new((via.at[1] * 1_000_000.0).round() as i64),
        );
        for index in &copper {
            let Some(layer) = board.layers.get_mut(*index) else {
                continue;
            };
            layer.apertures.entry(code).or_insert_with(|| Aperture {
                code,
                shape: shape.clone(),
            });
            layer.add_object(ObjectKind::Flash, code, Nm::ZERO, &[point], &[]);
        }
    }

    add_traces(&mut board, tree, &definitions);
    add_patterns(&mut board, tree, &definitions, &styles);
    add_drill(&mut board, tree, &styles);
    add_masks(&mut board, tree, &styles);
    add_pours(&mut board, tree, &definitions);
    add_components(&mut board, tree);
    if std::env::var_os("ETCHARION_DEBUG_PCAD").is_some() {
        for layer in &board.layers {
            let mut traces = 0;
            let mut flashes = 0;
            let mut regions = 0;
            for object in &layer.objects {
                match object.kind {
                    ObjectKind::Trace | ObjectKind::Arc => traces += 1,
                    ObjectKind::Flash => flashes += 1,
                    _ => regions += 1,
                }
            }
            eprintln!(
                "pcad layer {}: {traces} traces, {flashes} flashes, {regions} regions",
                layer.name
            );
        }
    }
    board
}

/// Derives the mask and paste layers from the pads.
///
/// P-CAD stores the openings as a design rule, not as geometry: an export
/// generates them from every pad on a side, with the paste only where a pad is
/// surface-mounted. The expansion is zero, which is what the other exports of
/// this board show — the opening is the pad.
fn add_masks(
    board: &mut Board,
    tree: &crate::Tree,
    styles: &std::collections::BTreeMap<String, crate::Style>,
) {
    let graphics = read_footprints(tree);
    let mut codes: std::collections::BTreeMap<(String, usize, i32), u32> =
        std::collections::BTreeMap::new();
    let mut next = 30_000u32;
    let mut seen: std::collections::BTreeSet<(i64, i64, usize)> = std::collections::BTreeSet::new();
    add_via_masks(board, tree, styles, &mut codes, &mut next);
    for pattern in read_patterns(tree) {
        let Some(footprint) = graphics.get(&pattern.footprint) else {
            continue;
        };
        let Some(graphic) = footprint
            .get(&pattern.graphics)
            .or_else(|| footprint.values().next())
        else {
            continue;
        };
        for (layer, shapes) in graphic {
            // The graphic's layer key is the copper it draws on: zero means
            // every copper layer, which is both sides.
            let sides: &[LayerSide] = match layer {
                0 => &[LayerSide::Top, LayerSide::Bottom],
                1 => &[LayerSide::Top],
                2 => &[LayerSide::Bottom],
                _ => &[],
            };
            for shape in shapes {
                let crate::Shape::Pad {
                    style,
                    at,
                    rotation,
                } = shape
                else {
                    continue;
                };
                let Some(pad) = lookup(styles, style) else {
                    continue;
                };
                let point = point_mm(place(*at, &pattern));
                for side in sides {
                    // The opening follows the pad on that side's copper, which
                    // is layer one or two; the graphic's own key says which
                    // sides the pad appears on, not which shape to use.
                    let copper = if *side == LayerSide::Top { 1 } else { 2 };
                    // A flipped placement puts the pad on the other side of the
                    // style it borrows.
                    let style_number = if pattern.flipped {
                        if copper == 1 { 2 } else { 1 }
                    } else {
                        copper
                    };
                    let Some(aperture) = pad.shape_on(style_number) else {
                        continue;
                    };
                    let degrees = pattern.rotation
                        + if pattern.flipped {
                            -*rotation
                        } else {
                            *rotation
                        };
                    let quarter = quarter_turns(degrees);
                    let aperture = if quarter == 0 {
                        aperture.clone()
                    } else {
                        aperture.rotated(quarter)
                    };
                    // A style that draws on one copper side only is a
                    // surface-mount pad: it gets paste and one mask opening. A
                    // style with a shape on both sides is a through-hole part:
                    // mask on both sides, no paste.
                    let (top, bottom) = if pattern.flipped {
                        (pad.shape_on(2).is_some(), pad.shape_on(1).is_some())
                    } else {
                        (pad.shape_on(1).is_some(), pad.shape_on(2).is_some())
                    };
                    let surface = top != bottom;
                    for (kind, wanted) in [
                        (LayerKind::SolderMask, true),
                        (LayerKind::Paste, surface && pad.hole == Nm::ZERO),
                    ] {
                        if !wanted {
                            continue;
                        }
                        let Some(index) = board.layers.iter().position(|candidate| {
                            candidate.kind() == kind && side_of(&candidate.name) == Some(*side)
                        }) else {
                            continue;
                        };
                        if !seen.insert((point.x.get(), point.y.get(), index)) {
                            continue;
                        }
                        let key = (style.clone(), index, quarter);
                        let code = *codes.entry(key).or_insert_with(|| {
                            let code = next;
                            next += 1;
                            code
                        });
                        let Some(target) = board.layers.get_mut(index) else {
                            continue;
                        };
                        target.apertures.entry(code).or_insert_with(|| Aperture {
                            code,
                            shape: aperture.clone(),
                        });
                        target.add_object(ObjectKind::Flash, code, Nm::ZERO, &[point], &[]);
                    }
                }
            }
        }
    }
}

/// Every via opens the mask on both sides where it lands.
fn add_via_masks(
    board: &mut Board,
    tree: &crate::Tree,
    styles: &std::collections::BTreeMap<String, crate::Style>,
    codes: &mut std::collections::BTreeMap<(String, usize, i32), u32>,
    next: &mut u32,
) {
    for via in read_vias(tree) {
        let Some(aperture) = styles.get(&via.style).and_then(|style| style.shape_on(1)) else {
            continue;
        };
        let point = point_mm(via.at);
        for side in [LayerSide::Top, LayerSide::Bottom] {
            let Some(index) = board.layers.iter().position(|layer| {
                layer.kind() == LayerKind::SolderMask && side_of(&layer.name) == Some(side)
            }) else {
                continue;
            };
            let key = (via.style.clone(), index, 0);
            let code = *codes.entry(key).or_insert_with(|| {
                let code = *next;
                *next += 1;
                code
            });
            let Some(target) = board.layers.get_mut(index) else {
                continue;
            };
            target.apertures.entry(code).or_insert_with(|| Aperture {
                code,
                shape: aperture.clone(),
            });
            target.add_object(ObjectKind::Flash, code, Nm::ZERO, &[point], &[]);
        }
    }
}

/// Fills every pour: its outline minus the clearance around what it covers.
///
/// P-CAD writes a pour as an outline and a spacing rule; the fill itself is
/// computed by the tool. A viewer has to do the same, or the plane arrives as a
/// solid slab that swallows the traces it was poured around.
fn add_pours(board: &mut Board, tree: &crate::Tree, definitions: &[crate::LayerDef]) {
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

/// Every pour outline on one layer's contents, with its spacing.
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

/// What a pour keeps clear of: every trace and pad on the layer, grown by the
/// spacing.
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

/// A ring without its closing point: the kernel reads a repeated first point as
/// a keyhole rather than a seam.
fn open(ring: &[Point]) -> Vec<Point> {
    let mut ring = ring.to_vec();
    if ring.len() > 1 && ring.first() == ring.last() {
        ring.pop();
    }
    ring
}

/// The box a ring spans, in nanometres.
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

/// Whether a ring's box touches another's.
fn overlaps(ring: &[Point], min: [i64; 2], max: [i64; 2]) -> bool {
    let (low, high) = box_of(ring);
    low[0] <= max[0] && high[0] >= min[0] && low[1] <= max[1] && high[1] >= min[1]
}

/// Which side a layer's name says it sits on.
fn side_of(name: &str) -> Option<LayerSide> {
    let lowered = name.to_ascii_lowercase();
    if lowered.contains("top") {
        Some(LayerSide::Top)
    } else if lowered.contains("bot") {
        Some(LayerSide::Bottom)
    } else {
        None
    }
}

/// Builds the drill layer from the holes the pads and vias declare.
///
/// P-CAD keeps a hole as a diameter on the pad or via style rather than as
/// geometry, so the hits are made here: one circle per drilled pad and per via,
/// which is what the renderer cuts the copper with.
fn add_drill(
    board: &mut Board,
    tree: &crate::Tree,
    styles: &std::collections::BTreeMap<String, crate::Style>,
) {
    let mut hits: std::collections::BTreeMap<(i64, i64, i64), ()> =
        std::collections::BTreeMap::new();
    for via in read_vias(tree) {
        let Some(hole) = styles.get(&via.style).map(|style| style.hole) else {
            continue;
        };
        if hole == Nm::ZERO {
            continue;
        }
        let point = point_mm(via.at);
        hits.insert((point.x.get(), point.y.get(), hole.get()), ());
    }
    let graphics = read_footprints(tree);
    for pattern in read_patterns(tree) {
        let Some(footprint) = graphics.get(&pattern.footprint) else {
            continue;
        };
        let Some(graphic) = footprint
            .get(&pattern.graphics)
            .or_else(|| footprint.values().next())
        else {
            continue;
        };
        for shapes in graphic.values() {
            for shape in shapes {
                let crate::Shape::Pad { style, at, .. } = shape else {
                    continue;
                };
                let Some(style) = lookup(styles, style) else {
                    continue;
                };
                if style.hole == Nm::ZERO {
                    continue;
                }
                let point = point_mm(place(*at, &pattern));
                hits.insert((point.x.get(), point.y.get(), style.hole.get()), ());
            }
        }
    }
    if hits.is_empty() {
        return;
    }
    let mut layer = Layer::new("Drill", LayerKind::Drill, LayerSide::None);
    let mut codes: std::collections::BTreeMap<i64, u32> = std::collections::BTreeMap::new();
    let mut next = 10u32;
    for (x, y, diameter) in hits.keys().copied() {
        let code = *codes.entry(diameter).or_insert_with(|| {
            let code = next;
            next += 1;
            layer.apertures.insert(
                code,
                Aperture {
                    code,
                    shape: ApertureShape::Circle {
                        diameter: Nm::new(diameter),
                    },
                },
            );
            code
        });
        layer.add_object(
            ObjectKind::Flash,
            code,
            Nm::ZERO,
            &[Point::new(Nm::new(x), Nm::new(y))],
            &[],
        );
    }
    board.push(layer);
}

/// Records the placements as components, so reports and DFM have them.
fn add_components(board: &mut Board, tree: &crate::Tree) {
    for pattern in crate::read_patterns(tree) {
        let point = point_mm(pattern.at);
        let side = if pattern.flipped {
            LayerSide::Bottom
        } else {
            LayerSide::Top
        };
        board.components.push(Component::new(
            pattern.refdes,
            String::new(),
            pattern.footprint,
            side,
            point,
            Deg::new(pattern.rotation),
        ));
    }
}

/// Draws the footprint graphics of every placement, moved into place.
fn add_patterns(
    board: &mut Board,
    tree: &crate::Tree,
    definitions: &[crate::LayerDef],
    styles: &std::collections::BTreeMap<String, crate::Style>,
) {
    let graphics = read_footprints(tree);
    let mut codes: std::collections::BTreeMap<(String, u32, i32), u32> =
        std::collections::BTreeMap::new();
    let mut next_code = 20_000;
    for pattern in read_patterns(tree) {
        let Some(footprint) = graphics.get(&pattern.footprint) else {
            continue;
        };
        let Some(graphic) = footprint
            .get(&pattern.graphics)
            .or_else(|| footprint.values().next())
        else {
            continue;
        };
        for (layer, shapes) in graphic {
            for number in target_layers(*layer, definitions) {
                // A footprint on the bottom draws its artwork on the matching
                // layer of that side: silk on silk, mask on mask, copper on
                // copper. Without the swap every part put its outline on the
                // top layers.
                let number = if pattern.flipped {
                    flipped_layer(number, definitions)
                } else {
                    number
                };
                let Some(position) = definitions.iter().position(|def| def.number == number) else {
                    continue;
                };
                let Some(object) = board.layers.get_mut(position) else {
                    continue;
                };
                for shape in shapes {
                    place_shape(
                        object,
                        shape,
                        &pattern,
                        styles,
                        &mut codes,
                        &mut next_code,
                        number,
                    );
                }
            }
        }
    }
}

/// The layer of the other side with the same job, for a flipped placement.
fn flipped_layer(number: u32, definitions: &[crate::LayerDef]) -> u32 {
    let Some(definition) = definitions.iter().find(|layer| layer.number == number) else {
        return number;
    };
    let name = &definition.name;
    let counterpart = if name == "TOP" {
        "Bottom".to_owned()
    } else if let Some(rest) = name.strip_prefix("Top ") {
        format!("Bot {rest}")
    } else if let Some(rest) = name.strip_prefix("Bot ") {
        format!("Top {rest}")
    } else if name == "Bottom" {
        "TOP".to_owned()
    } else {
        return number;
    };
    definitions
        .iter()
        .find(|layer| layer.name == counterpart)
        .map_or(number, |layer| layer.number)
}

/// Which layers a graphic entry draws on: layer zero means every copper layer.
fn target_layers(layer: u32, definitions: &[crate::LayerDef]) -> Vec<u32> {
    if layer != 0 {
        return vec![layer];
    }
    definitions
        .iter()
        .filter(|def| matches!(def.kind, crate::LayerType::Signal | crate::LayerType::Plane))
        .map(|def| def.number)
        .collect()
}

fn place_shape(
    layer: &mut Layer,
    shape: &crate::Shape,
    pattern: &crate::Pattern,
    styles: &std::collections::BTreeMap<String, crate::Style>,
    codes: &mut std::collections::BTreeMap<(String, u32, i32), u32>,
    next_code: &mut u32,
    number: u32,
) {
    match shape {
        crate::Shape::Pad {
            style,
            at,
            rotation,
        } => {
            // A style reference is usually the exact library name, brackets
            // included: `08E14 [1]` is a style of its own, not `08E14`.
            // A flipped part draws its pads on the other copper side, so the
            // style is asked for the side the placement puts them on.
            let side_number = if pattern.flipped {
                match number {
                    1 => 2,
                    2 => 1,
                    other => other,
                }
            } else {
                number
            };
            let Some(aperture) =
                lookup(styles, style).and_then(|style| style.shape_on(side_number))
            else {
                return;
            };
            // A turned part turns its pads with it, and a pad carries a turn of
            // its own; a flipped placement reverses both.
            let degrees = pattern.rotation
                + if pattern.flipped {
                    -*rotation
                } else {
                    *rotation
                };
            let quarter = quarter_turns(degrees);
            let aperture = if quarter == 0 {
                aperture.clone()
            } else {
                aperture.rotated(quarter)
            };
            let code = *codes
                .entry((style.clone(), number, quarter))
                .or_insert_with(|| {
                    let code = *next_code;
                    *next_code += 1;
                    code
                });
            layer.apertures.entry(code).or_insert_with(|| Aperture {
                code,
                shape: aperture.clone(),
            });
            let point = place(*at, pattern);
            layer.add_object(ObjectKind::Flash, code, Nm::ZERO, &[point_mm(point)], &[]);
        }
        crate::Shape::Line { a, b, width } => {
            let points = [point_mm(place(*a, pattern)), point_mm(place(*b, pattern))];
            layer.add_object(ObjectKind::Trace, 0, mm(*width), &points, &[]);
        }
        crate::Shape::Poly { points } => {
            let ring: Vec<Point> = points
                .iter()
                .map(|point| point_mm(place(*point, pattern)))
                .collect();
            if ring.len() >= 3 {
                layer.add_object(ObjectKind::Region, 0, Nm::ZERO, &ring, &[]);
            }
        }
    }
}

/// A local point moved by a placement: mirrored, rotated, then translated.
fn place(point: [f64; 2], pattern: &crate::Pattern) -> [f64; 2] {
    let x = if pattern.flipped { -point[0] } else { point[0] };
    let (sin, cos) = pattern.rotation.to_radians().sin_cos();
    [
        pattern.at[0] + x * cos - point[1] * sin,
        pattern.at[1] + x * sin + point[1] * cos,
    ]
}

/// A style by the name a footprint uses: with or without its `P:`/`V:` prefix.
fn lookup<'a>(
    styles: &'a std::collections::BTreeMap<String, crate::Style>,
    name: &str,
) -> Option<&'a crate::Style> {
    styles
        .get(name)
        .or_else(|| {
            styles.get(
                name.strip_prefix("P:")
                    .or_else(|| name.strip_prefix("V:"))
                    .unwrap_or(name),
            )
        })
        .or_else(|| styles.get(name.split(" [").next().unwrap_or(name)))
}

/// How many right angles a rotation is, rounded: pads come in quarter turns.
fn quarter_turns(degrees: f64) -> i32 {
    ((degrees / 90.0).round() as i32).rem_euclid(4)
}

/// A millimetre pair as a point in nanometres.
fn point_mm(point: [f64; 2]) -> Point {
    Point::new(
        Nm::new((point[0] * 1_000_000.0).round() as i64),
        Nm::new((point[1] * 1_000_000.0).round() as i64),
    )
}

/// Draws the board's own copper: the `layerContents` records that sit directly in
/// the design, not the ones inside a footprint's graphics.
fn add_traces(board: &mut Board, tree: &crate::Tree, definitions: &[crate::LayerDef]) {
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
        for child in children.iter() {
            add_shape(layer, child);
        }
    }
}

/// One record of a layer's contents: a trace or a pour.
fn add_shape(layer: &mut Layer, child: &crate::Node) {
    let Some(inner) = child.items() else {
        return;
    };
    match inner.first().and_then(crate::Node::atom) {
        Some("line") => add_trace(layer, inner),
        Some("pcbPoly") => add_pour(layer, inner),
        // A pour record holds `island` outlines, each a filled area.
        _ => add_islands(layer, inner),
    }
}

fn add_trace(layer: &mut Layer, inner: &[crate::Node]) {
    let mut points = Vec::new();
    let mut width = 0.0;
    for part in inner.iter().skip(1) {
        match head(part) {
            Some("pt") => points.push(mm_point(part)),
            Some("width") => width = part.number(1).unwrap_or(0.0),
            _ => {}
        }
    }
    if points.len() >= 2 {
        layer.add_object(ObjectKind::Trace, 0, mm(width), &points, &[]);
    }
}

fn add_pour(layer: &mut Layer, inner: &[crate::Node]) {
    let points: Vec<Point> = inner
        .iter()
        .skip(1)
        .filter(|part| head(part) == Some("pt"))
        .map(mm_point)
        .collect();
    if points.len() >= 3 {
        layer.add_object(ObjectKind::Region, 0, Nm::ZERO, &points, &[]);
    }
}

/// A pour record's islands, each drawn as its outline.
fn add_islands(layer: &mut Layer, inner: &[crate::Node]) {
    for part in inner {
        if head(part) != Some("island") {
            continue;
        }
        let Some(fields) = part.items() else {
            continue;
        };
        let points: Vec<Point> = fields
            .iter()
            .find(|field| head(field) == Some("islandOutline"))
            .and_then(|outline| outline.items())
            .map(|outline| {
                outline
                    .iter()
                    .filter(|point| head(point) == Some("pt"))
                    .map(mm_point)
                    .collect()
            })
            .unwrap_or_default();
        if points.len() >= 3 {
            layer.add_object(ObjectKind::Region, 0, Nm::ZERO, &points, &[]);
        }
    }
}

/// The record name of a node, if it is a list.
fn head(node: &crate::Node) -> Option<&str> {
    node.items()?.first()?.atom()
}

/// Millimetres to nanometres.
fn mm(value: f64) -> Nm {
    Nm::new((value * 1_000_000.0).round() as i64)
}

/// A `(pt x y)` record as a point in nanometres.
fn mm_point(node: &crate::Node) -> Point {
    Point::new(
        Nm::new((node.number(1).unwrap_or(0.0) * 1_000_000.0).round() as i64),
        Nm::new((node.number(2).unwrap_or(0.0) * 1_000_000.0).round() as i64),
    )
}

fn is(node: &crate::Node, name: &str) -> bool {
    node.items()
        .and_then(|items| items.first())
        .and_then(crate::Node::atom)
        == Some(name)
}

/// The shape a via takes, by its style, falling back to a small circle.
fn style_shape(
    styles: &std::collections::BTreeMap<String, crate::Style>,
    style: &str,
) -> ApertureShape {
    let candidates = [format!("{style}.PS"), style.to_owned()];
    for name in candidates {
        if let Some(style) = styles.get(&name)
            && let Some(shape) = style.shape_on(1)
        {
            return shape.clone();
        }
    }
    ApertureShape::Circle {
        diameter: Nm::new(600_000),
    }
}

/// What a non-copper layer is, from its name.
fn kind_of(name: &str) -> LayerKind {
    let lowered = name.to_ascii_lowercase();
    if lowered.contains("silk") || lowered.contains("overlay") {
        LayerKind::Silkscreen
    } else if lowered.contains("mask") {
        LayerKind::SolderMask
    } else if lowered.contains("paste") {
        LayerKind::Paste
    } else if lowered.contains("drill") {
        LayerKind::Drill
    } else if lowered.contains("outline") || lowered.contains("board") {
        LayerKind::Outline
    } else {
        LayerKind::Mechanical
    }
}
