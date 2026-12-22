//! File, Edit and the Origins submenu.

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
    ctx: &egui::Context,
    icons: &icons::IconPack,
    icon: Option<Icon>,
    label: String,
    shortcut: Option<&str>,
) -> egui::Button<'static> {
    let side = egui::vec2(ROW_ICON, ROW_ICON);
    let id = egui::Id::new(("menu-row", label.as_str(), shortcut));
    let icon_atom = match icon {
        Some(icon) => egui::Atom::from(icons.image(ctx, icon).fit_to_exact_size(side)),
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

/// The two rotate rows of the Edit menu: label key, binding and armed angle.
pub(super) const EDIT_ROTATE_ROWS: [(&str, Shortcut, f64); 2] = [
    ("action-rotate-cw", Shortcut::RotateClockwise, 90.0),
    ("action-rotate-ccw", Shortcut::RotateAnticlockwise, -90.0),
];

/// Draws both right-angle rows and the custom-angle controls, returning the
/// signed angle the clicked control arms.
fn rotate_menu_items(
    ui: &mut egui::Ui,
    localizer: &Localizer,
    icons: &icons::IconPack,
    theme: Theme,
    shortcut: impl Fn(Shortcut) -> Option<String>,
    angle_deg: &mut f32,
    clockwise: &mut bool,
) -> Option<f64> {
    let mut chosen = None;
    for &(label_key, shortcut_key, degrees) in &EDIT_ROTATE_ROWS {
        let label = localizer.tr(label_key);
        let hint = shortcut(shortcut_key);
        if ui
            .add(item_button(
                ui.ctx(),
                icons,
                Some(Icon::Rotate),
                label,
                hint.as_deref(),
            ))
            .on_hover_text(localizer.tr("hint-tool-pick"))
            .clicked()
        {
            chosen = Some(degrees);
        }
    }
    ui.separator();
    ui.horizontal(|ui| {
        ui.label(localizer.tr("rotate-angle"));
        crate::panels::field_box(ui, theme, |ui| {
            ui.style_mut().drag_value_text_style = egui::TextStyle::Monospace;
            ui.style_mut()
                .text_styles
                .insert(egui::TextStyle::Monospace, egui::FontId::monospace(13.0));
            ui.spacing_mut().interact_size = egui::vec2(20.0, 16.0);
            ui.add_sized(
                [30.0, 16.0],
                egui::DragValue::new(angle_deg)
                    .range(0.0..=360.0)
                    .speed(1.0)
                    .suffix(localizer.tr("rotate-degrees-suffix")),
            )
        });
    });
    *angle_deg = crate::rotate::clamp_angle(*angle_deg);
    ui.horizontal(|ui| {
        ui.radio_value(clockwise, true, localizer.tr("rotate-direction-cw"));
        ui.radio_value(clockwise, false, localizer.tr("rotate-direction-ccw"));
    });
    let signed = crate::rotate::signed_degrees(*angle_deg, *clockwise);
    let action = crate::rotate::rotate_label(localizer, signed);
    let label = localizer.tr_args("rotate-apply-angle", &[("action", action)]);
    if ui
        .add(item_button(
            ui.ctx(),
            icons,
            Some(Icon::Rotate),
            label,
            None,
        ))
        .on_hover_text(localizer.tr("hint-tool-pick"))
        .clicked()
    {
        chosen = Some(signed);
    }
    chosen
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
        ui.add(self.menu_button(ui.ctx(), icon, label, shortcut))
    }

    /// The button of a plain row, for a caller that has to add a condition.
    pub(super) fn menu_button(
        &self,
        ctx: &egui::Context,
        icon: Option<Icon>,
        label: String,
        shortcut: Option<&str>,
    ) -> egui::Button<'static> {
        item_button(ctx, &self.icons, icon, label, shortcut)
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
        ctx: &egui::Context,
        icon: Option<Icon>,
        label: String,
        shortcut: Option<&str>,
    ) -> egui::Button<'static> {
        self.menu_button(ctx, icon, label, shortcut)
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
            self.open_ribbon_window(crate::ribbon::RibbonWindow::Preferences);
            ui.close();
        }
    }

    /// The Origins menu: arm one origin, or open the datum dialog.
    pub(crate) fn origins_menu(&mut self, ui: &mut egui::Ui) {
        let button = self.menu_sub(
            ui.ctx(),
            Some(Icon::Origins),
            self.localizer.tr("menu-origins"),
            None,
        );
        let _ = egui::containers::menu::SubMenuButton::from_button(button)
            .ui(ui, |ui| self.origins_items(ui));
    }

    /// The rows of the Origins menu, shared by the menu bar and the ribbon.
    pub(crate) fn origins_items(&mut self, ui: &mut egui::Ui) {
        // The list is the same in every mode. The stencil datum is stored with
        // the board and read by the stencil export, so it is set from where the
        // operator happens to be; only its marker belongs to the stencil stage.
        let rows = vec![
            (Icon::SpaceOrigin, OriginKind::Space),
            (Icon::GridOrigin, OriginKind::Grid),
            (Icon::FilmBoxOrigin, OriginKind::FilmBox),
            (Icon::PanelArrayOrigin, OriginKind::PanelArray),
            (Icon::Generate, OriginKind::Stencil),
        ];
        for (icon, kind) in rows {
            let name = self.localizer.tr(origin_key(kind));
            if self.menu_item(ui, Some(icon), name, None).clicked() {
                self.arm_origin(kind);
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
                self.undo_last();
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
                self.redo_last();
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
                .on_hover_text(self.localizer.tr("tool-hint-move"))
                .clicked()
            {
                self.arm_move();
                ui.close();
            }
            self.edit_copy_menu(ui);
            self.rotate_items(ui);
            self.edit_mirror_menu(ui);
            if self
                .menu_item(
                    ui,
                    Some(Icon::Delete),
                    self.localizer.tr("action-delete"),
                    self.shortcut_hint(Shortcut::Delete).as_deref(),
                )
                .on_hover_text(self.localizer.tr("tool-hint-delete"))
                .clicked()
            {
                // The menu item and both keys are one command, and a command
                // stands before the objects: they all arm Delete, which picks
                // the tab tool on the built panel and the board tool otherwise.
                self.arm_delete();
                ui.close();
            }
            if self
                .menu_item(ui, Some(Icon::Cut), self.localizer.tr("action-trim"), None)
                .clicked()
            {
                self.arm_command(Command::Trim(TrimMode::Line));
                ui.close();
            }
            ui.separator();
            self.origins_menu(ui);
            self.preferences_item(ui);
        });
    }

    /// The Edit menu's Copy submenu: target layer and the arm row.
    fn edit_copy_menu(&mut self, ui: &mut egui::Ui) {
        let shortcut = self.shortcut_hint(Shortcut::Copy);
        let button = self.menu_sub(
            ui.ctx(),
            Some(Icon::Copy),
            self.localizer.tr("action-copy"),
            shortcut.as_deref(),
        );
        let _ = egui::containers::menu::SubMenuButton::from_button(button)
            .ui(ui, |ui| self.copy_items(ui));
    }

    /// The Copy target-layer selector and the row that arms Copy.
    pub(crate) fn copy_items(&mut self, ui: &mut egui::Ui) {
        let title = self.localizer.tr("copy-target-layer");
        ui.label(
            egui::RichText::new(title)
                .small()
                .strong()
                .color(self.theme.text_tertiary()),
        );
        let mut chosen = self.ui.move_copy.copy_target;
        let same = self.localizer.tr("copy-target-same");
        if radio(ui, chosen == crate::move_copy::CopyTarget::Same, same).clicked() {
            chosen = crate::move_copy::CopyTarget::Same;
        }
        let layers: Vec<(usize, String)> = self
            .board
            .layers
            .iter()
            .enumerate()
            .filter(|(index, _)| !self.layer_locked(*index))
            .map(|(index, layer)| (index, layer.name.clone()))
            .collect();
        egui::ScrollArea::vertical()
            .id_salt("copy-target-layers")
            .max_height(180.0)
            .show(ui, |ui| {
                for (index, name) in layers {
                    if radio(
                        ui,
                        chosen == crate::move_copy::CopyTarget::Layer(index),
                        name,
                    )
                    .clicked()
                    {
                        chosen = crate::move_copy::CopyTarget::Layer(index);
                    }
                }
            });
        self.ui.move_copy.copy_target = chosen;
        ui.separator();
        let shortcut = self.shortcut_hint(Shortcut::Copy);
        let label = self.localizer.tr("action-copy");
        let hint = self.localizer.tr("hint-copy");
        if self
            .menu_item(ui, Some(Icon::Copy), label, shortcut.as_deref())
            .on_hover_text(hint)
            .clicked()
        {
            self.arm_command(Command::Copy);
            ui.close();
        }
    }

    /// The Edit menu's Mirror submenu: the two axes.
    fn edit_mirror_menu(&mut self, ui: &mut egui::Ui) {
        let button = self.menu_sub(
            ui.ctx(),
            Some(Icon::Mirror),
            self.localizer.tr("action-mirror"),
            None,
        );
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
            self.arm_command(Command::MirrorX);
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
            self.arm_command(Command::MirrorY);
            ui.close();
        }
    }

    /// The rotation controls, shared by the Edit menu and the ribbon.
    pub(crate) fn rotate_items(&mut self, ui: &mut egui::Ui) {
        let mut angle = self.layout.rotate_angle_deg;
        let mut clockwise = self.layout.rotate_clockwise;
        let chosen = {
            let shortcut = |key| self.shortcut_hint(key);
            rotate_menu_items(
                ui,
                &self.localizer,
                &self.icons,
                self.theme,
                shortcut,
                &mut angle,
                &mut clockwise,
            )
        };
        self.layout.rotate_angle_deg = crate::rotate::clamp_angle(angle);
        self.layout.rotate_clockwise = clockwise;
        if let Some(degrees) = chosen {
            self.arm_rotate(degrees);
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
                self.request_new_project();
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
            self.file_save_items(ui);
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
                self.request_close(ui.ctx());
            }
        });
    }

    /// Save, Save As, Share and Recovery entries of the File menu.
    fn file_save_items(&mut self, ui: &mut egui::Ui) {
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
        if self
            .menu_item(
                ui,
                Some(Icon::Export),
                self.localizer.tr("action-share"),
                None,
            )
            .clicked()
        {
            self.start_dialog(FileDialog::Share);
            ui.close();
        }
        if self
            .menu_item(
                ui,
                Some(Icon::Save),
                self.localizer.tr("action-recovery"),
                None,
            )
            .clicked()
        {
            self.start_dialog(FileDialog::Recovery);
            ui.close();
        }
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
            ui.add_enabled(
                false,
                self.menu_button(ui.ctx(), Some(Icon::Recent), label, None),
            );
            return;
        }
        let button = self.menu_sub(ui.ctx(), Some(Icon::Recent), label, None);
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
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui_kittest::Harness;
    use egui_kittest::kittest::{NodeT, Queryable};

    fn shortcut_hint(shortcut: Shortcut) -> Option<String> {
        let text = crate::shortcuts::label(shortcut, &std::collections::BTreeMap::new());
        (!text.is_empty()).then_some(text)
    }

    #[test]
    fn the_edit_menu_offers_both_rotate_directions_with_their_keys() {
        assert_eq!(
            EDIT_ROTATE_ROWS,
            [
                ("action-rotate-cw", Shortcut::RotateClockwise, 90.0),
                ("action-rotate-ccw", Shortcut::RotateAnticlockwise, -90.0),
            ]
        );
        for (locale, cw, ccw) in [
            ("en", "Rotate 90° clockwise", "Rotate 90° anticlockwise"),
            (
                "ru",
                "Повернуть на 90° по часовой",
                "Повернуть на 90° против часовой",
            ),
        ] {
            let localizer = Localizer::new(locale).expect("the test locale loads");
            assert_eq!(localizer.tr("action-rotate-cw"), cw);
            assert_eq!(localizer.tr("action-rotate-ccw"), ccw);
            assert_eq!(
                localizer.tr("action-rotate"),
                if locale == "en" {
                    "Rotate…"
                } else {
                    "Повернуть…"
                }
            );
        }
    }

    #[test]
    fn clicking_each_edit_menu_rotate_row_arms_its_direction() {
        for (locale, label_key, shortcut_key, shortcut_text, degrees) in [
            (
                "en",
                "action-rotate-cw",
                Shortcut::RotateClockwise,
                "Ctrl+R",
                90.0,
            ),
            (
                "en",
                "action-rotate-ccw",
                Shortcut::RotateAnticlockwise,
                "Shift+Ctrl+R",
                -90.0,
            ),
            (
                "ru",
                "action-rotate-cw",
                Shortcut::RotateClockwise,
                "Ctrl+R",
                90.0,
            ),
            (
                "ru",
                "action-rotate-ccw",
                Shortcut::RotateAnticlockwise,
                "Shift+Ctrl+R",
                -90.0,
            ),
        ] {
            let localizer = Localizer::new(locale).expect("the test locale loads");
            let icon_set = icons::IconPack::at(None);
            let label = localizer.tr(label_key);
            let mut harness = Harness::builder()
                .with_size(egui::vec2(360.0, 220.0))
                .build_ui_state(
                    |ui, chosen: &mut Option<f64>| {
                        Theme::Dark.apply(ui.ctx());
                        let mut angle = 90.0_f32;
                        let mut clockwise = true;
                        let theme = Theme::Dark;
                        ui.menu_button(localizer.tr("menu-edit"), |ui| {
                            if let Some(armed) = rotate_menu_items(
                                ui,
                                &localizer,
                                &icon_set,
                                theme,
                                shortcut_hint,
                                &mut angle,
                                &mut clockwise,
                            ) {
                                *chosen = Some(armed);
                                ui.close();
                            }
                        });
                    },
                    None,
                );
            harness.run();
            harness.get_by_label(&localizer.tr("menu-edit")).click();
            harness.run();
            let row = harness
                .query_all_by_label_contains(&label)
                .into_iter()
                .find(|node| {
                    node.accesskit_node()
                        .label()
                        .is_some_and(|text| text.contains(shortcut_text))
                })
                .unwrap_or_else(|| {
                    panic!("{locale}: the Edit menu lacks {label} with {shortcut_text}")
                });
            row.click();
            harness.run();
            assert_eq!(*harness.state(), Some(degrees), "{locale}: {label}");
            assert_eq!(shortcut_hint(shortcut_key).as_deref(), Some(shortcut_text));
        }
    }

    #[test]
    fn the_custom_rotate_controls_apply_the_signed_angle() {
        let localizer = crate::test_support::english();
        let icon_set = icons::IconPack::at(None);
        let mut harness = Harness::builder()
            .with_size(egui::vec2(360.0, 260.0))
            .build_ui_state(
                |ui, chosen: &mut Option<f64>| {
                    Theme::Dark.apply(ui.ctx());
                    let mut angle = 45.0_f32;
                    let mut clockwise = false;
                    let theme = Theme::Dark;
                    ui.menu_button(localizer.tr("menu-edit"), |ui| {
                        if let Some(armed) = rotate_menu_items(
                            ui,
                            &localizer,
                            &icon_set,
                            theme,
                            shortcut_hint,
                            &mut angle,
                            &mut clockwise,
                        ) {
                            *chosen = Some(armed);
                            ui.close();
                        }
                    });
                },
                None,
            );
        harness.run();
        harness.get_by_label(&localizer.tr("menu-edit")).click();
        harness.run();
        let row = harness
            .query_by_label_contains("Apply Rotate 45° anticlockwise")
            .expect("the custom angle control names its signed angle");
        row.click();
        harness.run();
        assert_eq!(*harness.state(), Some(-45.0));
    }
}
