//! The tool ribbon and the tool table.

use crate::preferences::PrefTopic;
use crate::*;

use crate::icons::Icon;
use crate::ribbon::{self, RibbonAction, RibbonWindow};

impl Shell {
    /// The ribbon for the current mode.
    ///
    /// Every mode reads one arrangement; an entry the mode cannot run is left
    /// out of its row but stays in the list Preferences edits.
    pub(crate) fn toolbar(&mut self, ui: &mut egui::Ui) {
        self.toolbar_body(ui);
    }

    /// The toolbar body, with the right-side status left out while measuring.
    fn toolbar_body(&mut self, ui: &mut egui::Ui) {
        // A crowded row keeps its buttons on one line and scrolls rather than
        // running past the band; a row that fits is drawn as it is. A full band
        // keeps its row packed at the standard pitch and spends the spare width
        // on the two margins instead of on the gaps between groups.
        let overflow = self.ui.ribbon_content_w > ui.available_width() + 0.5;
        let leading = if overflow || self.layout.toolbar_width != ToolbarWidth::Full {
            0.0
        } else {
            full_row_leading(ui.available_width(), self.ui.ribbon_content_w)
        };
        let response = if overflow {
            egui::ScrollArea::horizontal()
                .id_salt("ribbon-overflow")
                .max_height(ui.available_height())
                .auto_shrink([false, true])
                .show(ui, |ui| self.toolbar_row(ui, 0.0))
                .inner
        } else {
            self.toolbar_row(ui, leading)
        };
        response
            .response
            .context_menu(|ui| self.ribbon_context_menu(ui));
    }

    /// One row of the mode's entries, before the band is sized or scrolled.
    fn toolbar_row(&mut self, ui: &mut egui::Ui, leading: f32) -> egui::InnerResponse<()> {
        if self.mode == Mode::Dfm {
            let narrow = self.ui.ribbon_narrow;
            return ui.horizontal(|ui| {
                ui.add_space(leading + DFM_EDGE_PAD);
                self.ribbon_icons(ui, narrow);
                ui.add_space(DFM_EDGE_PAD);
            });
        }
        ui.horizontal_centered(|ui| {
            ui.add_space(leading);
            self.ribbon_icons(ui, false)
        })
    }

    /// The edge padding the row itself adds, on both sides together.
    fn ribbon_inset(&self) -> f32 {
        if self.mode == Mode::Dfm {
            2.0 * DFM_EDGE_PAD
        } else {
            0.0
        }
    }

    /// The cell size the current mode and density draw.
    ///
    /// The width comes from [`Self::ribbon_measurement`], which measured the
    /// widest caption before the row was sized; the height and label size are
    /// the density's own.
    fn ribbon_metrics(&self) -> layout::RibbonMetrics {
        layout::ribbon_metrics(
            self.layout.density,
            self.layout.toolbar_h,
            self.layout.icon_scale,
        )
        .with_cell_width(self.ui.ribbon_cell_w)
    }

    /// The common arrangement, drawn in order with the separators it stores.
    /// A narrow DFM window folds the tail into a More menu.
    fn ribbon_icons(&mut self, ui: &mut egui::Ui, narrow: bool) {
        let entries = ribbon::actions_for(&self.layout, self.mode);
        if narrow {
            // A divider cannot end the folded part: the More button draws its
            // own separator, and two in a row would read as one broken group.
            let mut split = entries.len().min(4);
            while split > 0 && entries[split - 1] == ribbon::RibbonEntry::Separator {
                split -= 1;
            }
            let (primary, rest) = entries.split_at(split);
            ribbon_row(ui, primary, |ui, action| self.ribbon_action(ui, action));
            let rest: Vec<RibbonAction> = rest.iter().filter_map(|entry| entry.action()).collect();
            if !rest.is_empty() {
                ui.separator();
                ui.menu_button(
                    egui::RichText::new(self.localizer.tr("action-more")).size(11.0),
                    |ui| {
                        for action in rest {
                            self.ribbon_more_entry(ui, action);
                        }
                    },
                );
            }
            return;
        }
        ribbon_row(ui, &entries, |ui, action| self.ribbon_action(ui, action));
    }

    /// One row of the narrow ribbon's More menu.
    ///
    /// A folded entry keeps the submenu it has on the full row. Origins and
    /// Mirror used to run as plain buttons, whose action arm is empty, so the
    /// two rows did nothing when the ribbon was too narrow.
    fn ribbon_more_entry(&mut self, ui: &mut egui::Ui, action: RibbonAction) {
        let label = self.localizer.tr(action.label_key());
        if matches!(
            action,
            RibbonAction::Origins
                | RibbonAction::Mirror
                | RibbonAction::Rotate
                | RibbonAction::Copy
        ) {
            ui.menu_button(label, |ui| match action {
                RibbonAction::Origins => self.origins_items(ui),
                RibbonAction::Rotate => self.rotate_items(ui),
                RibbonAction::Copy => self.copy_items(ui),
                _ => self.mirror_items(ui),
            });
            return;
        }
        if ui.button(label).clicked() {
            self.run_ribbon_action(action);
            ui.close();
        }
    }

    /// The ribbon's own menu: the one editor for the arrangement it draws.
    fn ribbon_context_menu(&mut self, ui: &mut egui::Ui) {
        if ui
            .button(self.localizer.tr("action-customise-ribbon"))
            .clicked()
        {
            self.open_ribbon_preferences();
            ui.close();
        }
        if ribbon::is_customised(&self.layout)
            && ui.button(self.localizer.tr("prefs-ribbon-reset")).clicked()
        {
            self.open_ribbon_preferences();
            self.preferences.reset_ribbon_all.ask();
            ui.close();
        }
    }

    fn open_ribbon_preferences(&mut self) {
        self.preferences.open = true;
        self.preferences.query.clear();
        self.preferences.cards_closed = false;
        self.layout.preferences_topic = PrefTopic::ALL
            .iter()
            .position(|topic| *topic == PrefTopic::Tools)
            .unwrap_or(0);
    }

    /// Draws one entry and, on a click, runs it.
    fn ribbon_action(&mut self, ui: &mut egui::Ui, action: RibbonAction) {
        let metrics = self.ribbon_metrics();
        if matches!(
            action,
            RibbonAction::Origins
                | RibbonAction::Mirror
                | RibbonAction::Rotate
                | RibbonAction::Copy
        ) {
            let active = self.ribbon_active(action);
            self.cam_menu(
                ui,
                metrics,
                action.icon(),
                action.label_key(),
                active,
                |shell, ui| match action {
                    RibbonAction::Origins => shell.origins_items(ui),
                    RibbonAction::Rotate => shell.rotate_items(ui),
                    RibbonAction::Copy => shell.copy_items(ui),
                    _ => shell.mirror_items(ui),
                },
            );
            return;
        }
        let enabled = self.ribbon_enabled(action);
        let active = self.ribbon_active(action);
        let theme = self.theme;
        let label = self.localizer.tr(action.label_key());
        let hint = ribbon_hint(action, &self.localizer, || {
            self.shortcut_hint_or_blank(action.shortcut())
        });
        let clicked = super::ribbon_cell::cell(
            ui,
            theme,
            &self.icons,
            action.icon(),
            &label,
            &hint,
            super::ribbon_cell::CellState {
                active,
                enabled,
                metrics,
            },
        )
        .clicked();
        if !enabled || !clicked {
            return;
        }
        self.run_ribbon_action(action);
    }

    fn ribbon_enabled(&self, action: RibbonAction) -> bool {
        match action {
            RibbonAction::Tool(tool) => self.tool_enabled(tool),
            RibbonAction::Measure => windows::measure_available(self.mode),
            _ => true,
        }
    }

    fn ribbon_active(&self, action: RibbonAction) -> bool {
        match action {
            RibbonAction::Tool(tool) => self.tool_active(tool),
            RibbonAction::Recognise => self.ui.recognition.open,
            RibbonAction::Parts => self.ui.parts_open,
            RibbonAction::Film => self.menus.show_film,
            RibbonAction::Export => self.ui.export.open,
            RibbonAction::Print => self.ui.print.open,
            RibbonAction::Workspaces => self.menus.show_workspaces,
            RibbonAction::Preferences => self.preferences.open,
            _ => armed_action(action, self.armed()),
        }
    }

    pub(crate) fn run_ribbon_action(&mut self, action: RibbonAction) {
        match action {
            RibbonAction::Tool(tool) => self.run_tool(tool),
            RibbonAction::New => self.request_new_project(),
            RibbonAction::Save => self.save_project(),
            RibbonAction::Open => self.start_dialog(FileDialog::Open),
            RibbonAction::Import => self.start_dialog(FileDialog::Import),
            RibbonAction::Copy => self.arm_command(Command::Copy),
            RibbonAction::Rotate => {
                let degrees = crate::rotate::signed_degrees(
                    self.layout.rotate_angle_deg,
                    self.layout.rotate_clockwise,
                );
                self.arm_rotate(degrees);
            }
            RibbonAction::Measure => self.toggle_measure(),
            RibbonAction::Align => self.open_align(),
            RibbonAction::Oversize => self.open_oversize(),
            RibbonAction::QuickPart => self.arm_command(Command::QuickPart),
            RibbonAction::Report => self.open_reports(),
            RibbonAction::DrawFlash => self.arm_command(Command::DrawFlash),
            RibbonAction::AddFlash => self.arm_flash_place(),
            RibbonAction::AddText => self.arm_text_tool(),
            RibbonAction::AddPolygon => self.arm_polygon(self.ui.polygon.mode),
            RibbonAction::AddCircle => self.arm_round(crate::round::RoundKind::Circle),
            RibbonAction::AddEllipse => self.arm_round(crate::round::RoundKind::Ellipse),
            RibbonAction::AddArc => self.arm_round(crate::round::RoundKind::Arc),
            RibbonAction::Recognise
            | RibbonAction::Parts
            | RibbonAction::Film
            | RibbonAction::Workspaces
            | RibbonAction::Preferences => {
                if let Some(window) = action.window() {
                    self.open_ribbon_window(window);
                }
            }
            RibbonAction::Find => self.focus_find(),
            RibbonAction::SaveAs => self.start_dialog(FileDialog::Save),
            RibbonAction::Export => self.open_export(),
            RibbonAction::Print => self.open_print(),
            RibbonAction::Origins | RibbonAction::Mirror => {}
        }
    }

    /// Opens a window by the flag both the menu and the ribbon set.
    pub(crate) fn open_ribbon_window(&mut self, window: RibbonWindow) {
        match window {
            RibbonWindow::Recognition => self.ui.recognition.open = true,
            RibbonWindow::Parts => self.ui.parts_open = true,
            RibbonWindow::Film => self.menus.show_film = true,
            RibbonWindow::Workspaces => self.menus.show_workspaces = true,
            RibbonWindow::Preferences => self.preferences.open = true,
        }
    }

    /// An icon that opens a list, for the two entries that have one.
    ///
    /// It is the same cell as every other ribbon entry, so the density decides
    /// whether the name sits under the picture; the list hangs from that cell.
    fn cam_menu(
        &mut self,
        ui: &mut egui::Ui,
        metrics: layout::RibbonMetrics,
        icon: Icon,
        key: &str,
        active: bool,
        items: impl FnOnce(&mut Self, &mut egui::Ui),
    ) {
        let theme = self.theme;
        let label = self.localizer.tr(key);
        let response = super::ribbon_cell::cell(
            ui,
            theme,
            &self.icons,
            icon,
            &label,
            "",
            super::ribbon_cell::CellState {
                active,
                enabled: true,
                metrics,
            },
        );
        widgets::side_menu(ui, response, |ui| items(self, ui));
    }

    /// The current mode's row width and the padding the band adds around it.
    ///
    /// The row is measured in an invisible sizing pass by adding its widgets to
    /// an empty left-to-right child. A `ui.horizontal` cannot be used for this:
    /// it starts at the whole available width and reports that back, which is
    /// why the band used to span the window with the buttons huddled left.
    ///
    /// DFM folds its tail into a More menu when the full row cannot fit; every
    /// other mode keeps one row and scrolls when it cannot.
    pub(crate) fn ribbon_measurement(
        &mut self,
        ctx: &egui::Context,
        screen: egui::Rect,
    ) -> (f32, f32) {
        let available = (screen.width() - 2.0 * layout::CHROME_MARGIN).max(1.0);
        let inset = self.ribbon_inset();
        // One cell width for the whole row, fixed before anything is drawn: a
        // cell that widened on its own caption would break the single pitch.
        // The room is the band this placement can draw, so the cells wrap
        // inside it instead of asking for a scrollbar; `Left` and `Centred`
        // share one rule, the widest word, so they draw the same row.
        let band_room = (available - 2.0 * FRAME_PAD).max(1.0);
        let entries = ribbon::actions_for(&self.layout, self.mode);
        self.ui.ribbon_cell_w = ribbon_cell_width(
            ctx,
            &entries,
            &self.localizer,
            layout::ribbon_metrics(
                self.layout.density,
                self.layout.toolbar_h,
                self.layout.icon_scale,
            ),
            band_room,
            inset,
            self.layout.toolbar_width,
        );
        let full = measured_row(ctx, "ribbon-measure", screen.width().max(1200.0), |ui| {
            self.ribbon_icons(ui, false)
        });
        let narrow = self.mode == Mode::Dfm && full + 2.0 * FRAME_PAD + inset > available;
        let content = if narrow {
            measured_row(
                ctx,
                "ribbon-measure-narrow",
                screen.width().max(1200.0),
                |ui| self.ribbon_icons(ui, true),
            )
        } else {
            full
        };
        self.ui.ribbon_content_w = content + inset;
        self.ui.ribbon_narrow = narrow;
        (content, 2.0 * FRAME_PAD + inset)
    }

    pub(crate) fn tool_enabled(&self, tool: Tool) -> bool {
        match tool {
            Tool::Undo => self.history.depth() > 0,
            Tool::Redo => self.history.redo_depth() > 0,
            // A command that needs objects is not disabled without them: it
            // arms and collects them click by click, like every other command.
            _ => true,
        }
    }

    /// Whether a tool row is drawn as armed.
    ///
    /// Labels and the two jobs are not click owners; every other tool reads the
    /// one [`Shell::armed`] answer, so Delete and Rotate light on the built
    /// panel where they arm the tab tools.
    pub(crate) fn tool_active(&self, tool: Tool) -> bool {
        match tool {
            Tool::Labels => self.layout.show_labels,
            Tool::Dfm => self.frame.job == Some(JobKind::Dfm),
            Tool::ExtractNets => self.frame.nets_worker.busy(),
            _ => tool_armed(tool, self.armed()),
        }
    }
}

/// Whether a tool is the one owner of the next click.
///
/// Free of `Shell`, so the arming table can be checked without a GPU. The
/// panel tools, Draw trace, Apply and every `Pending` command answer here; the
/// status line, the ribbon and the palette read the same [`Shell::armed`]
/// answer before calling this.
pub(crate) fn tool_armed(tool: Tool, armed: Option<Armed>) -> bool {
    match tool {
        Tool::Move => armed == Some(Armed::Move),
        Tool::Trim => matches!(
            armed,
            Some(Armed::Pending(Pending::Trim(_)) | Armed::TrimObject)
        ),
        Tool::Delete => matches!(
            armed,
            Some(Armed::Pending(Pending::Delete) | Armed::Panel(crate::panels::PanelTool::Delete))
        ),
        Tool::Net => armed == Some(Armed::Pending(Pending::Net)),
        Tool::Via => armed == Some(Armed::Pending(Pending::Via)),
        Tool::Connect => armed == Some(Armed::Pending(Pending::Connect)),
        Tool::StencilAperture => armed == Some(Armed::Pending(Pending::StencilAperture)),
        Tool::CollectFiducials => armed == Some(Armed::Pending(Pending::CollectFiducials)),
        Tool::DrawTrace => armed == Some(Armed::Trace),
        Tool::Apply => armed == Some(Armed::LibraryPlace),
        Tool::PlaceTab => armed == Some(Armed::Panel(crate::panels::PanelTool::Place)),
        Tool::SelectTabs => armed == Some(Armed::Panel(crate::panels::PanelTool::Select)),
        Tool::RotateTabs => armed == Some(Armed::Panel(crate::panels::PanelTool::Rotate)),
        Tool::DeleteTabs => armed == Some(Armed::Panel(crate::panels::PanelTool::Delete)),
        _ => false,
    }
}

/// Whether a ribbon entry is waiting for picks.
///
/// The amber border is the "this command is on" state. Tools answer through
/// [`tool_armed`]; the commands that arm through [`Pending`] and Measure would
/// otherwise look dead even while the status line asks for clicks. Kept free of
/// `Shell` so a test can check the table without a GPU.
pub(crate) fn armed_action(action: RibbonAction, armed: Option<Armed>) -> bool {
    match action {
        RibbonAction::Tool(tool) => tool_armed(tool, armed),
        RibbonAction::Measure => armed == Some(Armed::Measure),
        RibbonAction::Copy => armed == Some(Armed::Pending(Pending::Copy)),
        // On the built panel Rotate arms the tab tool, so the board row and
        // Rotate tabs name the same owner.
        RibbonAction::Rotate => matches!(
            armed,
            Some(
                Armed::Pending(Pending::Rotate(_)) | Armed::Panel(crate::panels::PanelTool::Rotate)
            )
        ),
        RibbonAction::Mirror => matches!(
            armed,
            Some(Armed::Pending(Pending::MirrorX | Pending::MirrorY))
        ),
        RibbonAction::Align => armed == Some(Armed::Pending(Pending::Align)),
        RibbonAction::Oversize => armed == Some(Armed::Pending(Pending::Oversize)),
        RibbonAction::QuickPart => armed == Some(Armed::Pending(Pending::QuickPart)),
        RibbonAction::DrawFlash => armed == Some(Armed::Pending(Pending::DrawFlash)),
        RibbonAction::AddFlash => armed == Some(Armed::Flash),
        RibbonAction::AddText => armed == Some(Armed::Text),
        RibbonAction::AddPolygon => armed == Some(Armed::Polygon),
        RibbonAction::AddCircle => armed == Some(Armed::Round(crate::round::RoundKind::Circle)),
        RibbonAction::AddEllipse => armed == Some(Armed::Round(crate::round::RoundKind::Ellipse)),
        RibbonAction::AddArc => armed == Some(Armed::Round(crate::round::RoundKind::Arc)),
        _ => false,
    }
}

pub(crate) use super::ribbon_layout::{
    DFM_EDGE_PAD, FRAME_PAD, band_span, full_row_leading, measured_row, ribbon_cell_width,
    ribbon_row,
};

impl Tool {
    /// The icon of this tool, drawn on every ribbon and in every menu.    ///
    /// One table, so the Stencil row and the Tools menu cannot disagree about
    /// what a tool looks like.
    pub(crate) const fn icon(self) -> Icon {
        match self {
            Tool::GeneratePaste => Icon::Generate,
            Tool::NewAperture | Tool::StencilAperture => Icon::Aperture,
            Tool::FiducialLayer => Icon::Fiducial,
            Tool::CollectFiducials => Icon::Fiducial,
            Tool::ApertureLibrary => Icon::Library,
            Tool::Collect => Icon::Collect,
            Tool::Apply => Icon::Apply,
            Tool::SaveRecipe => Icon::Recipe,
            Tool::Labels => Icon::Labels,
            Tool::Dfm => Icon::Run,
            Tool::Checklist => Icon::Checklist,
            Tool::ExtractNets => Icon::Netlist,
            Tool::Net => Icon::Net,
            Tool::Connect => Icon::Connect,
            Tool::Trim => Icon::Cut,
            Tool::Via => Icon::Via,
            Tool::FocusCopper => Icon::Copper,
            Tool::FocusSilk => Icon::Silk,
            Tool::FocusMask => Icon::Mask,
            Tool::DrawTrace => Icon::Draw,
            Tool::Move => Icon::Move,
            Tool::Delete => Icon::Delete,
            Tool::Undo => Icon::Undo,
            Tool::Redo => Icon::Redo,
            Tool::Pour => Icon::Layers,
            Tool::BuildPanel => Icon::Workspaces,
            Tool::PlaceTab => Icon::Apply,
            Tool::SelectTabs => Icon::Select,
            Tool::RotateTabs => Icon::Rotate,
            Tool::DeleteTabs => Icon::Delete,
            Tool::FitWindow => Icon::Fit,
            Tool::NewFootprint => Icon::Footprint,
            Tool::Stackup => Icon::Stack,
            // A tool this table has not met keeps a neutral drawing rather than
            // a hole: an unfamiliar button is better than a blank one.
            _ => Icon::Fit,
        }
    }
}

/// One-line explanation of a tool, shown under its name on hover.
///
/// The editor and the stencil collection are two commands now, so each hint
/// says what its own button does.
fn tool_hint(tool: Tool) -> &'static str {
    match tool {
        Tool::Fit => "tool-hint-fit",
        Tool::Dfm => "tool-hint-dfm",
        Tool::Checklist => "tool-hint-checklist",
        Tool::ExtractNets => "tool-hint-nets",
        Tool::Net => "tool-hint-net",
        Tool::Connect => "tool-hint-connect",
        Tool::Trim => "tool-hint-trim",
        Tool::Via => "tool-hint-via",
        Tool::FocusCopper => "tool-hint-copper",
        Tool::FocusSilk => "tool-hint-silk",
        Tool::FocusMask => "tool-hint-mask",
        Tool::DrawTrace => "tool-hint-draw-trace",
        Tool::PlaceTab => "tool-hint-place-tab",
        Tool::SelectTabs => "tool-hint-select-tabs",
        Tool::RotateTabs => "tool-hint-rotate-tabs",
        Tool::DeleteTabs => "tool-hint-delete-tabs",
        Tool::Move => "tool-hint-move",
        Tool::Delete => "tool-hint-delete",
        Tool::Undo => "tool-hint-undo",
        Tool::Redo => "tool-hint-redo",
        Tool::GeneratePaste => "tool-hint-generate-paste",
        Tool::NewAperture => "tool-hint-new-aperture",
        Tool::StencilAperture => "tool-hint-stencil-aperture",
        Tool::FiducialLayer => "tool-hint-fiducial-layer",
        Tool::CollectFiducials => "tool-hint-collect-fiducials",
        Tool::ApertureLibrary => "tool-hint-aperture-library",
        Tool::Collect => "tool-hint-collect",
        Tool::Apply => "tool-hint-apply",
        Tool::SaveRecipe => "tool-hint-save-recipe",
        Tool::Labels => "tool-hint-labels",
        _ => "tool-hint-default",
    }
}

/// The second line a ribbon cell shows in its tooltip.
///
/// A tool answers with its own explanation, an action with its `hint_key` when
/// it has one, and otherwise with its binding text.
fn ribbon_hint(
    action: RibbonAction,
    localizer: &Localizer,
    shortcut: impl FnOnce() -> String,
) -> String {
    match action {
        RibbonAction::Tool(tool) => localizer.tr(tool_hint(tool)),
        _ => match action.hint_key() {
            Some(key) => localizer.tr(key),
            None => shortcut(),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_rotate_cell_hint_names_both_directions_in_both_locales() {
        assert_eq!(RibbonAction::Rotate.hint_key(), Some("hint-rotate"));
        for (locale, caption, clockwise, anticlockwise) in [
            ("en", "Rotate…", "clockwise", "anticlockwise"),
            ("ru", "Повернуть…", "по часовой", "против часовой"),
        ] {
            let localizer = Localizer::new(locale).expect("the test locale loads");
            assert!(localizer.has("hint-rotate"), "{locale} lacks hint-rotate");
            let hint = ribbon_hint(RibbonAction::Rotate, &localizer, String::new);
            assert_eq!(hint, localizer.tr("hint-rotate"));
            assert!(
                hint.contains("Ctrl+R"),
                "{locale} hint lacks Ctrl+R: {hint}"
            );
            assert!(
                hint.contains("Shift+Ctrl+R"),
                "{locale} hint lacks Shift+Ctrl+R: {hint}"
            );
            assert!(
                hint.contains(clockwise),
                "{locale} hint lacks {clockwise}: {hint}"
            );
            assert!(
                hint.contains(anticlockwise),
                "{locale} hint lacks {anticlockwise}: {hint}"
            );
            assert_eq!(localizer.tr("action-rotate"), caption);
        }
    }

    #[test]
    fn a_pending_command_lights_its_own_ribbon_action() {
        let cases = [
            (RibbonAction::Copy, Pending::Copy),
            (RibbonAction::Rotate, Pending::Rotate(90.0)),
            (RibbonAction::Mirror, Pending::MirrorX),
            (RibbonAction::Mirror, Pending::MirrorY),
            (RibbonAction::Align, Pending::Align),
            (RibbonAction::Oversize, Pending::Oversize),
            (RibbonAction::QuickPart, Pending::QuickPart),
            (
                RibbonAction::Tool(Tool::StencilAperture),
                Pending::StencilAperture,
            ),
            (
                RibbonAction::Tool(Tool::CollectFiducials),
                Pending::CollectFiducials,
            ),
        ];
        for (action, arm) in cases {
            let armed = Some(Armed::Pending(arm));
            assert!(
                armed_action(action, armed),
                "{action:?} is dark while {arm:?} waits"
            );
            assert!(
                !armed_action(action, None),
                "{action:?} is lit with nothing armed"
            );
            assert!(
                !armed_action(action, Some(Armed::Pending(Pending::Delete))),
                "{action:?} is lit by another command's arm"
            );
        }
        assert!(!armed_action(
            RibbonAction::Copy,
            Some(Armed::Pending(Pending::Rotate(90.0)))
        ));
        // Delete and its board row name the same pending command.
        assert!(armed_action(
            RibbonAction::Tool(Tool::Delete),
            Some(Armed::Pending(Pending::Delete))
        ));
    }

    #[test]
    fn panel_rotate_and_delete_light_the_rows_that_arm_the_tab_tools() {
        let rotate = Some(Armed::Panel(crate::panels::PanelTool::Rotate));
        let delete = Some(Armed::Panel(crate::panels::PanelTool::Delete));
        assert!(armed_action(RibbonAction::Rotate, rotate));
        assert!(armed_action(RibbonAction::Tool(Tool::RotateTabs), rotate));
        assert!(armed_action(RibbonAction::Tool(Tool::Delete), delete));
        assert!(armed_action(RibbonAction::Tool(Tool::DeleteTabs), delete));
        assert!(!armed_action(
            RibbonAction::Tool(Tool::Move),
            Some(Armed::Panel(crate::panels::PanelTool::Rotate))
        ));
    }
}
