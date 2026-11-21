//! Filled shapes placed as regions.
//!
//! Text and drawn polygons arrive as outlines with holes; both land on a layer
//! as region objects in one commit, so a whole word is one undo step.

use super::*;
use etcharion_model::ArcSpec;

/// Appends filled regions in one commit and returns how many were added.
///
/// The commit records the appended objects and the layer's previous length, so
/// nothing is copied: a word on a 44 000-object layer costs one object per
/// contour.
///
/// # Errors
///
/// Returns [`EditError::NoLayer`] when the layer is missing.
pub fn add_regions(
    board: &mut Board,
    history: &mut History,
    layer_index: usize,
    shapes: &[(Vec<Point>, Vec<Vec<Point>>)],
    label: &str,
) -> Result<usize, EditError> {
    let layer = board
        .layers
        .get(layer_index)
        .ok_or(EditError::NoLayer(layer_index))?;
    if shapes.is_empty() {
        return Ok(0);
    }
    let base_len = layer.objects.len();
    let mut added = Vec::with_capacity(shapes.len());
    let layer = &mut board.layers[layer_index];
    for (outer, holes) in shapes {
        let hole_rings = holes.iter().map(Vec::as_slice).collect::<Vec<_>>();
        let object = layer.add_object(ObjectKind::Region, 0, Nm::ZERO, outer, &hole_rings);
        added.push(Added {
            layer: layer_index,
            object,
            points: outer.clone(),
            holes: holes.clone(),
        });
    }
    let count = added.len();
    history.push(Commit {
        label: label.to_owned(),
        base_len: vec![(layer_index, base_len)],
        added,
        ..Commit::default()
    });
    Ok(count)
}

/// Appends a stroked polyline in one commit.
///
/// The contour drawing mode places a closed frame this way: a line along the
/// points instead of a filled region.
///
/// # Errors
///
/// Returns [`EditError::NoLayer`] when the layer is missing.
pub fn add_trace(
    board: &mut Board,
    history: &mut History,
    layer_index: usize,
    points: &[Point],
    width: Nm,
    aperture: Option<u32>,
) -> Result<usize, EditError> {
    let layer = board
        .layers
        .get(layer_index)
        .ok_or(EditError::NoLayer(layer_index))?;
    if points.len() < 2 {
        return Ok(0);
    }
    // A trace drawn with a pad's aperture keeps that D-code: the file then
    // reads the stroke exactly like the pad's own copper. A code the layer does
    // not own falls back to a circle of the chosen width.
    let chosen = aperture.filter(|code| layer.apertures.contains_key(code));
    let base_len = layer.objects.len();
    let layer = &mut board.layers[layer_index];
    let code = chosen.unwrap_or_else(|| trace_aperture(layer, width));
    let object = layer.add_object(ObjectKind::Trace, code, width, points, &[]);
    history.push(Commit {
        label: "add trace".to_owned(),
        base_len: vec![(layer_index, base_len)],
        added: vec![Added {
            layer: layer_index,
            object,
            points: points.to_vec(),
            holes: Vec::new(),
        }],
        ..Commit::default()
    });
    Ok(1)
}

/// The D-code a trace of this width uses.
///
/// An existing circle of the same diameter is reused, so a drawn trace reads
/// like the traces around it — same D-code, same shape — instead of an
/// aperture-less object. A new code follows the highest one on the layer.
fn trace_aperture(layer: &mut Layer, width: Nm) -> u32 {
    let circle = etcharion_model::ApertureShape::Circle { diameter: width };
    if let Some((code, _)) = layer
        .apertures
        .iter()
        .find(|(_, aperture)| aperture.shape == circle)
    {
        return *code;
    }
    let code = layer
        .apertures
        .keys()
        .copied()
        .filter(|code| *code >= 10)
        .max()
        .map_or(10, |code| code + 1);
    layer.apertures.insert(
        code,
        etcharion_model::Aperture {
            code,
            shape: circle,
        },
    );
    code
}

/// Appends one closed stroked polygon in a single commit.
///
/// The ring is stored without a repeated first point; every reader closes it.
///
/// # Errors
///
/// Returns [`EditError::NoLayer`] when the layer is missing.
pub fn add_polygon(
    board: &mut Board,
    history: &mut History,
    layer_index: usize,
    ring: &[Point],
    width: Nm,
    aperture: Option<u32>,
) -> Result<usize, EditError> {
    let layer = board
        .layers
        .get(layer_index)
        .ok_or(EditError::NoLayer(layer_index))?;
    if ring.len() < 3 {
        return Ok(0);
    }
    let code = aperture
        .filter(|code| layer.apertures.contains_key(code))
        .unwrap_or(0);
    let base_len = layer.objects.len();
    let layer = &mut board.layers[layer_index];
    let object = layer.add_object(ObjectKind::Polygon, code, width, ring, &[]);
    history.push(Commit {
        label: "add polygon".to_owned(),
        base_len: vec![(layer_index, base_len)],
        added: vec![Added {
            layer: layer_index,
            object,
            points: ring.to_vec(),
            holes: Vec::new(),
        }],
        ..Commit::default()
    });
    Ok(1)
}

/// Appends a circle as a closed stroked contour in one commit.
///
/// The model stores a drawn outline as a `Polygon`, not a `Region`: a region is
/// filled and carries no stroke, while this tool draws a ring with the current
/// aperture width, exactly as the contour polygon does. The ring is sampled by
/// [`etcharion_model::circle_ring`] with the frozen `CIRCLE_SEGMENTS`.
///
/// # Errors
///
/// Returns [`EditError::NoLayer`] when the layer is missing and
/// [`EditError::InvalidShape`] when the radius is not positive.
pub fn add_circle(
    board: &mut Board,
    history: &mut History,
    layer_index: usize,
    centre: Point,
    radius: Nm,
    width: Nm,
    aperture: Option<u32>,
) -> Result<usize, EditError> {
    if radius.get() <= 0 {
        return Err(EditError::InvalidShape);
    }
    let ring = etcharion_model::circle_ring(centre, radius);
    append_stroked(
        board,
        history,
        layer_index,
        &ring,
        width,
        aperture,
        Stroked {
            kind: ObjectKind::Polygon,
            arc: None,
            label: "add circle",
        },
    )
}

/// Appends an ellipse as a closed stroked contour in one commit.
///
/// Like the circle it is a `Polygon`: the tool strokes an outline rather than
/// filling an area. [`etcharion_model::ellipse_ring`] fixes the sampling, so the
/// same two radii always produce the same ring.
///
/// # Errors
///
/// Returns [`EditError::NoLayer`] when the layer is missing and
/// [`EditError::InvalidShape`] when either radius is not positive.
#[allow(clippy::too_many_arguments)]
pub fn add_ellipse(
    board: &mut Board,
    history: &mut History,
    layer_index: usize,
    centre: Point,
    radius_x: Nm,
    radius_y: Nm,
    width: Nm,
    aperture: Option<u32>,
) -> Result<usize, EditError> {
    if radius_x.get() <= 0 || radius_y.get() <= 0 {
        return Err(EditError::InvalidShape);
    }
    let ring = etcharion_model::ellipse_ring(centre, radius_x, radius_y);
    append_stroked(
        board,
        history,
        layer_index,
        &ring,
        width,
        aperture,
        Stroked {
            kind: ObjectKind::Polygon,
            arc: None,
            label: "add ellipse",
        },
    )
}

/// Appends an arc that runs from `start` to `end` through `through`.
///
/// The gesture is three points on the curve, which is how a CAM operator traces
/// artwork: neither the centre nor the direction has to be known. The object is
/// an [`ObjectKind::Arc`] and carries the [`ArcSpec`] the Gerber writer needs to
/// emit `G02`/`G03` instead of a polyline.
///
/// # Errors
///
/// Returns [`EditError::NoLayer`] when the layer is missing and
/// [`EditError::InvalidShape`] when the points are coincident or collinear.
#[allow(clippy::too_many_arguments)]
pub fn add_arc(
    board: &mut Board,
    history: &mut History,
    layer_index: usize,
    start: Point,
    end: Point,
    through: Point,
    width: Nm,
    aperture: Option<u32>,
) -> Result<usize, EditError> {
    let (points, spec) = etcharion_model::arc_geometry::through(start, end, through)
        .ok_or(EditError::InvalidShape)?;
    append_stroked(
        board,
        history,
        layer_index,
        &points,
        width,
        aperture,
        Stroked {
            kind: ObjectKind::Arc,
            arc: Some(spec),
            label: "add arc",
        },
    )
}

/// What a stroked append records: the object kind, its optional circle and the
/// undo label.
struct Stroked<'a> {
    /// The primitive kind written to the layer.
    kind: ObjectKind,
    /// The circle the samples followed, for an arc.
    arc: Option<ArcSpec>,
    /// The label the undo entry carries.
    label: &'a str,
}

/// Appends a stroked object and records the one commit that undoes it.
///
/// The object carries the chosen D-code when the layer has it, or none: the
/// writer allocates a round aperture from the width for an unnumbered drawing,
/// so a contour does not add an aperture to the table it did not ask for.
fn append_stroked(
    board: &mut Board,
    history: &mut History,
    layer_index: usize,
    points: &[Point],
    width: Nm,
    aperture: Option<u32>,
    stroked: Stroked<'_>,
) -> Result<usize, EditError> {
    let layer = board
        .layers
        .get(layer_index)
        .ok_or(EditError::NoLayer(layer_index))?;
    if points.len() < 2 {
        return Ok(0);
    }
    let code = aperture
        .filter(|code| layer.apertures.contains_key(code))
        .unwrap_or(0);
    let base_len = layer.objects.len();
    let layer = &mut board.layers[layer_index];
    let mut object = layer.add_object(stroked.kind, code, width, points, &[]);
    if let Some(spec) = stroked.arc {
        let index = layer.objects.len() - 1;
        layer.set_arc(index, Some(spec));
        // The snapshot is what redo writes back, so it must carry the hint as
        // well as the live object does.
        object.arc = Some(spec);
    }
    history.push(Commit {
        label: stroked.label.to_owned(),
        base_len: vec![(layer_index, base_len)],
        added: vec![Added {
            layer: layer_index,
            object,
            points: points.to_vec(),
            holes: Vec::new(),
        }],
        ..Commit::default()
    });
    Ok(1)
}
