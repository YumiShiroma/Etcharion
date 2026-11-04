//! The stencil aperture window: a paste opening built over a copper pad.
//!
//! The reference screenshots describe it as a pattern editor: a source pad, a
//! target paste layer, a shape with its dimensions and a compensation in each
//! direction. This is the first pass — the source is the selected pad or every
//! pad sharing its aperture, and the opening is one of the four standard
//! shapes. Footprint and library-item scopes follow when the part model can
//! answer them.

use crate::*;
use etcharion_model::{
    Aperture, ApertureShape, CornerStyle, Deg, Layer, LayerKind, LayerSide, Mirror, Nm, ObjectKind,
    Point,
};

/// How many objects the opening will cover.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub(crate) enum PasteScope {
    /// The selected pad only.
    #[default]
    Single,
    /// Every flash on the layer with the same aperture code.
    Aperture,
}

/// The shape of the opening.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub(crate) enum PasteShape {
    /// A plain rectangle.
    #[default]
    Rectangle,
    /// A rounded rectangle.
    Rounded,
    /// A circle.
    Circle,
    /// A stadium.
    Obround,
}

impl PasteShape {
    fn key(self) -> &'static str {
        match self {
            Self::Rectangle => "shape-rectangle",
            Self::Rounded => "shape-rounded",
            Self::Circle => "shape-circle",
            Self::Obround => "shape-obround",
        }
    }
}

/// The state of the stencil aperture window.
#[derive(Debug, Clone, Copy)]
pub(crate) struct StencilPasteUi {
    /// Whether the window is open.
    pub(crate) open: bool,
    /// Whether the current selection has seeded the fields.
    seeded: bool,
    pub(crate) scope: PasteScope,
    pub(crate) shape: PasteShape,
    pub(crate) width_mm: f32,
    pub(crate) height_mm: f32,
    pub(crate) radius_mm: f32,
    pub(crate) angle_deg: f32,
    /// Symmetrical compensation, millimetres.
    pub(crate) compensation_mm: f32,
    /// Asymmetrical compensation, millimetres: left, right, up, down.
    pub(crate) left_mm: f32,
    pub(crate) right_mm: f32,
    pub(crate) up_mm: f32,
    pub(crate) down_mm: f32,
    pub(crate) symmetrical: bool,
    /// The paste layer to write into, or `None` for a new layer.
    pub(crate) target: Option<usize>,
}

impl Default for StencilPasteUi {
    fn default() -> Self {
        Self {
            open: false,
            seeded: false,
            scope: PasteScope::Single,
            shape: PasteShape::Rectangle,
            width_mm: 0.6,
            height_mm: 0.6,
            radius_mm: 0.1,
            angle_deg: 0.0,
            compensation_mm: 0.0,
            left_mm: 0.0,
            right_mm: 0.0,
            up_mm: 0.0,
            down_mm: 0.0,
            symmetrical: true,
            target: None,
        }
    }
}

impl Shell {
    /// Opens the paste aperture window on the current selection.
    pub(crate) fn open_stencil_aperture(&mut self) {
        self.ui.stencil_paste.open = true;
        self.ui.stencil_paste.seeded = false;
    }

    /// The copper pad the window works from, if the selection is one.
    fn paste_source(&self) -> Option<(usize, usize)> {
        let hit = self.selection?;
        let layer = self.board.layers.get(hit.layer)?;
        if layer.kind() != LayerKind::Copper
            || !matches!(layer.side, LayerSide::Top | LayerSide::Bottom)
        {
            return None;
        }
        let object = layer.objects.get(hit.object)?;
        (object.kind == ObjectKind::Flash).then_some((hit.layer, hit.object))
    }

    /// Copies the selected pad's aperture into the fields, once per opening.
    fn seed_paste(&mut self) {
        if self.ui.stencil_paste.seeded {
            return;
        }
        self.ui.stencil_paste.seeded = true;
        let Some((layer_index, object_index)) = self.paste_source() else {
            return;
        };
        let layer = &self.board.layers[layer_index];
        let object = &layer.objects[object_index];
        let Some(aperture) = layer.apertures.get(&object.aperture) else {
            return;
        };
        let paste = self.ui.stencil_paste;
        let target = self.board.layers.iter().position(|layer| {
            layer.kind() == LayerKind::Paste && layer.side == self.board.layers[layer_index].side
        });
        let mut paste = paste;
        paste.target = target;
        paste.shape = match aperture.shape {
            ApertureShape::Circle { .. } => PasteShape::Circle,
            ApertureShape::Obround { .. } => PasteShape::Obround,
            ApertureShape::RoundedRectangle { .. } => PasteShape::Rounded,
            _ => PasteShape::Rectangle,
        };
        let (width, height, radius, angle) = match &aperture.shape {
            ApertureShape::Circle { diameter } => (diameter.get(), diameter.get(), 0, 0.0),
            ApertureShape::Rectangle {
                width,
                height,
                rotation,
                ..
            } => (width.get(), height.get(), 0, rotation.get()),
            ApertureShape::Obround {
                width,
                height,
                rotation,
            } => (width.get(), height.get(), 0, rotation.get()),
            ApertureShape::RoundedRectangle {
                width,
                height,
                radius,
                rotation,
            } => (width.get(), height.get(), radius.get(), rotation.get()),
            _ => return,
        };
        paste.width_mm = width as f32 / 1e6;
        paste.height_mm = height as f32 / 1e6;
        paste.radius_mm = radius as f32 / 1e6;
        paste.angle_deg = angle as f32;
        self.ui.stencil_paste = paste;
    }

    /// The paste layers the target combo offers.
    fn paste_layers(&self) -> Vec<usize> {
        self.board
            .layers
            .iter()
            .enumerate()
            .filter(|(_, layer)| layer.kind() == LayerKind::Paste)
            .map(|(index, _)| index)
            .collect()
    }

    /// Draws the window while it is open.
    pub(crate) fn stencil_aperture_window(&mut self, ctx: &egui::Context) {
        if !self.ui.stencil_paste.open {
            return;
        }
        self.seed_paste();
        let mut open = self.ui.stencil_paste.open;
        egui::Window::new(self.localizer.tr("stencil-paste-title"))
            .open(&mut open)
            .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
            .default_width(620.0)
            .min_width(520.0)
            .resizable(true)
            .show(ctx, |ui| self.stencil_aperture_body(ui));
        self.ui.stencil_paste.open = open;
    }

    fn stencil_aperture_body(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.label(self.localizer.tr("stencil-paste-source"));
            match self.paste_source() {
                Some((layer, object)) => {
                    let pad = &self.board.layers[layer].objects[object];
                    ui.label(
                        egui::RichText::new(format!(
                            "{} · D{}",
                            self.board.layers[layer].name, pad.aperture
                        ))
                        .size(11.0)
                        .monospace(),
                    );
                }
                None => {
                    ui.label(
                        egui::RichText::new(self.localizer.tr("stencil-paste-no-pad"))
                            .size(10.5)
                            .color(self.theme.warn()),
                    );
                }
            }
        });
        ui.horizontal(|ui| {
            ui.label(self.localizer.tr("stencil-paste-target"));
            let layers = self.paste_layers();
            let label = self
                .ui
                .stencil_paste
                .target
                .and_then(|index| self.board.layers.get(index))
                .map_or_else(
                    || self.localizer.tr("stencil-paste-new-layer"),
                    |layer| layer.name.clone(),
                );
            egui::ComboBox::from_id_salt("stencil-paste-target")
                .selected_text(label)
                .show_ui(ui, |ui| {
                    if ui
                        .selectable_label(
                            self.ui.stencil_paste.target.is_none(),
                            self.localizer.tr("stencil-paste-new-layer"),
                        )
                        .clicked()
                    {
                        self.ui.stencil_paste.target = None;
                    }
                    for index in layers {
                        let name = self.board.layers[index].name.clone();
                        if ui
                            .selectable_label(self.ui.stencil_paste.target == Some(index), name)
                            .clicked()
                        {
                            self.ui.stencil_paste.target = Some(index);
                        }
                    }
                });
        });
        ui.horizontal(|ui| {
            ui.label(self.localizer.tr("stencil-paste-scope"));
            for (scope, key) in [
                (PasteScope::Single, "stencil-paste-single"),
                (PasteScope::Aperture, "stencil-paste-all"),
            ] {
                if ui
                    .selectable_label(self.ui.stencil_paste.scope == scope, self.localizer.tr(key))
                    .clicked()
                {
                    self.ui.stencil_paste.scope = scope;
                }
            }
        });

        ui.separator();
        ui.horizontal_top(|ui| {
            self.stencil_aperture_preview(ui);
            ui.vertical(|ui| self.stencil_aperture_pattern(ui));
        });
        ui.separator();
        self.stencil_aperture_compensation(ui);
        ui.separator();
        ui.horizontal(|ui| {
            if ui
                .button(self.localizer.tr("stencil-paste-apply"))
                .clicked()
            {
                self.apply_stencil_aperture();
            }
            if let Some(message) = &self.saved {
                ui.label(
                    egui::RichText::new(message)
                        .size(10.0)
                        .color(self.theme.text_secondary()),
                );
            }
            if ui.button(self.localizer.tr("panel-reset")).clicked() {
                self.ui.stencil_paste = StencilPasteUi {
                    open: true,
                    ..StencilPasteUi::default()
                };
            }
        });
    }

    fn stencil_aperture_preview(&self, ui: &mut egui::Ui) {
        let (rect, _) = ui.allocate_exact_size(egui::vec2(230.0, 150.0), egui::Sense::hover());
        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, 2.0, self.theme.field());
        painter.rect_stroke(
            rect,
            egui::CornerRadius::same(2),
            egui::Stroke::new(1.0, self.theme.panel_stroke()),
            egui::StrokeKind::Inside,
        );
        let (width, height, radius) = self.stencil_opening();
        let scale = (rect.width() * 0.75 / width.max(height))
            .min(rect.height() * 0.75 / width.max(height))
            .max(1.0);
        let size = egui::vec2(width * scale, height * scale);
        let opening = egui::Rect::from_center_size(rect.center(), size);
        let colour = self.theme.accent_strong();
        let stroke = egui::Stroke::new(1.4, colour);
        match self.ui.stencil_paste.shape {
            PasteShape::Circle => {
                painter.circle_stroke(rect.center(), size.x * 0.5, stroke);
            }
            PasteShape::Obround => {
                painter.rect_stroke(
                    opening,
                    egui::CornerRadius::same((size.y * 0.5).clamp(1.0, 255.0) as u8),
                    stroke,
                    egui::StrokeKind::Inside,
                );
            }
            PasteShape::Rounded => {
                painter.rect_stroke(
                    opening,
                    egui::CornerRadius::same((radius * scale).clamp(1.0, 255.0) as u8),
                    stroke,
                    egui::StrokeKind::Inside,
                );
            }
            PasteShape::Rectangle => {
                painter.rect_stroke(opening, 2.0, stroke, egui::StrokeKind::Inside);
            }
        }
        if let Some((layer, object)) = self.paste_source() {
            let pad = &self.board.layers[layer].objects[object];
            if let Some(point) = self.board.layers[layer].object_points(pad).first() {
                let at = rect.center();
                painter.circle_filled(at, 1.5, self.theme.text_tertiary());
                let _ = point;
            }
        }
        painter.text(
            rect.left_bottom() + egui::vec2(6.0, -6.0),
            egui::Align2::LEFT_BOTTOM,
            self.localizer.tr("stencil-paste-preview"),
            egui::FontId::proportional(9.0),
            self.theme.text_tertiary(),
        );
    }

    fn stencil_aperture_pattern(&mut self, ui: &mut egui::Ui) {
        ui.label(
            egui::RichText::new(self.localizer.tr("stencil-paste-pattern"))
                .size(10.5)
                .strong(),
        );
        egui::ComboBox::from_id_salt("stencil-paste-shape")
            .selected_text(self.localizer.tr(self.ui.stencil_paste.shape.key()))
            .show_ui(ui, |ui| {
                for shape in [
                    PasteShape::Rectangle,
                    PasteShape::Rounded,
                    PasteShape::Circle,
                    PasteShape::Obround,
                ] {
                    if ui
                        .selectable_label(
                            self.ui.stencil_paste.shape == shape,
                            self.localizer.tr(shape.key()),
                        )
                        .clicked()
                    {
                        self.ui.stencil_paste.shape = shape;
                    }
                }
            });
        mm_row(
            ui,
            &self.localizer,
            self.theme,
            "stencil-paste-width",
            &mut self.ui.stencil_paste.width_mm,
        );
        if self.ui.stencil_paste.shape != PasteShape::Circle {
            mm_row(
                ui,
                &self.localizer,
                self.theme,
                "stencil-paste-height",
                &mut self.ui.stencil_paste.height_mm,
            );
        }
        if self.ui.stencil_paste.shape == PasteShape::Rounded {
            mm_row(
                ui,
                &self.localizer,
                self.theme,
                "stencil-paste-radius",
                &mut self.ui.stencil_paste.radius_mm,
            );
        }
        if matches!(
            self.ui.stencil_paste.shape,
            PasteShape::Rectangle | PasteShape::Obround
        ) {
            ui.horizontal(|ui| {
                ui.label(self.localizer.tr("stencil-paste-angle"));
                ui.add(
                    egui::DragValue::new(&mut self.ui.stencil_paste.angle_deg)
                        .speed(0.5)
                        .range(-180.0..=180.0)
                        .suffix("°"),
                );
            });
        }
    }

    fn stencil_aperture_compensation(&mut self, ui: &mut egui::Ui) {
        ui.label(
            egui::RichText::new(self.localizer.tr("stencil-paste-compensation"))
                .size(10.5)
                .strong(),
        );
        ui.horizontal(|ui| {
            ui.selectable_value(
                &mut self.ui.stencil_paste.symmetrical,
                true,
                self.localizer.tr("stencil-paste-symmetrical"),
            );
            ui.selectable_value(
                &mut self.ui.stencil_paste.symmetrical,
                false,
                self.localizer.tr("stencil-paste-asymmetrical"),
            );
        });
        if self.ui.stencil_paste.symmetrical {
            mm_row(
                ui,
                &self.localizer,
                self.theme,
                "stencil-paste-compensation-mm",
                &mut self.ui.stencil_paste.compensation_mm,
            );
        } else {
            ui.horizontal(|ui| {
                for (key, value) in [
                    ("stencil-paste-left", &mut self.ui.stencil_paste.left_mm),
                    ("stencil-paste-right", &mut self.ui.stencil_paste.right_mm),
                    ("stencil-paste-up", &mut self.ui.stencil_paste.up_mm),
                    ("stencil-paste-down", &mut self.ui.stencil_paste.down_mm),
                ] {
                    ui.label(self.localizer.tr(key));
                    ui.add(
                        egui::DragValue::new(value)
                            .speed(0.01)
                            .range(-0.5..=0.5)
                            .max_decimals(3)
                            .suffix(" mm"),
                    );
                }
            });
        }
    }

    /// The opening size after the selected compensation.
    fn stencil_opening(&self) -> (f32, f32, f32) {
        let mut width = self.ui.stencil_paste.width_mm;
        let mut height = self.ui.stencil_paste.height_mm;
        let mut radius = self.ui.stencil_paste.radius_mm;
        if self.ui.stencil_paste.symmetrical {
            let compensation = self.ui.stencil_paste.compensation_mm;
            width += compensation * 2.0;
            height += compensation * 2.0;
            radius += compensation;
        } else {
            width += self.ui.stencil_paste.left_mm + self.ui.stencil_paste.right_mm;
            height += self.ui.stencil_paste.up_mm + self.ui.stencil_paste.down_mm;
        }
        (width.max(0.001), height.max(0.001), radius.max(0.0))
    }
}

impl Shell {
    /// Writes the opening into the target paste layer.
    fn apply_stencil_aperture(&mut self) {
        let Some((source_layer, source_object)) = self.paste_source() else {
            self.saved = Some(self.localizer.tr("stencil-paste-no-pad"));
            return;
        };
        let side = self.board.layers[source_layer].side;
        let aperture_code = self.board.layers[source_layer].objects[source_object].aperture;
        let mut positions = self.board.layers[source_layer]
            .objects
            .iter()
            .filter(|object| object.kind == ObjectKind::Flash)
            .filter(|object| {
                self.ui.stencil_paste.scope == PasteScope::Single
                    || object.aperture == aperture_code
            })
            .filter_map(|object| {
                self.board.layers[source_layer]
                    .object_points(object)
                    .first()
                    .copied()
            })
            .collect::<Vec<_>>();
        positions.truncate(if self.ui.stencil_paste.scope == PasteScope::Single {
            1
        } else {
            usize::MAX
        });
        if positions.is_empty() {
            return;
        }
        let (width, height, radius) = self.stencil_opening();
        let shape = self.paste_shape(width, height, radius);
        let before_len = self.board.layers.len();
        let (target, before) = match self.ui.stencil_paste.target {
            Some(index) if self.board.layers[index].kind() == LayerKind::Paste => {
                (index, Some(self.snapshot_layer(index)))
            }
            _ => {
                self.board
                    .push(Layer::new("Stencil_1", LayerKind::Paste, side));
                (before_len, None)
            }
        };
        let code = self.board.layers[target]
            .apertures
            .keys()
            .max()
            .copied()
            .unwrap_or(0)
            + 1;
        self.board.layers[target]
            .apertures
            .insert(code, Aperture { code, shape });
        let shift = if self.ui.stencil_paste.symmetrical {
            (0, 0)
        } else {
            (
                ((self.ui.stencil_paste.right_mm - self.ui.stencil_paste.left_mm) * 1e6) as i64,
                ((self.ui.stencil_paste.up_mm - self.ui.stencil_paste.down_mm) * 1e6) as i64,
            )
        };
        for point in positions {
            let point = Point::new(
                Nm::new(point.x.get() + shift.0),
                Nm::new(point.y.get() + shift.1),
            );
            self.board.layers[target].add_object(ObjectKind::Flash, code, Nm::ZERO, &[point], &[]);
        }
        if let Some(before) = before {
            self.record_layer("paste aperture", before);
        } else {
            self.record_new_layers("paste aperture", before_len);
        }
        self.rebuild();
        self.ui.stencil_paste.target = Some(target);
        self.saved = Some(self.localizer.tr("stencil-paste-created"));
    }

    fn paste_shape(&self, width: f32, height: f32, radius: f32) -> ApertureShape {
        let mm = |value: f32| Nm::new((f64::from(value) * 1e6).round() as i64);
        let rotation = Deg::new(f64::from(self.ui.stencil_paste.angle_deg));
        match self.ui.stencil_paste.shape {
            PasteShape::Circle => ApertureShape::Circle {
                diameter: mm(width),
            },
            PasteShape::Rounded => ApertureShape::RoundedRectangle {
                width: mm(width),
                height: mm(height),
                radius: mm(radius),
                rotation,
            },
            PasteShape::Obround => ApertureShape::Obround {
                width: mm(width),
                height: mm(height),
                rotation,
            },
            PasteShape::Rectangle => ApertureShape::Rectangle {
                width: mm(width),
                height: mm(height),
                rotation,
                corner: CornerStyle::Square,
                mirror: Mirror::None,
                corner_size: Nm::ZERO,
            },
        }
    }
}

/// A millimetre row used by the paste editor.
fn mm_row(ui: &mut egui::Ui, localizer: &Localizer, theme: Theme, key: &str, value: &mut f32) {
    ui.horizontal(|ui| {
        ui.label(
            egui::RichText::new(localizer.tr(key))
                .size(10.5)
                .color(theme.text_secondary()),
        );
        ui.add(
            egui::DragValue::new(value)
                .speed(0.01)
                .range(0.0..=20.0)
                .max_decimals(3)
                .suffix(" mm"),
        );
    });
}
