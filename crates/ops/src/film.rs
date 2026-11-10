//! Film compensation.
//!
//! Etching undercuts copper: the trace on the artwork is wider than the trace on
//! the board, so CAM grows copper by the undercut before the film is plotted.
//! The film itself is not the artwork either — it stretches with the weather and
//! with the plotter's optics — so the whole film is scaled about a datum, per
//! axis, by a few parts per million.
//!
//! The growth is derived from the stackup: copper thickness divided by the etch
//! factor, plus the plating the outer layers receive. That is the number the
//! published tables use, and it is a starting value, not the fabricator's own
//! calibration.
//!
//! What this pass cannot do is reported, not hidden: a region with holes is left
//! as drawn (the eroded hole is what the physics needs, and the kernel does not
//! erode yet), clear features are left alone, and every aperture shape the
//! growth does not know is counted by name.

use std::collections::BTreeMap;

mod aperture;

use etcharion_model::{Board, Layer, LayerKind, Nm, ObjectKind, ObjectSpec, Point};
use serde::{Deserialize, Serialize};
use thiserror::Error;

/// Copper thickness assumed when the stackup does not name it.
const DEFAULT_COPPER_NM: i64 = 35_000;

/// The widest scale the pass accepts, ten percent per axis.
const MAX_SCALE_PPM: i64 = 100_000;

/// Where the film scale pivots.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Datum {
    /// The artwork origin, which is the datum a photoplotter registers to.
    #[default]
    Origin,
    /// The centre of the board, which is where a laminate shrinks from.
    BoardCentre,
}

/// What a compensation pass should do.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FilmSpec {
    /// Copper thickness divided by the lateral undercut per side.
    pub etch_factor: f64,
    /// Plating added to the outer copper before the division.
    pub plating_nm: i64,
    /// Overrides the derived growth; `None` derives it from the stackup.
    pub per_side_nm: Option<i64>,
    /// Scale about the datum in parts per million, per axis.
    pub scale_x_ppm: i64,
    /// Scale about the datum in parts per million, per axis.
    pub scale_y_ppm: i64,
    /// Point the scale pivots around.
    pub datum: Datum,
}

impl Default for FilmSpec {
    /// The published starting values: etch factor 3, 8 µm of outer plating and
    /// no scale, because film shrink is measured per process, never guessed.
    fn default() -> Self {
        Self {
            etch_factor: 3.0,
            plating_nm: 8_000,
            per_side_nm: None,
            scale_x_ppm: 0,
            scale_y_ppm: 0,
            datum: Datum::Origin,
        }
    }
}

/// What a project remembers about its compensation.
///
/// The pass rewrites the geometry, so an archive cannot re-derive it: it records
/// the spec that was used and how much copper each layer already carries. A
/// second pass then shows the total instead of pretending the copper is
/// untouched.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct FilmNote {
    /// The spec of the last pass.
    pub spec: FilmSpec,
    /// Growth already applied, per copper layer name.
    pub applied: Vec<(String, i64)>,
}

impl FilmNote {
    /// Records a pass on top of whatever the board already carries.
    pub fn record(&mut self, spec: &FilmSpec, summary: &FilmSummary) {
        self.spec = spec.clone();
        for (name, growth) in &summary.per_side {
            match self.applied.iter_mut().find(|(layer, _)| layer == name) {
                Some((_, total)) => *total += growth,
                None => self.applied.push((name.clone(), *growth)),
            }
        }
    }

    /// The most compensated layer, for a badge.
    #[must_use]
    pub fn total(&self) -> i64 {
        self.applied
            .iter()
            .map(|(_, growth)| *growth)
            .max()
            .unwrap_or(0)
    }
}

/// What a compensation pass touched and what it could not.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct FilmSummary {
    /// Copper layers compensated.
    pub layers: usize,
    /// Objects whose geometry moved.
    pub objects: usize,
    /// Apertures grown.
    pub apertures: usize,
    /// Regions whose outline grew with the copper.
    pub regions_grown: usize,
    /// Regions left as drawn: they have holes, or the kernel refused them.
    pub regions_not_grown: usize,
    /// Clear features shrunk, as the etchant widens what they cut.
    pub clear_shrunk: usize,
    /// Clear features that closed up and were emptied.
    pub clear_removed: usize,
    /// Clear flashes left alone: their aperture is shared with dark objects.
    pub clear_kept: usize,
    /// Growth used per copper layer: name and nanometres per side.
    pub per_side: Vec<(String, i64)>,
    /// Apertures the growth does not know, by shape name.
    pub skipped: BTreeMap<String, usize>,
    /// Board bounds before and after, as x0, y0, x1, y1.
    pub bounds_before: Option<[i64; 4]>,
    /// Board bounds after the pass.
    pub bounds_after: Option<[i64; 4]>,
}

/// A compensation failure.
#[derive(Debug, Error, PartialEq, Eq)]
pub enum FilmError {
    /// Etch factor or scale outside what the pass accepts.
    #[error("etch factor must be positive and the scale within ten percent")]
    InvalidParameters,
}

/// Applies film compensation to the board.
///
/// The scale moves every layer, because every layer of a film stretches
/// together; the etch growth touches copper only, because that is the layer the
/// acid eats.
///
/// # Errors
///
/// Returns [`FilmError`] when the etch factor is not positive or the scale is
/// outside ten percent.
pub fn compensate(board: &mut Board, spec: &FilmSpec) -> Result<FilmSummary, FilmError> {
    if !(spec.etch_factor.is_finite() && spec.etch_factor > 0.0)
        || spec.scale_x_ppm.abs() > MAX_SCALE_PPM
        || spec.scale_y_ppm.abs() > MAX_SCALE_PPM
    {
        return Err(FilmError::InvalidParameters);
    }

    let mut summary = FilmSummary {
        bounds_before: bounds(board),
        ..FilmSummary::default()
    };

    scale_layers(board, spec, &mut summary);
    grow_copper(board, spec, &mut summary);

    summary.bounds_after = bounds(board);
    Ok(summary)
}

/// Scale for one axis, as a multiplier.
fn factor(ppm: i64) -> f64 {
    1.0 + ppm as f64 / 1_000_000.0
}

/// The point the scale pivots around.
fn pivot(board: &Board, datum: Datum) -> Point {
    match datum {
        Datum::Origin => Point::new(Nm::ZERO, Nm::ZERO),
        Datum::BoardCentre => board
            .bounds()
            .map_or_else(|| Point::new(Nm::ZERO, Nm::ZERO), |bounds| bounds.centre()),
    }
}

fn bounds(board: &Board) -> Option<[i64; 4]> {
    board.bounds().map(|bounds| {
        [
            bounds.min().x.get(),
            bounds.min().y.get(),
            bounds.max().x.get(),
            bounds.max().y.get(),
        ]
    })
}

/// Moves every layer, so the drill data stays registered to the film.
fn scale_layers(board: &mut Board, spec: &FilmSpec, summary: &mut FilmSummary) {
    if spec.scale_x_ppm == 0 && spec.scale_y_ppm == 0 {
        return;
    }
    let pivot = pivot(board, spec.datum);
    let (scale_x, scale_y) = (factor(spec.scale_x_ppm), factor(spec.scale_y_ppm));
    for layer in &mut board.layers {
        let count = layer.objects.len();
        for index in 0..count {
            let object = layer.objects[index];
            if object.len == 0 {
                continue;
            }
            let points = layer
                .object_points(&object)
                .iter()
                .map(|point| scaled(*point, scale_x, scale_y, pivot))
                .collect::<Vec<_>>();
            let holes = layer
                .object_holes(&object)
                .map(|ring| {
                    ring.iter()
                        .map(|point| scaled(*point, scale_x, scale_y, pivot))
                        .collect::<Vec<_>>()
                })
                .collect::<Vec<_>>();
            let hole_slices = holes.iter().map(Vec::as_slice).collect::<Vec<_>>();
            layer.replace_object(
                index,
                ObjectSpec {
                    kind: object.kind,
                    aperture: object.aperture,
                    width: object.width,
                    clear: object.clear,
                },
                &points,
                &hole_slices,
            );
            summary.objects += 1;
        }
    }
}

fn scaled(point: Point, scale_x: f64, scale_y: f64, pivot: Point) -> Point {
    let x = pivot.x.get() as f64 + (point.x.get() - pivot.x.get()) as f64 * scale_x;
    let y = pivot.y.get() as f64 + (point.y.get() - pivot.y.get()) as f64 * scale_y;
    Point::new(Nm::new(x.round() as i64), Nm::new(y.round() as i64))
}

/// Grows copper on every copper layer and records what it skipped.
fn grow_copper(board: &mut Board, spec: &FilmSpec, summary: &mut FilmSummary) {
    // The stackup is read before the layers are borrowed mutably.
    let thickness = (0..board.layers.len())
        .map(|index| board_thickness(board, index))
        .collect::<Vec<_>>();
    for (index, layer) in board.layers.iter_mut().enumerate() {
        if layer.kind() != LayerKind::Copper {
            continue;
        }
        let growth = per_side(thickness[index], layer, spec);
        summary.layers += 1;
        summary.per_side.push((layer.name.clone(), growth));
        if growth == 0 {
            continue;
        }
        // Clear features first: they read the aperture as it was drawn, and the
        // growth below widens every aperture on the layer — except the ones the
        // clear pass has just made, which are already at their final size.
        let clear_codes = shrink_clear(layer, growth, summary);
        grow_apertures(layer, growth, summary, &clear_codes);
        grow_dark(layer, growth, summary);
    }
}

/// Widens every aperture on a copper layer by the growth.
///
/// `skip` holds the codes the clear pass created: a clear opening is already
/// drawn smaller by the growth, and growing it again would cancel that.
fn grow_apertures(layer: &mut Layer, growth: i64, summary: &mut FilmSummary, skip: &[u32]) {
    let codes = layer
        .apertures
        .keys()
        .copied()
        .filter(|code| !skip.contains(code))
        .collect::<Vec<_>>();
    for code in codes {
        let Some(aperture) = layer.apertures.get(&code).cloned() else {
            continue;
        };
        match aperture::grow(&aperture.shape, growth) {
            Some(shape) => {
                layer
                    .apertures
                    .insert(code, etcharion_model::Aperture { code, shape });
                summary.apertures += 1;
            }
            // The growth is never zero here, so a `None` is a shape it cannot
            // grow: reported by name rather than left silent.
            None => {
                *summary
                    .skipped
                    .entry(aperture::name(&aperture.shape).to_owned())
                    .or_default() += 1;
            }
        }
    }
}

/// Grows the copper the dark objects cover.
fn grow_dark(layer: &mut Layer, growth: i64, summary: &mut FilmSummary) {
    for index in 0..layer.objects.len() {
        let object = layer.objects[index];
        if object.len == 0 || object.clear {
            continue;
        }
        if object.kind == ObjectKind::Region {
            grow_region(layer, index, &object, growth, summary);
            continue;
        }
        let width = if matches!(object.kind, ObjectKind::Trace | ObjectKind::Arc) {
            Nm::new((object.width.get() + growth * 2).max(1))
        } else {
            object.width
        };
        let points = layer.object_points(&object).to_vec();
        let holes = layer
            .object_holes(&object)
            .map(<[Point]>::to_vec)
            .collect::<Vec<_>>();
        let hole_slices = holes.iter().map(Vec::as_slice).collect::<Vec<_>>();
        layer.replace_object(
            index,
            ObjectSpec {
                kind: object.kind,
                aperture: object.aperture,
                width,
                clear: object.clear,
            },
            &points,
            &hole_slices,
        );
        summary.objects += 1;
    }
}

/// Growth per copper layer that [`compensate`] would apply.
///
/// This is what a preview needs: the same formula, without touching the board.
#[must_use]
pub fn film_growth(board: &Board, spec: &FilmSpec) -> Vec<(String, i64)> {
    board
        .layers
        .iter()
        .enumerate()
        .filter(|(_, layer)| layer.kind() == LayerKind::Copper)
        .map(|(index, layer)| {
            (
                layer.name.clone(),
                per_side(board_thickness(board, index), layer, spec),
            )
        })
        .collect()
}

/// Grows one filled region by the copper growth, shrinking its holes.
///
/// A hole in copper is a place the etchant closes in on, so the plot draws it
/// smaller by the same growth; a hole narrower than twice the growth vanishes.
/// The kernel can produce more than one island when the outline touches itself;
/// the largest one is kept so the object stays a single ring.
fn grow_region(
    layer: &mut Layer,
    index: usize,
    object: &etcharion_model::GraphicObject,
    growth: i64,
    summary: &mut FilmSummary,
) {
    let points = layer.object_points(object).to_vec();
    let Some(mut island) = largest_island(etcharion_geom::grow(&points, Nm::new(growth))) else {
        summary.regions_not_grown += 1;
        return;
    };
    let mut holes = std::mem::take(&mut island.holes);
    for hole in layer.object_holes(object) {
        match etcharion_geom::shrink(hole, Nm::new(growth)) {
            // The hole survives: it is not copper, so it shrinks.
            Ok(compounds) => {
                if let Some(shrunk) = largest_island(Ok(compounds)) {
                    holes.push(shrunk.outer);
                }
            }
            // A kernel refusal leaves the hole as drawn rather than lost.
            Err(_) => holes.push(hole.to_vec()),
        }
    }
    let slices = holes.iter().map(Vec::as_slice).collect::<Vec<_>>();
    layer.replace_object(
        index,
        ObjectSpec {
            kind: object.kind,
            aperture: object.aperture,
            width: object.width,
            clear: object.clear,
        },
        &island.outer,
        &slices,
    );
    summary.regions_grown += 1;
}

/// Shrinks a clear feature by the growth: what it cuts grows after the etch.
fn shrink_clear(layer: &mut Layer, growth: i64, summary: &mut FilmSummary) -> Vec<u32> {
    let mut created = Vec::new();
    for index in 0..layer.objects.len() {
        let object = layer.objects[index];
        if object.len == 0 || !object.clear {
            continue;
        }
        if let Some(code) = shrink_one_clear(layer, index, &object, growth, summary) {
            created.push(code);
        }
    }
    created
}

/// Shrinks one clear feature by the growth: what it cuts grows after the etch.
fn shrink_one_clear(
    layer: &mut Layer,
    index: usize,
    object: &etcharion_model::GraphicObject,
    growth: i64,
    summary: &mut FilmSummary,
) -> Option<u32> {
    let spec = ObjectSpec {
        kind: object.kind,
        aperture: object.aperture,
        width: object.width,
        clear: object.clear,
    };
    match object.kind {
        ObjectKind::Trace | ObjectKind::Arc => {
            let width = object.width.get() - growth * 2;
            if width <= 0 {
                // A stroke thinner than the undercut leaves no slot at all.
                layer.replace_object(index, spec, &[], &[]);
                summary.clear_removed += 1;
                return None;
            }
            let points = layer.object_points(object).to_vec();
            let holes = layer
                .object_holes(object)
                .map(<[Point]>::to_vec)
                .collect::<Vec<_>>();
            let slices = holes.iter().map(Vec::as_slice).collect::<Vec<_>>();
            layer.replace_object(
                index,
                ObjectSpec {
                    width: Nm::new(width),
                    ..spec
                },
                &points,
                &slices,
            );
            summary.clear_shrunk += 1;
            None
        }
        ObjectKind::Region => {
            let points = layer.object_points(object).to_vec();
            match largest_island(etcharion_geom::shrink(&points, Nm::new(growth))) {
                Some(island) => {
                    let slices = island.holes.iter().map(Vec::as_slice).collect::<Vec<_>>();
                    layer.replace_object(index, spec, &island.outer, &slices);
                    summary.clear_shrunk += 1;
                    None
                }
                // The clearance closed up: nothing left to cut.
                None => {
                    layer.replace_object(index, spec, &[], &[]);
                    summary.clear_removed += 1;
                    None
                }
            }
        }
        // A clear flash is a hole cut by a pad-shaped aperture. The aperture is
        // shared with the dark objects on the layer, so the shrunk one gets a
        // code of its own and only this object moves to it.
        _ => match layer.apertures.get(&object.aperture) {
            Some(aperture) => match aperture::shrink(&aperture.shape, growth) {
                aperture::Shrunk::Shape(shape) => {
                    let code = layer
                        .apertures
                        .keys()
                        .max()
                        .copied()
                        .unwrap_or(0)
                        .saturating_add(1);
                    layer
                        .apertures
                        .insert(code, etcharion_model::Aperture { code, shape });
                    let points = layer.object_points(object).to_vec();
                    layer.replace_object(
                        index,
                        ObjectSpec {
                            aperture: code,
                            ..spec
                        },
                        &points,
                        &[],
                    );
                    summary.clear_shrunk += 1;
                    Some(code)
                }
                // The opening closed up: nothing is cut any more.
                aperture::Shrunk::Gone => {
                    layer.replace_object(index, spec, &[], &[]);
                    summary.clear_removed += 1;
                    None
                }
                aperture::Shrunk::Unsupported => {
                    summary.clear_kept += 1;
                    None
                }
            },
            None => {
                summary.clear_kept += 1;
                None
            }
        },
    }
}

/// The biggest compound of a kernel result, if there is one.
fn largest_island(
    result: Result<Vec<etcharion_geom::Compound>, etcharion_geom::GeomError>,
) -> Option<etcharion_geom::Compound> {
    let mut compounds = result.ok()?;
    compounds.sort_by_key(|compound| std::cmp::Reverse(etcharion_geom::area(&compound.outer)));
    compounds.into_iter().next()
}

/// Copper thickness of one layer, from the stackup when it is named there.
fn board_thickness(board: &Board, index: usize) -> i64 {
    board
        .stackup
        .layers
        .iter()
        .find(|row| row.layer_index == Some(index))
        .map_or(DEFAULT_COPPER_NM, |row| row.thickness_nm)
}

/// Nanometres of growth per side for one copper layer.
fn per_side(thickness_nm: i64, layer: &Layer, spec: &FilmSpec) -> i64 {
    if let Some(override_nm) = spec.per_side_nm {
        return override_nm;
    }
    let outer = layer.side != etcharion_model::LayerSide::Inner;
    let total = thickness_nm + if outer { spec.plating_nm } else { 0 };
    (total as f64 / spec.etch_factor).round() as i64
}

#[cfg(test)]
mod tests {
    use super::*;
    use etcharion_model::{Aperture, ApertureShape, LayerSide, Stackup, StackupLayer};

    fn board_with(shape: ApertureShape) -> Board {
        let mut layer = Layer::new("F.Cu", LayerKind::Copper, LayerSide::Top);
        layer.apertures.insert(10, Aperture { code: 10, shape });
        layer.add_object(
            ObjectKind::Trace,
            10,
            Nm::new(200_000),
            &[
                Point::new(Nm::new(1_000_000), Nm::new(0)),
                Point::new(Nm::new(2_000_000), Nm::new(0)),
            ],
            &[],
        );
        let mut board = Board::new();
        board.push(layer);
        board
    }

    fn board() -> Board {
        board_with(ApertureShape::Circle {
            diameter: Nm::new(1_000_000),
        })
    }

    fn with_stackup(mut board: Board, thickness_nm: i64) -> Board {
        let mut stackup = Stackup::default();
        stackup
            .layers
            .push(StackupLayer::copper("F.Cu", 0, thickness_nm));
        board.stackup = stackup;
        board
    }

    #[test]
    fn the_growth_comes_from_the_stackup_and_the_plating() {
        // 35 µm of copper plus 8 µm of plating, over an etch factor of three,
        // is 14.3 µm per side — the published value for 1 oz outer copper.
        let mut board = with_stackup(board(), 35_000);
        let summary = compensate(&mut board, &FilmSpec::default()).expect("compensates");
        assert_eq!(summary.per_side, vec![("F.Cu".to_owned(), 14_333)]);
        assert_eq!(board.layers[0].objects[0].width.get(), 200_000 + 2 * 14_333);
        match board.layers[0].apertures[&10].shape {
            ApertureShape::Circle { diameter } => {
                assert_eq!(diameter.get(), 1_000_000 + 2 * 14_333);
            }
            ref other => panic!("expected a circle, got {other:?}"),
        }
    }

    #[test]
    fn an_outer_layer_is_plated_and_an_inner_one_is_not() {
        let mut inner = Layer::new("In1.Cu", LayerKind::Copper, LayerSide::Inner);
        inner.apertures.insert(
            10,
            Aperture {
                code: 10,
                shape: ApertureShape::Circle {
                    diameter: Nm::new(1_000_000),
                },
            },
        );
        inner.add_object(
            ObjectKind::Flash,
            10,
            Nm::ZERO,
            &[Point::new(Nm::new(0), Nm::new(0))],
            &[],
        );
        let mut board = with_stackup(board(), 35_000);
        board
            .stackup
            .layers
            .push(StackupLayer::copper("In1.Cu", 1, 17_500));
        board.push(inner);
        let summary = compensate(&mut board, &FilmSpec::default()).expect("compensates");
        let inner_growth = summary
            .per_side
            .iter()
            .find(|(name, _)| name == "In1.Cu")
            .map(|(_, growth)| *growth);
        // 17.5 µm without plating, over three.
        assert_eq!(inner_growth, Some(5_833));
    }

    #[test]
    fn an_explicit_growth_wins_over_the_stackup() {
        let mut board = with_stackup(board(), 35_000);
        let spec = FilmSpec {
            per_side_nm: Some(25_000),
            ..FilmSpec::default()
        };
        compensate(&mut board, &spec).expect("compensates");
        assert_eq!(board.layers[0].objects[0].width.get(), 250_000);
    }

    #[test]
    fn the_scale_is_per_axis_and_pivots_where_asked() {
        let mut board = board();
        board.layers[0].add_object(
            ObjectKind::Flash,
            10,
            Nm::ZERO,
            &[Point::new(Nm::new(0), Nm::new(10_000_000))],
            &[],
        );
        let spec = FilmSpec {
            per_side_nm: Some(0),
            scale_x_ppm: 100_000,
            scale_y_ppm: 0,
            ..FilmSpec::default()
        };
        compensate(&mut board, &spec).expect("compensates");
        let flash = board.layers[0].object_points(&board.layers[0].objects[1])[0];
        // Ten percent on x only: x moves, y stays.
        assert_eq!(flash.x.get(), 0);
        assert_eq!(flash.y.get(), 10_000_000);
        let trace_end = board.layers[0].object_points(&board.layers[0].objects[0])[1];
        assert_eq!(trace_end.x.get(), 2_200_000);
    }

    #[test]
    fn what_cannot_be_grown_is_reported_by_name() {
        let mut board = board_with(ApertureShape::Polygon {
            diameter: Nm::new(1_000_000),
            vertices: 6,
            rotation: etcharion_model::Deg::ZERO,
        });
        let summary = compensate(&mut board, &FilmSpec::default()).expect("compensates");
        assert_eq!(summary.skipped.get("polygon"), Some(&1));
        assert_eq!(summary.apertures, 0);
    }

    #[test]
    fn a_region_grows_with_the_copper() {
        let mut layer = Layer::new("F.Cu", LayerKind::Copper, LayerSide::Top);
        layer.add_object(
            ObjectKind::Region,
            0,
            Nm::ZERO,
            &[
                Point::new(Nm::new(0), Nm::new(0)),
                Point::new(Nm::new(1_000_000), Nm::new(0)),
                Point::new(Nm::new(1_000_000), Nm::new(1_000_000)),
                Point::new(Nm::new(0), Nm::new(1_000_000)),
            ],
            &[],
        );
        let mut board = Board::new();
        board.push(layer);
        // A quarter of a millimetre per side: the square becomes 1.5 mm square
        // with round corners, 2.196 mm² against the original 1 mm².
        let spec = FilmSpec {
            per_side_nm: Some(250_000),
            ..FilmSpec::default()
        };
        let summary = compensate(&mut board, &spec).expect("compensates");
        assert_eq!(summary.regions_grown, 1);
        assert_eq!(summary.regions_not_grown, 0);
        let points = board.layers[0].object_points(&board.layers[0].objects[0]);
        let area = etcharion_geom::area(points) as f64 / 1e12;
        assert!((area - 2.196).abs() < 0.02, "area is {area}");
    }

    #[test]
    fn a_region_hole_shrinks_as_the_copper_closes_in() {
        let mut layer = Layer::new("F.Cu", LayerKind::Copper, LayerSide::Top);
        // 400 µm across: the 100 µm growth leaves 200 µm.
        let hole = [
            Point::new(Nm::new(300_000), Nm::new(300_000)),
            Point::new(Nm::new(700_000), Nm::new(300_000)),
            Point::new(Nm::new(700_000), Nm::new(700_000)),
            Point::new(Nm::new(300_000), Nm::new(700_000)),
        ];
        layer.add_object(
            ObjectKind::Region,
            0,
            Nm::ZERO,
            &[
                Point::new(Nm::new(0), Nm::new(0)),
                Point::new(Nm::new(1_000_000), Nm::new(0)),
                Point::new(Nm::new(1_000_000), Nm::new(1_000_000)),
                Point::new(Nm::new(0), Nm::new(1_000_000)),
            ],
            &[&hole],
        );
        let mut board = Board::new();
        board.push(layer);
        let spec = FilmSpec {
            per_side_nm: Some(100_000),
            ..FilmSpec::default()
        };
        let summary = compensate(&mut board, &spec).expect("compensates");
        assert_eq!(summary.regions_grown, 1);
        let grown = &board.layers[0].objects[0];
        let holes = board.layers[0]
            .object_holes(grown)
            .map(<[Point]>::to_vec)
            .collect::<Vec<_>>();
        assert_eq!(holes.len(), 1, "the hole is still there");
        let area = etcharion_geom::area(&holes[0]) as f64 / 1e6;
        // A 200 µm square is 40 000 µm²; a miter keeps the corners sharp, so
        // the area lands within a few percent of that.
        assert!((40_000.0 - area).abs() < 2_000.0, "hole area is {area} µm²");
    }

    #[test]
    fn a_hole_narrower_than_the_growth_closes() {
        let mut layer = Layer::new("F.Cu", LayerKind::Copper, LayerSide::Top);
        let hole = [
            Point::new(Nm::new(490_000), Nm::new(490_000)),
            Point::new(Nm::new(510_000), Nm::new(490_000)),
            Point::new(Nm::new(510_000), Nm::new(510_000)),
            Point::new(Nm::new(490_000), Nm::new(510_000)),
        ];
        layer.add_object(
            ObjectKind::Region,
            0,
            Nm::ZERO,
            &[
                Point::new(Nm::new(0), Nm::new(0)),
                Point::new(Nm::new(1_000_000), Nm::new(0)),
                Point::new(Nm::new(1_000_000), Nm::new(1_000_000)),
                Point::new(Nm::new(0), Nm::new(1_000_000)),
            ],
            &[&hole],
        );
        let mut board = Board::new();
        board.push(layer);
        let spec = FilmSpec {
            per_side_nm: Some(100_000),
            ..FilmSpec::default()
        };
        compensate(&mut board, &spec).expect("compensates");
        let holes = board.layers[0]
            .object_holes(&board.layers[0].objects[0])
            .count();
        assert_eq!(holes, 0, "a 20 µm hole meets 100 µm of growth");
    }

    #[test]
    fn a_clear_flash_gets_its_own_smaller_aperture() {
        let mut layer = Layer::new("F.Cu", LayerKind::Copper, LayerSide::Top);
        layer.apertures.insert(
            10,
            etcharion_model::Aperture {
                code: 10,
                shape: ApertureShape::Circle {
                    diameter: Nm::new(1_000_000),
                },
            },
        );
        let at = Point::new(Nm::new(2_000_000), Nm::new(2_000_000));
        // One dark pad and one clear pad on the same D-code.
        layer.add_object(ObjectKind::Flash, 10, Nm::ZERO, &[at], &[]);
        layer.add_object_with_polarity(ObjectKind::Flash, 10, Nm::ZERO, &[at], &[], true);
        let mut board = Board::new();
        board.push(layer);
        let spec = FilmSpec {
            per_side_nm: Some(100_000),
            ..FilmSpec::default()
        };
        let summary = compensate(&mut board, &spec).expect("compensates");
        assert_eq!(summary.clear_shrunk, 1);

        let layer = &board.layers[0];
        eprintln!("DEBUG apertures {:?}", layer.apertures);
        eprintln!(
            "DEBUG objects {:?}",
            layer
                .objects
                .iter()
                .map(|o| (o.aperture, o.clear, o.len))
                .collect::<Vec<_>>()
        );
        let dark = &layer.objects[0];
        let clear = &layer.objects[1];
        assert_eq!(dark.aperture, 10, "the dark pad keeps its code");
        assert_ne!(clear.aperture, 10, "the clear one moved to its own");
        match layer.apertures[&dark.aperture].shape {
            ApertureShape::Circle { diameter } => assert_eq!(diameter.get(), 1_200_000),
            ref other => panic!("expected a circle, got {other:?}"),
        }
        match layer.apertures[&clear.aperture].shape {
            ApertureShape::Circle { diameter } => assert_eq!(diameter.get(), 800_000),
            ref other => panic!("expected a circle, got {other:?}"),
        }
    }

    #[test]
    fn a_clear_pad_smaller_than_the_growth_closes() {
        let mut layer = Layer::new("F.Cu", LayerKind::Copper, LayerSide::Top);
        layer.apertures.insert(
            10,
            etcharion_model::Aperture {
                code: 10,
                shape: ApertureShape::Circle {
                    diameter: Nm::new(100_000),
                },
            },
        );
        layer.add_object_with_polarity(
            ObjectKind::Flash,
            10,
            Nm::ZERO,
            &[Point::new(Nm::new(0), Nm::new(0))],
            &[],
            true,
        );
        let mut board = Board::new();
        board.push(layer);
        let spec = FilmSpec {
            per_side_nm: Some(100_000),
            ..FilmSpec::default()
        };
        let summary = compensate(&mut board, &spec).expect("compensates");
        assert_eq!(summary.clear_removed, 1);
        assert_eq!(board.layers[0].objects[0].len, 0, "nothing is cut");
    }

    #[test]
    fn a_note_adds_pass_onto_pass() {
        let note = FilmNote::default();
        assert_eq!(note.total(), 0);
        let mut note = FilmNote::default();
        let summary = FilmSummary {
            per_side: vec![("F.Cu".to_owned(), 14_333)],
            ..FilmSummary::default()
        };
        note.record(&FilmSpec::default(), &summary);
        assert_eq!(note.total(), 14_333);
        // A second pass stacks: the geometry already carries the first.
        note.record(&FilmSpec::default(), &summary);
        assert_eq!(note.total(), 28_666);
        assert_eq!(note.applied.len(), 1);
    }

    #[test]
    fn an_impossible_scale_is_rejected() {
        let mut board = board();
        let spec = FilmSpec {
            scale_x_ppm: 500_000,
            ..FilmSpec::default()
        };
        assert_eq!(
            compensate(&mut board, &spec),
            Err(FilmError::InvalidParameters)
        );
        let spec = FilmSpec {
            etch_factor: 0.0,
            ..FilmSpec::default()
        };
        assert_eq!(
            compensate(&mut board, &spec),
            Err(FilmError::InvalidParameters)
        );
    }
}
