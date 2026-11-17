//! The stackup window and its rebuild action.

use crate::*;

impl Shell {
    /// Draws and edits the physical stackup, with an isometric preview.
    ///
    /// The preview is a diagram, not a render: the board outline is projected
    /// once and each row is a parallelogram at its own height. Editing sits
    /// above it, so a thickness change is visible in the same window.
    pub(crate) fn stackup_window(&mut self, ctx: &egui::Context) {
        let mut open = self.menus.show_stackup;
        let window = floating_window(
            self.layout.windows.get("stackup").copied(),
            "stackup",
            self.localizer.tr("action-stackup"),
            [600.0, 640.0],
        );
        let shown = window.open(&mut open).show(ctx, |ui| {
            self.stackup_header(ui);
            ui.separator();
            self.stackup_rows(ui);
            self.stackup_actions(ui);
            self.stackup_issues(ui);
            ui.separator();
            self.stackup_preview(ui);
        });
        if let Some(rect) = window_rect(&shown)
            && self.layout.windows.get("stackup") != Some(&rect)
        {
            self.layout.windows.insert("stackup".to_owned(), rect);
        }
        self.menus.show_stackup = open;
    }

    /// Total thickness, copper count and the rebuild button.
    fn stackup_header(&mut self, ui: &mut egui::Ui) {
        let total = self.board.stackup.total_thickness().to_mm();
        ui.horizontal(|ui| {
            ui.strong(format!("{total:.3} mm"));
            ui.weak(format!(
                "{} {}",
                self.board.stackup.copper_count(),
                self.localizer.tr("stackup-copper")
            ));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                self.stackup_rebuild(ui);
            });
        });
    }

    /// One editable row per stackup layer.
    fn stackup_rows(&mut self, ui: &mut egui::Ui) {
        // Linked copper layers, captured before the rows borrow the
        // stackup mutably.
        let copper = self
            .board
            .layers
            .iter()
            .enumerate()
            .filter(|(_, layer)| layer.kind() == LayerKind::Copper)
            .map(|(index, layer)| (index, layer.name.clone()))
            .collect::<Vec<_>>();

        let mut remove = None;
        egui::ScrollArea::vertical()
            .id_salt("stackup-scroll")
            .max_height(220.0)
            .show(ui, |ui| {
                egui::Grid::new("stackup-edit")
                    .num_columns(5)
                    .striped(true)
                    .spacing([8.0, 4.0])
                    .show(ui, |ui| {
                        ui.label(egui::RichText::new(self.localizer.tr("stackup-kind")).size(9.5));
                        ui.label(egui::RichText::new(self.localizer.tr("stackup-name")).size(9.5));
                        ui.label(
                            egui::RichText::new(self.localizer.tr("stackup-thickness")).size(9.5),
                        );
                        ui.label(
                            egui::RichText::new(self.localizer.tr("stackup-material")).size(9.5),
                        );
                        ui.label("");
                        ui.end_row();

                        for (index, row) in self.board.stackup.layers.iter_mut().enumerate() {
                            let copper_row = row.kind == etcharion_model::StackupKind::Copper;
                            ui.label(if copper_row { "Cu" } else { "FR-4" });

                            if copper_row {
                                let selected = row
                                    .layer_index
                                    .and_then(|layer| copper.iter().find(|(i, _)| *i == layer))
                                    .map_or("—".to_owned(), |(_, name)| name.clone());
                                egui::ComboBox::from_id_salt(("stackup-layer", index))
                                    .selected_text(egui::RichText::new(selected).size(10.5))
                                    .width(118.0)
                                    .show_ui(ui, |ui| {
                                        for (layer_index, name) in &copper {
                                            ui.selectable_value(
                                                &mut row.layer_index,
                                                Some(*layer_index),
                                                name,
                                            );
                                        }
                                    });
                            } else {
                                ui.add(
                                    egui::TextEdit::singleline(&mut row.name).desired_width(118.0),
                                );
                            }

                            let mut mm = Nm::new(row.thickness_nm).to_mm();
                            if ui
                                .add(
                                    egui::DragValue::new(&mut mm)
                                        .speed(0.005)
                                        .range(0.01..=10.0)
                                        .suffix(" mm"),
                                )
                                .changed()
                            {
                                row.thickness_nm = Nm::from_mm(mm).get();
                            }

                            ui.add(
                                egui::TextEdit::singleline(&mut row.material).desired_width(84.0),
                            );
                            if ui.small_button(fonts::ICON_MINUS).clicked() {
                                remove = Some(index);
                            }
                            ui.end_row();
                        }
                    });
            });
        if let Some(index) = remove {
            self.board.stackup.layers.remove(index);
        }
    }

    /// Add copper or dielectric rows.
    fn stackup_actions(&mut self, ui: &mut egui::Ui) {
        let copper = self
            .board
            .layers
            .iter()
            .enumerate()
            .filter(|(_, layer)| layer.kind() == LayerKind::Copper)
            .map(|(index, layer)| (index, layer.name.clone()))
            .collect::<Vec<_>>();
        ui.horizontal(|ui| {
            if ui.button(self.localizer.tr("action-add-copper")).clicked() {
                let used = self
                    .board
                    .stackup
                    .layers
                    .iter()
                    .filter_map(|row| row.layer_index)
                    .collect::<Vec<_>>();
                if let Some((index, name)) = copper.iter().find(|(index, _)| !used.contains(index))
                {
                    self.board.stackup.layers.push(StackupLayer::copper(
                        name.clone(),
                        *index,
                        35_000,
                    ));
                }
            }
            if ui
                .button(self.localizer.tr("action-add-dielectric"))
                .clicked()
            {
                let count = self.board.stackup.layers.len() + 1;
                self.board.stackup.layers.push(StackupLayer::dielectric(
                    format!("Prepreg {count}"),
                    200_000,
                    "FR-4",
                ));
            }
        });
    }

    /// Validation messages.
    fn stackup_issues(&mut self, ui: &mut egui::Ui) {
        let issues = self.board.stackup.validate(&self.board);
        if issues.is_empty() {
            ui.colored_label(
                egui::Color32::from_rgb(0x48, 0xd5, 0x97),
                self.localizer.tr("stackup-clean"),
            );
        } else {
            for issue in &issues {
                let text = match issue {
                    etcharion_model::StackupIssue::Thickness { name } => {
                        format!("{}: {name}", self.localizer.tr("stackup-issue-thickness"))
                    }
                    etcharion_model::StackupIssue::Link { name } => {
                        format!("{}: {name}", self.localizer.tr("stackup-issue-link"))
                    }
                    etcharion_model::StackupIssue::Duplicate { layer_index } => format!(
                        "{}: {}",
                        self.localizer.tr("stackup-issue-duplicate"),
                        layer_index
                    ),
                    etcharion_model::StackupIssue::DielectricLink { name } => {
                        format!("{}: {name}", self.localizer.tr("stackup-issue-dielectric"))
                    }
                };
                ui.colored_label(egui::Color32::from_rgb(0xf6, 0xc4, 0x53), text);
            }
        }
    }

    /// The isometric diagram.
    fn stackup_preview(&mut self, ui: &mut egui::Ui) {
        ui.label(
            egui::RichText::new(self.localizer.tr("stackup-preview"))
                .size(9.5)
                .color(egui::Color32::from_gray(140)),
        );
        ui.separator();

        let bounds = self.frame.bounds;
        let width = (bounds[2] - bounds[0]).max(0.1) as f64;
        let height = (bounds[3] - bounds[1]).max(0.1) as f64;
        let total = Nm::new(self.board.stackup.total_thickness().get().max(1)).to_mm();
        // The side wall is exaggerated, otherwise a 1.6 mm board on a
        // 200 mm panel is a line.
        let vertical = (height * 0.6).max(total * 12.0);

        let (rect, _) = ui.allocate_exact_size(
            egui::vec2(ui.available_width(), 240.0),
            egui::Sense::hover(),
        );
        let painter = ui.painter_at(rect);
        let scale = (rect.width() as f64 * 0.55 / (width + height * 0.5))
            .min(rect.height() as f64 * 0.7 / (height * 0.9 + vertical));

        let project = |x: f64, y: f64, z: f64| -> egui::Pos2 {
            let sx = (x + y * 0.5) * scale;
            let sy = (y * 0.45 - z) * scale;
            egui::pos2(
                rect.center().x + sx as f32 - (width * 0.75 * scale) as f32,
                rect.center().y + sy as f32 + (vertical * 0.45 * scale) as f32,
            )
        };

        let mut elevation = 0.0;
        for row in &self.board.stackup.layers {
            let thickness = Nm::new(row.thickness_nm.max(0)).to_mm();
            let bottom = elevation;
            let top = elevation + thickness.max(total * 0.02) * 12.0;
            let colour = match row.kind {
                etcharion_model::StackupKind::Copper => {
                    let layer = row
                        .layer_index
                        .and_then(|index| self.board.layers.get(index));
                    match layer {
                        Some(layer) => {
                            let [r, g, b, _] = layer_colour(layer.kind(), layer.side);
                            egui::Color32::from_rgb(
                                (r * 255.0) as u8,
                                (g * 255.0) as u8,
                                (b * 255.0) as u8,
                            )
                        }
                        None => egui::Color32::from_rgb(200, 140, 40),
                    }
                }
                etcharion_model::StackupKind::Dielectric => egui::Color32::from_rgb(70, 74, 82),
            };

            let corners = [
                project(0.0, 0.0, top),
                project(width, 0.0, top),
                project(width, height, top),
                project(0.0, height, top),
            ];
            let lower = [
                project(0.0, 0.0, bottom),
                project(width, 0.0, bottom),
                project(width, height, bottom),
                project(0.0, height, bottom),
            ];
            painter.add(egui::Shape::convex_polygon(
                corners.to_vec(),
                colour,
                egui::Stroke::new(0.6, egui::Color32::from_black_alpha(120)),
            ));
            // Front edge, so rows read as slabs.
            painter.add(egui::Shape::convex_polygon(
                vec![lower[1], corners[1], corners[2], lower[2]],
                colour.gamma_multiply(0.75),
                egui::Stroke::NONE,
            ));
            elevation = top;
        }

        painter.text(
            rect.left_bottom() + egui::vec2(8.0, -8.0),
            egui::Align2::LEFT_BOTTOM,
            format!("{total:.3} mm"),
            egui::FontId::monospace(12.0),
            egui::Color32::LIGHT_GRAY,
        );
    }

    /// Rebuilds the stackup from the copper layers.
    fn stackup_rebuild(&mut self, ui: &mut egui::Ui) {
        if ui.button(self.localizer.tr("action-rebuild")).clicked() {
            self.board.stackup = etcharion_model::Stackup::auto_build(&self.board);
        }
    }
}
