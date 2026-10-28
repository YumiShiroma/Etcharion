//! Regression tests for geometry that crosses command boundaries.

use etcharion_model::{
    Aperture, ApertureShape, Board, Layer, LayerKind, LayerSide, Nm, ObjectKind, Point,
};

/// One copper pad with a drill through it: a 1.0 mm pad, a 0.5 mm hole.
fn pad_with_hole() -> Board {
    let at = Point::new(Nm::new(5_000_000), Nm::new(5_000_000));
    let mut board = Board::new();

    let mut copper = Layer::new("board.gtl", LayerKind::Copper, LayerSide::Top);
    copper.apertures.insert(
        10,
        Aperture {
            code: 10,
            shape: ApertureShape::Circle {
                diameter: Nm::new(1_000_000),
            },
        },
    );
    copper.add_object(ObjectKind::Flash, 10, Nm::ZERO, &[at], &[]);
    board.push(copper);

    let mut drill = Layer::new("board.drl", LayerKind::Drill, LayerSide::None);
    drill.apertures.insert(
        1,
        Aperture {
            code: 1,
            shape: ApertureShape::Circle {
                diameter: Nm::new(500_000),
            },
        },
    );
    drill.add_object(ObjectKind::Flash, 1, Nm::ZERO, &[at], &[]);
    board.push(drill);
    board
}

fn annular(board: &Board) -> usize {
    let profile = etcharion_dfm::Profile::built_in("jlcpcb").unwrap();
    etcharion_dfm::run(board, &profile)
        .findings
        .iter()
        .filter(|finding| finding.rule == "annular.ring")
        .count()
}

#[test]
fn a_pad_with_a_ring_is_not_a_finding() {
    assert_eq!(annular(&pad_with_hole()), 0);
}

#[test]
fn panelising_does_not_invent_annular_findings() {
    let spec = etcharion_ops::PanelSpec {
        columns: 1,
        rows: 1,
        gap_mm: 0.0,
        rail_mm: 0.0,
        fiducial_mm: 0.0,
        v_score: false,
        ..etcharion_ops::PanelSpec::default()
    };
    let (panel, _) = etcharion_ops::panelize(&pad_with_hole(), &spec).unwrap();
    assert_eq!(
        annular(&panel),
        0,
        "a 1x1 panel must analyse like the source board"
    );
}

/// Measures the snapshot cost the worker used to pay on the UI thread.
///
/// Run with `ETCHARION_FIXTURES=<dir with openair-max>` and `--ignored`.
#[test]
#[ignore = "manual measurement; needs ETCHARION_FIXTURES"]
fn measure_board_clone() {
    let Ok(root) = std::env::var("ETCHARION_FIXTURES") else {
        return;
    };
    let path = std::path::Path::new(&root).join("openair-max");
    let loaded = crate::cli::load(&path).unwrap();
    let objects = loaded.board.object_count();
    let start = std::time::Instant::now();
    for _ in 0..10 {
        let copy = loaded.board.clone();
        std::hint::black_box(&copy);
    }
    let clone_ms = start.elapsed().as_secs_f64() * 100.0;
    let shared = std::sync::Arc::new(loaded.board);
    let start = std::time::Instant::now();
    for _ in 0..100_000 {
        std::hint::black_box(std::sync::Arc::clone(&shared));
    }
    let arc_ns = start.elapsed().as_secs_f64() * 1e9 / 100_000.0;
    println!("clone: {objects} objects, {clone_ms:.2} ms each; arc: {arc_ns:.1} ns");
}
