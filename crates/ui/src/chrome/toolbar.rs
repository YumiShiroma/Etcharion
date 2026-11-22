//! The tool ribbon and the tool table.

use crate::preferences::PrefTopic;
use crate::*;

use crate::icons::{self, Icon};
use crate::ribbon::{self, RibbonAction};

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
        let response = match self.mode {
            Mode::Dfm => {
                let narrow = self.dfm_narrow(ui.ctx().content_rect().width());
                ui.horizontal(|ui| {
                    ui.add_space(DFM_EDGE_PAD);
                    self.ribbon_icons(ui, narrow);
                    ui.add_space(DFM_EDGE_PAD);
                })
            }
            _ => ui.horizontal_centered(|ui| self.ribbon_icons(ui, false)),
        };
        response
            .response
            .context_menu(|ui| self.ribbon_context_menu(ui));
    }

    /// The common arrangement, drawn in order with a separator at a group
    /// change. A narrow DFM window folds the tail into a More menu.
    fn ribbon_icons(&mut self, ui: &mut egui::Ui, narrow: bool) {
        let actions = ribbon::actions_for(&self.layout, self.mode);
        if narrow {
            let split = actions.len().min(4);
            let (primary, rest) = actions.split_at(split);
            for action in primary {
                self.ribbon_action(ui, *action);
            }
            if !rest.is_empty() {
                ui.separator();
                ui.menu_button(
                    egui::RichText::new(self.localizer.tr("action-more")).size(11.0),
                    |ui| {
                        for action in rest {
                            if ui.button(self.localizer.tr(action.label_key())).clicked() {
                                self.run_ribbon_action(*action);
                                ui.close();
                            }
                        }
                    },
                );
            }
            return;
        }
        let mut group = None;
        for action in actions {
            if group.is_some_and(|last| last != action.group()) {
                ui.separator();
            }
            group = Some(action.group());
            self.ribbon_action(ui, action);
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
            ribbon::reset(&mut self.layout);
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
        let hint = match action {
            RibbonAction::Tool(tool) => self.localizer.tr(tool_hint(tool)),
            _ => self.shortcut_hint_or_blank(action.shortcut()),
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
        match action {
            RibbonAction::Tool(tool) => self.tool_enabled(tool),
            RibbonAction::Measure => windows::measure_available(self.mode),
            _ => true,
        }
    }

    fn ribbon_active(&self, action: RibbonAction) -> bool {
        match action {
            RibbonAction::Tool(tool) => self.tool_active(tool),
            RibbonAction::Measure => self.tool_mode == ToolMode::Measure,
            _ => false,
        }
    }

    fn run_ribbon_action(&mut self, action: RibbonAction) {
        match action {
            RibbonAction::Tool(tool) => self.run_tool(tool),
            RibbonAction::New => self.new_project(),
            RibbonAction::Save => self.save_project(),
            RibbonAction::Open => self.start_dialog(FileDialog::Open),
            RibbonAction::Import => self.start_dialog(FileDialog::Import),
            RibbonAction::Copy => self.arm_command(Command::Copy),
            RibbonAction::Rotate => self.arm_command(Command::Rotate(90.0)),
            RibbonAction::Measure => {
                self.tool_mode = if self.tool_mode == ToolMode::Measure {
                    ToolMode::Select
                } else {
                    ToolMode::Measure
                };
            }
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

    pub(crate) fn toolbar_panel_width(&mut self, ctx: &egui::Context, screen: egui::Rect) -> f32 {
        if self.mode == Mode::Dfm {
            return self.dfm_panel_width(ctx, screen);
        }
        let max_rect =
            egui::Rect::from_min_size(screen.min, egui::vec2(screen.width().max(1200.0), 64.0));
        let mut ui = egui::Ui::new(
            ctx.clone(),
            egui::Id::new("toolbar-measure"),
            egui::UiBuilder::new()
                .max_rect(max_rect)
                .sizing_pass()
                .invisible(),
        );
        ui.horizontal(|ui| self.ribbon_icons(ui, false))
            .response
            .rect
            .width()
            + 2.0 * FRAME_PAD
    }

    pub(crate) fn dfm_panel_width(&mut self, ctx: &egui::Context, screen: egui::Rect) -> f32 {
        if self.ui.dfm_toolbar_w <= 0.0 {
            self.ui.dfm_toolbar_w = self.dfm_measure(ctx, screen, "dfm-toolbar-measure", false);
            self.ui.dfm_toolbar_narrow_w =
                self.dfm_measure(ctx, screen, "dfm-toolbar-measure-narrow", true);
        }
        let margins = 2.0 * (FRAME_PAD + DFM_EDGE_PAD);
        let available = screen.width() - 2.0 * layout::CHROME_MARGIN;
        let full = self.ui.dfm_toolbar_w + margins;
        if full <= available {
            full
        } else {
            (self.ui.dfm_toolbar_narrow_w + margins).min(available)
        }
    }

    /// Whether the ribbon has to fold into a More menu at this width.
    fn dfm_narrow(&self, screen_width: f32) -> bool {
        let margins = 2.0 * (FRAME_PAD + DFM_EDGE_PAD);
        let available = screen_width - 2.0 * layout::CHROME_MARGIN;
        self.ui.dfm_toolbar_w + margins > available
    }

    /// Measures one variant of the ribbon without drawing or reacting.
    fn dfm_measure(
        &mut self,
        ctx: &egui::Context,
        screen: egui::Rect,
        id: &'static str,
        narrow: bool,
    ) -> f32 {
        let max_rect =
            egui::Rect::from_min_size(screen.min, egui::vec2(screen.width().max(1200.0), 64.0));
        let mut ui = egui::Ui::new(
            ctx.clone(),
            egui::Id::new(id),
            egui::UiBuilder::new()
                .max_rect(max_rect)
                .sizing_pass()
                .invisible(),
        );
        ui.horizontal(|ui| self.ribbon_icons(ui, narrow))
            .response
            .rect
            .width()
    }

    pub(crate) fn tool_enabled(&self, tool: Tool) -> bool {
        match tool {
            Tool::Undo => self.history.depth() > 0,
            Tool::Redo => self.history.redo_depth() > 0,
            Tool::Apply => self.editors.library_selection.is_some(),
            // A command that needs objects is not disabled without them: it
            // arms and collects them click by click, like every other command.
            _ => true,
        }
    }

    pub(crate) fn tool_active(&self, tool: Tool) -> bool {
        match tool {
            Tool::Labels => self.layout.show_labels,
            Tool::Dfm => self.frame.job == Some(JobKind::Dfm),
            Tool::ExtractNets => self.frame.job == Some(JobKind::Nets),
            Tool::Move => self.cursor.move_mode,
            Tool::Cut => {
                self.pending == Some(Pending::Cut) || self.ui.cut.armed || self.ui.cut.open
            }
            Tool::TrimLine => self.pending == Some(Pending::TrimLine),
            Tool::Net => self.pending == Some(Pending::Net),
            Tool::Via => self.pending == Some(Pending::Via),
            Tool::Connect => self.pending == Some(Pending::Connect),
            Tool::DrawTrace => self.trace_armed(),
            Tool::PlaceTab => self.ui.tab.armed_tool() == Some(crate::panels::PanelTool::Place),
            Tool::SelectTabs => self.ui.tab.armed_tool() == Some(crate::panels::PanelTool::Select),
            Tool::RotateTabs => self.ui.tab.armed_tool() == Some(crate::panels::PanelTool::Rotate),
            Tool::DeleteTabs => self.ui.tab.armed_tool() == Some(crate::panels::PanelTool::Delete),
            _ => false,
        }
    }
}

impl Tool {
    /// The icon of this tool, drawn on every ribbon and in every menu.
    ///
    /// One table, so the Stencil row and the Tools menu cannot disagree about
    /// what a tool looks like.
    pub(crate) const fn icon(self) -> Icon {
        match self {
            Tool::GeneratePaste => Icon::Generate,
            Tool::NewAperture => Icon::Aperture,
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
            Tool::Cut => Icon::Cut,
            Tool::TrimLine => Icon::Cut,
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
fn tool_hint(tool: Tool) -> &'static str {
    match tool {
        Tool::Fit => "tool-hint-fit",
        Tool::Dfm => "tool-hint-dfm",
        Tool::Checklist => "tool-hint-checklist",
        Tool::ExtractNets => "tool-hint-nets",
        Tool::Net => "tool-hint-net",
        Tool::Connect => "tool-hint-connect",
        Tool::Cut => "tool-hint-cut",
        Tool::TrimLine => "tool-hint-trim-line",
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
