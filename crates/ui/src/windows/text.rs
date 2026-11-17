//! Add text: draw a box on the layer, fill in the dialog, place the contours.
//!
//! The text becomes filled regions on the layer — one object per contour — so it
//! exports as Gerber regions and needs no font at the other end. It is placed in
//! one commit and afterwards moves like any other selection.

use crate::text_outline::{Face, text_rings};
use crate::*;

/// The text tool: its layer, the drawn box and the dialog fields.
pub(crate) struct TextUi {
    /// Layer the text lands on.
    pub(crate) layer: Option<usize>,
    /// The drawn box in world millimetres: lower-left and upper-right.
    pub(crate) area: Option<[[f32; 2]; 2]>,
    /// Whether the dialog is open.
    pub(crate) open: bool,
    /// Bundled face.
    pub(crate) face: Face,
    /// Em size in millimetres.
    pub(crate) size_mm: f32,
    /// Bold is the outline drawn twice with a small offset.
    pub(crate) bold: bool,
    /// Italic is a shear, the face having no oblique of its own.
    pub(crate) italic: bool,
    /// The string to place.
    pub(crate) text: String,
}

impl Default for TextUi {
    fn default() -> Self {
        Self {
            layer: None,
            area: None,
            open: false,
            face: Face::default(),
            size_mm: 1.5,
            bold: false,
            italic: false,
            text: String::new(),
        }
    }
}

impl Shell {
    /// Arms the tool on the selection's layer, or the active one.
    pub(crate) fn arm_text_tool(&mut self) {
        let layer = self
            .selection
            .map(|hit| hit.layer)
            .or(self.active_layer)
            .filter(|index| *index < self.board.layers.len());
        let Some(layer) = layer else {
            self.saved = Some(self.localizer.tr("text-needs-layer"));
            return;
        };
        self.ui.text = TextUi {
            layer: Some(layer),
            ..TextUi::default()
        };
        self.tool_mode = ToolMode::Select;
        self.saved = Some(self.text_status().unwrap_or_default());
    }

    /// Leaves the tool without touching the board.
    pub(crate) fn leave_text_tool(&mut self) {
        if self.ui.text.layer.is_none() {
            return;
        }
        self.ui.text = TextUi::default();
    }

    /// The tool is waiting for a box: armed and without a dialog.
    pub(crate) fn text_armed(&self) -> bool {
        self.ui.text.layer.is_some() && !self.ui.text.open
    }

    /// The drag that just ended becomes the text's area and opens the dialog.
    pub(crate) fn begin_text_box(
        &mut self,
        from: egui::Pos2,
        to: egui::Pos2,
        rect: egui::Rect,
        pixels_per_point: f32,
    ) {
        let corner = |point: egui::Pos2| {
            self.camera.screen_to_world(
                [
                    (point.x - rect.min.x) * pixels_per_point,
                    (point.y - rect.min.y) * pixels_per_point,
                ],
                self.frame.viewport,
            )
        };
        let a = corner(from);
        let b = corner(to);
        let area = [
            [a[0].min(b[0]), a[1].min(b[1])],
            [a[0].max(b[0]), a[1].max(b[1])],
        ];
        let width = area[1][0] - area[0][0];
        let height = area[1][1] - area[0][1];
        if width < 0.1 || height < 0.1 {
            // A click is not a box; keep waiting instead of opening a dialog
            // for a degenerate area.
            self.saved = Some(self.localizer.tr("text-box-small"));
            return;
        }
        // The box suggests a size that fits inside it; the dialog stays
        // authoritative.
        self.ui.text.size_mm = (height * 0.7).clamp(0.4, 30.0);
        self.ui.text.area = Some(area);
        self.ui.text.open = true;
        self.saved = None;
    }

    /// The dialog: face, size, bold, italic, text, then place or cancel.
    pub(crate) fn text_window(&mut self, ctx: &egui::Context) {
        let mut open = self.ui.text.open;
        let mut place = false;
        let mut cancel = false;
        let quiet = self.theme.text_tertiary();
        egui::Window::new(self.localizer.tr("action-add-text"))
            .open(&mut open)
            .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
            .default_width(420.0)
            .resizable(false)
            .show(ctx, |ui| {
                ui.set_min_width(404.0);
                ui.label(
                    egui::RichText::new(self.localizer.tr("text-hint"))
                        .size(11.0)
                        .color(quiet),
                );
                ui.add_space(10.0);
                self.text_fields(ui);
                ui.add_space(12.0);
                ui.separator();
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if crate::widgets::bordered_button(
                            ui,
                            egui::Button::new(
                                egui::RichText::new(self.localizer.tr("action-apply")).size(12.0),
                            )
                            .min_size(egui::vec2(96.0, 28.0))
                            .fill(self.theme.accent_soft()),
                            egui::Stroke::new(1.0, self.theme.accent_line()),
                            4,
                        )
                        .clicked()
                        {
                            place = true;
                        }
                        if ui
                            .add(
                                egui::Button::new(
                                    egui::RichText::new(self.localizer.tr("cancel")).size(12.0),
                                )
                                .min_size(egui::vec2(86.0, 28.0)),
                            )
                            .clicked()
                        {
                            cancel = true;
                        }
                    });
                });
            });
        if place && self.place_text() {
            cancel = true;
        }
        if cancel {
            open = false;
        }
        self.ui.text.open = open && !cancel;
    }

    /// Face, size, style and the string itself.
    fn text_fields(&mut self, ui: &mut egui::Ui) {
        let quiet = self.theme.text_tertiary();
        egui::Grid::new("text-grid")
            .num_columns(2)
            .spacing([16.0, 8.0])
            .show(ui, |ui| {
                ui.add_sized(
                    [104.0, 24.0],
                    egui::Label::new(
                        egui::RichText::new(self.localizer.tr("text-font"))
                            .size(12.0)
                            .color(quiet),
                    ),
                );
                egui::ComboBox::from_id_salt("text-face")
                    .selected_text(
                        egui::RichText::new(self.localizer.tr(match self.ui.text.face {
                            Face::Proportional => "font-proportional",
                            Face::Monospace => "font-monospace",
                        }))
                        .size(12.0),
                    )
                    .width(180.0)
                    .show_ui(ui, |ui| {
                        for (face, key) in [
                            (Face::Proportional, "font-proportional"),
                            (Face::Monospace, "font-monospace"),
                        ] {
                            ui.selectable_value(
                                &mut self.ui.text.face,
                                face,
                                egui::RichText::new(self.localizer.tr(key)).size(12.0),
                            );
                        }
                    });
                ui.end_row();

                ui.add_sized(
                    [104.0, 24.0],
                    egui::Label::new(
                        egui::RichText::new(self.localizer.tr("text-size"))
                            .size(12.0)
                            .color(quiet),
                    ),
                );
                ui.add(
                    egui::DragValue::new(&mut self.ui.text.size_mm)
                        .speed(0.05)
                        .range(0.2..=50.0)
                        .max_decimals(3)
                        .suffix(" mm"),
                );
                ui.end_row();

                ui.add_sized(
                    [104.0, 24.0],
                    egui::Label::new(
                        egui::RichText::new(self.localizer.tr("text-style"))
                            .size(12.0)
                            .color(quiet),
                    ),
                );
                ui.horizontal(|ui| {
                    ui.checkbox(&mut self.ui.text.bold, self.localizer.tr("text-bold"));
                    ui.checkbox(&mut self.ui.text.italic, self.localizer.tr("text-italic"));
                });
                ui.end_row();

                ui.add_sized(
                    [104.0, 24.0],
                    egui::Label::new(
                        egui::RichText::new(self.localizer.tr("text-content"))
                            .size(12.0)
                            .color(quiet),
                    ),
                );
                ui.add(
                    egui::TextEdit::singleline(&mut self.ui.text.text)
                        .hint_text(self.localizer.tr("text-content"))
                        .desired_width(268.0),
                );
                ui.end_row();
            });
    }

    /// Turns the dialog into regions on the layer; false keeps it open.
    fn place_text(&mut self) -> bool {
        if self.panel_read_only() {
            return false;
        }
        let (Some(layer), Some(area)) = (self.ui.text.layer, self.ui.text.area) else {
            return false;
        };
        let content = self.ui.text.text.trim().to_owned();
        if content.is_empty() {
            self.saved = Some(self.localizer.tr("text-empty"));
            return false;
        }
        let shapes = text_rings(
            &content,
            self.ui.text.face,
            self.ui.text.size_mm,
            self.ui.text.bold,
            self.ui.text.italic,
        );
        if shapes.is_empty() {
            self.saved = Some(self.localizer.tr("text-empty"));
            return false;
        }
        // The box's lower-left corner is the baseline origin.
        let origin_x = (f64::from(area[0][0]) * 1e6) as i64;
        let origin_y = (f64::from(area[0][1]) * 1e6) as i64;
        let placed = shapes
            .into_iter()
            .map(|(outer, holes)| {
                let shift = |points: Vec<etcharion_model::Point>| {
                    points
                        .into_iter()
                        .map(|point| {
                            etcharion_model::Point::new(
                                etcharion_model::Nm::new(point.x.get() + origin_x),
                                etcharion_model::Nm::new(point.y.get() + origin_y),
                            )
                        })
                        .collect::<Vec<_>>()
                };
                (
                    shift(outer),
                    holes.into_iter().map(shift).collect::<Vec<_>>(),
                )
            })
            .collect::<Vec<_>>();
        match etcharion_ops::add_regions(
            &mut self.board,
            &mut self.history,
            layer,
            &placed,
            "add text",
        ) {
            Ok(count) => {
                self.ui.text = TextUi::default();
                self.rebuild();
                self.saved = Some(format!(
                    "{count} · {}",
                    self.localizer.tr("status-text-placed")
                ));
                true
            }
            Err(error) => {
                self.saved = Some(format!("add text: {error}"));
                false
            }
        }
    }

    /// One line for the status panel while the tool waits for a box.
    pub(crate) fn text_status(&self) -> Option<String> {
        if !self.text_armed() {
            return None;
        }
        let layer = self.ui.text.layer?;
        let name = self
            .board
            .layers
            .get(layer)
            .map_or_else(String::new, |row| row.name.clone());
        Some(format!(
            "{} · {} «{name}» · {}",
            self.localizer.tr("action-add-text"),
            self.localizer.tr("text-box"),
            self.localizer.tr("status-cancel-esc")
        ))
    }
}
