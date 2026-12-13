//! The Bridge tool: a drag along one cut path, and the run it keeps.
//!
//! A bridge lives in `PanelSpec::bridges`, so the tool never touches the panel
//! board: it only records the run the pointer describes and hands the finished
//! entry to the shell, which commits it as one history step. The geometry is in
//! `etcharion_ops`, next to the build that applies it.

use etcharion_model::{BBox, Point};
use etcharion_ops::{Bridge, BridgeRun, CutPath, bridge_run};

/// The bridge drag in progress, if any.
#[derive(Default)]
pub(crate) struct BridgeTool {
    drag: Option<BridgeDrag>,
}

/// One drag: the path it grabbed and the run as it stands.
struct BridgeDrag {
    path: CutPath,
    run: BridgeRun,
}

impl BridgeTool {
    /// Grabs `path` and starts a zero-length run at the press.
    pub(crate) fn begin(&mut self, path: CutPath, cells: &[BBox]) {
        if let Some(run) = bridge_run(path, path.anchor, cells) {
            self.drag = Some(BridgeDrag { path, run });
        }
    }

    /// Moves the run's far end to the projection of `pointer`.
    ///
    /// The run keeps its anchor: only the end the pointer names moves, so a
    /// drag back across the press shortens the run through zero instead of
    /// jumping to the other side.
    pub(crate) fn drag_to(&mut self, pointer: Point, cells: &[BBox]) {
        let Some(drag) = &mut self.drag else {
            return;
        };
        if let Some(run) = bridge_run(drag.path, pointer, cells) {
            drag.run = run;
        }
    }

    /// The run as it stands, for the overlay and the status line.
    #[must_use]
    pub(crate) fn run(&self) -> Option<BridgeRun> {
        self.drag.as_ref().map(|drag| drag.run)
    }

    /// Whether a bridge drag is in progress.
    #[must_use]
    pub(crate) fn dragging(&self) -> bool {
        self.drag.is_some()
    }

    /// Ends the drag, returning the entry a release adds.
    ///
    /// A run shorter than the minimum has no entry and the drag is simply
    /// dropped; an empty press never reaches here with one.
    pub(crate) fn finish(&mut self) -> Option<Bridge> {
        let drag = self.drag.take()?;
        drag.run.bridge
    }

    /// Drops the drag without writing anything, returning whether one existed.
    pub(crate) fn cancel(&mut self) -> bool {
        self.drag.take().is_some()
    }
}

#[cfg(test)]
#[path = "bridge_tests.rs"]
mod tests;
