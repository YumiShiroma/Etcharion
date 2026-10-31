//! Top bar, toolbar and the actions they invoke.

use super::*;
use crate::object_info::{layer_kind_name, object_kind_name};
use etcharion_model::Layer;
use etcharion_render::SnapKind;

impl Shell {
    /// Pointer readout: position, unit and the object the cursor is snapped to.
    pub(crate) fn cursor_status(&self, ui: &mut egui::Ui) {
        let scale = if self.units_mil { 1.0 / 25.4 } else { 1.0 };
        let unit = if self.units_mil { "mil" } else { "mm" };
        let space = self.board.origins.space();
        let space = [space.x.get() as f32 / 1e6, space.y.get() as f32 / 1e6];
        let cursor_relative = self.cursor.world.map(|[x, y]| [x - space[0], y - space[1]]);

        match cursor_relative {
            Some([x, y]) => {
                ui.horizontal(|ui| {
                    ui.label(
                        egui::RichText::new("X")
                            .size(9.5)
                            .color(self.theme.text_tertiary()),
                    );
                    ui.label(
                        egui::RichText::new(format!("{:.4}", x * scale))
                            .size(13.0)
                            .monospace()
                            .color(self.theme.text()),
                    );
                    ui.add_space(8.0);
                    ui.label(
                        egui::RichText::new("Y")
                            .size(9.5)
                            .color(self.theme.text_tertiary()),
                    );
                    ui.label(
                        egui::RichText::new(format!("{:.4}", y * scale))
                            .size(13.0)
                            .monospace()
                            .color(self.theme.text()),
                    );
                    ui.label(
                        egui::RichText::new(unit)
                            .size(9.0)
                            .color(self.theme.text_tertiary()),
                    );
                });
                if let Some(snap) = self.cursor.snap
                    && let Some(layer) = self.board.layers.get(snap.hit.layer)
                    && let Some(object) = layer.objects.get(snap.hit.object)
                {
                    let kind = match snap.kind {
                        SnapKind::Vertex => self.localizer.tr("snap-vertex"),
                        SnapKind::Edge => self.localizer.tr("snap-edge"),
                    };
                    let name = if object.aperture == 0 {
                        kind
                    } else {
                        format!("D{} · {kind}", object.aperture)
                    };
                    ui.add_space(6.0);
                    ui.label(
                        egui::RichText::new(name)
                            .size(9.5)
                            .color(self.theme.accent()),
                    )
                    .on_hover_text(format!(
                        "{} · {} · {}",
                        layer.name,
                        layer_kind_name(&self.localizer, layer.kind),
                        object_kind_name(&self.localizer, object.kind)
                    ));
                }
                if let Some((position, total)) = self.pick_cycle.position()
                    && self
                        .cursor
                        .raw
                        .is_some_and(|raw| self.pick_cycle.is_same(raw, *self.camera))
                {
                    ui.add_space(6.0);
                    ui.label(
                        egui::RichText::new(format!("{position}/{total}"))
                            .size(9.5)
                            .monospace()
                            .color(self.theme.text_secondary()),
                    );
                }
            }
            None => {
                ui.label(
                    egui::RichText::new("X —   Y —")
                        .size(12.0)
                        .monospace()
                        .color(self.theme.text_tertiary()),
                );
            }
        }
    }

    /// Edit-menu entry for the Preferences window.
    fn preferences_item(&mut self, ui: &mut egui::Ui) {
        ui.separator();
        let label = format!("{}    Ctrl+,", self.localizer.tr("menu-preferences"));
        if ui.button(label).clicked() {
            self.show_preferences = true;
        }
    }

    /// The Origins menu: arm one origin, or open the datum dialog.
    fn origins_menu(&mut self, ui: &mut egui::Ui) {
        ui.menu_button(self.localizer.tr("menu-origins"), |ui| {
            if ui.button(self.localizer.tr("origin-space")).clicked() {
                self.origins_ui.pending = Some(OriginKind::Space);
            }
            if ui.button(self.localizer.tr("origin-grid")).clicked() {
                self.origins_ui.pending = Some(OriginKind::Grid);
            }
            if ui.button(self.localizer.tr("origin-film-box")).clicked() {
                self.origins_ui.pending = Some(OriginKind::FilmBox);
            }
            if ui.button(self.localizer.tr("origin-panel-array")).clicked() {
                self.origins_ui.pending = Some(OriginKind::PanelArray);
            }
            ui.separator();
            if ui.button(self.localizer.tr("origin-datum")).clicked() {
                self.origins_ui.pick = self.cursor.world;
                self.origins_ui.x_mm = 0.0;
                self.origins_ui.y_mm = 0.0;
                self.origins_ui.show = true;
            }
            if ui.button(self.localizer.tr("origin-reset")).clicked() {
                self.board.origins.reset();
                self.refresh_overlay();
            }
        });
    }

    /// Menus, project identity, process state and the mode chips.
    pub(crate) fn top_bar(&mut self, ui: &mut egui::Ui) {
        let rect = ui.max_rect();
        ui.horizontal_centered(|ui| {
            egui::MenuBar::new().ui(ui, |ui| {
                self.file_menu(ui);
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
                    ui.separator();
                    self.origins_menu(ui);
                    self.preferences_item(ui);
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
                self.view_menu(ui);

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

                if let Some(mode) = widgets::mode_chips(ui, self.theme, &self.localizer, self.mode)
                {
                    self.mode = mode;
                }

                self.dfm_badge(ui);
            });
        });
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

    /// A thin tab at the window edge that collapses or reopens a stack.
    pub(crate) fn edge_stub(
        &mut self,
        ctx: &egui::Context,
        screen: egui::Rect,
        top: f32,
        left: bool,
    ) {
        let collapsed = if left {
            self.layout.left.collapsed
        } else {
            self.layout.right.collapsed
        };
        if !collapsed {
            return;
        }
        let glyph = match (left, collapsed) {
            (true, false) | (false, true) => "<",
            _ => ">",
        };
        let hint = match (left, collapsed) {
            (true, false) => "stub-hide-left",
            (true, true) => "stub-show-left",
            (false, false) => "stub-hide-right",
            _ => "stub-show-right",
        };
        let x = if left {
            screen.min.x + 2.0
        } else {
            screen.max.x - 26.0
        };
        egui::Area::new(egui::Id::new(if left { "stub-left" } else { "stub-right" }))
            .fixed_pos(egui::pos2(x, top + 10.0))
            .order(egui::Order::Middle)
            .show(ctx, |ui| {
                let response = ui
                    .add(
                        egui::Button::new(
                            egui::RichText::new(glyph)
                                .size(10.0)
                                .color(self.theme.text_tertiary()),
                        )
                        .fill(self.theme.panel())
                        .stroke(egui::Stroke::new(1.0, self.theme.panel_stroke()))
                        .corner_radius(egui::CornerRadius::same(4))
                        .min_size(egui::vec2(14.0, 64.0)),
                    )
                    .on_hover_text(self.localizer.tr(hint));
                if response.clicked() {
                    if left {
                        self.layout.left.collapsed = !self.layout.left.collapsed;
                    } else {
                        self.layout.right.collapsed = !self.layout.right.collapsed;
                    }
                }
            });
    }

    /// View menu: toolbar placement, density, pointer profile, labels.
    /// File menu: open, recent files, save and quit.
    pub(crate) fn file_menu(&mut self, ui: &mut egui::Ui) {
        ui.menu_button(self.localizer.tr("menu-file"), |ui| {
            if ui
                .button(format!(
                    "{}    Ctrl+N",
                    self.localizer.tr("action-new-project")
                ))
                .clicked()
            {
                self.new_project();
                ui.close();
            }
            if ui
                .button(format!("{}    Ctrl+O", self.localizer.tr("action-open")))
                .clicked()
            {
                self.start_dialog(FileDialog::Open);
                ui.close();
            }
            let recent = self.layout.recent.clone();
            ui.menu_button(self.localizer.tr("open-recent"), |ui| {
                if recent.is_empty() {
                    ui.weak(self.localizer.tr("open-empty"));
                }
                for entry in recent.iter().take(5) {
                    if ui.button(entry).clicked() {
                        self.open_board(std::path::PathBuf::from(entry));
                        ui.close();
                    }
                }
            });
            ui.separator();
            if ui
                .button(format!("{}    Ctrl+S", self.localizer.tr("action-save")))
                .clicked()
            {
                self.save_project();
                ui.close();
            }
            if ui
                .button(format!(
                    "{}    Shift+Ctrl+S",
                    self.localizer.tr("action-save-as")
                ))
                .clicked()
            {
                self.start_dialog(FileDialog::Save);
                ui.close();
            }
            ui.separator();
            if ui
                .button(format!("{}    Ctrl+I", self.localizer.tr("action-import")))
                .clicked()
            {
                self.start_dialog(FileDialog::Import);
                ui.close();
            }
            ui.menu_button(self.localizer.tr("action-export"), |ui| {
                for format in [
                    "Gerber X2",
                    "ODB++",
                    "IPC-2581",
                    "PADS ASCII",
                    "NC Drill",
                    "NC Mill",
                    "DXF",
                ] {
                    ui.add_enabled(false, egui::Button::new(format))
                        .on_disabled_hover_text(self.localizer.tr("status-planned"));
                }
            });
            let print = ui
                .add_enabled(
                    false,
                    egui::Button::new(format!("{}    Ctrl+P", self.localizer.tr("action-print"))),
                )
                .on_disabled_hover_text(self.localizer.tr("status-planned"));
            let _ = print;
            ui.separator();
            if ui.button(self.localizer.tr("action-quit")).clicked() {
                ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
            }
        });
    }

    pub(crate) fn view_menu(&mut self, ui: &mut egui::Ui) {
        ui.menu_button(self.localizer.tr("menu-view"), |ui| {
            for (width, key) in [
                (ToolbarWidth::Full, "toolbar-full"),
                (ToolbarWidth::Left, "toolbar-left"),
                (ToolbarWidth::Centered, "toolbar-centred"),
            ] {
                if ui
                    .selectable_label(self.layout.toolbar_width == width, self.localizer.tr(key))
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
            ui.checkbox(&mut self.layout.show_hud, self.localizer.tr("camera-hud"));
            ui.checkbox(&mut self.layout.vsync, self.localizer.tr("view-vsync"))
                .on_hover_text(self.localizer.tr("view-vsync-hint"));
            ui.separator();
            ui.label(self.localizer.tr("zoom-anchor"));
            for (anchor, key) in [
                (crate::layout::ZoomAnchor::Cursor, "zoom-anchor-cursor"),
                (crate::layout::ZoomAnchor::Centre, "zoom-anchor-centre"),
                (crate::layout::ZoomAnchor::Origin, "zoom-anchor-origin"),
            ] {
                if ui
                    .selectable_label(self.layout.zoom_anchor == anchor, self.localizer.tr(key))
                    .clicked()
                {
                    self.layout.zoom_anchor = anchor;
                }
            }
            ui.separator();
            ui.label(self.localizer.tr("input-profile"));
            for (profile, key) in [
                (InputProfile::Mouse, "input-mouse"),
                (InputProfile::Touchpad, "input-touchpad"),
            ] {
                if ui
                    .selectable_label(self.layout.input == profile, self.localizer.tr(key))
                    .clicked()
                {
                    self.layout.input = profile;
                }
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
            Tool::Collect => self.collect_library(),
            Tool::NewAperture => self.show_aperture_editor = true,
            Tool::NewFootprint => self.show_footprint_editor = true,
            Tool::AddSample => self.add_sample_footprint(),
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
        let Some(layer) = self.target_layer() else {
            return;
        };
        let before = self.snapshot_layer(layer);
        let changed = if self.mode == Mode::Aperture {
            etcharion_ops::apply_aperture(&mut self.board, layer, &id).is_ok()
        } else {
            let centre = self
                .board
                .bounds()
                .map_or(Point::ORIGIN, |bounds| bounds.centre());
            etcharion_ops::place_footprint(&mut self.board, layer, &id, centre).is_ok()
        };
        if changed {
            self.record_layer("place", before);
            self.rebuild();
        }
    }

    /// Fills the library from the apertures already on the board.
    pub(crate) fn collect_library(&mut self) {
        let before = self.board.library.clone();
        let added = etcharion_ops::collect_apertures(&mut self.board);
        self.record_library("collect apertures", before);
        self.saved = Some(format!("+{added}"));
    }

    /// Adds the sample 0603 footprint to the library.
    pub(crate) fn add_sample_footprint(&mut self) {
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
        let id = self.add_footprint_item("0603", &pads);
        self.library_selection = Some(id);
        self.component_selection = None;
    }

    /// Stores an aperture in the library and returns its id.
    pub(crate) fn add_aperture_item(
        &mut self,
        name: &str,
        shape: &etcharion_model::ApertureShape,
    ) -> String {
        let before = self.board.library.clone();
        let id = etcharion_ops::add_aperture(&mut self.board.library, name, shape);
        self.record_library("new aperture", before);
        id
    }

    /// Stores a footprint in the library and returns its id.
    pub(crate) fn add_footprint_item(
        &mut self,
        name: &str,
        pads: &[etcharion_ops::FootprintPad],
    ) -> String {
        let before = self.board.library.clone();
        let id = etcharion_ops::add_footprint(&mut self.board.library, name, pads);
        self.record_library("new footprint", before);
        id
    }

    /// Compensates copper for etch and film shrink, keeping the layers for undo.
    pub(crate) fn film_compensate(&mut self, offset_nm: i64, scale: f64) {
        let touches: Vec<(usize, Option<Layer>)> = self
            .board
            .layers
            .iter()
            .enumerate()
            .filter(|(_, layer)| layer.kind == LayerKind::Copper)
            .map(|(index, layer)| (index, Some(layer.clone())))
            .collect();
        match etcharion_ops::compensate(&mut self.board, offset_nm, scale) {
            Ok(summary) => {
                self.record_layers("film", touches);
                self.film = Some(summary);
                self.rebuild();
            }
            Err(error) => self.saved = Some(format!("film: {error}")),
        }
    }

    /// Layers appended by a command, recorded so undo removes them again.
    fn record_new_layers(&mut self, label: &str, before_len: usize) {
        let edits = (before_len..self.board.layers.len())
            .map(|index| etcharion_ops::LayerEdit {
                index,
                before: None,
                after: self.board.layers.get(index).cloned(),
            })
            .collect::<Vec<_>>();
        if !edits.is_empty() {
            self.history
                .push(etcharion_ops::Commit::layers(label, edits));
        }
    }

    fn snapshot_layer(&self, index: usize) -> (usize, Option<Layer>) {
        (index, self.board.layers.get(index).cloned())
    }

    fn record_layer(&mut self, label: &str, before: (usize, Option<Layer>)) {
        self.record_layers(label, vec![before]);
    }

    fn record_layers(&mut self, label: &str, before: Vec<(usize, Option<Layer>)>) {
        let edits = before
            .into_iter()
            .map(|(index, old)| etcharion_ops::LayerEdit {
                index,
                before: old,
                after: self.board.layers.get(index).cloned(),
            })
            .collect::<Vec<_>>();
        self.history
            .push(etcharion_ops::Commit::layers(label, edits));
    }

    fn record_library(&mut self, label: &str, before: etcharion_model::Library) {
        self.history.push(etcharion_ops::Commit::library(
            label,
            before,
            self.board.library.clone(),
        ));
    }

    pub(crate) fn build_panel(&mut self) {
        let before = self.board.to_board();
        match etcharion_ops::panelize(&self.board, &self.panel_spec) {
            Ok((board, summary)) => {
                self.history.push(etcharion_ops::Commit::panel(
                    "panel",
                    before,
                    self.panel_spec.clone(),
                ));
                self.board = crate::shared::SharedBoard::new(board);
                self.panel_summary = Some(summary);
                self.selection = None;
                self.multi_selection.clear();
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
        let before_len = self.board.layers.len();
        match etcharion_ops::generate_paste(&mut self.board, expansion, thickness) {
            Ok(summary) => {
                self.record_new_layers("paste", before_len);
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
