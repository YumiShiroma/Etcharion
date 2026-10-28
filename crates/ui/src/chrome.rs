//! Top bar, toolbar and the actions they invoke.

use super::*;

impl Shell {
    /// Menus, project identity, process state and the mode chips.
    pub(crate) fn top_bar(&mut self, ui: &mut egui::Ui) {
        let rect = ui.max_rect();
        ui.horizontal_centered(|ui| {
            egui::MenuBar::new().ui(ui, |ui| {
                ui.menu_button(self.localizer.tr("menu-file"), |ui| {
                    if ui.button(self.localizer.tr("action-save")).clicked() {
                        self.save_project();
                    }
                    ui.separator();
                    if ui.button(self.localizer.tr("action-quit")).clicked() {
                        ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
                    }
                });
                ui.menu_button(self.localizer.tr("menu-edit"), |ui| {
                    if ui.button(self.localizer.tr("action-undo")).clicked()
                        && self.history.undo(&mut self.board).is_some()
                    {
                        self.rebuild();
                    }
                    if ui.button(self.localizer.tr("action-redo")).clicked()
                        && self.history.redo(&mut self.board).is_some()
                    {
                        self.rebuild();
                    }
                });
                ui.menu_button(self.localizer.tr("menu-tools"), |ui| {
                    if ui.button(self.localizer.tr("action-dfm")).clicked() {
                        self.run_dfm();
                    }
                    if ui.button(self.localizer.tr("action-stackup")).clicked() {
                        self.show_stackup = true;
                    }
                    if ui.button(self.localizer.tr("action-workspaces")).clicked() {
                        self.show_workspaces = true;
                    }
                });
                ui.menu_button(self.localizer.tr("menu-view"), |ui| {
                    for (width, key) in [
                        (ToolbarWidth::Full, "toolbar-full"),
                        (ToolbarWidth::Left, "toolbar-left"),
                        (ToolbarWidth::Centered, "toolbar-centred"),
                    ] {
                        if ui
                            .selectable_label(
                                self.layout.toolbar_width == width,
                                self.localizer.tr(key),
                            )
                            .clicked()
                        {
                            self.layout.toolbar_width = width;
                        }
                    }
                    ui.separator();
                    if ui
                        .selectable_label(
                            self.layout.density == Density::Labels,
                            self.localizer.tr("density-labels"),
                        )
                        .clicked()
                    {
                        self.layout.density = Density::Labels;
                    }
                    if ui
                        .selectable_label(
                            self.layout.density == Density::Icons,
                            self.localizer.tr("density-icons"),
                        )
                        .clicked()
                    {
                        self.layout.density = Density::Icons;
                    }
                    ui.separator();
                    ui.checkbox(&mut self.show_labels, self.localizer.tr("action-labels"));
                    if ui
                        .button(self.localizer.tr("action-reset-layout"))
                        .clicked()
                    {
                        let theme = self.theme;
                        self.layout = Layout::default();
                        self.theme = theme;
                    }
                    ui.separator();
                    if ui.button(self.localizer.tr("action-workspaces")).clicked() {
                        self.show_workspaces = true;
                    }
                });
                ui.menu_button(self.localizer.tr("menu-help"), |ui| {
                    if ui.button(self.localizer.tr("action-help")).clicked() {
                        self.show_help = true;
                    }
                    if ui.button(self.localizer.tr("action-about")).clicked() {
                        self.show_about = true;
                    }
                });
            });

            if rect.width() > 1180.0 {
                let title = self.title.clone();
                let galley = ui.painter().layout_no_wrap(
                    title,
                    egui::FontId::proportional(13.0),
                    self.theme.text(),
                );
                let origin = egui::pos2(
                    rect.center().x - galley.size().x * 0.5,
                    rect.center().y - galley.size().y * 0.5,
                );
                ui.painter().galley(origin, galley, self.theme.text());
                ui.painter().circle_filled(
                    egui::pos2(origin.x - 10.0, rect.center().y),
                    2.5,
                    self.theme.ok(),
                );
            }

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let theme = self.theme;
                if ui
                    .add(
                        egui::Button::new(
                            egui::RichText::new(if theme == Theme::Light {
                                "Night"
                            } else {
                                "Day"
                            })
                            .size(9.5),
                        )
                        .frame(false),
                    )
                    .on_hover_text(self.localizer.tr("action-theme"))
                    .clicked()
                {
                    self.theme = theme.next();
                }

                if ui
                    .add(
                        egui::Button::new(
                            egui::RichText::new(if self.view3d { "3D" } else { "2D" }).size(9.5),
                        )
                        .fill(if self.view3d {
                            self.theme.accent_soft()
                        } else {
                            egui::Color32::TRANSPARENT
                        })
                        .stroke(if self.view3d {
                            egui::Stroke::new(1.0, self.theme.accent_line())
                        } else {
                            egui::Stroke::NONE
                        })
                        .corner_radius(4)
                        .min_size(egui::vec2(26.0, 22.0)),
                    )
                    .clicked()
                {
                    self.view3d = !self.view3d;
                }

                for mode in Mode::ALL.iter().rev() {
                    self.mode_chip(ui, *mode);
                }

                self.dfm_badge(ui);
            });
        });
    }

    /// One compact mode chip.
    pub(crate) fn mode_chip(&mut self, ui: &mut egui::Ui, mode: Mode) {
        let selected = self.mode == mode;
        let text = egui::RichText::new(self.localizer.tr(mode.short_key()))
            .size(11.5)
            .strong()
            .color(if selected {
                self.theme.accent_strong()
            } else {
                self.theme.text_secondary()
            });
        let response = ui.add(
            egui::Button::new(text)
                .fill(if selected {
                    self.theme.accent_soft()
                } else {
                    egui::Color32::TRANSPARENT
                })
                .stroke(if selected {
                    egui::Stroke::new(1.0, self.theme.accent_line())
                } else {
                    egui::Stroke::NONE
                })
                .corner_radius(4)
                .min_size(egui::vec2(44.0, 26.0)),
        );
        if response
            .on_hover_text(self.localizer.tr(mode.key()))
            .clicked()
        {
            self.mode = mode;
        }
    }

    /// The DFM chip: warning count when a report exists, a quiet label before.
    pub(crate) fn dfm_badge(&mut self, ui: &mut egui::Ui) {
        let (label, colour, fill, line) = match &self.dfm {
            Some(report) => {
                let warnings = report.count(etcharion_dfm::Severity::Warning);
                let errors = report.count(etcharion_dfm::Severity::Error);
                if errors > 0 {
                    (
                        format!("DFM · {errors} ERR"),
                        self.theme.danger(),
                        egui::Color32::from_rgba_unmultiplied(0xfb, 0x7d, 0x8e, 26),
                        egui::Color32::from_rgba_unmultiplied(0xfb, 0x7d, 0x8e, 90),
                    )
                } else if warnings > 0 {
                    (
                        format!("DFM · {warnings} WARN"),
                        self.theme.warn(),
                        egui::Color32::from_rgba_unmultiplied(0xf6, 0xc4, 0x53, 24),
                        egui::Color32::from_rgba_unmultiplied(0xf6, 0xc4, 0x53, 86),
                    )
                } else {
                    (
                        "DFM · OK".to_owned(),
                        self.theme.ok(),
                        egui::Color32::TRANSPARENT,
                        self.theme.panel_stroke(),
                    )
                }
            }
            None => (
                "DFM".to_owned(),
                self.theme.text_tertiary(),
                egui::Color32::TRANSPARENT,
                self.theme.panel_stroke(),
            ),
        };

        if ui
            .add(
                egui::Button::new(
                    egui::RichText::new(label)
                        .size(9.5)
                        .monospace()
                        .color(colour),
                )
                .fill(fill)
                .stroke(egui::Stroke::new(1.0, line))
                .corner_radius(4)
                .min_size(egui::vec2(0.0, 22.0)),
            )
            .clicked()
        {
            self.mode = Mode::Analysis;
            if self.dfm.is_none() {
                self.run_dfm();
                self.show_dfm = false;
            }
        }
    }

    /// The contextual toolbar for the current mode.
    ///
    /// CAM keeps the five-stage preparation ribbon because that is its whole
    /// workflow. Every other mode gets only the actions it owns, which is the
    /// point of a contextual toolbar: no dead buttons from another workspace.
    pub(crate) fn toolbar(&mut self, ui: &mut egui::Ui) {
        let wide = ui.available_width() > 1180.0;
        ui.horizontal_centered(|ui| {
            for tool in [ToolMode::Select, ToolMode::Pan, ToolMode::Measure] {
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
                }
            }
            ui.separator();
            if self.mode == Mode::Cam {
                let stages = [
                    ("stage-import", Mode::Cam),
                    ("stage-dfm", Mode::Analysis),
                    ("stage-etch", Mode::Cam),
                    ("stage-panel", Mode::Panelize),
                    ("stage-output", Mode::Cam),
                ];
                for (index, (key, mode)) in stages.iter().enumerate() {
                    let active = self.cam_stage == index;
                    let state = self.stage_state(index);
                    let text = egui::RichText::new(format!(
                        "{:02}  {}  {state}",
                        index + 1,
                        self.localizer.tr(key)
                    ))
                    .size(11.0)
                    .color(if active {
                        self.theme.accent_strong()
                    } else {
                        self.theme.text_secondary()
                    });
                    if ui
                        .add(
                            egui::Button::new(text)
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
                                .min_size(egui::vec2(0.0, 30.0)),
                        )
                        .clicked()
                    {
                        self.cam_stage = index;
                        self.mode = *mode;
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

            let tools = Self::tools_for(self.mode);
            let mut actions = tools.to_vec();
            if !wide {
                actions.retain(|tool| {
                    matches!(
                        tool,
                        Tool::Fit | Tool::Dfm | Tool::Undo | Tool::Redo | Tool::BuildPanel
                    )
                });
            }
            for tool in actions {
                let enabled = self.tool_enabled(tool);
                if ui
                    .add_enabled(
                        enabled,
                        egui::Button::new(
                            egui::RichText::new(self.localizer.tr(tool.key())).size(11.0),
                        )
                        .fill(if self.tool_active(tool) {
                            self.theme.accent_soft()
                        } else {
                            egui::Color32::TRANSPARENT
                        })
                        .stroke(if self.tool_active(tool) {
                            egui::Stroke::new(1.0, self.theme.accent_line())
                        } else {
                            egui::Stroke::NONE
                        })
                        .corner_radius(4)
                        .min_size(egui::vec2(0.0, 28.0)),
                    )
                    .clicked()
                {
                    self.run_tool(tool);
                }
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
            _ => true,
        }
    }

    pub(crate) fn tool_active(&self, tool: Tool) -> bool {
        match tool {
            Tool::Labels => self.show_labels,
            Tool::Dfm => self.job == Some(JobKind::Dfm),
            Tool::ExtractNets => self.job == Some(JobKind::Nets),
            _ => false,
        }
    }

    pub(crate) fn run_tool(&mut self, tool: Tool) {
        match tool {
            Tool::Fit => self.fit(),
            Tool::FitWindow => self.fit_window(),
            Tool::Pour => self.pour(),
            Tool::Dfm => self.run_dfm(),
            Tool::Stackup => self.show_stackup = true,
            Tool::Tables => self.show_tables = true,
            Tool::Labels => self.show_labels = !self.show_labels,
            Tool::Undo => {
                if self.history.undo(&mut self.board).is_some() {
                    self.rebuild();
                }
            }
            Tool::Redo => {
                if self.history.redo(&mut self.board).is_some() {
                    self.rebuild();
                }
            }
            Tool::BuildPanel => self.build_panel(),
            Tool::Collect => {
                let added = etcharion_ops::collect_apertures(&mut self.board);
                self.saved = Some(format!("+{added}"));
            }
            Tool::NewAperture => self.show_aperture_editor = true,
            Tool::NewFootprint => self.show_footprint_editor = true,
            Tool::AddSample => {
                let pads = [
                    etcharion_ops::FootprintPad {
                        x_nm: -500_000,
                        y_nm: 0,
                        diameter_nm: 600_000,
                    },
                    etcharion_ops::FootprintPad {
                        x_nm: 500_000,
                        y_nm: 0,
                        diameter_nm: 600_000,
                    },
                ];
                let id = etcharion_ops::add_footprint(&mut self.board.library, "0603", &pads);
                self.library_selection = Some(id);
                self.component_selection = None;
            }
            Tool::Apply => self.apply_library_item(),
            Tool::GeneratePaste => self.build_paste(),
            Tool::SaveRecipe => self.save_stencil_recipe(),
            Tool::ExtractNets => self.extract_nets(),
        }
    }

    /// The live state of one preparation stage.
    pub(crate) fn stage_state(&self, index: usize) -> String {
        match index {
            0 => format!("{}", self.layers.len()),
            1 => match &self.dfm {
                _ if self.job == Some(JobKind::Dfm) => "…".to_owned(),
                Some(report) => {
                    let warnings = report.count(etcharion_dfm::Severity::Warning);
                    if warnings > 0 {
                        format!("{warnings}")
                    } else {
                        "OK".to_owned()
                    }
                }
                None => "—".to_owned(),
            },
            2 => {
                if self.film_offset_mm.abs() < 1e-6 {
                    "0µm".to_owned()
                } else {
                    format!("{:+.0}µm", self.film_offset_mm * 1000.0)
                }
            }
            3 => self.panel_summary.map_or_else(
                || "—".to_owned(),
                |summary| format!("{}-up", summary.instances),
            ),
            _ => format!("{}", self.sources.len().max(1)),
        }
    }

    pub(crate) fn apply_library_item(&mut self) {
        let Some(id) = self.library_selection.clone() else {
            return;
        };
        match self.target_layer() {
            Some(layer) if self.mode == Mode::Aperture => {
                if etcharion_ops::apply_aperture(&mut self.board, layer, &id).is_ok() {
                    self.rebuild();
                }
            }
            Some(layer) => {
                let centre = self
                    .board
                    .bounds()
                    .map_or(Point::ORIGIN, |bounds| bounds.centre());
                if etcharion_ops::place_footprint(&mut self.board, layer, &id, centre).is_ok() {
                    self.rebuild();
                }
            }
            None => {}
        }
    }

    pub(crate) fn build_panel(&mut self) {
        match etcharion_ops::panelize(&self.board, &self.panel_spec) {
            Ok((board, summary)) => {
                self.board = board;
                self.panel_summary = Some(summary);
                self.selection = None;
                self.component_selection = None;
                self.rebuild();
                self.run_dfm();
            }
            Err(error) => self.saved = Some(format!("panel: {error}")),
        }
    }

    pub(crate) fn build_paste(&mut self) {
        let expansion = (f64::from(self.stencil_expansion_mm) * 1e6) as i64;
        let thickness = (f64::from(self.stencil_thickness_mm) * 1e6) as i64;
        match etcharion_ops::generate_paste(&mut self.board, expansion, thickness) {
            Ok(summary) => {
                self.stencil = Some(summary);
                self.rebuild();
            }
            Err(error) => self.saved = Some(format!("stencil: {error}")),
        }
    }

    pub(crate) fn save_stencil_recipe(&mut self) {
        let name = if self.recipe_name.trim().is_empty() {
            format!("Recipe {}", self.recipes.recipes.len() + 1)
        } else {
            self.recipe_name.trim().to_owned()
        };
        self.recipes.put(StencilRecipe {
            name: name.clone(),
            expansion_mm: self.stencil_expansion_mm,
            thickness_mm: self.stencil_thickness_mm,
        });
        self.recipe_name = name;
    }
}
