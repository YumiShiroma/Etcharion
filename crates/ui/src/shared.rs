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

use etcharion_model::{Board, Component, LayerColors};
use etcharion_render::linear;

/// The key a stored answer about the board is valid for.
///
/// The revision moves on every edit that rewrites the board through
/// [`DerefMut`]. A component and a stackup write deliberately leave it alone,
/// because no artwork moved, but a DFM run reads the parts and the board
/// thickness: those two counters are part of the key so an answer produced
/// before them is not shown as current.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct BoardKey {
    identity: usize,
    revision: u64,
    components: u64,
    stackup: u64,
}

impl BoardKey {
    /// The board this key names.
    pub(crate) fn identity(self) -> usize {
        self.identity
    }

    /// The revision of that board, which the art-derived caches key on.
    pub(crate) fn revision(self) -> u64 {
        self.revision
    }
}

/// A board behind an `Arc`, copy-on-write on mutation.
///
/// The revision counts mutable accesses. A panel compares it with the revision
/// it was built from, so an edit anywhere marks the panel stale without a deep
/// comparison of two boards.
///
/// The component epoch counts the writes that touch only `components` — adds,
/// removals, renames and angles — because those deliberately leave the revision
/// alone. A cache that describes a part's frame reads both numbers. The stackup
/// epoch does the same for the material writes, which a DFM rule reads through
/// the board thickness.
pub(crate) struct SharedBoard {
    board: Arc<Board>,
    artwork: Option<Arc<Artwork>>,
    revision: u64,
    components_epoch: u64,
    stackup_epoch: u64,
    /// Where the last `DerefMut` was asked for, so a test can name the surface
    /// that moved the revision instead of only counting it.
    #[cfg(debug_assertions)]
    last_bump: Option<&'static std::panic::Location<'static>>,
}

impl SharedBoard {
    /// Wraps a board that no worker has seen yet.
    pub(crate) fn new(board: Board) -> Self {
        Self {
            board: Arc::new(board),
            artwork: None,
            revision: 0,
            components_epoch: 0,
            stackup_epoch: 0,
            #[cfg(debug_assertions)]
            last_bump: None,
        }
    }

    /// How many mutable accesses the board has seen.
    ///
    pub(crate) fn revision(&self) -> u64 {
        self.revision
    }

    /// The key an answer about this board is valid for.
    ///
    /// Two boards at the same revision are different boards, hence the
    /// identity; a component or stackup write moves its own counter instead of
    /// the revision, so the key still changes when a DFM run would see
    /// something else.
    pub(crate) fn key(&self) -> BoardKey {
        BoardKey {
            identity: self.identity(),
            revision: self.revision,
            components: self.components_epoch,
            stackup: self.stackup_epoch,
        }
    }

    /// The call site of the last `DerefMut`, in debug builds.
    ///
    /// A read-only draw pass leaves this `None`; a test that sees `Some` can
    /// print the file and line of the surface that took the mutable borrow.
    #[cfg(debug_assertions)]
    #[cfg_attr(not(test), allow(dead_code))]
    pub(crate) fn last_bump_site(&self) -> Option<&'static std::panic::Location<'static>> {
        self.last_bump
    }

    /// How many component-only edits the board has seen.
    ///
    /// Adding a quick part does not move [`revision`](Self::revision), by
    /// design: no layer object changed, so the scene, the pick index and the
    /// net answers still hold. The part overlay does change, so its frames key
    /// on this counter beside the revision; a pad edit moves the revision and
    /// is caught there.
    pub(crate) fn components_epoch(&self) -> u64 {
        self.components_epoch
    }

    /// A tag that tells this board from any other, stable while it lives.
    ///
    /// The revision alone is not one: every board starts at zero, so a freshly
    /// loaded one and the panel built from a source would both read as
    /// "revision 0". Two boards that exist at the same time cannot share this
    /// address, which is all a cache needs to keep their answers apart.
    pub(crate) fn identity(&self) -> usize {
        Arc::as_ptr(&self.board) as usize
    }

    /// Outer copper for the 3D preview, built once per board.
    ///
    /// The cache hangs off the board rather than the shell so `DerefMut` can
    /// drop it on the first edit: a stale preview is not a possibility.
    pub(crate) fn artwork(&mut self) -> Arc<Artwork> {
        if let Some(artwork) = &self.artwork {
            return Arc::clone(artwork);
        }
        let scene = etcharion_render::Scene::build(&self.board);
        let artwork = Arc::new(Artwork::from_scene(&scene, &self.board));
        self.artwork = Some(Arc::clone(&artwork));
        artwork
    }

    /// A snapshot to send to a worker.
    pub(crate) fn snapshot(&self) -> Arc<Board> {
        Arc::clone(&self.board)
    }

    /// Applies an edit that touches only `components` and nothing else.
    ///
    /// A component is not artwork: the scene, the pick index, the GPU buffers,
    /// the aperture rows and the net answers all describe layers and their
    /// objects, and appending a part adds no object. Every one of those caches
    /// keys on [`revision`](Self::revision), so a component-only edit leaves it
    /// where it was and no cache is thrown away. The part overlay builds its
    /// frames from `board.components`, so the call also moves
    /// [`components_epoch`](Self::components_epoch), which is the other half of
    /// that cache's key; the Parts table reads the rows directly and shows the
    /// new one on the next frame. Undo and redo go through `DerefMut` as
    /// before: a removal may be the first step of a later geometry edit, and
    /// moving the revision then is free.
    pub(crate) fn edit_components<T>(&mut self, edit: impl FnOnce(&mut Board) -> T) -> T {
        let board = Arc::make_mut(&mut self.board);
        let answer = edit(board);
        self.components_epoch = self.components_epoch.wrapping_add(1);
        answer
    }

    /// Applies an edit that touches one component and nothing else.
    ///
    /// A designator, a name and an angle are fields of a placed part: no layer
    /// object moves, so the scene, the pick index, the aperture rows and the
    /// net answers still describe the board in front. The write therefore goes
    /// the light way, like [`edit_components`](Self::edit_components), and the
    /// revision stays put; a write through `DerefMut` bumped it and made the
    /// next frame re-extract the connectivity for one edited row.
    pub(crate) fn edit_component(&mut self, index: usize, edit: impl FnOnce(&mut Component)) {
        self.edit_components(|board| {
            if let Some(component) = board.components.get_mut(index) {
                edit(component);
            }
        });
    }

    /// Edits the stackup without counting as a geometry edit.
    ///
    /// A stackup row describes the physical board, not its artwork: no layer
    /// object moves, so the scene, the pick index, the aperture rows, the nets
    /// and every other cache keyed on [`revision`](Self::revision) still
    /// describe the board in front. The stackup window used to write its rows
    /// through `DerefMut`, which moved the revision on every frame it was open
    /// and rebuilt all of those caches on every one of those frames. The 3D
    /// solid is extruded from the stackup on every paint and keeps no cache, so
    /// it follows a thickness change without an invalidation here.
    pub(crate) fn edit_stackup<T>(
        &mut self,
        edit: impl FnOnce(&mut etcharion_model::Stackup) -> T,
    ) -> T {
        let board = Arc::make_mut(&mut self.board);
        let answer = edit(&mut board.stackup);
        // The artwork did not move, so the revision stays; the thickness a DFM
        // rule reads did, so the answer key moves.
        self.stackup_epoch = self.stackup_epoch.wrapping_add(1);
        answer
    }

    /// Recolours layers without counting as a geometry edit.
    ///
    /// The revision is the key of every per-board cache — the nets, the pin
    /// report, the aperture rows, the checklist text, the waivers — and a
    /// colour is not geometry, so a recolour must not move it. The 3D artwork
    /// is repainted in place when it exists, because its triangles carry the
    /// colours but not a shape that moved. Returns whether anything changed.
    pub(crate) fn recolour_layers(
        &mut self,
        history: &mut etcharion_ops::History,
        edits: &[(usize, LayerColors)],
        coalesce: bool,
    ) -> bool {
        let board = Arc::make_mut(&mut self.board);
        let changed = etcharion_ops::set_layer_colors(board, history, edits, coalesce);
        if changed && let Some(artwork) = &mut self.artwork {
            let artwork = Arc::make_mut(artwork);
            for &(layer, colours) in edits {
                artwork.recolour(layer, linear(colours.flash), linear(colours.draw));
            }
        }
        changed
    }
}

impl Deref for SharedBoard {
    type Target = Board;

    fn deref(&self) -> &Board {
        &self.board
    }
}

impl DerefMut for SharedBoard {
    #[track_caller]
    fn deref_mut(&mut self) -> &mut Board {
        self.artwork = None;
        self.revision = self.revision.wrapping_add(1);
        #[cfg(debug_assertions)]
        {
            self.last_bump = Some(std::panic::Location::caller());
        }
        Arc::make_mut(&mut self.board)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use etcharion_model::{Deg, Layer, LayerColors, LayerKind, LayerSide, Point};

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
    fn a_mutation_bumps_the_revision() {
        let mut shared = SharedBoard::new(board());
        let before = shared.revision();
        shared.push(Layer::new("B.Cu", LayerKind::Copper, LayerSide::Bottom));
        assert!(shared.revision() > before);
    }

    #[cfg(debug_assertions)]
    #[test]
    fn deref_mut_records_the_site_that_moved_the_revision() {
        let mut shared = SharedBoard::new(board());
        let _ = shared.layers.len();
        assert!(
            shared.last_bump_site().is_none(),
            "reading through Deref names no site"
        );
        shared.components.clear();
        assert!(
            shared.last_bump_site().is_some(),
            "the mutable access names its call site"
        );
        assert_eq!(shared.revision(), 1, "one mutable access is one bump");
    }

    #[test]
    fn a_snapshot_without_mutation_is_one_allocation() {
        let shared = SharedBoard::new(board());
        let first = shared.snapshot();
        let second = shared.snapshot();
        assert!(Arc::ptr_eq(&first, &second));
    }

    #[test]
    fn a_name_edit_is_one_step_and_does_not_move_the_revision() {
        // The reported stall: leaving a name cell committed the edit through
        // `DerefMut`, the revision moved, and the next frame re-extracted the
        // connectivity. A name is a component field, not geometry.
        let mut shared = SharedBoard::new(board());
        let mut component = Component::new(
            "R1",
            "10k",
            "0603",
            LayerSide::Top,
            Point::ORIGIN,
            Deg::ZERO,
        );
        component.value = "10k".to_owned();
        shared.edit_components(|board| board.components.push(component.clone()));
        let mut history = etcharion_ops::History::new(4);
        let before = shared.revision();

        let mut after = component.clone();
        after.value = "4k7".to_owned();
        shared.edit_component(0, |part| part.value.clone_from(&after.value));
        history.push(etcharion_ops::Commit::component_changed(
            "part name",
            0,
            component,
            after,
        ));

        assert_eq!(shared.components[0].value, "4k7");
        assert_eq!(history.depth(), 1, "one name is one undo step");
        assert_eq!(
            shared.revision(),
            before,
            "no layer object moved: every cache keyed by the revision survives"
        );
    }

    #[test]
    fn a_colour_change_is_one_step_and_does_not_move_the_revision() {
        let mut shared = SharedBoard::new(board());
        let mut history = etcharion_ops::History::new(4);
        let before = shared.revision();
        let colours = LayerColors {
            flash: [1, 2, 3, 255],
            draw: [4, 5, 6, 255],
        };

        assert!(shared.recolour_layers(&mut history, &[(0, colours)], false));

        assert_eq!(shared.layers[0].colors, colours);
        assert_eq!(history.depth(), 1, "one recolour is one undo step");
        assert_eq!(
            shared.revision(),
            before,
            "a colour is not geometry: every cache keyed by the revision survives"
        );
    }
}
