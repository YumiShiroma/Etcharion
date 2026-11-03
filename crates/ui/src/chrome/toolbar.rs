//! The tool ribbon and the tool table.

use crate::*;

use super::icons;

impl Shell {
    /// The contextual toolbar for the current mode.
    ///
    /// CAM keeps the five-stage preparation ribbon because that is its whole
    /// workflow. Every other mode gets only the actions it owns, which is the
    /// point of a contextual toolbar: no dead buttons from another workspace.
    pub(crate) fn toolbar(&mut self, ui: &mut egui::Ui) {
        if self.mode == Mode::Analysis {
            self.dfm_toolbar(ui);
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
                    self.mode = mode;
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

            if wide {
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
                                        self.localizer.tr("panel-layers").to_lowercase(),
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
            if ui
                .add(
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
                    .stroke(if active {
                        egui::Stroke::new(1.0, self.theme.accent_line())
                    } else {
                        egui::Stroke::NONE
                    })
                    .corner_radius(4)
                    .min_size(egui::vec2(0.0, 28.0)),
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

    /// The DFM ribbon: navigation, review and repair as icon groups.
    fn dfm_toolbar(&mut self, ui: &mut egui::Ui) {
        // The row is sized by its content, so it has to be measured before it
        // can be centred. A sizing pass measures without drawing or reacting;
        // the width is kept because icon rows do not change between frames.
        if self.ui.dfm_toolbar_w <= 0.0 {
            let max_rect = ui.available_rect_before_wrap();
            self.ui.dfm_toolbar_w = ui
                .scope_builder(
                    egui::UiBuilder::new()
                        .id_salt("dfm-toolbar-measure")
                        .max_rect(max_rect)
                        .sizing_pass()
                        .invisible(),
                    |ui| {
                        ui.horizontal(|ui| self.dfm_icons(ui));
                    },
                )
                .response
                .rect
                .width();
        }
        let space = ((ui.available_width() - self.ui.dfm_toolbar_w) * 0.5).max(0.0);
        ui.horizontal(|ui| {
            // Inside the row: a bare `add_space` on a vertical ui would pad
            // the panel's height, not its width.
            ui.add_space(space);
            self.dfm_icons(ui);
        });
    }

    /// The icon row itself, in reading order: navigate, review, repair, focus,
    /// edit, history, view.
    fn dfm_icons(&mut self, ui: &mut egui::Ui) {
        self.mode_icon(
            ui,
            icons::SELECT,
            ToolMode::Select,
            "tool-select",
            "help-select",
        );
        self.mode_icon(ui, icons::PAN, ToolMode::Pan, "tool-pan", "help-pan");
        ui.separator();
        self.dfm_tool_button(ui, Tool::Dfm, icons::RUN);
        self.dfm_tool_button(ui, Tool::Checklist, icons::CHECKLIST);
        self.dfm_tool_button(ui, Tool::ExtractNets, icons::NETLIST);
        ui.separator();
        self.dfm_tool_button(ui, Tool::Net, icons::NET);
        self.dfm_tool_button(ui, Tool::Connect, icons::CONNECT);
        self.dfm_tool_button(ui, Tool::Cut, icons::CUT);
        self.dfm_tool_button(ui, Tool::Via, icons::VIA);
        ui.separator();
        self.dfm_tool_button(ui, Tool::FocusCopper, icons::COPPER);
        self.dfm_tool_button(ui, Tool::FocusSilk, icons::SILK);
        self.dfm_tool_button(ui, Tool::FocusMask, icons::MASK);
        ui.separator();
        self.dfm_tool_button(ui, Tool::Move, icons::MOVE);
        self.dfm_tool_button(ui, Tool::Delete, icons::DELETE);
        ui.separator();
        self.dfm_tool_button(ui, Tool::Undo, icons::UNDO);
        self.dfm_tool_button(ui, Tool::Redo, icons::REDO);
        ui.separator();
        self.dfm_tool_button(ui, Tool::Fit, icons::FIT);
    }

    /// One Select/Pan icon and its mode switch.
    fn mode_icon(
        &mut self,
        ui: &mut egui::Ui,
        icon: egui::ImageSource<'static>,
        mode: ToolMode,
        label: &'static str,
        hint: &'static str,
    ) {
        let label = self.localizer.tr(label);
        let hint = self.localizer.tr(hint);
        if icon_button(
            ui,
            self.theme,
            icon,
            &label,
            &hint,
            self.tool_mode == mode,
            true,
        ) {
            self.tool_mode = mode;
            self.pending = None;
            self.cancel_move();
        }
    }

    /// One DFM action with its tooltip and enabled/active state.
    fn dfm_tool_button(&mut self, ui: &mut egui::Ui, tool: Tool, icon: egui::ImageSource<'static>) {
        let label = self.localizer.tr(tool.key());
        let hint = self.localizer.tr(tool_hint(tool));
        if icon_button(
            ui,
            self.theme,
            icon,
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
            Mode::Analysis => &[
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
            Mode::Aperture => &[Tool::Collect, Tool::NewAperture, Tool::Apply, Tool::Fit],
            Mode::Component => &[Tool::NewFootprint, Tool::AddSample, Tool::Apply, Tool::Fit],
            Mode::Stencil => &[Tool::GeneratePaste, Tool::SaveRecipe, Tool::Fit],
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
            Tool::Connect => self.selected_hits().len() == 2,
            Tool::Cut => self.selection.is_some() && self.multi_selection.is_empty(),
            _ => true,
        }
    }

    pub(crate) fn tool_active(&self, tool: Tool) -> bool {
        match tool {
            Tool::Labels => self.show_labels,
            Tool::Dfm => self.job == Some(JobKind::Dfm),
            Tool::ExtractNets => self.job == Some(JobKind::Nets),
            Tool::Move => self.cursor.move_mode,
            _ => false,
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
        Tool::Move => "tool-hint-move",
        Tool::Delete => "tool-hint-delete",
        Tool::Undo => "tool-hint-undo",
        Tool::Redo => "tool-hint-redo",
        _ => "tool-hint-default",
    }
}

/// A tinted SVG icon with a filled accent state and a name/hint tooltip.
fn icon_button(
    ui: &mut egui::Ui,
    theme: Theme,
    icon: egui::ImageSource<'static>,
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
    let image = egui::Image::new(icon)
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
