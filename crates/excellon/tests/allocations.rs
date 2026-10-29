//! What parsing a drill file costs in heap, measured with dhat.
//!
//! The text is built before the profiler starts, so the numbers describe the
//! parser, not the generator.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use etcharion_excellon::{excellon_text, parse};
use etcharion_model::{
    Aperture, ApertureShape, Layer, LayerKind, LayerSide, Nm, ObjectKind, Point,
};

#[global_allocator]
static ALLOC: dhat::Alloc = dhat::Alloc;

/// A drill layer with `hits` flashes and one slot, written to Excellon.
fn text(hits: u32) -> String {
    let mut layer = Layer::new("drill", LayerKind::Drill, LayerSide::None);
    for (code, diameter) in [(1u32, 800_000i64), (2, 1_600_000)] {
        layer.apertures.insert(
            code,
            Aperture {
                code,
                shape: ApertureShape::Circle {
                    diameter: Nm::new(diameter),
                },
            },
        );
    }
    for index in 0..hits {
        let x = i64::from(index % 100) * 1_000_000;
        let y = i64::from(index / 100) * 1_000_000;
        layer.add_object(
            ObjectKind::Flash,
            index % 2 + 1,
            Nm::ZERO,
            &[Point::new(Nm::new(x), Nm::new(y))],
            &[],
        );
    }
    layer.add_object(
        ObjectKind::Trace,
        2,
        Nm::new(1_600_000),
        &[
            Point::new(Nm::new(0), Nm::new(0)),
            Point::new(Nm::new(5_000_000), Nm::new(0)),
        ],
        &[],
    );
    excellon_text(&layer)
}

#[test]
fn parsing_two_thousand_hits_stays_within_the_allocation_budget() {
    let source = text(2_000);
    let profiler = dhat::Profiler::builder().testing().build();
    let parsed = parse("alloc.drl", source.as_bytes()).expect("parsed");
    let stats = dhat::HeapStats::get();
    drop(profiler);

    eprintln!(
        "excellon: {} objects, {} blocks, {} bytes",
        parsed.layer.len(),
        stats.total_blocks,
        stats.total_bytes
    );
    assert_eq!(parsed.stats.hits, 2_000);
    assert!(stats.total_blocks < 200, "{} blocks", stats.total_blocks);
    assert!(stats.total_bytes < 1_000_000, "{} bytes", stats.total_bytes);
}
