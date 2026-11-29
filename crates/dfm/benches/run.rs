//! A DFM pass over a synthetic four-layer board.
//!
//! The board is deliberately clean: the benchmark measures the whole rule set on
//! a realistic object count, not the cost of reporting thousands of findings.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use criterion::{Criterion, criterion_group, criterion_main};
use etcharion_dfm::run;
use etcharion_model::{
    Aperture, ApertureShape, Board, Layer, LayerKind, LayerSide, Nm, ObjectKind, Point,
};

/// The repository's example template, read as a user would import it.
fn example_template() -> etcharion_dfm::Template {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../docs/templates/rezonit-rigid.json");
    etcharion_dfm::Template::read(&path).expect("the example template is valid")
}

/// `pads` pads per copper layer, each with a mask opening and a drill hit.
fn synthetic(pads: u32) -> Board {
    let mut board = Board::new();
    for (name, side, diameter) in [
        ("F.Cu", LayerSide::Top, 1_000_000i64),
        ("In1.Cu", LayerSide::Inner, 1_000_000),
        ("In2.Cu", LayerSide::Inner, 1_000_000),
        ("B.Cu", LayerSide::Bottom, 1_000_000),
    ] {
        let mut layer = Layer::new(name, LayerKind::Copper, side);
        layer.apertures.insert(
            10,
            Aperture {
                code: 10,
                shape: ApertureShape::Circle {
                    diameter: Nm::new(diameter),
                },
            },
        );
        for index in 0..pads {
            let x = i64::from(index % 100) * 2_000_000;
            let y = i64::from(index / 100) * 2_000_000;
            layer.add_object(
                ObjectKind::Flash,
                10,
                Nm::ZERO,
                &[Point::new(Nm::new(x), Nm::new(y))],
                &[],
            );
            layer.add_object(
                ObjectKind::Trace,
                10,
                Nm::new(300_000),
                &[
                    Point::new(Nm::new(x), Nm::new(y)),
                    Point::new(Nm::new(x + 1_000_000), Nm::new(y)),
                ],
                &[],
            );
        }
        board.push(layer);
    }

    let mut mask = Layer::new("F.Mask", LayerKind::SolderMask, LayerSide::Top);
    mask.apertures.insert(
        11,
        Aperture {
            code: 11,
            shape: ApertureShape::Circle {
                diameter: Nm::new(1_150_000),
            },
        },
    );
    for index in 0..pads {
        let x = i64::from(index % 100) * 2_000_000;
        let y = i64::from(index / 100) * 2_000_000;
        mask.add_object(
            ObjectKind::Flash,
            11,
            Nm::ZERO,
            &[Point::new(Nm::new(x), Nm::new(y))],
            &[],
        );
    }
    board.push(mask);

    let mut drill = Layer::new("drill", LayerKind::Drill, LayerSide::None);
    drill.apertures.insert(
        1,
        Aperture {
            code: 1,
            shape: ApertureShape::Circle {
                diameter: Nm::new(300_000),
            },
        },
    );
    for index in 0..pads {
        let x = i64::from(index % 100) * 2_000_000;
        let y = i64::from(index / 100) * 2_000_000;
        drill.add_object(
            ObjectKind::Flash,
            1,
            Nm::ZERO,
            &[Point::new(Nm::new(x), Nm::new(y))],
            &[],
        );
    }
    board.push(drill);
    board
}

fn dfm(c: &mut Criterion) {
    let board = synthetic(1_000);
    let profile =
        example_template().create_profile("bench", "Bench", etcharion_dfm::Level::Advanced, 35, 2);
    let mut group = c.benchmark_group("dfm");
    group.sample_size(20);
    group.bench_function("run/4k-pads", |b| b.iter(|| run(&board, &profile)));
    group.finish();
}

criterion_group!(benches, dfm);
criterion_main!(benches);
