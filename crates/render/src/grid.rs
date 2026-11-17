//! Grid, origin and cursor lines for the board pass.
//!
//! Kept out of `board_gpu.rs`: the buffer plumbing and the geometry that fills
//! those buffers are different jobs, and the geometry is the part that has rules
//! worth testing without a GPU.

use crate::board_gpu::Camera;
use crate::scene::SegmentInstance;

/// What the grid and the origin markers show for one frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GridSpec {
    /// Grid origin, in millimetres.
    pub origin: [f32; 2],
    /// Space origin, in millimetres.
    pub space: [f32; 2],
    /// Requested step, in millimetres.
    pub step: f32,
    /// Whether to draw grid lines.
    pub show: bool,
    /// Display scale, so the origin marker keeps its size in points.
    pub pixels_per_point: f32,
}

/// How the pointer is attached to the drawing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CursorKind {
    /// Not snapped to anything.
    Free,
    /// Rounded to the grid step.
    Grid,
    /// On an object vertex, flash origin or outline point.
    Vertex,
    /// On a trace, arc or region edge.
    Edge,
}

/// The crosshair and its snap glyph, drawn in the board pass.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CursorMark {
    /// Snapped world point, in millimetres.
    pub point: [f32; 2],
    /// What the point is attached to.
    pub kind: CursorKind,
    /// Line colour with alpha.
    pub colour: [f32; 4],
    /// Display scale, so the glyph keeps its size in points.
    pub pixels_per_point: f32,
}

/// Grid step in millimetres: the requested step, clamped to a sane range.
///
/// A step below one nanometre has no meaning in a nanometre model, and one
/// above a thousand kilometres is a single line; anything else is the user's
/// value. The drawn grid skips lines rather than rounding the step, so the
/// lines stay on the requested lattice at every zoom.
fn grid_step(scale: f32, requested: f32) -> f32 {
    if requested.is_finite() && (1e-6..=1e9).contains(&requested) {
        requested
    } else {
        24.0 / scale.max(0.000_1)
    }
}

/// How many grid steps to skip so lines stay at least eight pixels apart.
///
/// The sequence is 1, 2, 5, 10, 20, 50, …, so drawn lines remain on round
/// multiples of the requested step instead of drifting to a different lattice.
fn grid_skip(step: f32, scale: f32) -> i64 {
    let px = step * scale;
    if !px.is_finite() || px <= 0.0 {
        return 1;
    }
    let mut skip = 1i64;
    while px * (skip as f32) < 8.0 {
        skip = match skip {
            1 => 2,
            2 => 5,
            5 => 10,
            other => other.saturating_mul(10),
        };
    }
    skip
}

/// Grid lines and the brighter every-fifth line, clipped to the viewport.
pub(crate) fn push_grid(
    out: &mut Vec<SegmentInstance>,
    camera: Camera,
    viewport: [f32; 2],
    spec: GridSpec,
) {
    let scale = camera.scale.max(0.000_1);
    let step = grid_step(scale, spec.step);
    let skip = grid_skip(step, scale);
    let unit = step * skip as f32;
    let half_w = viewport[0] * 0.5 / scale;
    let half_h = viewport[1] * 0.5 / scale;
    let [cx, cy] = camera.centre;
    let first_x = ((cx - half_w - spec.origin[0]) / unit).floor() as i64;
    let last_x = ((cx + half_w - spec.origin[0]) / unit).ceil() as i64;
    let first_y = ((cy - half_h - spec.origin[1]) / unit).floor() as i64;
    let last_y = ((cy + half_h - spec.origin[1]) / unit).ceil() as i64;
    let half = 0.5 / scale;
    let colour = |index: i64| {
        let alpha = if index % 5 == 0 { 0.28 } else { 0.12 };
        [0.49, 0.73, 0.74, alpha]
    };
    for index in first_x..=last_x {
        let x = spec.origin[0] + index as f32 * unit;
        out.push(segment(
            [x, cy - half_h],
            [x, cy + half_h],
            half,
            colour(index),
        ));
    }
    for index in first_y..=last_y {
        let y = spec.origin[1] + index as f32 * unit;
        out.push(segment(
            [cx - half_w, y],
            [cx + half_w, y],
            half,
            colour(index),
        ));
    }
}

/// The space-origin cross and ring, at a fixed size in points.
///
/// The marker lives in the board pass, so it cannot lag the copper, but its
/// size must not follow the zoom: a fixed world size is a ring wider than the
/// whole fitted board and a speck once a pad fills the screen. Points are
/// converted to world millimetres through the camera, the way the cursor glyph
/// does it, so the marker reads the same at every zoom and display scale.
pub(crate) fn push_origin(out: &mut Vec<SegmentInstance>, camera: Camera, spec: GridSpec) {
    let scale = camera.scale.max(0.000_1);
    let ppp = spec.pixels_per_point.max(0.1);
    let [x, y] = spec.space;
    let points = |value: f32| value * ppp / scale;
    // An eight-point arm and an eight-point radius: a sixteen-pixel ring with
    // the cross reaching its edge.
    let arm = points(8.0);
    let radius = points(8.0);
    // The yellow core is thin over bare copper, so a dark halo of the same
    // shape is drawn first, two steps wider.
    push_origin_marks(
        out,
        x,
        y,
        arm,
        radius,
        points(2.5),
        [0.02, 0.03, 0.05, 0.72],
    );
    push_origin_marks(out, x, y, arm, radius, points(1.0), [0.98, 0.75, 0.14, 1.0]);
}

/// One copy of the origin cross and ring, in world millimetres.
fn push_origin_marks(
    out: &mut Vec<SegmentInstance>,
    x: f32,
    y: f32,
    arm: f32,
    radius: f32,
    width: f32,
    colour: [f32; 4],
) {
    out.push(segment([x - arm, y], [x + arm, y], width, colour));
    out.push(segment([x, y - arm], [x, y + arm], width, colour));
    let rings = 40;
    for index in 0..rings {
        let a = std::f32::consts::TAU * index as f32 / rings as f32;
        let b = std::f32::consts::TAU * (index + 1) as f32 / rings as f32;
        out.push(segment(
            [x + radius * a.cos(), y + radius * a.sin()],
            [x + radius * b.cos(), y + radius * b.sin()],
            width,
            colour,
        ));
    }
}

/// Crosshair, guide lines and the snap glyph.
pub(crate) fn cursor_instances(
    camera: Camera,
    viewport: [f32; 2],
    mark: CursorMark,
) -> Vec<SegmentInstance> {
    let scale = camera.scale.max(0.000_1);
    let ppp = mark.pixels_per_point.max(0.1);
    let half_w = viewport[0] * 0.5 / scale;
    let half_h = viewport[1] * 0.5 / scale;
    let [cx, cy] = camera.centre;
    let [x, y] = mark.point;
    if !x.is_finite() || !y.is_finite() || (x - cx).abs() > half_w || (y - cy).abs() > half_h {
        return Vec::new();
    }
    // Glyph sizes are in points; the board camera counts physical pixels.
    let points = |value: f32| value * ppp / scale;
    let [r, g, b, a] = mark.colour;
    let guide = [r, g, b, a * 0.45];
    let mut out = Vec::new();
    out.push(segment(
        [cx - half_w, y],
        [cx + half_w, y],
        points(0.25),
        guide,
    ));
    out.push(segment(
        [x, cy - half_h],
        [x, cy + half_h],
        points(0.25),
        guide,
    ));

    let width = points(0.5);
    let colour = mark.colour;
    let radius = points(7.0);
    let rings = 24;
    for index in 0..rings {
        let a = std::f32::consts::TAU * index as f32 / rings as f32;
        let b = std::f32::consts::TAU * (index + 1) as f32 / rings as f32;
        out.push(segment(
            [x + radius * a.cos(), y + radius * a.sin()],
            [x + radius * b.cos(), y + radius * b.sin()],
            width,
            colour,
        ));
    }
    let inner = points(8.0);
    let outer = points(14.0);
    for (ax, ay, bx, by) in [
        (x - outer, y, x - inner, y),
        (x + inner, y, x + outer, y),
        (x, y - outer, x, y - inner),
        (x, y + inner, x, y + outer),
    ] {
        out.push(segment([ax, ay], [bx, by], width, colour));
    }

    match mark.kind {
        CursorKind::Free => {}
        CursorKind::Grid => {
            let dot = points(1.5);
            out.push(segment([x - dot, y], [x + dot, y], width, colour));
            out.push(segment([x, y - dot], [x, y + dot], width, colour));
        }
        CursorKind::Vertex => {
            let half = points(4.5);
            for (ax, ay, bx, by) in [
                (x - half, y - half, x + half, y - half),
                (x + half, y - half, x + half, y + half),
                (x + half, y + half, x - half, y + half),
                (x - half, y + half, x - half, y - half),
            ] {
                out.push(segment([ax, ay], [bx, by], width, colour));
            }
        }
        CursorKind::Edge => {
            let half = points(9.0);
            let corners = [[x, y - half], [x + half, y], [x, y + half], [x - half, y]];
            for index in 0..4 {
                let a = corners[index];
                let b = corners[(index + 1) % 4];
                out.push(segment(a, b, width, colour));
            }
        }
    }
    out
}

fn segment(a: [f32; 2], b: [f32; 2], half_width: f32, colour: [f32; 4]) -> SegmentInstance {
    SegmentInstance {
        a,
        b,
        half_width,
        _pad: 0.0,
        colour,
    }
}

/// Uploads segment instances into a vertex buffer, or clears it when empty.
pub(crate) fn upload_segments(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    label: &str,
    instances: &[SegmentInstance],
) -> Option<(wgpu::Buffer, u32)> {
    let buffer = crate::board_gpu::upload(device, queue, label, bytemuck::cast_slice(instances))?;
    Some((buffer, instances.len() as u32))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tiny_grid_step_is_skipped_in_round_decades() {
        assert_eq!(grid_skip(1.0, 100.0), 1);
        assert_eq!(grid_skip(0.1, 100.0), 1);
        assert_eq!(grid_skip(0.01, 100.0), 10);
        assert_eq!(grid_skip(0.000_1, 100.0), 1_000);
        assert_eq!(grid_skip(99_999.999_9, 100.0), 1);
    }

    #[test]
    fn grid_step_takes_the_requested_value_or_a_readable_default() {
        assert_eq!(grid_step(10.0, 0.5), 0.5);
        assert_eq!(grid_step(10.0, 99_999.999_9), 99_999.999_9);
        assert!((grid_step(10.0, 0.0) - 2.4).abs() < 1e-4);
        assert!((grid_step(10.0, f32::NAN) - 2.4).abs() < 1e-4);
        assert!((grid_step(10.0, -1.0) - 2.4).abs() < 1e-4);
    }

    #[test]
    fn a_dense_grid_step_still_draws_few_lines() {
        let camera = Camera {
            centre: [0.0, 0.0],
            scale: 100.0,
        };
        let mut out = Vec::new();
        push_grid(
            &mut out,
            camera,
            [1920.0, 1080.0],
            GridSpec {
                origin: [0.0, 0.0],
                space: [0.0, 0.0],
                step: 1e-6,
                show: true,
                pixels_per_point: 1.0,
            },
        );
        assert!(out.len() < 4_000, "{} segments", out.len());
    }

    fn origin_spec(pixels_per_point: f32) -> GridSpec {
        GridSpec {
            origin: [0.0, 0.0],
            space: [0.0, 0.0],
            step: 1.0,
            show: false,
            pixels_per_point,
        }
    }

    #[test]
    fn the_origin_marker_keeps_its_size_in_points_at_every_zoom() {
        // The cross is the widest part: two eight-point arms across.
        let expected = 16.0;
        for scale in [0.5, 10.0, 500.0] {
            let camera = Camera {
                centre: [0.0, 0.0],
                scale,
            };
            let mut out = Vec::new();
            push_origin(&mut out, camera, origin_spec(1.0));
            let across = out
                .iter()
                .map(|s| (s.a[0] - s.b[0]).abs())
                .fold(0.0f32, f32::max);
            assert!(
                (across * scale - expected).abs() < 0.01,
                "{across} mm at {scale} px/mm is {} points",
                across * scale
            );
        }
    }

    #[test]
    fn the_origin_marker_grows_with_the_display_scale_not_the_zoom() {
        let camera = Camera {
            centre: [0.0, 0.0],
            scale: 10.0,
        };
        let mut out = Vec::new();
        push_origin(&mut out, camera, origin_spec(2.0));
        let across = out
            .iter()
            .map(|s| (s.a[0] - s.b[0]).abs())
            .fold(0.0f32, f32::max);
        assert!((across * 10.0 - 32.0).abs() < 0.01, "{across} mm");
    }

    #[test]
    fn the_origin_cross_has_a_wider_halo_under_its_core() {
        let camera = Camera {
            centre: [0.0, 0.0],
            scale: 10.0,
        };
        let mut out = Vec::new();
        push_origin(&mut out, camera, origin_spec(1.0));
        let widest = out.iter().map(|s| s.half_width).fold(0.0f32, f32::max);
        let core = 1.0 / 10.0;
        assert!(widest > core * 2.0, "the halo is {widest} against {core}");
        // The halo comes first, so the yellow core is drawn over it.
        assert_eq!(out[0].colour[3], 0.72);
        assert_eq!(out.last().map(|s| s.colour), Some([0.98, 0.75, 0.14, 1.0]));
    }

    #[test]
    fn a_cursor_outside_the_viewport_draws_nothing() {
        let camera = Camera {
            centre: [0.0, 0.0],
            scale: 10.0,
        };
        let mark = CursorMark {
            point: [1_000.0, 0.0],
            kind: CursorKind::Vertex,
            colour: [1.0, 1.0, 1.0, 1.0],
            pixels_per_point: 1.0,
        };
        assert!(cursor_instances(camera, [800.0, 600.0], mark).is_empty());
    }
}
