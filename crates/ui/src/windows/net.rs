//! Assigning a net to the selected objects.

use crate::*;

/// The net-name dialog and its targets.
#[derive(Default)]
pub(crate) struct NetUi {
    /// Whether the dialog is open.
    pub(crate) open: bool,
    /// Net name; empty clears the attribute.
    pub(crate) name: String,
    /// Objects the net applies to.
    pub(crate) targets: Vec<Hit>,
}

impl Shell {
    /// Opens the net dialog for the current selection.
    pub(crate) fn open_net_repair(&mut self) {
        if self.panel_read_only() {
            return;
        }
        let targets = self.selected_hits();
        if targets.is_empty() {
            self.saved = Some(self.localizer.tr("net-needs-selection"));
            return;
        }
        self.ui.net.name = targets
            .first()
            .and_then(|hit| self.board.layers.get(hit.layer))
            .and_then(|layer| {
                layer
                    .objects
                    .get(targets[0].object)
                    .and_then(|object| layer.object_attributes(object))
                    .and_then(|attributes| attributes.get(".N"))
            })
            .cloned()
            .unwrap_or_default();
        self.ui.net.targets = targets;
        self.ui.net.open = true;
    }

    /// The net dialog.
    pub(crate) fn net_window(&mut self, ctx: &egui::Context) {
        if !self.ui.net.open {
            return;
        }
        let mut open = true;
        let mut apply = false;
        let mut cancel = false;
        let count = self.ui.net.targets.len();
        let title = self.localizer.tr("net-title");
        let label = self.localizer.tr("net-name");
        let hint = self.localizer.tr("net-hint");
        let cancel_label = self.localizer.tr("cancel");
        let apply_label = self.localizer.tr("dfm-waive-apply");
        egui::Window::new(title)
            .open(&mut open)
            .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
            .default_width(360.0)
            .resizable(false)
            .collapsible(false)
            .show(ctx, |ui| {
                ui.label(format!("{}: {count}", self.localizer.tr("panel-selected")));
                ui.horizontal(|ui| {
                    ui.label(label);
                    ui.add(egui::TextEdit::singleline(&mut self.ui.net.name).desired_width(220.0));
                });
                ui.label(
                    egui::RichText::new(hint)
                        .size(9.5)
                        .color(self.theme.text_tertiary()),
                );
                ui.separator();
                ui.horizontal(|ui| {
                    if ui.button(cancel_label).clicked() {
                        cancel = true;
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.button(apply_label).clicked() {
                            apply = true;
                        }
                    });
                });
            });
        self.ui.net.open = open && !cancel;
        if apply {
            let targets = self
                .ui
                .net
                .targets
                .iter()
                .map(|hit| (hit.layer, hit.object))
                .collect::<Vec<_>>();
            let name = self.ui.net.name.trim();
            let net = (!name.is_empty()).then_some(name);
            match etcharion_ops::set_net(&mut self.board, &mut self.history, &targets, net) {
                Ok(_) => {
                    self.rebuild();
                    self.saved = Some(self.localizer.tr("net-set"));
                    self.ui.net.open = false;
                }
                Err(error) => self.saved = Some(error.to_string()),
            }
        }
    }
}
