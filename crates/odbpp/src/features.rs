//! Feature parsing for one ODB++ layer.
//!
//! `P` is a pad, `L` a line, and a surface is `S <polarity> <islands>` followed
//! by `OB`/`OS`/`OE` per island and `SE` to close it. ODB++ has no single
//! primitive for a copper pour, so a surface becomes a region and its islands
//! after the first become holes.

use std::collections::BTreeMap;

use etcharion_model::{Aperture, ApertureShape, Layer, Nm, ObjectKind, Point};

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
    /// Text features drawn from the model's stroke font.
    pub(crate) texts: usize,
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
            let shape = rest.and_then(crate::symbols::parse_symbol);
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
            "T" => text_feature(&mut fields, scale, layer, &mut stats),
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

/// A text feature, drawn from the model's stroke font.
///
/// The record names a font rather than a size — the size lives in the `fonts/`
/// section, which this reader does not load — so a name that ends in a number
/// gives the cap height in millimetres and anything else falls back to one
/// millimetre. The text is drawn as strokes on the layer it belongs to.
fn text_feature<'a>(
    fields: &mut impl Iterator<Item = &'a str>,
    scale: i64,
    layer: &mut Layer,
    stats: &mut FeatureStats,
) {
    let x = fields.next().and_then(parse_mm);
    let y = fields.next().and_then(parse_mm);
    let font = fields.next().unwrap_or("Standard");
    let _polarity = fields.next().unwrap_or("P");
    let orientation = fields
        .next()
        .and_then(|value| value.parse::<f64>().ok())
        .unwrap_or(0.0);
    let text = fields.collect::<Vec<_>>().join(" ");
    let (Some(x), Some(y)) = (x, y) else {
        stats.skipped += 1;
        return;
    };
    if text.is_empty() {
        stats.skipped += 1;
        return;
    }
    let height = font_height(font);
    let stroke = Nm::new((height.get() / 8).max(50_000));
    let code = 500_000 + stats.texts as u32;
    layer.apertures.entry(code).or_insert_with(|| Aperture {
        code,
        shape: ApertureShape::Circle { diameter: stroke },
    });
    let at = Point::new(
        Nm::new((x * scale as f64) as i64),
        Nm::new((y * scale as f64) as i64),
    );
    let (sin, cos) = orientation.to_radians().sin_cos();
    for (from, to) in etcharion_model::stroke_font::text_segments(&text, height) {
        let turn = |point: Point| {
            let (px, py) = (point.x.get() as f64, point.y.get() as f64);
            Point::new(
                Nm::new(at.x.get() + (px * cos - py * sin).round() as i64),
                Nm::new(at.y.get() + (px * sin + py * cos).round() as i64),
            )
        };
        layer.add_object_with_polarity(
            ObjectKind::Trace,
            code,
            stroke,
            &[turn(from), turn(to)],
            &[],
            false,
        );
    }
    stats.texts += 1;
}

/// The cap height a font name implies: `standard_1_5` is 1.5 mm, a bare name is
/// one millimetre.
fn font_height(font: &str) -> Nm {
    let size = font
        .rsplit('_')
        .next()
        .and_then(|value| value.parse::<f64>().ok())
        .filter(|value| *value > 0.0);
    match (size, font.rsplit('_').count()) {
        (Some(value), count) if count > 1 => Nm::new((value * 1_000_000.0).round() as i64),
        _ => Nm::new(1_000_000),
    }
}

fn parse_mm(text: &str) -> Option<f64> {
    text.parse().ok()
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
    fn a_text_feature_is_drawn_from_the_stroke_font() {
        let mut layer = Layer::new(
            "text",
            etcharion_model::LayerKind::Silkscreen,
            etcharion_model::LayerSide::Top,
        );
        let text = "UNITS=MM\nT 10.0 20.0 standard_1_0 P 0 R12\n";
        let stats = parse_features(text, &mut layer);
        assert_eq!(stats.texts, 1);
        assert!(stats.skipped == 0);
        // Three characters, drawn as several strokes each.
        assert!(layer.objects.len() > 6, "{} strokes", layer.objects.len());
        let first = layer.object_points(&layer.objects[0]);
        // The text starts at the point the record names.
        assert!(first[0].x.get() >= 10_000_000 && first[0].y.get() >= 19_000_000);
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
