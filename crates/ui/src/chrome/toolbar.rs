//! The tool ribbon and the tool table.

use crate::preferences::PrefTopic;
use crate::*;

use crate::icons::{self, Icon};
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
        // running past the band; a row that fits is drawn as it is.
        let overflow = self.ui.ribbon_content_w > ui.available_width() + 0.5;
        let response = if overflow {
            egui::ScrollArea::horizontal()
                .id_salt("ribbon-overflow")
                .max_height(ui.available_height())
                .auto_shrink([false, true])
                .show(ui, |ui| self.toolbar_row(ui))
                .inner
        } else {
            self.toolbar_row(ui)
        };
        response
            .response
            .context_menu(|ui| self.ribbon_context_menu(ui));
    }

    /// One row of the mode's entries, before the band is sized or scrolled.
    fn toolbar_row(&mut self, ui: &mut egui::Ui) -> egui::InnerResponse<()> {
        if self.mode == Mode::Dfm {
            let narrow = self.ui.ribbon_narrow;
            return ui.horizontal(|ui| {
                ui.add_space(DFM_EDGE_PAD);
                self.ribbon_icons(ui, narrow);
                ui.add_space(DFM_EDGE_PAD);
            });
        }
        ui.horizontal_centered(|ui| self.ribbon_icons(ui, false))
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
        if matches!(action, RibbonAction::Origins | RibbonAction::Mirror) {
            if let Some(key) = self.ribbon_refusal(action) {
                // A submenu that cannot act is a dead list; grey its icon and
                // name the reason instead of opening it.
                let theme = self.theme;
                let label = self.localizer.tr(action.label_key());
                let hint = self.localizer.tr(key);
                let _ = icon_button(
                    ui,
                    theme,
                    &self.icons,
                    action.icon(),
                    &label,
                    &hint,
                    false,
                    false,
                );
                return;
            }
            self.cam_menu(
                ui,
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
        let hint = match self.ribbon_refusal(action) {
            // A greyed row says why it cannot act instead of looking dead.
            Some(key) => self.localizer.tr(key),
            None => match action {
                RibbonAction::Tool(tool) => self.localizer.tr(tool_hint(tool)),
                _ => self.shortcut_hint_or_blank(action.shortcut()),
            },
        };
        if !icon_button(
            ui,
            theme,
            &self.icons,
            action.icon(),
            &label,
            &hint,
            active,
            enabled,
        ) {
            return;
        }
        self.run_ribbon_action(action);
    }

    fn ribbon_enabled(&self, action: RibbonAction) -> bool {
        if self.ribbon_refusal(action).is_some() {
            return false;
        }
        match action {
            RibbonAction::Tool(tool) => self.tool_enabled(tool),
            RibbonAction::Measure => windows::measure_available(self.mode),
            _ => true,
        }
    }

    /// The reason a ribbon row cannot act on the document in front.
    fn ribbon_refusal(&self, action: RibbonAction) -> Option<&'static str> {
        let panel = crate::documents::panel_in_front(self.ui.documents.active);
        panel_refusal(action, panel)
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
    fn cam_menu(
        &mut self,
        ui: &mut egui::Ui,
        icon: Icon,
        key: &str,
        hint: &str,
        items: impl FnOnce(&mut Self, &mut egui::Ui),
    ) {
        let theme = self.theme;
        let label = self.localizer.tr(key);
        let image = self
            .icons
            .image(ui.ctx(), icon)
            .fit_to_exact_size(egui::vec2(17.0, 17.0))
            .tint(theme.text_secondary());
        let button = egui::Button::image(image)
            .frame(false)
            .corner_radius(egui::CornerRadius::same(5))
            .min_size(egui::vec2(30.0, 28.0));
        let response = widgets::side_menu(ui, button, |ui| items(self, ui));
        let tip = if hint.is_empty() {
            label
        } else {
            format!("{label}\n{hint}")
        };
        response.on_hover_text(tip);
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
            Tool::ExtractNets => self.frame.job == Some(JobKind::Nets),
            _ => tool_armed(tool, self.armed()),
        }
    }
}

/// The reason a ribbon row is refused on the panel, if it is.
///
/// Copy, Mirror, Move, Align, Trim and Add placement edit the source board;
/// the built panel is derived and rebuilt, so a row that would write it is
/// disabled with the same sentence the other panel refusals print. Rotate and
/// Delete are not refused: they arm the panel's own tab tools.
pub(crate) fn panel_refusal(action: RibbonAction, panel: bool) -> Option<&'static str> {
    if !panel {
        return None;
    }
    let source_edit = match action {
        RibbonAction::Copy
        | RibbonAction::Mirror
        | RibbonAction::Align
        | RibbonAction::Oversize
        | RibbonAction::QuickPart => true,
        RibbonAction::Tool(tool) => {
            tool.edits_board() && !matches!(tool, Tool::Undo | Tool::Redo | Tool::Delete)
        }
        _ => false,
    };
    source_edit.then_some("panel-source-edit")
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
) -> (f32, f32) {
    if content <= 0.0 {
        return (screen.center().x, 0.0);
    }
    let available = (screen.width() - margin * 2.0).max(1.0);
    let width = (content + pad).min(cap).clamp(1.0, available);
    (screen.center().x - width * 0.5, width)
}

/// Draws the stored entries in order, a separator for each one the list holds.
///
/// The ribbon is the list, not a grouping rule: moving a command across a
/// separator in Preferences is what changes the row, and a separator the owner
/// removed leaves no gap behind.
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

/// A tinted SVG icon with a filled accent state and a name/hint tooltip.
#[allow(clippy::too_many_arguments)]
fn icon_button(
    ui: &mut egui::Ui,
    theme: Theme,
    icons: &icons::IconPack,
    icon: Icon,
    label: &str,
    hint: &str,
    active: bool,
    enabled: bool,
) -> bool {
    let tint = if !enabled {
        theme.text_tertiary()
    } else if active {
        theme.accent_strong()
    } else {
        theme.text_secondary()
    };
    let image = icons
        .image(ui.ctx(), icon)
        .fit_to_exact_size(egui::vec2(17.0, 17.0))
        .tint(tint);
    let button = egui::Button::image(image)
        .frame(false)
        .corner_radius(egui::CornerRadius::same(5))
        .min_size(egui::vec2(30.0, 28.0));
    // The border of a running tool is painted, not given to the button: a
    // border in the frame widens it by two points and shifts its neighbours.
    let response = ui
        .add_enabled_ui(enabled, |ui| {
            if active {
                crate::widgets::bordered_button(
                    ui,
                    button,
                    egui::Stroke::new(1.0, theme.accent_line()),
                    5,
                )
            } else {
                ui.add(button)
            }
        })
        .inner;
    let tip = if hint.is_empty() {
        label.to_owned()
    } else {
        format!("{label}\n{hint}")
    };
    response.on_hover_text(tip).clicked()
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
                let (x, band) =
                    band_span(screen, content, 16.0, f32::INFINITY, layout::CHROME_MARGIN);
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
            );
            assert!((band - (width - 2.0 * layout::CHROME_MARGIN)).abs() <= 0.5);
            assert!(((x + band * 0.5) - centre).abs() <= 1.0);
            assert_eq!(
                band_span(screen, 0.0, 16.0, f32::INFINITY, layout::CHROME_MARGIN).1,
                0.0,
                "an empty mode draws no band"
            );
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

    #[test]
    fn the_panel_refuses_the_source_edits_with_a_reason() {
        for action in [
            RibbonAction::Copy,
            RibbonAction::Mirror,
            RibbonAction::Align,
            RibbonAction::Oversize,
            RibbonAction::QuickPart,
            RibbonAction::Tool(Tool::Move),
            RibbonAction::Tool(Tool::Trim),
            RibbonAction::Tool(Tool::Apply),
        ] {
            assert_eq!(
                panel_refusal(action, true),
                Some("panel-source-edit"),
                "{action:?} looked enabled on the panel"
            );
            assert_eq!(panel_refusal(action, false), None, "{action:?}");
        }
        // Rotate and Delete arm the panel's own tab tools, so they stay live.
        assert_eq!(panel_refusal(RibbonAction::Rotate, true), None);
        assert_eq!(panel_refusal(RibbonAction::Tool(Tool::Delete), true), None);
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
