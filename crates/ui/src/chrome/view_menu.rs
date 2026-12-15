//! The View menu: four groups of rows, and the state each row sets.
//!
//! The rows are data. `view_menu_body` walks `VIEW_MENU` and draws what it
//! finds, so every entry and its place are in one list a test can read; a row
//! that is not in the list never reaches the screen.

use crate::icons::Icon;
use crate::*;

use super::menus::{check, radio};

/// One thing the View menu changes.
///
/// The variant order is not the menu's order: `VIEW_MENU` is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum ViewAction {
    ToolbarFull,
    ToolbarLeft,
    ToolbarCentred,
    DensityLabels,
    DensityIcons,
    DensityCompact,
    IconSizeSmall,
    IconSizeNormal,
    IconSizeLarge,
    LeftPanel,
    RightPanel,
    Hud,
    Vsync,
    CompositingOver,
    CompositingUnder,
    Stackup,
    Workspaces,
    ResetLayout,
    RebuildGpu,
    RestartRenderer,
    Labels,
    NetNames,
    PinNumbers,
    PartReferences,
    Centroids,
    Padstack,
    TopParts,
    BottomParts,
    ZoomAnchorCursor,
    ZoomAnchorCentre,
    ZoomAnchorOrigin,
    InputMouse,
    InputTouchpad,
}

/// Whether a row has a place in `mode`'s menu.
///
/// Stencil draws no parts and lists none, so the three switches that name them
/// are not offered there; every other row is mode-independent.
pub(super) fn row_in_mode(mode: Mode, action: ViewAction) -> bool {
    crate::parts_view::parts_drawn(mode)
        || !matches!(
            action,
            ViewAction::PartReferences
                | ViewAction::Centroids
                | ViewAction::TopParts
                | ViewAction::BottomParts
        )
}

/// A row: a caption above a run of choices, or an action.
#[derive(Clone, Copy)]
pub(super) enum ViewRow {
    Caption(&'static str),
    Action(ViewAction),
}

/// One titled run of rows, drawn between two separators.
pub(super) struct ViewGroup {
    pub key: &'static str,
    /// Whether the run opens from a top-level row instead of listing its rows.
    pub folded: bool,
    pub rows: &'static [ViewRow],
}

/// The menu, top to bottom: chrome, annotations, parts, camera.
pub(super) const VIEW_MENU: [ViewGroup; 4] = [
    ViewGroup {
        key: "view-group-chrome",
        folded: true,
        rows: &[
            ViewRow::Caption("view-toolbar"),
            ViewRow::Action(ViewAction::ToolbarFull),
            ViewRow::Action(ViewAction::ToolbarLeft),
            ViewRow::Action(ViewAction::ToolbarCentred),
            ViewRow::Caption("view-density"),
            ViewRow::Action(ViewAction::DensityLabels),
            ViewRow::Action(ViewAction::DensityIcons),
            ViewRow::Action(ViewAction::DensityCompact),
            ViewRow::Caption("view-icon-size"),
            ViewRow::Action(ViewAction::IconSizeSmall),
            ViewRow::Action(ViewAction::IconSizeNormal),
            ViewRow::Action(ViewAction::IconSizeLarge),
            ViewRow::Caption("view-panels"),
            ViewRow::Action(ViewAction::LeftPanel),
            ViewRow::Action(ViewAction::RightPanel),
            ViewRow::Action(ViewAction::Hud),
            ViewRow::Action(ViewAction::Vsync),
            ViewRow::Caption("view-compositing"),
            ViewRow::Action(ViewAction::CompositingOver),
            ViewRow::Action(ViewAction::CompositingUnder),
            ViewRow::Action(ViewAction::Stackup),
            ViewRow::Action(ViewAction::Workspaces),
            ViewRow::Action(ViewAction::ResetLayout),
            ViewRow::Action(ViewAction::RebuildGpu),
            ViewRow::Action(ViewAction::RestartRenderer),
        ],
    },
    ViewGroup {
        key: "view-group-annotations",
        folded: true,
        rows: &[
            // The reference's order: D-codes first, then the rest.
            ViewRow::Action(ViewAction::Labels),
            ViewRow::Action(ViewAction::NetNames),
            ViewRow::Action(ViewAction::PinNumbers),
            ViewRow::Action(ViewAction::PartReferences),
            ViewRow::Action(ViewAction::Centroids),
            ViewRow::Action(ViewAction::Padstack),
        ],
    },
    ViewGroup {
        key: "view-group-parts",
        // Two rows: a submenu would cost a click and hide both checked states.
        folded: false,
        rows: &[
            ViewRow::Action(ViewAction::TopParts),
            ViewRow::Action(ViewAction::BottomParts),
        ],
    },
    ViewGroup {
        key: "view-group-camera",
        folded: true,
        rows: &[
            ViewRow::Caption("zoom-anchor"),
            ViewRow::Action(ViewAction::ZoomAnchorCursor),
            ViewRow::Action(ViewAction::ZoomAnchorCentre),
            ViewRow::Action(ViewAction::ZoomAnchorOrigin),
            ViewRow::Caption("input-profile"),
            ViewRow::Action(ViewAction::InputMouse),
            ViewRow::Action(ViewAction::InputTouchpad),
        ],
    },
];

/// The annotation switches, in the order the group lists them.
#[derive(Clone, Copy)]
enum Annotation {
    Labels,
    Nets,
    Pins,
    References,
    Centroids,
    Padstack,
}

/// A panel the chrome group opens, or the layout it resets.
#[derive(Clone, Copy)]
enum Command {
    Stackup,
    Workspaces,
    ResetLayout,
}

/// One side of the board's parts.
#[derive(Clone, Copy)]
enum Side {
    Top,
    Bottom,
}

/// One side stack of the window.
#[derive(Clone, Copy)]
enum PanelSide {
    Left,
    Right,
}

impl Shell {
    /// View menu: four groups over what the window shows and how the board is
    /// annotated, sided and framed.
    pub(crate) fn view_menu(&mut self, ui: &mut egui::Ui) {
        // egui closes a menu on any click inside it, which made every checkbox
        // in Annotations a one-shot: the panel vanished as the toggle changed.
        // A command row closes the menu itself; a toggle leaves it open.
        egui::containers::menu::MenuButton::new(self.localizer.tr("menu-view"))
            .config(
                egui::containers::menu::MenuConfig::new()
                    .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside),
            )
            .ui(ui, |ui| self.view_menu_body(ui));
    }

    /// Draws the list: a submenu row for a folded group, the rows themselves
    /// for one short enough to keep inline.
    fn view_menu_body(&mut self, ui: &mut egui::Ui) {
        let mut previous_inline = false;
        for (index, group) in VIEW_MENU.iter().enumerate() {
            if group.folded {
                if previous_inline {
                    ui.separator();
                }
                self.view_submenu(ui, group);
                previous_inline = false;
            } else {
                if index > 0 {
                    ui.separator();
                }
                self.view_group(ui, group);
                previous_inline = true;
            }
        }
    }

    /// One group behind a top-level row, opened to the side.
    fn view_submenu(&mut self, ui: &mut egui::Ui, group: &'static ViewGroup) {
        let title = self.localizer.tr(group.key);
        let button = self.menu_sub(ui.ctx(), None, title, None);
        let _ = egui::containers::menu::SubMenuButton::from_button(button)
            .ui(ui, |ui| self.view_rows(ui, group.rows));
    }

    /// One group listed in place, under its header.
    fn view_group(&mut self, ui: &mut egui::Ui, group: &'static ViewGroup) {
        let title = self.localizer.tr(group.key);
        ui.label(
            egui::RichText::new(title)
                .small()
                .strong()
                .color(self.theme.text_tertiary()),
        );
        self.view_rows(ui, group.rows);
    }

    /// The rows of one group, in their listed order.
    fn view_rows(&mut self, ui: &mut egui::Ui, rows: &'static [ViewRow]) {
        for row in rows {
            match row {
                ViewRow::Caption(key) => self.view_caption(ui, key),
                // The HUD is a developer's instrument: a release build does not
                // draw its rows at all, so the saved switch cannot be turned on
                // again by a menu click.
                ViewRow::Action(ViewAction::Hud) if !crate::dev_build() => {}
                ViewRow::Action(action) => self.view_action(ui, *action),
            }
        }
    }

    /// A caption above a run of radios inside a group.
    fn view_caption(&mut self, ui: &mut egui::Ui, key: &str) {
        ui.add_space(4.0);
        ui.label(self.localizer.tr(key));
    }

    /// A radio that reports whether it was clicked.
    fn view_radio<T: Copy + PartialEq>(
        &mut self,
        ui: &mut egui::Ui,
        current: T,
        value: T,
        key: &str,
    ) -> bool {
        radio(ui, current == value, self.localizer.tr(key)).clicked()
    }

    /// Applies one row's choice.
    ///
    /// Exhaustive on purpose: a new variant fails to compile until it has a
    /// place to be applied, and the test beside it catches a row left out of
    /// `VIEW_MENU`.
    fn view_action(&mut self, ui: &mut egui::Ui, action: ViewAction) {
        if !row_in_mode(self.mode, action) {
            return;
        }
        match action {
            ViewAction::ToolbarFull => self.view_toolbar(ui, ToolbarWidth::Full),
            ViewAction::ToolbarLeft => self.view_toolbar(ui, ToolbarWidth::Left),
            ViewAction::ToolbarCentred => self.view_toolbar(ui, ToolbarWidth::Centered),
            ViewAction::DensityLabels => self.view_density(ui, Density::Labels),
            ViewAction::DensityIcons => self.view_density(ui, Density::Icons),
            ViewAction::DensityCompact => self.view_density(ui, Density::Compact),
            ViewAction::IconSizeSmall => self.view_icon_size(ui, 0),
            ViewAction::IconSizeNormal => self.view_icon_size(ui, 1),
            ViewAction::IconSizeLarge => self.view_icon_size(ui, 2),
            ViewAction::LeftPanel => self.view_panel_toggle(ui, PanelSide::Left),
            ViewAction::RightPanel => self.view_panel_toggle(ui, PanelSide::Right),
            ViewAction::Hud => {
                check(
                    ui,
                    &mut self.layout.show_hud,
                    self.localizer.tr("camera-hud"),
                );
            }
            ViewAction::Vsync => {
                check(ui, &mut self.layout.vsync, self.localizer.tr("view-vsync"))
                    .on_hover_text(self.localizer.tr("view-vsync-hint"));
            }
            ViewAction::CompositingOver => {
                self.view_compositing(ui, crate::layout::Compositing::Over)
            }
            ViewAction::CompositingUnder => {
                self.view_compositing(ui, crate::layout::Compositing::Under)
            }
            ViewAction::Stackup => self.view_command(ui, Command::Stackup),
            ViewAction::Workspaces => self.view_command(ui, Command::Workspaces),
            ViewAction::ResetLayout => self.view_command(ui, Command::ResetLayout),
            ViewAction::RebuildGpu => self.view_rebuild(ui),
            ViewAction::RestartRenderer => self.view_restart(ui),
            ViewAction::Labels => self.view_annotation(ui, Annotation::Labels),
            ViewAction::NetNames => self.view_annotation(ui, Annotation::Nets),
            ViewAction::PinNumbers => self.view_annotation(ui, Annotation::Pins),
            ViewAction::PartReferences => self.view_annotation(ui, Annotation::References),
            ViewAction::Centroids => self.view_annotation(ui, Annotation::Centroids),
            ViewAction::Padstack => self.view_annotation(ui, Annotation::Padstack),
            ViewAction::TopParts => self.view_side(ui, Side::Top),
            ViewAction::BottomParts => self.view_side(ui, Side::Bottom),
            ViewAction::ZoomAnchorCursor => {
                self.view_zoom_anchor(ui, crate::layout::ZoomAnchor::Cursor)
            }
            ViewAction::ZoomAnchorCentre => {
                self.view_zoom_anchor(ui, crate::layout::ZoomAnchor::Centre)
            }
            ViewAction::ZoomAnchorOrigin => {
                self.view_zoom_anchor(ui, crate::layout::ZoomAnchor::Origin)
            }
            ViewAction::InputMouse => self.view_input(ui, InputProfile::Mouse),
            ViewAction::InputTouchpad => self.view_input(ui, InputProfile::Touchpad),
        }
    }

    /// The three widths of the ribbon.
    fn view_toolbar(&mut self, ui: &mut egui::Ui, width: ToolbarWidth) {
        let key = match width {
            ToolbarWidth::Full => "toolbar-full",
            ToolbarWidth::Left => "toolbar-left",
            ToolbarWidth::Centered => "toolbar-centred",
            // The strip is not offered here; only a saved layout names it.
            ToolbarWidth::Strip => return,
        };
        if self.view_radio(ui, self.layout.toolbar_width, width, key) {
            self.layout.toolbar_width = width;
        }
    }

    /// The three densities of the chrome.
    fn view_density(&mut self, ui: &mut egui::Ui, density: Density) {
        let key = match density {
            Density::Labels => "density-labels",
            Density::Icons => "density-icons",
            Density::Compact => "density-compact",
        };
        if self.view_radio(ui, self.layout.density, density, key) {
            self.layout.density = density;
        }
    }

    /// The three icon steps: Small, Normal and Large.
    ///
    /// The step multiplies the ribbon icon, its cell and the band; the caption
    /// keeps its font size, so the choice redraws the same row taller, not a
    /// different row.
    fn view_icon_size(&mut self, ui: &mut egui::Ui, step: usize) {
        let key = ["icon-size-small", "icon-size-normal", "icon-size-large"][step];
        let scale = layout::ICON_SCALES[step];
        if self.view_radio(ui, self.layout.icon_scale, scale, key) {
            self.layout.icon_scale = scale;
        }
    }

    /// One side stack's show/hide switch.
    ///
    /// The panel is hidden as a whole, width and gap included, so the canvas
    /// takes its room; the edge stub, the binding and this row bring it back.
    fn view_panel_toggle(&mut self, ui: &mut egui::Ui, side: PanelSide) {
        let (key, shortcut, visible) = match side {
            PanelSide::Left => (
                "view-left-panel",
                crate::shortcuts::Shortcut::LeftStack,
                !self.layout.left.collapsed,
            ),
            PanelSide::Right => (
                "view-right-panel",
                crate::shortcuts::Shortcut::RightStack,
                !self.layout.right.collapsed,
            ),
        };
        let mut shown = visible;
        let label = self.localizer.tr(key);
        let response = check(ui, &mut shown, label);
        let hint = self
            .shortcut_hint(shortcut)
            .map(|keys| self.localizer.tr_args("view-panel-hint", &[("keys", keys)]));
        let response = match hint {
            Some(hint) => response.on_hover_text(hint),
            None => response,
        };
        if response.changed() {
            match side {
                PanelSide::Left => self.layout.left.collapsed = !shown,
                PanelSide::Right => self.layout.right.collapsed = !shown,
            }
        }
    }

    /// Which layer wins where two overlap.
    fn view_compositing(&mut self, ui: &mut egui::Ui, mode: crate::layout::Compositing) {
        let key = match mode {
            crate::layout::Compositing::Over => "view-compositing-over",
            crate::layout::Compositing::Under => "view-compositing-under",
        };
        if self.view_radio(ui, self.layout.compositing, mode, key) {
            self.layout.compositing = mode;
        }
    }

    /// Where a zoom keeps the board still.
    fn view_zoom_anchor(&mut self, ui: &mut egui::Ui, anchor: crate::layout::ZoomAnchor) {
        let key = match anchor {
            crate::layout::ZoomAnchor::Cursor => "zoom-anchor-cursor",
            crate::layout::ZoomAnchor::Centre => "zoom-anchor-centre",
            crate::layout::ZoomAnchor::Origin => "zoom-anchor-origin",
        };
        if self.view_radio(ui, self.layout.zoom_anchor, anchor, key) {
            self.layout.zoom_anchor = anchor;
        }
    }

    /// How the pointer's gestures are read.
    fn view_input(&mut self, ui: &mut egui::Ui, profile: InputProfile) {
        let key = match profile {
            InputProfile::Mouse => "input-mouse",
            InputProfile::Touchpad => "input-touchpad",
        };
        if self.view_radio(ui, self.layout.input, profile, key) {
            self.layout.input = profile;
        }
    }

    /// One annotation switch; a change repaints the overlay.
    fn view_annotation(&mut self, ui: &mut egui::Ui, which: Annotation) {
        let (value, key) = match which {
            Annotation::Labels => (&mut self.layout.show_labels, "action-labels"),
            Annotation::Nets => (&mut self.layout.show_net_names, "view-show-nets"),
            Annotation::Pins => (&mut self.layout.show_pin_numbers, "view-show-pins"),
            Annotation::References => (
                &mut self.layout.show_part_references,
                "view-show-references",
            ),
            Annotation::Centroids => (&mut self.layout.show_part_centroids, "view-show-centroids"),
            Annotation::Padstack => (&mut self.layout.show_padstack, "view-show-padstack"),
        };
        let label = self.localizer.tr(key);
        if check(ui, value, label).changed() {
            self.refresh_overlay();
        }
    }

    /// One side's part overlay; a change repaints it.
    fn view_side(&mut self, ui: &mut egui::Ui, side: Side) {
        let (value, key) = match side {
            Side::Top => (&mut self.layout.show_top_parts, "view-top-parts"),
            Side::Bottom => (&mut self.layout.show_bottom_parts, "view-bottom-parts"),
        };
        let label = self.localizer.tr(key);
        if check(ui, value, label).changed() {
            self.refresh_overlay();
        }
    }

    /// The escape hatch for a black or stale board: rebuild what we own.
    ///
    /// It runs on the click, not while the menu is open, and the shortcut is
    /// printed from the same binding table the rest of the menu reads.
    fn view_rebuild(&mut self, ui: &mut egui::Ui) {
        let shortcut = crate::shortcuts::label(
            crate::shortcuts::Shortcut::RebuildGpu,
            &self.layout.shortcut_overrides,
        );
        if self
            .menu_item(
                ui,
                Some(Icon::Reset),
                self.localizer.tr("action-rebuild-gpu"),
                Some(&shortcut),
            )
            .on_hover_text(self.localizer.tr("action-rebuild-gpu-hint"))
            .clicked()
        {
            self.rebuild_gpu(ui.ctx(), "view menu");
        }
    }

    /// The operator's escape hatch for a presentation that stays black.
    ///
    /// It is the action the owner performs by hand today — a fresh process on
    /// the same board — and it ignores the automatic relaunch cap.
    fn view_restart(&mut self, ui: &mut egui::Ui) {
        let shortcut = crate::shortcuts::label(
            crate::shortcuts::Shortcut::RestartRenderer,
            &self.layout.shortcut_overrides,
        );
        if self
            .menu_item(
                ui,
                Some(Icon::Reset),
                self.localizer.tr("action-restart-renderer"),
                Some(&shortcut),
            )
            .on_hover_text(self.localizer.tr("action-restart-renderer-hint"))
            .clicked()
        {
            self.manual_restart(ui.ctx());
        }
    }

    /// A command row: the panel to open, or the layout to reset.
    fn view_command(&mut self, ui: &mut egui::Ui, command: Command) {
        let (icon, key) = match command {
            Command::Stackup => (Icon::Stack, "action-stackup"),
            Command::Workspaces => (Icon::Workspaces, "action-workspaces"),
            Command::ResetLayout => (Icon::Reset, "action-reset-layout"),
        };
        if self
            .menu_item(ui, Some(icon), self.localizer.tr(key), None)
            .clicked()
        {
            match command {
                Command::Stackup => self.menus.show_stackup = true,
                Command::Workspaces => {
                    self.open_ribbon_window(crate::ribbon::RibbonWindow::Workspaces);
                }
                Command::ResetLayout => {
                    // The menu opens the same guarded question the Preferences
                    // footer draws; a single click never discards a setting.
                    self.preferences.open = true;
                    self.preferences.query.clear();
                    self.preferences.cards_closed = false;
                    self.preferences.reset_all.ask();
                }
            }
            // The menu stays open for toggles, so a command closes it here.
            ui.close();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn actions() -> Vec<ViewAction> {
        VIEW_MENU
            .iter()
            .flat_map(|group| group.rows.iter())
            .filter_map(|row| match row {
                ViewRow::Action(action) => Some(*action),
                ViewRow::Caption(_) => None,
            })
            .collect()
    }

    fn group_actions(group: &ViewGroup) -> Vec<ViewAction> {
        group
            .rows
            .iter()
            .filter_map(|row| match row {
                ViewRow::Action(action) => Some(*action),
                ViewRow::Caption(_) => None,
            })
            .collect()
    }

    #[test]
    fn stencil_offers_no_part_row_and_the_other_modes_offer_all_of_them() {
        for action in [
            ViewAction::PartReferences,
            ViewAction::Centroids,
            ViewAction::TopParts,
            ViewAction::BottomParts,
        ] {
            assert!(!row_in_mode(Mode::Stencil, action), "{action:?} in Stencil");
            for mode in [Mode::Cam, Mode::Dfm, Mode::Panelize] {
                assert!(row_in_mode(mode, action), "{action:?} in {mode:?}");
            }
        }
        assert!(row_in_mode(Mode::Stencil, ViewAction::Labels));
        assert!(row_in_mode(Mode::Stencil, ViewAction::Padstack));
    }

    #[test]
    fn the_view_menu_keeps_every_action_and_adds_none() {
        let mut listed = actions();
        listed.sort_unstable();
        let unique = listed.len();
        listed.dedup();
        assert_eq!(unique, listed.len(), "an action is listed twice");
        let mut expected = vec![
            ViewAction::ToolbarFull,
            ViewAction::ToolbarLeft,
            ViewAction::ToolbarCentred,
            ViewAction::DensityLabels,
            ViewAction::DensityIcons,
            ViewAction::DensityCompact,
            ViewAction::IconSizeSmall,
            ViewAction::IconSizeNormal,
            ViewAction::IconSizeLarge,
            ViewAction::LeftPanel,
            ViewAction::RightPanel,
            ViewAction::Hud,
            ViewAction::Vsync,
            ViewAction::CompositingOver,
            ViewAction::CompositingUnder,
            ViewAction::Stackup,
            ViewAction::Workspaces,
            ViewAction::ResetLayout,
            ViewAction::RebuildGpu,
            ViewAction::RestartRenderer,
            ViewAction::Labels,
            ViewAction::NetNames,
            ViewAction::PinNumbers,
            ViewAction::PartReferences,
            ViewAction::Centroids,
            ViewAction::Padstack,
            ViewAction::TopParts,
            ViewAction::BottomParts,
            ViewAction::ZoomAnchorCursor,
            ViewAction::ZoomAnchorCentre,
            ViewAction::ZoomAnchorOrigin,
            ViewAction::InputMouse,
            ViewAction::InputTouchpad,
        ];
        expected.sort_unstable();
        assert_eq!(listed, expected);
    }

    #[test]
    fn the_view_menu_keeps_each_groups_actions_in_order() {
        let groups: Vec<Vec<ViewAction>> = VIEW_MENU.iter().map(group_actions).collect();
        assert_eq!(
            groups[0],
            vec![
                ViewAction::ToolbarFull,
                ViewAction::ToolbarLeft,
                ViewAction::ToolbarCentred,
                ViewAction::DensityLabels,
                ViewAction::DensityIcons,
                ViewAction::DensityCompact,
                ViewAction::IconSizeSmall,
                ViewAction::IconSizeNormal,
                ViewAction::IconSizeLarge,
                ViewAction::LeftPanel,
                ViewAction::RightPanel,
                ViewAction::Hud,
                ViewAction::Vsync,
                ViewAction::CompositingOver,
                ViewAction::CompositingUnder,
                ViewAction::Stackup,
                ViewAction::Workspaces,
                ViewAction::ResetLayout,
                ViewAction::RebuildGpu,
                ViewAction::RestartRenderer,
            ]
        );
        assert_eq!(
            groups[1],
            vec![
                ViewAction::Labels,
                ViewAction::NetNames,
                ViewAction::PinNumbers,
                ViewAction::PartReferences,
                ViewAction::Centroids,
                ViewAction::Padstack,
            ]
        );
        assert_eq!(
            groups[2],
            vec![ViewAction::TopParts, ViewAction::BottomParts]
        );
        assert_eq!(
            groups[3],
            vec![
                ViewAction::ZoomAnchorCursor,
                ViewAction::ZoomAnchorCentre,
                ViewAction::ZoomAnchorOrigin,
                ViewAction::InputMouse,
                ViewAction::InputTouchpad,
            ]
        );
    }

    #[test]
    fn the_view_menu_has_four_titled_groups() {
        let mut keys = std::collections::BTreeSet::new();
        for group in VIEW_MENU {
            assert!(
                !group.rows.is_empty(),
                "a group without rows is a bare header"
            );
            assert!(group.key.starts_with("view-group-"));
            assert!(keys.insert(group.key), "two groups share a header key");
        }
        assert_eq!(VIEW_MENU.len(), 4);
    }

    #[test]
    fn the_view_menu_folds_the_long_groups_and_keeps_parts_inline() {
        let folded: Vec<&str> = VIEW_MENU
            .iter()
            .filter(|group| group.folded)
            .map(|group| group.key)
            .collect();
        assert_eq!(
            folded,
            [
                "view-group-chrome",
                "view-group-annotations",
                "view-group-camera"
            ]
        );
        let inline: Vec<&str> = VIEW_MENU
            .iter()
            .filter(|group| !group.folded)
            .map(|group| group.key)
            .collect();
        assert_eq!(inline, ["view-group-parts"]);
        // A folded group is one top-level row; an inline one shows its rows.
        let top_level: usize = VIEW_MENU
            .iter()
            .map(|group| if group.folded { 1 } else { group.rows.len() })
            .sum();
        assert_eq!(top_level, 5);
    }
}
