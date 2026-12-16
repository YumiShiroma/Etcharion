//! Move and Copy: select, confirm, pick a reference point, then place.
//!
//! The flow is a small state machine: `Select` collects objects, `PickBase`
//! waits for the clicked reference point, and `Place` previews the offset and
//! commits on the next click or confirmation. Copy additionally carries a
//! target-layer choice, defaulting to the object's own layer.

use crate::*;
use etcharion_model::Nm;

/// Which transform the flow is running.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum TransformKind {
    /// Move the selected objects on their own layers.
    Move,
    /// Copy the selected objects and place the copies.
    Copy,
}

/// The stage of the flow.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum TransformStage {
    /// Collecting the objects; right-click confirms the set.
    #[default]
    Select,
    /// Waiting for the reference point click.
    PickBase,
    /// Following the snapped pointer; the next click or confirm places.
    Place,
}

/// Where a Copy places its copies.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum CopyTarget {
    /// Each copy stays on its source layer.
    #[default]
    Same,
    /// Copies go onto the active layer.
    Active,
    /// Copies go onto this explicit layer.
    Layer(usize),
}

/// The resolved place a Copy writes to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum CopyDestination {
    /// Keep each source layer.
    Same,
    /// Put every copy on this layer.
    Layer(usize),
}

/// Why a Copy target cannot be used.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum CopyTargetError {
    /// The chosen layer is locked.
    Locked(usize),
    /// No active layer is set or the layer no longer exists.
    Missing,
}

/// Resolves the Copy target against the current board layers and lock flags.
///
/// Pure so the selector and the placement use the same rule and tests can
/// check the default, active and explicit cases without a window.
pub(crate) fn resolve_copy_target(
    target: CopyTarget,
    active: Option<usize>,
    layer_count: usize,
    locked: &[bool],
) -> Result<CopyDestination, CopyTargetError> {
    let allowed =
        |index: usize| index < layer_count && !locked.get(index).copied().unwrap_or(false);
    match target {
        CopyTarget::Same => Ok(CopyDestination::Same),
        CopyTarget::Active => match active {
            Some(index) if allowed(index) => Ok(CopyDestination::Layer(index)),
            Some(index) if index < layer_count => Err(CopyTargetError::Locked(index)),
            _ => Err(CopyTargetError::Missing),
        },
        CopyTarget::Layer(index) if index >= layer_count => Err(CopyTargetError::Missing),
        CopyTarget::Layer(index) if !allowed(index) => Err(CopyTargetError::Locked(index)),
        CopyTarget::Layer(index) => Ok(CopyDestination::Layer(index)),
    }
}

/// Session state of the Move/Copy flow and its remembered Copy target.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct MoveCopy {
    /// Active transform, or none.
    pub(crate) kind: Option<TransformKind>,
    /// Current stage.
    pub(crate) stage: TransformStage,
    /// Reference point once picked, in world millimetres.
    pub(crate) base: Option<[f32; 2]>,
    /// Remembered Copy destination choice.
    pub(crate) copy_target: CopyTarget,
    /// Objects the active Copy repeats from, kept after each placement.
    pub(crate) source: Vec<Hit>,
    /// Last snapped pointer position the preview was refreshed for.
    pub(crate) preview: Option<[f32; 2]>,
}

impl MoveCopy {
    /// Whether a flow is armed.
    pub(crate) fn active(&self) -> bool {
        self.kind.is_some()
    }

    /// Whether the flow is waiting for a click that is not a pick.
    pub(crate) fn owns_board_click(&self) -> bool {
        self.active() && self.stage != TransformStage::Select
    }

    /// Whether the placement preview needs a pointer position.
    pub(crate) fn place_ready(&self) -> bool {
        self.active() && self.stage == TransformStage::Place && self.base.is_some()
    }

    /// Starts the Move tool at the selection stage.
    pub(crate) fn start_move(&mut self) {
        self.kind = Some(TransformKind::Move);
        self.stage = TransformStage::Select;
        self.base = None;
        self.preview = None;
    }

    /// Starts the Copy placement after the selection was confirmed.
    pub(crate) fn start_copy(&mut self, source: Vec<Hit>) {
        self.kind = Some(TransformKind::Copy);
        self.stage = TransformStage::PickBase;
        self.base = None;
        self.preview = None;
        self.source = source;
    }

    /// Drops the flow; the Copy target choice stays for the next copy.
    pub(crate) fn cancel(&mut self) {
        self.kind = None;
        self.stage = TransformStage::Select;
        self.base = None;
        self.preview = None;
        self.source.clear();
    }

    /// The objects the placement preview outlines.
    ///
    /// Copy keeps its collected source after placing one copy, so the next
    /// click places another copy of the same set while the new copies sit in
    /// the selection; Move previews the objects it moves.
    pub(crate) fn preview_hits<'a>(&'a self, selected: &'a [Hit]) -> &'a [Hit] {
        if self.kind == Some(TransformKind::Copy)
            && self.stage != TransformStage::Select
            && !self.source.is_empty()
        {
            &self.source
        } else {
            selected
        }
    }

    /// Confirms a non-empty selection and moves to the reference-point stage.
    pub(crate) fn confirm_selection(&mut self, count: usize) -> bool {
        if self.active() && self.stage == TransformStage::Select && count > 0 {
            self.stage = TransformStage::PickBase;
            self.base = None;
            self.preview = None;
            true
        } else {
            false
        }
    }

    /// Records the clicked reference point and moves to placement.
    pub(crate) fn pick_base(&mut self, point: [f32; 2]) -> bool {
        if self.active() && self.stage == TransformStage::PickBase {
            self.base = Some(point);
            self.preview = Some(point);
            self.stage = TransformStage::Place;
            true
        } else {
            false
        }
    }

    /// The offset from the reference point to `cursor`, when placing.
    #[must_use]
    pub(crate) fn delta(&self, cursor: Option<[f32; 2]>) -> [f32; 2] {
        match (self.stage, self.base, cursor) {
            (TransformStage::Place, Some(base), Some(cursor)) => {
                [cursor[0] - base[0], cursor[1] - base[1]]
            }
            _ => [0.0, 0.0],
        }
    }

    /// After a Move lands, the tool waits for another confirmed selection.
    pub(crate) fn after_move_place(&mut self) {
        self.stage = TransformStage::Select;
        self.base = None;
        self.preview = None;
    }
}

impl Shell {
    /// Arms Move at the selection stage, clearing any old selection.
    pub(crate) fn start_move_flow(&mut self) {
        if self.panel_read_only() {
            return;
        }
        self.clear_selection();
        self.ui.move_copy.start_move();
        self.tool_mode = ToolMode::Select;
        self.saved = Some(self.move_copy_status());
        self.refresh_overlay();
    }

    /// Turns a confirmed Copy selection into the reference-point stage.
    pub(crate) fn begin_copy_flow(&mut self) {
        if self.panel_read_only() {
            return;
        }
        self.pending = None;
        self.tool_mode = ToolMode::Select;
        let source = self.selected_hits();
        self.ui.move_copy.start_copy(source);
        self.saved = Some(self.move_copy_status());
        self.refresh_overlay();
    }

    /// Right-click during Move's selection stage confirms the picks.
    pub(crate) fn confirm_move_selection(&mut self) {
        if self.ui.move_copy.stage != TransformStage::Select {
            return;
        }
        let count = self.selection_list().len();
        if self.ui.move_copy.confirm_selection(count) {
            self.saved = Some(self.move_copy_status());
            self.refresh_overlay();
        } else if count == 0 {
            self.saved = Some(self.localizer.tr("status-move-pick"));
        }
    }

    /// Whether the flow owns the next board click instead of picking.
    pub(crate) fn transform_owns_click(&self) -> bool {
        self.ui.move_copy.owns_board_click()
    }

    /// Cancels the Move/Copy flow without changing the board.
    pub(crate) fn cancel_move(&mut self) {
        if !self.ui.move_copy.active() {
            return;
        }
        self.ui.move_copy.cancel();
        self.refresh_overlay();
    }

    /// Handles a left click that belongs to the Move/Copy flow.
    pub(crate) fn click_transform(&mut self, world: [f32; 2]) {
        match self.ui.move_copy.stage {
            TransformStage::PickBase => self.pick_transform_base(world),
            TransformStage::Place => self.place_transform(world),
            TransformStage::Select => {}
        }
    }

    /// Left click in the reference-point stage: stores the snapped base point.
    pub(crate) fn pick_transform_base(&mut self, world: [f32; 2]) {
        if self.ui.move_copy.pick_base(world) {
            self.cursor.world = Some(world);
            self.saved = Some(self.move_copy_status());
            self.refresh_overlay();
        }
    }

    /// Commits the flow at the snapped world point.
    pub(crate) fn place_transform(&mut self, world: [f32; 2]) {
        if self.panel_read_only() || self.ui.move_copy.stage != TransformStage::Place {
            return;
        }
        let Some(base) = self.ui.move_copy.base else {
            return;
        };
        let delta = [world[0] - base[0], world[1] - base[1]];
        let targets = match self.ui.move_copy.kind {
            Some(TransformKind::Copy) if !self.ui.move_copy.source.is_empty() => self
                .ui
                .move_copy
                .source
                .iter()
                .map(|hit| (hit.layer, hit.object))
                .collect(),
            _ => self.selection_list(),
        };
        if targets.is_empty() {
            self.saved = Some(self.localizer.tr("status-pending"));
            self.cancel_move();
            return;
        }
        let dx = Nm::from_mm(f64::from(delta[0]));
        let dy = Nm::from_mm(f64::from(delta[1]));
        match self.ui.move_copy.kind {
            Some(TransformKind::Move) => self.place_move_at(&targets, dx, dy, world),
            Some(TransformKind::Copy) => self.place_copy_at(&targets, dx, dy, world),
            None => {}
        }
    }

    fn place_move_at(&mut self, targets: &[(usize, usize)], dx: Nm, dy: Nm, world: [f32; 2]) {
        match etcharion_ops::translate_many(&mut self.board, &mut self.history, targets, dx, dy) {
            Ok(_) => {
                self.cursor.world = Some(world);
                self.rebuild();
                self.saved = Some(self.localizer.tr("status-moved"));
                self.ui.move_copy.after_move_place();
            }
            Err(error) => self.saved = Some(self.edit_error_text(&error)),
        }
        self.refresh_overlay();
    }

    fn place_copy_at(&mut self, targets: &[(usize, usize)], dx: Nm, dy: Nm, world: [f32; 2]) {
        let locked = self.locked_flags();
        let destination = match resolve_copy_target(
            self.ui.move_copy.copy_target,
            self.active_layer,
            self.board.layers.len(),
            &locked,
        ) {
            Ok(CopyDestination::Same) => None,
            Ok(CopyDestination::Layer(index)) => Some(index),
            Err(CopyTargetError::Locked(index)) => {
                self.saved = Some(self.layer_locked_note(index));
                return;
            }
            Err(CopyTargetError::Missing) => {
                self.saved = Some(self.localizer.tr("copy-needs-layer"));
                return;
            }
        };
        match etcharion_ops::copy_many_to(
            &mut self.board,
            &mut self.history,
            targets,
            destination,
            dx,
            dy,
        ) {
            Ok(copies) if !copies.is_empty() => {
                let mut hits: Vec<Hit> = copies
                    .into_iter()
                    .map(|(layer, object)| Hit { layer, object })
                    .collect();
                self.selection = hits.pop();
                self.multi_selection = hits;
                self.cursor.world = Some(world);
                self.rebuild();
                self.saved = Some(
                    match destination.and_then(|index| {
                        self.board.layers.get(index).map(|layer| layer.name.clone())
                    }) {
                        Some(name) => self
                            .localizer
                            .tr_args("status-copied-to", &[("layer", name)]),
                        None => self.localizer.tr("status-copied"),
                    },
                );
                // Stay in placement: the collected source is kept, so each
                // further click pastes another copy until Esc cancels.
                self.ui.move_copy.preview = Some(world);
            }
            Ok(_) => self.ui.move_copy.cancel(),
            Err(error) => self.saved = Some(self.edit_error_text(&error)),
        }
        self.refresh_overlay();
    }

    /// The layer label shown for the Copy target selector and status line.
    fn copy_target_name(&self) -> String {
        match self.ui.move_copy.copy_target {
            CopyTarget::Same => self.localizer.tr("copy-target-same"),
            CopyTarget::Active => self
                .active_layer
                .and_then(|index| self.board.layers.get(index))
                .map_or_else(
                    || self.localizer.tr("copy-target-active"),
                    |layer| layer.name.clone(),
                ),
            CopyTarget::Layer(index) => self.board.layers.get(index).map_or_else(
                || self.localizer.tr("copy-needs-layer"),
                |layer| layer.name.clone(),
            ),
        }
    }

    /// The status-line sentence for the current Move/Copy stage.
    pub(crate) fn move_copy_status(&self) -> String {
        let Some(kind) = self.ui.move_copy.kind else {
            return String::new();
        };
        match self.ui.move_copy.stage {
            TransformStage::Select => {
                let count = self.selection_list().len();
                if count == 0 {
                    self.localizer.tr("status-move-pick")
                } else {
                    self.localizer.tr_args(
                        if kind == TransformKind::Move {
                            "status-move-select"
                        } else {
                            "status-copy-select"
                        },
                        &[("count", count.to_string())],
                    )
                }
            }
            TransformStage::PickBase => self.localizer.tr(if kind == TransformKind::Move {
                "status-move-pick-base"
            } else {
                "status-copy-pick-base"
            }),
            TransformStage::Place => {
                let delta = self.ui.move_copy.delta(self.cursor.world);
                let dx = format!("{:.3}", delta[0]);
                let dy = format!("{:.3}", delta[1]);
                match kind {
                    TransformKind::Move => self
                        .localizer
                        .tr_args("status-move-place", &[("dx", dx), ("dy", dy)]),
                    TransformKind::Copy => {
                        let layer = self.copy_target_name();
                        self.localizer.tr_args(
                            "status-copy-place",
                            &[("layer", layer), ("dx", dx), ("dy", dy)],
                        )
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn move_walks_from_select_through_base_to_place_and_cancels() {
        let mut flow = MoveCopy::default();
        assert!(!flow.active());
        flow.start_move();
        assert!(flow.active());
        assert_eq!(flow.stage, TransformStage::Select);
        assert!(!flow.confirm_selection(0), "an empty set cannot move");
        assert_eq!(flow.stage, TransformStage::Select);
        assert!(flow.confirm_selection(2));
        assert_eq!(flow.stage, TransformStage::PickBase);
        assert!(!flow.confirm_selection(2), "confirmation belongs to Select");
        assert!(flow.pick_base([1.0, 2.0]));
        assert_eq!(flow.stage, TransformStage::Place);
        assert!(flow.place_ready());
        assert_eq!(flow.delta(None), [0.0, 0.0]);
        assert_eq!(flow.delta(Some([4.0, -1.0])), [3.0, -3.0]);
        flow.after_move_place();
        assert_eq!(flow.stage, TransformStage::Select);
        assert!(!flow.place_ready());
        assert!(flow.active(), "Move stays armed for another placement");
        flow.cancel();
        assert!(!flow.active());
        assert_eq!(flow.base, None);
    }

    #[test]
    fn copy_starts_at_the_reference_point_and_keeps_its_target_choice() {
        let mut flow = MoveCopy {
            copy_target: CopyTarget::Active,
            ..MoveCopy::default()
        };
        flow.start_copy(vec![]);
        assert_eq!(flow.kind, Some(TransformKind::Copy));
        assert_eq!(flow.stage, TransformStage::PickBase);
        assert!(flow.pick_base([0.0, 0.0]));
        assert_eq!(flow.delta(Some([2.5, 1.5])), [2.5, 1.5]);
        flow.cancel();
        assert!(!flow.active());
        assert_eq!(
            flow.copy_target,
            CopyTarget::Active,
            "cancelling keeps the remembered target layer"
        );
    }

    #[test]
    fn copy_keeps_its_source_for_repeated_placements_until_it_cancels() {
        let first = Hit {
            layer: 0,
            object: 1,
        };
        let second = Hit {
            layer: 0,
            object: 2,
        };
        let mut flow = MoveCopy::default();
        flow.start_copy(vec![first, second]);
        assert!(flow.pick_base([0.0, 0.0]));
        let copies = [Hit {
            layer: 1,
            object: 5,
        }];
        assert_eq!(
            flow.preview_hits(&copies),
            &[first, second],
            "the preview stays on the original source while placing"
        );
        flow.cancel();
        assert!(flow.source.is_empty(), "cancelling drops the repeat source");
        assert_eq!(flow.preview_hits(&copies), &copies);
    }

    #[test]
    fn the_copy_target_resolves_same_active_and_explicit_unlocked_layers() {
        assert_eq!(
            resolve_copy_target(CopyTarget::Same, None, 2, &[true, true]),
            Ok(CopyDestination::Same)
        );
        assert_eq!(
            resolve_copy_target(CopyTarget::Active, Some(1), 2, &[false, false]),
            Ok(CopyDestination::Layer(1))
        );
        assert_eq!(
            resolve_copy_target(CopyTarget::Active, Some(1), 2, &[false, true]),
            Err(CopyTargetError::Locked(1))
        );
        assert_eq!(
            resolve_copy_target(CopyTarget::Active, None, 2, &[false, false]),
            Err(CopyTargetError::Missing)
        );
        assert_eq!(
            resolve_copy_target(CopyTarget::Layer(0), Some(1), 2, &[false, false]),
            Ok(CopyDestination::Layer(0))
        );
        assert_eq!(
            resolve_copy_target(CopyTarget::Layer(1), Some(0), 2, &[false, true]),
            Err(CopyTargetError::Locked(1))
        );
        assert_eq!(
            resolve_copy_target(CopyTarget::Layer(3), Some(0), 2, &[false, false]),
            Err(CopyTargetError::Missing)
        );
    }

    #[test]
    fn the_copy_and_move_stage_strings_exist_in_both_locales() {
        for locale in ["en", "ru"] {
            let localizer = Localizer::new(locale).expect("the test locale loads");
            for key in [
                "status-move-pick",
                "status-move-select",
                "status-copy-select",
                "status-move-pick-base",
                "status-copy-pick-base",
                "status-move-place",
                "status-copy-place",
                "status-moved",
                "status-copied-to",
                "copy-target-layer",
                "copy-target-same",
                "copy-target-active",
                "copy-needs-layer",
                "hint-copy",
            ] {
                assert!(localizer.has(key), "{locale} lacks {key}");
            }
        }
    }
}
