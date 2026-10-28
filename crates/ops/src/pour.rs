//! Copper pours: a layer unioned into regions.
//!
//! The pour replaces a layer's geometry with one region per resulting compound,
//! holes included. It is one undo step: the old objects are blanked and the new
//! regions are appended, and the history knows how to reverse both halves.

use etcharion_geom::boolean::{self, Compound};
use etcharion_model::{Board, Nm, ObjectKind};
use thiserror::Error;

use crate::edit::{Added, Commit, EditError, History, Snapshot};
use crate::shapes::object_rings;

/// What a pour produced.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PourSummary {
    /// Objects that contributed geometry.
    pub sources: usize,
    /// Resulting compounds.
    pub compounds: usize,
    /// Holes inside them.
    pub holes: usize,
    /// Objects the layer holds afterwards.
    pub regions: usize,
}

/// Unions every region and flash on a layer and replaces the layer with the
/// result.
///
/// # Errors
///
/// Returns [`EditError::NoLayer`] for a missing layer, or [`PourError`] when the
/// boolean kernel refuses a coordinate.
pub fn pour_layer(
    board: &mut Board,
    history: &mut History,
    layer_index: usize,
) -> Result<PourSummary, PourError> {
    let layer = board
        .layers
        .get(layer_index)
        .ok_or(PourError::Edit(EditError::NoLayer(layer_index)))?;

    let rings = layer
        .objects
        .iter()
        .flat_map(|object| object_rings(layer, object))
        .collect::<Vec<_>>();

    let compounds = boolean::union_all(&rings).map_err(PourError::Geom)?;
    if compounds.is_empty() {
        return Ok(PourSummary {
            sources: rings.len(),
            compounds: 0,
            holes: 0,
            regions: layer.objects.len(),
        });
    }

    // A pour replaces the whole layer. The old objects are kept for undo, and
    // the layer is emptied so repeated pours do not accumulate dead records.
    let base_len = layer.objects.len();
    let mut removed = Vec::with_capacity(base_len);
    for index in 0..base_len {
        if let Some(snapshot) = Snapshot::capture(layer, index) {
            removed.push(Added {
                layer: layer_index,
                object: snapshot.object,
                points: snapshot.points,
                holes: snapshot.holes,
            });
        }
    }

    let layer = &mut board.layers[layer_index];
    layer.truncate_objects(0);

    let mut added = Vec::with_capacity(compounds.len());
    for compound in &compounds {
        let object = layer.add_object_with_polarity(
            ObjectKind::Region,
            0,
            Nm::ZERO,
            &compound.outer,
            &compound.holes.iter().map(Vec::as_slice).collect::<Vec<_>>(),
            false,
        );
        added.push(Added {
            layer: layer_index,
            object,
            points: compound.outer.clone(),
            holes: compound.holes.clone(),
        });
    }

    let regions = layer.objects.len();
    history.push(Commit {
        label: "pour".to_owned(),
        changes: Vec::new(),
        base_len: vec![(layer_index, 0)],
        removed,
        added,
        ..Commit::default()
    });

    Ok(PourSummary {
        sources: rings.len(),
        compounds: compounds.len(),
        holes: compounds
            .iter()
            .map(|compound: &Compound| compound.holes.len())
            .sum(),
        regions,
    })
}

/// A pour failure.
#[derive(Debug, Error)]
pub enum PourError {
    /// The layer or an object was missing.
    #[error("{0}")]
    Edit(#[from] EditError),
    /// The boolean kernel refused the geometry.
    #[error("{0}")]
    Geom(#[from] etcharion_geom::GeomError),
}

#[cfg(test)]
mod tests {
    use super::*;
    use etcharion_model::{Layer, LayerKind, LayerSide, Point};

    fn square(x: i64, y: i64, size: i64) -> Vec<Point> {
        vec![
            Point::new(Nm::new(x), Nm::new(y)),
            Point::new(Nm::new(x + size), Nm::new(y)),
            Point::new(Nm::new(x + size), Nm::new(y + size)),
            Point::new(Nm::new(x), Nm::new(y + size)),
        ]
    }

    fn board_with_overlap() -> Board {
        let mut layer = Layer::new("t", LayerKind::Copper, LayerSide::Top);
        layer.add_object(ObjectKind::Region, 0, Nm::ZERO, &square(0, 0, 100), &[]);
        layer.add_object(ObjectKind::Region, 0, Nm::ZERO, &square(50, 0, 100), &[]);
        let mut board = Board::new();
        board.push(layer);
        board
    }

    #[test]
    fn a_pour_replaces_the_layer_with_one_region() {
        let mut board = board_with_overlap();
        let mut history = History::new(10);

        let summary = pour_layer(&mut board, &mut history, 0).unwrap();
        assert_eq!(summary.compounds, 1);
        assert_eq!(summary.regions, 1);
        assert_eq!(board.layers[0].objects.len(), 1);
        assert_eq!(board.layers[0].objects[0].kind, ObjectKind::Region);
        assert_eq!(
            board.layers[0]
                .object_points(&board.layers[0].objects[0])
                .len(),
            4
        );
    }

    #[test]
    fn undo_restores_the_sources() {
        let mut board = board_with_overlap();
        let mut history = History::new(10);
        pour_layer(&mut board, &mut history, 0).unwrap();

        history.undo(&mut board).unwrap();
        assert_eq!(board.layers[0].objects.len(), 2);
        assert_eq!(
            board.layers[0]
                .object_points(&board.layers[0].objects[0])
                .len(),
            4
        );
    }

    #[test]
    fn redo_puts_the_region_back() {
        let mut board = board_with_overlap();
        let mut history = History::new(10);
        pour_layer(&mut board, &mut history, 0).unwrap();
        history.undo(&mut board).unwrap();
        history.redo(&mut board).unwrap();

        assert_eq!(board.layers[0].objects.len(), 1);
        assert_eq!(board.layers[0].objects[0].kind, ObjectKind::Region);
    }

    #[test]
    fn an_empty_layer_pours_to_nothing() {
        let mut board = Board::new();
        board.push(Layer::new("t", LayerKind::Copper, LayerSide::Top));
        let mut history = History::new(4);

        let summary = pour_layer(&mut board, &mut history, 0).unwrap();
        assert_eq!(summary.compounds, 0);
        assert_eq!(board.layers[0].objects.len(), 0);
    }
}
