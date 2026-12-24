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
        window_above_chrome(title)
            .open(&mut open)
            .anchor(
                egui::Align2::CENTER_CENTER,
                crate::window_center_offset(&self.layout, ctx),
            )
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
                        .size(10.5)
                        .color(self.theme.text_tertiary()),
                );
                let (applied, cancelled) =
                    crate::widgets::plain_dialog_footer(ui, &self.theme, &self.localizer);
                apply |= applied;
                cancel |= cancelled;
            });
        self.ui.net.open = open && !cancel;
        if apply {
            if let Some(hit) = self
                .ui
                .net
                .targets
                .iter()
                .find(|hit| self.layer_locked(hit.layer))
            {
                self.saved = Some(self.layer_locked_note(hit.layer));
                return;
            }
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
                Err(error) => self.saved = Some(self.edit_error_text(&error)),
            }
        }
    }
}
