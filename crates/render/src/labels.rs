//! D-code labels as stroke segments, drawn in the board pass.
//!
//! The labels used to be egui text over the wgpu callback, so a pan could move
//! the copper one frame before the text. A 4x6 stroke font keeps them in the
//! same pass and costs a few segments per glyph; D-codes only need `D` and
//! digits.

use std::hash::{Hash, Hasher};

use crate::board_gpu::Camera;
use crate::scene::SegmentInstance;

/// One label: the flash origin, its D-code and the layer colour.
#[derive(Clone, Copy, Debug)]
pub struct LabelAnchor {
    /// Flash origin, in world millimetres.
    pub position: [f32; 2],
    /// D-code printed after `D`.
    pub code: u32,
    /// Layer colour.
    pub colour: [f32; 4],
}

/// Minimum text height in points.
///
/// 9 points was legible on a dark board and disappeared on a light one; 11 with
/// the halo below reads on both.
const FONT_POINTS: f32 = 11.0;
/// World height at which the label stops shrinking relative to the board.
///
/// A label keeps at least 11 points on screen at any zoom; above the zoom where
/// 11 points would become smaller than this many millimetres it follows the
/// board instead, so a giant pad does not leave its D-code tiny beside it.
pub(crate) const LABEL_WORLD_MM: f32 = 0.3;

/// The label height in screen points at a zoom and display scale.
///
/// The screen layout predicate uses the same number for its overlap box as
/// the glyph builder uses for its strokes.
#[must_use]
pub fn label_font_points(camera_scale: f32, pixels_per_point: f32) -> f32 {
    let scale = camera_scale.max(0.000_1);
    let ppp = pixels_per_point.max(0.1);
    FONT_POINTS.max(LABEL_WORLD_MM * scale / ppp)
}
/// One glyph cell is four units wide, six tall, plus a two unit gap.
const CELL: f32 = 6.0;
const HEIGHT: f32 = 6.0;

type Seg = ([u8; 2], [u8; 2]);

/// A stroke glyph on the six-unit cell, y down.
fn glyph(c: u8) -> &'static [Seg] {
    match c {
        b'0' => &[
            ([0, 0], [4, 0]),
            ([4, 0], [4, 6]),
            ([4, 6], [0, 6]),
            ([0, 6], [0, 0]),
        ],
        b'1' => &[([2, 0], [2, 6]), ([1, 1], [2, 0])],
        b'2' => &[
            ([0, 0], [4, 0]),
            ([4, 0], [4, 3]),
            ([4, 3], [0, 3]),
            ([0, 3], [0, 6]),
            ([0, 6], [4, 6]),
        ],
        b'3' => &[
            ([0, 0], [4, 0]),
            ([4, 0], [4, 6]),
            ([4, 6], [0, 6]),
            ([0, 3], [4, 3]),
        ],
        b'4' => &[([0, 0], [0, 3]), ([0, 3], [4, 3]), ([4, 0], [4, 6])],
        b'5' => &[
            ([4, 0], [0, 0]),
            ([0, 0], [0, 3]),
            ([0, 3], [4, 3]),
            ([4, 3], [4, 6]),
            ([4, 6], [0, 6]),
        ],
        b'6' => &[
            ([4, 0], [0, 0]),
            ([0, 0], [0, 6]),
            ([0, 6], [4, 6]),
            ([4, 6], [4, 3]),
            ([4, 3], [0, 3]),
        ],
        b'7' => &[([0, 0], [4, 0]), ([4, 0], [4, 6])],
        b'8' => &[
            ([0, 0], [4, 0]),
            ([4, 0], [4, 6]),
            ([4, 6], [0, 6]),
            ([0, 6], [0, 0]),
            ([0, 3], [4, 3]),
        ],
        b'9' => &[
            ([4, 3], [0, 3]),
            ([0, 3], [0, 0]),
            ([0, 0], [4, 0]),
            ([4, 0], [4, 6]),
        ],
        b'D' => &[
            ([0, 0], [0, 6]),
            ([0, 0], [3, 0]),
            ([3, 0], [4, 1]),
            ([4, 1], [4, 5]),
            ([4, 5], [3, 6]),
            ([3, 6], [0, 6]),
        ],
        _ => &[],
    }
}

/// Builds world-space segments for every anchor.
///
/// The text keeps a constant size in points: `pixels_per_point` and
/// `camera.scale` turn the font grid into world millimetres.
#[must_use]
pub fn label_segments(
    anchors: &[LabelAnchor],
    camera: Camera,
    pixels_per_point: f32,
) -> Vec<SegmentInstance> {
    let scale = camera.scale.max(0.000_1);
    let ppp = pixels_per_point.max(0.1);
    let font_points = label_font_points(scale, ppp);
    let unit = font_points * ppp / (HEIGHT * scale);
    let advance = CELL * unit;
    let half = 0.35 * (font_points / FONT_POINTS) * ppp / scale;
    // Text keeps one colour whatever the layer: white glyphs over a near-black
    // halo. Layer-coloured text vanishes on a pad of its own colour, and a light
    // theme turns silkscreen labels into smudges.
    let mut halo = Vec::with_capacity(anchors.len() * 48);
    let mut glyphs = Vec::with_capacity(anchors.len() * 48);
    for anchor in anchors {
        let mut digits = [0u8; 10];
        let mut len = 0;
        let mut value = anchor.code;
        loop {
            digits[len] = b'0' + (value % 10) as u8;
            len += 1;
            value /= 10;
            if value == 0 {
                break;
            }
        }
        // The label sits on the pad it names: centre the run of glyphs on the
        // flash origin instead of hanging it off the corner.
        let glyphs_count = len + 1;
        let width = glyphs_count as f32 * advance;
        let height = HEIGHT * unit;
        let base = anchor.position[1] - height * 0.5;
        let mut x = anchor.position[0] - width * 0.5;
        let text = std::iter::once(b'D').chain(digits[..len].iter().rev().copied());
        for character in text {
            for (a, b) in glyph(character) {
                let point = |gx: u8, gy: u8| {
                    [
                        x + f32::from(gx) * unit,
                        base + (HEIGHT - f32::from(gy)) * unit,
                    ]
                };
                let a = point(a[0], a[1]);
                let b = point(b[0], b[1]);
                halo.push(SegmentInstance {
                    a,
                    b,
                    half_width: half * 2.4,
                    _pad: 0.0,
                    colour: [0.02, 0.03, 0.05, 0.92],
                });
                glyphs.push(SegmentInstance {
                    a,
                    b,
                    half_width: half,
                    _pad: 0.0,
                    colour: [0.97, 0.98, 1.0, 1.0],
                });
            }
            x += advance;
        }
    }
    halo.extend(glyphs);
    halo
}

/// A cheap fingerprint of one anchor set, and of nothing else.
///
/// This is what the interface caches: the anchors of a view are expensive to
/// find, and two views that show the same labels must hash the same even when
/// their cameras differ.
#[must_use]
pub fn anchor_set_key(anchors: &[LabelAnchor]) -> u64 {
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    anchors.len().hash(&mut hasher);
    for anchor in anchors {
        anchor.position[0].to_bits().hash(&mut hasher);
        anchor.position[1].to_bits().hash(&mut hasher);
        anchor.code.hash(&mut hasher);
        for channel in anchor.colour {
            channel.to_bits().hash(&mut hasher);
        }
    }
    hasher.finish()
}

/// The buffer key of an anchor set: the set, the zoom and the display scale.
///
/// The camera's centre is deliberately absent. The glyphs are stroke segments
/// in world space, so the same anchors at the same zoom produce the same
/// segments wherever the camera points: a pan that keeps the set and the zoom
/// must not rebuild or upload the buffer.
#[must_use]
pub fn label_key(set: u64, camera: Camera, pixels_per_point: f32) -> u64 {
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    set.hash(&mut hasher);
    camera.scale.to_bits().hash(&mut hasher);
    pixels_per_point.to_bits().hash(&mut hasher);
    hasher.finish()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn anchor(x: f32, code: u32) -> LabelAnchor {
        LabelAnchor {
            position: [x, 0.0],
            code,
            colour: [1.0, 1.0, 1.0, 1.0],
        }
    }

    #[test]
    fn a_label_is_centred_on_its_pad() {
        let camera = Camera {
            centre: [0.0, 0.0],
            scale: 10.0,
        };
        let segments = label_segments(&[anchor(0.0, 24)], camera, 1.0);
        let (mut min_x, mut max_x) = (f32::MAX, f32::MIN);
        let (mut min_y, mut max_y) = (f32::MAX, f32::MIN);
        for segment in &segments {
            for point in [segment.a, segment.b] {
                min_x = min_x.min(point[0]);
                max_x = max_x.max(point[0]);
                min_y = min_y.min(point[1]);
                max_y = max_y.max(point[1]);
            }
        }
        assert!(min_x < 0.0 && max_x > 0.0, "the run straddles the origin");
        assert!((min_x + max_x).abs() < 0.5, "the run is centred on x");
        assert!((min_y + max_y).abs() < 0.5, "the run is centred on y");
    }

    #[test]
    fn a_label_is_d_and_its_digits() {
        let camera = Camera {
            centre: [0.0, 0.0],
            scale: 10.0,
        };
        let short = label_segments(&[anchor(0.0, 1)], camera, 1.0);
        let long = label_segments(&[anchor(0.0, 1234)], camera, 1.0);
        assert!(!short.is_empty());
        assert!(
            long.len() > short.len(),
            "{} vs {}",
            long.len(),
            short.len()
        );
    }

    #[test]
    fn the_text_keeps_its_minimum_and_grows_with_a_very_large_zoom() {
        for scale in [1.0, 10.0, 200.0] {
            let camera = Camera {
                centre: [0.0, 0.0],
                scale,
            };
            let segments = label_segments(&[anchor(0.0, 8)], camera, 1.0);
            let min = segments
                .iter()
                .map(|s| s.a[1].min(s.b[1]))
                .fold(f32::MAX, f32::min);
            let max = segments
                .iter()
                .map(|s| s.a[1].max(s.b[1]))
                .fold(f32::MIN, f32::max);
            let height = (max - min) * scale;
            let expected = label_font_points(scale, 1.0);
            assert!(
                (height - expected).abs() < 0.001,
                "scale {scale}: {height} vs {expected}"
            );
            if scale == 200.0 {
                assert!(
                    height > FONT_POINTS,
                    "a very large zoom must not leave the label smaller than its screen minimum"
                );
            }
        }
        assert_eq!(label_font_points(1.606, 1.0), FONT_POINTS);
        assert!((label_font_points(200.0, 1.0) - LABEL_WORLD_MM * 200.0).abs() < 1e-4);
    }

    #[test]
    fn the_key_follows_the_set_and_the_zoom() {
        let camera = Camera {
            centre: [0.0, 0.0],
            scale: 10.0,
        };
        let first = anchor_set_key(&[anchor(0.0, 1)]);
        let second = anchor_set_key(&[anchor(0.0, 2)]);
        assert_eq!(label_key(first, camera, 1.0), label_key(first, camera, 1.0));
        assert_ne!(
            label_key(first, camera, 1.0),
            label_key(second, camera, 1.0)
        );
        let mut scaled = camera;
        scaled.scale = 20.0;
        assert_ne!(label_key(first, camera, 1.0), label_key(first, scaled, 1.0));
    }

    #[test]
    fn a_pan_keeps_the_key_and_a_zoom_does_not() {
        // The reported cost: every pan frame re-created and uploaded the label
        // buffer. The key is the set, the zoom and the display scale; where the
        // camera points is not part of it.
        let first = anchor_set_key(&[anchor(0.0, 12), anchor(4.0, 13)]);
        let here = Camera {
            centre: [10.0, 10.0],
            scale: 40.0,
        };
        let there = Camera {
            centre: [50.0, 30.0],
            scale: 40.0,
        };
        assert_eq!(
            label_key(first, here, 2.0),
            label_key(first, there, 2.0),
            "a pan that keeps the same labels uploads nothing"
        );
        let closer = Camera {
            centre: [50.0, 30.0],
            scale: 80.0,
        };
        assert_ne!(
            label_key(first, there, 2.0),
            label_key(first, closer, 2.0),
            "a zoom changes the glyph size, so the segments are new"
        );
        assert_ne!(
            label_key(first, there, 2.0),
            label_key(first, there, 1.0),
            "the display scale is part of the geometry too"
        );
    }

    #[test]
    fn two_sets_of_the_same_labels_hash_alike() {
        let one = [anchor(0.0, 7), anchor(3.0, 8)];
        let same = [anchor(0.0, 7), anchor(3.0, 8)];
        let colour_changed = [anchor(0.0, 7), anchor(3.0, 9)];
        assert_eq!(anchor_set_key(&one), anchor_set_key(&same));
        assert_ne!(anchor_set_key(&one), anchor_set_key(&colour_changed));
    }
}
