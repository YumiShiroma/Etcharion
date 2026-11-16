//! The tool ribbon and the tool table.

use crate::*;

use crate::icons::{self, Icon};
use crate::shortcuts::Shortcut;

/// Breathing room between the first or last icon and the panel frame.
const DFM_EDGE_PAD: f32 = 6.0;
/// The panel frame's inner margin, mirrored here to size the panel.
const FRAME_PAD: f32 = 8.0;

impl Shell {
    /// The contextual toolbar for the current mode.
    ///
    /// CAM keeps the five-stage preparation ribbon because that is its whole
    /// workflow. Every other mode gets only the actions it owns, which is the
    /// point of a contextual toolbar: no dead buttons from another workspace.
    pub(crate) fn toolbar(&mut self, ui: &mut egui::Ui) {
        self.toolbar_body(ui);
    }

    /// The toolbar body, with the right-side status left out while measuring.
    fn toolbar_body(&mut self, ui: &mut egui::Ui) {
        match self.mode {
            Mode::Dfm => self.dfm_toolbar(ui),
            Mode::Stencil => {
                // Stencil owns the row: the mode chips and the mode name are
                // not part of its tool list, and the top bar already names the
                // mode.
                self.tool_mode = ToolMode::Select;
                ui.horizontal_centered(|ui| self.stencil_icons(ui));
            }
            Mode::Cam => {
                ui.horizontal_centered(|ui| self.cam_tools(ui));
            }
            // The panel assembly works from its own column and has no ribbon.
            Mode::Panelize => {}
        }
    }

    /// The CAM ribbon: one icon per action, in the order a session uses them.
    ///
    /// Every entry is a picture with a name on hover; the five preparation
    /// stages this ribbon used to carry live in the Tools menu now.
    fn cam_tools(&mut self, ui: &mut egui::Ui) {
        self.cam_file_group(ui);
        ui.separator();
        self.cam_menu(ui, Icon::Origins, "menu-origins", "", |shell, ui| {
            shell.origins_items(ui)
        });
        ui.separator();
        self.cam_history_group(ui);
        ui.separator();
        self.cam_edit_group(ui);
        ui.separator();
        self.cam_review_group(ui);
        ui.separator();
        self.cam_output_group(ui);
    }

    /// New, save, open, import.
    fn cam_file_group(&mut self, ui: &mut egui::Ui) {
        if self.cam_icon(
            ui,
            Icon::New,
            "action-new-project",
            Some(Shortcut::NewProject),
            false,
            true,
        ) {
            self.new_project();
        }
        if self.cam_icon(
            ui,
            Icon::Save,
            "action-save",
            Some(Shortcut::Save),
            false,
            true,
        ) {
            self.save_project();
        }
        if self.cam_icon(
            ui,
            Icon::Open,
            "action-open",
            Some(Shortcut::OpenFile),
            false,
            true,
        ) {
            self.start_dialog(FileDialog::Open);
        }
        if self.cam_icon(
            ui,
            Icon::Import,
            "action-import",
            Some(Shortcut::Import),
            false,
            true,
        ) {
            self.start_dialog(FileDialog::Import);
        }
    }

    /// Undo and redo, dead without history.
    fn cam_history_group(&mut self, ui: &mut egui::Ui) {
        let undo = self.history.depth() > 0;
        let redo = self.history.redo_depth() > 0;
        if self.cam_icon(
            ui,
            Icon::Undo,
            "action-undo",
            Some(Shortcut::Undo),
            false,
            undo,
        ) {
            self.run_tool(Tool::Undo);
        }
        if self.cam_icon(
            ui,
            Icon::Redo,
            "action-redo",
            Some(Shortcut::Redo),
            false,
            redo,
        ) {
            self.run_tool(Tool::Redo);
        }
    }

    /// Move, copy, rotate, mirror and delete.
    fn cam_edit_group(&mut self, ui: &mut egui::Ui) {
        if self.cam_icon(
            ui,
            Icon::Move,
            "action-move",
            Some(Shortcut::Move),
            self.cursor.move_mode,
            true,
        ) {
            self.pending = None;
            self.cursor.move_mode = true;
            self.tool_mode = ToolMode::Select;
        }
        if self.cam_icon(
            ui,
            Icon::Copy,
            "action-copy",
            Some(Shortcut::Copy),
            false,
            true,
        ) {
            self.copy_selected();
        }
        if self.cam_icon(
            ui,
            Icon::Rotate,
            "action-rotate",
            Some(Shortcut::RotateClockwise),
            false,
            true,
        ) {
            self.edit_selected(EditAction::Rotate(90.0), 0.0);
        }
        self.cam_menu(ui, Icon::Mirror, "action-mirror", "", |shell, ui| {
            shell.mirror_items(ui)
        });
        if self.cam_icon(
            ui,
            Icon::Delete,
            "action-delete",
            Some(Shortcut::Delete),
            false,
            true,
        ) {
            self.edit_selected(EditAction::Delete, 0.0);
        }
    }

    /// Measure, align and oversize.
    fn cam_review_group(&mut self, ui: &mut egui::Ui) {
        let measure = windows::measure_available(self.mode);
        if self.cam_icon(
            ui,
            Icon::Ruler,
            "panel-measure",
            Some(Shortcut::Measure),
            self.tool_mode == ToolMode::Measure,
            measure,
        ) {
            self.tool_mode = if self.tool_mode == ToolMode::Measure {
                ToolMode::Select
            } else {
                ToolMode::Measure
            };
        }
        if self.cam_icon(ui, Icon::Align, "action-align", None, false, true) {
            self.open_align();
        }
        if self.cam_icon(ui, Icon::Oversize, "action-oversize", None, false, true) {
            self.ui.oversize.open = true;
        }
    }

    /// Quick part and the report window.
    fn cam_output_group(&mut self, ui: &mut egui::Ui) {
        if self.cam_icon(ui, Icon::Part, "action-quick-part", None, false, true) {
            if self.selection_count() == 0 {
                self.arm_pending(Pending::QuickPart);
            } else {
                self.begin_quick_part();
            }
        }
        if self.cam_icon(ui, Icon::Report, "action-reports", None, false, true) {
            self.open_reports();
        }
    }

    /// One icon of the CAM ribbon.
    fn cam_icon(
        &mut self,
        ui: &mut egui::Ui,
        icon: Icon,
        key: &str,
        shortcut: Option<Shortcut>,
        active: bool,
        enabled: bool,
    ) -> bool {
        let theme = self.theme;
        let label = self.localizer.tr(key);
        let hint = self.shortcut_hint_or_blank(shortcut);
        icon_button(ui, theme, &self.icons, icon, &label, &hint, active, enabled)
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
            .image(icon)
            .fit_to_exact_size(egui::vec2(17.0, 17.0))
            .tint(theme.text_secondary());
        let button = egui::Button::image(image)
            .frame(false)
            .corner_radius(egui::CornerRadius::same(5))
            .min_size(egui::vec2(30.0, 28.0));
        let (response, _) =
            egui::containers::menu::SubMenuButton::from_button(button).ui(ui, |ui| {
                items(self, ui);
            });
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
        ui.horizontal(|ui| self.toolbar_body(ui))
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
        ui.horizontal(|ui| self.dfm_icons(ui, narrow))
            .response
            .rect
            .width()
    }

    /// The DFM ribbon: everything the mode can do, as icon groups.
    fn dfm_toolbar(&mut self, ui: &mut egui::Ui) {
        let narrow = self.dfm_narrow(ui.ctx().content_rect().width());
        ui.horizontal(|ui| {
            ui.add_space(DFM_EDGE_PAD);
            self.dfm_icons(ui, narrow);
            ui.add_space(DFM_EDGE_PAD);
        });
    }

    /// The icon row itself, in reading order: review, repair, focus, edit,
    /// history and view. On a narrow window the primary four stay and the rest
    /// move into a More menu, the way the text ribbon folds.
    fn dfm_icons(&mut self, ui: &mut egui::Ui, narrow: bool) {
        if narrow {
            for tool in [Tool::Dfm, Tool::Checklist, Tool::Cut, Tool::Fit] {
                self.dfm_tool_button(ui, tool, tool.icon());
            }
            ui.separator();
            ui.menu_button(
                egui::RichText::new(self.localizer.tr("action-more")).size(11.0),
                |ui| {
                    for tool in dfm_tools() {
                        if ui.button(self.localizer.tr(tool.key())).clicked() {
                            self.run_tool(tool);
                            ui.close();
                        }
                    }
                },
            );
            return;
        }
        for (index, group) in dfm_groups().iter().enumerate() {
            if index > 0 {
                ui.separator();
            }
            for tool in *group {
                self.dfm_tool_button(ui, *tool, tool.icon());
            }
        }
    }

    /// One DFM action with its tooltip and enabled/active state.
    fn dfm_tool_button(&mut self, ui: &mut egui::Ui, tool: Tool, icon: Icon) {
        let label = self.localizer.tr(tool.key());
        let hint = self.localizer.tr(tool_hint(tool));
        if icon_button(
            ui,
            self.theme,
            &self.icons,
            icon,
            &label,
            &hint,
            self.tool_active(tool),
            self.tool_enabled(tool),
        ) {
            self.run_tool(tool);
        }
    }

    /// The Stencil row: the tools the mode owns, each with an icon.
    fn stencil_icons(&mut self, ui: &mut egui::Ui) {
        for tool in Self::tools_for(Mode::Stencil) {
            self.stencil_tool_button(ui, *tool);
        }
    }

    fn stencil_tool_button(&mut self, ui: &mut egui::Ui, tool: Tool) {
        let label = self.localizer.tr(tool.key());
        let hint = self.localizer.tr(tool_hint(tool));
        if icon_button(
            ui,
            self.theme,
            &self.icons,
            tool.icon(),
            &label,
            &hint,
            self.tool_active(tool),
            self.tool_enabled(tool),
        ) {
            self.run_tool(tool);
        }
    }

    pub(crate) fn tools_for(mode: Mode) -> &'static [Tool] {
        match mode {
            Mode::Cam => &[
                Tool::Fit,
                Tool::FitWindow,
                Tool::Pour,
                Tool::Dfm,
                Tool::Undo,
                Tool::Redo,
                Tool::Stackup,
                Tool::Tables,
                Tool::Labels,
            ],
            Mode::Panelize => &[
                Tool::Fit,
                Tool::BuildPanel,
                Tool::Dfm,
                Tool::Undo,
                Tool::Redo,
            ],
            Mode::Dfm => &[
                Tool::Dfm,
                Tool::ExtractNets,
                Tool::Move,
                Tool::Delete,
                Tool::Net,
                Tool::Via,
                Tool::Connect,
                Tool::Cut,
                Tool::Pour,
                Tool::Undo,
                Tool::Redo,
                Tool::Fit,
                Tool::FitWindow,
                Tool::Tables,
            ],
            Mode::Stencil => &[
                Tool::GeneratePaste,
                Tool::NewAperture,
                Tool::ApertureLibrary,
                Tool::Collect,
                Tool::Apply,
                Tool::SaveRecipe,
                Tool::Fit,
                Tool::Labels,
            ],
        }
    }

    pub(crate) fn tool_enabled(&self, tool: Tool) -> bool {
        match tool {
            Tool::Undo => self.history.depth() > 0,
            Tool::Redo => self.history.redo_depth() > 0,
            Tool::Apply => self.library_selection.is_some(),
            Tool::Delete | Tool::Net | Tool::Via => {
                self.selection.is_some() || !self.multi_selection.is_empty()
            }
            Tool::Connect => true,
            Tool::Cut | Tool::DrawTrace => true,
            _ => true,
        }
    }

    pub(crate) fn tool_active(&self, tool: Tool) -> bool {
        match tool {
            Tool::Labels => self.show_labels,
            Tool::Dfm => self.job == Some(JobKind::Dfm),
            Tool::ExtractNets => self.job == Some(JobKind::Nets),
            Tool::Move => self.cursor.move_mode,
            Tool::Cut => self.ui.cut.armed || self.ui.cut.open,
            Tool::Connect => self.pending == Some(Pending::Connect),
            Tool::DrawTrace => self.trace_armed(),
            _ => false,
        }
    }
}

impl Tool {
    /// The icon of this tool, drawn on every ribbon and in every menu.
    ///
    /// One table, so the Stencil row and the Tools menu cannot disagree about
    /// what a tool looks like.
    pub(crate) fn icon(self) -> Icon {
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
            Tool::FitWindow => Icon::Fit,
            Tool::NewFootprint => Icon::Footprint,
            Tool::AddSample => Icon::Plus,
            Tool::Stackup => Icon::Stack,
            Tool::Tables => Icon::Table,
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
        Tool::Via => "tool-hint-via",
        Tool::FocusCopper => "tool-hint-copper",
        Tool::FocusSilk => "tool-hint-silk",
        Tool::FocusMask => "tool-hint-mask",
        Tool::DrawTrace => "tool-hint-draw-trace",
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
        .image(icon)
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

/// The DFM tools in reading order, one slice per group.
fn dfm_groups() -> &'static [&'static [Tool]] {
    &[
        &[Tool::Dfm, Tool::Checklist, Tool::ExtractNets],
        &[Tool::Net, Tool::Connect, Tool::Cut, Tool::Via],
        &[Tool::FocusCopper, Tool::FocusSilk, Tool::FocusMask],
        &[Tool::DrawTrace, Tool::Move, Tool::Delete],
        &[Tool::Undo, Tool::Redo],
        &[Tool::Fit],
    ]
}

/// Every DFM tool, in the order the menu lists them.
fn dfm_tools() -> Vec<Tool> {
    dfm_groups()
        .iter()
        .flat_map(|group| group.iter().copied())
        .collect()
}
