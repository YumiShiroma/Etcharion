//! The peak-voltage field for the net the selection belongs to.
//!
//! A voltage is board metadata, not geometry: it is stored on `Board`, edited
//! as one history step, and only committed when the field loses focus or the
//! user presses Enter. Drawing the field must not take a mutable borrow of the
//! board, or every frame would move the revision and rebuild the caches keyed
//! on it.

use crate::*;

/// The draft of one net's voltage field.
#[derive(Default)]
pub(crate) struct NetVoltageUi {
    /// Board identity, net name and revision the draft belongs to.
    key: Option<(usize, String, u64)>,
    /// Text as the user typed it.
    pub(crate) text: String,
}

impl Shell {
    /// Draws the voltage field for `net`, committing one edit per change.
    pub(crate) fn net_voltage_field(&mut self, ui: &mut egui::Ui, net: &str) {
        if net.is_empty() || net == "—" {
            return;
        }
        let key = (self.board.identity(), net.to_owned(), self.board.revision());
        let label = self.localizer.tr("field-voltage");
        let hint = self.localizer.tr("field-voltage-hint");
        let colour = self.theme.text_tertiary();
        let state = &mut self.ui.net_voltage;
        if state.key.as_ref() != Some(&key) {
            state.key = Some(key);
            state.text = self
                .board
                .net_voltage(net)
                .map(|volts| format!("{volts:.3}"))
                .unwrap_or_default();
        }
        let mut commit = false;
        ui.horizontal(|ui| {
            ui.label(label);
            let response = ui.add(
                egui::TextEdit::singleline(&mut state.text)
                    .desired_width(110.0)
                    .hint_text("—"),
            );
            ui.label(egui::RichText::new(hint).size(10.5).color(colour));
            commit = response.lost_focus();
        });
        if !commit {
            return;
        }
        let text = self.ui.net_voltage.text.trim().to_owned();
        let volts = if text.is_empty() {
            Some(None)
        } else {
            text.parse::<f64>()
                .ok()
                .filter(|value| value.is_finite() && *value > 0.0)
                .map(Some)
        };
        match volts {
            Some(volts) => {
                match etcharion_ops::set_net_voltage(&mut self.board, &mut self.history, net, volts)
                {
                    Ok(_) => self.saved = Some(self.localizer.tr("field-voltage-set")),
                    Err(error) => self.saved = Some(error.to_string()),
                }
            }
            None => self.saved = Some(self.localizer.tr("field-voltage-invalid")),
        }
    }
}
