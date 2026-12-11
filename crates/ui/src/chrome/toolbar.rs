//! The tool ribbon and the tool table.

use crate::preferences::PrefTopic;
use crate::*;

use crate::icons::Icon;
use crate::ribbon::{self, RibbonAction, RibbonEntry};

/// Breathing room between the first or last icon and the panel frame.
const DFM_EDGE_PAD: f32 = 6.0;
/// The panel frame's inner margin, mirrored here to size the panel.
const FRAME_PAD: f32 = 8.0;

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
        if matches!(action, RibbonAction::Origins | RibbonAction::Mirror) {
            ui.menu_button(label, |ui| match action {
                RibbonAction::Origins => self.origins_items(ui),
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
        let metrics = layout::ribbon_metrics(self.layout.density, self.layout.toolbar_h);
        if matches!(action, RibbonAction::Origins | RibbonAction::Mirror) {
            self.cam_menu(
                ui,
                metrics,
                action.icon(),
                action.label_key(),
                "",
                |shell, ui| match action {
                    RibbonAction::Origins => shell.origins_items(ui),
                    _ => shell.mirror_items(ui),
                },
            );
            return;
        }
        let enabled = self.ribbon_enabled(action);
        let active = self.ribbon_active(action);
        let theme = self.theme;
        let label = self.localizer.tr(action.label_key());
        let hint = match action {
            RibbonAction::Tool(tool) => self.localizer.tr(tool_hint(tool)),
            _ => self.shortcut_hint_or_blank(action.shortcut()),
        };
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
            RibbonAction::Rotate => self.arm_rotate(90.0),
            RibbonAction::Measure => self.toggle_measure(),
            RibbonAction::Align => self.open_align(),
            RibbonAction::Oversize => self.open_oversize(),
            RibbonAction::QuickPart => self.arm_command(Command::QuickPart),
            RibbonAction::Report => self.open_reports(),
            RibbonAction::Origins | RibbonAction::Mirror => {}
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
        hint: &str,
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
            hint,
            super::ribbon_cell::CellState {
                active: false,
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
        _ => false,
    }
}

/// The width a placement allows a ribbon band to take.
///
/// Only `Left` has a cap: the band hugs the row wherever the row is, so a cap
/// that bites makes the band narrower than what it draws and the row takes the
/// scroll fallback for no reason. The 980-point cap is kept for `Left` alone.
pub(crate) fn width_cap(placement: ToolbarWidth) -> f32 {
    match placement {
        ToolbarWidth::Left => 980.0,
        _ => f32::INFINITY,
    }
}

/// The left edge and width of a ribbon band that hugs `content`.
///
/// `content` is the row the current mode measured, `pad` the frame's padding on
/// both sides together, `cap` the width the placement preference allows and
/// `margin` the window's own edge. The band is never wider than the window; a
/// row that does not fit is clamped here and scrolled by the caller instead of
/// growing past the screen. No content means no band: the width is zero and the
/// caller draws no frame.
pub(crate) fn band_span(
    screen: egui::Rect,
    content: f32,
    pad: f32,
    cap: f32,
    margin: f32,
    placement: ToolbarWidth,
) -> (f32, f32) {
    if content <= 0.0 {
        return (screen.min.x + margin, 0.0);
    }
    let available = (screen.width() - margin * 2.0).max(1.0);
    let width = match placement {
        // Full is the whole run between the margins; the row starts at the
        // left edge instead of floating in the middle.
        ToolbarWidth::Full => available,
        _ => (content + pad).min(cap).clamp(1.0, available),
    };
    let x = match placement {
        ToolbarWidth::Full | ToolbarWidth::Left => screen.min.x + margin,
        ToolbarWidth::Centered | ToolbarWidth::Strip => screen.center().x - width * 0.5,
    };
    (x, width)
}

/// Draws the stored entries in order, a separator for each one the list holds.
///
/// The ribbon is the list, not a grouping rule: moving a command across a
/// separator in Preferences is what changes the row, and a separator the owner
/// removed leaves no gap behind.
/// The space a full band puts before its packed row so both margins are equal.
///
/// A full band is not a reason to stretch the gaps between groups: the row
/// keeps the standard item spacing, and the spare width lands here and in the
/// matching tail.
pub(crate) fn full_row_leading(available: f32, content: f32) -> f32 {
    ((available - content) * 0.5).max(0.0)
}

pub(crate) fn ribbon_row(
    ui: &mut egui::Ui,
    entries: &[RibbonEntry],
    mut action: impl FnMut(&mut egui::Ui, RibbonAction),
) {
    for entry in entries {
        match entry {
            RibbonEntry::Separator => {
                ui.separator();
            }
            RibbonEntry::Action(item) => action(ui, *item),
        }
    }
}

/// Measures `draw` in an invisible sizing pass at most `width` wide.
///
/// The child starts empty and grows by what it draws, so the result is the
/// row's own width and not the width it was offered.
fn measured_row(
    ctx: &egui::Context,
    id: &str,
    width: f32,
    draw: impl FnOnce(&mut egui::Ui),
) -> f32 {
    let max_rect =
        egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(width.max(1.0), 64.0));
    let mut ui = egui::Ui::new(
        ctx.clone(),
        egui::Id::new(id),
        egui::UiBuilder::new()
            .max_rect(max_rect)
            .sizing_pass()
            .invisible(),
    );
    let mut row = ui
        .new_child(egui::UiBuilder::new().layout(egui::Layout::left_to_right(egui::Align::Center)));
    draw(&mut row);
    row.min_rect().width()
}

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

#[cfg(test)]
mod tests {
    use super::*;

    /// A stand-in action of the same size as a real ribbon button.
    fn stub(ui: &mut egui::Ui, _action: RibbonAction) {
        ui.add(
            egui::Button::new("x")
                .frame(false)
                .min_size(egui::vec2(30.0, 28.0)),
        );
    }

    fn row_width(ctx: &egui::Context, id: &str, entries: &[RibbonEntry]) -> f32 {
        measured_row(ctx, id, 1424.0, |ui| ribbon_row(ui, entries, stub))
    }

    #[test]
    fn the_band_hugs_its_row_and_stays_centred() {
        // 1424 is the reported window; 860 is a narrow one that still holds a
        // short row without folding.
        for width in [1424.0, 860.0] {
            let screen = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(width, 900.0));
            let centre = screen.center().x;
            for content in [188.0, 284.0, 420.0] {
                let (x, band) = band_span(
                    screen,
                    content,
                    16.0,
                    f32::INFINITY,
                    layout::CHROME_MARGIN,
                    ToolbarWidth::Centered,
                );
                assert!(
                    (band - (content + 16.0)).abs() <= 0.5,
                    "a {content}-point row drew a {band}-point band at {width}"
                );
                assert!(
                    ((x + band * 0.5) - centre).abs() <= 1.0,
                    "the {width}-point band's centre missed the toolbar's"
                );
            }
            let (x, band) = band_span(
                screen,
                width + 400.0,
                16.0,
                f32::INFINITY,
                layout::CHROME_MARGIN,
                ToolbarWidth::Centered,
            );
            assert!((band - (width - 2.0 * layout::CHROME_MARGIN)).abs() <= 0.5);
            assert!(((x + band * 0.5) - centre).abs() <= 1.0);
            assert_eq!(
                band_span(
                    screen,
                    0.0,
                    16.0,
                    f32::INFINITY,
                    layout::CHROME_MARGIN,
                    ToolbarWidth::Centered,
                )
                .1,
                0.0,
                "an empty mode draws no band"
            );
        }
    }

    #[test]
    fn only_the_left_placement_caps_a_long_band() {
        assert_eq!(width_cap(ToolbarWidth::Left), 980.0);
        for placement in [
            ToolbarWidth::Full,
            ToolbarWidth::Centered,
            ToolbarWidth::Strip,
        ] {
            assert!(
                width_cap(placement).is_infinite(),
                "{placement:?} caps a band that hugs its row"
            );
        }
        // A row past the old 980-point cap keeps a band of its own width
        // instead of drawing a scrollbar at 1920.
        let screen = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(1920.0, 1080.0));
        let content = 1200.0;
        let (x, band) = band_span(
            screen,
            content,
            2.0 * FRAME_PAD,
            width_cap(ToolbarWidth::Centered),
            layout::CHROME_MARGIN,
            ToolbarWidth::Centered,
        );
        assert!((band - (content + 2.0 * FRAME_PAD)).abs() <= 0.5);
        assert!(
            ((x + band * 0.5) - screen.center().x).abs() <= 1.0,
            "the uncapped band left the middle"
        );
    }

    #[test]
    fn a_centred_band_is_the_row_it_draws_at_1920() {
        egui::__run_test_ctx(|ctx| {
            let layout = Layout::default();
            let screen =
                egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(1920.0, 1080.0));
            let available = 1920.0 - 2.0 * layout::CHROME_MARGIN;
            for mode in Mode::ALL {
                let entries = ribbon::actions_for(&layout, mode);
                let inset = if mode == Mode::Dfm {
                    2.0 * DFM_EDGE_PAD
                } else {
                    0.0
                };
                for density in [Density::Labels, Density::Icons, Density::Compact] {
                    let metrics = layout::ribbon_metrics(density, layout.toolbar_h);
                    let content = measured_row(
                        ctx,
                        &format!("centred-{mode:?}-{density:?}"),
                        1920.0,
                        |ui| {
                            ribbon_row(ui, &entries, |ui, _| {
                                ui.add(egui::Button::new("x").frame(false).min_size(metrics.cell));
                            })
                        },
                    );
                    let pad = 2.0 * FRAME_PAD + inset;
                    let (_, band) = band_span(
                        screen,
                        content,
                        pad,
                        width_cap(ToolbarWidth::Centered),
                        layout::CHROME_MARGIN,
                        ToolbarWidth::Centered,
                    );
                    assert!(
                        (band - (content + pad)).abs() <= 0.5,
                        "{mode:?} at {density:?} drew {band}, not its {} content",
                        content + pad
                    );
                    assert!(
                        band <= available + 0.5,
                        "{mode:?} at {density:?} does not fit 1920: {band} > {available}"
                    );
                    assert!(
                        content <= band - 2.0 * FRAME_PAD + 0.5,
                        "{mode:?} at {density:?} would scroll: {content} in {band}"
                    );
                }
            }
        });
    }

    #[test]
    fn a_full_band_keeps_its_row_at_one_pitch() {
        // The spare width belongs to the margins, not to the gaps.
        assert!((full_row_leading(1000.0, 600.0) - 200.0).abs() < 0.01);
        assert_eq!(full_row_leading(600.0, 600.0), 0.0);
        assert_eq!(full_row_leading(400.0, 600.0), 0.0);

        egui::__run_test_ctx(|ctx| {
            let layout = Layout::default();
            let entries = ribbon::actions_for(&layout, Mode::Cam);
            let spacing = ctx.style_of(egui::Theme::Dark).spacing.item_spacing.x;
            let separator = measured_row(ctx, "pitch-separator", 1920.0, |ui| {
                ui.separator();
            });
            let metrics = layout::ribbon_metrics(layout.density, layout.toolbar_h);
            let band = 1920.0 - 2.0 * layout::CHROME_MARGIN - 2.0 * FRAME_PAD;
            let content = measured_row(ctx, "pitch-content", 1920.0, |ui| {
                ribbon_row(ui, &entries, |ui, _| {
                    ui.add(egui::Button::new("x").frame(false).min_size(metrics.cell));
                })
            });
            let leading = full_row_leading(band, content);
            assert!(leading > 0.0, "the full band left no margin to spend");
            let mut rects = Vec::new();
            let mut ui = egui::Ui::new(
                ctx.clone(),
                egui::Id::new("pitch-row"),
                egui::UiBuilder::new().max_rect(egui::Rect::from_min_size(
                    egui::pos2(0.0, 0.0),
                    egui::vec2(band, metrics.band),
                )),
            );
            ui.horizontal(|ui| {
                ui.add_space(leading);
                ribbon_row(ui, &entries, |ui, _| {
                    let response =
                        ui.add(egui::Button::new("x").frame(false).min_size(metrics.cell));
                    rects.push(response.rect);
                });
            });
            let first = rects.first().map(|rect| rect.left()).unwrap_or(0.0);
            let last = rects.last().map(|rect| rect.right()).unwrap_or(0.0);
            let left_margin = first;
            let right_margin = band - last;
            assert!(
                (left_margin - right_margin).abs() <= 0.5,
                "the full band's row is not centred: {left_margin} vs {right_margin}"
            );
            let bound = 2.0 * spacing + separator + 0.5;
            for pair in rects.windows(2) {
                let gap = pair[1].left() - pair[0].right();
                assert!(gap <= bound, "a {gap}-point gap appeared between commands");
            }
            assert!(
                last <= band + 0.5,
                "the full band's row ran past its own {band}-point span"
            );
        });
    }

    #[test]
    fn the_band_follows_its_placement() {
        let screen = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(1424.0, 900.0));
        let margin = layout::CHROME_MARGIN;
        let available = screen.width() - margin * 2.0;

        let (x, width) = band_span(
            screen,
            188.0,
            16.0,
            f32::INFINITY,
            margin,
            ToolbarWidth::Full,
        );
        assert!((width - available).abs() <= 0.5, "Full spans the window");
        assert!((x - margin).abs() <= 0.5, "Full starts at the left margin");

        let (x, width) = band_span(
            screen,
            188.0,
            16.0,
            f32::INFINITY,
            margin,
            ToolbarWidth::Left,
        );
        assert!((width - 204.0).abs() <= 0.5, "Left hugs the row");
        assert!((x - margin).abs() <= 0.5, "Left sits at the left margin");

        let (x, width) = band_span(
            screen,
            188.0,
            16.0,
            f32::INFINITY,
            margin,
            ToolbarWidth::Centered,
        );
        assert!(
            ((x + width * 0.5) - screen.center().x).abs() <= 1.0,
            "Centered keeps the row in the middle"
        );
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

    #[test]
    fn a_measured_row_hugs_its_widgets_not_the_window() {
        egui::__run_test_ctx(|ctx| {
            let spacing = ctx.style_of(egui::Theme::Dark).spacing.item_spacing.x;
            let entries = [
                RibbonEntry::Action(RibbonAction::New),
                RibbonEntry::Action(RibbonAction::Save),
                RibbonEntry::Action(RibbonAction::Open),
                RibbonEntry::Action(RibbonAction::Copy),
            ];
            let width = row_width(ctx, "four-actions", &entries);
            let expected = 4.0 * 30.0 + 3.0 * spacing;
            assert!(
                (width - expected).abs() <= 0.5,
                "four 30-point buttons measured {width}, not {expected}"
            );
            assert!(
                width < 1424.0,
                "the row measured the window instead of its buttons"
            );
        });
    }

    #[test]
    fn the_densest_ribbon_fits_a_1920_band_at_every_density() {
        egui::__run_test_ctx(|ctx| {
            let layout = Layout::default();
            let available = 1920.0 - 2.0 * layout::CHROME_MARGIN;
            for mode in Mode::ALL {
                let entries = ribbon::actions_for(&layout, mode);
                for density in [Density::Labels, Density::Icons, Density::Compact] {
                    let metrics = layout::ribbon_metrics(density, layout.toolbar_h);
                    let width =
                        measured_row(ctx, &format!("dense-{mode:?}-{density:?}"), 1920.0, |ui| {
                            ribbon_row(ui, &entries, |ui, _| {
                                ui.add(egui::Button::new("x").frame(false).min_size(metrics.cell));
                            })
                        });
                    assert!(
                        width + 2.0 * FRAME_PAD <= available,
                        "{mode:?} at {density:?} measured {width}, past {available}"
                    );
                }
            }
        });
    }

    #[test]
    fn the_band_is_as_wide_as_the_stored_lists_own_items() {
        egui::__run_test_ctx(|ctx| {
            let spacing = ctx.style_of(egui::Theme::Dark).spacing.item_spacing.x;
            let empty: Vec<RibbonEntry> = Vec::new();
            assert_eq!(
                measured_row(ctx, "empty-row", 1424.0, |ui| ribbon_row(ui, &empty, stub)),
                0.0,
                "an empty mode measured a row"
            );
            let separator = measured_row(ctx, "one-separator", 1424.0, |ui| {
                ui.separator();
            });
            assert!(separator > 0.0, "a divider takes space");

            let layout = Layout::default();
            for mode in Mode::ALL {
                let entries = ribbon::actions_for(&layout, mode);
                let actions = entries
                    .iter()
                    .filter(|entry| entry.action().is_some())
                    .count();
                let separators = entries.len() - actions;
                let width = row_width(ctx, &format!("row-{mode:?}"), &entries);
                let gaps = entries.len().saturating_sub(1) as f32 * spacing;
                let expected = actions as f32 * 30.0 + separators as f32 * separator + gaps;
                assert!(
                    (width - expected).abs() <= 0.5,
                    "{mode:?}'s stored list measured {width}, not {expected}"
                );
            }
        });
    }
}
