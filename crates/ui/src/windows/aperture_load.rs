//! Reading a D-code into the editor's fields, and comparing them back.
//!
//! Split from the window: this is the half that talks to the model, and the
//! two halving each other keeps both files under the size the style gate wants.

use super::aperture_state::{FieldMarks, Loaded, resolved_corner_radius_mm};
use crate::*;
use etcharion_model::{Aperture, ApertureShape, Deg, Nm};

/// The shape the editor opens on: a styled rectangle normalised, and a legacy
/// rounded rectangle opened as a rectangle with round corners.
fn normalised_for_editor(shape: &ApertureShape) -> ApertureShape {
    let mm = |value: Nm| value.get() as f32 / 1e6;
    match shape {
        ApertureShape::RoundedRectangle {
            width,
            height,
            radius,
            rotation,
        } => ApertureShape::Rectangle {
            width: *width,
            height: *height,
            rotation: *rotation,
            corner: etcharion_model::CornerStyle::Round,
            mirror: etcharion_model::Mirror::None,
            corner_size: *radius,
        },
        ApertureShape::Rectangle {
            width,
            height,
            rotation,
            corner,
            mirror,
            corner_size,
        } => {
            let radius =
                resolved_corner_radius_mm(*corner, mm(*corner_size), mm(*width), mm(*height));
            let corner_size =
                if *corner != etcharion_model::CornerStyle::Square && corner_size.get() <= 0 {
                    Nm::from_mm(f64::from(radius))
                } else {
                    *corner_size
                };
            ApertureShape::Rectangle {
                width: *width,
                height: *height,
                rotation: *rotation,
                corner: *corner,
                mirror: *mirror,
                corner_size,
            }
        }
        other => other.clone(),
    }
}

impl Shell {
    /// Seeds the fields from the selected flash, once per opening.
    ///
    /// A selected object without an aperture — a region, a polygon — is not an
    /// aperture to edit, so the editor opens on the layer's first code instead
    /// of keeping the previous window's choice.
    pub(crate) fn seed_aperture(&mut self) {
        if self.editors.aperture_state.seeded {
            return;
        }
        self.editors.aperture_state.seeded = true;
        let Some(layer) = self.aperture_layer() else {
            self.clear_aperture();
            return;
        };
        let selected = self
            .selection
            .filter(|hit| hit.layer == layer)
            .and_then(|hit| self.board.layers[layer].objects.get(hit.object))
            .map(|object| object.aperture)
            .filter(|code| *code != 0);
        let code = selected
            .filter(|code| self.board.layers[layer].apertures.contains_key(code))
            .or_else(|| self.board.layers[layer].apertures.keys().min().copied());
        let Some(code) = code else {
            self.clear_aperture();
            return;
        };
        if let Some(aperture) = self.board.layers[layer].apertures.get(&code).cloned() {
            self.load_aperture(&aperture);
        }
    }

    /// Puts the fields back to "nothing loaded": no code, no ghost, no marks.
    fn clear_aperture(&mut self) {
        self.editors.aperture_state.code = 0;
        self.editors.aperture_state.original = None;
        self.editors.aperture_state.loaded = Loaded::default();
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
                self.editors.aperture_shape = ShapeChoice::Donut;
                self.editors.aperture_width_mm = mm(*width);
                self.editors.aperture_height_mm = mm(*height);
                self.editors.aperture_state.thickness_mm = mm(*thickness);
                self.editors.aperture_state.rotation = rotation.get() as f32;
            }
            ApertureShape::Thermal {
                outer,
                inner,
                spokes,
                spoke_angle,
                gap,
                rotation,
            } => {
                self.editors.aperture_shape = ShapeChoice::Thermal;
                self.editors.aperture_width_mm = mm(*outer);
                self.editors.aperture_state.inner_mm = mm(*inner);
                self.editors.aperture_state.spokes = *spokes;
                self.editors.aperture_state.spoke_angle = spoke_angle.get() as f32;
                self.editors.aperture_state.gap_mm = mm(*gap);
                self.editors.aperture_state.rotation = rotation.get() as f32;
            }
            ApertureShape::DPack {
                width,
                height,
                gap_x,
                gap_y,
                columns,
                rows,
                corner,
                rotation,
            } => {
                self.editors.aperture_shape = ShapeChoice::DPack;
                self.editors.aperture_width_mm = mm(*width);
                self.editors.aperture_height_mm = mm(*height);
                self.editors.aperture_state.gap_x_mm = mm(*gap_x);
                self.editors.aperture_state.gap_y_mm = mm(*gap_y);
                self.editors.aperture_state.columns = *columns;
                self.editors.aperture_state.rows = *rows;
                self.editors.aperture_state.dpack_corner_mm = mm(*corner);
                self.editors.aperture_state.rotation = rotation.get() as f32;
            }
            ApertureShape::HomePlate {
                width,
                height,
                cut,
                corner_radius,
                rotation,
                variant,
            } => {
                self.editors.aperture_shape = ShapeChoice::HomePlate;
                self.editors.aperture_width_mm = mm(*width);
                self.editors.aperture_height_mm = mm(*height);
                self.editors.aperture_state.cut_mm = mm(*cut);
                self.editors.aperture_state.corner_radius_mm = mm(*corner_radius);
                self.editors.aperture_state.rotation = rotation.get() as f32;
                self.editors.aperture_state.plate = *variant;
            }
            _ => return false,
        }
        true
    }

    /// Copies an aperture into the dialog fields.
    pub(crate) fn load_aperture(&mut self, aperture: &Aperture) {
        self.editors.aperture_state.code = aperture.code;
        self.editors.aperture_state.cut_note = None;
        self.editors.aperture_state.corner_note = None;
        self.editors.aperture_state.dpack_corner_note = None;
        // A file may still carry the separate "rounded rectangle" family; the
        // editor edits it as a rectangle with round corners, which draws the
        // same pad. The original is normalised the same way, so such an
        // aperture does not open as "already changed".
        let mm = |value: Nm| value.get() as f32 / 1e6;
        let normalised = normalised_for_editor(&aperture.shape);
        self.editors.aperture_state.original = Some(normalised.clone());
        self.editors.aperture_state.loaded = Loaded::from_shape(&normalised);
        if self.load_extra_shape(&aperture.shape) {
            return;
        }
        match &normalised {
            ApertureShape::Circle { diameter } => {
                self.editors.aperture_shape = ShapeChoice::Circle;
                self.editors.aperture_width_mm = mm(*diameter);
                self.editors.aperture_state.rotation = 0.0;
            }
            ApertureShape::Rectangle {
                width,
                height,
                rotation,
                corner,
                mirror,
                corner_size,
            } => {
                self.editors.aperture_state.corner = *corner;
                self.editors.aperture_state.mirror = *mirror;
                self.editors.aperture_radius_mm = mm(*corner_size);
                self.editors.aperture_shape = ShapeChoice::Rectangle;
                self.editors.aperture_width_mm = mm(*width);
                self.editors.aperture_height_mm = mm(*height);
                self.editors.aperture_state.rotation = rotation.get() as f32;
            }
            ApertureShape::Obround {
                width,
                height,
                rotation,
            } => {
                self.editors.aperture_shape = ShapeChoice::Obround;
                self.editors.aperture_width_mm = mm(*width);
                self.editors.aperture_height_mm = mm(*height);
                self.editors.aperture_state.rotation = rotation.get() as f32;
            }
            // A file may still carry the separate family; the editor edits it
            // as a rectangle with round corners, which draws the same pad.
            ApertureShape::RoundedRectangle {
                width,
                height,
                radius,
                rotation,
            } => {
                self.editors.aperture_shape = ShapeChoice::Rectangle;
                self.editors.aperture_width_mm = mm(*width);
                self.editors.aperture_height_mm = mm(*height);
                self.editors.aperture_radius_mm = mm(*radius);
                self.editors.aperture_state.corner = etcharion_model::CornerStyle::Round;
                self.editors.aperture_state.rotation = rotation.get() as f32;
            }
            ApertureShape::Polygon {
                diameter,
                vertices,
                rotation,
            } => {
                self.editors.aperture_shape = ShapeChoice::Polygon;
                self.editors.aperture_width_mm = mm(*diameter);
                self.editors.aperture_state.vertices = *vertices;
                self.editors.aperture_state.rotation = rotation.get() as f32;
            }
            ApertureShape::Outline { points } => {
                self.editors.aperture_shape = ShapeChoice::Outline;
                self.editors.aperture_state.outline_scale = 100.0;
                self.editors.aperture_state.outline = points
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
        // A file can carry a cut its variant cannot draw; the field starts at
        // the limit and says why, rather than holding a number the preview
        // silently shrinks. The corner radius is clamped after the cut, because
        // its own limit is measured from the legal cut.
        self.clamp_loaded_cut();
        self.clamp_loaded_corner();
    }

    /// The shape the fields describe.
    pub(crate) fn aperture_shape(&self) -> ApertureShape {
        let nm = |value: f32| Nm::from_mm(f64::from(value));
        match self.editors.aperture_shape {
            ShapeChoice::Circle => ApertureShape::Circle {
                diameter: nm(self.editors.aperture_width_mm),
            },
            ShapeChoice::Rectangle => ApertureShape::Rectangle {
                width: nm(self.editors.aperture_width_mm),
                height: nm(self.editors.aperture_height_mm),
                rotation: Deg::new(f64::from(self.editors.aperture_state.rotation)),
                corner: self.editors.aperture_state.corner,
                mirror: self.editors.aperture_state.mirror,
                corner_size: nm(self.editors.aperture_radius_mm),
            },
            ShapeChoice::Obround => ApertureShape::Obround {
                width: nm(self.editors.aperture_width_mm),
                height: nm(self.editors.aperture_height_mm),
                rotation: Deg::new(f64::from(self.editors.aperture_state.rotation)),
            },
            ShapeChoice::Polygon => ApertureShape::Polygon {
                diameter: nm(self.editors.aperture_width_mm),
                vertices: self.editors.aperture_state.vertices.max(3),
                rotation: Deg::new(f64::from(self.editors.aperture_state.rotation)),
            },
            ShapeChoice::Donut => ApertureShape::Donut {
                width: nm(self.editors.aperture_width_mm),
                height: nm(self.editors.aperture_height_mm),
                thickness: nm(self.editors.aperture_state.thickness_mm),
                rotation: Deg::new(f64::from(self.editors.aperture_state.rotation)),
            },
            ShapeChoice::Thermal => ApertureShape::Thermal {
                outer: nm(self.editors.aperture_width_mm),
                inner: nm(self.editors.aperture_state.inner_mm),
                spokes: self.editors.aperture_state.spokes.max(2),
                spoke_angle: Deg::new(f64::from(self.editors.aperture_state.spoke_angle)),
                gap: nm(self.editors.aperture_state.gap_mm),
                rotation: Deg::new(f64::from(self.editors.aperture_state.rotation)),
            },
            ShapeChoice::DPack => ApertureShape::DPack {
                width: nm(self.editors.aperture_width_mm),
                height: nm(self.editors.aperture_height_mm),
                gap_x: nm(self.editors.aperture_state.gap_x_mm),
                gap_y: nm(self.editors.aperture_state.gap_y_mm),
                columns: self.editors.aperture_state.columns.max(1),
                rows: self.editors.aperture_state.rows.max(1),
                corner: nm(self.editors.aperture_state.dpack_corner_mm),
                rotation: Deg::new(f64::from(self.editors.aperture_state.rotation)),
            },
            ShapeChoice::HomePlate => ApertureShape::HomePlate {
                width: nm(self.editors.aperture_width_mm),
                height: nm(self.editors.aperture_height_mm),
                cut: nm(self.editors.aperture_state.cut_mm),
                corner_radius: nm(self.editors.aperture_state.corner_radius_mm),
                rotation: Deg::new(f64::from(self.editors.aperture_state.rotation)),
                variant: self.editors.aperture_state.plate,
            },
            ShapeChoice::Outline => ApertureShape::Outline {
                points: self
                    .editors
                    .aperture_state
                    .outline
                    .iter()
                    .map(|[x, y]| Point::new(nm(*x), nm(*y)))
                    .collect(),
            },
        }
    }

    /// Lays out the custom outline from the current width, height and angle.
    pub(crate) fn outline_from_parameters(&mut self) {
        let half_width = self.editors.aperture_width_mm / 2.0;
        let half_height = if self.editors.aperture_height_mm > 0.0 {
            self.editors.aperture_height_mm / 2.0
        } else {
            half_width
        };
        let half_height = if self.editors.aperture_shape == ShapeChoice::Circle {
            half_width
        } else {
            half_height
        };
        let angle = self.editors.aperture_state.rotation.to_radians();
        let (sin, cos) = angle.sin_cos();
        let rotate = |x: f32, y: f32| [x * cos - y * sin, x * sin + y * cos];
        self.editors.aperture_state.outline = vec![
            rotate(-half_width, -half_height),
            rotate(half_width, -half_height),
            rotate(half_width, half_height),
            rotate(-half_width, half_height),
        ];
    }

    /// Which fields differ from the shape that was loaded.
    ///
    /// Per field, not per shape: one changed number must not light up the whole
    /// column.
    pub(crate) fn field_marks(&self) -> FieldMarks {
        let mut marks = FieldMarks::default();
        let Some(original) = self.editors.aperture_state.original.as_ref() else {
            return marks;
        };
        let mm = |value: Nm| value.get() as f32 / 1e6;
        let near = |left: f32, right: f32| (left - right).abs() > 1e-4;
        match original {
            ApertureShape::Circle { diameter } => {
                marks.width = near(mm(*diameter), self.editors.aperture_width_mm);
            }
            ApertureShape::Rectangle {
                width,
                height,
                rotation,
                corner,
                mirror,
                corner_size,
            } => {
                marks.width = near(mm(*width), self.editors.aperture_width_mm);
                marks.height = near(mm(*height), self.editors.aperture_height_mm);
                marks.radius = near(mm(*corner_size), self.editors.aperture_radius_mm);
                marks.corner = *corner != self.editors.aperture_state.corner
                    || *mirror != self.editors.aperture_state.mirror;
                marks.rotation = near(rotation.get() as f32, self.editors.aperture_state.rotation);
            }
            ApertureShape::Obround {
                width,
                height,
                rotation,
            } => {
                marks.width = near(mm(*width), self.editors.aperture_width_mm);
                marks.height = near(mm(*height), self.editors.aperture_height_mm);
                marks.rotation = near(rotation.get() as f32, self.editors.aperture_state.rotation);
            }
            ApertureShape::RoundedRectangle {
                width,
                height,
                radius,
                rotation,
            } => {
                marks.width = near(mm(*width), self.editors.aperture_width_mm);
                marks.height = near(mm(*height), self.editors.aperture_height_mm);
                marks.radius = near(mm(*radius), self.editors.aperture_radius_mm);
                marks.rotation = near(rotation.get() as f32, self.editors.aperture_state.rotation);
            }
            ApertureShape::Polygon {
                diameter,
                vertices,
                rotation,
            } => {
                marks.width = near(mm(*diameter), self.editors.aperture_width_mm);
                marks.vertices = *vertices != self.editors.aperture_state.vertices;
                marks.rotation = near(rotation.get() as f32, self.editors.aperture_state.rotation);
            }
            ApertureShape::Outline { points } => {
                marks.outline = points.len() != self.editors.aperture_state.outline.len()
                    || points.iter().zip(&self.editors.aperture_state.outline).any(
                        |(point, vertex)| {
                            near(point.x.get() as f32 / 1e6, vertex[0])
                                || near(point.y.get() as f32 / 1e6, vertex[1])
                        },
                    );
            }
            ApertureShape::HomePlate {
                width,
                height,
                cut,
                corner_radius,
                rotation,
                variant,
            } => {
                marks.width = near(mm(*width), self.editors.aperture_width_mm);
                marks.height = near(mm(*height), self.editors.aperture_height_mm);
                marks.rotation = near(rotation.get() as f32, self.editors.aperture_state.rotation);
                marks.corner = near(mm(*cut), self.editors.aperture_state.cut_mm)
                    || near(
                        mm(*corner_radius),
                        self.editors.aperture_state.corner_radius_mm,
                    )
                    || *variant != self.editors.aperture_state.plate;
            }
            ApertureShape::DPack {
                width,
                height,
                corner,
                ..
            } => {
                marks.width = near(mm(*width), self.editors.aperture_width_mm);
                marks.height = near(mm(*height), self.editors.aperture_height_mm);
                marks.corner = near(mm(*corner), self.editors.aperture_state.dpack_corner_mm);
            }
            ApertureShape::Donut { .. }
            | ApertureShape::Thermal { .. }
            | ApertureShape::Macro { .. }
            | ApertureShape::Unsupported => {}
        }
        marks.shape =
            std::mem::discriminant(original) != std::mem::discriminant(&self.aperture_shape());
        marks
    }
}
