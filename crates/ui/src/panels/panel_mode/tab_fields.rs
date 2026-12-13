//! The placed tab's field rows: its geometry and the cells it repeats in.
//!
//! A selected tab — an absolute entry or a pattern copy — is edited through the
//! same rows, so the owner never meets two dialogs for one object. A pattern
//! keeps its cell-local point; only a drag moves it.

use super::*;

use etcharion_ops::Tab;

use super::settings::{count_row, length_row};

impl Shell {
    /// The selected placed tab's fields, as label and control rows.
    ///
    /// The values write the panel specification directly; a changed row is one
    /// history step and one panel rebuild, the same as placing or dragging.
    pub(super) fn panel_tab_fields(&mut self, ui: &mut egui::Ui) {
        let Some(selection) = self.ui.tab.selected else {
            return;
        };
        let Some(mut tab) = self.selected_tab(selection) else {
            self.ui.tab.selected = None;
            return;
        };
        let before = self.editors.panel_spec.clone();
        let mut edit = crate::widgets::DragField::default();
        ui.separator();
        ui.label(
            egui::RichText::new(self.localizer.tr("panel-tab-section"))
                .size(10.5)
                .color(self.theme.text_secondary()),
        );
        edit.observe(&length_row(
            ui,
            &self.localizer,
            self.theme,
            "panel-tab-depth",
            &mut tab.depth_mm,
            0.5,
            10.0,
        ));
        edit.observe(&length_row(
            ui,
            &self.localizer,
            self.theme,
            "panel-tab-width",
            &mut tab.width_mm,
            0.5,
            10.0,
        ));
        edit.observe(&count_row(
            ui,
            &self.localizer,
            self.theme,
            "panel-tab-holes",
            &mut tab.holes,
            0,
            16,
        ));
        edit.observe(&length_row(
            ui,
            &self.localizer,
            self.theme,
            "panel-tab-pitch",
            &mut tab.pitch_mm,
            0.1,
            5.0,
        ));
        edit.observe(&length_row(
            ui,
            &self.localizer,
            self.theme,
            "panel-tab-hole",
            &mut tab.hole_mm,
            0.1,
            3.0,
        ));
        ui.horizontal(|ui| {
            ui.add_sized(
                [96.0, 20.0],
                egui::Label::new(
                    egui::RichText::new(self.localizer.tr("panel-copper-free"))
                        .size(10.5)
                        .color(self.theme.text_secondary()),
                ),
            );
            ui.checkbox(&mut tab.copper_free, "");
        });
        // Which cells the entry repeats in: a pattern is every board until the
        // owner says this one.
        let mut cells = None;
        if let super::TabSelection::Pattern(index, clicked) = selection
            && let Some(entry) = self.editors.panel_spec.cell_tabs.get(index)
        {
            let cell = entry.cell;
            cells = cells_row(ui, &self.localizer, self.theme, cell, clicked);
        }
        self.store_tab(selection, &tab);
        if let Some(cell) = cells
            && let super::TabSelection::Pattern(index, _) = selection
            && let Some(entry) = self.editors.panel_spec.cell_tabs.get_mut(index)
        {
            entry.cell = cell;
        }
        if let Some(before) = self.ui.tab.field_edit_commit(&before, &edit)
            && before != self.editors.panel_spec
        {
            self.apply_tab_fields(before);
        }
    }

    /// The geometry of the selected entry, as the field rows edit it.
    fn selected_tab(&self, selection: super::TabSelection) -> Option<Tab> {
        match selection {
            super::TabSelection::Placed(index) => {
                self.editors.panel_spec.placed_tabs.get(index).copied()
            }
            super::TabSelection::Pattern(index, cell) => {
                let cells = self.panel_cell_boxes();
                let entry = self.editors.panel_spec.cell_tabs.get(index)?;
                let bounds = cells.get(cell as usize)?;
                Some(Tab {
                    at: [
                        bounds.min().x.get() as f64 / 1e6 + entry.at[0],
                        bounds.min().y.get() as f64 / 1e6 + entry.at[1],
                    ],
                    angle_deg: entry.angle_deg,
                    depth_mm: entry.depth_mm,
                    width_mm: entry.width_mm,
                    holes: entry.holes,
                    pitch_mm: entry.pitch_mm,
                    hole_mm: entry.hole_mm,
                    copper_free: entry.copper_free,
                    rows: entry.rows,
                })
            }
            super::TabSelection::Generated(_) => None,
        }
    }

    /// Writes the edited rows back into the entry they came from.
    ///
    /// A pattern keeps its cell-local point: the rows carry the tab's geometry,
    /// and only a drag moves the point.
    fn store_tab(&mut self, selection: super::TabSelection, tab: &Tab) {
        match selection {
            super::TabSelection::Placed(index) => {
                if let Some(slot) = self.editors.panel_spec.placed_tabs.get_mut(index) {
                    *slot = *tab;
                }
            }
            super::TabSelection::Pattern(index, _) => {
                if let Some(entry) = self.editors.panel_spec.cell_tabs.get_mut(index) {
                    entry.angle_deg = tab.angle_deg;
                    entry.depth_mm = tab.depth_mm;
                    entry.width_mm = tab.width_mm;
                    entry.holes = tab.holes;
                    entry.pitch_mm = tab.pitch_mm;
                    entry.hole_mm = tab.hole_mm;
                    entry.copper_free = tab.copper_free;
                    entry.rows = tab.rows;
                }
            }
            super::TabSelection::Generated(_) => {}
        }
    }
}

/// Which cells a pattern tab repeats in.
///
/// `All` is the shape a click writes; `This one` narrows the entry to the cell
/// the owner clicked, which is the escutcheon for a tab one board needs and its
/// neighbours do not.
fn cells_row(
    ui: &mut egui::Ui,
    localizer: &Localizer,
    theme: Theme,
    cell: etcharion_ops::Cell,
    clicked: u32,
) -> Option<etcharion_ops::Cell> {
    let mut picked = None;
    ui.horizontal(|ui| {
        ui.add_sized(
            [96.0, 20.0],
            egui::Label::new(
                egui::RichText::new(localizer.tr("panel-tab-cells"))
                    .size(10.5)
                    .color(theme.text_secondary()),
            ),
        )
        .on_hover_text(localizer.tr("panel-tab-cells-hint"));
        let all = matches!(cell, etcharion_ops::Cell::All);
        if ui
            .selectable_label(all, localizer.tr("panel-tab-cells-all"))
            .clicked()
        {
            picked = Some(etcharion_ops::Cell::All);
        }
        if ui
            .selectable_label(!all, localizer.tr("panel-tab-cells-one"))
            .clicked()
        {
            picked = Some(etcharion_ops::Cell::Index(clicked));
        }
    });
    picked
}
#[cfg(test)]
#[path = "tab_fields_tests.rs"]
mod tests;
