//! The Selection filter panel: what a click and a rubber band may pick.
//!
//! Hidden layers are already out of reach; this panel closes the rest: a
//! technician checking mask openings wants clicks to land on the mask and
//! nothing else, and a copper repair wants the reverse.

use crate::object_info::layer_kind_name;
use crate::*;

impl Shell {
    pub(crate) fn selection_filter_panel(&mut self, ui: &mut egui::Ui) {
        self.panel_header(ui, "panel-selection-filter", "");
        let mut changed = false;
        for (index, kind) in SelectionFilter::KINDS.iter().enumerate() {
            let mut on = self.filter.kinds[index];
            if ui
                .checkbox(&mut on, layer_kind_name(&self.localizer, *kind))
                .changed()
            {
                self.filter.kinds[index] = on;
                changed = true;
            }
        }
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            if ui
                .small_button(self.localizer.tr("action-select-all"))
                .clicked()
            {
                self.filter = SelectionFilter::default();
                changed = true;
            }
            if ui
                .small_button(self.localizer.tr("action-select-none"))
                .clicked()
            {
                self.filter.kinds = [false; 8];
                changed = true;
            }
        });
        if changed && (self.selection.is_some() || !self.multi_selection.is_empty()) {
            // A selection that the filter no longer allows would keep a frame on
            // objects a click can no longer reach.
            let allowed = |hit: &Hit| {
                self.board
                    .layers
                    .get(hit.layer)
                    .is_some_and(|layer| self.filter.allows(layer.kind()))
            };
            if self.selection.is_some_and(|hit| !allowed(&hit)) {
                self.selection = None;
            }
            self.multi_selection.retain(allowed);
            self.refresh_overlay();
        }
    }
}
