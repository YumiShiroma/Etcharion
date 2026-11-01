//! The aperture editor.
//!
//! Ported from the Python implementation's dialog: the D-code is chosen, the
//! shape and its parameters are edited on the left, and a live preview of the
//! outline the board pass draws sits on the right. Applying replaces the
//! aperture definition, so every flash of that code follows it in one undo step.

use crate::*;
use etcharion_model::{Aperture, ApertureShape, Deg, Nm};

/// The dashed ghost's colour: a violet no layer or accent uses.
const GHOST: egui::Color32 = egui::Color32::from_rgb(198, 132, 255);

/// Which rows of the editor differ from the shape that was loaded.
#[derive(Copy, Clone, Default)]
pub(crate) struct FieldMarks {
    pub(crate) shape: bool,
    pub(crate) width: bool,
    pub(crate) height: bool,
    pub(crate) radius: bool,
    pub(crate) vertices: bool,
    pub(crate) rotation: bool,
    pub(crate) outline: bool,
}

impl FieldMarks {
    /// Any change at all, for the preview ghost.
    pub(crate) fn any(self) -> bool {
        self.shape
            || self.width
            || self.height
            || self.radius
            || self.vertices
            || self.rotation
            || self.outline
    }
}

/// Splits a closed ring into dash segments in screen space.
///
/// egui has no dashed stroke, and a second colour alone was not enough to tell
/// "as loaded" from "as edited".
fn dashed(points: &[egui::Pos2], dash: f32, gap: f32) -> Vec<[egui::Pos2; 2]> {
    let mut segments = Vec::new();
    if points.len() < 2 {
        return segments;
    }
    let step = dash + gap;
    // The ring is closed: the last pair runs from the final point back to the
    // first, which `windows` alone never yields.
    let mut pairs = points
        .windows(2)
        .map(|pair| (pair[0], pair[1]))
        .collect::<Vec<_>>();
    if let (Some(first), Some(last)) = (points.first(), points.last()) {
        pairs.push((*last, *first));
    }
    for (a, b) in pairs {
        let length = (b - a).length();
        if length <= f32::EPSILON {
            continue;
        }
        let direction = (b - a) / length;
        let mut travelled = 0.0;
        while travelled < length {
            let start = a + direction * travelled;
            let finish = a + direction * (travelled + dash).min(length);
            segments.push([start, finish]);
            travelled += step;
        }
    }
    segments
}

/// The parts of the editor that are not already shell fields.
#[derive(Default)]
pub(crate) struct ApertureState {
    /// D-code being edited.
    pub(crate) code: u32,
    /// Vertices of a custom outline, in millimetres relative to the centre.
    pub(crate) outline: Vec<[f32; 2]>,
    /// Scale applied to the outline with the "Scale" field, in percent.
    pub(crate) outline_scale: f32,
    /// Ring thickness, millimetres.
    pub(crate) thickness_mm: f32,
    /// Inner diameter of a thermal, millimetres.
    pub(crate) inner_mm: f32,
    /// Spokes of a thermal.
    pub(crate) spokes: u32,
    /// Angular width of one spoke, degrees.
    pub(crate) spoke_angle: f32,
    /// Gap between spokes, millimetres.
    pub(crate) gap_mm: f32,
    /// Horizontal gap of a pad grid, millimetres.
    pub(crate) gap_x_mm: f32,
    /// Vertical gap of a pad grid, millimetres.
    pub(crate) gap_y_mm: f32,
    /// Columns of a pad grid.
    pub(crate) columns: u32,
    /// Rows of a pad grid.
    pub(crate) rows: u32,
    /// Cut depth of a home plate, millimetres.
    pub(crate) cut_mm: f32,
    /// Corner treatment of a plain rectangle.
    pub(crate) corner: etcharion_model::CornerStyle,
    /// Mirroring of a plain rectangle.
    pub(crate) mirror: etcharion_model::Mirror,
    /// Which home plate this is.
    pub(crate) plate: etcharion_model::HomePlateVariant,
    /// The shape as it was loaded, so a changed field can say so.
    pub(crate) original: Option<ApertureShape>,
    /// Where "Save library" writes and "Load library" reads.
    pub(crate) library_path: String,
    /// Vertices of the regular polygon.
    pub(crate) vertices: u32,
    /// Counter-clockwise rotation, degrees.
    pub(crate) rotation: f32,
    /// Whether the fields were seeded from the selection.
    pub(crate) seeded: bool,
}

impl Shell {
    /// Opens the editor, seeded from the selected flash when there is one.
    pub(crate) fn open_aperture_editor(&mut self) {
        self.aperture_state.seeded = false;
        self.aperture_state.outline_scale = 100.0;
        if self.aperture_state.library_path.is_empty() {
            self.aperture_state.library_path = "apertures.json".to_owned();
        }
        if self.aperture_state.spokes == 0 {
            self.aperture_state.spokes = 4;
            self.aperture_state.spoke_angle = 45.0;
            self.aperture_state.columns = 3;
            self.aperture_state.rows = 3;
            self.aperture_state.gap_mm = 0.25;
            self.aperture_state.inner_mm = 0.6;
            self.aperture_state.thickness_mm = 0.2;
            self.aperture_state.cut_mm = 0.3;
        }
        self.show_aperture_editor = true;
    }

    /// Draws the window while `show_aperture_editor` is set.
    pub(crate) fn aperture_editor(&mut self, ctx: &egui::Context) {
        let mut open = self.show_aperture_editor;
        let mut close = false;
        egui::Window::new(self.localizer.tr("action-new-aperture"))
            .open(&mut open)
            .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
            .default_width(560.0)
            .resizable(true)
            .show(ctx, |ui| {
                self.seed_aperture();
                ui.horizontal_top(|ui| {
                    ui.vertical(|ui| {
                        ui.set_width(262.0);
                        self.aperture_fields(ui);
                        ui.add_space(10.0);
                        ui.separator();
                        ui.add_space(6.0);
                        self.aperture_actions(ui, &mut close);
                    });
                    ui.separator();
                    ui.vertical(|ui| {
                        self.aperture_preview(ui);
                    });
                });
            });
        self.show_aperture_editor = open && !close;
    }

    /// A layer to edit: the selection's layer, else the active one.
    fn aperture_layer(&self) -> Option<usize> {
        self.selection
            .map(|hit| hit.layer)
            .or(self.active_layer)
            .filter(|index| *index < self.board.layers.len())
    }

    /// Seeds the fields from the selected flash, once per opening.
    fn seed_aperture(&mut self) {
        if self.aperture_state.seeded {
            return;
        }
        self.aperture_state.seeded = true;
        let Some(layer) = self.aperture_layer() else {
            return;
        };
        let selected = self
            .selection
            .filter(|hit| hit.layer == layer)
            .and_then(|hit| self.board.layers[layer].objects.get(hit.object))
            .map(|object| object.aperture);
        // Without a selection the editor still opens on something: the first
        // D-code of the layer, so the fields and the preview are never empty.
        let code = selected.or_else(|| self.board.layers[layer].apertures.keys().next().copied());
        let Some(code) = code else {
            return;
        };
        if let Some(aperture) = self.board.layers[layer].apertures.get(&code).cloned() {
            self.load_aperture(&aperture);
        }
    }

    /// Loads one of the four multi-part families; false when the shape is not one.
    fn load_extra_shape(&mut self, shape: &ApertureShape) -> bool {
        let mm = |value: Nm| value.get() as f32 / 1e6;
        match shape {
            ApertureShape::Donut {
                width,
                height,
                thickness,
                rotation,
            } => {
                self.aperture_shape = ShapeChoice::Donut;
                self.aperture_width_mm = mm(*width);
                self.aperture_height_mm = mm(*height);
                self.aperture_state.thickness_mm = mm(*thickness);
                self.aperture_state.rotation = rotation.get() as f32;
            }
            ApertureShape::Thermal {
                outer,
                inner,
                spokes,
                spoke_angle,
                gap,
                rotation,
            } => {
                self.aperture_shape = ShapeChoice::Thermal;
                self.aperture_width_mm = mm(*outer);
                self.aperture_state.inner_mm = mm(*inner);
                self.aperture_state.spokes = *spokes;
                self.aperture_state.spoke_angle = spoke_angle.get() as f32;
                self.aperture_state.gap_mm = mm(*gap);
                self.aperture_state.rotation = rotation.get() as f32;
            }
            ApertureShape::DPack {
                width,
                height,
                gap_x,
                gap_y,
                columns,
                rows,
                rotation,
            } => {
                self.aperture_shape = ShapeChoice::DPack;
                self.aperture_width_mm = mm(*width);
                self.aperture_height_mm = mm(*height);
                self.aperture_state.gap_x_mm = mm(*gap_x);
                self.aperture_state.gap_y_mm = mm(*gap_y);
                self.aperture_state.columns = *columns;
                self.aperture_state.rows = *rows;
                self.aperture_state.rotation = rotation.get() as f32;
            }
            ApertureShape::HomePlate {
                width,
                height,
                cut,
                rotation,
                variant,
            } => {
                self.aperture_shape = ShapeChoice::HomePlate;
                self.aperture_width_mm = mm(*width);
                self.aperture_height_mm = mm(*height);
                self.aperture_state.cut_mm = mm(*cut);
                self.aperture_state.rotation = rotation.get() as f32;
                self.aperture_state.plate = *variant;
            }
            _ => return false,
        }
        true
    }

    /// Copies an aperture into the dialog fields.
    fn load_aperture(&mut self, aperture: &Aperture) {
        self.aperture_state.code = aperture.code;
        self.aperture_state.original = Some(aperture.shape.clone());
        if self.load_extra_shape(&aperture.shape) {
            return;
        }
        let mm = |value: Nm| value.get() as f32 / 1e6;
        match &aperture.shape {
            ApertureShape::Circle { diameter } => {
                self.aperture_shape = ShapeChoice::Circle;
                self.aperture_width_mm = mm(*diameter);
            }
            ApertureShape::Rectangle {
                width,
                height,
                rotation,
                corner,
                mirror,
                corner_size,
            } => {
                self.aperture_state.corner = *corner;
                self.aperture_state.mirror = *mirror;
                self.aperture_radius_mm = mm(*corner_size);
                self.aperture_shape = ShapeChoice::Rectangle;
                self.aperture_width_mm = mm(*width);
                self.aperture_height_mm = mm(*height);
                self.aperture_state.rotation = rotation.get() as f32;
            }
            ApertureShape::Obround {
                width,
                height,
                rotation,
            } => {
                self.aperture_shape = ShapeChoice::Obround;
                self.aperture_width_mm = mm(*width);
                self.aperture_height_mm = mm(*height);
                self.aperture_state.rotation = rotation.get() as f32;
            }
            ApertureShape::RoundedRectangle {
                width,
                height,
                radius,
                rotation,
            } => {
                self.aperture_shape = ShapeChoice::Rounded;
                self.aperture_width_mm = mm(*width);
                self.aperture_height_mm = mm(*height);
                self.aperture_radius_mm = mm(*radius);
                self.aperture_state.rotation = rotation.get() as f32;
            }
            ApertureShape::Polygon {
                diameter,
                vertices,
                rotation,
            } => {
                self.aperture_shape = ShapeChoice::Polygon;
                self.aperture_width_mm = mm(*diameter);
                self.aperture_state.vertices = *vertices;
                self.aperture_state.rotation = rotation.get() as f32;
            }
            ApertureShape::Outline { points } => {
                self.aperture_shape = ShapeChoice::Outline;
                self.aperture_state.outline_scale = 100.0;
                self.aperture_state.outline = points
                    .iter()
                    .map(|point| [mm(point.x), mm(point.y)])
                    .collect();
            }
            ApertureShape::Donut { .. }
            | ApertureShape::Thermal { .. }
            | ApertureShape::DPack { .. }
            | ApertureShape::HomePlate { .. }
            | ApertureShape::Macro { .. }
            | ApertureShape::Unsupported => {}
        }
    }

    /// The shape the fields describe.
    pub(crate) fn aperture_shape(&self) -> ApertureShape {
        let nm = |value: f32| Nm::new((f64::from(value) * 1e6).round() as i64);
        match self.aperture_shape {
            ShapeChoice::Circle => ApertureShape::Circle {
                diameter: nm(self.aperture_width_mm),
            },
            ShapeChoice::Rectangle => ApertureShape::Rectangle {
                width: nm(self.aperture_width_mm),
                height: nm(self.aperture_height_mm),
                rotation: Deg::new(f64::from(self.aperture_state.rotation)),
                corner: self.aperture_state.corner,
                mirror: self.aperture_state.mirror,
                corner_size: nm(self.aperture_radius_mm),
            },
            ShapeChoice::Obround => ApertureShape::Obround {
                width: nm(self.aperture_width_mm),
                height: nm(self.aperture_height_mm),
                rotation: Deg::new(f64::from(self.aperture_state.rotation)),
            },
            ShapeChoice::Rounded => ApertureShape::RoundedRectangle {
                width: nm(self.aperture_width_mm),
                height: nm(self.aperture_height_mm),
                radius: nm(self.aperture_radius_mm),
                rotation: Deg::new(f64::from(self.aperture_state.rotation)),
            },
            ShapeChoice::Polygon => ApertureShape::Polygon {
                diameter: nm(self.aperture_width_mm),
                vertices: self.aperture_state.vertices.max(3),
                rotation: Deg::new(f64::from(self.aperture_state.rotation)),
            },
            ShapeChoice::Donut => ApertureShape::Donut {
                width: nm(self.aperture_width_mm),
                height: nm(self.aperture_height_mm),
                thickness: nm(self.aperture_state.thickness_mm),
                rotation: Deg::new(f64::from(self.aperture_state.rotation)),
            },
            ShapeChoice::Thermal => ApertureShape::Thermal {
                outer: nm(self.aperture_width_mm),
                inner: nm(self.aperture_state.inner_mm),
                spokes: self.aperture_state.spokes.max(2),
                spoke_angle: Deg::new(f64::from(self.aperture_state.spoke_angle)),
                gap: nm(self.aperture_state.gap_mm),
                rotation: Deg::new(f64::from(self.aperture_state.rotation)),
            },
            ShapeChoice::DPack => ApertureShape::DPack {
                width: nm(self.aperture_width_mm),
                height: nm(self.aperture_height_mm),
                gap_x: nm(self.aperture_state.gap_x_mm),
                gap_y: nm(self.aperture_state.gap_y_mm),
                columns: self.aperture_state.columns.max(1),
                rows: self.aperture_state.rows.max(1),
                rotation: Deg::new(f64::from(self.aperture_state.rotation)),
            },
            ShapeChoice::HomePlate => ApertureShape::HomePlate {
                width: nm(self.aperture_width_mm),
                height: nm(self.aperture_height_mm),
                cut: nm(self.aperture_state.cut_mm),
                rotation: Deg::new(f64::from(self.aperture_state.rotation)),
                variant: self.aperture_state.plate,
            },
            ShapeChoice::Outline => ApertureShape::Outline {
                points: self
                    .aperture_state
                    .outline
                    .iter()
                    .map(|[x, y]| Point::new(nm(*x), nm(*y)))
                    .collect(),
            },
        }
    }

    /// D-code, shape and parameters.
    fn aperture_fields(&mut self, ui: &mut egui::Ui) {
        self.aperture_target(ui);
        self.aperture_parameters(ui);
    }

    /// The D-code and the shape family.
    fn aperture_target(&mut self, ui: &mut egui::Ui) {
        let codes = self
            .aperture_layer()
            .map(|layer| {
                let mut codes = self.board.layers[layer]
                    .apertures
                    .keys()
                    .copied()
                    .collect::<Vec<_>>();
                codes.sort_unstable();
                codes
            })
            .unwrap_or_default();
        let quiet = self.theme.text_tertiary();
        let warn = self.theme.warn();

        ui.horizontal(|ui| {
            ui.add_sized(
                [84.0, 18.0],
                egui::Label::new(
                    egui::RichText::new(self.localizer.tr("panel-dcode"))
                        .size(10.5)
                        .color(quiet),
                ),
            );
            let mut code = self.aperture_state.code;
            egui::ComboBox::from_id_salt("aperture-code")
                .selected_text(if code == 0 {
                    "—".to_owned()
                } else {
                    format!("D{code}")
                })
                .show_ui(ui, |ui| {
                    for candidate in &codes {
                        if ui
                            .selectable_label(*candidate == code, format!("D{candidate}"))
                            .clicked()
                        {
                            code = *candidate;
                        }
                    }
                });
            if code != self.aperture_state.code {
                self.aperture_state.code = code;
                if let Some(layer) = self.aperture_layer()
                    && let Some(aperture) = self.board.layers[layer].apertures.get(&code).cloned()
                {
                    self.load_aperture(&aperture);
                }
            }
        });

        ui.add_space(4.0);
        let previous = self.aperture_shape;
        let changed = self.field_marks().shape;
        ui.horizontal(|ui| {
            ui.add_sized(
                [84.0, 18.0],
                egui::Label::new(
                    egui::RichText::new(self.localizer.tr("aperture-shape"))
                        .size(10.5)
                        .color(if changed { warn } else { quiet }),
                ),
            );
            egui::ComboBox::from_id_salt("aperture-shape")
                .selected_text(self.shape_label(self.aperture_shape))
                .show_ui(ui, |ui| {
                    let choices = [
                        ShapeChoice::Circle,
                        ShapeChoice::Rectangle,
                        ShapeChoice::Obround,
                        ShapeChoice::Polygon,
                        ShapeChoice::Outline,
                        ShapeChoice::Donut,
                        ShapeChoice::Thermal,
                        ShapeChoice::DPack,
                        ShapeChoice::HomePlate,
                    ];
                    let labels = choices.map(|choice| self.shape_label(choice));
                    for (choice, label) in choices.into_iter().zip(labels) {
                        ui.selectable_value(&mut self.aperture_shape, choice, label);
                    }
                });
        });
        // Switching to a custom outline starts from the shape that was there:
        // an empty table would give the user nothing to edit.
        if self.aperture_shape == ShapeChoice::Outline
            && previous != ShapeChoice::Outline
            && self.aperture_state.outline.len() < 3
        {
            self.outline_from_parameters();
            self.aperture_state.outline_scale = 100.0;
        }
    }

    fn outline_from_parameters(&mut self) {
        let half_width = self.aperture_width_mm / 2.0;
        let half_height = if self.aperture_height_mm > 0.0 {
            self.aperture_height_mm / 2.0
        } else {
            half_width
        };
        let half_height = if self.aperture_shape == ShapeChoice::Circle {
            half_width
        } else {
            half_height
        };
        self.aperture_state.outline = vec![
            [-half_width, -half_height],
            [half_width, -half_height],
            [half_width, half_height],
            [-half_width, half_height],
        ];
    }

    /// Which fields differ from the shape that was loaded.
    ///
    /// Per field, not per shape: one changed number must not light up the whole
    /// column.
    pub(crate) fn field_marks(&self) -> FieldMarks {
        let mut marks = FieldMarks::default();
        let Some(original) = self.aperture_state.original.as_ref() else {
            return marks;
        };
        let mm = |value: Nm| value.get() as f32 / 1e6;
        let near = |left: f32, right: f32| (left - right).abs() > 1e-4;
        match original {
            ApertureShape::Circle { diameter } => {
                marks.width = near(mm(*diameter), self.aperture_width_mm);
            }
            ApertureShape::Rectangle {
                width,
                height,
                rotation,
                ..
            }
            | ApertureShape::Obround {
                width,
                height,
                rotation,
            } => {
                marks.width = near(mm(*width), self.aperture_width_mm);
                marks.height = near(mm(*height), self.aperture_height_mm);
                marks.rotation = near(rotation.get() as f32, self.aperture_state.rotation);
            }
            ApertureShape::RoundedRectangle {
                width,
                height,
                radius,
                rotation,
            } => {
                marks.width = near(mm(*width), self.aperture_width_mm);
                marks.height = near(mm(*height), self.aperture_height_mm);
                marks.radius = near(mm(*radius), self.aperture_radius_mm);
                marks.rotation = near(rotation.get() as f32, self.aperture_state.rotation);
            }
            ApertureShape::Polygon {
                diameter,
                vertices,
                rotation,
            } => {
                marks.width = near(mm(*diameter), self.aperture_width_mm);
                marks.vertices = *vertices != self.aperture_state.vertices;
                marks.rotation = near(rotation.get() as f32, self.aperture_state.rotation);
            }
            ApertureShape::Outline { points } => {
                marks.outline = points.len() != self.aperture_state.outline.len()
                    || points
                        .iter()
                        .zip(&self.aperture_state.outline)
                        .any(|(point, vertex)| {
                            near(point.x.get() as f32 / 1e6, vertex[0])
                                || near(point.y.get() as f32 / 1e6, vertex[1])
                        });
            }
            ApertureShape::Donut { .. }
            | ApertureShape::Thermal { .. }
            | ApertureShape::DPack { .. }
            | ApertureShape::HomePlate { .. }
            | ApertureShape::Macro { .. }
            | ApertureShape::Unsupported => {}
        }
        marks.shape =
            std::mem::discriminant(original) != std::mem::discriminant(&self.aperture_shape());
        marks
    }

    /// The localised name of a shape choice.
    fn shape_label(&self, choice: ShapeChoice) -> String {
        self.localizer.tr(match choice {
            ShapeChoice::Circle => "shape-circle",
            ShapeChoice::Rectangle => "shape-rectangle",
            ShapeChoice::Obround => "shape-obround",
            ShapeChoice::Rounded => "shape-rounded",
            ShapeChoice::Polygon => "shape-polygon",
            ShapeChoice::Outline => "shape-outline",
            ShapeChoice::Donut => "aperture-donut",
            ShapeChoice::Thermal => "aperture-thermal",
            ShapeChoice::DPack => "aperture-dpack",
            ShapeChoice::HomePlate => "aperture-homeplate",
        })
    }

    /// The dashed grid behind the preview, with a stronger line every 50 px.
    fn preview_grid(&self, painter: &egui::Painter, rect: egui::Rect) {
        // A grid gives the eye a scale: an aperture is judged against the steps,
        // not against the empty panel.
        let mut x = rect.left() + 10.0;
        while x < rect.right() {
            let major = ((x - rect.left()) / 50.0).fract() < 0.01;
            painter.line_segment(
                [egui::pos2(x, rect.top()), egui::pos2(x, rect.bottom())],
                egui::Stroke::new(
                    0.6,
                    if major {
                        self.theme.panel_stroke()
                    } else {
                        self.theme.field()
                    },
                ),
            );
            x += 10.0;
        }
        let mut y = rect.top() + 10.0;
        while y < rect.bottom() {
            let major = ((y - rect.top()) / 50.0).fract() < 0.01;
            painter.line_segment(
                [egui::pos2(rect.left(), y), egui::pos2(rect.right(), y)],
                egui::Stroke::new(
                    0.6,
                    if major {
                        self.theme.panel_stroke()
                    } else {
                        self.theme.field()
                    },
                ),
            );
            y += 10.0;
        }
        painter.line_segment(
            [
                egui::pos2(rect.center().x, rect.top()),
                egui::pos2(rect.center().x, rect.bottom()),
            ],
            egui::Stroke::new(0.8, self.theme.panel_stroke()),
        );
        painter.line_segment(
            [
                egui::pos2(rect.left(), rect.center().y),
                egui::pos2(rect.right(), rect.center().y),
            ],
            egui::Stroke::new(0.8, self.theme.panel_stroke()),
        );
        painter.rect_stroke(
            rect,
            egui::CornerRadius::same(6),
            egui::Stroke::new(1.0, self.theme.panel_stroke()),
            egui::StrokeKind::Inside,
        );
    }

    /// The preview: the same outline the board pass draws, fitted to a square.
    fn aperture_preview(&mut self, ui: &mut egui::Ui) {
        // The preview fills the column it is given: a fixed square left the rest
        // of the panel empty.
        let available = ui.available_size();
        let (rect, _) = ui.allocate_exact_size(available, egui::Sense::hover());
        let side = rect.width().min(rect.height());
        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, egui::CornerRadius::same(6), self.theme.field());
        self.preview_grid(&painter, rect);
        let edited = self.aperture_shape();
        let Some(rings) = edited.outline() else {
            return;
        };
        let mut extent = (0i64, 0i64);
        let mut originals = Vec::new();
        if let Some(original) = self.aperture_state.original.as_ref()
            && *original != edited
            && let Some(original_rings) = original.outline()
        {
            for ring in &original_rings {
                for point in ring {
                    extent.0 = extent.0.max(point.x.get().abs());
                    extent.1 = extent.1.max(point.y.get().abs());
                }
            }
            originals = original_rings;
        }
        for ring in &rings {
            for point in ring {
                extent.0 = extent.0.max(point.x.get().abs());
                extent.1 = extent.1.max(point.y.get().abs());
            }
        }
        let half = extent.0.max(extent.1).max(1) as f32;
        let scale = (side * 0.5 - 24.0) / half;
        let to_screen = |point: &Point| {
            egui::pos2(
                rect.center().x + point.x.get() as f32 * scale,
                rect.center().y - point.y.get() as f32 * scale,
            )
        };

        // The shape as loaded stays visible as a dashed ghost in the violet
        // nothing else on the canvas uses, so an edit is compared with something.
        for ring in &originals {
            let points = ring.iter().map(to_screen).collect::<Vec<_>>();
            for segment in dashed(&points, 6.0, 4.0) {
                painter.line_segment(segment, egui::Stroke::new(1.4, GHOST));
            }
        }

        let fill = self.theme.accent_soft();
        let stroke = egui::Stroke::new(1.5, self.theme.accent());
        for ring in &rings {
            let points = ring.iter().map(to_screen).collect::<Vec<_>>();
            if points.len() >= 3 {
                painter.add(egui::Shape::convex_polygon(
                    points.clone(),
                    fill,
                    egui::Stroke::NONE,
                ));
                painter.add(egui::Shape::closed_line(points, stroke));
            }
        }
        // A vertex the edit moved is marked, so a hand-drawn outline can be
        // checked corner by corner.
        if self.aperture_shape == ShapeChoice::Outline && self.field_marks().any() {
            for ring in &rings {
                for point in ring {
                    painter.circle_filled(to_screen(point), 2.5, self.theme.accent());
                }
            }
        }

        painter.text(
            egui::pos2(rect.center().x, rect.bottom() - 12.0),
            egui::Align2::CENTER_CENTER,
            format!(
                "{:.3} × {:.3} mm",
                self.aperture_width_mm, self.aperture_height_mm
            ),
            egui::FontId::monospace(10.0),
            self.theme.text_tertiary(),
        );
        if self.field_marks().any() {
            painter.text(
                egui::pos2(rect.left() + 10.0, rect.top() + 12.0),
                egui::Align2::LEFT_CENTER,
                self.localizer.tr("aperture-original"),
                egui::FontId::proportional(10.0),
                self.theme.text_tertiary(),
            );
        }
    }

    /// Apply to the D-code, save to the library and close.
    fn aperture_actions(&mut self, ui: &mut egui::Ui, close: &mut bool) {
        let shape = self.aperture_shape();
        ui.horizontal(|ui| {
            let apply = ui.add(
                egui::Button::new(
                    egui::RichText::new(self.localizer.tr("action-apply")).size(11.5),
                )
                .min_size(egui::vec2(0.0, 26.0)),
            );
            if apply.clicked()
                && let Some(layer) = self.aperture_layer()
                && self.aperture_state.code != 0
            {
                let code = self.aperture_state.code;
                if etcharion_ops::set_aperture_shape(
                    &mut self.board,
                    &mut self.history,
                    layer,
                    code,
                    shape.clone(),
                )
                .is_ok()
                {
                    self.rebuild();
                    *close = true;
                }
            }
            if ui
                .add(
                    egui::Button::new(
                        egui::RichText::new(self.localizer.tr("action-add-library")).size(11.5),
                    )
                    .min_size(egui::vec2(0.0, 26.0)),
                )
                .clicked()
            {
                let name = if self.aperture_name.trim().is_empty() {
                    "Custom pad".to_owned()
                } else {
                    self.aperture_name.trim().to_owned()
                };
                let id = self.add_aperture_item(&name, &shape);
                self.library_selection = Some(id);
            }
        });
        ui.add_space(6.0);
        ui.add(
            egui::TextEdit::singleline(&mut self.aperture_name)
                .hint_text(self.localizer.tr("aperture-name"))
                .desired_width(210.0),
        );

        // The library as a file, so an aperture can leave the project without
        // going through the whole project archive.
        ui.add_space(8.0);
        ui.label(
            egui::RichText::new(self.localizer.tr("aperture-library-file"))
                .size(10.0)
                .color(self.theme.text_tertiary()),
        );
        ui.horizontal(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut self.aperture_state.library_path)
                    .desired_width(160.0),
            );
            if ui.button(self.localizer.tr("aperture-export")).clicked() {
                let path = self.aperture_state.library_path.clone();
                match etcharion_ops::export_apertures_file(&self.board, &path) {
                    Ok(count) => self.saved = Some(format!("{count} apertures → {path}")),
                    Err(error) => self.saved = Some(format!("{path}: {error}")),
                }
            }
            if ui.button(self.localizer.tr("aperture-import")).clicked() {
                let path = self.aperture_state.library_path.clone();
                match etcharion_ops::import_apertures_file(
                    &mut self.board,
                    &mut self.history,
                    &path,
                ) {
                    Ok(count) => self.saved = Some(format!("{count} apertures ← {path}")),
                    Err(error) => self.saved = Some(format!("{path}: {error}")),
                }
            }
        });
        if let Some(note) = &self.saved {
            ui.label(
                egui::RichText::new(note)
                    .size(10.0)
                    .color(self.theme.text_secondary()),
            );
        }
    }
}
