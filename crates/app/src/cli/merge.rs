//! Merging an imported job into the open board.

use super::load::Loaded;
use etcharion_model::Board;

/// The colours a second layer of a kind takes, so two exports tell apart.
///
/// A hue rotation keeps a copper layer recognisable; a near-grey, which is what
/// a silkscreen is, has no hue to rotate and takes a colour of its own instead.
const TINTS: [[u8; 3]; 3] = [[236, 72, 214], [64, 214, 120], [96, 160, 255]];

/// Rotates a colour's hue, keeping its lightness and alpha.
fn tint(colour: [u8; 4], step: usize) -> [u8; 4] {
    let (r, g, b) = (
        f32::from(colour[0]) / 255.0,
        f32::from(colour[1]) / 255.0,
        f32::from(colour[2]) / 255.0,
    );
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    if max - min < 0.12 {
        let tint = TINTS[(step - 1) % TINTS.len()];
        return [tint[0], tint[1], tint[2], colour[3]];
    }
    let degrees = 120.0 * step as f32;
    tint_hue(colour, degrees)
}

fn tint_hue(colour: [u8; 4], degrees: f32) -> [u8; 4] {
    let (r, g, b) = (
        f32::from(colour[0]) / 255.0,
        f32::from(colour[1]) / 255.0,
        f32::from(colour[2]) / 255.0,
    );
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let lightness = (max + min) / 2.0;
    let delta = max - min;
    if delta <= f32::EPSILON {
        // A grey has no hue to rotate: lift it towards a tint instead.
        return [
            colour[0],
            colour[1].saturating_add(40),
            colour[2].saturating_add(110),
            colour[3],
        ];
    }
    let saturation = if lightness > 0.5 {
        delta / (2.0 - max - min)
    } else {
        delta / (max + min)
    };
    let hue = if (max - r).abs() < f32::EPSILON {
        ((g - b) / delta).rem_euclid(6.0)
    } else if (max - g).abs() < f32::EPSILON {
        (b - r) / delta + 2.0
    } else {
        (r - g) / delta + 4.0
    } * 60.0;
    let hue = (hue + degrees).rem_euclid(360.0);
    let chroma = (1.0 - (2.0 * lightness - 1.0).abs()) * saturation;
    let x = chroma * (1.0 - ((hue / 60.0).rem_euclid(2.0) - 1.0).abs());
    let m = lightness - chroma / 2.0;
    let (r, g, b) = match hue as u32 / 60 {
        0 => (chroma, x, 0.0),
        1 => (x, chroma, 0.0),
        2 => (0.0, chroma, x),
        3 => (0.0, x, chroma),
        4 => (x, 0.0, chroma),
        _ => (chroma, 0.0, x),
    };
    [
        ((r + m) * 255.0).round().clamp(0.0, 255.0) as u8,
        ((g + m) * 255.0).round().clamp(0.0, 255.0) as u8,
        ((b + m) * 255.0).round().clamp(0.0, 255.0) as u8,
        colour[3],
    ]
}

/// Adds an imported board to the open one.
///
/// Two exports of one design can then be compared layer against layer: the
/// added layers keep their own names and colours, and a name that is already
/// taken gets a suffix.
pub(crate) fn merge_into(open: Board, name: String, extra: Loaded) -> Loaded {
    use etcharion_model::{Nm, Point};
    let mut board = open;
    // The imported job reads from its own origin; place that origin on the
    // open board's origin instead of at the raw file zero. A parsed Gerber has
    // no datum of its own, so its file coordinates are already relative to
    // (0, 0) and simply gain the open board's space origin.
    let target = board.origins.space();
    let source = extra.board.origins.space();
    let datum = Point::new(
        Nm::new(source.x.get().saturating_sub(target.x.get())),
        Nm::new(source.y.get().saturating_sub(target.y.get())),
    );
    let offset = |point: Point| {
        Point::new(
            Nm::new(
                point
                    .x
                    .get()
                    .saturating_add(target.x.get())
                    .saturating_sub(source.x.get()),
            ),
            Nm::new(
                point
                    .y
                    .get()
                    .saturating_add(target.y.get())
                    .saturating_sub(source.y.get()),
            ),
        )
    };
    for layer in extra.board.layers {
        let mut layer = if datum == Point::ORIGIN {
            layer
        } else {
            etcharion_ops::read_from(&layer, datum)
        };
        // A second silkscreen of the same side would be drawn in the same
        // colour, which defeats the comparison the merge is for; the newcomer
        // takes a tint of its own.
        let same = board
            .layers
            .iter()
            .filter(|existing| existing.kind() == layer.kind() && existing.side == layer.side)
            .count();
        if same > 0 {
            layer.colors.flash = tint(layer.colors.flash, same);
            layer.colors.draw = tint(layer.colors.draw, same);
        }
        let base = layer.name.clone();
        let mut candidate = base.clone();
        let mut suffix = 2;
        while board.layers.iter().any(|layer| layer.name == candidate) {
            candidate = format!("{base} ({suffix})");
            suffix += 1;
        }
        layer.name = candidate;
        board.push(layer);
    }
    for mut component in extra.board.components {
        if datum != Point::ORIGIN {
            component.position = offset(component.position);
            for pin in &mut component.pins {
                pin.position = offset(pin.position);
            }
        }
        board.components.push(component);
    }
    board.library.items.extend(extra.board.library.items);
    if board.stackup.layers.is_empty() {
        board.stackup = extra.board.stackup;
    }
    let summary = format!(
        "\n{} layers, {} objects",
        board.layers.len(),
        board.object_count()
    );
    Loaded::new(board, name, summary)
        .with_sources(extra.sources)
        .with_archive(extra.panel_spec, extra.film)
        .with_panel(extra.panel)
        .with_stencil(extra.stencil)
        .with_counts(extra.unknown_macros, extra.unsupported)
}
