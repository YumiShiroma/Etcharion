//! Fiducial collection for the paste stencil.
//!
//! A stencil is aligned to the board by marks flashed on a layer of their own.
//! The marks are collected from the pads that already carry the aperture the
//! stencil needs, so the collection copies the pad's shape and point instead of
//! deriving a new opening. The layer lives on the source board; a panel build
//! copies it like every other layer, and a pick made on the panel is mapped back
//! through the instance that contains it.

use etcharion_model::{ApertureShape, Board, Layer, LayerSide, LayerType, Nm, ObjectKind, Point};

use crate::edit::{Commit, History, LayerEdit};
use crate::panel::{PanelSpec, panel_aperture_to_source, panel_to_source};

/// The name of the layer the collection writes.
pub const FIDUCIAL_LAYER_NAME: &str = "Fiducials";

/// What a collection produced.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FiducialReport {
    /// Objects copied onto the fiducial layer.
    pub added: usize,
    /// Picks that named no flash, no aperture or no panel instance.
    pub skipped: usize,
}

/// The fiducial layer on the board, when it has one.
#[must_use]
pub fn fiducial_layer(board: &Board) -> Option<usize> {
    board
        .layers
        .iter()
        .position(|layer| layer.ty == LayerType::Fiducial)
}

/// The empty layer a stencil job collects into.
fn new_fiducial_layer() -> Layer {
    Layer::with_type(FIDUCIAL_LAYER_NAME, LayerType::Fiducial, LayerSide::None)
}

/// Creates the fiducial layer when the board has none and returns its index.
///
/// The creation is its own undo step, so a job that only asked for the layer
/// can take it back without touching the objects collected later.
pub fn ensure_fiducial_layer(board: &mut Board, history: &mut History) -> usize {
    if let Some(index) = fiducial_layer(board) {
        return index;
    }
    let index = board.layers.len();
    let layer = new_fiducial_layer();
    board.push(layer.clone());
    history.push(Commit::layers(
        "fiducial layer",
        vec![LayerEdit {
            index,
            before: None,
            after: Some(layer),
        }],
    ));
    index
}

/// The point and aperture a picked object copies, when it is a pad.
fn picked_flash(layer: &Layer, object_index: usize) -> Option<(Point, ApertureShape)> {
    let object = layer.objects.get(object_index)?;
    if object.kind != ObjectKind::Flash {
        return None;
    }
    let point = layer.object_points(object).first().copied()?;
    let aperture = layer.apertures.get(&object.aperture)?;
    Some((point, aperture.shape.clone()))
}

/// Copies `(point, shape)` pairs onto the fiducial layer as one undo step.
///
/// Identical shapes share one target D-code, exactly as the paste builder shares
/// one for identical pads.
fn add_fiducials(
    board: &mut Board,
    history: &mut History,
    items: &[(Point, ApertureShape)],
    skipped: usize,
) -> FiducialReport {
    let mut report = FiducialReport { added: 0, skipped };
    if items.is_empty() {
        return report;
    }
    let existing = fiducial_layer(board);
    let index = existing.unwrap_or(board.layers.len());
    let before = existing.map(|index| board.layers[index].clone());
    let mut layer = before.clone().unwrap_or_else(new_fiducial_layer);
    for (point, shape) in items {
        let code = layer
            .apertures
            .iter()
            .find_map(|(code, aperture)| (aperture.shape == *shape).then_some(*code));
        let code = code.unwrap_or_else(|| layer.alloc_aperture(shape.clone()));
        layer.add_object_with_polarity(
            ObjectKind::Flash,
            code,
            Nm::ZERO,
            std::slice::from_ref(point),
            &[],
            false,
        );
        report.added += 1;
    }
    if before.is_some() {
        board.layers[index] = layer.clone();
    } else {
        board.push(layer.clone());
    }
    history.push(Commit::layers(
        "collect fiducials",
        vec![LayerEdit {
            index,
            before,
            after: Some(layer),
        }],
    ));
    report
}

/// Copies the picked flashes of `board` onto its fiducial layer.
///
/// A pick that names no flash or whose pad has no aperture is counted as
/// skipped; it does not stop the rest of the set.
pub fn collect_fiducials(
    board: &mut Board,
    history: &mut History,
    picks: &[(usize, usize)],
) -> FiducialReport {
    let mut items = Vec::new();
    let mut skipped = 0;
    for &(layer_index, object_index) in picks {
        match board
            .layers
            .get(layer_index)
            .and_then(|layer| picked_flash(layer, object_index))
        {
            Some(item) => items.push(item),
            None => skipped += 1,
        }
    }
    add_fiducials(board, history, &items, skipped)
}

/// Copies flashes picked on a built panel onto the source board's layer.
///
/// The point is mapped through the instance that contains it; the aperture is
/// turned back to the source orientation. A pick outside every instance is
/// skipped instead of writing panel-space coordinates into the source layer.
pub fn collect_fiducials_from_panel(
    source: &mut Board,
    panel: &Board,
    spec: &PanelSpec,
    history: &mut History,
    picks: &[(usize, usize)],
) -> FiducialReport {
    let mut items = Vec::new();
    let mut skipped = 0;
    for &(layer_index, object_index) in picks {
        let Some((point, shape)) = panel
            .layers
            .get(layer_index)
            .and_then(|layer| picked_flash(layer, object_index))
        else {
            skipped += 1;
            continue;
        };
        let Some(point) = panel_to_source(source, spec, point) else {
            skipped += 1;
            continue;
        };
        let Some(shape) = panel_aperture_to_source(spec, &shape) else {
            skipped += 1;
            continue;
        };
        items.push((point, shape));
    }
    add_fiducials(source, history, &items, skipped)
}

#[cfg(test)]
mod tests {
    use super::*;
    use etcharion_model::{Aperture, CornerStyle, Deg, Mirror};

    fn rectangle(width: i64, height: i64) -> ApertureShape {
        ApertureShape::Rectangle {
            width: Nm::new(width),
            height: Nm::new(height),
            rotation: Deg::ZERO,
            corner: CornerStyle::Square,
            mirror: Mirror::None,
            corner_size: Nm::ZERO,
        }
    }

    fn pad_layer() -> Layer {
        let mut layer = Layer::new("F.Cu", etcharion_model::LayerKind::Copper, LayerSide::Top);
        layer.apertures.insert(
            10,
            Aperture {
                code: 10,
                shape: rectangle(600_000, 400_000),
            },
        );
        layer.add_object(
            ObjectKind::Flash,
            10,
            Nm::ZERO,
            &[Point::new(Nm::new(1_000_000), Nm::new(2_000_000))],
            &[],
        );
        layer.add_object(
            ObjectKind::Flash,
            10,
            Nm::ZERO,
            &[Point::new(Nm::new(5_000_000), Nm::new(2_000_000))],
            &[],
        );
        layer.add_object(
            ObjectKind::Trace,
            10,
            Nm::new(100_000),
            &[
                Point::new(Nm::ZERO, Nm::ZERO),
                Point::new(Nm::new(1_000_000), Nm::ZERO),
            ],
            &[],
        );
        layer
    }

    #[test]
    fn two_pads_with_one_aperture_share_the_target_and_keep_their_points() {
        let mut board = Board::new();
        board.push(pad_layer());
        let mut history = History::new(10);
        let original = board.layers[0]
            .object_points(&board.layers[0].objects[0])
            .to_vec();
        let report = collect_fiducials(&mut board, &mut history, &[(0, 0), (0, 1)]);
        assert_eq!(
            report,
            FiducialReport {
                added: 2,
                skipped: 0
            }
        );
        let index = fiducial_layer(&board).expect("the collection created the layer");
        let layer = &board.layers[index];
        assert_eq!(layer.ty, LayerType::Fiducial);
        assert_eq!(layer.apertures.len(), 1, "identical pads share one D-code");
        assert_eq!(layer.objects.len(), 2);
        assert_eq!(
            layer.object_points(&layer.objects[0]),
            original.as_slice(),
            "the first pad kept its point"
        );
        assert_eq!(
            layer.object_points(&layer.objects[1])[0],
            Point::new(Nm::new(5_000_000), Nm::new(2_000_000)),
            "the second pad kept its point"
        );
        assert_eq!(history.depth(), 1, "the set is one undo step");
        history.undo(&mut board).unwrap();
        assert!(fiducial_layer(&board).is_none(), "undo removed the layer");
    }

    #[test]
    fn a_non_flash_pick_is_refused_and_counted() {
        let mut board = Board::new();
        board.push(pad_layer());
        let mut history = History::new(10);
        let report = collect_fiducials(&mut board, &mut history, &[(0, 2)]);
        assert_eq!(
            report,
            FiducialReport {
                added: 0,
                skipped: 1
            }
        );
        assert!(fiducial_layer(&board).is_none(), "nothing created a layer");
        assert_eq!(history.depth(), 0, "a refused set writes no step");
    }

    #[test]
    fn a_pad_without_its_aperture_is_skipped() {
        let mut board = Board::new();
        let mut layer = pad_layer();
        layer.add_object(
            ObjectKind::Flash,
            99,
            Nm::ZERO,
            &[Point::new(Nm::new(9_000_000), Nm::new(9_000_000))],
            &[],
        );
        board.push(layer);
        let mut history = History::new(10);
        let report = collect_fiducials(&mut board, &mut history, &[(0, 3)]);
        assert_eq!(report.added, 0);
        assert_eq!(report.skipped, 1);
    }

    fn panel_board() -> (Board, PanelSpec) {
        let mut source = Board::new();
        source.push(pad_layer());
        let spec = PanelSpec {
            columns: 2,
            rows: 1,
            gap_mm: 3.0,
            rail_mm: 0.0,
            rails: crate::RailSides::None,
            fiducial_mm: 0.0,
            ..PanelSpec::default()
        };
        (source, spec)
    }

    #[test]
    fn a_point_on_each_instance_maps_to_the_same_source_point() {
        let (source, spec) = panel_board();
        let (panel, _) = crate::panelize(&source, &spec).unwrap();
        let index = panel
            .layers
            .iter()
            .position(|layer| layer.name == "F.Cu")
            .expect("the panel carries the source layer");
        let per = source.layers[0].objects.len();
        let first = panel.layers[index].object_points(&panel.layers[index].objects[0])[0];
        let second = panel.layers[index].object_points(&panel.layers[index].objects[per])[0];
        assert_ne!(first, second, "the two instances are at different points");
        assert_eq!(
            panel_to_source(&source, &spec, first),
            Some(Point::new(Nm::new(1_000_000), Nm::new(2_000_000)))
        );
        assert_eq!(
            panel_to_source(&source, &spec, second),
            Some(Point::new(Nm::new(1_000_000), Nm::new(2_000_000)))
        );
    }

    #[test]
    fn a_point_outside_every_instance_is_refused() {
        let (source, spec) = panel_board();
        let outside = Point::new(Nm::new(-10_000_000), Nm::new(-10_000_000));
        assert_eq!(panel_to_source(&source, &spec, outside), None);
    }

    #[test]
    fn collecting_from_the_panel_writes_the_source_point() {
        let (mut source, spec) = panel_board();
        let (panel, _) = crate::panelize(&source, &spec).unwrap();
        let layer = panel
            .layers
            .iter()
            .position(|layer| layer.name == "F.Cu")
            .expect("the panel carries the source layer");
        let per = source.layers[0].objects.len();
        let mut history = History::new(10);
        let report =
            collect_fiducials_from_panel(&mut source, &panel, &spec, &mut history, &[(layer, per)]);
        assert_eq!(report.added, 1);
        let index = fiducial_layer(&source).unwrap();
        assert_eq!(
            source.layers[index].object_points(&source.layers[index].objects[0])[0],
            Point::new(Nm::new(1_000_000), Nm::new(2_000_000))
        );
    }

    #[test]
    fn a_built_panel_carries_the_fiducial_layer_and_its_objects() {
        let mut source = Board::new();
        source.push(pad_layer());
        let mut history = History::new(10);
        collect_fiducials(&mut source, &mut history, &[(0, 0)]);
        let spec = PanelSpec {
            columns: 2,
            rows: 1,
            rail_mm: 0.0,
            rails: crate::RailSides::None,
            fiducial_mm: 0.0,
            ..PanelSpec::default()
        };
        let (panel, _) = crate::panelize(&source, &spec).unwrap();
        let index = fiducial_layer(&panel).expect("the panel inherited the layer");
        assert_eq!(panel.layers[index].ty, LayerType::Fiducial);
        assert_eq!(
            panel.layers[index].objects.len(),
            2,
            "one copy per instance"
        );
    }
}
