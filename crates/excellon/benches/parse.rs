//! Parsing and writing a synthetic drill file.
//!
//! The Excellon corpus in `conformance/cases` is tiny; a drill file with tens of
//! thousands of hits is what a real job looks like.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use criterion::{Criterion, Throughput, criterion_group, criterion_main};
use etcharion_excellon::{excellon_text, parse};
use etcharion_model::{
    Aperture, ApertureShape, Layer, LayerKind, LayerSide, Nm, ObjectKind, Point,
};

/// A drill layer with `hits` flashes on a 1 mm grid and one routed slot.
fn synthetic(hits: u32) -> Layer {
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
        let x = i64::from(index % 200) * 1_000_000;
        let y = i64::from(index / 200) * 1_000_000;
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
    layer
}

fn excellon(c: &mut Criterion) {
    let layer = synthetic(20_000);
    let text = excellon_text(&layer);

    let mut group = c.benchmark_group("excellon");
    group.throughput(Throughput::Bytes(text.len() as u64));
    group.bench_function("parse/20k-hits", |b| {
        b.iter(|| parse("bench.drl", text.as_bytes()))
    });
    group.bench_function("write/20k-hits", |b| b.iter(|| excellon_text(&layer)));
    group.finish();
}

criterion_group!(benches, excellon);
criterion_main!(benches);
