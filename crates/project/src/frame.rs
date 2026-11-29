//! A stencil frame read from its own Gerber file.
//!
//! A frame is tooling: its outline, corners, cutouts and marks are what the
//! stencil is cut around and what the export carries. The file belongs to the
//! frame, not to this program, so it is read where it lies and only its
//! geometry is returned. The file header may name a customer job, so nothing
//! but the drawing leaves this module: the layer is renamed `Frame` and its X2
//! attributes are dropped.
//!
//! The origin of a frame is always its centre. The geometry arrives translated
//! so the middle of its visible extents is `(0, 0)`, and every caller places
//! that centre on the datum it draws or exports from.

use std::io::ErrorKind;
use std::path::Path;

use etcharion_model::{BBox, Layer, LayerKind, LayerSide, Nm, ObjectKind, Point};

/// A frame's drawing, centred on its own origin, and the extents measured when
/// the file was read.
#[derive(Clone, Debug)]
pub struct FrameArtwork {
    /// The contour, its corners and its marks, centred on `(0, 0)`.
    ///
    /// The layer is named `Frame` and carries no file attributes: the header is
    /// not part of the frame.
    pub layer: Layer,
    /// Width of the visible outline in millimetres.
    pub width_mm: f64,
    /// Height of the visible outline in millimetres.
    pub height_mm: f64,
    /// Stroked segments the file draws.
    pub segments: usize,
    /// Arcs the file draws.
    pub arcs: usize,
}

impl FrameArtwork {
    /// The frame's drawing with its centre placed on `centre`.
    ///
    /// The returned layer is a copy: the caller may hand it to a writer without
    /// changing the frame the library keeps.
    #[must_use]
    pub fn layer_at(&self, centre: Point) -> Layer {
        shifted(&self.layer, centre.x.get(), centre.y.get())
    }
}

/// Reads one Gerber file as a stencil frame.
///
/// # Errors
///
/// Returns the reason as a sentence: the file cannot be read (a missing file
/// says so), it is empty, or it is not Gerber.
pub fn read_frame(path: &Path) -> Result<FrameArtwork, String> {
    let bytes = std::fs::read(path).map_err(|error| match error.kind() {
        ErrorKind::NotFound => "cannot read: the file is missing".to_owned(),
        _ => format!("cannot read: {}: {error}", path.display()),
    })?;
    let name = path.file_name().map_or_else(
        || path.display().to_string(),
        |name| name.to_string_lossy().to_string(),
    );
    let parsed = etcharion_gerber::parse(&name, &bytes).map_err(|error| match error {
        etcharion_gerber::GerberError::Empty(_) => "cannot read: the file is empty".to_owned(),
        other => format!("not Gerber: {other}"),
    })?;
    let Some(bounds) = outline_bounds(&parsed.layer) else {
        return Err(format!("not Gerber: {name} has no drawing commands"));
    };
    let centre = bounds.centre();
    let layer = shifted(&parsed.layer, -centre.x.get(), -centre.y.get());
    let mut segments = 0;
    let mut arcs = 0;
    for object in &parsed.layer.objects {
        if object.kind == ObjectKind::Arc {
            arcs += 1;
        } else {
            segments += object.len.saturating_sub(1);
        }
    }
    Ok(FrameArtwork {
        layer,
        width_mm: millimetres(bounds.width()),
        height_mm: millimetres(bounds.height()),
        segments,
        arcs,
    })
}

/// The extents of what the file draws, stroke and aperture included.
///
/// [`Layer::bounds`] measures centrelines, which would report a stroked
/// rectangle a line-width smaller than the sheet it describes. A frame's size is
/// the size of its visible outline.
fn outline_bounds(layer: &Layer) -> Option<BBox> {
    layer
        .objects
        .iter()
        .filter_map(|object| layer.object_bounds_geometry(object))
        .reduce(|left, right| left.union(&right))
}

/// Copies a layer's drawing, moved by `(dx, dy)` nanometres.
///
/// Only the geometry, apertures and arc hints are copied. The layer's name,
/// board type, side and attribute sets are not, so a header that names a
/// customer job cannot leave with the frame.
fn shifted(source: &Layer, dx: i64, dy: i64) -> Layer {
    let mut layer = Layer::new("Frame", LayerKind::Outline, LayerSide::None);
    layer.apertures = source.apertures.clone();
    for object in &source.objects {
        let points = source
            .object_points(object)
            .iter()
            .map(|point| Point::new(Nm::new(point.x.get() + dx), Nm::new(point.y.get() + dy)))
            .collect::<Vec<_>>();
        let holes = source
            .object_holes(object)
            .map(|hole| {
                hole.iter()
                    .map(|point| {
                        Point::new(Nm::new(point.x.get() + dx), Nm::new(point.y.get() + dy))
                    })
                    .collect::<Vec<_>>()
            })
            .collect::<Vec<_>>();
        let borrowed = holes.iter().map(Vec::as_slice).collect::<Vec<_>>();
        layer.add_object_with_polarity(
            object.kind,
            object.aperture,
            object.width,
            &points,
            &borrowed,
            object.clear,
        );
        let index = layer.objects.len() - 1;
        layer.set_arc(index, object.arc);
    }
    layer
}

fn millimetres(nm: Nm) -> f64 {
    nm.get() as f64 / 1_000_000.0
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A rectangle 10 × 6 mm drawn with a 0.1 mm line, plus a semicircle.
    const FRAME: &str = "\
%FSLAX46Y46*%
%MOMM*%
%LN CUSTOMER-JOB*%
%TF.FileFunction,Other,Frame*%
%ADD10C,0.100000*%
D10*
X0Y0D02*
G01*
X10000000Y0D01*
X10000000Y6000000D01*
X0Y6000000D01*
X0Y0D01*
M02*
";

    /// A single semicircle inside a frame's sheet.
    const ARC: &str = "\
%FSLAX46Y46*%
%MOMM*%
%ADD10C,0.100000*%
D10*
X2000000Y3000000D02*
G75*
G03*
X4000000Y3000000I3000000J3000000D01*
M02*
";

    fn write(dir: &tempfile::TempDir, name: &str, text: &str) -> std::path::PathBuf {
        let path = dir.path().join(name);
        std::fs::write(&path, text).expect("the synthetic file is written");
        path
    }

    #[test]
    fn a_frame_arrives_centred_on_its_own_origin() {
        let dir = tempfile::tempdir().unwrap();
        let path = write(&dir, "frame.gbr", FRAME);
        let frame = read_frame(&path).expect("the synthetic Gerber reads");
        // 10 mm plus half a line on each side.
        assert!((frame.width_mm - 10.1).abs() < 1e-9);
        assert!((frame.height_mm - 6.1).abs() < 1e-9);
        assert_eq!(frame.segments, 4);
        assert_eq!(frame.arcs, 0);
        let bounds = frame.layer.bounds().expect("the layer has bounds");
        let centre = bounds.centre();
        assert!(centre.x.get().abs() <= 1, "{centre:?} is not centred");
        assert!(centre.y.get().abs() <= 1, "{centre:?} is not centred");
    }

    #[test]
    fn an_arc_is_counted_as_an_arc() {
        let dir = tempfile::tempdir().unwrap();
        let path = write(&dir, "arc.gbr", ARC);
        let frame = read_frame(&path).expect("the synthetic Gerber reads");
        assert_eq!(frame.arcs, 1);
        assert_eq!(frame.segments, 0);
    }

    #[test]
    fn the_header_never_leaves_with_the_frame() {
        let dir = tempfile::tempdir().unwrap();
        let path = write(&dir, "frame.gbr", FRAME);
        let frame = read_frame(&path).expect("the synthetic Gerber reads");
        assert_eq!(frame.layer.name, "Frame");
        assert!(frame.layer.attributes.is_empty());
        assert!(frame.layer.attribute_sets.is_empty());
        let text = format!("{:?}", frame.layer);
        assert!(!text.contains("CUSTOMER-JOB"));
    }

    #[test]
    fn placing_the_frame_moves_its_centre_and_nothing_else() {
        let dir = tempfile::tempdir().unwrap();
        let path = write(&dir, "frame.gbr", FRAME);
        let frame = read_frame(&path).expect("the synthetic Gerber reads");
        let centre = Point::new(Nm::new(5_000_000), Nm::new(-2_000_000));
        let placed = frame.layer_at(centre);
        let bounds = outline_bounds(&placed).expect("the placed layer has bounds");
        assert_eq!(bounds.centre(), centre);
        assert!((millimetres(bounds.width()) - frame.width_mm).abs() < 1e-9);
    }

    #[test]
    fn a_missing_file_says_why() {
        let dir = tempfile::tempdir().unwrap();
        let error = read_frame(&dir.path().join("absent.gbr")).expect_err("nothing is there");
        assert_eq!(error, "cannot read: the file is missing");
    }

    #[test]
    fn an_empty_file_says_why() {
        let dir = tempfile::tempdir().unwrap();
        let path = write(&dir, "empty.gbr", "");
        let error = read_frame(&path).expect_err("nothing is drawn");
        assert!(error.contains("empty"), "{error}");
    }

    #[test]
    fn text_that_is_not_gerber_says_why() {
        let dir = tempfile::tempdir().unwrap();
        let path = write(&dir, "notes.txt", "this is not a drawing\n");
        let error = read_frame(&path).expect_err("nothing is drawn");
        assert!(error.starts_with("not Gerber"), "{error}");
    }
}
