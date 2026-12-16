//! Layer locking: locked layers stay visible but out of reach for editing.
//!
//! Lock state is stored in the layout by layer name, like visibility, so a
//! saved file keeps it across restarts and a new or renamed layer starts
//! unlocked. The checks live here so picking, selection commands, drawing tools
//! and the layer panel share one answer.

use std::collections::BTreeMap;

use crate::*;

/// Whether a layer name is locked in the saved map.
#[must_use]
pub(crate) fn locked_by_name(locks: &BTreeMap<String, bool>, name: &str) -> bool {
    locks.get(name).copied().unwrap_or(false)
}

/// The localised status line for an attempt to edit a locked layer.
#[must_use]
pub(crate) fn locked_message(localizer: &Localizer, name: &str) -> String {
    localizer.tr_args("layer-locked-status", &[("name", name.to_owned())])
}

/// Opens a board with every layer unlocked.
///
/// Locks name layers of one file and are session state of that file; a layout
/// autosave must not carry them onto the next file opened without a project.
pub(crate) fn reset_for_open_board(layout: &mut Layout) {
    layout.layer_locks.clear();
}

impl Shell {
    /// Whether the board layer at `index` is locked.
    #[must_use]
    pub(crate) fn layer_locked(&self, index: usize) -> bool {
        self.board
            .layers
            .get(index)
            .is_some_and(|layer| locked_by_name(&self.layout.layer_locks, &layer.name))
    }

    /// One lock flag per board layer, indexed like `board.layers`.
    #[must_use]
    pub(crate) fn locked_flags(&self) -> Vec<bool> {
        (0..self.board.layers.len())
            .map(|index| self.layer_locked(index))
            .collect()
    }

    /// The status-line sentence naming a locked layer.
    #[must_use]
    pub(crate) fn layer_locked_note(&self, index: usize) -> String {
        self.board.layers.get(index).map_or_else(
            || self.localizer.tr("layer-locked-action").to_owned(),
            |layer| locked_message(&self.localizer, &layer.name),
        )
    }

    /// Refuses an edit on a locked layer, setting the honest status; true when
    /// the layer was locked.
    pub(crate) fn refuse_locked(&mut self, index: usize) -> bool {
        if !self.layer_locked(index) {
            return false;
        }
        self.saved = Some(self.layer_locked_note(index));
        true
    }

    /// Toggles one layer's lock and keeps the selection and tools honest.
    pub(crate) fn set_layer_locked(&mut self, index: usize, locked: bool) {
        let Some(name) = self.board.layers.get(index).map(|layer| layer.name.clone()) else {
            return;
        };
        self.layout.layer_locks.insert(name.clone(), locked);
        if locked {
            self.prune_locked_hits();
            self.leave_locked_tools(index);
            self.saved = Some(
                self.localizer
                    .tr_args("layer-locked-done", &[("name", name)]),
            );
        } else {
            self.saved = Some(
                self.localizer
                    .tr_args("layer-unlocked-done", &[("name", name)]),
            );
        }
        self.refresh_overlay();
    }

    /// Selects the top layer of one kind and makes it visible and pickable.
    pub(crate) fn focus_layer_kind(&mut self, kind: LayerKind) {
        let candidates: Vec<usize> = self
            .board
            .layers
            .iter()
            .enumerate()
            .filter(|(index, layer)| layer.kind() == kind && !self.layer_locked(*index))
            .map(|(index, _)| index)
            .collect();
        let index = candidates
            .iter()
            .copied()
            .find(|index| self.board.layers[*index].side == etcharion_model::LayerSide::Top)
            .or_else(|| candidates.first().copied());
        let Some(index) = index else {
            if let Some(locked) = (0..self.board.layers.len()).find(|index| {
                self.board
                    .layers
                    .get(*index)
                    .is_some_and(|layer| layer.kind() == kind)
                    && self.layer_locked(*index)
            }) {
                self.saved = Some(self.layer_locked_note(locked));
            }
            return;
        };
        self.active_layer = Some(index);
        if let Some(row) = self.layers.get_mut(index) {
            row.visible = true;
        }
        if let Some(allowed) = self.filter.layers.get_mut(index) {
            *allowed = true;
        }
        self.remember_layer_visibility();
        let name = self
            .board
            .layers
            .get(index)
            .map_or_else(String::new, |layer| layer.name.clone());
        self.saved = Some(format!(
            "{}: {name}",
            crate::object_info::layer_kind_name(&self.localizer, kind)
        ));
    }

    /// Drops every selected or marked hit that sits on a locked layer.
    fn prune_locked_hits(&mut self) {
        let locked = self.locked_flags();
        let allowed = |hit: Hit| !locked.get(hit.layer).copied().unwrap_or(false);
        if self.selection.is_some_and(|hit| !allowed(hit)) {
            self.selection = None;
        }
        self.multi_selection.retain(|hit| allowed(*hit));
        if self.selection.is_none() {
            self.selection = self.multi_selection.pop();
        }
        self.pick_cycle = canvas::PickCycle::default();
        if self.selection_list().is_empty() && self.ui.move_copy.active() {
            self.cancel_move();
        }
    }

    /// Leaves a draw or placement tool that was writing to `index`.
    fn leave_locked_tools(&mut self, index: usize) {
        if self.ui.trace.layer == Some(index) {
            self.leave_trace();
        }
        if self.ui.polygon.layer == Some(index) {
            self.leave_polygon();
        }
        if self.ui.round.layer == Some(index) {
            self.leave_round();
        }
        if self.ui.flash.layer == Some(index) {
            self.leave_flash_place();
        }
        if self.ui.text.layer == Some(index) {
            self.leave_text_tool();
        }
        if self.ui.library_place.layer() == Some(index) {
            self.leave_library_place();
        }
        if self.ui.trim_object.open && self.ui.trim_object.layer == index {
            self.ui.trim_object.open = false;
            self.ui.trim_object.armed = false;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_missing_lock_entry_means_unlocked_and_the_map_round_trips() {
        let mut layout = Layout::default();
        assert!(layout.layer_locks.is_empty());
        assert!(!locked_by_name(&layout.layer_locks, "F.Cu"));
        layout.layer_locks.insert("F.Cu".to_owned(), true);
        let json = serde_json::to_string(&layout).expect("the layout serialises");
        let back: Layout = serde_json::from_str(&json).expect("the layout reads back");
        assert!(locked_by_name(&back.layer_locks, "F.Cu"));
        assert!(!locked_by_name(&back.layer_locks, "B.Cu"));
    }

    #[test]
    fn an_old_layout_without_the_lock_map_opens_every_layer_unlocked() {
        let mut json = serde_json::to_value(Layout::default()).expect("the layout serialises");
        json.as_object_mut()
            .expect("a layout object")
            .remove("layer_locks");
        let old: Layout = serde_json::from_value(json).expect("the old layout reads");
        assert!(old.layer_locks.is_empty());
        assert!(!locked_by_name(&old.layer_locks, "F.Cu"));
    }

    #[test]
    fn opening_another_board_drops_the_previous_files_locks() {
        let mut layout = Layout::default();
        layout.layer_locks.insert("Top".to_owned(), true);
        super::reset_for_open_board(&mut layout);
        assert!(layout.layer_locks.is_empty());
        assert!(!locked_by_name(&layout.layer_locks, "Top"));
    }

    #[test]
    fn the_locked_status_names_the_layer_in_both_locales() {
        let en = crate::test_support::english();
        let note = locked_message(&en, "F.Cu");
        assert!(note.contains("F.Cu"), "{note}");
        assert!(note.contains("locked"), "{note}");
        let ru = Localizer::new("ru").expect("the test locale loads");
        let note = locked_message(&ru, "F.Cu");
        assert!(note.contains("F.Cu"), "{note}");
        assert!(note.contains("заблокирован"), "{note}");
    }
}
