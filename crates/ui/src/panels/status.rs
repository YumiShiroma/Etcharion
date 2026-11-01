//! The status panel and its rows.

use crate::*;

impl Shell {
    /// The thin status line: selection, the armed command and the DFM state.
    ///
    /// The coordinates and the view controls live in the Coords panel above;
    /// this line answers "what will the next click do".
    pub(crate) fn status_panel(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            self.status_selection(ui);
            self.hover_hint(ui);
        });
        if let Some(pending) = self.pending {
            ui.separator();
            let key = match pending {
                Pending::Copy => "action-copy",
                Pending::Rotate(_) => "action-rotate",
                Pending::MirrorX => "action-mirror-x",
                Pending::MirrorY => "action-mirror-y",
                Pending::Delete => "action-delete",
            };
            ui.label(
                egui::RichText::new(format!(
                    "{}: {}",
                    self.localizer.tr(key),
                    self.localizer.tr("status-pending")
                ))
                .size(10.0)
                .color(self.theme.accent_strong()),
            );
        }
        if self.cursor.move_mode {
            ui.separator();
            // Armed, then live while the pointer drags: the offset is the one
            // the drop will commit.
            let text = if self.cursor.move_from.is_some() {
                format!(
                    "{}  Δ {:.3} × {:.3} mm",
                    self.localizer.tr("status-moving"),
                    self.cursor.move_delta[0],
                    self.cursor.move_delta[1]
                )
            } else if self.selection.is_some() || !self.multi_selection.is_empty() {
                self.localizer.tr("status-move")
            } else {
                self.localizer.tr("status-move-pick")
            };
            ui.label(
                egui::RichText::new(text)
                    .size(10.0)
                    .color(self.theme.accent()),
            );
        }
    }

    /// How many objects the selection holds, or a hint that there are none.
    fn status_selection(&mut self, ui: &mut egui::Ui) {
        let count = self
            .multi_selection
            .len()
            .max(usize::from(self.selection.is_some()));
        let text = if count == 0 {
            self.localizer.tr("status-nothing-selected")
        } else {
            format!("{}: {count}", self.localizer.tr("panel-selected"))
        };
        ui.label(egui::RichText::new(text).size(10.0).color(if count == 0 {
            self.theme.text_tertiary()
        } else {
            self.theme.text_secondary()
        }));
    }
}
