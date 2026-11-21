//! Tools: the ribbon's contents and order, one arrangement for every mode.
//!
//! The ribbon is the only setting here: it decides which tool entries the band
//! above the stage carries and in what order, for CAM, DFM, Panel and Stencil
//! alike. The arrangement is edited in this one place, not from the ribbon
//! itself, and a mode that lacks a command leaves its row out when it draws.

use super::{row, subheading};
use crate::*;

impl Shell {
    /// The ribbon: which entries it holds and in what order, for every mode.
    pub(super) fn preferences_ribbon(&mut self, ui: &mut egui::Ui) {
        use crate::ribbon;
        let (title, _) = self.pref_label("prefs-ribbon");
        subheading(ui, &title, self.theme.text_tertiary());
        self.prefs_hint(ui, "prefs-ribbon-hint");
        let rows = ribbon::order(&self.layout);
        let mut moved = None;
        for (index, action) in rows.iter().enumerate() {
            let label = self.localizer.tr(action.label_key());
            let marker = self.pref_marker(&label);
            let mut on = !ribbon::hidden(&self.layout, *action);
            row(ui, &label, marker, |ui| {
                if ui.add(egui::Checkbox::without_text(&mut on)).changed() {
                    if on {
                        self.layout.ribbon_hidden.retain(|key| key != action.key());
                    } else if !self
                        .layout
                        .ribbon_hidden
                        .iter()
                        .any(|key| key == action.key())
                    {
                        self.layout.ribbon_hidden.push(action.key().to_owned());
                    }
                    self.layout.save();
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if index + 1 < rows.len()
                        && ui
                            .add(egui::Button::new(crate::fonts::arrow_down()))
                            .clicked()
                    {
                        moved = Some((index, 1));
                    }
                    if index > 0
                        && ui
                            .add(egui::Button::new(crate::fonts::arrow_up()))
                            .clicked()
                    {
                        moved = Some((index, -1));
                    }
                });
            });
        }
        // Applied after the loop: the list is borrowed while it is drawn.
        if let Some((index, delta)) = moved {
            let mut order = rows;
            let other = (index as isize + delta) as usize;
            order.swap(index, other);
            self.layout.ribbon_order = order.iter().map(|action| action.key().to_owned()).collect();
            self.layout.save();
        }
        if ribbon::is_customised(&self.layout)
            && ui.button(self.localizer.tr("prefs-ribbon-reset")).clicked()
        {
            ribbon::reset(&mut self.layout);
        }
    }
}
