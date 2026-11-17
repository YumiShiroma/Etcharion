//! The top bar: project identity, process state, mode chips and edge stubs.

use crate::icons::Icon;
use crate::*;

impl Shell {
    /// Menus, project identity, process state and the mode chips.
    pub(crate) fn top_bar(&mut self, ui: &mut egui::Ui) {
        let rect = ui.max_rect();
        ui.horizontal_centered(|ui| {
            egui::MenuBar::new().ui(ui, |ui| {
                self.file_menu(ui);
                self.edit_menu(ui);
                self.tools_menu(ui);
                self.view_menu(ui);

                ui.menu_button(self.localizer.tr("menu-help"), |ui| {
                    if self
                        .menu_item(ui, Some(Icon::Help), self.localizer.tr("action-help"), None)
                        .clicked()
                    {
                        self.menus.show_help = true;
                    }
                    if self
                        .menu_item(
                            ui,
                            Some(Icon::About),
                            self.localizer.tr("action-about"),
                            None,
                        )
                        .clicked()
                    {
                        self.menus.show_about = true;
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
                if let Some(mode) = widgets::mode_chips(ui, self.theme, &self.localizer, self.mode)
                {
                    self.set_mode(mode);
                }

                self.panel_badge(ui);
                self.dfm_badge(ui);
            });
        });
    }

    /// The panel chip: the derived document says so, and clicking leaves it.
    pub(crate) fn panel_badge(&mut self, ui: &mut egui::Ui) {
        if self.ui.documents.active != crate::documents::DocumentId::Panel {
            return;
        }
        let label = self.localizer.tr("panel-read-only");
        // The chip's tooltip says the same thing every frame; format it once
        // and hand it to the response rather than rebuilding it in the row.
        let hint = self.localizer.tr("panel-source-edit");
        let response = crate::widgets::bordered_button(
            ui,
            egui::Button::new(
                egui::RichText::new(label)
                    .size(9.5)
                    .monospace()
                    .color(self.theme.warn()),
            )
            .fill(egui::Color32::from_rgba_unmultiplied(0xf6, 0xc4, 0x53, 20))
            .min_size(egui::vec2(0.0, 22.0)),
            egui::Stroke::new(
                1.0,
                egui::Color32::from_rgba_unmultiplied(0xf6, 0xc4, 0x53, 86),
            ),
            4,
        );
        if response.on_hover_text(hint).clicked() {
            self.switch_document(crate::documents::DocumentId::Source);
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

        let response = crate::widgets::bordered_button(
            ui,
            egui::Button::new(
                egui::RichText::new(label)
                    .size(9.5)
                    .monospace()
                    .color(colour),
            )
            .fill(fill)
            .min_size(egui::vec2(0.0, 22.0)),
            egui::Stroke::new(1.0, line),
            4,
        );
        if response.clicked() {
            self.set_mode(Mode::Dfm);
            if self.dfm.is_none() {
                self.run_dfm();
                self.menus.show_dfm = false;
            }
        }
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
                let response = crate::widgets::bordered_button(
                    ui,
                    egui::Button::new(
                        egui::RichText::new(glyph)
                            .size(10.0)
                            .color(self.theme.text_tertiary()),
                    )
                    .fill(self.theme.panel())
                    .min_size(egui::vec2(14.0, 64.0)),
                    egui::Stroke::new(1.0, self.theme.panel_stroke()),
                    4,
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

    /// The three placement tools of the specification.
    fn add_menu(&mut self, ui: &mut egui::Ui) {
        if ui
            .add_enabled(
                placement::available(self.mode),
                self.menu_button(
                    Some(Icon::Flash),
                    self.localizer.tr("action-add-flash"),
                    None,
                ),
            )
            .on_hover_text(self.localizer.tr("flash-hint"))
            .clicked()
        {
            self.arm_flash_place();
        }
        if ui
            .add_enabled(
                placement::available(self.mode),
                self.menu_button(Some(Icon::Text), self.localizer.tr("action-add-text"), None),
            )
            .on_hover_text(self.localizer.tr("text-hint"))
            .clicked()
        {
            self.arm_text_tool();
        }
        // The dropdown the specification asks for: basic or contour.
        ui.add_enabled_ui(placement::available(self.mode), |ui| {
            let button = self.menu_sub(
                Some(Icon::Polygon),
                self.localizer.tr("action-add-polygon"),
                None,
            );
            let (response, _) =
                egui::containers::menu::SubMenuButton::from_button(button).ui(ui, |ui| {
                    // The width is chosen before drawing: the contour frame
                    // needs it, and the menu is where the tool is chosen.
                    ui.horizontal(|ui| {
                        ui.label(self.localizer.tr("polygon-width"));
                        ui.add(
                            egui::DragValue::new(&mut self.ui.polygon.width_mm)
                                .speed(0.01)
                                .range(0.05..=5.0)
                                .max_decimals(3)
                                .suffix(" mm"),
                        );
                    });
                    ui.separator();
                    for mode in [
                        crate::polygon::PolygonMode::Basic,
                        crate::polygon::PolygonMode::Contour,
                    ] {
                        if ui.button(self.localizer.tr(mode.key())).clicked() {
                            self.arm_polygon(mode);
                            ui.close();
                        }
                    }
                });
            response.on_hover_text(self.localizer.tr("polygon-hint"));
        });
    }

    /// The hand-drawing tools: a flash, a trace, and the two edits that work on
    /// a whole selection.
    fn draw_menu(&mut self, ui: &mut egui::Ui) {
        // Both tools are enabled without a selection: the tool comes first,
        // the objects second. With nothing picked they arm themselves and wait
        // for a right-button confirmation.
        if self
            .menu_item(
                ui,
                Some(Icon::Flash),
                self.localizer.tr("action-draw-flash"),
                None,
            )
            .on_hover_text(self.localizer.tr("hint-tool-pick"))
            .clicked()
        {
            if self.selection_count() == 0 {
                self.arm_pending(Pending::DrawFlash);
            } else {
                self.draw_selection_to_flash();
            }
        }
        // The one tool that draws copper by hand. Its toolbar lives in the DFM
        // mode, so the menu is where it is reachable from every stage of CAM.
        // Stencil shows four layers and hides the copper the trace would land
        // on, so the entry stays visible there and does nothing.
        if ui
            .add_enabled(
                self.mode != Mode::Stencil,
                self.menu_button(
                    Some(Icon::Trace),
                    self.localizer.tr("action-draw-trace"),
                    None,
                ),
            )
            .on_hover_text(self.localizer.tr("tool-hint-draw-trace"))
            .clicked()
        {
            self.run_tool(Tool::DrawTrace);
        }
        if self
            .menu_item(
                ui,
                Some(Icon::Oversize),
                self.localizer.tr("action-oversize"),
                None,
            )
            .on_hover_text(self.localizer.tr("hint-tool-pick"))
            .clicked()
        {
            self.ui.oversize.open = true;
        }
        if self
            .menu_item(
                ui,
                Some(Icon::Align),
                self.localizer.tr("action-align"),
                None,
            )
            .on_hover_text(self.localizer.tr("hint-tool-pick"))
            .clicked()
        {
            self.open_align();
        }
    }

    /// The five preparation stages, for a ribbon that no longer carries them.
    ///
    /// The stage a board is at is part of the CAM workflow - import, checks,
    /// etch, panel, output - so it keeps a place even without a chip row.
    fn stages_menu(&mut self, ui: &mut egui::Ui) {
        let button = self.menu_sub(Some(Icon::Layers), self.localizer.tr("menu-stages"), None);
        let _ = egui::containers::menu::SubMenuButton::from_button(button).ui(ui, |ui| {
            for (index, (key, mode)) in widgets::STAGES.iter().enumerate() {
                let state = self.stage_state(index);
                let label = format!("{:02}  {}  {}", index + 1, self.localizer.tr(key), state);
                if self
                    .menu_item(ui, Some(stage_icon(index)), label, None)
                    .clicked()
                {
                    self.menus.cam_stage = index;
                    self.set_mode(*mode);
                    // Etch has no tools of its own: the step is the film
                    // compensation, so opening it is what the row is for.
                    if index == 2 {
                        self.menus.show_film = true;
                    }
                    ui.close();
                }
            }
        });
    }

    fn tools_menu(&mut self, ui: &mut egui::Ui) {
        ui.menu_button(self.localizer.tr("menu-tools"), |ui| {
            self.tools_menu_body(ui)
        });
    }

    /// The Tools menu's creation group: apertures, recognition, collection.
    fn tools_menu_create(&mut self, ui: &mut egui::Ui) {
        if self
            .menu_item(
                ui,
                Some(Icon::Aperture),
                self.localizer.tr("action-new-aperture"),
                None,
            )
            .clicked()
        {
            self.run_tool(Tool::NewAperture);
        }
        if self
            .menu_item(
                ui,
                Some(Icon::Library),
                self.localizer.tr("action-aperture-library"),
                None,
            )
            .clicked()
        {
            self.editors.aperture_state.manager_open = true;
        }
        if self
            .menu_item(
                ui,
                Some(Icon::Find),
                self.localizer.tr("action-recognise"),
                None,
            )
            .on_hover_text(self.localizer.tr("recognise-hint"))
            .clicked()
        {
            self.ui.recognition.open = true;
        }
        if self
            .menu_item(
                ui,
                Some(Icon::Collect),
                self.localizer.tr("action-collect"),
                None,
            )
            .clicked()
        {
            self.run_tool(Tool::Collect);
        }
    }

    /// The Tools menu's items: measure, the drawing tools, the tables and the
    /// reports.
    fn tools_menu_body(&mut self, ui: &mut egui::Ui) {
        {
            self.stages_menu(ui);
            ui.separator();
            // The paper spec's list, in its order. The tools that are not
            // built yet stay visible but disabled, with the reason on hover, so
            // the menu never silently lacks an entry.
            if ui
                .add_enabled(
                    windows::measure_available(self.mode),
                    self.menu_button(Some(Icon::Ruler), self.localizer.tr("panel-measure"), None),
                )
                .clicked()
            {
                self.tool_mode = if self.tool_mode == ToolMode::Measure {
                    ToolMode::Select
                } else {
                    ToolMode::Measure
                };
            }
            self.add_menu(ui);
            ui.separator();
            self.draw_menu(ui);
            ui.separator();
            if self
                .menu_item(
                    ui,
                    Some(Icon::Part),
                    self.localizer.tr("action-quick-part"),
                    None,
                )
                .on_hover_text(self.localizer.tr("quick-hint"))
                .clicked()
            {
                if self.selection_count() == 0 {
                    self.arm_pending(Pending::QuickPart);
                } else {
                    self.begin_quick_part();
                }
            }
            if self
                .menu_item(
                    ui,
                    Some(Icon::Report),
                    self.localizer.tr("action-reports"),
                    None,
                )
                .clicked()
            {
                self.open_reports();
            }
            ui.separator();
            if self
                .menu_item(
                    ui,
                    Some(Icon::Table),
                    self.localizer.tr("action-tables"),
                    None,
                )
                .clicked()
            {
                self.menus.show_tables = true;
            }
            self.tools_menu_create(ui);
            ui.separator();
            if self
                .menu_item(
                    ui,
                    Some(Icon::Footprint),
                    self.localizer.tr("action-new-footprint"),
                    None,
                )
                .clicked()
            {
                self.run_tool(Tool::NewFootprint);
            }
            if self
                .menu_item(
                    ui,
                    Some(Icon::Plus),
                    self.localizer.tr("action-add-sample"),
                    None,
                )
                .clicked()
            {
                self.run_tool(Tool::AddSample);
            }
            if self
                .menu_item(
                    ui,
                    Some(Icon::Parts),
                    self.localizer.tr("action-parts"),
                    None,
                )
                .clicked()
            {
                self.ui.parts_open = true;
            }
            ui.separator();
            if self
                .menu_item(ui, Some(Icon::Run), self.localizer.tr("action-dfm"), None)
                .clicked()
            {
                self.run_dfm();
            }
            if self
                .menu_item(ui, Some(Icon::Film), self.localizer.tr("panel-film"), None)
                .clicked()
            {
                self.menus.show_film = true;
            }
        }
    }
}

/// The icon a stage is known by, the same one its ribbon chip carried.
fn stage_icon(index: usize) -> Icon {
    match index {
        0 => Icon::Import,
        1 => Icon::Run,
        2 => Icon::Film,
        3 => Icon::Workspaces,
        _ => Icon::Export,
    }
}
