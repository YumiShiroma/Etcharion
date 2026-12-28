//! Feature parsing for one ODB++ layer.
//!
//! `P` is a pad, `L` a line, and a surface is `S <polarity> <islands>` followed
//! by `OB`/`OS`/`OE` per outer island, `IB`/`IS`/`IE` for its inner boundaries,
//! and `SE` to close it. ODB++ has no single primitive for a copper pour, so
//! each outer island becomes one region and its inner boundaries become that
//! region's holes. Disjoint outer islands stay separate islands; only an inner
//! boundary is a hole.

use std::collections::{BTreeMap, BTreeSet};

use etcharion_model::{Aperture, ApertureShape, Layer, Nm, ObjectKind, Point};

use crate::{DEFAULT_UNITS, unit_scale};

/// How a job's exporter writes the angle of a `P` pad feature.
///
/// Exporters disagree on the record's zero and direction. The default matches
/// the Altium jobs checked against their Gerbers; KiCad negates the
/// counter-clockwise orientation.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub(crate) enum PadRotation {
    /// Altium: the angle is measured from the symbol's vertical axis, so the
    /// model's counter-clockwise rotation is `angle - 90°`.
    #[default]
    FromVertical,
    /// KiCad: the record carries the clockwise angle, so the model's
    /// counter-clockwise rotation is `-angle`, normalised to `[0, 360)`.
    KiCadClockwise,
}

impl PadRotation {
    /// Reads the exporter from the job's `misc/info`.
    ///
    /// `SAVE_APP` names the program that wrote the job and wins over
    /// `ODB_SOURCE`, which is the fallback when the writer left `SAVE_APP`
    /// out. Any other or absent source keeps the Altium convention.
    pub(crate) fn from_info(info: Option<&str>) -> Self {
        if exporter_is_kicad(info) {
            Self::KiCadClockwise
        } else {
            Self::FromVertical
        }
    }

    fn model_degrees(self, angle: f64) -> f64 {
        match self {
            Self::FromVertical => angle - 90.0,
            Self::KiCadClockwise => (-angle).rem_euclid(360.0),
        }
    }
}

fn exporter_is_kicad(info: Option<&str>) -> bool {
    let Some(info) = info else {
        return false;
    };
    let mut source = None;
    for line in info.lines() {
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        match key.trim() {
            "SAVE_APP" => return starts_with_kicad(value),
            "ODB_SOURCE" => source = Some(value),
            _ => {}
        }
    }
    source.is_some_and(starts_with_kicad)
}

fn starts_with_kicad(value: &str) -> bool {
    value
        .trim()
        .get(..5)
        .is_some_and(|prefix| prefix.eq_ignore_ascii_case("kicad"))
}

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
    read_features(text, layer, font, &BTreeMap::new(), PadRotation::default()).stats
}

/// Reads a features file and keeps the object each feature became.
pub(crate) fn read_features(
    text: &str,
    layer: &mut Layer,
    font: Option<&crate::font::Font>,
    user_symbols: &BTreeMap<String, ApertureShape>,
    pad_rotation: PadRotation,
) -> FeatureRead {
    let mut stats = FeatureStats::default();
    let mut features = Vec::new();
    let mut ordinal = 0u32;
    let mut symbols: BTreeMap<u32, Option<ApertureShape>> = BTreeMap::new();
    // Rotated variants of the file's symbols, by (symbol code, angle).
    let mut rotated: BTreeMap<(u32, i64), u32> = BTreeMap::new();
    // The file's own symbol codes, and the first free code for the rotated
    // copies and text strokes the reader derives itself.
    let reserved = reserved_symbol_codes(text);
    let mut next_synthetic = next_synthetic_code(&reserved);
    let mut scale = DEFAULT_UNITS;
    let mut surface = Surface::default();

    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if let Some(units) = line.strip_prefix("UNITS=") {
            scale = unit_scale(units);
            continue;
        }
        if line.starts_with('$') {
            define_symbol(line, user_symbols, &mut symbols, scale);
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
                pad_rotation,
                &reserved,
                &mut next_synthetic,
                layer,
                &mut stats,
            ),
            "L" => line_feature(&mut fields, scale, &symbols, layer, &mut stats),
            "A" => arc_feature(&mut fields, scale, &symbols, layer, &mut stats),
            "T" => {
                text_feature(
                    &mut fields,
                    scale,
                    font,
                    &reserved,
                    &mut next_synthetic,
                    layer,
                    &mut stats,
                );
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

    debug_stats(&stats);
    FeatureRead { stats, features }
}

/// The D-codes the file's own `$` symbols reserve.
fn reserved_symbol_codes(text: &str) -> BTreeSet<u32> {
    text.lines()
        .filter_map(|line| line.trim().strip_prefix('$'))
        .filter_map(|rest| rest.split_whitespace().next())
        .filter_map(|index| index.parse::<u32>().ok())
        .filter_map(|index| index.checked_add(10))
        .collect()
}

/// The first free code after every symbol the file reserves.
fn next_synthetic_code(reserved: &BTreeSet<u32>) -> u32 {
    reserved
        .iter()
        .next_back()
        .map_or(10, |last| last.saturating_add(1).max(10))
}

/// Reads one `$<index> <symbol>` line into the layer's symbol table.
fn define_symbol(
    line: &str,
    user_symbols: &BTreeMap<String, ApertureShape>,
    symbols: &mut BTreeMap<u32, Option<ApertureShape>>,
    scale: i64,
) {
    let Some(symbol) = line.strip_prefix('$') else {
        return;
    };
    let mut parts = symbol.splitn(2, char::is_whitespace);
    let index = parts.next().and_then(|index| index.parse::<u32>().ok());
    let rest = parts.next();
    // A symbol the job defines itself lives in `symbols/<name>/features`; the
    // record names it `uds_<name>`.
    let shape = rest.and_then(|text| user_symbol(text, user_symbols, scale));
    if shape.is_none()
        && std::env::var_os("ETCHARION_DEBUG_ODB").is_some()
        && let Some(text) = rest
    {
        eprintln!("odb symbol unknown: {text}");
    }
    if let Some(index) = index {
        symbols.insert(index, shape);
    }
}

fn debug_stats(stats: &FeatureStats) {
    if std::env::var_os("ETCHARION_DEBUG_ODB").is_some() {
        eprintln!(
            "odb: pads {} lines {} arcs {} surfaces {} unknown {} skipped {}",
            stats.pads, stats.lines, stats.arcs, stats.surfaces, stats.unknown, stats.skipped
        );
    }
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
                    for island in &mut islands {
                        if let Some((outer, holes)) =
                            crate::ring::split_fractured_ring(&island.outer)
                        {
                            island.outer = outer;
                            island.holes.extend(holes);
                        }
                    }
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

/// The first free normal D-code for an aperture the reader derives itself.
fn synthetic_code(reserved: &BTreeSet<u32>, layer: &Layer, next: &mut u32) -> Option<u32> {
    loop {
        let code = *next;
        *next = code.checked_add(1)?;
        if code >= 10 && !reserved.contains(&code) && !layer.apertures.contains_key(&code) {
            return Some(code);
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn pad<'a>(
    fields: &mut impl Iterator<Item = &'a str>,
    scale: i64,
    symbols: &BTreeMap<u32, Option<ApertureShape>>,
    rotated: &mut BTreeMap<(u32, i64), u32>,
    pad_rotation: PadRotation,
    reserved: &BTreeSet<u32>,
    next_synthetic: &mut u32,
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
    } else if let Some(rotated_shape) = with_rotation(shape, pad_rotation.model_degrees(angle)) {
        let Some(code) = synthetic_code(reserved, layer, next_synthetic) else {
            stats.skipped += 1;
            return None;
        };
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
    // `A xs ys xe ye xc yc sym polarity dcode cw`: the trailing word is
    // `Y` for a clockwise arc and `N` for counter-clockwise. A writer that
    // leaves it out keeps the historical counter-clockwise reading.
    let _dcode = fields.next();
    let clockwise = fields
        .next()
        .is_some_and(|flag| flag.eq_ignore_ascii_case("Y"));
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
    let points =
        etcharion_model::arc_geometry::sample(at(xc, yc), at(xs, ys), at(xe, ye), clockwise);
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
    reserved: &BTreeSet<u32>,
    next_synthetic: &mut u32,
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
    let Some(code) = synthetic_code(reserved, layer, next_synthetic) else {
        stats.skipped += 1;
        return;
    };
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
/// symbol wrote it rather than dropped. `degrees` is in the model's
/// counter-clockwise frame; [`PadRotation`] maps a job's record angle to it.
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

fn user_symbol(
    text: &str,
    user: &BTreeMap<String, ApertureShape>,
    scale: i64,
) -> Option<ApertureShape> {
    match text.starts_with("uds_") {
        true => user.get(text).cloned(),
        false => crate::symbols::parse_symbol(text, scale),
    }
}

#[cfg(test)]
#[path = "features_tests.rs"]
mod tests;
