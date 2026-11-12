//! Feature parsing for one ODB++ layer.
//!
//! `P` is a pad, `L` a line, and a surface is `S <polarity> <islands>` followed
//! by `OB`/`OS`/`OE` per island and `SE` to close it. ODB++ has no single
//! primitive for a copper pour, so a surface becomes a region and its islands
//! after the first become holes.

use std::collections::BTreeMap;

use etcharion_model::{Aperture, ApertureShape, Deg, Layer, Nm, ObjectKind, Point};

use crate::{NM_PER_INCH, NM_PER_MM};

#[derive(Default)]
pub(crate) struct FeatureStats {
    pub(crate) pads: usize,
    pub(crate) lines: usize,
    pub(crate) surfaces: usize,
    pub(crate) skipped: usize,
    pub(crate) unknown: usize,
    /// Arcs stroked from a centre and two ends.
    pub(crate) arcs: usize,
}

pub(crate) fn parse_features(text: &str, layer: &mut Layer) -> FeatureStats {
    let mut stats = FeatureStats::default();
    let mut symbols: BTreeMap<u32, Option<ApertureShape>> = BTreeMap::new();
    let mut scale = NM_PER_MM;
    let mut surface = Surface::default();

    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if let Some(units) = line.strip_prefix("UNITS=") {
            scale = if units.starts_with("INCH") {
                NM_PER_INCH
            } else {
                NM_PER_MM
            };
            continue;
        }
        if let Some(symbol) = line.strip_prefix('$') {
            let mut parts = symbol.splitn(2, char::is_whitespace);
            let index = parts.next().and_then(|index| index.parse::<u32>().ok());
            let rest = parts.next();
            let shape = rest.and_then(parse_symbol);
            if shape.is_none()
                && std::env::var_os("ETCHARION_DEBUG_ODB").is_some()
                && let Some(text) = rest
            {
                eprintln!("odb symbol unknown: {text}");
            }
            if let Some(index) = index {
                symbols.insert(index, shape);
            }
            continue;
        }
        // `F` is a count, `@` a net definition, `&` an attribute: metadata,
        // none of it geometry.
        if line.starts_with('F') || line.starts_with('@') || line.starts_with('&') {
            continue;
        }

        let mut fields = line.split_whitespace();
        let Some(kind) = fields.next() else {
            continue;
        };
        if surface.consume(kind, &mut fields, layer, &mut stats) {
            continue;
        }
        match kind {
            "P" => pad(&mut fields, scale, &symbols, layer, &mut stats),
            "L" => line_feature(&mut fields, scale, &symbols, layer, &mut stats),
            "A" => arc_feature(&mut fields, scale, &symbols, layer, &mut stats),
            _ => stats.skipped += 1,
        }
    }

    if std::env::var_os("ETCHARION_DEBUG_ODB").is_some() {
        eprintln!(
            "odb: pads {} lines {} arcs {} surfaces {} unknown {} skipped {}",
            stats.pads, stats.lines, stats.arcs, stats.surfaces, stats.unknown, stats.skipped
        );
    }
    stats
}

/// The open surface: its polarity and the rings read so far.
#[derive(Default)]
struct Surface {
    open: Option<(bool, Vec<Vec<Point>>)>,
}

impl Surface {
    /// Handles a surface keyword; returns false when the line is not one.
    fn consume<'a>(
        &mut self,
        kind: &str,
        fields: &mut impl Iterator<Item = &'a str>,
        layer: &mut Layer,
        stats: &mut FeatureStats,
    ) -> bool {
        match kind {
            "S" => {
                let polarity = fields.next().unwrap_or("P");
                self.open = Some((polarity == "N", Vec::new()));
                true
            }
            "OB" => {
                if let Some((_, rings)) = self.open.as_mut() {
                    rings.push(vec![point(fields.next(), fields.next())]);
                }
                true
            }
            "OS" => {
                if let Some((_, rings)) = self.open.as_mut()
                    && let Some(ring) = rings.last_mut()
                {
                    ring.push(point(fields.next(), fields.next()));
                }
                true
            }
            "OE" => true,
            "SE" => {
                if let Some((clear, rings)) = self.open.take() {
                    close(clear, rings, layer, stats);
                }
                true
            }
            _ => false,
        }
    }
}

/// Turns the rings of one surface into a region plus its holes.
fn close(clear: bool, rings: Vec<Vec<Point>>, layer: &mut Layer, stats: &mut FeatureStats) {
    let rings = rings
        .into_iter()
        .filter(|ring| ring.len() >= 3)
        .collect::<Vec<_>>();
    let Some((body, holes)) = rings.split_first() else {
        stats.skipped += 1;
        return;
    };
    let holes = holes.iter().map(Vec::as_slice).collect::<Vec<_>>();
    layer.add_object_with_polarity(ObjectKind::Region, 0, Nm::ZERO, body, &holes, clear);
    stats.surfaces += 1;
}

fn pad<'a>(
    fields: &mut impl Iterator<Item = &'a str>,
    scale: i64,
    symbols: &BTreeMap<u32, Option<ApertureShape>>,
    layer: &mut Layer,
    stats: &mut FeatureStats,
) {
    let x = fields.next().and_then(parse_mm);
    let y = fields.next().and_then(parse_mm);
    let aperture = fields.next().and_then(|value| value.parse::<u32>().ok());
    let (Some(x), Some(y), Some(aperture)) = (x, y, aperture) else {
        stats.skipped += 1;
        return;
    };
    let Some(Some(shape)) = symbols.get(&aperture) else {
        stats.unknown += 1;
        return;
    };
    let code = 10 + aperture;
    layer.apertures.entry(code).or_insert_with(|| Aperture {
        code,
        shape: shape.clone(),
    });
    let point = Point::new(
        Nm::new((x * scale as f64) as i64),
        Nm::new((y * scale as f64) as i64),
    );
    layer.add_object_with_polarity(ObjectKind::Flash, code, Nm::ZERO, &[point], &[], false);
    stats.pads += 1;
}

fn line_feature<'a>(
    fields: &mut impl Iterator<Item = &'a str>,
    scale: i64,
    symbols: &BTreeMap<u32, Option<ApertureShape>>,
    layer: &mut Layer,
    stats: &mut FeatureStats,
) {
    let xs = fields.next().and_then(parse_mm);
    let ys = fields.next().and_then(parse_mm);
    let xe = fields.next().and_then(parse_mm);
    let ye = fields.next().and_then(parse_mm);
    let aperture = fields.next().and_then(|value| value.parse::<u32>().ok());
    let (Some(xs), Some(ys), Some(xe), Some(ye), Some(aperture)) = (xs, ys, xe, ye, aperture)
    else {
        stats.skipped += 1;
        return;
    };
    let Some(Some(shape)) = symbols.get(&aperture) else {
        stats.unknown += 1;
        return;
    };
    let width = match shape {
        ApertureShape::Circle { diameter } => *diameter,
        ApertureShape::Rectangle { height, .. } | ApertureShape::Obround { height, .. } => *height,
        _ => Nm::new(100_000),
    };
    let code = 10 + aperture;
    layer.apertures.entry(code).or_insert_with(|| Aperture {
        code,
        shape: shape.clone(),
    });
    let points = [
        Point::new(
            Nm::new((xs * scale as f64) as i64),
            Nm::new((ys * scale as f64) as i64),
        ),
        Point::new(
            Nm::new((xe * scale as f64) as i64),
            Nm::new((ye * scale as f64) as i64),
        ),
    ];
    layer.add_object_with_polarity(ObjectKind::Trace, code, width, &points, &[], false);
    stats.lines += 1;
}

/// An arc feature: two ends and a centre, stroked with its symbol.
///
/// ODB++ runs the arc counter-clockwise from start to end; a start equal to the
/// end is a full circle, which the sampler knows how to close.
fn arc_feature<'a>(
    fields: &mut impl Iterator<Item = &'a str>,
    scale: i64,
    symbols: &BTreeMap<u32, Option<ApertureShape>>,
    layer: &mut Layer,
    stats: &mut FeatureStats,
) {
    let xs = fields.next().and_then(parse_mm);
    let ys = fields.next().and_then(parse_mm);
    let xe = fields.next().and_then(parse_mm);
    let ye = fields.next().and_then(parse_mm);
    let xc = fields.next().and_then(parse_mm);
    let yc = fields.next().and_then(parse_mm);
    let aperture = fields.next().and_then(|value| value.parse::<u32>().ok());
    let (Some(xs), Some(ys), Some(xe), Some(ye), Some(xc), Some(yc), Some(aperture)) =
        (xs, ys, xe, ye, xc, yc, aperture)
    else {
        stats.skipped += 1;
        return;
    };
    let Some(Some(shape)) = symbols.get(&aperture) else {
        stats.unknown += 1;
        return;
    };
    let width = match shape {
        ApertureShape::Circle { diameter } => *diameter,
        ApertureShape::Rectangle { height, .. } | ApertureShape::Obround { height, .. } => *height,
        _ => Nm::new(100_000),
    };
    let code = 10 + aperture;
    layer.apertures.entry(code).or_insert_with(|| Aperture {
        code,
        shape: shape.clone(),
    });
    let at = |x: f64, y: f64| {
        Point::new(
            Nm::new((x * scale as f64) as i64),
            Nm::new((y * scale as f64) as i64),
        )
    };
    let points = etcharion_model::arc_geometry::sample(at(xc, yc), at(xs, ys), at(xe, ye), false);
    layer.add_object_with_polarity(ObjectKind::Arc, code, width, &points, &[], false);
    stats.arcs += 1;
}

fn parse_mm(text: &str) -> Option<f64> {
    text.parse().ok()
}

/// Converts a symbol dimension to nanometres.
///
/// ODB++ says symbol sizes use the file's units. KiCad writes them in
/// micrometres while declaring millimetres, which turns a 1.7 mm pad into a
/// 1700 mm one. Every symbol in the fixtures is in that convention, so this
/// reader treats the number as micrometres and says so.
fn symbol_nm(value: f64) -> Nm {
    Nm::new((value * 1_000.0).round() as i64)
}

fn parse_symbol(text: &str) -> Option<ApertureShape> {
    let text = text.trim();
    if let Some(rest) = text.strip_prefix("rect") {
        // `rectWxH` or `rectWxHxrR`: the third field is a corner radius.
        let mut fields = rest.split('x');
        let width = fields.next().and_then(|value| value.parse().ok());
        let height = fields.next().and_then(|value| value.parse().ok());
        let (Some(width), Some(height)) = (width, height) else {
            return None;
        };
        let radius = fields
            .next()
            .and_then(|field| field.strip_prefix('r'))
            .and_then(|value| value.parse::<f64>().ok())
            .map_or(Nm::ZERO, symbol_nm);
        let shape = (symbol_nm(width), symbol_nm(height));
        if radius == Nm::ZERO {
            return Some(ApertureShape::Rectangle {
                width: shape.0,
                height: shape.1,
                rotation: etcharion_model::Deg::ZERO,
                corner: etcharion_model::CornerStyle::Square,
                mirror: etcharion_model::Mirror::None,
                corner_size: Nm::ZERO,
            });
        }
        return Some(ApertureShape::RoundedRectangle {
            width: shape.0,
            height: shape.1,
            radius,
            rotation: etcharion_model::Deg::ZERO,
        });
    }
    // `s<side>` is a square pad.
    if let Some(rest) = text.strip_prefix('s') {
        let side = symbol_nm(rest.parse().ok()?);
        return Some(ApertureShape::Rectangle {
            width: side,
            height: side,
            rotation: etcharion_model::Deg::ZERO,
            corner: etcharion_model::CornerStyle::Square,
            mirror: etcharion_model::Mirror::None,
            corner_size: Nm::ZERO,
        });
    }
    if let Some(rest) = text.strip_prefix("oval") {
        let (width, height) = split_pair(rest)?;
        return Some(ApertureShape::Obround {
            width,
            height,
            rotation: etcharion_model::Deg::ZERO,
        });
    }
    if let Some(rest) = text.strip_prefix('r') {
        return Some(ApertureShape::Circle {
            diameter: symbol_nm(rest.parse().ok()?),
        });
    }
    if let Some(rest) = text.strip_prefix('c') {
        return Some(ApertureShape::Circle {
            diameter: symbol_nm(rest.parse().ok()?),
        });
    }
    // `h<diameter>` is a hole: a layer that carries drilled holes pads them with
    // a plain circle.
    if let Some(rest) = text.strip_prefix('h') {
        return Some(ApertureShape::Circle {
            diameter: symbol_nm(rest.parse().ok()?),
        });
    }
    // `donut_r<outer>x<inner>`: a ring whose thickness is half the difference.
    if let Some(rest) = text.strip_prefix("donut_r") {
        let (outer, inner) = split_pair(rest)?;
        let thickness = Nm::new((outer.get() - inner.get()) / 2);
        return Some(ApertureShape::Donut {
            width: outer,
            height: outer,
            thickness: thickness.max(Nm::ZERO),
            rotation: etcharion_model::Deg::ZERO,
        });
    }
    // `e<w>x<h>` and `el<w>x<h>` are ellipses; the renderer draws a stadium,
    // which is the same silhouette at pad size.
    if let Some(rest) = text.strip_prefix("el").or_else(|| text.strip_prefix('e')) {
        let (width, height) = split_pair(rest)?;
        return Some(ApertureShape::Obround {
            width,
            height,
            rotation: etcharion_model::Deg::ZERO,
        });
    }
    // `oct<w>x<h>x<r>` is an octagon; the first two fields give its diameter.
    if let Some(rest) = text.strip_prefix("oct") {
        let mut fields = rest.split('x');
        let width = symbol_nm(fields.next()?.parse().ok()?);
        let height = symbol_nm(fields.next()?.parse().ok()?);
        return Some(ApertureShape::Polygon {
            diameter: width.max(height),
            vertices: 8,
            rotation: etcharion_model::Deg::ZERO,
        });
    }
    if let Some(rest) = text.strip_prefix('p') {
        // `p<diameter>x<sides>x<rotation>`
        let mut parts = rest.split('x');
        let diameter = parts.next()?.parse::<f64>().ok()?;
        let sides = parts.next()?.parse::<f64>().ok()?;
        let rotation = parts
            .next()
            .and_then(|value| value.parse::<f64>().ok())
            .unwrap_or(0.0);
        return Some(ApertureShape::Polygon {
            diameter: symbol_nm(diameter),
            vertices: sides as u32,
            rotation: Deg::new(rotation),
        });
    }
    None
}

fn split_pair(text: &str) -> Option<(Nm, Nm)> {
    let (width, height) = text.split_once('x')?;
    Some((
        symbol_nm(width.parse().ok()?),
        symbol_nm(height.parse().ok()?),
    ))
}

/// `OB`/`OS` coordinates; a missing or malformed value is the origin.
fn point(x: Option<&str>, y: Option<&str>) -> Point {
    Point::new(
        Nm::new((x.and_then(parse_mm).unwrap_or(0.0) * 1_000_000.0) as i64),
        Nm::new((y.and_then(parse_mm).unwrap_or(0.0) * 1_000_000.0) as i64),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn symbols_map_to_apertures() {
        assert_eq!(
            parse_symbol("r100.0"),
            Some(ApertureShape::Circle {
                diameter: Nm::new(100_000)
            })
        );
        assert_eq!(
            parse_symbol("rect1700.0x1700.0"),
            Some(ApertureShape::Rectangle {
                width: Nm::new(1_700_000),
                height: Nm::new(1_700_000),
                rotation: etcharion_model::Deg::ZERO,
                corner: etcharion_model::CornerStyle::Square,
                mirror: etcharion_model::Mirror::None,
                corner_size: etcharion_model::Nm::ZERO,
            })
        );
        assert_eq!(
            parse_symbol("donut_r3450.0x3350.0"),
            Some(ApertureShape::Donut {
                width: Nm::new(3_450_000),
                height: Nm::new(3_450_000),
                thickness: Nm::new(50_000),
                rotation: etcharion_model::Deg::ZERO,
            })
        );
        assert_eq!(
            parse_symbol("h1000.0"),
            Some(ApertureShape::Circle {
                diameter: Nm::new(1_000_000)
            })
        );
        assert_eq!(
            parse_symbol("e1200.0x800.0"),
            Some(ApertureShape::Obround {
                width: Nm::new(1_200_000),
                height: Nm::new(800_000),
                rotation: etcharion_model::Deg::ZERO,
            })
        );
        assert_eq!(
            parse_symbol("el1200.0x800.0"),
            Some(ApertureShape::Obround {
                width: Nm::new(1_200_000),
                height: Nm::new(800_000),
                rotation: etcharion_model::Deg::ZERO,
            })
        );
        match parse_symbol("oct1600.0x1600.0x200.0") {
            Some(ApertureShape::Polygon { vertices, .. }) => assert_eq!(vertices, 8),
            other => panic!("expected an octagon, got {other:?}"),
        }
    }

    #[test]
    fn an_arc_feature_becomes_a_stroked_arc() {
        let mut layer = Layer::new(
            "arcs",
            etcharion_model::LayerKind::Copper,
            etcharion_model::LayerSide::Top,
        );
        let text = "UNITS=MM\n$3 r254.0\nA 1.0 0.0 0.0 1.0 0.0 0.0 3 P 0\n";
        let stats = parse_features(text, &mut layer);
        assert_eq!(stats.arcs, 1);
        let object = &layer.objects[0];
        assert_eq!(object.kind, ObjectKind::Arc);
        assert!(layer.object_points(object).len() > 4);
    }
}
