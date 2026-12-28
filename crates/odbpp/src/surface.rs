//! ODB++ surface features: islands, cutouts and pad surfaces.
//!
//! A surface is a filled polygon. Writers encode a copper pour with cutouts as
//! one contour whose slits repeat vertices, while a custom pad may be written
//! as a plain single contour carrying the `.pad_usage` attribute. The latter is
//! turned into an outline flash so it keeps the pad colour and identity; every
//! other island stays a region with its holes.

use std::collections::{BTreeMap, BTreeSet};

use etcharion_model::{Aperture, ApertureShape, Layer, Nm, ObjectKind, Point};

use crate::features::{FeatureStats, point, synthetic_code};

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
pub(crate) struct Surface {
    open: Option<(bool, Vec<Island>)>,
    /// A hole contour is being read: `IB` or `OB ... H`.
    inner: bool,
    /// Hole contours that are not yet attached to an island.
    holes: Vec<Vec<Point>>,
    /// The feature ordinal of the `S` record that opened the surface.
    ordinal: Option<u32>,
    /// Whether the `S` record carried the `.pad_usage` attribute.
    pad: bool,
}

impl Surface {
    /// Handles a surface keyword; returns false when the line is not one.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn consume<'a>(
        &mut self,
        kind: &str,
        fields: &mut impl Iterator<Item = &'a str>,
        layer: &mut Layer,
        stats: &mut FeatureStats,
        scale: i64,
        ordinal: u32,
        features: &mut Vec<(u32, usize)>,
        pad_surface: bool,
        reserved: &BTreeSet<u32>,
        next_synthetic: &mut u32,
    ) -> bool {
        match kind {
            "S" => {
                let polarity = fields.next().unwrap_or("P");
                self.open = Some((polarity == "N", Vec::new()));
                self.inner = false;
                self.holes.clear();
                self.ordinal = Some(ordinal);
                self.pad = pad_surface;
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
                self.finish(layer, stats, features, reserved, next_synthetic);
                true
            }
            _ => false,
        }
    }

    /// Splits, attaches and closes the islands of the surface being read.
    fn finish(
        &mut self,
        layer: &mut Layer,
        stats: &mut FeatureStats,
        features: &mut Vec<(u32, usize)>,
        reserved: &BTreeSet<u32>,
        next_synthetic: &mut u32,
    ) {
        if let Some((clear, mut islands)) = self.open.take()
            && let Some(ordinal) = self.ordinal.take()
        {
            for island in &mut islands {
                if let Some((outer, holes)) =
                    etcharion_model::geometry::split_fractured_ring(&island.outer)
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
            let pad = std::mem::take(&mut self.pad);
            for object in close(clear, pad, islands, layer, stats, reserved, next_synthetic) {
                features.push((ordinal, object));
            }
        }
    }
}

/// Reads one `@<index> <name>` feature attribute definition.
pub(crate) fn read_attribute(line: &str, names: &mut BTreeMap<u32, String>) {
    let Some(rest) = line.strip_prefix('@') else {
        return;
    };
    let mut parts = rest.split_whitespace();
    if let (Some(index), Some(name)) = (parts.next(), parts.next())
        && let Ok(index) = index.parse::<u32>()
    {
        names.insert(index, name.to_owned());
    }
}

/// Whether a `S` record's trailing attributes mark the surface as a pad.
///
/// ODB++ names its feature attributes in `@<index> <name>` lines; a `S` line
/// ending in `;<index>=<value>,...` carries those attributes. KiCad writes
/// custom outline pads as surfaces with `.pad_usage` (and `.smd`) instead of
/// `P` records, so the attribute is what separates a pad from a pour.
pub(crate) fn is_pad_surface(line: &str, names: &BTreeMap<u32, String>) -> bool {
    let Some((_, suffix)) = line.split_once(';') else {
        return false;
    };
    suffix.split(',').any(|assignment| {
        assignment
            .split('=')
            .next()
            .unwrap_or("")
            .trim()
            .parse::<u32>()
            .ok()
            .and_then(|index| names.get(&index))
            .is_some_and(|name| name.trim().eq_ignore_ascii_case(".pad_usage"))
    })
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

/// Turns each outer island into a flash for a pad surface or a region.
fn close(
    clear: bool,
    pad: bool,
    islands: Vec<Island>,
    layer: &mut Layer,
    stats: &mut FeatureStats,
    reserved: &BTreeSet<u32>,
    next_synthetic: &mut u32,
) -> Vec<usize> {
    let mut objects = Vec::new();
    let mut flashed = 0usize;
    let mut regions = 0usize;
    for island in islands {
        if island.outer.len() < 3 {
            continue;
        }
        if pad
            && island.holes.is_empty()
            && let Some(index) = outline_pad(clear, &island.outer, layer, reserved, next_synthetic)
        {
            objects.push(index);
            flashed += 1;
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
        regions += 1;
    }
    stats.pads += flashed;
    if regions > 0 {
        stats.surfaces += 1;
    }
    if objects.is_empty() {
        stats.skipped += 1;
    }
    objects
}

/// Whether two outline apertures are the same contour up to translation.
///
/// Pads of one footprint are written at different places; their relative
/// points can differ by the nanometre lost when the flash centre is rounded.
/// Sharing one aperture keeps identical pads on one D-code, as the Gerber
/// flash does.
fn same_outline(left: &[Point], right: &[Point]) -> bool {
    if left.len() != right.len() {
        return false;
    }
    let canonical = |points: &[Point]| {
        let min_x = points.iter().map(|point| point.x.get()).min().unwrap_or(0);
        let min_y = points.iter().map(|point| point.y.get()).min().unwrap_or(0);
        points
            .iter()
            .map(|point| (point.x.get() - min_x, point.y.get() - min_y))
            .collect::<Vec<_>>()
    };
    let left = canonical(left);
    let right = canonical(right);
    left.iter()
        .zip(&right)
        .all(|(a, b)| (a.0 - b.0).abs() <= 2 && (a.1 - b.1).abs() <= 2)
}

/// Creates an outline flash for one pad surface's contour.
fn outline_pad(
    clear: bool,
    outer: &[Point],
    layer: &mut Layer,
    reserved: &BTreeSet<u32>,
    next_synthetic: &mut u32,
) -> Option<usize> {
    let mut ring: Vec<Point> = Vec::with_capacity(outer.len());
    for &point in outer {
        if ring.last() != Some(&point) {
            ring.push(point);
        }
    }
    if ring.len() > 1 && ring.first() == ring.last() {
        ring.pop();
    }
    if ring.len() < 3 {
        return None;
    }
    let mut min_x = ring[0].x.get();
    let mut max_x = min_x;
    let mut min_y = ring[0].y.get();
    let mut max_y = min_y;
    for point in &ring {
        min_x = min_x.min(point.x.get());
        max_x = max_x.max(point.x.get());
        min_y = min_y.min(point.y.get());
        max_y = max_y.max(point.y.get());
    }
    let centre = Point::new(
        Nm::new(min_x + (max_x - min_x) / 2),
        Nm::new(min_y + (max_y - min_y) / 2),
    );
    let points: Vec<Point> = ring
        .iter()
        .map(|point| {
            Point::new(
                Nm::new(point.x.get() - centre.x.get()),
                Nm::new(point.y.get() - centre.y.get()),
            )
        })
        .collect();
    let code = layer
        .apertures
        .values()
        .find_map(|aperture| match &aperture.shape {
            ApertureShape::Outline { points: known } if same_outline(known, &points) => {
                Some(aperture.code)
            }
            _ => None,
        })
        .or_else(|| synthetic_code(reserved, layer, next_synthetic))?;
    layer.apertures.entry(code).or_insert_with(|| Aperture {
        code,
        shape: ApertureShape::Outline { points },
    });
    let index = layer.objects.len();
    layer.add_object_with_polarity(ObjectKind::Flash, code, Nm::ZERO, &[centre], &[], clear);
    Some(index)
}
