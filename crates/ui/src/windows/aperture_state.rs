//! The aperture editor's own state.
//!
//! The D-code under edit, the fields behind every row and the numbers the shape
//! was opened with. Kept apart from the window drawing so a file stays a screen
//! long.

use etcharion_model::{ApertureShape, Nm};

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
    /// Corner style or mirroring of a rectangle, or a home plate's cut.
    pub(crate) corner: bool,
}

impl FieldMarks {
    /// Any change at all, for the preview ghost and the actions.
    pub(crate) fn any(self) -> bool {
        self.shape
            || self.width
            || self.height
            || self.radius
            || self.vertices
            || self.rotation
            || self.outline
            || self.corner
    }

    /// How many rows moved, for the section header.
    pub(crate) fn count(self) -> usize {
        [
            self.shape,
            self.width,
            self.height,
            self.radius,
            self.vertices,
            self.rotation,
            self.outline,
            self.corner,
        ]
        .into_iter()
        .filter(|changed| *changed)
        .count()
    }
}

/// The numbers the editor was opened with.
///
/// Kept beside the fields, not read back from [`ApertureShape`], because a row
/// must say "1.500 →" even after the shape family was switched and the old
/// shape no longer has that field.
#[derive(Copy, Clone, Default)]
pub(crate) struct Loaded {
    pub(crate) width: Option<f32>,
    pub(crate) height: Option<f32>,
    pub(crate) radius: Option<f32>,
    pub(crate) rotation: Option<f32>,
    pub(crate) vertices: Option<u32>,
    pub(crate) thickness: Option<f32>,
    pub(crate) inner: Option<f32>,
    pub(crate) spokes: Option<u32>,
    pub(crate) spoke_angle: Option<f32>,
    pub(crate) gap: Option<f32>,
    pub(crate) gap_x: Option<f32>,
    pub(crate) gap_y: Option<f32>,
    pub(crate) columns: Option<u32>,
    pub(crate) rows: Option<u32>,
    pub(crate) cut: Option<f32>,
    /// Radius of a home plate's convex corners, the field added after the cut.
    pub(crate) corner_radius: Option<f32>,
    /// Radius of a D-pack pad's corners, the field added after the grid.
    pub(crate) dpack_corner: Option<f32>,
}

impl Loaded {
    /// Reads every number the shape does have; the rest stay empty.
    pub(crate) fn from_shape(shape: &ApertureShape) -> Self {
        let mm = |value: Nm| value.get() as f32 / 1e6;
        let mut loaded = Self::default();
        match shape {
            ApertureShape::Circle { diameter } => loaded.width = Some(mm(*diameter)),
            ApertureShape::Rectangle {
                width,
                height,
                rotation,
                corner_size,
                ..
            } => {
                loaded.width = Some(mm(*width));
                loaded.height = Some(mm(*height));
                loaded.radius = Some(mm(*corner_size));
                loaded.rotation = Some(rotation.get() as f32);
            }
            ApertureShape::Obround {
                width,
                height,
                rotation,
            } => {
                loaded.width = Some(mm(*width));
                loaded.height = Some(mm(*height));
                loaded.rotation = Some(rotation.get() as f32);
            }
            ApertureShape::RoundedRectangle {
                width,
                height,
                radius,
                rotation,
            } => {
                loaded.width = Some(mm(*width));
                loaded.height = Some(mm(*height));
                loaded.radius = Some(mm(*radius));
                loaded.rotation = Some(rotation.get() as f32);
            }
            ApertureShape::Polygon {
                diameter,
                vertices,
                rotation,
            } => {
                loaded.width = Some(mm(*diameter));
                loaded.vertices = Some(*vertices);
                loaded.rotation = Some(rotation.get() as f32);
            }
            ApertureShape::Donut {
                width,
                height,
                thickness,
                rotation,
            } => {
                loaded.width = Some(mm(*width));
                loaded.height = Some(mm(*height));
                loaded.thickness = Some(mm(*thickness));
                loaded.rotation = Some(rotation.get() as f32);
            }
            ApertureShape::Thermal {
                outer,
                inner,
                spokes,
                spoke_angle,
                gap,
                rotation,
            } => {
                loaded.width = Some(mm(*outer));
                loaded.inner = Some(mm(*inner));
                loaded.spokes = Some(*spokes);
                loaded.spoke_angle = Some(spoke_angle.get() as f32);
                loaded.gap = Some(mm(*gap));
                loaded.rotation = Some(rotation.get() as f32);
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
                loaded.width = Some(mm(*width));
                loaded.height = Some(mm(*height));
                loaded.gap_x = Some(mm(*gap_x));
                loaded.gap_y = Some(mm(*gap_y));
                loaded.columns = Some(*columns);
                loaded.rows = Some(*rows);
                loaded.dpack_corner = Some(mm(*corner));
                loaded.rotation = Some(rotation.get() as f32);
            }
            ApertureShape::HomePlate {
                width,
                height,
                cut,
                corner_radius,
                rotation,
                ..
            } => {
                loaded.width = Some(mm(*width));
                loaded.height = Some(mm(*height));
                loaded.cut = Some(mm(*cut));
                loaded.corner_radius = Some(mm(*corner_radius));
                loaded.rotation = Some(rotation.get() as f32);
            }
            ApertureShape::Outline { .. } => {}
            ApertureShape::Macro { .. } | ApertureShape::Unsupported => {}
        }
        loaded
    }
}

/// The default corner radius of a styled rectangle, in millimetres.
///
/// The model rounds or chamfers a rectangle with `corner_size == 0` by a third
/// of its shorter half-side, which is a sixth of the shorter full side.
pub(crate) fn default_corner_radius_mm(width_mm: f32, height_mm: f32) -> f32 {
    width_mm.max(0.0).min(height_mm.max(0.0)) / 6.0
}

/// The corner size the editor keeps after a corner choice.
///
/// A square rectangle may carry zero as "no corner size"; picking a round or
/// chamfered corner materialises the model's default so the radius field does
/// not stay at zero while the preview already rounds the pad.
pub(crate) fn resolved_corner_radius_mm(
    corner: etcharion_model::CornerStyle,
    radius_mm: f32,
    width_mm: f32,
    height_mm: f32,
) -> f32 {
    if corner != etcharion_model::CornerStyle::Square && radius_mm <= 0.0 {
        default_corner_radius_mm(width_mm, height_mm)
    } else {
        radius_mm
    }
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
    /// Why the cut was clamped, when the last edit moved it to a variant's limit.
    pub(crate) cut_note: Option<String>,
    /// Radius of a home plate's convex corners, millimetres.
    pub(crate) corner_radius_mm: f32,
    /// Why the corner radius was clamped, when the last edit moved it.
    pub(crate) corner_note: Option<String>,
    /// Radius of a D-pack pad's corners, millimetres.
    pub(crate) dpack_corner_mm: f32,
    /// Why the D-pack corner was clamped, when the last edit moved it.
    pub(crate) dpack_corner_note: Option<String>,
    /// Corner treatment of a plain rectangle.
    pub(crate) corner: etcharion_model::CornerStyle,
    /// Mirroring of a plain rectangle.
    pub(crate) mirror: etcharion_model::Mirror,
    /// Which home plate this is.
    pub(crate) plate: etcharion_model::HomePlateVariant,
    /// The shape as it was loaded, so a changed field can say so.
    pub(crate) original: Option<ApertureShape>,
    /// The numbers that shape had, row by row.
    pub(crate) loaded: Loaded,
    /// Whether the library section is unfolded.
    pub(crate) library_open: bool,
    /// Where "Save library" writes and "Load library" reads.
    pub(crate) library_path: String,
    /// Vertices of the regular polygon.
    pub(crate) vertices: u32,
    /// Counter-clockwise rotation, degrees.
    pub(crate) rotation: f32,
    /// Whether the fields were seeded from the selection.
    pub(crate) seeded: bool,
    /// Whether the editor window is open.
    pub(crate) editor_open: bool,
    /// Whether the library manager is open.
    pub(crate) manager_open: bool,
    /// Whether the Gerber import window is open.
    pub(crate) import_open: bool,
    /// State of the library manager.
    pub(crate) manager: super::aperture_library::ApertureLibraryUi,
    /// State of the Gerber import window.
    pub(crate) import: super::aperture_import::ApertureImportUi,
}
