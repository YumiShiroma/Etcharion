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

                let button = super::menus::menu_button(
                    &self.icons,
                    self.theme,
                    Icon::Help,
                    self.localizer.tr("menu-help"),
                );
                let _ = egui::containers::menu::MenuButton::from_button(button).ui(ui, |ui| {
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
        if ui
            .add(
                egui::Button::new(
                    egui::RichText::new(label)
                        .size(9.5)
                        .monospace()
                        .color(self.theme.warn()),
                )
                .fill(egui::Color32::from_rgba_unmultiplied(0xf6, 0xc4, 0x53, 20))
                .stroke(egui::Stroke::new(
                    1.0,
                    egui::Color32::from_rgba_unmultiplied(0xf6, 0xc4, 0x53, 86),
                ))
                .corner_radius(4)
                .min_size(egui::vec2(0.0, 22.0)),
            )
            .on_hover_text(self.localizer.tr("panel-source-edit"))
            .clicked()
        {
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
            self.set_mode(Mode::Dfm);
            if self.dfm.is_none() {
                self.run_dfm();
                self.show_dfm = false;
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

    /// The three placement tools of the specification.
    fn add_menu(&mut self, ui: &mut egui::Ui) {
        if ui
            .add_enabled(
                placement::available(self.mode),
                egui::Button::new(self.localizer.tr("action-add-flash")),
            )
            .on_hover_text(self.localizer.tr("flash-hint"))
            .clicked()
        {
            self.arm_flash_place();
        }
        if ui
            .add_enabled(
                placement::available(self.mode),
                egui::Button::new(self.localizer.tr("action-add-text")),
            )
            .on_hover_text(self.localizer.tr("text-hint"))
            .clicked()
        {
            self.arm_text_tool();
        }
        // The dropdown the specification asks for: basic or contour.
        ui.add_enabled_ui(placement::available(self.mode), |ui| {
            ui.menu_button(self.localizer.tr("action-add-polygon"), |ui| {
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
            })
            .response
            .on_hover_text(self.localizer.tr("polygon-hint"));
        });
    }

    /// The Tools menu: the tools, the tables and the reports.
    /// The hand-drawing tools: a flash, a trace, and the two edits that work on
    /// a whole selection.
    fn draw_menu(&mut self, ui: &mut egui::Ui) {
        // Both tools are enabled without a selection: the tool comes first,
        // the objects second. With nothing picked they arm themselves and wait
        // for a right-button confirmation.
        if ui
            .button(self.localizer.tr("action-draw-flash"))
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
                egui::Button::new(self.localizer.tr("action-draw-trace")),
            )
            .on_hover_text(self.localizer.tr("tool-hint-draw-trace"))
            .clicked()
        {
            self.run_tool(Tool::DrawTrace);
        }
        if ui
            .button(self.localizer.tr("action-oversize"))
            .on_hover_text(self.localizer.tr("hint-tool-pick"))
            .clicked()
        {
            self.ui.oversize.open = true;
        }
        if ui
            .button(self.localizer.tr("action-align"))
            .on_hover_text(self.localizer.tr("hint-tool-pick"))
            .clicked()
        {
            self.open_align();
        }
    }

    fn tools_menu(&mut self, ui: &mut egui::Ui) {
        let button = super::menus::menu_button(
            &self.icons,
            self.theme,
            Icon::Tools,
            self.localizer.tr("menu-tools"),
        );
        let _ = egui::containers::menu::MenuButton::from_button(button).ui(ui, |ui| {
            // The paper spec's list, in its order. The tools that are not
            // built yet stay visible but disabled, with the reason on hover, so
            // the menu never silently lacks an entry.
            if ui
                .add_enabled(
                    windows::measure_available(self.mode),
                    egui::Button::new(self.localizer.tr("panel-measure")),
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
            if ui
                .button(self.localizer.tr("action-quick-part"))
                .on_hover_text(self.localizer.tr("quick-hint"))
                .clicked()
            {
                if self.selection_count() == 0 {
                    self.arm_pending(Pending::QuickPart);
                } else {
                    self.begin_quick_part();
                }
            }
            if ui.button(self.localizer.tr("action-reports")).clicked() {
                self.open_reports();
            }
            ui.separator();
            if ui.button(self.localizer.tr("action-tables")).clicked() {
                self.show_tables = true;
            }
            if ui
                .button(self.localizer.tr("action-new-aperture"))
                .clicked()
            {
                self.run_tool(Tool::NewAperture);
            }
            if ui
                .button(self.localizer.tr("action-aperture-library"))
                .clicked()
            {
                self.aperture_state.manager_open = true;
            }
            if ui
                .button(self.localizer.tr("action-recognise"))
                .on_hover_text(self.localizer.tr("recognise-hint"))
                .clicked()
            {
                self.ui.recognition.open = true;
            }
            if ui.button(self.localizer.tr("action-collect")).clicked() {
                self.run_tool(Tool::Collect);
            }
            ui.separator();
            if ui
                .button(self.localizer.tr("action-new-footprint"))
                .clicked()
            {
                self.run_tool(Tool::NewFootprint);
            }
            if ui.button(self.localizer.tr("action-add-sample")).clicked() {
                self.run_tool(Tool::AddSample);
            }
            if ui.button(self.localizer.tr("action-parts")).clicked() {
                self.ui.parts_open = true;
            }
            ui.separator();
            if ui.button(self.localizer.tr("action-dfm")).clicked() {
                self.run_dfm();
            }
            if ui.button(self.localizer.tr("panel-film")).clicked() {
                self.show_film = true;
            }
        });
    }
}
