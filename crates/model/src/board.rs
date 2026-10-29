//! Layers, primitives and apertures.
//!
//! Primitives live in a per-layer arena: a [`GraphicObject`] stores a range into
//! the layer's point buffer instead of owning a `Vec`. A million-object board
//! therefore costs two allocations per layer rather than two million, which is
//! the difference between a board that opens and one that does not.
//!
//! Holes are stored the same way, through a shared hole-point buffer and one
//! range per hole.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::geometry::{BBox, Point};
use crate::units::{Deg, Nm};

/// Semantic layer category, used for colour and ordering.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum LayerKind {
    /// Copper, including planes.
    Copper,
    /// Solder mask.
    SolderMask,
    /// Silkscreen.
    Silkscreen,
    /// Paste mask.
    Paste,
    /// Drill or mill data.
    Drill,
    /// Board outline.
    Outline,
    /// Mechanical or documentation layer.
    Mechanical,
    /// Anything the importer could not classify.
    #[default]
    Other,
}

/// Board side of a layer.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum LayerSide {
    /// Top side.
    Top,
    /// Bottom side.
    Bottom,
    /// Inner copper layer.
    Inner,
    /// Not side specific.
    #[default]
    None,
}

/// Gerber file polarity.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Polarity {
    /// Additive image.
    #[default]
    Positive,
    /// Subtractive image.
    Negative,
}

/// Primitive kind stored in a layer.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ObjectKind {
    /// A stroked polyline.
    Trace,
    /// A stroked arc, stored as a sampled polyline.
    Arc,
    /// A filled region with optional holes.
    Region,
    /// An aperture flash.
    Flash,
}

/// One shape produced by an evaluated aperture macro.
#[derive(Clone, Debug, PartialEq)]
pub enum MacroShape {
    /// A circle.
    Circle {
        /// Centre relative to the flash origin.
        centre: Point,
        /// Diameter.
        diameter: Nm,
    },
    /// A rectangle, possibly rotated.
    Rectangle {
        /// Centre relative to the flash origin.
        centre: Point,
        /// Full width.
        width: Nm,
        /// Full height.
        height: Nm,
        /// Counter-clockwise rotation.
        rotation: Deg,
    },
    /// A closed polygon whose points are relative to the flash origin.
    Polygon {
        /// Outline points.
        points: Vec<Point>,
    },
}

/// A closed ring of points, in nanometres.
pub type Ring = Vec<Point>;

/// Aperture shape.
///
/// Every variant except [`ApertureShape::Unsupported`] can be reduced to rings
/// through [`ApertureShape::outline`]; that is the contract the renderer,
/// picking, the writer and the boolean kernel rely on. See ADR 0004.
#[derive(Clone, Debug, PartialEq)]
pub enum ApertureShape {
    /// A circle.
    Circle {
        /// Diameter.
        diameter: Nm,
    },
    /// An axis-aligned rectangle.
    Rectangle {
        /// Full width.
        width: Nm,
        /// Full height.
        height: Nm,
    },
    /// A rectangle with rounded corners.
    RoundedRectangle {
        /// Full width.
        width: Nm,
        /// Full height.
        height: Nm,
        /// Corner radius.
        radius: Nm,
        /// Counter-clockwise rotation.
        rotation: Deg,
    },
    /// A stadium shape.
    Obround {
        /// Full width.
        width: Nm,
        /// Full height.
        height: Nm,
    },
    /// A regular polygon.
    Polygon {
        /// Circumscribed diameter.
        diameter: Nm,
        /// Vertex count.
        vertices: u32,
        /// Counter-clockwise rotation.
        rotation: Deg,
    },
    /// An explicit outline, relative to the flash origin.
    Outline {
        /// Ring points.
        points: Vec<Point>,
    },
    /// An evaluated aperture macro that does not reduce to a canonical shape.
    Macro {
        /// Shapes, relative to the flash origin.
        shapes: Vec<MacroShape>,
    },
    /// A definition this build does not model.
    Unsupported,
}

/// Points used to approximate a full circle.
pub const CIRCLE_SEGMENTS: usize = 64;
/// Points used per rounded corner, including both ends.
pub const CORNER_STEPS: usize = 9;

impl ApertureShape {
    /// Reduces the shape to closed rings.
    ///
    /// Returns `None` for an unsupported shape. The sampling constants are
    /// frozen by ADR 0004 because they decide the bytes of every outline macro.
    #[must_use]
    pub fn outline(&self) -> Option<Vec<Ring>> {
        match self {
            Self::Circle { diameter } => Some(vec![circle_ring(*diameter, 0.0, CIRCLE_SEGMENTS)]),
            Self::Rectangle { width, height } => {
                let half_width = width.get() as f64 / 2.0;
                let half_height = height.get() as f64 / 2.0;
                Some(vec![vec![
                    Point::new(
                        Nm::new((-half_width).round() as i64),
                        Nm::new((-half_height).round() as i64),
                    ),
                    Point::new(
                        Nm::new(half_width.round() as i64),
                        Nm::new((-half_height).round() as i64),
                    ),
                    Point::new(
                        Nm::new(half_width.round() as i64),
                        Nm::new(half_height.round() as i64),
                    ),
                    Point::new(
                        Nm::new((-half_width).round() as i64),
                        Nm::new(half_height.round() as i64),
                    ),
                ]])
            }
            Self::RoundedRectangle {
                width,
                height,
                radius,
                rotation,
            } => Some(vec![rotate_ring(
                rounded_rectangle_ring(*width, *height, *radius),
                rotation.get(),
            )]),
            Self::Obround { width, height } => {
                let radius = Nm::new(width.get().min(height.get()) / 2);
                Some(vec![rounded_rectangle_ring(*width, *height, radius)])
            }
            Self::Polygon {
                diameter,
                vertices,
                rotation,
            } => Some(vec![circle_ring(
                *diameter,
                rotation.get(),
                (*vertices).max(3) as usize,
            )]),
            Self::Outline { points } => {
                if points.len() < 3 {
                    None
                } else {
                    Some(vec![points.clone()])
                }
            }
            Self::Macro { shapes } => {
                let mut rings = Vec::new();
                for shape in shapes {
                    match shape {
                        MacroShape::Circle { centre, diameter } => {
                            let mut ring = circle_ring(*diameter, 0.0, CIRCLE_SEGMENTS);
                            for point in &mut ring {
                                *point = Point::new(point.x + centre.x, point.y + centre.y);
                            }
                            rings.push(ring);
                        }
                        MacroShape::Rectangle {
                            centre,
                            width,
                            height,
                            rotation,
                        } => {
                            let mut ring = rounded_rectangle_ring(*width, *height, Nm::ZERO);
                            let rotated = rotate_ring(ring.clone(), rotation.get());
                            ring.clear();
                            for point in rotated {
                                ring.push(Point::new(point.x + centre.x, point.y + centre.y));
                            }
                            rings.push(ring);
                        }
                        MacroShape::Polygon { points } => {
                            if points.len() >= 3 {
                                rings.push(points.clone());
                            }
                        }
                    }
                }
                if rings.is_empty() { None } else { Some(rings) }
            }
            Self::Unsupported => None,
        }
    }
}

/// Builds a regular polygon ring around the origin.
fn circle_ring(diameter: Nm, rotation_deg: f64, count: usize) -> Ring {
    let radius = diameter.get() as f64 / 2.0;
    let start = rotation_deg.to_radians();
    (0..count)
        .map(|index| {
            let angle = start + std::f64::consts::TAU * index as f64 / count as f64;
            Point::new(
                Nm::new((radius * angle.cos()).round() as i64),
                Nm::new((radius * angle.sin()).round() as i64),
            )
        })
        .collect()
}

/// Builds a rounded rectangle ring in the reference corner order.
fn rounded_rectangle_ring(width: Nm, height: Nm, radius: Nm) -> Ring {
    let half_width = width.get() as f64 / 2.0;
    let half_height = height.get() as f64 / 2.0;
    let radius = radius
        .get()
        .clamp(0, width.get() / 2)
        .clamp(0, height.get() / 2) as f64;

    if radius == 0.0 {
        return vec![
            Point::new(
                Nm::new((-half_width).round() as i64),
                Nm::new((-half_height).round() as i64),
            ),
            Point::new(
                Nm::new(half_width.round() as i64),
                Nm::new((-half_height).round() as i64),
            ),
            Point::new(
                Nm::new(half_width.round() as i64),
                Nm::new(half_height.round() as i64),
            ),
            Point::new(
                Nm::new((-half_width).round() as i64),
                Nm::new(half_height.round() as i64),
            ),
        ];
    }

    let corners = [
        (half_width - radius, -half_height + radius, -90.0_f64),
        (half_width - radius, half_height - radius, 0.0),
        (-half_width + radius, half_height - radius, 90.0),
        (-half_width + radius, -half_height + radius, 180.0),
    ];

    let mut ring = Vec::with_capacity(corners.len() * CORNER_STEPS);
    for (centre_x, centre_y, start) in corners {
        for step in 0..CORNER_STEPS {
            let angle = (start + 90.0 * step as f64 / (CORNER_STEPS - 1) as f64).to_radians();
            ring.push(Point::new(
                Nm::new((centre_x + radius * angle.cos()).round() as i64),
                Nm::new((centre_y + radius * angle.sin()).round() as i64),
            ));
        }
    }
    ring
}

fn rotate_ring(ring: Ring, degrees: f64) -> Ring {
    if degrees == 0.0 {
        return ring;
    }
    let angle = degrees.to_radians();
    let (sin, cos) = angle.sin_cos();
    ring.into_iter()
        .map(|point| {
            let x = point.x.get() as f64;
            let y = point.y.get() as f64;
            Point::new(
                Nm::new((x * cos - y * sin).round() as i64),
                Nm::new((x * sin + y * cos).round() as i64),
            )
        })
        .collect()
}

impl ApertureShape {
    /// Returns the stroke width this aperture implies for a draw.
    ///
    /// A circle draws with its diameter and a rectangle with its diagonal, as
    /// the reference implementation does. Other shapes return zero rather than
    /// inventing a width.
    #[must_use]
    pub fn stroke_width(&self) -> Nm {
        match self {
            Self::Circle { diameter } => *diameter,
            Self::Rectangle { width, height } => {
                let w = width.get() as f64;
                let h = height.get() as f64;
                Nm::new((w.hypot(h) + 0.5) as i64)
            }
            _ => Nm::ZERO,
        }
    }
}

/// An aperture definition from a D-code.
#[derive(Clone, Debug, PartialEq)]
pub struct Aperture {
    /// D-code.
    pub code: u32,
    /// Shape.
    pub shape: ApertureShape,
}

/// One primitive in a layer.
///
/// `start`/`len` index the owning layer's point buffer; `hole_start` and
/// `hole_count` index its hole ranges.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct GraphicObject {
    /// Primitive kind.
    pub kind: ObjectKind,
    /// D-code, or zero when the object does not use an aperture.
    pub aperture: u32,
    /// Stroke width for traces and arcs.
    pub width: Nm,
    /// First point index in the layer buffer.
    pub start: u32,
    /// Number of points.
    pub len: u32,
    /// First hole-range index.
    pub hole_start: u32,
    /// Number of holes.
    pub hole_count: u32,
    /// True when the object was drawn with clear polarity.
    pub clear: bool,
    /// Index into the layer's cached extents.
    pub bounds_index: u32,
    /// Index into the layer's attribute pool plus one; zero means none.
    pub attributes: u32,
}

/// A cached axis-aligned extent.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub struct Extent {
    /// Minimum x.
    pub min_x: i64,
    /// Minimum y.
    pub min_y: i64,
    /// Maximum x.
    pub max_x: i64,
    /// Maximum y.
    pub max_y: i64,
}

impl Extent {
    fn of(points: &[Point], grow: i64) -> Self {
        let mut iter = points.iter();
        let Some(first) = iter.next() else {
            return Self::default();
        };
        let mut extent = Self {
            min_x: first.x.get(),
            min_y: first.y.get(),
            max_x: first.x.get(),
            max_y: first.y.get(),
        };
        for point in iter {
            extent.min_x = extent.min_x.min(point.x.get());
            extent.min_y = extent.min_y.min(point.y.get());
            extent.max_x = extent.max_x.max(point.x.get());
            extent.max_y = extent.max_y.max(point.y.get());
        }
        extent.min_x -= grow;
        extent.min_y -= grow;
        extent.max_x += grow;
        extent.max_y += grow;
        extent
    }

    fn to_bbox(self) -> Option<BBox> {
        if self.min_x > self.max_x {
            return None;
        }
        BBox::new(
            Point::new(Nm::new(self.min_x), Nm::new(self.min_y)),
            Point::new(Nm::new(self.max_x), Nm::new(self.max_y)),
        )
        .ok()
    }
}

/// Everything about an object except its geometry.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct ObjectSpec {
    /// Primitive kind.
    pub kind: ObjectKind,
    /// D-code.
    pub aperture: u32,
    /// Stroke width.
    pub width: Nm,
    /// Clear polarity.
    pub clear: bool,
}

/// A range of hole points in the layer buffer.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
struct HoleRange {
    start: u32,
    len: u32,
}

/// A layer of the board.
#[derive(Clone, Debug, Default)]
pub struct Layer {
    /// Layer name, usually derived from the file name.
    pub name: String,
    /// Semantic category.
    pub kind: LayerKind,
    /// Board side.
    pub side: LayerSide,
    /// File polarity.
    pub polarity: Polarity,
    /// Apertures by D-code.
    pub apertures: BTreeMap<u32, Aperture>,
    /// X2 file attributes such as `.FileFunction`, keyed with the leading dot.
    pub attributes: BTreeMap<String, String>,
    /// Interned X2 object attribute sets. Object ids index this pool; zero
    /// means "no attributes".
    pub attribute_sets: Vec<BTreeMap<String, String>>,
    /// Primitives, in file order.
    pub objects: Vec<GraphicObject>,
    points: Vec<Point>,
    holes: Vec<Point>,
    hole_ranges: Vec<HoleRange>,
    /// Bounds per object, grown by half the stroke width, computed once when
    /// the object is added. Recomputed bounds would cost a full point pass per
    /// query, which is exactly what a million-object board cannot afford.
    object_extents: Vec<Extent>,
}

impl Layer {
    /// Creates an empty layer.
    #[must_use]
    pub fn new(name: impl Into<String>, kind: LayerKind, side: LayerSide) -> Self {
        Self {
            name: name.into(),
            kind,
            side,
            ..Self::default()
        }
    }

    /// Appends a primitive and returns it.
    ///
    /// `holes` are closed rings; each becomes one hole range.
    pub fn add_object(
        &mut self,
        kind: ObjectKind,
        aperture: u32,
        width: Nm,
        points: &[Point],
        holes: &[&[Point]],
    ) -> GraphicObject {
        self.add_object_with_polarity(kind, aperture, width, points, holes, false)
    }

    /// Appends a primitive, recording whether it was drawn with clear polarity.
    pub fn add_object_with_polarity(
        &mut self,
        kind: ObjectKind,
        aperture: u32,
        width: Nm,
        points: &[Point],
        holes: &[&[Point]],
        clear: bool,
    ) -> GraphicObject {
        let start = self.points.len() as u32;
        self.points.extend_from_slice(points);

        let hole_start = self.hole_ranges.len() as u32;
        for hole in holes {
            let hole_offset = self.holes.len() as u32;
            self.holes.extend_from_slice(hole);
            self.hole_ranges.push(HoleRange {
                start: hole_offset,
                len: hole.len() as u32,
            });
        }

        let object = GraphicObject {
            kind,
            aperture,
            width,
            start,
            len: points.len() as u32,
            hole_start,
            hole_count: holes.len() as u32,
            clear,
            bounds_index: self.object_extents.len() as u32,
            attributes: 0,
        };
        if object.len == 0 {
            self.object_extents.push(Extent::default());
        } else {
            self.object_extents
                .push(Extent::of(points, width.get() / 2));
        }
        self.objects.push(object);
        object
    }

    /// Returns the points of an object.
    #[must_use]
    pub fn object_points(&self, object: &GraphicObject) -> &[Point] {
        let start = object.start as usize;
        let end = start + object.len as usize;
        self.points.get(start..end).unwrap_or(&[])
    }

    /// Iterates the holes of an object.
    pub fn object_holes<'a>(
        &'a self,
        object: &'a GraphicObject,
    ) -> impl Iterator<Item = &'a [Point]> + 'a {
        let start = object.hole_start as usize;
        let end = start + object.hole_count as usize;
        self.hole_ranges
            .get(start..end)
            .unwrap_or(&[])
            .iter()
            .filter_map(move |range| {
                let from = range.start as usize;
                let to = from + range.len as usize;
                self.holes.get(from..to)
            })
    }

    /// Stores an attribute set and returns its id, reusing an identical one.
    pub fn intern_attributes(&mut self, attributes: &BTreeMap<String, String>) -> u32 {
        if attributes.is_empty() {
            return 0;
        }
        if let Some(index) = self
            .attribute_sets
            .iter()
            .position(|existing| existing == attributes)
        {
            return index as u32 + 1;
        }
        self.attribute_sets.push(attributes.clone());
        self.attribute_sets.len() as u32
    }

    /// Attaches an attribute set to an object by index.
    pub fn assign_attributes(&mut self, index: usize, attributes: u32) {
        if let Some(object) = self.objects.get_mut(index) {
            object.attributes = attributes;
        }
    }

    /// Returns the attribute set of an object, if it has one.
    #[must_use]
    pub fn object_attributes(&self, object: &GraphicObject) -> Option<&BTreeMap<String, String>> {
        if object.attributes == 0 {
            return None;
        }
        self.attribute_sets.get(object.attributes as usize - 1)
    }

    /// Truncates the object list to `len`, dropping anything appended after it.
    ///
    /// Points stay in the arena, so an undone append can be redone without
    /// copying geometry back.
    pub fn truncate_objects(&mut self, len: usize) {
        if len < self.objects.len() {
            self.objects.truncate(len);
            self.object_extents.truncate(len);
        }
    }

    /// Replaces an object's geometry in place.
    ///
    /// The new points are appended to the layer arena and the object's ranges
    /// are repointed at them. Appending rather than rewriting keeps undo simple:
    /// the old range stays readable, so a snapshot is a copy of the object plus
    /// its points, and restoring it is one more call to this method.
    pub fn replace_object(
        &mut self,
        index: usize,
        spec: ObjectSpec,
        points: &[Point],
        holes: &[&[Point]],
    ) -> Option<GraphicObject> {
        if index >= self.objects.len() {
            return None;
        }

        let start = self.points.len() as u32;
        self.points.extend_from_slice(points);

        let hole_start = self.hole_ranges.len() as u32;
        for hole in holes {
            let offset = self.holes.len() as u32;
            self.holes.extend_from_slice(hole);
            self.hole_ranges.push(HoleRange {
                start: offset,
                len: hole.len() as u32,
            });
        }

        let extent = if points.is_empty() {
            Extent::default()
        } else {
            Extent::of(points, spec.width.get() / 2)
        };

        let object = GraphicObject {
            kind: spec.kind,
            aperture: spec.aperture,
            width: spec.width,
            start,
            len: points.len() as u32,
            hole_start,
            hole_count: holes.len() as u32,
            clear: spec.clear,
            bounds_index: self.object_extents.len() as u32,
            attributes: 0,
        };
        self.object_extents.push(extent);
        self.objects[index] = object;
        Some(object)
    }

    /// Returns the bounds of one object, grown by half its stroke width.
    ///
    /// This is a lookup, not a computation: the extent was recorded when the
    /// object was added.
    #[must_use]
    pub fn object_bounds(&self, object: &GraphicObject) -> Option<BBox> {
        if object.len == 0 {
            return None;
        }
        self.object_extents
            .get(object.bounds_index as usize)
            .copied()
            .and_then(Extent::to_bbox)
    }

    /// Returns the bounds of an object including its aperture.
    ///
    /// [`Self::object_bounds`] only knows the stroke width, so a flash would
    /// collapse to its centre point. Picking and culling need the aperture
    /// extent, which is what this method adds.
    #[must_use]
    pub fn object_bounds_geometry(&self, object: &GraphicObject) -> Option<BBox> {
        if object.kind != ObjectKind::Flash {
            return self.object_bounds(object);
        }

        let centre = *self.object_points(object).first()?;
        let (half_width, half_height) = self.flash_extent(object.aperture);
        let min = Point::new(centre.x - half_width, centre.y - half_height);
        let max = Point::new(centre.x + half_width, centre.y + half_height);
        BBox::new(min, max).ok()
    }

    /// Half extent of the aperture behind a D-code.
    #[must_use]
    pub fn flash_extent(&self, code: u32) -> (Nm, Nm) {
        let Some(aperture) = self.apertures.get(&code) else {
            return (Nm::ZERO, Nm::ZERO);
        };
        match &aperture.shape {
            ApertureShape::Circle { diameter } | ApertureShape::Polygon { diameter, .. } => {
                let half = Nm::new(diameter.get() / 2);
                (half, half)
            }
            ApertureShape::Rectangle { width, height }
            | ApertureShape::RoundedRectangle { width, height, .. }
            | ApertureShape::Obround { width, height } => {
                (Nm::new(width.get() / 2), Nm::new(height.get() / 2))
            }
            ApertureShape::Outline { points } => {
                points.iter().fold((Nm::ZERO, Nm::ZERO), |(x, y), point| {
                    (x.max(point.x.abs()), y.max(point.y.abs()))
                })
            }
            ApertureShape::Macro { shapes } => {
                let mut extent = (Nm::ZERO, Nm::ZERO);
                for shape in shapes {
                    let (x, y) = match shape {
                        MacroShape::Circle { centre, diameter } => {
                            let half = Nm::new(diameter.get() / 2);
                            (centre.x.abs() + half, centre.y.abs() + half)
                        }
                        MacroShape::Rectangle {
                            centre,
                            width,
                            height,
                            ..
                        } => (
                            centre.x.abs() + Nm::new(width.get() / 2),
                            centre.y.abs() + Nm::new(height.get() / 2),
                        ),
                        MacroShape::Polygon { points } => {
                            points.iter().fold((Nm::ZERO, Nm::ZERO), |(x, y), point| {
                                (x.max(point.x.abs()), y.max(point.y.abs()))
                            })
                        }
                    };
                    extent = (extent.0.max(x), extent.1.max(y));
                }
                extent
            }
            ApertureShape::Unsupported => (Nm::ZERO, Nm::ZERO),
        }
    }

    /// Returns the bounds of the whole layer.
    ///
    /// Computed from the objects, not from the point pool: `replace_object`
    /// appends new points and leaves the old ones behind, so scanning the pool
    /// would report the union of the current and every previous position.
    #[must_use]
    pub fn bounds(&self) -> Option<BBox> {
        self.objects
            .iter()
            .filter_map(|object| bounds_of(self.object_points(object)))
            .reduce(|acc, bbox| acc.union(&bbox))
    }

    /// Number of primitives.
    #[must_use]
    pub fn len(&self) -> usize {
        self.objects.len()
    }

    /// Reports whether the layer has no primitives.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.objects.is_empty()
    }
}

/// A parsed patch: a set of layers.
#[derive(Clone, Debug, Default)]
pub struct Board {
    /// Layers in file order.
    pub layers: Vec<Layer>,
    /// Physical stackup, top to bottom.
    pub stackup: crate::stackup::Stackup,
    /// Reusable items carried with the project.
    pub library: crate::library::Library,
    /// Placed components, when the source describes them.
    pub components: Vec<crate::component::Component>,
    /// Coordinate origins. Parsers start at zero, which is the coordinate
    /// system the exporter used.
    pub origins: crate::origins::Origins,
}

impl Board {
    /// Creates an empty board.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds a layer.
    pub fn push(&mut self, layer: Layer) {
        self.layers.push(layer);
    }

    /// Number of placed components.
    #[must_use]
    pub fn component_count(&self) -> usize {
        self.components.len()
    }

    /// Looks up a component by reference.
    #[must_use]
    pub fn component(&self, reference: &str) -> Option<&crate::component::Component> {
        self.components
            .iter()
            .find(|component| component.reference == reference)
    }

    /// Total primitive count across layers.
    #[must_use]
    pub fn object_count(&self) -> usize {
        self.layers.iter().map(Layer::len).sum()
    }

    /// Bounds of the whole board.
    #[must_use]
    pub fn bounds(&self) -> Option<BBox> {
        self.layers
            .iter()
            .filter_map(Layer::bounds)
            .reduce(|acc, bbox| acc.union(&bbox))
    }
}

fn bounds_of(points: &[Point]) -> Option<BBox> {
    let mut iter = points.iter().copied();
    let first = iter.next()?;
    let mut bbox = BBox::from_point(first);
    for point in iter {
        bbox = bbox.union(&BBox::from_point(point));
    }
    Some(bbox)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn point(x: i64, y: i64) -> Point {
        Point::new(Nm::new(x), Nm::new(y))
    }

    #[test]
    fn objects_index_their_points() {
        let mut layer = Layer::new("t", LayerKind::Copper, LayerSide::Top);
        layer.add_object(
            ObjectKind::Trace,
            10,
            Nm::new(100),
            &[point(0, 0), point(1000, 0)],
            &[],
        );
        layer.add_object(ObjectKind::Flash, 10, Nm::ZERO, &[point(500, 500)], &[]);

        assert_eq!(layer.len(), 2);
        assert_eq!(layer.object_points(&layer.objects[0]).len(), 2);
        assert_eq!(layer.object_points(&layer.objects[1]), &[point(500, 500)]);
    }

    #[test]
    fn holes_are_reachable_per_object() {
        let mut layer = Layer::new("t", LayerKind::Copper, LayerSide::Top);
        let ring = [point(0, 0), point(10, 0), point(10, 10), point(0, 10)];
        let hole = [point(2, 2), point(4, 2), point(4, 4)];
        layer.add_object(ObjectKind::Region, 0, Nm::ZERO, &ring, &[&hole]);

        let object = layer.objects[0];
        let holes = layer.object_holes(&object).collect::<Vec<_>>();
        assert_eq!(holes.len(), 1);
        assert_eq!(holes[0], &hole);
    }

    #[test]
    fn moving_an_object_shrinks_the_layer_bounds() {
        let mut layer = Layer::new("F.Cu", super::LayerKind::Copper, super::LayerSide::Top);
        layer.add_object(
            super::ObjectKind::Trace,
            0,
            Nm::new(100_000),
            &[
                Point::new(Nm::ZERO, Nm::ZERO),
                Point::new(Nm::new(10_000_000), Nm::ZERO),
            ],
            &[],
        );
        assert_eq!(layer.bounds().unwrap().width(), Nm::new(10_000_000));

        // Replacing a trace with a shorter one must not keep the old extent.
        layer.replace_object(
            0,
            super::ObjectSpec {
                kind: super::ObjectKind::Trace,
                aperture: 0,
                width: Nm::new(100_000),
                clear: false,
            },
            &[
                Point::new(Nm::ZERO, Nm::ZERO),
                Point::new(Nm::new(2_000_000), Nm::ZERO),
            ],
            &[],
        );
        assert_eq!(layer.bounds().unwrap().width(), Nm::new(2_000_000));
    }

    #[test]
    fn bounds_grow_by_half_the_stroke() {
        let mut layer = Layer::new("t", LayerKind::Copper, LayerSide::Top);
        let object = layer.add_object(
            ObjectKind::Trace,
            10,
            Nm::new(200),
            &[point(0, 0), point(1000, 0)],
            &[],
        );
        let bbox = layer.object_bounds(&object).unwrap();
        assert_eq!(bbox.min(), point(-100, -100));
        assert_eq!(bbox.max(), point(1100, 100));
    }

    #[test]
    fn board_bounds_cover_every_layer() {
        let mut a = Layer::new("a", LayerKind::Copper, LayerSide::Top);
        a.add_object(ObjectKind::Flash, 0, Nm::ZERO, &[point(0, 0)], &[]);
        let mut b = Layer::new("b", LayerKind::Copper, LayerSide::Bottom);
        b.add_object(ObjectKind::Flash, 0, Nm::ZERO, &[point(100, 50)], &[]);

        let mut board = Board::new();
        board.push(a);
        board.push(b);

        assert_eq!(board.object_count(), 2);
        assert_eq!(board.bounds().unwrap().max(), point(100, 50));
    }

    #[test]
    fn empty_boards_have_no_bounds() {
        assert!(Board::new().bounds().is_none());
    }
}
