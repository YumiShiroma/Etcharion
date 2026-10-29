//! What parsing a layer costs in heap, measured with dhat.
//!
//! The text is built before the profiler starts, so the numbers describe the
//! parser, not the generator. A budget here is a guard against an accidental
//! per-object clone or a boxed node, not a target to optimise.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use etcharion_gerber::{gerber_text, parse};
use etcharion_model::{
    Aperture, ApertureShape, Layer, LayerKind, LayerSide, Nm, ObjectKind, Point,
};

#[global_allocator]
static ALLOC: dhat::Alloc = dhat::Alloc;

/// A layer with `flashes` pads, written to Gerber.
fn text(flashes: u32) -> String {
    let mut layer = Layer::new("F.Cu", LayerKind::Copper, LayerSide::Top);
    layer.apertures.insert(
        10,
        Aperture {
            code: 10,
            shape: ApertureShape::Circle {
                diameter: Nm::new(500_000),
            },
        },
    );
    for index in 0..flashes {
        let x = i64::from(index % 100) * 1_000_000;
        let y = i64::from(index / 100) * 1_000_000;
        layer.add_object(
            ObjectKind::Flash,
            10,
            Nm::ZERO,
            &[Point::new(Nm::new(x), Nm::new(y))],
            &[],
        );
    }
    gerber_text(&layer, "Etcharion,alloc")
}

#[test]
fn parsing_two_thousand_flashes_stays_within_the_allocation_budget() {
    let source = text(2_000);
    let profiler = dhat::Profiler::builder().testing().build();
    let parsed = parse("alloc.gbr", source.as_bytes()).expect("parsed");
    let stats = dhat::HeapStats::get();
    drop(profiler);

    eprintln!(
        "gerber: {} objects, {} blocks, {} bytes",
        parsed.layer.len(),
        stats.total_blocks,
        stats.total_bytes
    );
    assert_eq!(parsed.layer.len(), 2_000);
    assert!(stats.total_blocks < 200, "{} blocks", stats.total_blocks);
    assert!(stats.total_bytes < 1_000_000, "{} bytes", stats.total_bytes);
}
