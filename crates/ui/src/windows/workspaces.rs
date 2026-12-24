//! The workspaces window.

use super::stable_window::{WindowSize, bound_content, keep_window_rect, sized_window};
use crate::*;

/// The stable size of the workspaces window: the name row and the saved list
/// open at 440 by 360, may be dragged down to 360 by 260 and never past 720 by
/// 620.
pub(crate) const WORKSPACES_WINDOW: WindowSize =
    WindowSize::new([440.0, 360.0], [360.0, 260.0], [720.0, 620.0]);

impl Shell {
    /// Saves, applies and deletes named workspaces.
    pub(crate) fn workspaces_window(&mut self, ctx: &egui::Context) {
        let mut open = self.menus.show_workspaces;
        let screen = crate::window_area(&self.layout, ctx);
        let target =
            WORKSPACES_WINDOW.open_rect(self.layout.windows.get("workspaces").copied(), screen);
        let forcing = self.menus.workspaces_rect_force.step(open, target);
        let shown = sized_window(
            self.localizer.tr("action-workspaces"),
            "workspaces",
            WORKSPACES_WINDOW,
            target,
            forcing,
        )
        .open(&mut open)
        .show(ctx, |ui| {
            let content = bound_content(ui, target);
            ui.horizontal(|ui| {
                ui.label(self.localizer.tr("panel-workspace-name"));
                ui.add(egui::TextEdit::singleline(&mut self.workspace_name).desired_width(180.0));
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
                crate::ui_kit::empty_state(
                    ui,
                    self.theme,
                    &self.localizer.tr("workspace-empty"),
                    &self.localizer.tr("workspace-empty-body"),
                    (content - 48.0).max(140.0),
                    None,
                );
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
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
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
                        });
                    });
                }
            });

            let mut removed = None;
            if let Some(name) = remove {
                removed = Some(self.workspaces.remove(&name));
            }
            if let Some(workspace) = apply {
                crate::workspace::apply_geometry(&mut self.layout, &workspace.layout);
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
        let keep = keep_window_rect(
            &mut self.menus.workspaces_rect_force,
            WORKSPACES_WINDOW,
            window_rect(&shown),
            target,
            forcing,
            screen,
        );
        if self.layout.windows.get("workspaces") != Some(&keep) {
            self.layout.windows.insert("workspaces".to_owned(), keep);
        }
        self.menus.show_workspaces = open;
    }
}
