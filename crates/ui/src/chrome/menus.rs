//! File, Edit, View and the Origins submenu.

use crate::*;

impl Shell {
    /// Edit-menu entry for the Preferences window.
    pub(crate) fn preferences_item(&mut self, ui: &mut egui::Ui) {
        ui.separator();
        let label = format!("{}    Ctrl+,", self.localizer.tr("menu-preferences"));
        if ui.button(label).clicked() {
            self.show_preferences = true;
            ui.close();
        }
    }

    /// The Origins menu: arm one origin, or open the datum dialog.
    pub(crate) fn origins_menu(&mut self, ui: &mut egui::Ui) {
        ui.menu_button(self.localizer.tr("menu-origins"), |ui| {
            if ui.button(self.localizer.tr("origin-space")).clicked() {
                self.origins_ui.pending = Some(OriginKind::Space);
                ui.close();
            }
            if ui.button(self.localizer.tr("origin-grid")).clicked() {
                self.origins_ui.pending = Some(OriginKind::Grid);
                ui.close();
            }
            if ui.button(self.localizer.tr("origin-film-box")).clicked() {
                self.origins_ui.pending = Some(OriginKind::FilmBox);
                ui.close();
            }
            if ui.button(self.localizer.tr("origin-panel-array")).clicked() {
                self.origins_ui.pending = Some(OriginKind::PanelArray);
                ui.close();
            }
            ui.separator();
            if ui.button(self.localizer.tr("origin-datum")).clicked() {
                self.origins_ui.pick = self.cursor.world;
                self.origins_ui.x_mm = 0.0;
                self.origins_ui.y_mm = 0.0;
                self.origins_ui.show = true;
                ui.close();
            }
            if ui.button(self.localizer.tr("origin-reset")).clicked() {
                self.board.origins.reset();
                self.refresh_overlay();
                ui.close();
            }
        });
    }

    /// View menu: toolbar placement, density, pointer profile, labels.
    /// Edit menu: history, transforms, selection commands and Preferences.
    pub(crate) fn edit_menu(&mut self, ui: &mut egui::Ui) {
        ui.menu_button(self.localizer.tr("menu-edit"), |ui| {
            if ui
                .button(format!("{}    Ctrl+Z", self.localizer.tr("action-undo")))
                .clicked()
            {
                if self.ui.documents.active == crate::documents::DocumentId::Panel {
                    self.saved = Some(self.localizer.tr("panel-source-edit"));
                } else if self.history.undo(&mut self.board).is_some() {
                    self.rebuild();
                }
            }
            if ui
                .button(format!("{}    Ctrl+U", self.localizer.tr("action-redo")))
                .clicked()
            {
                if self.ui.documents.active == crate::documents::DocumentId::Panel {
                    self.saved = Some(self.localizer.tr("panel-source-edit"));
                } else if self.history.redo(&mut self.board).is_some() {
                    self.rebuild();
                }
                ui.close();
            }
            ui.separator();
            if ui
                .button(format!("{}    Ctrl+F", self.localizer.tr("action-find")))
                .clicked()
            {
                self.focus_find();
                ui.close();
            }
            if ui
                .button(format!("{}    M", self.localizer.tr("action-move")))
                .clicked()
            {
                self.pending = None;
                self.cursor.move_mode = true;
                self.tool_mode = ToolMode::Select;
                ui.close();
            }
            if ui
                .button(format!("{}    C", self.localizer.tr("action-copy")))
                .on_hover_text(self.localizer.tr("hint-tool-pick"))
                .clicked()
            {
                self.copy_selected();
                ui.close();
            }
            if ui
                .button(format!("{}    Ctrl+R", self.localizer.tr("action-rotate")))
                .on_hover_text(self.localizer.tr("hint-tool-pick"))
                .clicked()
            {
                self.edit_selected(EditAction::Rotate(90.0), 0.0);
                ui.close();
            }
            ui.menu_button(self.localizer.tr("action-mirror"), |ui| {
                if ui
                    .button(format!(
                        "{}    Ctrl+T",
                        self.localizer.tr("action-mirror-x")
                    ))
                    .on_hover_text(self.localizer.tr("hint-tool-pick"))
                    .clicked()
                {
                    self.edit_selected(EditAction::MirrorX, 0.0);
                    ui.close();
                }
                if ui
                    .button(format!(
                        "{}    Shift+Ctrl+T",
                        self.localizer.tr("action-mirror-y")
                    ))
                    .on_hover_text(self.localizer.tr("hint-tool-pick"))
                    .clicked()
                {
                    self.edit_selected(EditAction::MirrorY, 0.0);
                    ui.close();
                }
            });
            if ui
                .button(self.localizer.tr("action-delete"))
                .on_hover_text(self.localizer.tr("hint-tool-pick"))
                .clicked()
            {
                self.edit_selected(EditAction::Delete, 0.0);
                ui.close();
            }
            ui.separator();
            self.origins_menu(ui);
            self.preferences_item(ui);
        });
    }

    /// File menu: open, recent files, save and quit.
    pub(crate) fn file_menu(&mut self, ui: &mut egui::Ui) {
        ui.menu_button(self.localizer.tr("menu-file"), |ui| {
            if ui
                .button(format!(
                    "{}    Ctrl+N",
                    self.localizer.tr("action-new-project")
                ))
                .clicked()
            {
                self.new_project();
                ui.close();
            }
            if ui
                .button(format!("{}    Ctrl+O", self.localizer.tr("action-open")))
                .clicked()
            {
                self.start_dialog(FileDialog::Open);
                ui.close();
            }
            let recent = self.layout.recent.clone();
            ui.menu_button(self.localizer.tr("open-recent"), |ui| {
                if recent.is_empty() {
                    ui.weak(self.localizer.tr("open-empty"));
                }
                for entry in recent.iter().take(5) {
                    if ui.button(entry).clicked() {
                        self.open_board(std::path::PathBuf::from(entry));
                        ui.close();
                    }
                }
            });
            ui.separator();
            if ui
                .button(format!("{}    Ctrl+S", self.localizer.tr("action-save")))
                .clicked()
            {
                self.save_project();
                ui.close();
            }
            if ui
                .button(format!(
                    "{}    Shift+Ctrl+S",
                    self.localizer.tr("action-save-as")
                ))
                .clicked()
            {
                self.start_dialog(FileDialog::Save);
                ui.close();
            }
            ui.separator();
            if ui
                .button(format!("{}    Ctrl+I", self.localizer.tr("action-import")))
                .clicked()
            {
                self.start_dialog(FileDialog::Import);
                ui.close();
            }
            if ui.button(self.localizer.tr("action-export")).clicked() {
                self.open_export();
                ui.close();
            }
            if ui.button(self.localizer.tr("action-print")).clicked() {
                self.open_print();
                ui.close();
            }
            ui.separator();
            if ui.button(self.localizer.tr("action-quit")).clicked() {
                ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
            }
        });
    }

    pub(crate) fn view_menu(&mut self, ui: &mut egui::Ui) {
        ui.menu_button(self.localizer.tr("menu-view"), |ui| {
            for (width, key) in [
                (ToolbarWidth::Full, "toolbar-full"),
                (ToolbarWidth::Left, "toolbar-left"),
                (ToolbarWidth::Centered, "toolbar-centred"),
            ] {
                if ui
                    .selectable_label(self.layout.toolbar_width == width, self.localizer.tr(key))
                    .clicked()
                {
                    self.layout.toolbar_width = width;
                }
            }
            ui.separator();
            if ui
                .selectable_label(
                    self.layout.density == Density::Labels,
                    self.localizer.tr("density-labels"),
                )
                .clicked()
            {
                self.layout.density = Density::Labels;
            }
            if ui
                .selectable_label(
                    self.layout.density == Density::Icons,
                    self.localizer.tr("density-icons"),
                )
                .clicked()
            {
                self.layout.density = Density::Icons;
            }
            ui.separator();
            ui.checkbox(&mut self.layout.show_hud, self.localizer.tr("camera-hud"));
            ui.checkbox(&mut self.view3d, self.localizer.tr("view-3d"));
            if ui
                .checkbox(
                    &mut self.layout.show_top_parts,
                    self.localizer.tr("view-top-parts"),
                )
                .changed()
                | ui.checkbox(
                    &mut self.layout.show_bottom_parts,
                    self.localizer.tr("view-bottom-parts"),
                )
                .changed()
            {
                self.refresh_overlay();
            }
            ui.checkbox(&mut self.layout.vsync, self.localizer.tr("view-vsync"))
                .on_hover_text(self.localizer.tr("view-vsync-hint"));
            if ui.button(self.localizer.tr("action-stackup")).clicked() {
                self.show_stackup = true;
            }
            ui.separator();
            ui.label(self.localizer.tr("zoom-anchor"));
            for (anchor, key) in [
                (crate::layout::ZoomAnchor::Cursor, "zoom-anchor-cursor"),
                (crate::layout::ZoomAnchor::Centre, "zoom-anchor-centre"),
                (crate::layout::ZoomAnchor::Origin, "zoom-anchor-origin"),
            ] {
                if ui
                    .selectable_label(self.layout.zoom_anchor == anchor, self.localizer.tr(key))
                    .clicked()
                {
                    self.layout.zoom_anchor = anchor;
                }
            }
            ui.separator();
            ui.label(self.localizer.tr("input-profile"));
            for (profile, key) in [
                (InputProfile::Mouse, "input-mouse"),
                (InputProfile::Touchpad, "input-touchpad"),
            ] {
                if ui
                    .selectable_label(self.layout.input == profile, self.localizer.tr(key))
                    .clicked()
                {
                    self.layout.input = profile;
                }
            }
            ui.separator();
            // The board's annotations, in the order the reference's View menu
            // gives them: D-codes first, then the three that are new.
            self.view_show_menu(ui);
            ui.menu_button(self.localizer.tr("view-compositing"), |ui| {
                for (mode, key) in [
                    (crate::layout::Compositing::Over, "view-compositing-over"),
                    (crate::layout::Compositing::Under, "view-compositing-under"),
                ] {
                    if ui
                        .selectable_label(self.layout.compositing == mode, self.localizer.tr(key))
                        .clicked()
                    {
                        self.layout.compositing = mode;
                    }
                }
            });

            if ui
                .button(self.localizer.tr("action-reset-layout"))
                .clicked()
            {
                let theme = self.theme;
                self.layout = Layout::default();
                self.theme = theme;
            }
            ui.separator();
            if ui.button(self.localizer.tr("action-workspaces")).clicked() {
                self.show_workspaces = true;
            }
        });
    }

    /// The View menu's Show submenu: what the board draws besides copper.
    fn view_show_menu(&mut self, ui: &mut egui::Ui) {
        ui.menu_button(self.localizer.tr("view-show"), |ui| {
            let mut changed = false;
            changed |= ui
                .checkbox(&mut self.show_labels, self.localizer.tr("action-labels"))
                .changed();
            changed |= ui
                .checkbox(
                    &mut self.layout.show_pin_numbers,
                    self.localizer.tr("view-show-pins"),
                )
                .changed();
            changed |= ui
                .checkbox(
                    &mut self.layout.show_padstack,
                    self.localizer.tr("view-show-padstack"),
                )
                .changed();
            changed |= ui
                .checkbox(
                    &mut self.layout.show_net_names,
                    self.localizer.tr("view-show-nets"),
                )
                .changed();
            changed |= ui
                .checkbox(
                    &mut self.layout.show_part_centroids,
                    self.localizer.tr("view-show-centroids"),
                )
                .changed();
            if changed {
                self.refresh_overlay();
            }
        });
    }
}
