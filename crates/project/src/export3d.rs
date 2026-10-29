//! Board extrusion for CAD review.
//!
//! The export is a solid, not a render: the board outline is extruded to the
//! stackup thickness and triangulated. It is deliberately geometry-only — no
//! copper artwork, no colours — because the target is a mechanical check, not a
//! picture. Outline holes are not cut yet.

use etcharion_model::{Board, LayerKind, Point};
use std::path::Path;
use thiserror::Error;

/// A triangulated solid.
#[derive(Clone, Debug, Default)]
pub struct Mesh {
    /// Vertices in millimetres, z up.
    pub vertices: Vec<[f64; 3]>,
    /// Triangles as vertex indices.
    pub triangles: Vec<[usize; 3]>,
}

/// A 3D export failure.
#[derive(Debug, Error)]
pub enum Export3dError {
    /// No geometry to extrude.
    #[error("the board has no outline or geometry to extrude")]
    Empty,
    /// The output could not be written.
    #[error("cannot write {path}: {source}")]
    Io {
        /// Output path.
        path: String,
        /// Underlying error.
        source: std::io::Error,
    },
    /// The requested format is not supported.
    #[error("unsupported 3D format `{0}`; use obj or stl")]
    Format(String),
}

fn mm(value: i64) -> f64 {
    value as f64 / 1e6
}

/// Builds the board solid from the outline layer, or the bounding box.
#[must_use]
pub fn board_mesh(board: &Board) -> Mesh {
    let outline = outline_ring(board).unwrap_or_else(|| bounds_ring(board));
    // The outline may be concave or carry cut-outs that this exporter does not
    // triangulate yet. A convex hull keeps the solid watertight and readable;
    // the OBJ/STL are a mechanical envelope, not the fabrication outline.
    let ring = convex_hull(&outline);
    let thickness = match board.stackup.total_thickness().get() {
        0 => 1_600_000,
        value => value,
    };
    extrude(&ring, mm(thickness))
}

/// A clean envelope solid: the board bounds extruded to its thickness.
///
/// The interactive preview uses this instead of the outline mesh, because a
/// dense Edge_Cuts ring triangulates into long slivers that read as a spiderweb
/// at preview scale. The OBJ/STL still use the hulled outline.
#[must_use]
pub fn envelope_mesh(board: &Board) -> Mesh {
    let thickness = match board.stackup.total_thickness().get() {
        0 => 1_600_000,
        value => value,
    };
    extrude(&bounds_ring(board), mm(thickness))
}

/// The outer outline of the board, from `Edge_Cuts` when it is a closed shape
/// and from the board bounds otherwise. Shared with the 2D substrate fill.
#[must_use]
pub fn outline_ring(board: &Board) -> Option<Vec<Point>> {
    let mut rings = Vec::new();
    for layer in &board.layers {
        if layer.kind != LayerKind::Outline {
            continue;
        }
        for object in &layer.objects {
            for ring in etcharion_ops::object_rings(layer, object) {
                if ring.len() >= 3 {
                    rings.push(ring);
                }
            }
        }
    }
    if rings.is_empty() {
        return None;
    }
    // Outline strokes are separate objects; they only become a board when they
    // are unioned. The largest compound is the outer boundary.
    if let Ok(compounds) = etcharion_geom::boolean::union_all(&rings)
        && let Some(compound) = compounds
            .into_iter()
            .max_by_key(|compound| area(&compound.outer).abs())
    {
        return Some(compound.outer);
    }
    rings.into_iter().max_by_key(|ring| area(ring).abs())
}

fn bounds_ring(board: &Board) -> Vec<Point> {
    let Some(bounds) = board.bounds() else {
        return Vec::new();
    };
    vec![
        Point::new(bounds.min().x, bounds.min().y),
        Point::new(bounds.max().x, bounds.min().y),
        Point::new(bounds.max().x, bounds.max().y),
        Point::new(bounds.min().x, bounds.max().y),
    ]
}

fn area(ring: &[Point]) -> i128 {
    let mut sum = 0i128;
    for index in 0..ring.len() {
        let a = ring[index];
        let b = ring[(index + 1) % ring.len()];
        sum += i128::from(a.x.get()) * i128::from(b.y.get())
            - i128::from(b.x.get()) * i128::from(a.y.get());
    }
    sum
}

fn convex_hull(points: &[Point]) -> Vec<Point> {
    let mut sorted = points.to_vec();
    sorted.sort_by_key(|point| (point.x.get(), point.y.get()));
    sorted.dedup();
    if sorted.len() < 3 {
        return sorted;
    }

    let cross = |a: Point, b: Point, c: Point| -> i128 {
        let abx = i128::from(b.x.get()) - i128::from(a.x.get());
        let aby = i128::from(b.y.get()) - i128::from(a.y.get());
        let acx = i128::from(c.x.get()) - i128::from(a.x.get());
        let acy = i128::from(c.y.get()) - i128::from(a.y.get());
        abx * acy - aby * acx
    };

    let mut lower: Vec<Point> = Vec::new();
    for point in &sorted {
        while lower.len() >= 2 && cross(lower[lower.len() - 2], lower[lower.len() - 1], *point) <= 0
        {
            lower.pop();
        }
        lower.push(*point);
    }
    let mut upper: Vec<Point> = Vec::new();
    for point in sorted.iter().rev() {
        while upper.len() >= 2 && cross(upper[upper.len() - 2], upper[upper.len() - 1], *point) <= 0
        {
            upper.pop();
        }
        upper.push(*point);
    }
    lower.pop();
    upper.pop();
    lower.extend(upper);
    lower
}

fn extrude(ring: &[Point], thickness: f64) -> Mesh {
    if ring.len() < 3 {
        return Mesh::default();
    }
    let mut vertices = Vec::with_capacity(ring.len() * 2);
    for point in ring {
        vertices.push([mm(point.x.get()), mm(point.y.get()), 0.0]);
    }
    for point in ring {
        vertices.push([mm(point.x.get()), mm(point.y.get()), thickness]);
    }

    // Earcut works on flat x, y pairs.
    let mut flat = Vec::with_capacity(ring.len() * 2);
    for point in ring {
        flat.push(mm(point.x.get()));
        flat.push(mm(point.y.get()));
    }
    let indices = earcutr::earcut(&flat, &[], 2).unwrap_or_default();
    let mut triangles = Vec::new();
    for [a, b, c] in indices.as_chunks::<3>().0 {
        let (a, b, c) = (*a, *b, *c);
        triangles.push([a, b, c]);
        triangles.push([a + ring.len(), c + ring.len(), b + ring.len()]);
    }

    let count = ring.len();
    for index in 0..count {
        let next = (index + 1) % count;
        triangles.push([index, next, next + count]);
        triangles.push([index, next + count, index + count]);
    }

    Mesh {
        vertices,
        triangles,
    }
}

/// Serialises a mesh as Wavefront OBJ.
#[must_use]
pub fn to_obj(mesh: &Mesh) -> String {
    let mut text = String::from("# Etcharion board extrusion\n");
    for vertex in &mesh.vertices {
        text.push_str(&format!(
            "v {:.6} {:.6} {:.6}\n",
            vertex[0], vertex[1], vertex[2]
        ));
    }
    for triangle in &mesh.triangles {
        text.push_str(&format!(
            "f {} {} {}\n",
            triangle[0] + 1,
            triangle[1] + 1,
            triangle[2] + 1
        ));
    }
    text
}

/// Serialises a mesh as ASCII STL.
#[must_use]
pub fn to_stl(mesh: &Mesh) -> String {
    let mut text = String::from("solid etcharion\n");
    for triangle in &mesh.triangles {
        let a = mesh.vertices[triangle[0]];
        let b = mesh.vertices[triangle[1]];
        let c = mesh.vertices[triangle[2]];
        let normal = normal(a, b, c);
        text.push_str(&format!(
            "  facet normal {:.6} {:.6} {:.6}\n    outer loop\n",
            normal[0], normal[1], normal[2]
        ));
        for vertex in [a, b, c] {
            text.push_str(&format!(
                "      vertex {:.6} {:.6} {:.6}\n",
                vertex[0], vertex[1], vertex[2]
            ));
        }
        text.push_str("    endloop\n  endfacet\n");
    }
    text.push_str("endsolid etcharion\n");
    text
}

fn normal(a: [f64; 3], b: [f64; 3], c: [f64; 3]) -> [f64; 3] {
    let ab = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
    let ac = [c[0] - a[0], c[1] - a[1], c[2] - a[2]];
    let cross = [
        ab[1] * ac[2] - ab[2] * ac[1],
        ab[2] * ac[0] - ab[0] * ac[2],
        ab[0] * ac[1] - ab[1] * ac[0],
    ];
    let length = (cross[0] * cross[0] + cross[1] * cross[1] + cross[2] * cross[2]).sqrt();
    if length == 0.0 {
        [0.0, 0.0, 0.0]
    } else {
        [cross[0] / length, cross[1] / length, cross[2] / length]
    }
}

/// Writes a board solid to `path` in the requested format.
///
/// # Errors
///
/// Returns [`Export3dError`] for an empty board, an unknown format or a write
/// failure.
pub fn write(path: &Path, format: &str, board: &Board) -> Result<Mesh, Export3dError> {
    let mesh = board_mesh(board);
    if mesh.triangles.is_empty() {
        return Err(Export3dError::Empty);
    }
    let text = match format.to_ascii_lowercase().as_str() {
        "obj" => to_obj(&mesh),
        "stl" => to_stl(&mesh),
        other => return Err(Export3dError::Format(other.to_owned())),
    };
    std::fs::write(path, text).map_err(|source| Export3dError::Io {
        path: path.display().to_string(),
        source,
    })?;
    Ok(mesh)
}

#[cfg(test)]
mod tests {
    use super::*;
    use etcharion_model::{Layer, LayerKind, Nm, ObjectKind, StackupLayer};

    fn board() -> Board {
        let mut outline = Layer::new("Edge", LayerKind::Outline, etcharion_model::LayerSide::None);
        outline.add_object(
            ObjectKind::Trace,
            0,
            Nm::new(100_000),
            &[
                Point::new(Nm::new(0), Nm::new(0)),
                Point::new(Nm::new(10_000_000), Nm::new(0)),
                Point::new(Nm::new(10_000_000), Nm::new(5_000_000)),
                Point::new(Nm::new(0), Nm::new(5_000_000)),
            ],
            &[],
        );
        let mut board = Board::new();
        board.push(outline);
        board
            .stackup
            .layers
            .push(StackupLayer::dielectric("core", 1_600_000, "FR-4"));
        board
    }

    #[test]
    fn a_rectangle_becomes_a_closed_solid() {
        let mesh = board_mesh(&board());
        assert!(!mesh.triangles.is_empty());
        assert!(mesh.vertices.iter().any(|vertex| vertex[2] > 1.0));
    }

    #[test]
    fn obj_and_stl_are_not_empty() {
        let mesh = board_mesh(&board());
        assert!(to_obj(&mesh).contains("v "));
        assert!(to_stl(&mesh).contains("facet normal"));
    }

    #[test]
    fn no_geometry_is_an_error() {
        let board = Board::new();
        assert!(matches!(
            write(Path::new("/tmp/none"), "obj", &board),
            Err(Export3dError::Empty)
        ));
    }
}
