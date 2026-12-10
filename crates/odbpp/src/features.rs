//! Feature parsing for one ODB++ layer.
//!
//! `P` is a pad, `L` a line, and a surface is `S <polarity> <islands>` followed
//! by `OB`/`OS`/`OE` per outer island, `IB`/`IS`/`IE` for its inner boundaries,
//! and `SE` to close it. ODB++ has no single primitive for a copper pour, so
//! each outer island becomes one region and its inner boundaries become that
//! region's holes. Disjoint outer islands stay separate islands; only an inner
//! boundary is a hole.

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

/// What one features file produced.
pub(crate) struct FeatureRead {
    /// The counters the reader reports.
    pub(crate) stats: FeatureStats,
    /// Feature ordinal in the file, and the object index it produced.
    ///
    /// `eda/data` names a net per feature ordinal, so this is the bridge from
    /// the job's netlist to the canonical layer.
    pub(crate) features: Vec<(u32, usize)>,
}

/// Reads a features file, drawing text with the job's own font when it has one.
#[cfg(test)]
pub(crate) fn parse_features_with_font(
    text: &str,
    layer: &mut Layer,
    font: Option<&crate::font::Font>,
) -> FeatureStats {
    read_features(text, layer, font, &BTreeMap::new()).stats
}

/// Reads a features file and keeps the object each feature became.
pub(crate) fn read_features(
    text: &str,
    layer: &mut Layer,
    font: Option<&crate::font::Font>,
    user_symbols: &BTreeMap<String, ApertureShape>,
) -> FeatureRead {
    let mut stats = FeatureStats::default();
    let mut features = Vec::new();
    let mut ordinal = 0u32;
    let mut symbols: BTreeMap<u32, Option<ApertureShape>> = BTreeMap::new();
    // Rotated variants of the file's symbols, by (symbol code, angle).
    let mut rotated: BTreeMap<(u32, i64), u32> = BTreeMap::new();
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
            // A symbol the job defines itself lives in `symbols/<name>/features`;
            // the record names it `uds_<name>`.
            let shape = rest.and_then(|text| user_symbol(text, user_symbols));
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
        // A feature ordinal counts every geometric record, including one this
        // reader drops: `eda/data` numbers them in file order, so a skipped
        // feature must still advance the counter.
        let is_feature = matches!(kind, "P" | "L" | "A" | "T" | "S");
        let ordinal_here = if is_feature {
            let here = ordinal;
            ordinal += 1;
            Some(here)
        } else {
            None
        };
        // `OB`, `OS`, `OE` and `SE` belong to the surface the `S` opened; they
        // are shapes inside one feature, not features of their own.
        let is_surface_step = matches!(kind, "S" | "OB" | "OS" | "OE" | "IB" | "IS" | "IE" | "SE");
        if is_surface_step
            && surface.consume(
                kind,
                &mut fields,
                layer,
                &mut stats,
                scale,
                ordinal_here.unwrap_or(ordinal),
                &mut features,
            )
        {
            continue;
        }
        let Some(ordinal_here) = ordinal_here else {
            stats.skipped += 1;
            continue;
        };
        let object = match kind {
            "P" => pad(
                &mut fields,
                scale,
                &symbols,
                &mut rotated,
                layer,
                &mut stats,
            ),
            "L" => line_feature(&mut fields, scale, &symbols, layer, &mut stats),
            "A" => arc_feature(&mut fields, scale, &symbols, layer, &mut stats),
            "T" => {
                text_feature(&mut fields, scale, font, layer, &mut stats);
                None
            }
            _ => {
                stats.skipped += 1;
                None
            }
        };
        if let Some(object) = object {
            features.push((ordinal_here, object));
        }
    }

    if std::env::var_os("ETCHARION_DEBUG_ODB").is_some() {
        eprintln!(
            "odb: pads {} lines {} arcs {} surfaces {} unknown {} skipped {}",
            stats.pads, stats.lines, stats.arcs, stats.surfaces, stats.unknown, stats.skipped
        );
    }
    FeatureRead { stats, features }
}

/// One outer island of a surface and the inner boundaries that cut it.
struct Island {
    outer: Vec<Point>,
    holes: Vec<Vec<Point>>,
}

/// The open surface: its polarity, the islands read so far and its holes.
///
/// A hole can arrive as `IB` after the island it cuts, or as an `OB ... H`
/// contour collected at the end of the surface. The second form names no
/// island, so the holes wait here until `SE` and are placed by containment.
#[derive(Default)]
struct Surface {
    open: Option<(bool, Vec<Island>)>,
    /// A hole contour is being read: `IB` or `OB ... H`.
    inner: bool,
    /// Hole contours that are not yet attached to an island.
    holes: Vec<Vec<Point>>,
    /// The feature ordinal of the `S` record that opened the surface.
    ordinal: Option<u32>,
}

impl Surface {
    /// Handles a surface keyword; returns false when the line is not one.
    #[allow(clippy::too_many_arguments)]
    fn consume<'a>(
        &mut self,
        kind: &str,
        fields: &mut impl Iterator<Item = &'a str>,
        layer: &mut Layer,
        stats: &mut FeatureStats,
        scale: i64,
        ordinal: u32,
        features: &mut Vec<(u32, usize)>,
    ) -> bool {
        match kind {
            "S" => {
                let polarity = fields.next().unwrap_or("P");
                self.open = Some((polarity == "N", Vec::new()));
                self.inner = false;
                self.holes.clear();
                self.ordinal = Some(ordinal);
                true
            }
            "OB" => {
                // The contour type is `I` for an island and `H` for a hole.
                // Writers are free to give a hole as an outer boundary instead
                // of an `IB` inner one: a letter's counter or a pad opening then
                // arrives as `OB x y H`, and reading it as an island would paint
                // the hole over the shape instead of cutting it out.
                let first = point(fields.next(), fields.next(), scale);
                let contour = fields.next().unwrap_or("I");
                if let Some((_, islands)) = self.open.as_mut() {
                    if contour == "H" {
                        self.holes.push(vec![first]);
                        self.inner = true;
                    } else {
                        islands.push(Island {
                            outer: vec![first],
                            holes: Vec::new(),
                        });
                        self.inner = false;
                    }
                }
                true
            }
            "OS" => {
                if let Some((_, islands)) = self.open.as_mut()
                    && let Some(island) = islands.last_mut()
                {
                    let contour = if self.inner {
                        self.holes.last_mut()
                    } else {
                        Some(&mut island.outer)
                    };
                    if let Some(contour) = contour {
                        contour.push(point(fields.next(), fields.next(), scale));
                    }
                }
                true
            }
            "OE" => {
                self.inner = false;
                true
            }
            "IB" => {
                if self.open.is_some() {
                    self.holes
                        .push(vec![point(fields.next(), fields.next(), scale)]);
                    self.inner = true;
                }
                true
            }
            "IS" => {
                if self.inner
                    && let Some((_, islands)) = self.open.as_mut()
                    && let Some(island) = islands.last_mut()
                {
                    let hole = self.holes.last_mut().or_else(|| island.holes.last_mut());
                    if let Some(hole) = hole {
                        hole.push(point(fields.next(), fields.next(), scale));
                    }
                }
                true
            }
            "IE" => {
                self.inner = false;
                true
            }
            "SE" => {
                if let Some((clear, mut islands)) = self.open.take()
                    && let Some(ordinal) = self.ordinal.take()
                {
                    for hole in self.holes.drain(..) {
                        if hole.len() < 3 {
                            continue;
                        }
                        let at = hole[0];
                        if let Some(island) = islands
                            .iter_mut()
                            .find(|island| ring_contains(&island.outer, at))
                        {
                            island.holes.push(hole);
                        }
                    }
                    for object in close(clear, islands, layer, stats) {
                        features.push((ordinal, object));
                    }
                }
                true
            }
            _ => false,
        }
    }
}

/// Whether a point lies inside a ring, edges aside.
///
/// A hole named by `OB ... H` carries no island, so its owning island is the
/// one whose outer ring contains it. Even-odd crossing is enough: the rings are
/// simple and never touch their island's boundary.
fn ring_contains(ring: &[Point], at: Point) -> bool {
    if ring.len() < 3 {
        return false;
    }
    let mut inside = false;
    let mut previous = ring[ring.len() - 1];
    for current in ring {
        if (current.y > at.y) != (previous.y > at.y) {
            let dy = (previous.y.get() - current.y.get()) as f64;
            let t = (at.y.get() - current.y.get()) as f64 / dy;
            let x = current.x.get() as f64 + t * (previous.x.get() - current.x.get()) as f64;
            if (at.x.get() as f64) < x {
                inside = !inside;
            }
        }
        previous = *current;
    }
    inside
}

/// Turns each outer island into one region with its own inner boundaries.
fn close(
    clear: bool,
    islands: Vec<Island>,
    layer: &mut Layer,
    stats: &mut FeatureStats,
) -> Vec<usize> {
    let mut objects = Vec::new();
    for island in islands {
        if island.outer.len() < 3 {
            continue;
        }
        let holes = island
            .holes
            .iter()
            .filter(|hole| hole.len() >= 3)
            .map(Vec::as_slice)
            .collect::<Vec<_>>();
        let index = layer.objects.len();
        layer.add_object_with_polarity(
            ObjectKind::Region,
            0,
            Nm::ZERO,
            &island.outer,
            &holes,
            clear,
        );
        objects.push(index);
    }
    if objects.is_empty() {
        stats.skipped += 1;
    } else {
        stats.surfaces += 1;
    }
    objects
}

fn pad<'a>(
    fields: &mut impl Iterator<Item = &'a str>,
    scale: i64,
    symbols: &BTreeMap<u32, Option<ApertureShape>>,
    rotated: &mut BTreeMap<(u32, i64), u32>,
    layer: &mut Layer,
    stats: &mut FeatureStats,
) -> Option<usize> {
    let x = fields.next().and_then(parse_mm);
    let y = fields.next().and_then(parse_mm);
    let aperture = fields.next().and_then(|value| value.parse::<u32>().ok());
    let (Some(x), Some(y), Some(aperture)) = (x, y, aperture) else {
        stats.skipped += 1;
        return None;
    };
    let clear = fields.next() == Some("N");
    // The record ends with orientation and rotation: `P x y apt P 0 8 315`.
    // An unrotated pad writes `P 0 0`, so the last number that parses is the
    // angle and the ones before it are flags this reader does not need.
    let mut rotation = 0.0;
    for field in fields.by_ref() {
        match field.parse::<f64>() {
            Ok(value) => rotation = value,
            Err(_) => break,
        }
    }
    let Some(Some(shape)) = symbols.get(&aperture) else {
        stats.unknown += 1;
        return None;
    };
    // A symbol index a whole `u32` away from the reader's base would wrap the
    // D-code in a debug build; the feature is skipped and counted instead.
    let Some(base) = aperture.checked_add(10) else {
        stats.skipped += 1;
        return None;
    };
    // A rotated pad is the same symbol at another angle. Each distinct angle
    // gets its own aperture code, so geometry, hit testing and export all read
    // one shape per code and nothing has to carry a per-object angle.
    let angle = rotation.rem_euclid(360.0);
    let key = (base, (angle * 10.0).round() as i64);
    let code = if angle.abs() < 1e-6 {
        base
    } else if let Some(code) = rotated.get(&key) {
        *code
    } else if let Some(rotated_shape) = with_rotation(shape, angle - 90.0) {
        let code = 1_000_000 + rotated.len() as u32;
        layer.apertures.insert(
            code,
            Aperture {
                code,
                shape: rotated_shape,
            },
        );
        rotated.insert(key, code);
        code
    } else {
        base
    };
    layer.apertures.entry(code).or_insert_with(|| Aperture {
        code,
        shape: shape.clone(),
    });
    let point = Point::new(
        Nm::new((x * scale as f64) as i64),
        Nm::new((y * scale as f64) as i64),
    );
    let index = layer.objects.len();
    layer.add_object_with_polarity(ObjectKind::Flash, code, Nm::ZERO, &[point], &[], clear);
    stats.pads += 1;
    Some(index)
}

fn line_feature<'a>(
    fields: &mut impl Iterator<Item = &'a str>,
    scale: i64,
    symbols: &BTreeMap<u32, Option<ApertureShape>>,
    layer: &mut Layer,
    stats: &mut FeatureStats,
) -> Option<usize> {
    let xs = fields.next().and_then(parse_mm);
    let ys = fields.next().and_then(parse_mm);
    let xe = fields.next().and_then(parse_mm);
    let ye = fields.next().and_then(parse_mm);
    let aperture = fields.next().and_then(|value| value.parse::<u32>().ok());
    let (Some(xs), Some(ys), Some(xe), Some(ye), Some(aperture)) = (xs, ys, xe, ye, aperture)
    else {
        stats.skipped += 1;
        return None;
    };
    let clear = fields.next() == Some("N");
    let Some(Some(shape)) = symbols.get(&aperture) else {
        stats.unknown += 1;
        return None;
    };
    let width = match shape {
        ApertureShape::Circle { diameter } => *diameter,
        ApertureShape::Rectangle { height, .. } | ApertureShape::Obround { height, .. } => *height,
        _ => Nm::new(100_000),
    };
    let Some(code) = aperture.checked_add(10) else {
        stats.skipped += 1;
        return None;
    };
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
    let index = layer.objects.len();
    layer.add_object_with_polarity(ObjectKind::Trace, code, width, &points, &[], clear);
    stats.lines += 1;
    Some(index)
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
) -> Option<usize> {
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
        return None;
    };
    let clear = fields.next() == Some("N");
    let Some(Some(shape)) = symbols.get(&aperture) else {
        stats.unknown += 1;
        return None;
    };
    let width = match shape {
        ApertureShape::Circle { diameter } => *diameter,
        ApertureShape::Rectangle { height, .. } | ApertureShape::Obround { height, .. } => *height,
        _ => Nm::new(100_000),
    };
    let Some(code) = aperture.checked_add(10) else {
        stats.skipped += 1;
        return None;
    };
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
    let index = layer.objects.len();
    layer.add_object_with_polarity(ObjectKind::Arc, code, width, &points, &[], clear);
    stats.arcs += 1;
    Some(index)
}

/// A text feature, drawn from the model's stroke font.
///
/// The glyphs come from the job's `fonts/standard` when it was read, so the text
/// draws with the shapes its author chose; a job without one falls back to the
/// model's stroke font. The record names a font rather than a size, so a name
/// that ends in a number gives the cap height in millimetres and anything else
/// falls back to one millimetre.
#[allow(clippy::too_many_arguments)]
fn text_feature<'a>(
    fields: &mut impl Iterator<Item = &'a str>,
    scale: i64,
    font: Option<&crate::font::Font>,
    layer: &mut Layer,
    stats: &mut FeatureStats,
) {
    let x = fields.next().and_then(parse_mm);
    let y = fields.next().and_then(parse_mm);
    let font_name = fields.next().unwrap_or("Standard");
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
    let height = font_height(font_name);
    let code = 500_000 + stats.texts as u32;
    let at = Point::new(
        Nm::new((x * scale as f64) as i64),
        Nm::new((y * scale as f64) as i64),
    );
    // The job's own font draws the text when it has the glyphs; the model's
    // font is the fallback for a job that ships none.
    let segments = match font.and_then(|job| glyph_segments(job, &text, height)) {
        Some((segments, stroke)) => {
            layer.apertures.insert(
                code,
                Aperture {
                    code,
                    shape: ApertureShape::Circle { diameter: stroke },
                },
            );
            segments
        }
        None => {
            let stroke = Nm::new((height.get() / 8).max(50_000));
            layer.apertures.insert(
                code,
                Aperture {
                    code,
                    shape: ApertureShape::Circle { diameter: stroke },
                },
            );
            etcharion_model::stroke_font::text_segments(
                &text,
                height,
                etcharion_model::stroke_font::Face::Sharp,
            )
            .into_iter()
            .map(|(from, to)| (from, to, stroke))
            .collect()
        }
    };
    let (sin, cos) = orientation.to_radians().sin_cos();
    for (from, to, stroke) in segments {
        let turn = |point: Point| {
            let (px, py) = (point.x.get() as f64, point.y.get() as f64);
            Point::new(
                Nm::new(
                    at.x.get()
                        .saturating_add((px * cos - py * sin).round() as i64),
                ),
                Nm::new(
                    at.y.get()
                        .saturating_add((px * sin + py * cos).round() as i64),
                ),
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

/// One stroke of a drawn glyph, in layer coordinates, with its width.
type TextStroke = (Point, Point, Nm);

/// Draws a line of text with the job's font, scaled to `height`.
fn glyph_segments(
    job: &crate::font::Font,
    text: &str,
    height: Nm,
) -> Option<(Vec<TextStroke>, Nm)> {
    text.chars().next().and_then(|first| job.glyph(first))?;
    let unit = height.get() as f64 / job.height();
    let stroke = Nm::new((job.stroke() * unit).max(30_000.0).round() as i64);
    let advance = job.advance() * unit;
    let mut segments = Vec::new();
    for (index, character) in text.chars().enumerate() {
        let Some(glyph) = job.glyph(character) else {
            continue;
        };
        let base = advance * index as f64;
        for [(x1, y1), (x2, y2)] in glyph {
            let point = |x: f64, y: f64| {
                Point::new(
                    Nm::new((base + x * unit).round() as i64),
                    Nm::new((y * unit).round() as i64),
                )
            };
            segments.push((point(*x1, *y1), point(*x2, *y2), stroke));
        }
    }
    (!segments.is_empty()).then_some((segments, stroke))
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

/// `OB`/`OS` coordinates, in the units the file declared.
///
/// A missing or malformed value is the origin; the scale is the one `UNITS=`
/// set, as every other feature reader uses. A hardcoded millimetre factor made
/// an inch job's pours twenty-five times too small.
fn point(x: Option<&str>, y: Option<&str>, scale: i64) -> Point {
    let nm = |value: Option<&str>| {
        Nm::new((value.and_then(parse_mm).unwrap_or(0.0) * scale as f64) as i64)
    };
    Point::new(nm(x), nm(y))
}

/// The same symbol at another angle, for a pad record that carries a rotation.
///
/// A circle has no angle; a shape the reader cannot rotate is drawn as the
/// symbol wrote it rather than dropped.
///
/// ODB++ states the pad's angle from the symbol's own frame, and the exports
/// checked against the Gerbers put a record angle of 135° on a pad whose long
/// side runs to the upper right: the model's counter-clockwise rotation is
/// `angle − 90°`. The symbols that carry an angle in their name agree —
/// `uds_rect..._45` is a rectangle whose long side runs to the lower right,
/// which is −45° in a y-up frame.
fn with_rotation(shape: &ApertureShape, degrees: f64) -> Option<ApertureShape> {
    let add = |rotation: etcharion_model::Deg| etcharion_model::Deg::new(rotation.get() + degrees);
    Some(match shape {
        ApertureShape::Circle { .. } => return None,
        ApertureShape::Rectangle {
            width,
            height,
            rotation,
            corner,
            mirror,
            corner_size,
        } => ApertureShape::Rectangle {
            width: *width,
            height: *height,
            rotation: add(*rotation),
            corner: *corner,
            mirror: *mirror,
            corner_size: *corner_size,
        },
        ApertureShape::RoundedRectangle {
            width,
            height,
            radius,
            rotation,
        } => ApertureShape::RoundedRectangle {
            width: *width,
            height: *height,
            radius: *radius,
            rotation: add(*rotation),
        },
        ApertureShape::Obround {
            width,
            height,
            rotation,
        } => ApertureShape::Obround {
            width: *width,
            height: *height,
            rotation: add(*rotation),
        },
        ApertureShape::Polygon {
            diameter,
            vertices,
            rotation,
        } => ApertureShape::Polygon {
            diameter: *diameter,
            vertices: *vertices,
            rotation: add(*rotation),
        },
        ApertureShape::Donut {
            width,
            height,
            thickness,
            rotation,
        } => ApertureShape::Donut {
            width: *width,
            height: *height,
            thickness: *thickness,
            rotation: add(*rotation),
        },
        ApertureShape::Thermal {
            outer,
            inner,
            spokes,
            spoke_angle,
            gap,
            rotation,
        } => ApertureShape::Thermal {
            outer: *outer,
            inner: *inner,
            spokes: *spokes,
            spoke_angle: *spoke_angle,
            gap: *gap,
            rotation: add(*rotation),
        },
        ApertureShape::Outline { points } => ApertureShape::Outline {
            points: rotate_points(points, degrees),
        },
        ApertureShape::HomePlate {
            width,
            height,
            cut,
            corner_radius,
            rotation,
            variant,
        } => ApertureShape::HomePlate {
            width: *width,
            height: *height,
            cut: *cut,
            corner_radius: *corner_radius,
            rotation: add(*rotation),
            variant: *variant,
        },
        ApertureShape::Macro { .. } | ApertureShape::DPack { .. } | ApertureShape::Unsupported => {
            return None;
        }
    })
}

fn rotate_points(points: &[Point], degrees: f64) -> Vec<Point> {
    let (sin, cos) = degrees.to_radians().sin_cos();
    points
        .iter()
        .map(|point| {
            let x = point.x.get() as f64;
            let y = point.y.get() as f64;
            Point::new(
                Nm::new((x * cos - y * sin).round() as i64),
                Nm::new((x * sin + y * cos).round() as i64),
            )
        })
        .collect()
}

fn user_symbol(text: &str, user: &BTreeMap<String, ApertureShape>) -> Option<ApertureShape> {
    match text.starts_with("uds_") {
        true => user.get(text).cloned(),
        false => crate::symbols::parse_symbol(text),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_rounded_rectangle_pad_is_read_as_a_pad() {
        // The shape a CAM tool silently drops. A reader that leaves the symbol
        // unknown loses the pad, and the layer comes out short by however many
        // of them the board has.
        let text = "UNITS=MM\n\
$1 rect1200.00014x660.00122xr164.9984\n\
P 255.024 131.33 1 P 0 0\n";
        let mut layer = Layer::new(
            "top",
            etcharion_model::LayerKind::Copper,
            etcharion_model::LayerSide::Top,
        );
        let stats = parse_features_with_font(text, &mut layer, None);
        assert_eq!(stats.pads, 1);
        assert_eq!(stats.unknown, 0);
        assert_eq!(layer.objects.len(), 1);
        assert!(matches!(
            layer
                .apertures
                .values()
                .next()
                .map(|aperture| &aperture.shape),
            Some(etcharion_model::ApertureShape::RoundedRectangle { .. })
        ));
    }

    #[test]
    fn a_text_feature_uses_the_job_font_when_it_has_one() {
        const FONT: &str = "XSIZE  0.302000\n\
YSIZE  0.302000\n\
CHAR A\n\
LINE -0.100000 -0.100000 0.000000 0.200000 P R 0.012000\n\
LINE 0.000000 0.200000 0.100000 -0.100000 P R 0.012000\n\
ECHAR\n";
        let font = crate::font::parse_font(FONT);
        let mut layer = Layer::new(
            "text",
            etcharion_model::LayerKind::Silkscreen,
            etcharion_model::LayerSide::Top,
        );
        // Without the job font the model's own glyphs draw the letter.
        let plain = Layer::new(
            "plain",
            etcharion_model::LayerKind::Silkscreen,
            etcharion_model::LayerSide::Top,
        );
        let mut plain = plain;
        parse_features_with_font("UNITS=MM\nT 10.0 20.0 standard P 0 A\n", &mut plain, None);
        let stats = parse_features_with_font(
            "UNITS=MM\nT 10.0 20.0 standard P 0 A\n",
            &mut layer,
            Some(&font),
        );
        assert_eq!(stats.texts, 1);
        // The job font draws this letter as two strokes; the model's font as
        // more, so the two pictures differ and the job's one won.
        assert_eq!(layer.objects.len(), 2);
        assert_ne!(layer.objects.len(), plain.objects.len());
        // The stroke width comes from the file: 0.012 of a 1 mm cell.
        assert_eq!(layer.objects[0].width, Nm::new(39_735));
    }

    #[test]
    fn a_text_feature_is_drawn_from_the_stroke_font() {
        let mut layer = Layer::new(
            "text",
            etcharion_model::LayerKind::Silkscreen,
            etcharion_model::LayerSide::Top,
        );
        let text = "UNITS=MM\nT 10.0 20.0 standard_1_0 P 0 R12\n";
        let stats = parse_features_with_font(text, &mut layer, None);
        assert_eq!(stats.texts, 1);
        assert!(stats.skipped == 0);
        // Three characters, drawn as several strokes each.
        assert!(layer.objects.len() > 6, "{} strokes", layer.objects.len());
        let first = layer.object_points(&layer.objects[0]);
        // The text starts at the point the record names.
        assert!(first[0].x.get() >= 10_000_000 && first[0].y.get() >= 19_000_000);
    }

    #[test]
    fn a_symbol_index_at_the_u32_limit_is_skipped_not_a_panic() {
        // The D-code is the file's symbol index plus ten; `u32::MAX + 10`
        // aborted a debug build. The feature is counted as skipped instead.
        let mut layer = Layer::new(
            "pads",
            etcharion_model::LayerKind::Copper,
            etcharion_model::LayerSide::Top,
        );
        let text = "UNITS=MM\n$4294967295 r100\nP 0 0 4294967295 P 0 0\n";
        let stats = parse_features_with_font(text, &mut layer, None);
        assert_eq!(stats.pads, 0);
        assert_eq!(stats.skipped, 1);
        assert!(layer.objects.is_empty());
    }

    #[test]
    fn an_arc_at_the_coordinate_limits_does_not_panic() {
        // The sampler subtracts the centre from the ends; a job that puts them
        // at opposite `i64` limits must produce a polyline, not an abort.
        let mut layer = Layer::new(
            "arcs",
            etcharion_model::LayerKind::Copper,
            etcharion_model::LayerSide::Top,
        );
        let text = "UNITS=MM\n$1 r100\nA 1e300 0 0 1e300 -1e300 0 1 P 0\n";
        let stats = parse_features_with_font(text, &mut layer, None);
        assert_eq!(stats.arcs, 1);
        assert!(!layer.objects.is_empty());
    }

    #[test]
    fn a_polygon_symbol_count_above_the_limit_is_unknown() {
        // A symbol is optional, so an absurd count makes it unknown rather
        // than a ring of four billion points when the pad is drawn.
        assert!(crate::symbols::parse_symbol("p1000x1e30x0").is_none());
        assert!(crate::symbols::parse_symbol("p1000x4294967295x0").is_none());
        assert!(crate::symbols::parse_symbol("p1000x6x0").is_some());
    }

    #[test]
    fn a_symbol_with_a_negative_size_is_unknown() {
        // A negative pad side is not a shape this reader can draw, and drawing
        // it would put a negative diameter into the layer. The symbol is
        // refused, so the pad is counted as unknown like any foreign family.
        for symbol in ["r-100", "rect-100x200", "e100x-200", "rect100x200xr-5"] {
            assert!(
                crate::symbols::parse_symbol(symbol).is_none(),
                "{symbol} was accepted"
            );
        }
        let mut layer = Layer::new(
            "pads",
            etcharion_model::LayerKind::Copper,
            etcharion_model::LayerSide::Top,
        );
        let text = "UNITS=MM\n$1 r-100\nP 0 0 1 P 0 0\n";
        let stats = parse_features_with_font(text, &mut layer, None);
        assert_eq!(stats.pads, 0);
        assert_eq!(stats.unknown, 1);
        assert!(layer.objects.is_empty());
    }
    #[test]
    fn an_arc_feature_becomes_a_stroked_arc() {
        let mut layer = Layer::new(
            "arcs",
            etcharion_model::LayerKind::Copper,
            etcharion_model::LayerSide::Top,
        );
        let text = "UNITS=MM\n$3 r254.0\nA 1.0 0.0 0.0 1.0 0.0 0.0 3 P 0\n";
        let stats = parse_features_with_font(text, &mut layer, None);
        assert_eq!(stats.arcs, 1);
        let object = &layer.objects[0];
        assert_eq!(object.kind, ObjectKind::Arc);
        assert!(layer.object_points(object).len() > 4);
    }
}
