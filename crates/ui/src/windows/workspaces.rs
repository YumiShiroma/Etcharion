//! The workspaces window.

use crate::*;

impl Shell {
    /// Saves, applies and deletes named workspaces.
    pub(crate) fn workspaces_window(&mut self, ctx: &egui::Context) {
        let mut open = self.menus.show_workspaces;
        window_above_chrome(self.localizer.tr("action-workspaces"))
            .open(&mut open)
            .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
            .default_size([440.0, 360.0])
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label(self.localizer.tr("panel-workspace-name"));
                    ui.add(
                        egui::TextEdit::singleline(&mut self.workspace_name).desired_width(180.0),
                    );
                    if ui
                        .button(self.localizer.tr("action-save-workspace"))
                        .clicked()
                    {
                        let name = if self.workspace_name.trim().is_empty() {
                            format!(
                                "{} {}",
                                self.localizer.tr("action-workspaces"),
                                self.workspaces.workspaces.len() + 1
                            )
                        } else {
                            self.workspace_name.trim().to_owned()
                        };
                        self.layout.panel_spec = self.editors.panel_spec.clone();
                        let write =
                            self.workspaces
                                .put(&name, self.layout.clone(), self.mode, self.theme);
                        self.workspace_name = name.clone();
                        self.saved = Some(format!(
                            "{}: {name}",
                            self.localizer.tr("status-workspace-saved")
                        ));
                        self.report_write(write);
                    }
                });
                ui.separator();

                if self.workspaces.workspaces.is_empty() {
                    ui.weak(self.localizer.tr("workspace-empty"));
                    return;
                }

                let mut apply = None;
                let mut remove = None;
                egui::ScrollArea::vertical().show(ui, |ui| {
                    for workspace in &self.workspaces.workspaces {
                        ui.horizontal(|ui| {
                            ui.label(egui::RichText::new(&workspace.name).strong());
                            ui.weak(format!(
                                "{} · {}",
                                self.localizer.tr(workspace.mode.key()),
                                self.localizer
                                    .tr(&format!("theme-{}", workspace.theme.name()))
                            ));
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    if ui
                                        .small_button(self.localizer.tr("action-delete-workspace"))
                                        .clicked()
                                    {
                                        remove = Some(workspace.name.clone());
                                    }
                                    if ui
                                        .small_button(self.localizer.tr("action-apply-workspace"))
                                        .clicked()
                                    {
                                        apply = Some(workspace.clone());
                                    }
                                },
                            );
                        });
                    }
                });

                let mut removed = None;
                if let Some(name) = remove {
                    removed = Some(self.workspaces.remove(&name));
                }
                if let Some(workspace) = apply {
                    self.layout = workspace.layout;
                    self.editors.panel_spec = self.layout.panel_spec.clone();
                    self.set_mode(workspace.mode);
                    self.theme = workspace.theme;
                    self.saved = Some(format!(
                        "{}: {}",
                        self.localizer.tr("action-apply-workspace"),
                        workspace.name
                    ));
                }
                if let Some(write) = removed {
                    self.report_write(write);
                }
            });
        self.menus.show_workspaces = open;
    }
}
