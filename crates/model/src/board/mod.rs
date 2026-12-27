//! Layers, primitives and apertures.
//!
//! This module holds the vocabulary a board is read into — the layer kind and
//! side, the aperture shapes and the object spec — plus [`Board`] and the order
//! its layers render in. The [`Layer`] itself lives in `layer.rs` with the arena
//! its primitives are stored in: a graphic object names a range in the point
//! buffer instead of owning a `Vec`, so a million-object board costs two
//! allocations per layer rather than two million.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::geometry::{BBox, Point};
#[cfg(test)]
use crate::object::ArcSpec;
use crate::units::{Deg, NM_PER_UM, Nm};

mod layer;

pub use layer::Layer;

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
    /// A closed stroked polygon: an unfilled ring with a stroke width.
    Polygon,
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

/// How a rectangle treats its corners.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub enum CornerStyle {
    /// Sharp corners.
    #[default]
    Square,
    /// Rounded corners.
    Round,
    /// Cut corners.
    Chamfer,
}

/// Which axis a pad is mirrored across.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub enum Mirror {
    /// No mirroring.
    #[default]
    None,
    /// Mirrored across the vertical axis.
    X,
    /// Mirrored across the horizontal axis.
    Y,
}

/// The reference program's five home-plate variants.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub enum HomePlateVariant {
    /// A point on the right edge: both corners are cut back by `cut`.
    #[default]
    Plain,
    /// A notch in the right edge, `cut` deep.
    Inverted,
    /// The point truncated by a flat edge of length `cut`.
    Flat,
    /// The point rounded, with the radius following `cut`.
    Radius,
    /// The notch rounded, with the radius following `cut`.
    RadiusInverted,
}

impl HomePlateVariant {
    /// The deepest cut this variant accepts for a plate of `width` × `height`.
    ///
    /// A point may reach the far edge, so its limit is the width. A flat
    /// truncates the point by `cut`, so the flat cannot be taller than the
    /// plate. A notch stops one nanometre short of the far edge, where its two
    /// halves would meet and the ring would stop being a simple polygon; the
    /// rounded notch also stops one nanometre short of the height, where the
    /// cap's tangent walls would lie on the top and bottom edges.
    #[must_use]
    pub fn cut_limit(self, width: Nm, height: Nm) -> Nm {
        let width = width.get().max(1);
        let height = height.get().max(1);
        match self {
            Self::Plain | Self::Radius => Nm::new(width),
            Self::Flat => Nm::new(width.min(height)),
            Self::Inverted => Nm::new((width - 1).max(0)),
            Self::RadiusInverted => Nm::new((width.min(height) - 1).max(0)),
        }
    }

    /// `cut` pulled into the range this variant accepts for `width` × `height`.
    ///
    /// The body is never wider than the plate, so no variant accepts a cut
    /// below zero or beyond the width; a flat stops at the shorter side, the
    /// notches a nanometre before the far edge, and the rounded notch a
    /// nanometre before the shorter side.
    #[must_use]
    pub fn clamp_cut(self, cut: Nm, width: Nm, height: Nm) -> Nm {
        Nm::new(cut.get().clamp(0, self.cut_limit(width, height).get()))
    }

    /// The largest corner radius a plate of `width` × `height` accepts.
    ///
    /// Half the shorter side is the bound a field can enforce for every
    /// variant. Geometry is narrower than that: a vertex whose adjoining edges
    /// cannot carry the radius stays sharp, so a large value never deforms the
    /// ring or makes it cross itself.
    #[must_use]
    pub fn corner_limit(self, width: Nm, height: Nm) -> Nm {
        Nm::new(width.get().max(1).min(height.get().max(0)) / 2)
    }

    /// `radius` pulled into the range [`Self::corner_limit`] allows.
    #[must_use]
    pub fn clamp_corner_radius(self, radius: Nm, width: Nm, height: Nm) -> Nm {
        Nm::new(
            radius
                .get()
                .clamp(0, self.corner_limit(width, height).get()),
        )
    }
}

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
    /// An axis-aligned rectangle, or a rotated one.
    Rectangle {
        /// Full width.
        width: Nm,
        /// Full height.
        height: Nm,
        /// Counter-clockwise rotation.
        rotation: Deg,
        /// Corner treatment.
        corner: CornerStyle,
        /// Mirroring, which flips a chamfered corner.
        mirror: Mirror,
        /// Corner size for the round and chamfer styles; zero derives it.
        corner_size: Nm,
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
    /// A stadium shape, possibly rotated.
    Obround {
        /// Full width.
        width: Nm,
        /// Full height.
        height: Nm,
        /// Counter-clockwise rotation.
        rotation: Deg,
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
    /// A ring: a pad with a hole, drawn as an annulus of sectors.
    Donut {
        /// Full width.
        width: Nm,
        /// Full height.
        height: Nm,
        /// Ring thickness.
        thickness: Nm,
        /// Counter-clockwise rotation.
        rotation: Deg,
    },
    /// A thermal relief: an annular pad opened by spokes.
    Thermal {
        /// Outer diameter.
        outer: Nm,
        /// Inner diameter.
        inner: Nm,
        /// Number of spokes.
        spokes: u32,
        /// Angular width of one spoke.
        spoke_angle: Deg,
        /// Clearance at the spoke ends.
        gap: Nm,
        /// Counter-clockwise rotation.
        rotation: Deg,
    },
    /// A grid of pads, the reference program's D-pack.
    DPack {
        /// Pad width.
        width: Nm,
        /// Pad height.
        height: Nm,
        /// Horizontal gap between pads.
        gap_x: Nm,
        /// Vertical gap between pads.
        gap_y: Nm,
        /// Columns.
        columns: u32,
        /// Rows.
        rows: u32,
        /// Radius of every pad's corners; zero is square.
        corner: Nm,
        /// Counter-clockwise rotation.
        rotation: Deg,
    },
    /// A rectangle whose right edge carries a point, a notch or a flat.
    HomePlate {
        /// Full width.
        width: Nm,
        /// Full height.
        height: Nm,
        /// Depth of the cut.
        cut: Nm,
        /// Radius of every rounded convex corner; zero is square.
        corner_radius: Nm,
        /// Counter-clockwise rotation.
        rotation: Deg,
        /// Which of the reference's five home plates this is.
        variant: HomePlateVariant,
    },
    /// A definition this build does not model.
    Unsupported,
}

/// Most vertices a polygon aperture may name.
///
/// The aperture families that carry a vertex count — a Gerber `P` aperture and
/// an ODB++ symbol — top out in the low tens; 4 096 is a defensive ceiling over
/// a count that a file can spell and a ring that has to be sampled.
pub const MAX_APERTURE_VERTICES: u32 = 4_096;

/// Points used to approximate a full circle.
pub const CIRCLE_SEGMENTS: usize = 64;
/// Points used per rounded corner, including both ends.
pub const CORNER_STEPS: usize = 9;

/// A length in an aperture definition that cannot be used as a size.
#[derive(Debug, Error, PartialEq, Eq)]
pub enum ApertureError {
    /// A size or thickness was negative.
    #[error("aperture `{key}` is {value} nm; a length cannot be negative")]
    Negative {
        /// Field involved.
        key: &'static str,
        /// Value as the document spelled it, in nanometres.
        value: i64,
    },
    /// A polygon names more vertices than an aperture may sample.
    #[error("aperture polygon has {count} vertices; the limit is {limit}")]
    Vertices {
        /// Count the document stated.
        count: u32,
        /// Largest accepted count.
        limit: u32,
    },
}

impl ApertureShape {
    /// Returns the stroke width this aperture implies for a draw.
    ///
    /// Only a circle has one: it draws with its diameter. Every other shape
    /// sweeps its own ring along the segment and has no single width, so zero
    /// says "use the outline, not a width" rather than inventing a diagonal
    /// that was never on the board.
    #[must_use]
    pub fn stroke_width(&self) -> Nm {
        match self {
            Self::Circle { diameter } => *diameter,
            _ => Nm::ZERO,
        }
    }

    /// The largest corner radius a D-pack pad of `width` × `height` accepts.
    ///
    /// Half the shorter side keeps the arcs of two opposite corners from
    /// overlapping. A pad with no room has a zero limit, so its corners stay
    /// sharp rather than deforming the ring.
    #[must_use]
    pub fn dpack_corner_limit(width: Nm, height: Nm) -> Nm {
        Nm::new(width.get().max(0).min(height.get().max(0)) / 2)
    }

    /// `corner` pulled into the range [`Self::dpack_corner_limit`] allows.
    #[must_use]
    pub fn clamp_dpack_corner(corner: Nm, width: Nm, height: Nm) -> Nm {
        Nm::new(
            corner
                .get()
                .clamp(0, Self::dpack_corner_limit(width, height).get()),
        )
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
pub(crate) struct HoleRange {
    pub(crate) start: usize,
    pub(crate) len: usize,
}

/// Sorts the stack into the default rendering order.
///
/// The order comes from `LayerType::render_rank`, which follows the reference
/// template: silkscreen over paste over mask over the top copper, the bottom
/// copper under the inner layers, the border and the documentation under the
/// copper, the drill data under everything. The sort is stable, so two layers of
/// one type keep the order the importer gave them.
pub fn order_for_render(board: &mut Board) {
    // The template's rank, which is also the order the layer table lists: the
    // top of the stack first. A load starts here and the table may move a row
    // afterwards; the renderer draws the list in reverse and lifts drill data
    // over the artwork, so a hole is visible at any zoom.
    board.layers.sort_by_key(|layer| layer.ty.render_rank());
}

/// Inserts `shape` into an aperture table under the next free D-code.
///
/// Split from [`Layer::alloc_aperture`] for an edit that builds its table on the
/// side and only commits it when the whole command succeeds.
///
/// The first code is 10, the first one above the Gerber operation codes: a table
/// that only holds low codes still starts at 10 rather than reusing a code the
/// format reserves.
pub fn alloc_aperture(apertures: &mut BTreeMap<u32, Aperture>, shape: ApertureShape) -> u32 {
    let code = apertures
        .keys()
        .next_back()
        .copied()
        .map_or(10, |highest| highest.max(9) + 1);
    apertures.insert(code, Aperture { code, shape });
    code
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
    /// Peak working voltage per net name, in volts.
    ///
    /// Empty means no net has a stated voltage and a rule falls back to a
    /// board-wide value. The archive treats a missing `net_voltages` object as
    /// empty, which is the same default an optional `serde(default)` field
    /// gives; a present entry is accepted only when it is a positive, finite
    /// number. Values are keyed by the `.N` name the artwork states, not by an
    /// extractor's transient number.
    pub net_voltages: BTreeMap<String, f64>,
}

/// Why a per-net voltage was refused.
#[derive(Clone, Debug, Error, PartialEq)]
pub enum NetVoltageError {
    /// The net name is empty, so no object could ever match it.
    #[error("a net voltage needs a non-empty net name")]
    EmptyNet,
    /// The value is not a positive, finite number of volts.
    #[error("net `{net}` voltage {value} V is not a positive finite number")]
    Invalid {
        /// Net name involved.
        net: String,
        /// Value as the caller spelled it.
        value: f64,
    },
}

impl Board {
    /// The stated peak voltage of one net, when it has one.
    #[must_use]
    pub fn net_voltage(&self, net: &str) -> Option<f64> {
        self.net_voltages.get(net).copied()
    }

    /// Sets or clears one net's peak voltage.
    ///
    /// `None` removes the entry and returns the board to "unknown". A value
    /// must be positive and finite: zero is not a voltage a clearance table can
    /// use, and an infinite one cannot be serialised into the archive.
    ///
    /// # Errors
    ///
    /// Returns [`NetVoltageError::EmptyNet`] for a blank name and
    /// [`NetVoltageError::Invalid`] for a value that is not positive and finite.
    pub fn set_net_voltage(
        &mut self,
        net: &str,
        volts: Option<f64>,
    ) -> Result<(), NetVoltageError> {
        let net = net.trim();
        if net.is_empty() {
            return Err(NetVoltageError::EmptyNet);
        }
        match volts {
            Some(value) if !value.is_finite() || value <= 0.0 => Err(NetVoltageError::Invalid {
                net: net.to_owned(),
                value,
            }),
            Some(value) => {
                self.net_voltages.insert(net.to_owned(), value);
                Ok(())
            }
            None => {
                self.net_voltages.remove(net);
                Ok(())
            }
        }
    }
}

impl Board {
    /// Creates an empty board.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// The box everything drawn on the board occupies, stroke and aperture
    /// included.
    ///
    /// This is the drawing's size, not the cut job's: a trace counts by its
    /// half stroke and a flash by its aperture, so the answer is the `bounds:`
    /// line `info` prints. [`Self::outline_bounds`] measures the same layers
    /// by their centre lines instead. Empty when no layer holds an object.
    #[must_use]
    pub fn drawing_bounds(&self) -> Option<BBox> {
        self.layers
            .iter()
            .filter_map(|layer| {
                layer
                    .objects
                    .iter()
                    .filter_map(|object| layer.object_bounds_geometry(object))
                    .reduce(|left, right| left.union(&right))
            })
            .reduce(|left, right| left.union(&right))
    }

    /// The box the job is cut to: the union of the outline layers' centre lines.
    ///
    /// [`Layer::bounds`] measures the drawn path, not its stroke, so the answer
    /// is the size an operator gets from the measure tool — a 0.01 mm edge line
    /// around a 191.8 x 172.0 mm panel still reports 191.8 x 172.0 mm. A board
    /// with no outline has no border.
    #[must_use]
    pub fn outline_bounds(&self) -> Option<BBox> {
        self.layers
            .iter()
            .filter(|layer| layer.kind() == crate::LayerKind::Outline)
            .filter_map(Layer::bounds)
            .reduce(|left, right| left.union(&right))
    }

    /// The point a job is datumed at: the lower-left of its outline.
    ///
    /// No import format states a datum - Gerber, ODB++ and IPC-2581 all carry
    /// coordinates in whatever space the CAD used, and a job can sit two hundred
    /// millimetres from that space's zero. The outline is the board, so its
    /// lower-left corner is where an operator expects the origin; a drawing with
    /// no outline falls back to its own bounds.
    #[must_use]
    pub fn datum_corner(&self) -> Option<Point> {
        let bounds = self.outline_bounds().or_else(|| self.bounds())?;
        Some(bounds.min())
    }

    /// The point a freshly parsed job is datumed at on import.
    ///
    /// A job with an outline still takes the lower-left corner of the outline.
    /// A drawing with no outline keeps the file's own zero when its bounds are
    /// centred on it within one micrometre: an exported stencil set carries no
    /// outline layer and its frame is written around the centre, so shifting
    /// it to the lower-left of the frame would move the datum away from the
    /// origin the exporter used. An off-centre drawing with no outline still
    /// falls back to its lower-left corner, as [`Self::datum_corner`] does.
    #[must_use]
    pub fn import_datum(&self) -> Option<Point> {
        if let Some(bounds) = self.outline_bounds() {
            return Some(bounds.min());
        }
        let bounds = self.bounds()?;
        let centre = bounds.centre();
        let centred = |value: Nm| (-NM_PER_UM..=NM_PER_UM).contains(&value.get());
        if centred(centre.x) && centred(centre.y) {
            return Some(Point::ORIGIN);
        }
        Some(bounds.min())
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

#[cfg(test)]
mod tests;
