//! Canonical PCB fabrication model: units, geometry, layers, objects, apertures,
//! stackup and components.
//!
//! Every other crate treats this one as the single source of truth. It depends
//! on nothing but `serde` and `thiserror`, so it can be reused by the CLI,
//! tests and native kernels without pulling in a renderer or a parser.
//!
//! Coordinates are integer nanometres. Floating point is accepted only at the
//! boundaries and rounded once.

#![forbid(unsafe_code)]
#![warn(missing_docs)]
#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used, clippy::panic))]

mod aperture;
pub mod arc_geometry;
pub mod board;
pub mod component;
pub mod drill;
pub mod geometry;
pub mod import;
pub mod json;
pub mod layer_colour;
mod layer_merge;
mod layer_theme;
mod layer_type;
pub mod library;
mod mirror;
pub mod net;
mod object;
pub mod origins;
mod rotation;
pub mod stackup;
pub mod stroke_font;
pub mod units;

pub use board::{
    Aperture, ApertureError, ApertureShape, Board, CIRCLE_SEGMENTS, CornerStyle, HomePlateVariant,
    Layer, LayerKind, LayerSide, MAX_APERTURE_VERTICES, MacroShape, Mirror, NetVoltageError,
    ObjectKind, ObjectSpec, Polarity, Ring, alloc_aperture, order_for_render,
};
pub use component::{Component, ComponentPin};
pub use drill::{DrillKind, DrillTool, HoleKind, Plating};
pub use geometry::{BBox, GeometryError, Point, circle_ring, ellipse_ring, ellipse_segments};
pub use layer_colour::{ColourSlot, LayerColors};
pub use layer_theme::LayerTheme;
pub use layer_type::LayerType;
pub use library::{Library, LibraryItem, LibraryKind};
pub use net::NetSource;
pub use object::{ArcEdge, ArcSpec, Extent, GraphicObject};
pub use origins::{OriginKind, Origins};
pub use stackup::{Stackup, StackupIssue, StackupKind, StackupLayer, StackupRow, layer_elevation};
pub use units::{Deg, NM_PER_INCH, NM_PER_MM, NM_PER_UM, Nm};
