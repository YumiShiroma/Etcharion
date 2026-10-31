//! Floating windows: palette, help, workspaces and editors.

use super::*;

impl Shell {
    /// The command palette: type, filter, run.
    pub(crate) fn command_palette(&mut self, ctx: &egui::Context) {
        if !self.palette_open {
            return;
        }

        let query = self.palette_query.trim().to_lowercase();
        let entries = self
            .palette_entries()
            .into_iter()
            .filter(|(label, hint, _)| {
                query.is_empty()
                    || label.to_lowercase().contains(&query)
                    || hint.to_lowercase().contains(&query)
            })
            .collect::<Vec<_>>();

        if ctx.input(|input| input.key_pressed(egui::Key::ArrowDown)) {
            self.palette_selection =
                (self.palette_selection + 1).min(entries.len().saturating_sub(1));
        }
        if ctx.input(|input| input.key_pressed(egui::Key::ArrowUp)) {
            self.palette_selection = self.palette_selection.saturating_sub(1);
        }
        self.palette_selection = self.palette_selection.min(entries.len().saturating_sub(1));

        let mut chosen = None;
        let mut close = false;

        egui::Area::new(egui::Id::new("palette"))
            .order(egui::Order::Foreground)
            .anchor(egui::Align2::CENTER_TOP, egui::vec2(0.0, 96.0))
            .show(ctx, |ui| {
                egui::Frame::popup(ui.style())
                    .fill(egui::Color32::from_rgb(17, 23, 31))
                    .stroke(egui::Stroke::new(1.0, egui::Color32::from_rgb(45, 53, 65)))
                    .corner_radius(egui::CornerRadius::same(8))
                    .inner_margin(egui::Margin::same(10))
                    .show(ui, |ui| {
                        ui.set_width(520.0);

                        let response = ui.add_sized(
                            [520.0, 26.0],
                            egui::TextEdit::singleline(&mut self.palette_query)
                                .hint_text(self.localizer.tr("palette-hint")),
                        );
                        if self.palette_focus {
                            response.request_focus();
                            self.palette_focus = false;
                        }
                        if response.changed() {
                            self.palette_selection = 0;
                        }

                        ui.add_space(6.0);
                        egui::ScrollArea::vertical()
                            .max_height(300.0)
                            .show(ui, |ui| {
                                if entries.is_empty() {
                                    ui.weak(self.localizer.tr("palette-empty"));
                                    return;
                                }
                                for (index, (label, hint, action)) in entries.iter().enumerate() {
                                    let selected = index == self.palette_selection;
                                    let text = if hint.is_empty() {
                                        egui::RichText::new(label).size(13.0)
                                    } else {
                                        egui::RichText::new(format!("{label}    {hint}")).size(13.0)
                                    };
                                    if ui
                                        .add_sized(
                                            [520.0, 22.0],
                                            egui::Button::new(text)
                                                .selected(selected)
                                                .stroke(egui::Stroke::NONE)
                                                .corner_radius(egui::CornerRadius::same(4)),
                                        )
                                        .clicked()
                                    {
                                        chosen = Some(*action);
                                    }
                                }
                            });

                        ui.add_space(4.0);
                        ui.label(
                            egui::RichText::new(self.localizer.tr("palette-footer"))
                                .size(9.5)
                                .color(egui::Color32::from_rgb(117, 130, 148)),
                        );

                        if ui.input(|input| input.key_pressed(egui::Key::Enter))
                            && let Some((_, _, action)) = entries.get(self.palette_selection)
                        {
                            chosen = Some(*action);
                        }
                        if ui.input(|input| input.key_pressed(egui::Key::Escape)) {
                            close = true;
                        }
                    });
            });

        if let Some(action) = chosen {
            close = true;
            self.run_palette_action(action);
        }
        if close {
            self.palette_open = false;
            self.palette_query.clear();
            self.palette_selection = 0;
            ctx.memory_mut(|memory| memory.surrender_focus(egui::Id::NULL));
        }
    }

    /// The About window: version, adapter and the blank-frame check.
    pub(crate) fn about_window(&mut self, ctx: &egui::Context) {
        if !self.show_about {
            return;
        }
        let mut open = true;
        egui::Window::new(self.localizer.tr("about-title"))
            .open(&mut open)
            .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
            .show(ctx, |ui| {
                ui.label(format!("Etcharion {}", env!("CARGO_PKG_VERSION")));
                ui.label(&self.adapter);
                ui.label(format!(
                    "{} {}x{}",
                    self.localizer.tr("about-verify"),
                    self.lit_pixels.0,
                    self.lit_pixels.1
                ));
            });
        self.show_about = open;
    }

    /// The help window: shortcuts and what each mode is for.
    pub(crate) fn help_window(&mut self, ctx: &egui::Context) {
        let mut open = self.show_help;
        egui::Window::new(self.localizer.tr("action-help"))
            .open(&mut open)
            .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
            .default_size([560.0, 560.0])
            .show(ctx, |ui| {
                ui.strong(self.localizer.tr("help-shortcuts"));
                ui.separator();
                egui::Grid::new("help-keys")
                    .num_columns(2)
                    .striped(true)
                    .spacing([12.0, 3.0])
                    .show(ui, |ui| {
                        for (key, description) in [
                            ("V", "help-select"),
                            ("H", "help-pan"),
                            ("F", "help-fit"),
                            ("Shift+F", "help-fit-window"),
                            ("Ctrl+P", "help-palette"),
                            ("Ctrl+O", "help-open"),
                            ("Ctrl+S", "help-save"),
                            ("F1", "help-help"),
                            ("Ctrl+,", "help-preferences"),
                            ("Ctrl+Z", "help-undo"),
                            ("Ctrl+Shift+Z", "help-redo"),
                            ("Tab / Shift+Tab", "help-cycle"),
                            ("Delete", "help-delete"),
                            ("R / Shift+R", "help-rotate"),
                            ("X / Y", "help-mirror"),
                            ("Arrows", "help-nudge"),
                            ("+ / −", "help-widen"),
                            ("M", "help-measure"),
                            ("L", "help-labels"),
                            ("[ / ]", "help-collapse"),
                            ("Esc", "help-escape"),
                        ] {
                            ui.label(egui::RichText::new(key).monospace().size(10.5));
                            ui.label(self.localizer.tr(description));
                            ui.end_row();
                        }
                    });

                ui.add_space(10.0);
                ui.strong(self.localizer.tr("help-pointer"));
                ui.label(format!(
                    "{}: {}",
                    self.localizer.tr("input-profile"),
                    self.localizer.tr(match self.layout.input {
                        InputProfile::Mouse => "input-mouse",
                        InputProfile::Touchpad => "input-touchpad",
                    })
                ));
                ui.separator();
                let rows: [(&str, &str); 7] = match self.layout.input {
                    InputProfile::Mouse => [
                        ("Wheel", "help-pointer-wheel"),
                        ("Shift + wheel", "help-pointer-wheel-shift"),
                        ("Ctrl + wheel", "help-pointer-wheel-ctrl"),
                        ("Right click", "help-pointer-click"),
                        ("Click again", "help-pointer-cycle"),
                        ("Left drag", "help-pointer-box"),
                        ("Middle drag / Space+drag", "help-pointer-pan"),
                    ],
                    InputProfile::Touchpad => [
                        ("Two-finger scroll", "help-pointer-scroll"),
                        ("Pinch", "help-pointer-pinch"),
                        ("Right click", "help-pointer-click"),
                        ("Click again", "help-pointer-cycle"),
                        ("Shift + two-finger scroll", "help-pointer-wheel-shift"),
                        ("Left drag", "help-pointer-box"),
                        ("Space + drag", "help-pointer-pan"),
                    ],
                };
                egui::Grid::new("help-pointer-rows")
                    .num_columns(2)
                    .striped(true)
                    .spacing([12.0, 3.0])
                    .show(ui, |ui| {
                        for (key, description) in rows {
                            ui.label(egui::RichText::new(key).monospace().size(10.5));
                            ui.label(self.localizer.tr(description));
                            ui.end_row();
                        }
                    });

                ui.add_space(10.0);
                ui.strong(self.localizer.tr("help-modes"));
                ui.separator();
                for mode in Mode::ALL {
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new(self.localizer.tr(mode.key())).strong());
                        ui.weak(self.localizer.tr(match mode {
                            Mode::Cam => "mode-cam-desc",
                            Mode::Panelize => "mode-panelize-desc",
                            Mode::Analysis => "mode-analysis-desc",
                            Mode::Aperture => "mode-aperture-desc",
                            Mode::Component => "mode-component-desc",
                            Mode::Stencil => "mode-stencil-desc",
                        }));
                    });
                }
            });
        self.show_help = open;
    }

    /// Saves, applies and deletes named workspaces.
    pub(crate) fn workspaces_window(&mut self, ctx: &egui::Context) {
        let mut open = self.show_workspaces;
        egui::Window::new(self.localizer.tr("action-workspaces"))
            .open(&mut open)
            .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
            .default_size([440.0, 360.0])
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label(self.localizer.tr("panel-workspace-name"));
                    ui.add(
                        egui::TextEdit::singleline(&mut self.workspace_name).desired_width(180.0),
                    );
                    if ui
                        .button(self.localizer.tr("action-save-workspace"))
                        .clicked()
                    {
                        let name = if self.workspace_name.trim().is_empty() {
                            format!(
                                "{} {}",
                                self.localizer.tr("action-workspaces"),
                                self.workspaces.workspaces.len() + 1
                            )
                        } else {
                            self.workspace_name.trim().to_owned()
                        };
                        self.workspaces
                            .put(&name, self.layout.clone(), self.mode, self.theme);
                        self.workspace_name = name.clone();
                        self.saved = Some(format!(
                            "{}: {name}",
                            self.localizer.tr("status-workspace-saved")
                        ));
                    }
                });
                ui.separator();

                if self.workspaces.workspaces.is_empty() {
                    ui.weak(self.localizer.tr("workspace-empty"));
                    return;
                }

                let mut apply = None;
                let mut remove = None;
                egui::ScrollArea::vertical().show(ui, |ui| {
                    for workspace in &self.workspaces.workspaces {
                        ui.horizontal(|ui| {
                            ui.label(egui::RichText::new(&workspace.name).strong());
                            ui.weak(format!("{:?} · {:?}", workspace.mode, workspace.theme));
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    if ui
                                        .small_button(self.localizer.tr("action-delete-workspace"))
                                        .clicked()
                                    {
                                        remove = Some(workspace.name.clone());
                                    }
                                    if ui
                                        .small_button(self.localizer.tr("action-apply-workspace"))
                                        .clicked()
                                    {
                                        apply = Some(workspace.clone());
                                    }
                                },
                            );
                        });
                    }
                });

                if let Some(name) = remove {
                    self.workspaces.remove(&name);
                }
                if let Some(workspace) = apply {
                    self.layout = workspace.layout;
                    self.mode = workspace.mode;
                    self.theme = workspace.theme;
                    self.saved = Some(format!(
                        "{}: {}",
                        self.localizer.tr("action-apply-workspace"),
                        workspace.name
                    ));
                }
            });
        self.show_workspaces = open;
    }

    /// Builds a custom aperture and stores it in the project library.
    pub(crate) fn aperture_editor(&mut self, ctx: &egui::Context) {
        let mut open = self.show_aperture_editor;
        let mut close = false;
        egui::Window::new(self.localizer.tr("action-new-aperture"))
            .open(&mut open)
            .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
            .default_size([360.0, 260.0])
            .show(ctx, |ui| {
                egui::Grid::new("aperture-editor")
                    .num_columns(2)
                    .spacing([8.0, 4.0])
                    .show(ui, |ui| {
                        ui.label(self.localizer.tr("stackup-name"));
                        ui.add(
                            egui::TextEdit::singleline(&mut self.aperture_name)
                                .desired_width(180.0),
                        );
                        ui.end_row();
                        ui.label(self.localizer.tr("aperture-shape"));
                        egui::ComboBox::from_id_salt("aperture-shape")
                            .selected_text(match self.aperture_shape {
                                ShapeChoice::Circle => self.localizer.tr("shape-circle"),
                                ShapeChoice::Rectangle => self.localizer.tr("shape-rectangle"),
                                ShapeChoice::Obround => self.localizer.tr("shape-obround"),
                                ShapeChoice::Rounded => self.localizer.tr("shape-rounded"),
                            })
                            .show_ui(ui, |ui| {
                                ui.selectable_value(
                                    &mut self.aperture_shape,
                                    ShapeChoice::Circle,
                                    self.localizer.tr("shape-circle"),
                                );
                                ui.selectable_value(
                                    &mut self.aperture_shape,
                                    ShapeChoice::Rectangle,
                                    self.localizer.tr("shape-rectangle"),
                                );
                                ui.selectable_value(
                                    &mut self.aperture_shape,
                                    ShapeChoice::Obround,
                                    self.localizer.tr("shape-obround"),
                                );
                                ui.selectable_value(
                                    &mut self.aperture_shape,
                                    ShapeChoice::Rounded,
                                    self.localizer.tr("shape-rounded"),
                                );
                            });
                        ui.end_row();

                        if self.aperture_shape != ShapeChoice::Circle {
                            ui.label(self.localizer.tr("panel-width"));
                            ui.add(
                                egui::DragValue::new(&mut self.aperture_width_mm)
                                    .speed(0.01)
                                    .range(0.05..=20.0)
                                    .suffix(" mm"),
                            );
                            ui.end_row();

                            ui.label(self.localizer.tr("panel-height"));
                            ui.add(
                                egui::DragValue::new(&mut self.aperture_height_mm)
                                    .speed(0.01)
                                    .range(0.05..=20.0)
                                    .suffix(" mm"),
                            );
                            ui.end_row();
                        }

                        if matches!(
                            self.aperture_shape,
                            ShapeChoice::Circle | ShapeChoice::Rounded
                        ) {
                            ui.label(if self.aperture_shape == ShapeChoice::Circle {
                                self.localizer.tr("panel-diameter")
                            } else {
                                self.localizer.tr("panel-radius")
                            });
                            let value = if self.aperture_shape == ShapeChoice::Circle {
                                &mut self.aperture_width_mm
                            } else {
                                &mut self.aperture_radius_mm
                            };
                            ui.add(
                                egui::DragValue::new(value)
                                    .speed(0.01)
                                    .range(0.01..=10.0)
                                    .suffix(" mm"),
                            );
                            ui.end_row();
                        }
                    });

                ui.separator();
                if ui.button(self.localizer.tr("action-add-library")).clicked() {
                    let nm = |value: f32| Nm::new((f64::from(value) * 1e6).round() as i64);
                    let shape = match self.aperture_shape {
                        ShapeChoice::Circle => etcharion_model::ApertureShape::Circle {
                            diameter: nm(self.aperture_width_mm),
                        },
                        ShapeChoice::Rectangle => etcharion_model::ApertureShape::Rectangle {
                            width: nm(self.aperture_width_mm),
                            height: nm(self.aperture_height_mm),
                        },
                        ShapeChoice::Obround => etcharion_model::ApertureShape::Obround {
                            width: nm(self.aperture_width_mm),
                            height: nm(self.aperture_height_mm),
                        },
                        ShapeChoice::Rounded => etcharion_model::ApertureShape::RoundedRectangle {
                            width: nm(self.aperture_width_mm),
                            height: nm(self.aperture_height_mm),
                            radius: nm(self.aperture_radius_mm),
                            rotation: etcharion_model::Deg::ZERO,
                        },
                    };
                    let name = if self.aperture_name.trim().is_empty() {
                        "Custom pad".to_owned()
                    } else {
                        self.aperture_name.trim().to_owned()
                    };
                    let id = self.add_aperture_item(&name, &shape);
                    self.library_selection = Some(id);
                    self.mode = Mode::Aperture;
                    close = true;
                }
            });
        self.show_aperture_editor = open && !close;
    }

    /// Builds a footprint from pad rows and stores it in the project library.
    pub(crate) fn footprint_editor(&mut self, ctx: &egui::Context) {
        let mut open = self.show_footprint_editor;
        let mut close = false;
        egui::Window::new(self.localizer.tr("action-new-footprint"))
            .open(&mut open)
            .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
            .default_size([420.0, 380.0])
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label(self.localizer.tr("stackup-name"));
                    ui.add(
                        egui::TextEdit::singleline(&mut self.footprint_name).desired_width(180.0),
                    );
                });
                ui.separator();

                egui::Grid::new("footprint-pads")
                    .num_columns(4)
                    .striped(true)
                    .show(ui, |ui| {
                        ui.label("X");
                        ui.label("Y");
                        ui.label(self.localizer.tr("panel-diameter"));
                        ui.label("");
                        ui.end_row();
                        let mut remove = None;
                        for (index, pad) in self.footprint_pads.iter_mut().enumerate() {
                            ui.add(
                                egui::DragValue::new(&mut pad[0])
                                    .speed(0.01)
                                    .range(-50.0..=50.0)
                                    .suffix(" mm"),
                            );
                            ui.add(
                                egui::DragValue::new(&mut pad[1])
                                    .speed(0.01)
                                    .range(-50.0..=50.0)
                                    .suffix(" mm"),
                            );
                            ui.add(
                                egui::DragValue::new(&mut pad[2])
                                    .speed(0.01)
                                    .range(0.05..=10.0)
                                    .suffix(" mm"),
                            );
                            if ui.small_button("−").clicked() {
                                remove = Some(index);
                            }
                            ui.end_row();
                        }
                        if let Some(index) = remove {
                            self.footprint_pads.remove(index);
                        }
                    });

                if ui.button(self.localizer.tr("action-add-pad")).clicked() {
                    self.footprint_pads.push([0.0, 0.0, 0.6]);
                }

                ui.separator();
                if ui.button(self.localizer.tr("action-add-library")).clicked() {
                    let pads = self
                        .footprint_pads
                        .iter()
                        .map(|pad| etcharion_ops::FootprintPad {
                            x_nm: (f64::from(pad[0]) * 1e6).round() as i64,
                            y_nm: (f64::from(pad[1]) * 1e6).round() as i64,
                            diameter_nm: (f64::from(pad[2]) * 1e6).round() as i64,
                        })
                        .collect::<Vec<_>>();
                    let name = if self.footprint_name.trim().is_empty() {
                        "Footprint".to_owned()
                    } else {
                        self.footprint_name.trim().to_owned()
                    };
                    let id = self.add_footprint_item(&name, &pads);
                    self.library_selection = Some(id);
                    self.mode = Mode::Component;
                    close = true;
                }
            });
        self.show_footprint_editor = open && !close;
    }

    /// Draws and edits the physical stackup, with an isometric preview.
    ///
    /// The preview is a diagram, not a render: the board outline is projected
    /// once and each row is a parallelogram at its own height. Editing sits
    /// above it, so a thickness change is visible in the same window.
    /// Rebuilds the stackup from the copper layers.
    fn stackup_rebuild(&mut self, ui: &mut egui::Ui) {
        if ui.button(self.localizer.tr("action-rebuild")).clicked() {
            self.board.stackup = etcharion_model::Stackup::auto_build(&self.board);
        }
    }

    /// Datum: give one point explicit coordinates and move the space origin.
    pub(crate) fn datum_window(&mut self, ctx: &egui::Context) {
        let mut open = self.origins_ui.show;
        egui::Window::new(self.localizer.tr("origin-datum"))
            .open(&mut open)
            .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
            .resizable(false)
            .show(ctx, |ui| {
                if ui.button(self.localizer.tr("datum-pick")).clicked() {
                    self.origins_ui.pick = self.cursor.world;
                }
                if let Some(pick) = self.origins_ui.pick {
                    ui.monospace(format!("{:.3} · {:.3} mm", pick[0], pick[1]));
                }
                ui.label(self.localizer.tr("datum-hint"));
                egui::Grid::new("datum-grid")
                    .num_columns(2)
                    .spacing([8.0, 3.0])
                    .show(ui, |ui| {
                        ui.label("X");
                        ui.add(egui::DragValue::new(&mut self.origins_ui.x_mm).speed(0.01));
                        ui.end_row();
                        ui.label("Y");
                        ui.add(egui::DragValue::new(&mut self.origins_ui.y_mm).speed(0.01));
                        ui.end_row();
                    });
                if ui.button(self.localizer.tr("datum-apply")).clicked()
                    && let Some(pick) = self.origins_ui.pick
                {
                    self.board.origins.set(
                        OriginKind::Space,
                        Some(Point::new(
                            Nm::new(((pick[0] - self.origins_ui.x_mm) * 1_000_000.0) as i64),
                            Nm::new(((pick[1] - self.origins_ui.y_mm) * 1_000_000.0) as i64),
                        )),
                    );
                    self.refresh_overlay();
                    self.origins_ui.show = false;
                }
            });
        if open {
            self.origins_ui.show = true;
        }
    }

    pub(crate) fn stackup_window(&mut self, ctx: &egui::Context) {
        let mut open = self.show_stackup;
        egui::Window::new(self.localizer.tr("action-stackup"))
            .open(&mut open)
            .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
            .default_size([600.0, 640.0])
            .show(ctx, |ui| {
                let total = self.board.stackup.total_thickness().get() as f64 / 1e6;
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
                ui.separator();
                // Linked copper layers, captured before the rows borrow the
                // stackup mutably.
                let copper = self
                    .board
                    .layers
                    .iter()
                    .enumerate()
                    .filter(|(_, layer)| layer.kind == LayerKind::Copper)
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
                                ui.label(
                                    egui::RichText::new(self.localizer.tr("stackup-kind"))
                                        .size(9.5),
                                );
                                ui.label(
                                    egui::RichText::new(self.localizer.tr("stackup-name"))
                                        .size(9.5),
                                );
                                ui.label(
                                    egui::RichText::new(self.localizer.tr("stackup-thickness"))
                                        .size(9.5),
                                );
                                ui.label(
                                    egui::RichText::new(self.localizer.tr("stackup-material"))
                                        .size(9.5),
                                );
                                ui.label("");
                                ui.end_row();

                                for (index, row) in self.board.stackup.layers.iter_mut().enumerate()
                                {
                                    let copper_row =
                                        row.kind == etcharion_model::StackupKind::Copper;
                                    ui.label(if copper_row { "Cu" } else { "FR-4" });

                                    if copper_row {
                                        let selected = row
                                            .layer_index
                                            .and_then(|layer| {
                                                copper.iter().find(|(i, _)| *i == layer)
                                            })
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
                                            egui::TextEdit::singleline(&mut row.name)
                                                .desired_width(118.0),
                                        );
                                    }

                                    let mut mm = row.thickness_nm as f64 / 1e6;
                                    if ui
                                        .add(
                                            egui::DragValue::new(&mut mm)
                                                .speed(0.005)
                                                .range(0.01..=10.0)
                                                .suffix(" mm"),
                                        )
                                        .changed()
                                    {
                                        row.thickness_nm = (mm * 1e6).round() as i64;
                                    }

                                    ui.add(
                                        egui::TextEdit::singleline(&mut row.material)
                                            .desired_width(84.0),
                                    );
                                    if ui.small_button("−").clicked() {
                                        remove = Some(index);
                                    }
                                    ui.end_row();
                                }
                            });
                    });
                if let Some(index) = remove {
                    self.board.stackup.layers.remove(index);
                }

                ui.horizontal(|ui| {
                    if ui.button(self.localizer.tr("action-add-copper")).clicked() {
                        let used = self
                            .board
                            .stackup
                            .layers
                            .iter()
                            .filter_map(|row| row.layer_index)
                            .collect::<Vec<_>>();
                        if let Some((index, name)) =
                            copper.iter().find(|(index, _)| !used.contains(index))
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

                ui.separator();
                ui.label(
                    egui::RichText::new(self.localizer.tr("stackup-preview"))
                        .size(9.5)
                        .color(egui::Color32::from_gray(140)),
                );
                ui.separator();

                let bounds = self.bounds;
                let width = (bounds[2] - bounds[0]).max(0.1) as f64;
                let height = (bounds[3] - bounds[1]).max(0.1) as f64;
                let total = self.board.stackup.total_thickness().get().max(1) as f64 / 1e6;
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
                    let thickness = row.thickness_nm.max(0) as f64 / 1e6;
                    let bottom = elevation;
                    let top = elevation + thickness.max(total * 0.02) * 12.0;
                    let colour = match row.kind {
                        etcharion_model::StackupKind::Copper => {
                            let layer = row
                                .layer_index
                                .and_then(|index| self.board.layers.get(index));
                            match layer {
                                Some(layer) => {
                                    let [r, g, b, _] = layer_colour(layer.kind, layer.side);
                                    egui::Color32::from_rgb(
                                        (r * 255.0) as u8,
                                        (g * 255.0) as u8,
                                        (b * 255.0) as u8,
                                    )
                                }
                                None => egui::Color32::from_rgb(200, 140, 40),
                            }
                        }
                        etcharion_model::StackupKind::Dielectric => {
                            egui::Color32::from_rgb(70, 74, 82)
                        }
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
            });
        self.show_stackup = open;
    }

    pub(crate) fn dfm_window(&mut self, ctx: &egui::Context) {
        let mut open = self.show_dfm;
        egui::Window::new(self.localizer.tr("action-dfm"))
            .open(&mut open)
            .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
            .default_size([620.0, 420.0])
            .show(ctx, |ui| {
                if self.job == Some(JobKind::Dfm) {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.label(self.localizer.tr("job-running-dfm"));
                    });
                    ui.separator();
                }
                let Some(report) = self.dfm.as_ref() else {
                    return;
                };
                ui.label(format!(
                    "{}: {} findings",
                    report.profile,
                    report.findings.len()
                ));
                ui.separator();
                let mut jump: Option<[i64; 2]> = None;
                egui::ScrollArea::vertical().show(ui, |ui| {
                    egui::Grid::new("dfm").striped(true).show(ui, |ui| {
                        for finding in &report.findings {
                            if ui.button(format!("{:?}", finding.severity)).clicked() {
                                jump = Some(finding.position_nm);
                            }
                            ui.label(&finding.rule);
                            ui.label(&finding.layer);
                            ui.label(format!(
                                "{:.4} / {:.4} mm",
                                finding.measured_nm as f64 / 1e6,
                                finding.limit_nm as f64 / 1e6
                            ));
                            ui.label(&finding.message);
                            ui.end_row();
                        }
                    });
                });
                if let Some(position) = jump {
                    self.camera.centre = [position[0] as f32 / 1e6, position[1] as f32 / 1e6];
                    self.camera.scale = self.camera.scale.max(40.0);
                }
            });
        self.show_dfm = open;
    }

    pub(crate) fn tables_window(&mut self, ctx: &egui::Context) {
        let mut open = self.show_tables;
        egui::Window::new(self.localizer.tr("action-tables"))
            .open(&mut open)
            .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
            .default_size([520.0, 420.0])
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.selectable_value(&mut self.tables_tab, 0, self.localizer.tr("tab-layers"));
                    ui.selectable_value(
                        &mut self.tables_tab,
                        1,
                        self.localizer.tr("tab-apertures"),
                    );
                });
                ui.separator();

                egui::ScrollArea::vertical().show(ui, |ui| {
                    if self.tables_tab == 0 {
                        egui::Grid::new("layers").striped(true).show(ui, |ui| {
                            for layer in &self.layers {
                                ui.label(&layer.name);
                                ui.label(format!("{:?}", layer.kind));
                                ui.label(format!("{:?}", layer.side));
                                ui.label(format!("{}", layer.objects));
                                ui.end_row();
                            }
                        });
                    } else {
                        egui::Grid::new("apertures").striped(true).show(ui, |ui| {
                            for layer in &self.layers {
                                for (code, count) in &layer.apertures {
                                    ui.label(&layer.name);
                                    ui.label(format!("D{code}"));
                                    ui.label(format!("{count}"));
                                    ui.end_row();
                                }
                            }
                        });
                    }
                });
            });
        self.show_tables = open;
    }
}
