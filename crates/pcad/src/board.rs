//! Assembling a P-CAD design into a [`Board`].

use etcharion_model::{
    Aperture, ApertureShape, Board, Component, Deg, Layer, LayerKind, LayerSide, Nm, ObjectKind,
    Point,
};

use crate::layers::{LayerType, read_layers};
use crate::{read_apertures, read_footprints, read_library, read_patterns, read_vias};

/// What the reader could not model, so a caller can say so instead of
/// presenting a partly read board as a whole one.
#[derive(Clone, Copy, Debug, Default)]
pub struct PcadStats {
    /// Pads whose style name is in no `padStyleDef` or `viaStyleDef`.
    pub pads_without_style: usize,
    /// Pads whose style has no shape on the layer they are placed on.
    pub pads_without_shape: usize,
    /// Strings whose `textStyleDef` is missing.
    pub texts_without_style: usize,
    /// Pours whose fill the kernel refused.
    pub pours_unfilled: usize,
}

/// Builds a board from the parsed design.
///
/// The layers and their aperture dictionary come from the design's own records;
/// vias are placed as flashes on the copper they pass through, which is what a
/// viewer needs before the traces are mapped.
#[must_use]
pub fn to_board(tree: &crate::Tree) -> Board {
    to_board_reported(tree).0
}

/// Builds a board and reports what could not be modelled.
#[must_use]
pub fn to_board_reported(tree: &crate::Tree) -> (Board, PcadStats) {
    let mut stats = PcadStats::default();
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

    add_traces(&mut board, tree, &definitions, &mut stats);
    add_patterns(&mut board, tree, &definitions, &styles, &mut stats);
    add_drill(&mut board, tree, &styles);
    add_masks(&mut board, tree, &styles, &mut stats);
    crate::pour::add_pours(&mut board, tree, &definitions, &mut stats.pours_unfilled);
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
    (board, stats)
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
    _stats: &mut PcadStats,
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
                    let quarter = quarter_turns(placement(&pattern).angle(*rotation));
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
    stats: &mut PcadStats,
) {
    let graphics = read_footprints(tree);
    let text_styles = crate::styles::read_text_styles(tree);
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
        // The reference designator sits on the silk of the side its part does.
        if let Some(anchor) = pattern.refdes_anchor() {
            let silk = if pattern.flipped {
                "Bot Silk"
            } else {
                "Top Silk"
            };
            if let Some(index) = board.layers.iter().position(|layer| layer.name == silk) {
                let style =
                    text_styles
                        .get(&pattern.refdes_style)
                        .copied()
                        .unwrap_or(crate::TextStyle {
                            height: Nm::new(1_000_000),
                            stroke: crate::EXPORT_PEN,
                            face: etcharion_model::stroke_font::Face::Sharp,
                        });
                let anchor = crate::text::anchor(anchor);
                if let Some(target) = board.layers.get_mut(index) {
                    crate::text::draw(
                        target,
                        &pattern.refdes,
                        crate::text::Style {
                            at: anchor,
                            // The designator's angle is stated against the
                            // board, not the part: a 270 stays a 270 whatever
                            // the placement is turned to.
                            degrees: -crate::text::upright(pattern.refdes_rotation),
                            height: style.height,
                            stroke: crate::EXPORT_PEN,
                            face: style.face,
                            mirror: pattern.flipped,
                            justify: crate::text::Justify::parse(&pattern.refdes_justify),
                            anchoring: crate::text::Anchoring::Pen,
                        },
                    );
                }
            }
        }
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
                        &text_styles,
                        stats,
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

/// Draws one string of a footprint, moved into place by its placement.
#[allow(clippy::too_many_arguments)]
fn place_text(
    layer: &mut Layer,
    text: &str,
    at: [f64; 2],
    style: &str,
    rotation: f64,
    justify: crate::text::Justify,
    mirror: bool,
    extent: Option<[f64; 2]>,
    pattern: &crate::Pattern,
    text_styles: &std::collections::BTreeMap<String, crate::TextStyle>,
) {
    let style = text_styles.get(style).copied().unwrap_or(crate::TextStyle {
        height: Nm::new(1_000_000),
        stroke: crate::EXPORT_PEN,
        face: etcharion_model::stroke_font::Face::Sharp,
    });
    let anchor = place(at, pattern);
    crate::text::draw(
        layer,
        text,
        crate::text::Style {
            at: crate::text::anchor(anchor),
            degrees: -crate::text::upright(rotation),
            height: crate::text::caption_height(style.height, extent),
            // A footprint's own text keeps the pen its style names, where a
            // designator of the same board is drawn with the exporter's fixed
            // 0.254 mm.
            stroke: style.stroke,
            face: style.face,
            mirror: mirror || pattern.flipped,
            justify,
            anchoring: match extent {
                Some([width, height]) if width > 0.0 && height > 0.0 => {
                    crate::text::Anchoring::Extent {
                        width: crate::text::millimetres(width),
                        height: crate::text::millimetres(height),
                    }
                }
                _ => crate::text::Anchoring::Pen,
            },
        },
    );
}

#[allow(clippy::too_many_arguments)]
fn place_shape(
    layer: &mut Layer,
    shape: &crate::Shape,
    pattern: &crate::Pattern,
    styles: &std::collections::BTreeMap<String, crate::Style>,
    text_styles: &std::collections::BTreeMap<String, crate::TextStyle>,
    stats: &mut PcadStats,
    codes: &mut std::collections::BTreeMap<(String, u32, i32), u32>,
    next_code: &mut u32,
    number: u32,
) {
    match shape {
        crate::Shape::Text {
            text,
            at,
            style,
            rotation,
            justify,
            mirror,
            extent,
        } => place_text(
            layer,
            text,
            *at,
            style,
            *rotation,
            *justify,
            *mirror,
            *extent,
            pattern,
            text_styles,
        ),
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
            let Some(pad) = lookup(styles, style) else {
                stats.pads_without_style += 1;
                return;
            };
            let Some(aperture) = pad.shape_on(side_number) else {
                stats.pads_without_shape += 1;
                return;
            };
            // A turned part turns its pads with it, and a pad carries a turn of
            // its own; a flipped placement reverses both.
            let quarter = quarter_turns(placement(pattern).angle(*rotation));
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
        crate::Shape::Arc {
            centre,
            radius,
            start,
            sweep,
            width,
        } => {
            let points = arc_points(*centre, *radius, *start, *sweep, pattern);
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

/// A footprint's arc, sampled and placed.
///
/// The arc is stated counter-clockwise from +X in the file's own y-up frame, so
/// it is sampled there and each sample is placed like any other point. Without
/// this an oval pad is left as two loose sides.
fn arc_points(
    centre: [f64; 2],
    radius: f64,
    start: f64,
    sweep: f64,
    pattern: &crate::Pattern,
) -> Vec<Point> {
    let steps = ((sweep.abs() / 6.0).ceil() as usize).max(2);
    let mut points = Vec::with_capacity(steps + 1);
    for step in 0..=steps {
        let angle = start + sweep * step as f64 / steps as f64;
        let (sin, cos) = angle.to_radians().sin_cos();
        let local = [centre[0] + radius * cos, centre[1] + radius * sin];
        points.push(point_mm(place(local, pattern)));
    }
    points
}

/// A local point moved by a placement: mirrored, rotated, then translated.
fn place(point: [f64; 2], pattern: &crate::Pattern) -> [f64; 2] {
    placement(pattern).local(point)
}

/// The shared placement rule, so every shape of a footprint moves alike.
fn placement(pattern: &crate::Pattern) -> etcharion_model::import::Placement {
    etcharion_model::import::Placement {
        at: pattern.at,
        rotation: pattern.rotation,
        flipped: pattern.flipped,
    }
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
fn add_traces(
    board: &mut Board,
    tree: &crate::Tree,
    definitions: &[crate::LayerDef],
    stats: &mut PcadStats,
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
        let text_styles = crate::styles::read_text_styles(tree);
        for child in children.iter() {
            add_shape(layer, child, &text_styles, stats);
        }
    }
}

/// One record of a layer's contents: a trace or a pour.
fn add_shape(
    layer: &mut Layer,
    child: &crate::Node,
    text_styles: &std::collections::BTreeMap<String, crate::TextStyle>,
    stats: &mut PcadStats,
) {
    let Some(inner) = child.items() else {
        return;
    };
    match inner.first().and_then(crate::Node::atom) {
        Some("line") => add_trace(layer, inner),
        Some("pcbPoly") => add_pour(layer, inner),
        Some("text") => add_design_text(layer, inner, text_styles, stats),
        // A pour record holds `island` outlines, each a filled area.
        _ => add_islands(layer, inner),
    }
}

/// A caption the design draws on a layer.
fn add_design_text(
    layer: &mut Layer,
    inner: &[crate::Node],
    text_styles: &std::collections::BTreeMap<String, crate::TextStyle>,
    stats: &mut PcadStats,
) {
    let mut at = [0.0, 0.0];
    let mut content = String::new();
    let mut style = String::new();
    let mut rotation = 0.0;
    let mut justify = crate::text::Justify::LowerLeft;
    let mut mirror = false;
    let mut stated: Option<[f64; 2]> = None;
    for field in inner.iter().skip(1) {
        match head(field) {
            Some("pt") => {
                at = [
                    field.number(1).unwrap_or(0.0),
                    field.number(2).unwrap_or(0.0),
                ]
            }
            Some("textStyleRef") => style = crate::text_of(field),
            Some("rotation") => rotation = field.number(1).unwrap_or(0.0),
            Some("justify") => justify = crate::text::Justify::parse(&crate::text_of(field)),
            Some("isFlipped") => mirror = crate::text_of(field).eq_ignore_ascii_case("true"),
            Some("extent") => {
                stated = Some([
                    field.number(1).unwrap_or(0.0),
                    field.number(2).unwrap_or(0.0),
                ])
            }
            None => {
                if let Some(atom) = field.atom() {
                    content = atom.to_owned();
                }
            }
            _ => {}
        }
    }
    if content.is_empty() {
        return;
    }
    let Some(found) = text_styles.get(&style).copied() else {
        stats.texts_without_style += 1;
        return;
    };
    crate::text::draw(
        layer,
        &content,
        crate::text::Style {
            at: crate::text::anchor(at),
            degrees: -crate::text::upright(rotation),
            height: crate::text::caption_height(found.height, stated),
            stroke: found.stroke,
            face: found.face,
            mirror,
            justify,
            anchoring: match stated {
                Some([width, height]) if width > 0.0 && height > 0.0 => {
                    crate::text::Anchoring::Extent {
                        width: crate::text::millimetres(width),
                        height: crate::text::millimetres(height),
                    }
                }
                _ => crate::text::Anchoring::Ink,
            },
        },
    );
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
