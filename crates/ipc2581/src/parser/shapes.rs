//! Shapes, contours and user primitives in IPC-2581.

use super::{PolyTarget, State, aperture_for, rectangle_aperture, ring_area};
use crate::{attr, length_attr, point_named};
use etcharion_model::{ApertureShape, Deg, MacroShape, Nm, ObjectKind, Point};
use quick_xml::events::BytesStart;

impl State {
    /// Starts a polygon, cutout, polyline, contour or polygon point.
    pub(super) fn start_shape(&mut self, name: &str, element: &BytesStart<'_>) -> bool {
        match name {
            "Polygon" => {
                self.polygon.clear();
                self.poly_target = PolyTarget::Polygon;
            }
            "Cutout" => {
                self.cutout.clear();
                self.poly_target = PolyTarget::Cutout;
            }
            "Polyline" => {
                self.polyline.clear();
                self.pending_width = None;
                self.poly_target = PolyTarget::Line;
            }
            "Contour" => {
                self.in_contour = true;
                self.contour.clear();
            }
            "PolyBegin" => {
                if let Some(point) = point_named(element, "x", "y", self.scale) {
                    match self.poly_target {
                        PolyTarget::Polygon => self.polygon.push(point),
                        PolyTarget::Cutout => self.cutout.push(point),
                        PolyTarget::Line => self.polyline.push(point),
                    }
                }
            }
            _ => return false,
        }
        true
    }

    /// Handles a shape element inside a dictionary, a user shape or inline.
    pub(super) fn shape_element(&mut self, name: &str, element: &BytesStart<'_>) {
        let shape = primitive_shape(name, element, self.scale);
        if self.in_standard {
            if let Some(id) = self.primitive_id.clone() {
                self.primitives.insert(id, shape);
            }
            return;
        }
        if self.in_user {
            self.user_shape = Some(shape);
            return;
        }
        if self.in_pad {
            self.pad_shape = Some(shape);
            return;
        }
        let point = self
            .feature_location
            .or(self.pad_location)
            .unwrap_or(Point::ORIGIN);
        self.add_loose_flash(&shape, point);
    }

    /// Opens `<EntryUser id="...">`; its shape collects until the end tag.
    pub(super) fn start_user(&mut self, name: &str, element: &BytesStart<'_>) -> bool {
        if name != "EntryUser" {
            return false;
        }
        self.in_user = true;
        self.user_id = attr(element, "id");
        self.user_shape = None;
        self.user_hollow = false;
        self.user_stroke = None;
        self.entry_rings.clear();
        true
    }

    pub(super) fn end_user(&mut self) {
        self.in_user = false;
        let Some(id) = self.user_id.take() else {
            return;
        };
        let shape = if let Some(shape) = self.user_shape.take() {
            if self.user_hollow {
                hollow_shape(shape, self.user_stroke.unwrap_or(Nm::ZERO))
            } else {
                Some(shape)
            }
        } else {
            let rings = std::mem::take(&mut self.entry_rings);
            rings
                .into_iter()
                .max_by_key(|ring| ring_area(ring))
                .filter(|points| points.len() >= 3)
                .map(|points| ApertureShape::Outline { points })
        };
        self.user_hollow = false;
        self.user_stroke = None;
        self.entry_rings.clear();
        if let Some(shape) = shape {
            self.primitives.insert(id, shape);
        }
    }

    pub(super) fn empty_fill_desc(&mut self, empty: &BytesStart<'_>) {
        if self.in_user {
            self.user_hollow = attr(empty, "fillProperty").as_deref() == Some("HOLLOW");
        }
    }

    pub(super) fn empty_user_line_desc(&mut self, empty: &BytesStart<'_>) -> bool {
        if !self.in_user {
            return false;
        }
        self.user_stroke = Some(length_attr(empty, "lineWidth", self.scale));
        true
    }

    /// A `UserPrimitiveRef` either names a pad's shape or a loose feature.
    pub(super) fn empty_user_ref(&mut self, empty: &BytesStart<'_>) {
        let id = attr(empty, "id");
        if self.in_pad {
            self.pad_primitive = id;
            return;
        }
        let Some(shape) = id.and_then(|id| self.primitives.get(&id).cloned()) else {
            return;
        };
        let point = self
            .feature_location
            .or(self.pad_location)
            .unwrap_or(Point::ORIGIN);
        self.add_loose_flash(&shape, point);
    }

    fn add_loose_flash(&mut self, shape: &ApertureShape, point: Point) {
        let Some(layer) = self.layer.as_mut() else {
            return;
        };
        let code = aperture_for(&mut layer.apertures, shape);
        let index = layer.objects.len();
        layer.add_object_with_polarity(ObjectKind::Flash, code, Nm::ZERO, &[point], &[], false);
        self.stats.pads += 1;
        self.name_last_object(index);
    }

    pub(super) fn end_polygon(&mut self) {
        if self.polygon.len() < 3 {
            self.polygon.clear();
            return;
        }
        // Inside a contour a polygon waits for its cutouts: a pour with no
        // clearance swallows every pad above it, so the openings are what makes
        // the copper read as copper.
        let points = std::mem::take(&mut self.polygon);
        if self.in_contour {
            self.contour.push((points, Vec::new()));
            return;
        }
        if self.in_profile {
            self.profile_regions.push(points);
            return;
        }
        self.emit_region(&points, &[]);
    }

    pub(super) fn end_cutout(&mut self) {
        if self.cutout.len() >= 3 && self.in_contour {
            let points = std::mem::take(&mut self.cutout);
            if let Some(last) = self.contour.last_mut() {
                last.1.push(points);
            }
        }
        self.cutout.clear();
    }

    pub(super) fn end_contour(&mut self) {
        self.in_contour = false;
        let contour = std::mem::take(&mut self.contour);
        // Inside a dictionary entry the polygon is the pad's own shape, not
        // copper; its cutouts are the drill, which the pads repeat as `<Hole>`.
        if self.in_standard || self.in_user {
            self.entry_rings
                .extend(contour.into_iter().map(|(points, _)| points));
            return;
        }
        for (points, cutouts) in contour {
            let rings = cutouts.iter().map(Vec::as_slice).collect::<Vec<_>>();
            self.emit_region(&points, &rings);
        }
    }

    /// Turns the outline collected inside an `<EntryStandard>` into a pad shape.
    pub(super) fn end_standard(&mut self) {
        self.in_standard = false;
        let rings = std::mem::take(&mut self.entry_rings);
        let Some(points) = rings.into_iter().max_by_key(|ring| ring_area(ring)) else {
            return;
        };
        if points.len() < 3 {
            return;
        }
        if let Some(id) = self.primitive_id.clone() {
            self.primitives
                .insert(id, ApertureShape::Outline { points });
        }
    }

    /// Adds a filled region, with the cutouts that open it as its rings.
    fn emit_region(&mut self, points: &[Point], rings: &[&[Point]]) {
        let Some(layer) = self.layer.as_mut() else {
            return;
        };
        let index = layer.objects.len();
        layer.add_object_with_polarity(ObjectKind::Region, 0, Nm::ZERO, points, rings, false);
        self.stats.regions += 1;
        self.name_last_object(index);
    }

    pub(super) fn end_polyline(&mut self) {
        if self.polyline.len() >= 2
            && let Some(layer) = self.layer.as_mut()
        {
            let width = self.pending_width.unwrap_or(Nm::new(100_000));
            let index = layer.objects.len();
            layer.add_object_with_polarity(ObjectKind::Trace, 0, width, &self.polyline, &[], false);
            self.stats.traces += 1;
            self.name_last_object(index);
        }
        self.polyline.clear();
    }

    pub(super) fn end_line(&mut self) {
        let (Some(start), Some(end)) = (self.line_start.take(), self.line_end.take()) else {
            return;
        };
        let Some(layer) = self.layer.as_mut() else {
            return;
        };
        let width = self.pending_width.unwrap_or(Nm::new(100_000));
        let index = layer.objects.len();
        layer.add_object_with_polarity(ObjectKind::Trace, 0, width, &[start, end], &[], false);
        self.stats.traces += 1;
        self.name_last_object(index);
    }

    pub(super) fn end_arc(&mut self) {
        let Some((from, to, centre, clockwise)) = self.arc.take() else {
            return;
        };
        let Some(layer) = self.layer.as_mut() else {
            return;
        };
        let width = self.pending_width.unwrap_or(Nm::new(100_000));
        let points = etcharion_model::arc_geometry::sample(centre, from, to, clockwise);
        if points.len() < 2 {
            return;
        }
        let index = layer.objects.len();
        layer.add_object_with_polarity(ObjectKind::Arc, 0, width, &points, &[], false);
        self.stats.traces += 1;
        self.name_last_object(index);
    }
}

/// A standard primitive or inline shape as an aperture.
fn primitive_shape(name: &str, element: &BytesStart<'_>, scale: i64) -> ApertureShape {
    match name {
        "Circle" => ApertureShape::Circle {
            diameter: length_attr(element, "diameter", scale),
        },
        "RectCenter" => rectangle_aperture(element, scale),
        "RectRound" => ApertureShape::RoundedRectangle {
            width: length_attr(element, "width", scale),
            height: length_attr(element, "height", scale),
            radius: length_attr(element, "radius", scale),
            rotation: Deg::ZERO,
        },
        _ => ApertureShape::Obround {
            width: length_attr(element, "width", scale),
            height: length_attr(element, "height", scale),
            rotation: Deg::ZERO,
        },
    }
}

/// A user shape drawn as a hollow stroke is the band between two outlines.
fn hollow_shape(shape: ApertureShape, stroke: Nm) -> Option<ApertureShape> {
    if stroke.get() <= 0 {
        return Some(shape);
    }
    let (outer, inner) = match &shape {
        ApertureShape::Circle { diameter } => (
            ApertureShape::Circle {
                diameter: *diameter + stroke,
            },
            (*diameter > stroke).then(|| ApertureShape::Circle {
                diameter: *diameter - stroke,
            }),
        ),
        ApertureShape::Rectangle {
            width,
            height,
            rotation,
            corner,
            mirror,
            corner_size,
        } => (
            ApertureShape::Rectangle {
                width: *width + stroke,
                height: *height + stroke,
                rotation: *rotation,
                corner: *corner,
                mirror: *mirror,
                corner_size: *corner_size,
            },
            (*width > stroke && *height > stroke).then(|| ApertureShape::Rectangle {
                width: *width - stroke,
                height: *height - stroke,
                rotation: *rotation,
                corner: *corner,
                mirror: *mirror,
                corner_size: *corner_size,
            }),
        ),
        ApertureShape::RoundedRectangle {
            width,
            height,
            radius,
            rotation,
        } => (
            ApertureShape::RoundedRectangle {
                width: *width + stroke,
                height: *height + stroke,
                radius: *radius + Nm::new(stroke.get() / 2),
                rotation: *rotation,
            },
            (*width > stroke && *height > stroke).then(|| ApertureShape::RoundedRectangle {
                width: *width - stroke,
                height: *height - stroke,
                radius: Nm::new((radius.get() - stroke.get() / 2).max(0)),
                rotation: *rotation,
            }),
        ),
        ApertureShape::Obround {
            width,
            height,
            rotation,
        } => (
            ApertureShape::Obround {
                width: *width + stroke,
                height: *height + stroke,
                rotation: *rotation,
            },
            (*width > stroke && *height > stroke).then(|| ApertureShape::Obround {
                width: *width - stroke,
                height: *height - stroke,
                rotation: *rotation,
            }),
        ),
        _ => return Some(shape),
    };
    let Some(inner) = inner else {
        return Some(outer);
    };
    let outer_rings = outer.outline()?;
    let inner_rings = inner.outline()?;
    let (outer_ring, inner_ring) = (outer_rings.first()?, inner_rings.first()?);
    let count = outer_ring.len().min(inner_ring.len());
    if count < 3 {
        return Some(outer);
    }
    let shapes = (0..count)
        .map(|index| {
            let next = (index + 1) % count;
            MacroShape::Polygon {
                points: vec![
                    outer_ring[index],
                    outer_ring[next],
                    inner_ring[next],
                    inner_ring[index],
                ],
            }
        })
        .collect();
    Some(ApertureShape::Macro { shapes })
}
