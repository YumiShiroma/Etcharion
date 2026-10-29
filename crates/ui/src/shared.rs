//! A board shared with a worker thread.
//!
//! Jobs need an owned `Board` for `'static`, but cloning 35 144 objects on the
//! UI thread costs 8.7 ms, and a million-object board would cost about a
//! quarter of a second. The shell holds an `Arc` instead and hands the worker a
//! pointer.
//!
//! Editing stays ergonomic: `DerefMut` calls `Arc::make_mut`, so `&mut board`
//! copies only when a worker still holds the old snapshot. That is the price of
//! the first edit after a job starts, not of analysing.

use std::ops::{Deref, DerefMut};
use std::sync::Arc;

use crate::scene3d::Artwork;

use etcharion_model::{Board, Point};

/// A board behind an `Arc`, copy-on-write on mutation.
pub(crate) struct SharedBoard(
    Arc<Board>,
    Option<Arc<Artwork>>,
    Option<Arc<Vec<[[f32; 2]; 3]>>>,
);

impl SharedBoard {
    /// Wraps a board that no worker has seen yet.
    pub(crate) fn new(board: Board) -> Self {
        Self(Arc::new(board), None, None)
    }

    /// Outer copper for the 3D preview, built once per board.
    ///
    /// The cache hangs off the board rather than the shell so `DerefMut` can
    /// drop it on the first edit: a stale preview is not a possibility.
    /// The board interior as triangles in millimetres, for the 2D substrate.
    ///
    /// Filled under the artwork so the grid does not show through the board.
    /// Bound to the same cache as the 3D copper: an edit drops both.
    pub(crate) fn substrate(&mut self) -> Arc<Vec<[[f32; 2]; 3]>> {
        if let Some(triangles) = &self.2 {
            return Arc::clone(triangles);
        }
        let ring = etcharion_project::export3d::outline_ring(&self.0)
            .unwrap_or_else(|| bounds_ring(&self.0));
        let triangles = Arc::new(etcharion_render::triangulate(&ring));
        self.2 = Some(Arc::clone(&triangles));
        triangles
    }

    pub(crate) fn artwork(&mut self) -> Arc<Artwork> {
        if let Some(artwork) = &self.1 {
            return Arc::clone(artwork);
        }
        let scene = etcharion_render::Scene::build(&self.0);
        let artwork = Arc::new(Artwork::from_scene(&scene, &self.0));
        self.1 = Some(Arc::clone(&artwork));
        artwork
    }

    /// A snapshot to send to a worker.
    pub(crate) fn snapshot(&self) -> Arc<Board> {
        Arc::clone(&self.0)
    }

    /// A private copy, for commands that keep the previous board for undo.
    pub(crate) fn to_board(&self) -> Board {
        (*self.0).clone()
    }
}

impl Deref for SharedBoard {
    type Target = Board;

    fn deref(&self) -> &Board {
        &self.0
    }
}

impl DerefMut for SharedBoard {
    fn deref_mut(&mut self) -> &mut Board {
        self.1 = None;
        self.2 = None;
        Arc::make_mut(&mut self.0)
    }
}

/// The board bounds as a rectangle, when there is no closed outline.
fn bounds_ring(board: &Board) -> Vec<Point> {
    let Some(bounds) = board.bounds() else {
        return Vec::new();
    };
    vec![
        Point::new(bounds.min().x, bounds.min().y),
        Point::new(bounds.max().x, bounds.min().y),
        Point::new(bounds.max().x, bounds.max().y),
        Point::new(bounds.min().x, bounds.max().y),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use etcharion_model::{Layer, LayerKind, LayerSide};

    fn board() -> Board {
        let mut board = Board::new();
        board.push(Layer::new("F.Cu", LayerKind::Copper, LayerSide::Top));
        board
    }

    #[test]
    fn mutating_a_shared_board_does_not_disturb_the_snapshot() {
        let mut shared = SharedBoard::new(board());
        let snapshot = shared.snapshot();
        shared.push(Layer::new("B.Cu", LayerKind::Copper, LayerSide::Bottom));
        assert_eq!(shared.layers.len(), 2, "the editor sees the new layer");
        assert_eq!(snapshot.layers.len(), 1, "the worker keeps the old board");
    }

    #[test]
    fn an_edit_drops_the_substrate_cache() {
        let mut shared = SharedBoard::new(board());
        let first = shared.substrate();
        shared.push(Layer::new("B.Cu", LayerKind::Copper, LayerSide::Bottom));
        let second = shared.substrate();
        assert!(!Arc::ptr_eq(&first, &second), "the edit must rebuild it");
    }

    #[test]
    fn a_snapshot_without_mutation_is_one_allocation() {
        let shared = SharedBoard::new(board());
        let first = shared.snapshot();
        let second = shared.snapshot();
        assert!(Arc::ptr_eq(&first, &second));
    }
}
