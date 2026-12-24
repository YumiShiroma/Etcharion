//! Paste stencil generation.
//!
//! A paste layer is not artwork a designer draws: it is derived from the copper
//! pads, grown by an expansion, and then judged by how well paste releases from
//! the stencil aperture. This module does the derivation and the two release
//! metrics that decide whether a pad can be printed at all.

use etcharion_model::{ApertureShape, Board, Layer, LayerKind, LayerSide, Nm, ObjectKind, Point};
use std::collections::BTreeMap;
use thiserror::Error;

/// Area ratio below which paste release becomes unreliable.
pub const MIN_AREA_RATIO: f64 = 0.66;
/// Aspect ratio below which paste release becomes unreliable.
pub const MIN_ASPECT_RATIO: f64 = 1.5;

/// One pad whose opening is below a release threshold.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StencilIssue {
    /// Which side the pad is on.
    pub side: LayerSide,
    /// Pad position, in nanometres.
    pub point: Point,
    /// Area ratio of the opening.
    pub area_ratio: f64,
    /// Aspect ratio of the opening.
    pub aspect_ratio: f64,
}

/// What a stencil build produced.
#[derive(Clone, Debug, PartialEq)]
pub struct StencilSummary {
    /// Paste pads created.
    pub pads: usize,
    /// Layers written.
    pub layers: usize,
    /// Smallest area ratio found.
    pub min_area_ratio: f64,
    /// Pads below the area-ratio threshold.
    pub below_area: usize,
    /// Pads below the aspect-ratio threshold.
    pub below_aspect: usize,
    /// The pads behind the two counts.
    pub issues: Vec<StencilIssue>,
}

/// A stencil failure.
#[derive(Debug, Error, PartialEq, Eq)]
pub enum StencilError {
    /// The board has no copper to derive paste from.
    #[error("the board has no copper pads")]
    NoCopper,
    /// Expansion or thickness is not positive.
    #[error("expansion and thickness must be positive")]
    InvalidParameters,
}

/// Builds paste layers from the copper pads on both sides.
///
/// Existing paste layers are replaced, so running it twice does not stack pads.
///
/// # Errors
///
/// Returns [`StencilError`] when there is no copper or the parameters are
/// degenerate.
pub fn generate_paste(
    board: &mut Board,
    expansion_nm: i64,
    thickness_nm: i64,
) -> Result<StencilSummary, StencilError> {
    generate_paste_with(board, expansion_nm, thickness_nm, &BTreeMap::new())
}

/// Builds paste layers with per-aperture expansion overrides.
///
/// The key is the copper layer index and the aperture code on it; a pad with a
/// listed key uses that expansion instead of the global one. Layer indices are
/// taken before the paste layers are replaced, so the caller can collect them
/// from the same board it is about to modify.
///
/// # Errors
///
/// Returns [`StencilError`] when there is no copper or the thickness is not
/// positive.
pub fn generate_paste_with(
    board: &mut Board,
    expansion_nm: i64,
    thickness_nm: i64,
    overrides: &BTreeMap<(usize, u32), i64>,
) -> Result<StencilSummary, StencilError> {
    // A negative expansion shrinks the opening, which is normal for fine pitch.
    if thickness_nm <= 0 {
        return Err(StencilError::InvalidParameters);
    }

    // Copper layers by side, in the order the board lists them.
    let sources = board
        .layers
        .iter()
        .enumerate()
        .filter(|(_, layer)| layer.kind() == LayerKind::Copper)
        .filter(|(_, layer)| matches!(layer.side, LayerSide::Top | LayerSide::Bottom))
        .map(|(index, layer)| (index, layer.side))
        .collect::<Vec<_>>();

    if sources.is_empty() {
        return Err(StencilError::NoCopper);
    }

    let mut summary = StencilSummary {
        pads: 0,
        layers: 0,
        min_area_ratio: f64::INFINITY,
        below_area: 0,
        below_aspect: 0,
        issues: Vec::new(),
    };
    let mut built = Vec::new();

    for (source_index, side) in sources {
        let source = &board.layers[source_index];
        let mut layer = Layer::new(
            match side {
                LayerSide::Top => "F.Paste",
                _ => "B.Paste",
            },
            LayerKind::Paste,
            side,
        );

        for object in &source.objects {
            if object.kind != ObjectKind::Flash {
                continue;
            }
            let Some(point) = source.object_points(object).first().copied() else {
                continue;
            };
            let Some(aperture) = source.apertures.get(&object.aperture) else {
                continue;
            };
            let expansion = overrides
                .get(&(source_index, object.aperture))
                .copied()
                .unwrap_or(expansion_nm);
            let Some(shape) = grow(&aperture.shape, expansion) else {
                continue;
            };

            let (width, height) = dimensions(&shape);
            let area_ratio = area_ratio(width, height, thickness_nm);
            let aspect_ratio = aspect_ratio(width.min(height), thickness_nm);
            summary.min_area_ratio = summary.min_area_ratio.min(area_ratio);
            if area_ratio < MIN_AREA_RATIO {
                summary.below_area += 1;
            }
            if aspect_ratio < MIN_ASPECT_RATIO {
                summary.below_aspect += 1;
            }
            if area_ratio < MIN_AREA_RATIO || aspect_ratio < MIN_ASPECT_RATIO {
                summary.issues.push(StencilIssue {
                    side,
                    point,
                    area_ratio,
                    aspect_ratio,
                });
            }

            // Identical pads share a D-code, so a later "all with aperture"
            // edit reaches every similar opening instead of one.
            let existing = layer
                .apertures
                .iter()
                .find_map(|(code, aperture)| (aperture.shape == shape).then_some(*code));
            let code = if let Some(code) = existing {
                code
            } else {
                layer.alloc_aperture(shape)
            };
            layer.add_object_with_polarity(ObjectKind::Flash, code, Nm::ZERO, &[point], &[], false);
            summary.pads += 1;
        }

        if !layer.is_empty() {
            summary.layers += 1;
            built.push(layer);
        }
    }

    board
        .layers
        .retain(|layer| layer.kind() != LayerKind::Paste);
    for layer in built {
        board.push(layer);
    }

    if summary.min_area_ratio.is_infinite() {
        summary.min_area_ratio = 0.0;
    }

    Ok(summary)
}

/// Measures the paste layers already on a board against the release thresholds.
///
/// The build summary is not stored in the project, so a reopened document
/// derives the same numbers — pad count, layers, minimum area ratio, below
/// counts and issue points — from its paste flashes and the stencil thickness
/// in force. Returns `None` when the board has no paste layer or the thickness
/// is not positive.
#[must_use]
pub fn summarize_paste(board: &Board, thickness_nm: i64) -> Option<StencilSummary> {
    if thickness_nm <= 0 {
        return None;
    }
    let mut found_layer = false;
    let mut summary = StencilSummary {
        pads: 0,
        layers: 0,
        min_area_ratio: f64::INFINITY,
        below_area: 0,
        below_aspect: 0,
        issues: Vec::new(),
    };
    for layer in board.layers.iter().filter(|layer| {
        layer.kind() == LayerKind::Paste && matches!(layer.side, LayerSide::Top | LayerSide::Bottom)
    }) {
        found_layer = true;
        let mut pads_on_layer = 0;
        for object in &layer.objects {
            if object.kind != ObjectKind::Flash {
                continue;
            }
            let Some(point) = layer.object_points(object).first().copied() else {
                continue;
            };
            let Some(aperture) = layer.apertures.get(&object.aperture) else {
                continue;
            };
            let (width, height) = dimensions(&aperture.shape);
            let area = area_ratio(width, height, thickness_nm);
            let aspect = aspect_ratio(width.min(height), thickness_nm);
            summary.min_area_ratio = summary.min_area_ratio.min(area);
            if area < MIN_AREA_RATIO {
                summary.below_area += 1;
            }
            if aspect < MIN_ASPECT_RATIO {
                summary.below_aspect += 1;
            }
            if area < MIN_AREA_RATIO || aspect < MIN_ASPECT_RATIO {
                summary.issues.push(StencilIssue {
                    side: layer.side,
                    point,
                    area_ratio: area,
                    aspect_ratio: aspect,
                });
            }
            pads_on_layer += 1;
            summary.pads += 1;
        }
        if pads_on_layer > 0 {
            summary.layers += 1;
        }
    }
    if !found_layer {
        return None;
    }
    if summary.min_area_ratio.is_infinite() {
        summary.min_area_ratio = 0.0;
    }
    Some(summary)
}

/// Grows a copper pad's shape into a paste opening.
fn grow(shape: &ApertureShape, expansion: i64) -> Option<ApertureShape> {
    crate::growth::grow(shape, expansion).map(plain_opening)
}

/// A paste opening is a plain shape: rounding, mirroring and a corner size
/// describe the copper pad, not the hole in the stencil.
fn plain_opening(shape: ApertureShape) -> ApertureShape {
    match shape {
        ApertureShape::Rectangle {
            width,
            height,
            rotation,
            ..
        } => ApertureShape::Rectangle {
            width,
            height,
            rotation,
            corner: etcharion_model::CornerStyle::Square,
            mirror: etcharion_model::Mirror::None,
            corner_size: Nm::ZERO,
        },
        other => other,
    }
}

/// Bounding-box dimensions of an aperture, for the release metrics.
fn dimensions(shape: &ApertureShape) -> (i64, i64) {
    match shape {
        ApertureShape::Circle { diameter } | ApertureShape::Polygon { diameter, .. } => {
            (diameter.get(), diameter.get())
        }
        ApertureShape::Rectangle { width, height, .. }
        | ApertureShape::Obround { width, height, .. }
        | ApertureShape::RoundedRectangle { width, height, .. }
        | ApertureShape::HomePlate { width, height, .. }
        | ApertureShape::Donut { width, height, .. }
        | ApertureShape::DPack { width, height, .. } => (width.get(), height.get()),
        ApertureShape::Outline { points } => outline_dimensions(points),
        _ => (0, 0),
    }
}

/// Width and height of an outline opening, from its vertices.
fn outline_dimensions(points: &[Point]) -> (i64, i64) {
    let Some(first) = points.first() else {
        return (0, 0);
    };
    let mut min_x = first.x.get();
    let mut max_x = min_x;
    let mut min_y = first.y.get();
    let mut max_y = min_y;
    for point in points.iter().skip(1) {
        min_x = min_x.min(point.x.get());
        max_x = max_x.max(point.x.get());
        min_y = min_y.min(point.y.get());
        max_y = max_y.max(point.y.get());
    }
    (max_x - min_x, max_y - min_y)
}

/// Area of the opening over the area of the aperture walls.
#[must_use]
pub fn area_ratio(width_nm: i64, height_nm: i64, thickness_nm: i64) -> f64 {
    if width_nm <= 0 || height_nm <= 0 || thickness_nm <= 0 {
        return 0.0;
    }
    let width = Nm::new(width_nm).to_mm();
    let height = Nm::new(height_nm).to_mm();
    let thickness = Nm::new(thickness_nm).to_mm();
    (width * height) / (2.0 * thickness * (width + height))
}

/// Opening width over the stencil thickness.
///
/// The caller passes the opening's smaller side, which is the width IPC-7525
/// measures for the aspect ratio.
#[must_use]
pub fn aspect_ratio(width_nm: i64, thickness_nm: i64) -> f64 {
    if width_nm <= 0 || thickness_nm <= 0 {
        return 0.0;
    }
    (Nm::new(width_nm).to_mm()) / (Nm::new(thickness_nm).to_mm())
}

#[cfg(test)]
mod tests {
    use super::*;
    use etcharion_model::{Aperture, Point};

    fn board() -> Board {
        let mut layer = Layer::new("F.Cu", LayerKind::Copper, LayerSide::Top);
        layer.apertures.insert(
            10,
            Aperture {
                code: 10,
                shape: ApertureShape::Rectangle {
                    width: Nm::new(300_000),
                    height: Nm::new(300_000),
                    rotation: etcharion_model::Deg::ZERO,
                    corner: etcharion_model::CornerStyle::Square,
                    mirror: etcharion_model::Mirror::None,
                    corner_size: etcharion_model::Nm::ZERO,
                },
            },
        );
        layer.add_object(
            ObjectKind::Flash,
            10,
            Nm::ZERO,
            &[Point::new(Nm::new(1_000_000), Nm::new(1_000_000))],
            &[],
        );
        let mut board = Board::new();
        board.push(layer);
        board
    }

    #[test]
    fn paste_is_grown_by_the_expansion() {
        let mut board = board();
        let summary = generate_paste(&mut board, 50_000, 120_000).unwrap();
        assert_eq!(summary.pads, 1);

        let paste = board
            .layers
            .iter()
            .find(|layer| layer.kind() == LayerKind::Paste)
            .unwrap();
        let aperture = paste.apertures.values().next().unwrap();
        match aperture.shape {
            ApertureShape::Rectangle { width, height, .. } => {
                assert_eq!(width.get(), 400_000);
                assert_eq!(height.get(), 400_000);
            }
            ref other => panic!("expected a rectangle, got {other:?}"),
        }
    }

    #[test]
    fn a_rotated_pad_gets_a_rotated_opening() {
        let mut board = board();
        board.layers[0].apertures.get_mut(&10).unwrap().shape = ApertureShape::Rectangle {
            width: Nm::new(600_000),
            height: Nm::new(300_000),
            rotation: etcharion_model::Deg::new(90.0),
            corner: etcharion_model::CornerStyle::Square,
            mirror: etcharion_model::Mirror::None,
            corner_size: etcharion_model::Nm::ZERO,
        };
        generate_paste(&mut board, 50_000, 120_000).unwrap();
        let paste = board
            .layers
            .iter()
            .find(|layer| layer.kind() == LayerKind::Paste)
            .unwrap();
        let ApertureShape::Rectangle { rotation, .. } =
            &paste.apertures.values().next().unwrap().shape
        else {
            panic!("expected a rectangle");
        };
        assert!(
            (rotation.get() - 90.0).abs() < 1e-9,
            "the opening lost the pad's angle: {}",
            rotation.get()
        );
    }

    #[test]
    fn a_rotated_panel_keeps_its_openings_turned() {
        // The panel turns a pad's aperture; the stencil has to follow, or the
        // opening points the old way on the rotated array.
        let source = board();
        let spec = crate::PanelSpec {
            columns: 1,
            rows: 1,
            rotation_deg: 90.0,
            ..crate::PanelSpec::default()
        };
        let (mut panel, _) = crate::panelize(&source, &spec).unwrap();
        generate_paste(&mut panel, 50_000, 120_000).unwrap();
        let paste = panel
            .layers
            .iter()
            .find(|layer| layer.kind() == LayerKind::Paste)
            .expect("a paste layer");
        let ApertureShape::Rectangle { rotation, .. } =
            &paste.apertures.values().next().unwrap().shape
        else {
            panic!("expected a rectangle");
        };
        assert!(
            (rotation.get() - 90.0).abs() < 1e-9,
            "the panel's turn was lost: {}",
            rotation.get()
        );
    }

    #[test]
    fn an_aperture_can_override_the_global_expansion() {
        let mut board = board();
        let mut overrides = BTreeMap::new();
        overrides.insert((0, 10), 100_000);
        generate_paste_with(&mut board, 50_000, 120_000, &overrides).unwrap();
        let paste = board
            .layers
            .iter()
            .find(|layer| layer.kind() == LayerKind::Paste)
            .unwrap();
        let aperture = paste.apertures.values().next().unwrap();
        match aperture.shape {
            ApertureShape::Rectangle { width, height, .. } => {
                assert_eq!(width.get(), 500_000);
                assert_eq!(height.get(), 500_000);
            }
            ref other => panic!("expected a rectangle, got {other:?}"),
        }
    }

    #[test]
    fn a_small_pad_fails_the_area_ratio() {
        let mut board = board();
        // 0.2 mm opening on a 0.12 mm stencil: 0.42 area ratio.
        let summary = generate_paste(&mut board, -50_000, 120_000).unwrap();
        assert_eq!(summary.below_area, 1);
        assert_eq!(summary.issues.len(), 1);
        assert_eq!(summary.issues[0].side, LayerSide::Top);
        assert!((summary.min_area_ratio - 0.4166).abs() < 0.01);
    }

    #[test]
    fn running_twice_does_not_stack_layers() {
        let mut board = board();
        generate_paste(&mut board, 50_000, 120_000).unwrap();
        generate_paste(&mut board, 50_000, 120_000).unwrap();
        assert_eq!(
            board
                .layers
                .iter()
                .filter(|layer| layer.kind() == LayerKind::Paste)
                .count(),
            1
        );
    }

    #[test]
    fn identical_pads_share_one_paste_aperture() {
        let mut board = board();
        board.layers[0].add_object(
            ObjectKind::Flash,
            10,
            Nm::ZERO,
            &[Point::new(Nm::new(2_000_000), Nm::new(1_000_000))],
            &[],
        );
        let summary = generate_paste(&mut board, 50_000, 120_000).unwrap();
        assert_eq!(summary.pads, 2);
        let paste = board
            .layers
            .iter()
            .find(|layer| layer.kind() == LayerKind::Paste)
            .unwrap();
        assert_eq!(
            paste.apertures.len(),
            1,
            "identical pads should share a D-code"
        );
        assert_eq!(paste.objects.len(), 2);
    }

    #[test]
    fn the_smaller_side_sets_the_aspect_ratio() {
        let mut board = board();
        board.layers[0].apertures.get_mut(&10).unwrap().shape = ApertureShape::Rectangle {
            width: Nm::new(300_000),
            height: Nm::new(500_000),
            rotation: etcharion_model::Deg::ZERO,
            corner: etcharion_model::CornerStyle::Square,
            mirror: etcharion_model::Mirror::None,
            corner_size: Nm::ZERO,
        };
        let summary = generate_paste(&mut board, 0, 120_000).unwrap();
        assert_eq!(summary.below_aspect, 0);
        assert_eq!(summary.below_area, 0);
        assert!(summary.issues.is_empty());
        assert!((summary.min_area_ratio - 0.78125).abs() < 1e-6);
        assert!((aspect_ratio(300_000, 120_000) - 2.5).abs() < 1e-9);
    }

    #[test]
    fn a_narrow_opening_fails_the_aspect_ratio() {
        let mut board = board();
        board.layers[0].apertures.get_mut(&10).unwrap().shape = ApertureShape::Rectangle {
            width: Nm::new(900_000),
            height: Nm::new(150_000),
            rotation: etcharion_model::Deg::ZERO,
            corner: etcharion_model::CornerStyle::Square,
            mirror: etcharion_model::Mirror::None,
            corner_size: Nm::ZERO,
        };
        let summary = generate_paste(&mut board, 0, 120_000).unwrap();
        assert_eq!(summary.below_aspect, 1);
        assert!((summary.issues[0].aspect_ratio - 1.25).abs() < 1e-9);
    }

    #[test]
    fn an_outline_pad_keeps_its_opening_at_zero_expansion() {
        let mut board = board();
        let square = vec![
            Point::new(Nm::new(-500_000), Nm::new(-500_000)),
            Point::new(Nm::new(500_000), Nm::new(-500_000)),
            Point::new(Nm::new(500_000), Nm::new(500_000)),
            Point::new(Nm::new(-500_000), Nm::new(500_000)),
        ];
        board.layers[0].apertures.get_mut(&10).unwrap().shape = ApertureShape::Outline {
            points: square.clone(),
        };
        let summary = generate_paste(&mut board, 0, 120_000).unwrap();
        assert_eq!(summary.pads, 1);
        assert_eq!(summary.below_area, 0);
        assert_eq!(summary.below_aspect, 0);
        assert!(summary.issues.is_empty());
        let paste = board
            .layers
            .iter()
            .find(|layer| layer.kind() == LayerKind::Paste)
            .unwrap();
        match &paste.apertures.values().next().unwrap().shape {
            ApertureShape::Outline { points } => assert_eq!(points, &square),
            other => panic!("expected an outline, got {other:?}"),
        }
    }

    #[test]
    fn an_outline_pad_shrinks_with_a_negative_expansion() {
        let mut board = board();
        let square = vec![
            Point::new(Nm::new(-500_000), Nm::new(-500_000)),
            Point::new(Nm::new(500_000), Nm::new(-500_000)),
            Point::new(Nm::new(500_000), Nm::new(500_000)),
            Point::new(Nm::new(-500_000), Nm::new(500_000)),
        ];
        board.layers[0].apertures.get_mut(&10).unwrap().shape =
            ApertureShape::Outline { points: square };
        let summary = generate_paste(&mut board, -50_000, 120_000).unwrap();
        assert_eq!(summary.pads, 1);
        assert_eq!(summary.below_area, 0);
        assert_eq!(summary.below_aspect, 0);
        let paste = board
            .layers
            .iter()
            .find(|layer| layer.kind() == LayerKind::Paste)
            .unwrap();
        let shape = &paste.apertures.values().next().unwrap().shape;
        let (width, height) = dimensions(shape);
        assert!(
            (width - 900_000).abs() <= 1_000 && (height - 900_000).abs() <= 1_000,
            "the opening should erode to 0.9 mm, got {width} × {height}"
        );
    }

    #[test]
    fn an_opening_grows_on_every_shape_the_pads_use() {
        let size = Nm::new(1_000_000);
        let shapes = [
            ApertureShape::Outline {
                points: vec![
                    Point::new(Nm::new(-500_000), Nm::new(-500_000)),
                    Point::new(Nm::new(500_000), Nm::new(-500_000)),
                    Point::new(Nm::new(500_000), Nm::new(500_000)),
                    Point::new(Nm::new(-500_000), Nm::new(500_000)),
                ],
            },
            ApertureShape::Polygon {
                diameter: size,
                vertices: 6,
                rotation: etcharion_model::Deg::ZERO,
            },
            ApertureShape::HomePlate {
                width: size,
                height: size,
                cut: Nm::new(200_000),
                corner_radius: Nm::ZERO,
                rotation: etcharion_model::Deg::ZERO,
                variant: etcharion_model::HomePlateVariant::default(),
            },
            ApertureShape::Donut {
                width: size,
                height: size,
                thickness: Nm::new(200_000),
                rotation: etcharion_model::Deg::ZERO,
            },
            ApertureShape::DPack {
                width: Nm::new(400_000),
                height: Nm::new(400_000),
                gap_x: Nm::new(200_000),
                gap_y: Nm::new(200_000),
                columns: 2,
                rows: 2,
                corner: Nm::ZERO,
                rotation: etcharion_model::Deg::ZERO,
            },
        ];
        for shape in shapes {
            let grown = grow(&shape, 50_000).expect("the opening grows");
            assert_ne!(grown, shape, "{shape:?} comes out bigger");
            let (width, height) = dimensions(&grown);
            assert!(
                width > 0 && height > 0,
                "{grown:?} has a measurable opening"
            );
        }
        // A regular polygon grows by its edges: the corners move out further.
        let polygon = grow(
            &ApertureShape::Polygon {
                diameter: Nm::new(1_000_000),
                vertices: 6,
                rotation: etcharion_model::Deg::ZERO,
            },
            50_000,
        )
        .expect("grows");
        match polygon {
            ApertureShape::Polygon { diameter, .. } => {
                assert!(diameter.get() > 1_100_000, "the corners grew: {diameter:?}");
            }
            ref other => panic!("expected a polygon, got {other:?}"),
        }
    }

    #[test]
    fn a_generated_paste_can_be_measured_again_after_reopening() {
        let mut board = board();
        let generated = generate_paste(&mut board, -50_000, 120_000).unwrap();
        assert_eq!(generated.below_area, 1);
        let read = summarize_paste(&board, 120_000).expect("paste layers exist");
        assert_eq!(read, generated);
    }

    #[test]
    fn measuring_existing_paste_needs_paste_layers_and_a_thickness() {
        let copper = board();
        assert!(summarize_paste(&copper, 120_000).is_none());
        let mut pasted = board();
        generate_paste(&mut pasted, 50_000, 120_000).unwrap();
        assert!(summarize_paste(&pasted, 0).is_none());
    }

    #[test]
    fn degenerate_parameters_are_rejected() {
        let mut board = board();
        assert_eq!(
            generate_paste(&mut board, 10, 0),
            Err(StencilError::InvalidParameters)
        );
    }
}
