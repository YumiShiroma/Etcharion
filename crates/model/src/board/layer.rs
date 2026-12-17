//! A layer of the board: its primitives, apertures and bounds.
//!
//! Primitives live in a per-layer arena: a [`GraphicObject`] stores a range into
//! the layer's point buffer instead of owning a `Vec`. A million-object board
//! therefore costs two allocations per layer rather than two million, which is
//! the difference between a board that opens and one that does not.
//!
//! Holes are stored the same way, through a shared hole-point buffer and one
//! range per hole.

use std::collections::BTreeMap;

use crate::drill::DrillTool;
use crate::geometry::{BBox, Point};
use crate::object::{ArcSpec, Extent, GraphicObject};
use crate::units::Nm;

use super::{
    Aperture, ApertureShape, HoleRange, LayerKind, LayerSide, MacroShape, ObjectKind, ObjectSpec,
    Polarity, Ring,
};

/// A layer of the board.
#[derive(Clone, Debug, Default)]
pub struct Layer {
    /// Layer name, usually derived from the file name.
    pub name: String,
    /// The board's own word for the layer.
    pub ty: crate::layer_type::LayerType,
    /// The flash and draw colours.
    pub colors: crate::layer_colour::LayerColors,
    /// Board side.
    pub side: LayerSide,
    /// File polarity.
    pub polarity: Polarity,
    /// Apertures by D-code.
    pub apertures: BTreeMap<u32, Aperture>,
    /// Drill and mill tools by code: plating and hole class.
    ///
    /// Excellon files may mix plated and non-plated tools, so this is per tool
    /// rather than per layer. Other layers leave it empty.
    pub drill_tools: BTreeMap<u32, DrillTool>,
    /// X2 file attributes such as `.FileFunction`, keyed with the leading dot.
    pub attributes: BTreeMap<String, String>,
    /// Physical stack position an exporter wrote as `G04 Layer_Physical_Order=N`.
    ///
    /// Some Gerber writers leave the file name as a plain serial number and put
    /// the copper stack order in a comment; the loader uses it to tell copper
    /// layers apart from mask and silk when the name says nothing.
    pub physical_order: Option<u16>,
    /// Interned X2 object attribute sets. Object ids index this pool; zero
    /// means "no attributes".
    pub attribute_sets: Vec<BTreeMap<String, String>>,
    /// Primitives, in file order.
    pub objects: Vec<GraphicObject>,
    pub(crate) points: Vec<Point>,
    pub(crate) holes: Vec<Point>,
    pub(crate) hole_ranges: Vec<HoleRange>,
    /// Bounds per object, grown by half the stroke width, computed once when
    /// the object is added. Recomputed bounds would cost a full point pass per
    /// query, which is exactly what a million-object board cannot afford.
    pub(crate) object_extents: Vec<Extent>,
    /// Arc hints for region contours, by object index.
    ///
    /// A side table rather than a field on the object: `GraphicObject` is
    /// `Copy` and every edit path passes it around, and a hint is advisory —
    /// dropping one costs a polyline, not correctness.
    pub(crate) region_arcs: BTreeMap<usize, Vec<crate::object::ArcEdge>>,
}

impl Layer {
    /// Creates an empty layer.
    #[must_use]
    pub fn new(name: impl Into<String>, kind: LayerKind, side: LayerSide) -> Self {
        let name = name.into();
        // The name is the only place a file carries its variant, so the
        // constructor reads it: a `F_Paste` file that the coarse classifier
        // calls paste becomes `Paste Mask Top`, not a guessed default.
        let ty = crate::layer_type::LayerType::from_name(&name, kind, side);
        Self::with_type(name, ty, side)
    }

    /// Creates an empty layer with an explicit type.
    #[must_use]
    pub fn with_type(
        name: impl Into<String>,
        ty: crate::layer_type::LayerType,
        side: LayerSide,
    ) -> Self {
        Self {
            name: name.into(),
            colors: crate::layer_colour::LayerColors::default_for(ty),
            ty,
            side,
            ..Self::default()
        }
    }

    /// The coarse bucket this layer belongs to.
    ///
    /// Derived from [`Layer::ty`] so the two can never disagree.
    #[must_use]
    pub const fn kind(&self) -> LayerKind {
        self.ty.kind()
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
        let start = self.points.len();
        self.points.extend_from_slice(points);

        let hole_start = self.hole_ranges.len();
        for hole in holes {
            let hole_offset = self.holes.len();
            self.holes.extend_from_slice(hole);
            self.hole_ranges.push(HoleRange {
                start: hole_offset,
                len: hole.len(),
            });
        }

        let object = GraphicObject {
            kind,
            aperture,
            width,
            start,
            len: points.len(),
            hole_start,
            hole_count: holes.len(),
            clear,
            bounds_index: self.object_extents.len() as u32,
            attributes: 0,
            arc: None,
        };
        if object.len == 0 {
            self.object_extents.push(Extent::default());
        } else {
            self.object_extents.push(Extent::of(points));
        }
        self.objects.push(object);
        object
    }

    /// Records the circles the edges of a region contour followed.
    ///
    /// An out-of-range index is ignored, exactly as `set_arc` ignores one.
    pub fn set_region_arcs(&mut self, index: usize, edges: Vec<crate::object::ArcEdge>) {
        if index < self.objects.len() {
            if edges.is_empty() {
                self.region_arcs.remove(&index);
            } else {
                self.region_arcs.insert(index, edges);
            }
        }
    }

    /// The circles the edges of one region contour followed.
    #[must_use]
    pub fn region_arcs(&self, index: usize) -> &[crate::object::ArcEdge] {
        self.region_arcs.get(&index).map_or(&[], Vec::as_slice)
    }

    /// Records the circle an arc object was sampled from.
    ///
    /// The index is the object's position in the layer. An out-of-range index is
    /// ignored: a caller that has just added the object has the index, and a
    /// caller that has not is not describing this layer.
    pub fn set_arc(&mut self, index: usize, arc: Option<ArcSpec>) {
        if let Some(object) = self.objects.get_mut(index) {
            object.arc = arc;
        }
    }

    /// Returns the points of an object.
    #[must_use]
    pub fn object_points(&self, object: &GraphicObject) -> &[Point] {
        let start = object.start;
        let end = start + object.len;
        self.points.get(start..end).unwrap_or(&[])
    }

    /// Returns the outline rings of an object, placed in board coordinates.
    ///
    /// A flash has no geometry of its own beyond its position: its rings come
    /// from the aperture outline, moved onto that position. Every other kind is
    /// its point run as one ring — a trace or an arc is described by the
    /// centreline, and widening it is the caller's job. A region's holes are
    /// cutouts rather than rings of its outline, so [`Self::object_holes`]
    /// reports them separately.
    #[must_use]
    pub fn object_rings(&self, object: &GraphicObject) -> Vec<Ring> {
        if object.kind == ObjectKind::Flash {
            let Some(centre) = self.object_points(object).first().copied() else {
                return Vec::new();
            };
            let Some(aperture) = self.apertures.get(&object.aperture) else {
                return Vec::new();
            };
            let Some(rings) = aperture.shape.outline() else {
                return Vec::new();
            };
            return rings
                .into_iter()
                .map(|ring| {
                    ring.into_iter()
                        .map(|offset| Point::new(centre.x + offset.x, centre.y + offset.y))
                        .collect()
                })
                .collect();
        }
        let points = self.object_points(object);
        if points.is_empty() {
            return Vec::new();
        }
        vec![points.to_vec()]
    }

    /// Iterates the holes of an object.
    pub fn object_holes<'a>(
        &'a self,
        object: &'a GraphicObject,
    ) -> impl Iterator<Item = &'a [Point]> + 'a {
        let start = object.hole_start;
        let end = start + object.hole_count;
        self.hole_ranges
            .get(start..end)
            .unwrap_or(&[])
            .iter()
            .filter_map(move |range| {
                let from = range.start;
                let to = from + range.len;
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
    /// copying geometry back. The extent arena follows the same rule but only
    /// past the highest index a surviving object still references: an undo that
    /// restores an object appends its extent, so truncating to `len` would leave
    /// the restored record pointing at an extent that no longer exists.
    pub fn truncate_objects(&mut self, len: usize) {
        if len < self.objects.len() {
            self.objects.truncate(len);
            let keep = self
                .objects
                .iter()
                .map(|object| object.bounds_index as usize + 1)
                .max()
                .unwrap_or(0);
            self.object_extents.truncate(keep);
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

        let start = self.points.len();
        self.points.extend_from_slice(points);

        let hole_start = self.hole_ranges.len();
        for hole in holes {
            let offset = self.holes.len();
            self.holes.extend_from_slice(hole);
            self.hole_ranges.push(HoleRange {
                start: offset,
                len: hole.len(),
            });
        }

        let extent = if points.is_empty() {
            Extent::default()
        } else {
            Extent::of(points)
        };

        // A rewrite changes geometry, not identity: the net attributes and the
        // arc hint belong to the object, and a compensation pass that moved or
        // widened it must not strip them. The writer refuses a hint that no
        // longer fits the new points, so keeping it is safe even after a move.
        let preserved = self
            .objects
            .get(index)
            .map_or((0, None), |object| (object.attributes, object.arc));

        let object = GraphicObject {
            kind: spec.kind,
            aperture: spec.aperture,
            width: spec.width,
            start,
            len: points.len(),
            hole_start,
            hole_count: holes.len(),
            clear: spec.clear,
            bounds_index: self.object_extents.len() as u32,
            attributes: preserved.0,
            arc: preserved.1,
        };
        self.object_extents.push(extent);
        self.objects[index] = object;
        // The points are new, so a hint about the old ones would only mislead.
        self.region_arcs.remove(&index);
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
            .and_then(|extent| extent.grown(object.width.get() / 2))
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
        let (min, max) = self.flash_bounds(object.aperture)?;
        let min = Point::new(centre.x + min.x, centre.y + min.y);
        let max = Point::new(centre.x + max.x, centre.y + max.y);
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
            ApertureShape::Rectangle { width, height, .. }
            | ApertureShape::RoundedRectangle { width, height, .. }
            | ApertureShape::Obround { width, height, .. } => {
                (Nm::new(width.get() / 2), Nm::new(height.get() / 2))
            }
            ApertureShape::Donut { .. }
            | ApertureShape::Thermal { .. }
            | ApertureShape::DPack { .. }
            | ApertureShape::HomePlate { .. } => {
                let Some(rings) = aperture.shape.outline() else {
                    return (Nm::ZERO, Nm::ZERO);
                };
                rings
                    .iter()
                    .flatten()
                    .fold((Nm::ZERO, Nm::ZERO), |(x, y), point| {
                        (x.max(point.x.abs()), y.max(point.y.abs()))
                    })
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
    /// Folded from the extents recorded when each object was added, not from
    /// the point pool: `replace_object` appends new points and leaves the old
    /// ones behind, so scanning the pool would report the union of the current
    /// and every previous position. Walking each object's points would be
    /// right but is a full pass per query, and the panel, the film and every
    /// board rule in DFM ask for the layer.
    ///
    /// The result is the geometry, without the half stroke that
    /// [`Self::object_bounds`] adds: a trace is bounded by its polyline.
    #[must_use]
    pub fn bounds(&self) -> Option<BBox> {
        let mut bounds: Option<BBox> = None;
        for object in &self.objects {
            if object.len == 0 {
                continue;
            }
            let Some(bbox) = self
                .object_extents
                .get(object.bounds_index as usize)
                .copied()
                .and_then(Extent::to_bbox)
            else {
                continue;
            };
            bounds = Some(match bounds {
                Some(acc) => acc.union(&bbox),
                None => bbox,
            });
        }
        bounds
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

    /// Inserts `shape` under the next free D-code and returns that code.
    ///
    /// The code is one above the highest in use, so an existing table keeps its
    /// numbering. An empty table starts at 10, the first code above the Gerber
    /// operation codes. A caller that reuses an identical aperture must look
    /// for it first: this method always adds a new code.
    pub fn alloc_aperture(&mut self, shape: ApertureShape) -> u32 {
        super::alloc_aperture(&mut self.apertures, shape)
    }
}
