//! The tool ribbon and the tool table.

use crate::*;

use crate::icons::{self, Icon};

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
        self.toolbar_body(ui, false);
    }

    /// The toolbar body, with the right-side status left out while measuring.
    fn toolbar_body(&mut self, ui: &mut egui::Ui, measuring: bool) {
        if self.mode == Mode::Dfm {
            self.dfm_toolbar(ui);
            return;
        }
        if self.mode == Mode::Stencil {
            // Stencil owns the row: the mode chips and the mode name are not
            // part of its tool list, and the top bar already names the mode.
            self.tool_mode = ToolMode::Select;
            ui.horizontal_centered(|ui| self.stencil_icons(ui));
            return;
        }
        let wide = ui.available_width() > 1180.0;
        ui.horizontal_centered(|ui| {
            self.tool_mode_chips(ui);
            ui.separator();
            if self.mode == Mode::Cam {
                let states = [0, 1, 2, 3, 4].map(|index| self.stage_state(index));
                if let Some((index, mode)) =
                    widgets::stage_buttons(ui, self.theme, &self.localizer, self.cam_stage, &states)
                {
                    self.cam_stage = index;
                    self.set_mode(mode);
                    // Etch has no tools of its own: the step is the film
                    // compensation, so opening it is what the chip is for.
                    if index == 2 {
                        self.show_film = true;
                    }
                }
                ui.separator();
            } else {
                ui.label(
                    egui::RichText::new(self.localizer.tr(self.mode.key()).to_uppercase())
                        .size(11.0)
                        .strong()
                        .color(self.theme.accent_strong()),
                );
                ui.separator();
            }

            let mut tools = Self::tools_for(self.mode).to_vec();
            if !wide {
                tools.retain(|tool| widgets::is_primary(*tool));
            }
            if let Some(tool) = widgets::tool_buttons(
                ui,
                self.theme,
                &self.localizer,
                &tools,
                |tool| self.tool_enabled(tool),
                |tool| self.tool_active(tool),
            ) {
                self.run_tool(tool);
            }

            if !wide {
                ui.menu_button(
                    egui::RichText::new(self.localizer.tr("action-more")).size(11.0),
                    |ui| {
                        for tool in Self::tools_for(self.mode) {
                            if ui.button(self.localizer.tr(tool.key())).clicked() {
                                self.run_tool(*tool);
                                ui.close();
                            }
                        }
                        ui.checkbox(&mut self.show_labels, self.localizer.tr("action-labels"));
                    },
                );
            }

            if wide && !measuring {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    egui::Frame::NONE
                        .fill(self.theme.field())
                        .stroke(egui::Stroke::new(1.0, self.theme.panel_stroke()))
                        .corner_radius(egui::CornerRadius::same(4))
                        .inner_margin(egui::Margin::symmetric(8, 3))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                let (rect, _) = ui.allocate_exact_size(
                                    egui::vec2(5.0, 5.0),
                                    egui::Sense::hover(),
                                );
                                ui.painter()
                                    .circle_filled(rect.center(), 2.5, self.theme.accent());
                                ui.label(
                                    egui::RichText::new(format!(
                                        "{} · {} · {}",
                                        self.layers.len(),
                                        self.localizer
                                            .tr_count("unit-layer", self.layers.len() as i64),
                                        if self.units_mil { "mil" } else { "mm" }
                                    ))
                                    .size(9.5)
                                    .monospace()
                                    .color(self.theme.text_secondary()),
                                );
                            });
                        });
                });
            }
        });
    }

    /// The Select / Pan / Measure chips of the current mode.
    ///
    /// Rules mode has no measure tool, so the chip is not drawn there and a
    /// measure armed in another mode falls back to Select on the way in.
    fn tool_mode_chips(&mut self, ui: &mut egui::Ui) {
        if self.tool_mode == ToolMode::Measure && !windows::measure_available(self.mode) {
            self.tool_mode = ToolMode::Select;
        }
        if !placement::available(self.mode) {
            // Rules mode has no placement tools: leave the armed one on entry.
            self.leave_flash_place();
            self.leave_text_tool();
            self.leave_polygon();
        }
        let mut mode_tools = vec![ToolMode::Select, ToolMode::Pan];
        if windows::measure_available(self.mode) {
            mode_tools.push(ToolMode::Measure);
        }
        for tool in mode_tools {
            let active = self.tool_mode == tool;
            // The border is painted rather than handed to the button, so
            // hovering it cannot widen it and push the chips beside it.
            if crate::widgets::bordered_button(
                ui,
                egui::Button::new(
                    egui::RichText::new(self.localizer.tr(tool.key()))
                        .size(11.0)
                        .color(if active {
                            self.theme.accent_strong()
                        } else {
                            self.theme.text_secondary()
                        }),
                )
                .fill(if active {
                    self.theme.accent_soft()
                } else {
                    egui::Color32::TRANSPARENT
                })
                .min_size(egui::vec2(0.0, 28.0)),
                egui::Stroke::new(
                    1.0,
                    if active {
                        self.theme.accent_line()
                    } else {
                        egui::Color32::TRANSPARENT
                    },
                ),
                4,
            )
            .clicked()
            {
                self.tool_mode = tool;
                // Switching the tool ends the move command and any other
                // command that was waiting for its selection.
                self.pending = None;
                self.cancel_move();
            }
        }
    }

    /// The width the DFM panel needs for its icons and their margins.
    ///
    /// The row is content sized, so it is measured once with an invisible
    /// sizing pass — no paint, no clicks — and the result cached. Measuring
    /// before the panel is placed keeps the panel the right size on the first
    /// frame instead of snapping after one.
    /// The natural width of the whole toolbar, measured with the same code that
    /// draws it, without the right-side status.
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
        ui.horizontal(|ui| self.toolbar_body(ui, true))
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
    let mut button = egui::Button::image(image)
        .frame(false)
        .corner_radius(egui::CornerRadius::same(5))
        .min_size(egui::vec2(30.0, 28.0));
    if active {
        button = button
            .fill(theme.accent_soft())
            .stroke(egui::Stroke::new(1.0, theme.accent_line()));
    }
    ui.add_enabled(enabled, button)
        .on_hover_text(format!("{label}\n{hint}"))
        .clicked()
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
