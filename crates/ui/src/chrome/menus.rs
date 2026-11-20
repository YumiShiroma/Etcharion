//! File, Edit, View and the Origins submenu.

use crate::icons::Icon;
use crate::origins_ui::origin_key;
use crate::shortcuts::Shortcut;
use crate::*;

/// The width of a row's icon column and the gap after it.
///
/// A row whose control is its own marker - a checkbox, a radio - indents by the
/// same amount, so every label in a menu starts at one x.
pub(super) const ROW_ICON: f32 = 14.0;
/// The gap between the icon and the label.
pub(super) const ROW_GAP: f32 = 7.0;

/// One row of a menu: the icon, the label and the shortcut.
///
/// Every row reserves the icon's width, so the labels of a menu line up whether
/// or not an item carries a picture. The image follows the button's own colour,
/// so a disabled row greys its icon with its text.
fn item_button(
    icons: &icons::IconPack,
    icon: Option<Icon>,
    label: String,
    shortcut: Option<&str>,
) -> egui::Button<'static> {
    let side = egui::vec2(ROW_ICON, ROW_ICON);
    let id = egui::Id::new(("menu-row", label.as_str(), shortcut));
    let icon_atom = match icon {
        Some(icon) => egui::Atom::from(icons.image(icon).fit_to_exact_size(side)),
        // An item without a picture keeps the column: the labels still line up.
        None => egui::Atom::custom(id.with("icon"), side),
    };
    let gap = egui::Atom::custom(id.with("gap"), egui::vec2(ROW_GAP, ROW_ICON));
    let text = match shortcut {
        Some(shortcut) => format!("{label}    {shortcut}"),
        None => label,
    };
    egui::Button::new((icon_atom, gap, egui::Atom::from(text))).image_tint_follows_text_color(true)
}

/// Indents a row that carries its own marker so its label lines up.
pub(super) fn indent(ui: &mut egui::Ui) {
    ui.add_space(ROW_ICON + ROW_GAP);
}

/// A radio row, indented to the icon column.
///
/// The circle is drawn, not implied by a highlight: beside a checkbox row, a
/// highlighted label reads as a disabled item, not as the chosen one.
pub(super) fn radio(ui: &mut egui::Ui, selected: bool, label: String) -> egui::Response {
    ui.horizontal(|ui| {
        indent(ui);
        ui.radio(selected, label)
    })
    .inner
}

/// A checkbox row, indented to the icon column.
pub(super) fn check(ui: &mut egui::Ui, value: &mut bool, label: String) -> egui::Response {
    ui.horizontal(|ui| {
        indent(ui);
        ui.checkbox(value, label)
    })
    .inner
}

impl Shell {
    /// Draws one row of a menu with this shell's pack and theme.
    pub(super) fn menu_item(
        &self,
        ui: &mut egui::Ui,
        icon: Option<Icon>,
        label: String,
        shortcut: Option<&str>,
    ) -> egui::Response {
        ui.add(self.menu_button(icon, label, shortcut))
    }

    /// The button of a plain row, for a caller that has to add a condition.
    pub(super) fn menu_button(
        &self,
        icon: Option<Icon>,
        label: String,
        shortcut: Option<&str>,
    ) -> egui::Button<'static> {
        item_button(&self.icons, icon, label, shortcut)
    }

    /// The row a submenu opens from.
    ///
    /// The chevron is added here rather than by `SubMenuButton::new`, which
    /// would take the atoms away and draw a plain text label in their place.
    /// It is the same bundled glyph the panels use for their groups, so every
    /// machine draws it: a user who cannot see the arrow cannot find the list
    /// behind the row.
    pub(super) fn menu_sub(
        &self,
        icon: Option<Icon>,
        label: String,
        shortcut: Option<&str>,
    ) -> egui::Button<'static> {
        self.menu_button(icon, label, shortcut)
            .right_text(crate::fonts::ICON_CHEVRON_RIGHT)
    }
}

impl Shell {
    /// Edit-menu entry for the Preferences window.
    pub(crate) fn preferences_item(&mut self, ui: &mut egui::Ui) {
        ui.separator();
        if self
            .menu_item(
                ui,
                Some(Icon::Preferences),
                self.localizer.tr("menu-preferences"),
                self.shortcut_hint(Shortcut::Preferences).as_deref(),
            )
            .clicked()
        {
            self.preferences.open = true;
            ui.close();
        }
    }

    /// The Origins menu: arm one origin, or open the datum dialog.
    pub(crate) fn origins_menu(&mut self, ui: &mut egui::Ui) {
        let button = self.menu_sub(Some(Icon::Origins), self.localizer.tr("menu-origins"), None);
        let _ = egui::containers::menu::SubMenuButton::from_button(button)
            .ui(ui, |ui| self.origins_items(ui));
    }

    /// The rows of the Origins menu, shared by the menu bar and the ribbon.
    pub(crate) fn origins_items(&mut self, ui: &mut egui::Ui) {
        for (icon, kind) in [
            (Icon::SpaceOrigin, OriginKind::Space),
            (Icon::GridOrigin, OriginKind::Grid),
            (Icon::FilmBoxOrigin, OriginKind::FilmBox),
            (Icon::PanelArrayOrigin, OriginKind::PanelArray),
        ] {
            let name = self.localizer.tr(origin_key(kind));
            if self.menu_item(ui, Some(icon), name, None).clicked() {
                self.origins_ui.pending = Some(kind);
                ui.close();
            }
        }
        ui.separator();
        if self
            .menu_item(
                ui,
                Some(Icon::DatumOrigin),
                self.localizer.tr("origin-datum"),
                None,
            )
            .clicked()
        {
            self.origins_ui.pick = self.cursor.world;
            self.origins_ui.x_mm = 0.0;
            self.origins_ui.y_mm = 0.0;
            self.origins_ui.show = true;
            ui.close();
        }
        if self
            .menu_item(
                ui,
                Some(Icon::ResetOrigins),
                self.localizer.tr("origin-reset"),
                None,
            )
            .clicked()
            && !self.panel_read_only()
        {
            self.board.origins.reset();
            self.refresh_overlay();
            ui.close();
        }
    }

    /// Edit menu: history, transforms, selection commands and Preferences.
    pub(crate) fn edit_menu(&mut self, ui: &mut egui::Ui) {
        ui.menu_button(self.localizer.tr("menu-edit"), |ui| {
            if self
                .menu_item(
                    ui,
                    Some(Icon::Undo),
                    self.localizer.tr("action-undo"),
                    self.shortcut_hint(Shortcut::Undo).as_deref(),
                )
                .clicked()
            {
                if self.panel_read_only() {
                } else if self.history.undo(&mut self.board).is_some() {
                    self.rebuild();
                }
            }
            if self
                .menu_item(
                    ui,
                    Some(Icon::Redo),
                    self.localizer.tr("action-redo"),
                    self.shortcut_hint(Shortcut::Redo).as_deref(),
                )
                .clicked()
            {
                if self.panel_read_only() {
                } else if self.history.redo(&mut self.board).is_some() {
                    self.rebuild();
                }
                ui.close();
            }
            ui.separator();
            if self
                .menu_item(
                    ui,
                    Some(Icon::Find),
                    self.localizer.tr("action-find"),
                    self.shortcut_hint(Shortcut::Find).as_deref(),
                )
                .clicked()
            {
                self.focus_find();
                ui.close();
            }
            if self
                .menu_item(
                    ui,
                    Some(Icon::Move),
                    self.localizer.tr("action-move"),
                    self.shortcut_hint(Shortcut::Move).as_deref(),
                )
                .clicked()
            {
                self.pending = None;
                self.cursor.move_mode = true;
                self.tool_mode = ToolMode::Select;
                ui.close();
            }
            if self
                .menu_item(
                    ui,
                    Some(Icon::Copy),
                    self.localizer.tr("action-copy"),
                    self.shortcut_hint(Shortcut::Copy).as_deref(),
                )
                .on_hover_text(self.localizer.tr("hint-tool-pick"))
                .clicked()
            {
                self.copy_selected();
                ui.close();
            }
            if self
                .menu_item(
                    ui,
                    Some(Icon::Rotate),
                    self.localizer.tr("action-rotate"),
                    self.shortcut_hint(Shortcut::RotateClockwise).as_deref(),
                )
                .on_hover_text(self.localizer.tr("hint-tool-pick"))
                .clicked()
            {
                self.edit_selected(EditAction::Rotate(90.0), 0.0);
                ui.close();
            }
            self.edit_mirror_menu(ui);
            if self
                .menu_item(
                    ui,
                    Some(Icon::Delete),
                    self.localizer.tr("action-delete"),
                    self.shortcut_hint(Shortcut::Delete).as_deref(),
                )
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

    /// The Edit menu's Mirror submenu: the two axes.
    fn edit_mirror_menu(&mut self, ui: &mut egui::Ui) {
        let button = self.menu_sub(Some(Icon::Mirror), self.localizer.tr("action-mirror"), None);
        let _ = egui::containers::menu::SubMenuButton::from_button(button)
            .ui(ui, |ui| self.mirror_items(ui));
    }

    /// The two axes, shared by the Edit menu and the ribbon.
    pub(crate) fn mirror_items(&mut self, ui: &mut egui::Ui) {
        if self
            .menu_item(
                ui,
                Some(Icon::MirrorX),
                self.localizer.tr("action-mirror-x"),
                self.shortcut_hint(Shortcut::MirrorX).as_deref(),
            )
            .on_hover_text(self.localizer.tr("hint-tool-pick"))
            .clicked()
        {
            self.edit_selected(EditAction::MirrorX, 0.0);
            ui.close();
        }
        if self
            .menu_item(
                ui,
                Some(Icon::MirrorY),
                self.localizer.tr("action-mirror-y"),
                self.shortcut_hint(Shortcut::MirrorY).as_deref(),
            )
            .on_hover_text(self.localizer.tr("hint-tool-pick"))
            .clicked()
        {
            self.edit_selected(EditAction::MirrorY, 0.0);
            ui.close();
        }
    }

    /// File menu: open, recent files, save and quit.
    pub(crate) fn file_menu(&mut self, ui: &mut egui::Ui) {
        ui.menu_button(self.localizer.tr("menu-file"), |ui| {
            if self
                .menu_item(
                    ui,
                    Some(Icon::New),
                    self.localizer.tr("action-new-project"),
                    self.shortcut_hint(Shortcut::NewProject).as_deref(),
                )
                .clicked()
            {
                self.new_project();
                ui.close();
            }
            if self
                .menu_item(
                    ui,
                    Some(Icon::Open),
                    self.localizer.tr("action-open"),
                    self.shortcut_hint(Shortcut::OpenFile).as_deref(),
                )
                .clicked()
            {
                self.start_dialog(FileDialog::Open);
                ui.close();
            }
            self.open_recent_menu(ui);
            ui.separator();
            if self
                .menu_item(
                    ui,
                    Some(Icon::Save),
                    self.localizer.tr("action-save"),
                    self.shortcut_hint(Shortcut::Save).as_deref(),
                )
                .clicked()
            {
                self.save_project();
                ui.close();
            }
            if self
                .menu_item(
                    ui,
                    Some(Icon::Save),
                    self.localizer.tr("action-save-as"),
                    self.shortcut_hint(Shortcut::SaveAs).as_deref(),
                )
                .clicked()
            {
                self.start_dialog(FileDialog::Save);
                ui.close();
            }
            ui.separator();
            if self
                .menu_item(
                    ui,
                    Some(Icon::Import),
                    self.localizer.tr("action-import"),
                    self.shortcut_hint(Shortcut::Import).as_deref(),
                )
                .clicked()
            {
                self.start_dialog(FileDialog::Import);
                ui.close();
            }
            if self
                .menu_item(
                    ui,
                    Some(Icon::Export),
                    self.localizer.tr("action-export"),
                    None,
                )
                .clicked()
            {
                self.open_export();
                ui.close();
            }
            if self
                .menu_item(
                    ui,
                    Some(Icon::Print),
                    self.localizer.tr("action-print"),
                    None,
                )
                .clicked()
            {
                self.open_print();
                ui.close();
            }
            ui.separator();
            if self
                .menu_item(ui, Some(Icon::Quit), self.localizer.tr("action-quit"), None)
                .clicked()
            {
                ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
            }
        });
    }

    /// The File menu's Recent submenu: the projects this build saved or opened.
    ///
    /// A source file the shell read - a Gerber set, an ODB++ archive - is not a
    /// project and cannot be saved back, so it does not belong in a list under
    /// Save. Opening a project counts: it was saved once.
    fn open_recent_menu(&mut self, ui: &mut egui::Ui) {
        let recent = crate::files::project_paths(&self.layout.recent, 5);
        let label = self.localizer.tr("open-recent");
        if recent.is_empty() {
            // Nothing to list. A row that opens an empty box looks broken; a
            // row out of reach says the same thing without the click.
            ui.add_enabled(false, self.menu_button(Some(Icon::Recent), label, None));
            return;
        }
        let button = self.menu_sub(Some(Icon::Recent), label, None);
        let _ = egui::containers::menu::SubMenuButton::from_button(button).ui(ui, |ui| {
            for path in &recent {
                let name = path.file_name().map_or_else(
                    || path.display().to_string(),
                    |name| name.to_string_lossy().into_owned(),
                );
                let folder = crate::files::folder_of(path);
                let row = self.project_row(ui, &name, &folder);
                if row.on_hover_text(path.display().to_string()).clicked() {
                    self.open_board(path.clone());
                    ui.close();
                }
            }
        });
    }

    /// One project of the Recent list: its name, and the folder under it.
    ///
    /// Two lines keep the row as narrow as the longest single one: a menu that
    /// lists full paths side by side grows past the window and reads as a
    /// tooltip, which is how this list looked before.
    fn project_row(&self, ui: &mut egui::Ui, name: &str, folder: &str) -> egui::Response {
        let body = egui::TextStyle::Body.resolve(ui.style());
        let small = egui::TextStyle::Small.resolve(ui.style());
        let mut text = egui::text::LayoutJob::default();
        // The folder is the widest line; wrapping it would turn one row into
        // three, so the menu takes the width instead.
        text.wrap.max_width = f32::INFINITY;
        text.append(
            name,
            0.0,
            egui::TextFormat {
                font_id: body,
                color: egui::Color32::PLACEHOLDER,
                ..Default::default()
            },
        );
        text.append(
            &format!("\n{folder}"),
            0.0,
            egui::TextFormat {
                font_id: small,
                color: self.theme.text_tertiary(),
                ..Default::default()
            },
        );
        // The rows keep the icon column, so their names start where the labels
        // of New project and Open... start.
        let id = egui::Id::new(("menu-recent", name, folder));
        let column = egui::Atom::custom(id, egui::vec2(ROW_ICON, ROW_ICON));
        let gap = egui::Atom::custom(id.with("gap"), egui::vec2(ROW_GAP, ROW_ICON));
        ui.add(egui::Button::new((
            column,
            gap,
            egui::Atom::from(egui::WidgetText::from(text)),
        )))
    }

    /// View menu: placement, density, anchors, overlays, workspaces.
    pub(crate) fn view_menu(&mut self, ui: &mut egui::Ui) {
        ui.menu_button(self.localizer.tr("menu-view"), |ui| self.view_menu_body(ui));
    }

    /// The View menu's items: placement, density, anchors, profiles, overlays.
    fn view_menu_body(&mut self, ui: &mut egui::Ui) {
        ui.label(self.localizer.tr("view-toolbar"));
        for (width, key) in [
            (ToolbarWidth::Full, "toolbar-full"),
            (ToolbarWidth::Left, "toolbar-left"),
            (ToolbarWidth::Centered, "toolbar-centred"),
        ] {
            if radio(
                ui,
                self.layout.toolbar_width == width,
                self.localizer.tr(key),
            )
            .clicked()
            {
                self.layout.toolbar_width = width;
            }
        }
        ui.separator();
        ui.label(self.localizer.tr("view-density"));
        // The same choices as Preferences: a menu that offers two of three
        // leaves a user on Compact unable to see which row is current.
        for (density, key) in [
            (Density::Labels, "density-labels"),
            (Density::Icons, "density-icons"),
            (Density::Compact, "density-compact"),
        ] {
            if radio(ui, self.layout.density == density, self.localizer.tr(key)).clicked() {
                self.layout.density = density;
            }
        }
        ui.separator();
        check(
            ui,
            &mut self.layout.show_hud,
            self.localizer.tr("camera-hud"),
        );
        check(ui, &mut self.view3d, self.localizer.tr("view-3d"));
        if check(
            ui,
            &mut self.layout.show_top_parts,
            self.localizer.tr("view-top-parts"),
        )
        .changed()
            | check(
                ui,
                &mut self.layout.show_bottom_parts,
                self.localizer.tr("view-bottom-parts"),
            )
            .changed()
        {
            self.refresh_overlay();
        }
        check(ui, &mut self.layout.vsync, self.localizer.tr("view-vsync"))
            .on_hover_text(self.localizer.tr("view-vsync-hint"));
        if self
            .menu_item(
                ui,
                Some(Icon::Stack),
                self.localizer.tr("action-stackup"),
                None,
            )
            .clicked()
        {
            self.menus.show_stackup = true;
        }
        self.view_menu_pointer(ui);
        ui.separator();
        // The board's annotations, in the order the reference's View menu
        // gives them: D-codes first, then the three that are new.
        self.view_show_menu(ui);
        let button = self.menu_sub(
            Some(Icon::Layers),
            self.localizer.tr("view-compositing"),
            None,
        );
        let _ = egui::containers::menu::SubMenuButton::from_button(button).ui(ui, |ui| {
            for (mode, key) in [
                (crate::layout::Compositing::Over, "view-compositing-over"),
                (crate::layout::Compositing::Under, "view-compositing-under"),
            ] {
                if radio(ui, self.layout.compositing == mode, self.localizer.tr(key)).clicked() {
                    self.layout.compositing = mode;
                    ui.close();
                }
            }
        });
        if self
            .menu_item(
                ui,
                Some(Icon::Reset),
                self.localizer.tr("action-reset-layout"),
                None,
            )
            .clicked()
        {
            let theme = self.theme;
            self.layout = Layout::default();
            self.theme = theme;
        }
        ui.separator();
        if self
            .menu_item(
                ui,
                Some(Icon::Workspaces),
                self.localizer.tr("action-workspaces"),
                None,
            )
            .clicked()
        {
            self.menus.show_workspaces = true;
        }
    }

    /// The View menu's zoom anchor and pointer profile.
    fn view_menu_pointer(&mut self, ui: &mut egui::Ui) {
        ui.separator();
        ui.label(self.localizer.tr("zoom-anchor"));
        for (anchor, key) in [
            (crate::layout::ZoomAnchor::Cursor, "zoom-anchor-cursor"),
            (crate::layout::ZoomAnchor::Centre, "zoom-anchor-centre"),
            (crate::layout::ZoomAnchor::Origin, "zoom-anchor-origin"),
        ] {
            if radio(
                ui,
                self.layout.zoom_anchor == anchor,
                self.localizer.tr(key),
            )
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
            if radio(ui, self.layout.input == profile, self.localizer.tr(key)).clicked() {
                self.layout.input = profile;
            }
        }
    }

    /// The View menu's Show submenu: what the board draws besides copper.
    fn view_show_menu(&mut self, ui: &mut egui::Ui) {
        let button = self.menu_sub(Some(Icon::Labels), self.localizer.tr("view-show"), None);
        let _ = egui::containers::menu::SubMenuButton::from_button(button).ui(ui, |ui| {
            let mut changed = false;
            changed |= check(
                ui,
                &mut self.layout.show_labels,
                self.localizer.tr("action-labels"),
            )
            .changed();
            changed |= check(
                ui,
                &mut self.layout.show_pin_numbers,
                self.localizer.tr("view-show-pins"),
            )
            .changed();
            changed |= check(
                ui,
                &mut self.layout.show_padstack,
                self.localizer.tr("view-show-padstack"),
            )
            .changed();
            changed |= check(
                ui,
                &mut self.layout.show_net_names,
                self.localizer.tr("view-show-nets"),
            )
            .changed();
            changed |= check(
                ui,
                &mut self.layout.show_part_centroids,
                self.localizer.tr("view-show-centroids"),
            )
            .changed();
            changed |= check(
                ui,
                &mut self.layout.show_part_references,
                self.localizer.tr("view-show-references"),
            )
            .changed();
            if changed {
                self.refresh_overlay();
            }
        });
    }
}
