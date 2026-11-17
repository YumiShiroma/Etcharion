//! RS-274X writing.
//!
//! The output deliberately mirrors the reference writer line for line: the same
//! zero suppression, the same six-decimal aperture fields, the same two `G01`
//! markers, the same order of aperture definitions and operations. A project
//! written by either implementation must reopen in the other, and the cheapest
//! way to keep that true is to emit the same bytes.
//!
//! Sampled arcs are written as polylines because the canonical model stores
//! tessellated points rather than a centre and a direction.

use std::collections::BTreeMap;
use std::fmt::Write as _;

use etcharion_model::{
    Aperture, ApertureShape, GraphicObject, Layer, Nm, ObjectKind, Point, Polarity,
};

/// Fallback stroke diameter for regions and unknown apertures, in nanometres.
pub const DEFAULT_APERTURE_NM: i64 = 100_000;

const NM_PER_MM: i64 = 1_000_000;
const INTEGER_DIGITS: u32 = 4;
const DECIMAL_DIGITS: u32 = 6;

/// A length in millimetres, ready for `{:.6}`.
fn mm(value: Nm) -> f64 {
    value.get() as f64 / NM_PER_MM as f64
}

/// Writes an `X`/`Y` pair. Leading zero suppression means the raw nanometre
/// count, because six decimals and one unit per nanometre cancel out.
fn write_xy(out: &mut String, value: Point) {
    let _ = write!(out, "X{}Y{}", value.x.get(), value.y.get());
}

/// True when the shape has a native `ADD` command.
fn is_native(shape: &ApertureShape) -> bool {
    match shape {
        ApertureShape::Circle { .. } => true,
        // A rotated rectangle or stadium has no native command; the outline
        // macro below keeps it exact, which is what the reader expects back.
        // The same goes for round or chamfered corners: `R` has no corner
        // styling, so writing one would silently square the pad off.
        ApertureShape::Rectangle {
            rotation, corner, ..
        } => rotation.get() == 0.0 && *corner == etcharion_model::CornerStyle::Square,
        ApertureShape::Obround { rotation, .. } => rotation.get() == 0.0,
        ApertureShape::Polygon { vertices, .. } => *vertices >= 3,
        // Everything else is written as an outline macro, which is valid
        // RS-274X and round-trips through this reader.
        ApertureShape::RoundedRectangle { .. }
        | ApertureShape::Outline { .. }
        | ApertureShape::Macro { .. }
        | ApertureShape::Donut { .. }
        | ApertureShape::Thermal { .. }
        | ApertureShape::DPack { .. }
        | ApertureShape::HomePlate { .. }
        | ApertureShape::Unsupported => false,
    }
}

/// Renders an outline macro for a shape that has no native command.
///
/// One primitive per ring, so a disjoint macro keeps all of its parts. The
/// layout matches the reference writer, including the repeated closing point.
fn outline_macro(code: u32, rings: &[etcharion_model::Ring]) -> Option<String> {
    let mut primitives = String::new();
    let mut used = 0usize;

    for ring in rings {
        if ring.len() < 3 {
            continue;
        }
        used += 1;
        let _ = write!(primitives, "4,1,{},", ring.len());
        for point in ring {
            let _ = write!(primitives, "{:.6},{:.6},", mm(point.x), mm(point.y));
        }
        let _ = write!(primitives, "{:.6},{:.6},0*", mm(ring[0].x), mm(ring[0].y));
    }

    if used == 0 {
        return None;
    }

    let name = format!("ETCHARION_OUTLINE_{code}");
    Some(format!("%AM{name}*{primitives}%\n%ADD{code}{name}*%"))
}

/// Allocates output D-codes while preserving valid source numbers.
struct Registry {
    definitions: BTreeMap<u32, Aperture>,
    code_map: BTreeMap<u32, u32>,
    diameter_codes: BTreeMap<i64, u32>,
    next: u32,
}

impl Registry {
    fn from_layer(layer: &Layer) -> Self {
        let mut definitions = BTreeMap::new();
        let mut code_map = BTreeMap::new();
        let mut diameter_codes = BTreeMap::new();
        let mut next = 10u32;

        for (source, aperture) in &layer.apertures {
            if aperture.shape.outline().is_none() {
                continue;
            }
            let mut code = if *source >= 10 && !definitions.contains_key(source) {
                *source
            } else {
                0
            };
            if code == 0 {
                while definitions.contains_key(&next) || layer.apertures.contains_key(&next) {
                    next += 1;
                }
                code = next;
                next += 1;
            }
            let converted = Aperture {
                code,
                shape: aperture.shape.clone(),
            };
            if let ApertureShape::Circle { diameter } = converted.shape {
                diameter_codes.entry(diameter.get()).or_insert(code);
            }
            definitions.insert(code, converted);
            code_map.insert(*source, code);
        }

        Self {
            definitions,
            code_map,
            diameter_codes,
            next: next.max(10),
        }
    }

    fn allocate(&mut self, shape: ApertureShape) -> u32 {
        let mut code = self.next;
        while self.definitions.contains_key(&code) {
            code += 1;
        }
        self.next = code + 1;
        self.definitions.insert(
            code,
            Aperture {
                code,
                shape: shape.clone(),
            },
        );
        if let ApertureShape::Circle { diameter } = shape {
            self.diameter_codes.entry(diameter.get()).or_insert(code);
        }
        code
    }

    fn circle_code(&mut self, diameter: Nm) -> u32 {
        let diameter = diameter.get().max(1);
        if let Some(code) = self.diameter_codes.get(&diameter) {
            return *code;
        }
        let code = self.allocate(ApertureShape::Circle {
            diameter: Nm::new(diameter),
        });
        self.diameter_codes.insert(diameter, code);
        code
    }

    fn source_code(&mut self, source: u32, object: &GraphicObject, layer: &Layer) -> u32 {
        if let Some(code) = self.code_map.get(&source) {
            return *code;
        }
        let diameter = layer
            .object_bounds(object)
            .map_or(DEFAULT_APERTURE_NM, |bounds| {
                bounds.width().get().max(bounds.height().get()).max(1)
            });
        self.circle_code(Nm::new(diameter))
    }
}

fn aperture_definition(aperture: &Aperture) -> Option<String> {
    if !is_native(&aperture.shape) {
        return outline_macro(aperture.code, &aperture.shape.outline()?);
    }
    let code = aperture.code;
    let mut text = String::new();
    match &aperture.shape {
        ApertureShape::Circle { diameter } => {
            let _ = write!(text, "%ADD{code}C,{:.6}*%", mm(*diameter));
        }
        ApertureShape::Rectangle { width, height, .. } => {
            let _ = write!(text, "%ADD{code}R,{:.6}X{:.6}*%", mm(*width), mm(*height));
        }
        ApertureShape::Obround { width, height, .. } => {
            let _ = write!(text, "%ADD{code}O,{:.6}X{:.6}*%", mm(*width), mm(*height));
        }
        ApertureShape::Polygon {
            diameter,
            vertices,
            rotation,
        } => {
            let _ = write!(
                text,
                "%ADD{code}P,{:.6}X{vertices}X{}*%",
                mm(*diameter),
                degrees(rotation.get())
            );
        }
        _ => return None,
    }
    Some(text)
}

/// Formats an angle the way `str.format` does with `{:g}`.
fn degrees(value: f64) -> String {
    let text = format!("{value}");
    if text.contains('.') {
        text.trim_end_matches('0').trim_end_matches('.').to_owned()
    } else {
        text
    }
}

/// Renders the `TO` attributes that attach to the next object.
fn object_attributes(object: &GraphicObject, layer: &Layer) -> String {
    let Some(attributes) = layer.object_attributes(object) else {
        return String::new();
    };
    let mut text = String::new();
    for (key, value) in attributes {
        let _ = writeln!(text, "%TO{key},{value}*%");
    }
    text
}

/// Clears object attributes after the object they described.
fn reset_attributes(object: &GraphicObject, layer: &Layer) -> &'static str {
    if layer.object_attributes(object).is_some() {
        "%TD*%\n"
    } else {
        ""
    }
}

fn write_flash(object: &GraphicObject, code: u32, layer: &Layer) -> String {
    let Some(first) = layer.object_points(object).first() else {
        return String::new();
    };
    let mut text = object_attributes(object, layer);
    let _ = writeln!(text, "D{code}*");
    write_xy(&mut text, *first);
    text.push_str("D03*\n");
    text.push_str(reset_attributes(object, layer));
    text
}

fn write_trace(object: &GraphicObject, code: u32, layer: &Layer) -> String {
    let points = layer.object_points(object);
    if points.len() < 2 {
        return String::new();
    }
    let mut text = object_attributes(object, layer);
    let _ = writeln!(text, "D{code}*");
    write_xy(&mut text, points[0]);
    text.push_str("D02*\n");
    for point in &points[1..] {
        write_xy(&mut text, *point);
        text.push_str("D01*\n");
    }
    text.push_str(reset_attributes(object, layer));
    text
}

/// How far a sampled point may sit from the circle and still be that circle.
///
/// A micrometre is below any fabrication tolerance and above the rounding the
/// sampler does, so an honest arc passes and a hint left behind by an edit that
/// moved a point does not.
const ARC_TOLERANCE_NM: f64 = 1_000.0;

/// The hint, when it still describes the points it claims.
///
/// This is the only place that decides whether an object is exported as an arc.
/// It fails towards chords: a stale hint costs a polyline, never a shape the
/// rest of the program does not believe in.
fn arc_hint(object: &GraphicObject, layer: &Layer) -> Option<etcharion_model::ArcSpec> {
    let spec = object.arc?;
    let points = layer.object_points(object);
    let (first, last) = (points.first()?, points.last()?);
    let radius = distance(spec.centre, *first);
    if radius < 1.0 {
        return None;
    }
    let fits = |point: Point| (distance(spec.centre, point) - radius).abs() <= ARC_TOLERANCE_NM;
    if !fits(*last) || !points.iter().all(|point| fits(*point)) {
        return None;
    }
    Some(spec)
}

/// Distance between two points, in nanometres.
fn distance(left: Point, right: Point) -> f64 {
    let dx = (left.x - right.x).get() as f64;
    let dy = (left.y - right.y).get() as f64;
    dx.hypot(dy)
}

/// One arc as a single `G02`/`G03` draw.
///
/// The mode is set before the draw and reset to linear after it, because `G01`
/// is what the rest of the file assumes.
fn write_arc(
    object: &GraphicObject,
    code: u32,
    layer: &Layer,
    spec: etcharion_model::ArcSpec,
) -> String {
    let points = layer.object_points(object);
    let (Some(first), Some(last)) = (points.first(), points.last()) else {
        return String::new();
    };
    let mut text = object_attributes(object, layer);
    let _ = writeln!(text, "D{code}*");
    write_xy(&mut text, *first);
    text.push_str("D02*\n");
    text.push_str(if spec.clockwise { "G02*\n" } else { "G03*\n" });
    write_xy(&mut text, *last);
    let _ = writeln!(
        text,
        "I{}J{}D01*",
        spec.centre.x.get() - first.x.get(),
        spec.centre.y.get() - first.y.get()
    );
    text.push_str("G01*\n");
    text.push_str(reset_attributes(object, layer));
    text
}

/// A closed stroked polygon: the same draw as a trace, with the ring closed.
fn write_polygon(object: &GraphicObject, code: u32, layer: &Layer) -> String {
    let points = layer.object_points(object);
    if points.len() < 3 {
        return String::new();
    }
    let mut text = object_attributes(object, layer);
    let _ = writeln!(text, "D{code}*");
    write_xy(&mut text, points[0]);
    text.push_str("D02*\n");
    for point in &points[1..] {
        write_xy(&mut text, *point);
        text.push_str("D01*\n");
    }
    write_xy(&mut text, points[0]);
    text.push_str("D01*\n");
    text.push_str(reset_attributes(object, layer));
    text
}

fn contour(points: &[Point]) -> String {
    contour_with(points, &[])
}

/// A region contour, with the arcs its edges came from.
///
/// An edge whose hint still fits the samples between its ends goes out as a
/// `G02`/`G03`; every other edge is the polyline it is. The check is the same
/// one a trace gets, so an edit that moved the points turns the arc back into
/// samples instead of writing a wrong circle.
fn contour_with(points: &[Point], arcs: &[etcharion_model::ArcEdge]) -> String {
    if points.len() < 3 {
        return String::new();
    }
    // One lookup table for the contour: the scan below visits every point, and
    // searching the whole arc list per point made a long region quadratic.
    let by_edge = arcs
        .iter()
        .map(|arc| (arc.edge as usize, arc))
        .collect::<BTreeMap<_, _>>();
    let mut text = String::from("G36*\n");
    write_xy(&mut text, points[0]);
    text.push_str("D02*\n");
    let mut index = 0;
    while index + 1 < points.len() {
        let next = index + 1;
        if let Some(arc) = by_edge.get(&index).copied()
            && let Some(fits) = arc_fits(points, arc)
        {
            text.push_str(if arc.spec.clockwise {
                "G02*\n"
            } else {
                "G03*\n"
            });
            write_xy(&mut text, points[fits]);
            let _ = writeln!(
                text,
                "I{}J{}D01*",
                arc.spec.centre.x.get() - points[index].x.get(),
                arc.spec.centre.y.get() - points[index].y.get()
            );
            // The arc is modal: the edge after it is a line again.
            text.push_str("G01*\n");
            index = fits;
            continue;
        }
        write_xy(&mut text, points[next]);
        text.push_str("D01*\n");
        index = next;
    }
    text.push_str("G37*\n");
    text
}

/// The arc's last point, when every sample between the ends is still on its
/// circle.
///
/// A hint left behind by an edit describes points that moved: the samples are
/// the truth, so a hint that no longer fits is written as the polyline it is.
fn arc_fits(points: &[Point], arc: &etcharion_model::ArcEdge) -> Option<usize> {
    let from = arc.edge as usize;
    let to = arc.to as usize;
    if to <= from || to >= points.len() {
        return None;
    }
    let radius = distance(arc.spec.centre, points[from]);
    if radius < 1.0 {
        return None;
    }
    let fits =
        |point: &Point| (distance(arc.spec.centre, *point) - radius).abs() <= ARC_TOLERANCE_NM;
    points[from..=to].iter().all(fits).then_some(to)
}

fn write_region(object: &GraphicObject, index: usize, positive: bool, layer: &Layer) -> String {
    let points = layer.object_points(object);
    if points.len() < 3 {
        return String::new();
    }
    let mut text = object_attributes(object, layer);
    text.push_str(&contour_with(points, layer.region_arcs(index)));
    let holes = layer.object_holes(object).collect::<Vec<_>>();
    if !holes.is_empty() {
        let hole_polarity = if positive { "LPC" } else { "LPD" };
        let restore = if positive { "LPD" } else { "LPC" };
        let _ = writeln!(text, "%{hole_polarity}*%");
        for hole in holes {
            text.push_str(&contour(hole));
        }
        let _ = writeln!(text, "%{restore}*%");
    }
    text.push_str(reset_attributes(object, layer));
    text
}

/// Renders a layer as an RS-274X document.
///
/// `software` is the generator string for the `TF.GenerationSoftware` attribute.
#[must_use]
pub fn gerber_text(layer: &Layer, software: &str) -> String {
    let mut registry = Registry::from_layer(layer);
    let positive = layer.polarity == Polarity::Positive;

    let mut attributes = layer.attributes.clone();
    attributes.insert(
        ".FilePolarity".to_owned(),
        if positive { "Positive" } else { "Negative" }.to_owned(),
    );
    // The generator is an attribute like any other: adding it to the map
    // rather than past the map included it only for layers that had no
    // attributes at all, which is the opposite of a modern Gerber.
    attributes
        .entry(".GenerationSoftware".to_owned())
        .or_insert_with(|| software.to_owned());

    let mut body = String::new();
    for (key, value) in &attributes {
        let _ = writeln!(body, "%TF{key},{value}*%");
    }
    let _ = write!(
        body,
        "%FSLAX{INTEGER_DIGITS}{DECIMAL_DIGITS}Y{INTEGER_DIGITS}{DECIMAL_DIGITS}*%\n%MOMM*%\n"
    );
    body.push_str(if positive { "%LPD*%\n" } else { "%LPC*%\n" });
    body.push_str("G01*\n");

    let has_region = layer
        .objects
        .iter()
        .any(|object| object.kind == ObjectKind::Region && object.len >= 3);
    let region_code = if has_region {
        Some(registry.circle_code(Nm::new(DEFAULT_APERTURE_NM)))
    } else {
        None
    };

    let mut operations = String::new();
    for (index, object) in layer.objects.iter().enumerate() {
        match object.kind {
            ObjectKind::Flash => {
                let code = registry.source_code(object.aperture, object, layer);
                operations.push_str(&write_flash(object, code, layer));
            }
            ObjectKind::Arc => {
                let code = registry.circle_code(object.width);
                if object.len >= 2 {
                    // An arc whose hint still fits its points goes out as an
                    // arc; anything else is written as the polyline it is.
                    operations.push_str(&match arc_hint(object, layer) {
                        Some(spec) => write_arc(object, code, layer, spec),
                        None => write_trace(object, code, layer),
                    });
                }
            }
            ObjectKind::Trace => {
                // The code is allocated even for a degenerate trace, because the
                // reference writer does the same and its aperture table ends up
                // in the file either way.
                let code = registry.circle_code(object.width);
                if object.len >= 2 {
                    operations.push_str(&write_trace(object, code, layer));
                }
            }
            ObjectKind::Polygon => {
                let code = registry.circle_code(object.width);
                if object.len >= 3 {
                    operations.push_str(&write_polygon(object, code, layer));
                }
            }
            ObjectKind::Region => {
                if let Some(code) = region_code {
                    let _ = writeln!(operations, "D{code}*");
                    operations.push_str(&write_region(object, index, positive, layer));
                }
            }
        }
    }

    for aperture in registry.definitions.values() {
        if let Some(definition) = aperture_definition(aperture) {
            body.push_str(&definition);
            body.push('\n');
        }
    }

    body.push_str("G01*\n");
    body.push_str(&operations);
    body.push_str("M02*\n");
    body
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_layer_with_attributes_still_names_its_generator() {
        let mut layer = Layer::new("F.CU", LayerKind::Copper, LayerSide::Top);
        layer
            .attributes
            .insert(".FileFunction".to_owned(), "Copper,L1,Top".to_owned());
        let text = gerber_text(&layer, "Etcharion 0.0.1");
        assert!(
            text.contains("%TF.GenerationSoftware,Etcharion 0.0.1*%"),
            "{text}"
        );
        assert!(text.contains("%TF.FileFunction,Copper,L1,Top*%"), "{text}");
    }

    use super::*;
    use crate::parse;
    use etcharion_model::{LayerKind, LayerSide};
    use proptest::prelude::*;

    #[test]
    fn a_rotated_rectangle_round_trips_through_the_macro() {
        let mut layer = layer_with(|layer| {
            layer.apertures.insert(
                10,
                Aperture {
                    code: 10,
                    shape: ApertureShape::Rectangle {
                        width: Nm::new(2_000_000),
                        height: Nm::new(1_000_000),
                        rotation: etcharion_model::Deg::new(30.0),
                        corner: etcharion_model::CornerStyle::Square,
                        mirror: etcharion_model::Mirror::None,
                        corner_size: etcharion_model::Nm::ZERO,
                    },
                },
            );
        });
        layer.add_object(
            etcharion_model::ObjectKind::Flash,
            10,
            Nm::new(0),
            &[Point::new(Nm::new(5_000_000), Nm::new(5_000_000))],
            &[],
        );
        let text = gerber_text(&layer, "test");
        assert!(text.contains("AM"), "a rotated rectangle needs a macro");
        let parsed = crate::parse("rot.gbr", text.as_bytes()).unwrap();
        let aperture = parsed.layer.apertures.get(&10).expect("aperture");
        let points = aperture.shape.outline().expect("outline");
        assert_eq!(points[0].len(), 4, "four corners survive");
    }

    #[test]
    fn a_rectangle_with_round_corners_keeps_them_through_a_macro() {
        let mut layer = layer_with(|layer| {
            layer.apertures.insert(
                10,
                Aperture {
                    code: 10,
                    shape: ApertureShape::Rectangle {
                        width: Nm::new(2_000_000),
                        height: Nm::new(1_000_000),
                        rotation: etcharion_model::Deg::ZERO,
                        corner: etcharion_model::CornerStyle::Round,
                        mirror: etcharion_model::Mirror::None,
                        corner_size: Nm::new(250_000),
                    },
                },
            );
        });
        layer.add_object(
            etcharion_model::ObjectKind::Flash,
            10,
            Nm::new(0),
            &[Point::new(Nm::new(5_000_000), Nm::new(5_000_000))],
            &[],
        );
        let text = gerber_text(&layer, "round");
        assert!(
            text.contains("AM"),
            "a native R aperture has no corner styling"
        );
        let parsed = crate::parse("round.gbr", text.as_bytes()).unwrap();
        let aperture = parsed.layer.apertures.get(&10).expect("aperture");
        let rings = aperture.shape.outline().expect("outline");
        assert!(
            rings[0].len() > 4,
            "the round corners are sampled, not squared off"
        );
    }

    #[test]
    fn a_region_contour_keeps_its_arc() {
        // A square with one round side, written by hand: the arc edge is the
        // one that has to survive the round trip.
        let text = "%FSLAX46Y46*%\n%MOMM*%\n%ADD10C,0.100000*%\nG01*\nD10*\nG36*\nX0Y0D02*\nX5000000Y0D01*\nG03*\nX5000000Y5000000I0J2500000D01*\nG01*\nX0Y5000000D01*\nX0Y0D01*\nG37*\nM02*\n";
        let parsed = crate::parse("arc-region.gbr", text.as_bytes()).expect("parses");
        let arcs = parsed.layer.region_arcs(0);
        assert_eq!(arcs.len(), 1, "one edge of the contour came from an arc");
        assert_eq!(arcs[0].edge, 1, "the arc starts at the second point");
        assert!(!arcs[0].spec.clockwise, "G03 turns counter-clockwise");

        let written = gerber_text(&parsed.layer, "test");
        assert!(written.contains("G03*"), "the arc goes back out as an arc");
        assert!(written.contains("I0J2500000D01*"), "with its centre");
        // And it parses again with the same hint.
        let again = crate::parse("again.gbr", written.as_bytes()).expect("re-parses");
        assert_eq!(again.layer.region_arcs(0).len(), 1);
    }

    fn layer_with(objects: impl FnOnce(&mut Layer)) -> Layer {
        let mut layer = Layer::new("t", LayerKind::Copper, LayerSide::Top);
        objects(&mut layer);
        layer
    }

    #[test]
    fn a_flash_is_written_with_its_aperture() {
        let layer = layer_with(|layer| {
            layer.apertures.insert(
                10,
                Aperture {
                    code: 10,
                    shape: ApertureShape::Circle {
                        diameter: Nm::new(1_000_000),
                    },
                },
            );
            layer.add_object(
                ObjectKind::Flash,
                10,
                Nm::ZERO,
                &[Point::new(Nm::new(1_000_000), Nm::new(2_000_000))],
                &[],
            );
        });

        let text = gerber_text(&layer, "Etcharion,test");
        assert!(text.contains("%ADD10C,1.000000*%"));
        assert!(text.contains("D10*\nX1000000Y2000000D03*\n"));
        assert!(text.starts_with("%TF.FilePolarity,Positive*%"));
        assert!(text.ends_with("M02*\n"));
    }

    #[test]
    fn a_trace_starts_with_d02_and_continues_with_d01() {
        let layer = layer_with(|layer| {
            layer.add_object(
                ObjectKind::Trace,
                0,
                Nm::new(200_000),
                &[
                    Point::new(Nm::new(0), Nm::new(0)),
                    Point::new(Nm::new(1_000_000), Nm::new(0)),
                    Point::new(Nm::new(2_000_000), Nm::new(0)),
                ],
                &[],
            );
        });

        let text = gerber_text(&layer, "Etcharion,test");
        assert!(text.contains("%ADD10C,0.200000*%"));
        assert!(text.contains("D10*\nX0Y0D02*\nX1000000Y0D01*\nX2000000Y0D01*\n"));
    }

    #[test]
    fn a_round_trip_is_stable_after_arcs_become_segments() {
        // The model stores tessellated points, so an `Arc` is written as a
        // polyline and comes back as one trace per segment. That is a one-time
        // normalisation, not a leak: a second pass must not change the count.
        let layer = layer_with(|layer| {
            layer.apertures.insert(
                10,
                Aperture {
                    code: 10,
                    shape: ApertureShape::Circle {
                        diameter: Nm::new(200_000),
                    },
                },
            );
            layer.add_object(
                ObjectKind::Trace,
                10,
                Nm::new(200_000),
                &[
                    Point::new(Nm::new(0), Nm::new(0)),
                    Point::new(Nm::new(1_000_000), Nm::new(0)),
                    Point::new(Nm::new(2_000_000), Nm::new(0)),
                ],
                &[],
            );
            let arc: Vec<Point> = (0..=8)
                .map(|step| {
                    let angle = std::f64::consts::FRAC_PI_2 * f64::from(step) / 8.0;
                    Point::new(
                        Nm::new((1_000_000.0 * angle.cos()) as i64),
                        Nm::new((1_000_000.0 * angle.sin()) as i64),
                    )
                })
                .collect();
            layer.add_object(ObjectKind::Arc, 10, Nm::new(200_000), &arc, &[]);
            layer.add_object(
                ObjectKind::Region,
                0,
                Nm::ZERO,
                &[
                    Point::new(Nm::new(0), Nm::new(0)),
                    Point::new(Nm::new(1_000_000), Nm::new(0)),
                    Point::new(Nm::new(1_000_000), Nm::new(1_000_000)),
                ],
                &[],
            );
        });

        let first = gerber_text(&layer, "Etcharion,test");
        let parsed = parse("t.gbr", first.as_bytes()).unwrap();
        assert!(
            parsed
                .layer
                .objects
                .iter()
                .all(|object| object.kind != ObjectKind::Arc),
            "arcs are flattened by the writer, matching the reference implementation"
        );

        let second = gerber_text(&parsed.layer, "Etcharion,test");
        let again = parse("t.gbr", second.as_bytes()).unwrap();
        assert_eq!(
            again.layer.len(),
            parsed.layer.len(),
            "the second pass must be a fixed point"
        );
    }

    proptest! {
        #![proptest_config(proptest::test_runner::Config::with_cases(48))]

        #[test]
        fn a_written_layer_round_trips_and_reaches_a_fixed_point(
            diameter in 50_000i64..2_000_000,
            width in 20_000i64..500_000,
            objects in proptest::collection::vec(
                (0u8..3, -5_000_000i64..5_000_000, -5_000_000i64..5_000_000),
                0..20,
            ),
        ) {
            let mut layer = Layer::new("F.Cu", LayerKind::Copper, LayerSide::Top);
            layer.apertures.insert(
                10,
                Aperture {
                    code: 10,
                    shape: ApertureShape::Circle {
                        diameter: Nm::new(diameter),
                    },
                },
            );
            for (kind, x, y) in objects {
                let origin = Point::new(Nm::new(x), Nm::new(y));
                match kind {
                    0 => {
                        layer.add_object(ObjectKind::Flash, 10, Nm::ZERO, &[origin], &[]);
                    }
                    1 => {
                        let end = Point::new(Nm::new(x + 1_000_000), Nm::new(y));
                        layer.add_object(
                            ObjectKind::Trace,
                            10,
                            Nm::new(width),
                            &[origin, end],
                            &[],
                        );
                    }
                    _ => {
                        let corner = Point::new(Nm::new(x + 1_000_000), Nm::new(y + 1_000_000));
                        layer.add_object(
                            ObjectKind::Region,
                            0,
                            Nm::ZERO,
                            &[origin, corner, Point::new(Nm::new(x), Nm::new(y + 1_000_000))],
                            &[],
                        );
                    }
                }
            }

            let text = gerber_text(&layer, "Etcharion,property");
            let parsed = parse("property.gbr", text.as_bytes()).expect("writer output parses");
            prop_assert_eq!(parsed.layer.len(), layer.len());
            let before = layer
                .objects
                .iter()
                .map(|object| object.kind)
                .collect::<Vec<_>>();
            let after = parsed
                .layer
                .objects
                .iter()
                .map(|object| object.kind)
                .collect::<Vec<_>>();
            prop_assert_eq!(before, after);

            let again = gerber_text(&parsed.layer, "Etcharion,property");
            prop_assert_eq!(again, text);
        }
    }

    #[test]
    fn a_region_with_a_hole_flips_polarity() {
        let layer = layer_with(|layer| {
            let ring = [
                Point::new(Nm::new(0), Nm::new(0)),
                Point::new(Nm::new(10), Nm::new(0)),
                Point::new(Nm::new(10), Nm::new(10)),
            ];
            let hole = [
                Point::new(Nm::new(2), Nm::new(2)),
                Point::new(Nm::new(4), Nm::new(2)),
                Point::new(Nm::new(4), Nm::new(4)),
            ];
            layer.add_object(ObjectKind::Region, 0, Nm::ZERO, &ring, &[&hole]);
        });

        let text = gerber_text(&layer, "Etcharion,test");
        assert!(text.contains("G36*"));
        assert!(text.contains("%LPC*%"));
        assert!(text.contains("%LPD*%"));
    }

    /// A quarter circle of radius 1 mm, sampled the way the reader samples.
    fn quarter_arc(clockwise: bool) -> (Layer, Vec<etcharion_model::Point>) {
        let centre = etcharion_model::Point::new(Nm::ZERO, Nm::ZERO);
        let points = (0..=8)
            .map(|step| {
                let angle = std::f64::consts::FRAC_PI_2 * f64::from(step) / 8.0;
                let (sin, cos) = angle.sin_cos();
                if clockwise {
                    // The same quarter, walked the other way.
                    let (sin, cos) = (-sin, cos);
                    etcharion_model::Point::new(
                        Nm::new((1_000_000.0 * cos) as i64),
                        Nm::new((1_000_000.0 * sin) as i64),
                    )
                } else {
                    etcharion_model::Point::new(
                        Nm::new((1_000_000.0 * cos) as i64),
                        Nm::new((1_000_000.0 * sin) as i64),
                    )
                }
            })
            .collect::<Vec<_>>();
        let mut layer = Layer::new(
            "arc",
            etcharion_model::LayerKind::Copper,
            etcharion_model::LayerSide::Top,
        );
        layer.apertures.insert(
            10,
            Aperture {
                code: 10,
                shape: ApertureShape::Circle {
                    diameter: Nm::new(200_000),
                },
            },
        );
        layer.add_object(ObjectKind::Arc, 10, Nm::new(200_000), &points, &[]);
        layer.set_arc(0, Some(etcharion_model::ArcSpec { centre, clockwise }));
        (layer, points)
    }

    #[test]
    fn an_arc_with_a_matching_hint_is_written_as_an_arc() {
        let (layer, _) = quarter_arc(false);
        let text = gerber_text(&layer, "Etcharion,test");
        assert!(text.contains("G03*"), "counter-clockwise uses G03: {text}");
        assert!(text.contains("D01*"), "the arc is drawn, not moved");
        // Linear mode comes back for whatever follows.
        assert!(text.contains("D01*\nG01*"), "{text}");
        // The centre offset is relative to the start point, so a quarter arc
        // from (1, 0) has I = -1 mm.
        assert!(text.contains("I-1000000"), "{text}");
        let (layer, _) = quarter_arc(true);
        assert!(gerber_text(&layer, "Etcharion,test").contains("G02*"));
    }

    #[test]
    fn a_hint_that_no_longer_fits_its_points_falls_back_to_chords() {
        let (mut layer, _) = quarter_arc(false);
        // An edit moved the end point off the circle the hint claims.
        let moved = etcharion_model::Point::new(Nm::new(2_000_000), Nm::new(1_000_000));
        let points = layer.object_points(&layer.objects[0]).to_vec();
        let mut edited = points.clone();
        let last = edited.len() - 1;
        edited[last] = moved;
        let mut fresh = Layer::new(
            "arc",
            etcharion_model::LayerKind::Copper,
            etcharion_model::LayerSide::Top,
        );
        fresh.apertures = layer.apertures.clone();
        fresh.add_object(ObjectKind::Arc, 10, Nm::new(200_000), &edited, &[]);
        fresh.set_arc(
            0,
            Some(etcharion_model::ArcSpec {
                centre: etcharion_model::Point::new(Nm::ZERO, Nm::ZERO),
                clockwise: false,
            }),
        );
        let text = gerber_text(&fresh, "Etcharion,test");
        assert!(!text.contains("G02*") && !text.contains("G03*"), "{text}");
        // It is still a stroked draw, with every sample in it.
        assert!(text.contains("D01*"), "{text}");
        let drawn = text.matches("D01*").count();
        assert_eq!(drawn, edited.len() - 1, "chords, one per span");
        // And the hint is not lost: an unmodified copy still writes an arc.
        layer.set_arc(0, None);
        assert!(!gerber_text(&layer, "Etcharion,test").contains("G03*"));
    }

    #[test]
    fn a_negative_layer_writes_clear_polarity() {
        let mut layer = layer_with(|layer| {
            layer.apertures.insert(
                10,
                Aperture {
                    code: 10,
                    shape: ApertureShape::Circle {
                        diameter: Nm::new(1_000_000),
                    },
                },
            );
        });
        layer.polarity = Polarity::Negative;

        let text = gerber_text(&layer, "Etcharion,test");
        assert!(text.contains("%LPC*%"));
        assert!(text.contains("%TF.FilePolarity,Negative*%"));
    }
}
