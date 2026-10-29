//! Parsing and writing a synthetic layer, and the real corpus when it is set.
//!
//! The real-board benchmark runs only when `ETCHARION_FIXTURES` points at a
//! directory of Gerber files: customer boards are never committed.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use criterion::{Criterion, Throughput, criterion_group, criterion_main};
use etcharion_gerber::{gerber_text, is_gerber, parse};
use etcharion_model::{
    Aperture, ApertureShape, Layer, LayerKind, LayerSide, Nm, ObjectKind, Point,
};

/// A layer with `flashes` pads on a 1 mm grid.
fn synthetic(flashes: u32) -> Layer {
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
        let x = i64::from(index % 200) * 1_000_000;
        let y = i64::from(index / 200) * 1_000_000;
        layer.add_object(
            ObjectKind::Flash,
            10,
            Nm::ZERO,
            &[Point::new(Nm::new(x), Nm::new(y))],
            &[],
        );
    }
    layer
}

/// Every Gerber file under `root`, read once.
fn corpus(root: &str) -> Vec<(String, Vec<u8>)> {
    let mut files = Vec::new();
    let mut stack = vec![std::path::PathBuf::from(root)];
    while let Some(path) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&path) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                stack.push(path);
            } else if path
                .file_name()
                .and_then(|name| name.to_str())
                .is_some_and(is_gerber)
                && let Ok(bytes) = std::fs::read(&path)
            {
                files.push((path.display().to_string(), bytes));
            }
        }
    }
    files.sort_by(|left, right| left.0.cmp(&right.0));
    files
}

fn gerber(c: &mut Criterion) {
    let layer = synthetic(20_000);
    let text = gerber_text(&layer, "Etcharion,bench");

    let mut group = c.benchmark_group("gerber");
    group.throughput(Throughput::Bytes(text.len() as u64));
    group.bench_function("parse/20k-flashes", |b| {
        b.iter(|| parse("bench.gbr", text.as_bytes()))
    });
    group.bench_function("write/20k-flashes", |b| {
        b.iter(|| gerber_text(&layer, "Etcharion,bench"))
    });
    group.finish();

    let Ok(root) = std::env::var("ETCHARION_FIXTURES") else {
        eprintln!("gerber bench: set ETCHARION_FIXTURES to include a real board");
        return;
    };
    let files = corpus(&root);
    if files.is_empty() {
        eprintln!("gerber bench: no Gerber files under {root}");
        return;
    }
    let bytes: u64 = files.iter().map(|(_, data)| data.len() as u64).sum();
    let mut group = c.benchmark_group("gerber-corpus");
    group.throughput(Throughput::Bytes(bytes));
    group.sample_size(20);
    group.bench_function(format!("parse/{} files", files.len()), |b| {
        b.iter(|| {
            for (name, data) in &files {
                let _ = parse(name, data);
            }
        })
    });
    group.finish();
}

criterion_group!(benches, gerber);
criterion_main!(benches);
