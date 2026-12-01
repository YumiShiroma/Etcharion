use super::stackup_preview::{
    BAND_EDGE, COPPER_MIN, EXPLODE, HOLE_CUT_MIN_MM, MAX_HOLES, MAX_OUTLINE_POINTS, MAX_SLABS,
    MERGE_GAP, SECTION_GAP, SectionHit, SlabKind, THICKNESS_SCALE, band_rects, gap_rects,
    ruler_marks, section_heights,
};
use super::*;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use etcharion_model::{ApertureShape, Layer, LayerSide};

/// A board with `copper` linked copper layers and the stackup they imply.
fn board(copper: usize) -> Board {
    let mut board = Board::new();
    for index in 0..copper {
        board.push(etcharion_model::Layer::new(
            format!("l{index}-F_Cu"),
            LayerKind::Copper,
            etcharion_model::LayerSide::Top,
        ));
    }
    board.stackup = etcharion_model::Stackup::auto_build(&board);
    board
}

/// Adds a rectangular edge layer to a board.
fn outlined(mut board: Board) -> Board {
    let mut edge = Layer::new("Edge", LayerKind::Outline, LayerSide::None);
    let points = [
        Point::new(Nm::new(0), Nm::new(0)),
        Point::new(Nm::new(200_000_000), Nm::new(0)),
        Point::new(Nm::new(200_000_000), Nm::new(150_000_000)),
        Point::new(Nm::new(0), Nm::new(150_000_000)),
    ];
    edge.add_object(ObjectKind::Region, 0, Nm::ZERO, &points, &[]);
    board.push(edge);
    board
}

/// Adds an outline whose inner ring is a routed cutout.
fn cut_outline(mut board: Board) -> Board {
    let mut edge = Layer::new("Edge", LayerKind::Outline, LayerSide::None);
    let outer = [
        Point::new(Nm::new(0), Nm::new(0)),
        Point::new(Nm::new(200_000_000), Nm::new(0)),
        Point::new(Nm::new(200_000_000), Nm::new(150_000_000)),
        Point::new(Nm::new(0), Nm::new(150_000_000)),
    ];
    let hole = [
        Point::new(Nm::new(50_000_000), Nm::new(40_000_000)),
        Point::new(Nm::new(90_000_000), Nm::new(40_000_000)),
        Point::new(Nm::new(90_000_000), Nm::new(70_000_000)),
        Point::new(Nm::new(50_000_000), Nm::new(70_000_000)),
    ];
    edge.add_object(ObjectKind::Region, 0, Nm::ZERO, &outer, &[&hole]);
    board.push(edge);
    board
}

/// Adds a rounded outline with `segments` points to a board.
fn ringed(mut board: Board, segments: usize) -> Board {
    let mut edge = Layer::new("Round", LayerKind::Outline, LayerSide::None);
    let points: Vec<Point> = (0..segments)
        .map(|index| {
            let angle = std::f64::consts::TAU * index as f64 / segments as f64;
            Point::new(
                Nm::new(100_000_000 + (angle.cos() * 90_000_000.0) as i64),
                Nm::new(75_000_000 + (angle.sin() * 65_000_000.0) as i64),
            )
        })
        .collect();
    edge.add_object(ObjectKind::Region, 0, Nm::ZERO, &points, &[]);
    board.push(edge);
    board
}

/// Adds an L-shaped outline, which no convex ring or bounding box describes.
fn notched(mut board: Board) -> Board {
    let mut edge = Layer::new("Edge", LayerKind::Outline, LayerSide::None);
    let points = [
        Point::new(Nm::new(0), Nm::new(0)),
        Point::new(Nm::new(120_000_000), Nm::new(0)),
        Point::new(Nm::new(120_000_000), Nm::new(40_000_000)),
        Point::new(Nm::new(60_000_000), Nm::new(40_000_000)),
        Point::new(Nm::new(60_000_000), Nm::new(100_000_000)),
        Point::new(Nm::new(0), Nm::new(100_000_000)),
    ];
    edge.add_object(ObjectKind::Region, 0, Nm::ZERO, &points, &[]);
    board.push(edge);
    board
}

/// Adds a round drill hit of `diameter` to every `count` position.
fn drilled_with(mut board: Board, count: usize, diameter: i64) -> Board {
    let mut drill = Layer::new("drill", LayerKind::Drill, LayerSide::None);
    let code = drill.alloc_aperture(ApertureShape::Circle {
        diameter: Nm::new(diameter),
    });
    for index in 0..count {
        let centre = Point::new(
            Nm::new(5_000_000 + (index % 40) as i64 * 4_000_000),
            Nm::new(5_000_000 + (index / 40 % 30) as i64 * 4_000_000),
        );
        drill.add_object(ObjectKind::Flash, code, Nm::ZERO, &[centre], &[]);
    }
    board.push(drill);
    board
}

/// Adds `count` 0.3 mm drill hits inside the test outline.
fn drilled(board: Board, count: usize) -> Board {
    drilled_with(board, count, 300_000)
}

/// Adds a trace of `width` between two points on one layer.
fn traced(mut board: Board, layer: usize, from: Point, to: Point, width: i64) -> Board {
    board.layers[layer].add_object(ObjectKind::Trace, 0, Nm::new(width), &[from, to], &[]);
    board
}

fn locale() -> Localizer {
    Localizer::new("en").expect("the test locale loads")
}

const BOUNDS: [f32; 4] = [0.0, 0.0, 200.0, 150.0];

fn refreshed(board: Board) -> StackupView {
    let board = SharedBoard::new(board);
    let mut view = StackupView::default();
    view.refresh(&board, BOUNDS, &locale(), "en");
    view
}

#[test]
fn the_cached_copy_is_built_once_per_stackup() {
    let board = SharedBoard::new(drilled(outlined(board(10)), 500));
    let localizer = locale();
    let mut view = StackupView::default();
    view.refresh(&board, BOUNDS, &localizer, "en");
    let slabs = view.slabs.len();
    assert_eq!(slabs, 19, "ten copper layers make nineteen rows");
    assert_eq!(view.built, slabs, "the first frame built the diagram");
    assert_eq!(view.holes.len(), 0, "a 0.3 mm hit is cut, not marked");
    assert_eq!(
        view.slabs[0].holes.len(),
        MAX_HOLES,
        "the drill sample reached its cap"
    );
    assert_eq!(
        view.built_holes,
        MAX_HOLES * slabs,
        "a cut hit meets every plate"
    );

    view.refresh(&board, BOUNDS, &localizer, "en");
    assert_eq!(view.built, 0, "an idle frame rebuilds no slab");
    assert_eq!(view.built_holes, 0, "an idle frame rebuilds no hole");
    assert_eq!(view.slabs.len(), slabs);
    assert_eq!(view.rows.len(), 19);
}

#[test]
fn a_row_edit_rebuilds_the_copy_and_keeps_the_revision() {
    let mut board = SharedBoard::new(board(10));
    let localizer = locale();
    let mut view = StackupView::default();
    view.refresh(&board, BOUNDS, &localizer, "en");
    assert_eq!(view.built, 19);
    let revision = board.revision();
    let before = view.total_label.clone();

    board.edit_stackup(|stackup| stackup.layers[0].thickness_nm *= 2);
    assert_eq!(
        board.revision(),
        revision,
        "a stackup row is data, not artwork"
    );
    view.refresh(&board, BOUNDS, &localizer, "en");
    assert_eq!(view.built, 19, "the thickness moved the cached copy");
    assert_ne!(view.total_label, before, "the total follows the row");
}

#[test]
fn the_row_fingerprint_moves_with_every_field_a_row_shows() {
    let plain = board(10);
    let first = stackup_signature(&plain);
    assert_eq!(first, stackup_signature(&plain), "reading twice is stable");

    for change in [
        Box::new(|stackup: &mut etcharion_model::Stackup| {
            stackup.layers[1].thickness_nm += 1;
        }) as Box<dyn Fn(&mut etcharion_model::Stackup)>,
        Box::new(|stackup| stackup.layers[1].name.push('x')),
        Box::new(|stackup| stackup.layers[1].material.push('x')),
        Box::new(|stackup| stackup.layers[0].layer_index = Some(9)),
    ] {
        let mut plain = plain.clone();
        change(&mut plain.stackup);
        assert_ne!(
            first,
            stackup_signature(&plain),
            "a changed row is a new fingerprint"
        );
    }
}

#[test]
fn a_board_edit_rebuilds_the_copy_and_moves_the_revision() {
    let mut board = SharedBoard::new(outlined(board(2)));
    let localizer = locale();
    let mut view = StackupView::default();
    view.refresh(&board, BOUNDS, &localizer, "en");
    assert_eq!(view.built, 3);

    let revision = board.revision();
    board.layers[0].add_object(
        ObjectKind::Trace,
        0,
        Nm::new(200_000),
        &[
            Point::new(Nm::new(90_000_000), Nm::new(70_000_000)),
            Point::new(Nm::new(110_000_000), Nm::new(70_000_000)),
        ],
        &[],
    );
    assert!(
        board.revision() > revision,
        "the artwork moved the revision"
    );
    view.refresh(&board, BOUNDS, &localizer, "en");
    assert_eq!(view.built, 3, "the board edit moved the cached copy");
    assert!(
        view.slabs
            .iter()
            .any(|slab| slab.kind == SlabKind::Copper && !slab.inlays.is_empty()),
        "the new trace reaches the copper plate"
    );
}

fn ordered_board() -> Board {
    let mut board = Board::new();
    for (name, side) in [
        ("top", etcharion_model::LayerSide::Top),
        ("int1", etcharion_model::LayerSide::Inner),
        ("int2", etcharion_model::LayerSide::Inner),
        ("bot", etcharion_model::LayerSide::Bottom),
    ] {
        board.push(etcharion_model::Layer::new(name, LayerKind::Copper, side));
    }
    board
}

#[test]
fn rows_follow_the_board_and_number_dielectrics_by_position() {
    let mut board = ordered_board();
    board.stackup = etcharion_model::Stackup {
        layers: vec![
            StackupLayer::dielectric("Core", 100_000, "FR-4"),
            StackupLayer::dielectric("Core", 150_000, "FR-4"),
        ],
    };
    let board = SharedBoard::new(board);
    let localizer = locale();
    let mut view = StackupView::default();
    view.refresh(&board, BOUNDS, &localizer, "en");

    let kinds: Vec<_> = view.rows.iter().map(|row| row.row.kind).collect();
    assert_eq!(
        kinds,
        vec![
            etcharion_model::StackupKind::Copper,
            etcharion_model::StackupKind::Dielectric,
            etcharion_model::StackupKind::Copper,
            etcharion_model::StackupKind::Dielectric,
            etcharion_model::StackupKind::Copper,
            etcharion_model::StackupKind::Dielectric,
            etcharion_model::StackupKind::Copper,
        ]
    );
    let names: Vec<_> = view
        .rows
        .iter()
        .filter(|row| row.row.kind == etcharion_model::StackupKind::Dielectric)
        .map(|row| row.row.name.as_str())
        .collect();
    assert_eq!(names, ["Prepreg 1", "Prepreg 2", "Prepreg 3"]);
    let sum: i64 = view.rows.iter().map(|row| row.row.thickness_nm).sum();
    assert_eq!(view.total_label, format!("{:.3} mm", Nm::new(sum).to_mm()));
}

#[test]
fn a_copper_layer_missing_from_the_stackup_is_added() {
    let mut board = ordered_board();
    board.stackup.layers = vec![StackupLayer {
        thickness_nm: 70_000,
        material: "2 oz".to_owned(),
        ..StackupLayer::copper("int1", 1, 70_000)
    }];
    let board = SharedBoard::new(board);
    let localizer = locale();
    let mut view = StackupView::default();
    view.refresh(&board, BOUNDS, &localizer, "en");

    assert!(view.rows[0].added);
    assert_eq!(view.rows[0].row.material, "2 oz");
    assert_eq!(view.rows[0].row.thickness_nm, 70_000);
    assert!(!view.rows[2].added, "the stored int1 row is not added");
}

#[test]
fn the_chip_reason_names_the_first_mismatch() {
    let mut board = board(2);
    board.stackup.layers[1].thickness_nm = 0;
    let board = SharedBoard::new(board);
    let localizer = locale();
    let mut view = StackupView::default();
    view.refresh(&board, BOUNDS, &localizer, "en");

    assert!(!view.consistent);
    let reason = view.reason.as_deref().unwrap_or_default();
    assert!(reason.contains("Prepreg 1"), "the reason is {reason}");
}

#[test]
fn a_malformed_stackup_stops_at_the_preview_cap() {
    // A board longer than the slab cap still draws a bounded diagram,
    // whatever the stored stackup says.
    let board = SharedBoard::new(board(150));
    let mut view = StackupView::default();
    view.refresh(&board, BOUNDS, &locale(), "en");
    assert_eq!(view.slabs.len(), MAX_SLABS, "the diagram is bounded");
}

#[test]
fn the_hole_sample_is_bounded_and_deterministic() {
    let board = SharedBoard::new(drilled(outlined(board(2)), 10_000));
    let mut first = StackupView::default();
    first.refresh(&board, BOUNDS, &locale(), "en");
    let mut second = StackupView::default();
    second.refresh(&board, BOUNDS, &locale(), "en");
    assert_eq!(
        first.slabs[0].holes.len(),
        MAX_HOLES,
        "the sample stops at the cap"
    );
    assert_eq!(first.slabs, second.slabs, "the stride is deterministic");

    first.refresh(&board, BOUNDS, &locale(), "en");
    assert_eq!(first.built_holes, 0, "the cached holes are not rebuilt");
}

#[test]
fn a_via_below_the_cut_threshold_stays_a_top_face_mark() {
    let diameter = (HOLE_CUT_MIN_MM * 1_000_000.0 * 0.5) as i64;
    let view = refreshed(drilled_with(outlined(board(2)), 1, diameter));
    assert_eq!(view.holes.len(), 1, "the small via is a mark");
    assert!(
        view.slabs.iter().all(|slab| slab.holes.is_empty()),
        "a small via is not cut through the plates"
    );

    let cut = refreshed(drilled(outlined(board(2)), 1));
    assert_eq!(cut.holes.len(), 0, "a 0.3 mm hit is cut");
    assert!(
        cut.slabs.iter().all(|slab| slab.holes.len() == 1),
        "a cut hit meets every plate"
    );
}

#[test]
fn a_board_without_an_outline_keeps_the_rectangle_plates() {
    let view = refreshed(board(4));
    assert_eq!(view.slabs.len(), 7);
    let plates: Vec<_> = view
        .slabs
        .iter()
        .filter(|slab| slab.kind == SlabKind::Dielectric)
        .collect();
    assert_eq!(plates.len(), 3);
    assert!(
        plates
            .iter()
            .all(|slab| slab.bodies.iter().all(|body| body.outer.len() == 4)
                && slab.inlays.is_empty()),
        "the fallback plate is the bounds rectangle"
    );
}

#[test]
fn a_ten_thousand_point_outline_is_sampled_to_the_cap() {
    let view = refreshed(ringed(board(2), 10_000));
    assert_eq!(view.slabs.len(), 3);
    let plate = view
        .slabs
        .iter()
        .find(|slab| slab.kind == SlabKind::Dielectric)
        .map(|slab| &slab.bodies[0])
        .expect("the dielectric plate is the outline");
    assert_eq!(
        plate.outer.len(),
        MAX_OUTLINE_POINTS,
        "the ring keeps at most {MAX_OUTLINE_POINTS} points"
    );
}

#[test]
fn a_notched_outline_is_not_its_bounding_rectangle() {
    let view = refreshed(notched(board(2)));
    let plate = view
        .slabs
        .iter()
        .find(|slab| slab.kind == SlabKind::Dielectric)
        .map(|slab| &slab.bodies[0])
        .expect("the dielectric plate is the outline");
    assert_eq!(plate.outer.len(), 6, "every notch corner survives");
    let area = plate
        .triangles
        .iter()
        .map(|triangle| {
            let [a, b, c] = triangle.map(|index| plate.outer[index as usize]);
            ((b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])) * 0.5
        })
        .sum::<f32>()
        .abs();
    assert!(
        area < view.plan[0] * view.plan[1] * 0.9,
        "the L is smaller than its box"
    );
}

#[test]
fn two_copper_rows_make_two_copper_faces_and_one_dielectric_plate() {
    let board = traced(
        traced(
            outlined(board(2)),
            0,
            Point::new(Nm::new(10_000_000), Nm::new(10_000_000)),
            Point::new(Nm::new(40_000_000), Nm::new(10_000_000)),
            200_000,
        ),
        1,
        Point::new(Nm::new(10_000_000), Nm::new(20_000_000)),
        Point::new(Nm::new(40_000_000), Nm::new(20_000_000)),
        200_000,
    );
    let view = refreshed(board);
    let copper: Vec<_> = view
        .slabs
        .iter()
        .filter(|slab| slab.kind == SlabKind::Copper)
        .collect();
    let dielectric: Vec<_> = view
        .slabs
        .iter()
        .filter(|slab| slab.kind == SlabKind::Dielectric)
        .collect();
    assert_eq!(copper.len(), 2, "one copper face per copper row");
    assert_eq!(dielectric.len(), 1, "one dielectric plate");
    assert!(
        copper.iter().all(|slab| !slab.inlays.is_empty()),
        "each copper row draws its own trace"
    );
    assert!(
        copper
            .iter()
            .all(|slab| slab.bodies.iter().all(|body| body.outer.len() == 4)),
        "the copper row is a slice of the board body, not a flying trace"
    );
    assert!(
        dielectric[0].inlays.is_empty(),
        "laminate carries no artwork"
    );
    assert_eq!(
        dielectric[0].bodies[0].walls.len(),
        4,
        "the plate has four walls"
    );
}

#[test]
fn four_copper_rows_sit_at_the_stackup_elevations() {
    let mut board = board(4);
    for (index, thickness) in [35_000, 100_000, 35_000, 200_000, 35_000, 150_000, 35_000]
        .into_iter()
        .enumerate()
    {
        board.stackup.layers[index].thickness_nm = thickness;
    }
    let view = refreshed(outlined(board));
    assert_eq!(view.slabs.len(), 7);
    assert_eq!(
        view.slabs
            .iter()
            .filter(|slab| slab.kind == SlabKind::Copper)
            .count(),
        4,
        "four copper foils survive the art pass"
    );
    let mut above = 0.0;
    for (index, (slab, row)) in view.slabs.iter().zip(&view.rows).enumerate() {
        let expected = Nm::new(row.row.thickness_nm).to_mm() * THICKNESS_SCALE;
        assert!(
            (slab.drop as f64 - expected).abs() < 1e-3,
            "the slab follows its row thickness"
        );
        assert!(
            (slab.elevation as f64 - above).abs() < 1e-2,
            "the face sits below the material above it, seam or not"
        );
        assert!(
            (slab.offset as f64 - EXPLODE * index as f64).abs() < 1e-3,
            "the row carries the seam the Gaps toggle would open"
        );
        above += slab.drop as f64;
    }
    assert!(
        (view.lift - above as f32).abs() < 1e-2,
        "the rows cover the whole stack"
    );
}

#[test]
fn the_explosion_is_monotonic_and_keeps_the_rows_proportional() {
    let view = refreshed(outlined(board(4)));
    let mut previous = f32::NEG_INFINITY;
    for (index, slab) in view.slabs.iter().enumerate() {
        let expected = index as f32 * EXPLODE as f32;
        assert!(
            (slab.offset - expected).abs() < 1e-3,
            "row {index} is offset by one fixed gap per row above it"
        );
        assert!(slab.offset > previous, "the gaps never collapse or reverse");
        previous = slab.offset;
    }
    for (slab, row) in view.slabs.iter().zip(&view.rows) {
        let expected = Nm::new(row.row.thickness_nm).to_mm() * THICKNESS_SCALE;
        assert!(
            (slab.drop as f64 - expected).abs() < 1e-3,
            "the explosion adds air, not thickness"
        );
    }
    let stacked: f32 = view.slabs.iter().map(|slab| slab.drop).sum();
    assert!(
        (view.lift - stacked).abs() < 1e-3,
        "the material total is untouched"
    );
    assert!(
        view.stack > view.lift,
        "the diagram is taller than the material by the seams"
    );
}

#[test]
fn a_two_copper_board_puts_a_dielectric_plate_between_the_foils() {
    let view = refreshed(outlined(board(2)));
    let kinds: Vec<_> = view.slabs.iter().map(|slab| slab.kind).collect();
    assert_eq!(
        kinds,
        [SlabKind::Copper, SlabKind::Dielectric, SlabKind::Copper],
        "the laminate sits inside the two foils, not beside them"
    );
}

/// The horizontal span of a projected face, in pre-scale units.
fn span(face: &stackup_preview::Face) -> f32 {
    let min = face
        .outer
        .iter()
        .map(|point| point[0])
        .fold(f32::INFINITY, f32::min);
    let max = face
        .outer
        .iter()
        .map(|point| point[0])
        .fold(f32::NEG_INFINITY, f32::max);
    max - min
}

#[test]
fn the_dielectric_face_is_the_board_outline_not_the_copper() {
    let board = traced(
        outlined(board(2)),
        0,
        Point::new(Nm::new(90_000_000), Nm::new(70_000_000)),
        Point::new(Nm::new(110_000_000), Nm::new(70_000_000)),
        200_000,
    );
    let view = refreshed(board);
    let dielectric = view
        .slabs
        .iter()
        .find(|slab| slab.kind == SlabKind::Dielectric)
        .map(|slab| &slab.bodies[0])
        .expect("the dielectric plate is the outline");
    let copper = view
        .slabs
        .iter()
        .find(|slab| slab.kind == SlabKind::Copper && !slab.inlays.is_empty())
        .and_then(|slab| slab.inlays.first())
        .expect("the top foil draws its trace");
    assert_eq!(dielectric.outer.len(), 4, "the plate is the outline ring");
    assert!(
        span(dielectric) > span(copper) * 3.0,
        "the body spans the board, the foil only its artwork"
    );
}

#[test]
fn a_copper_plate_edge_differs_from_the_laminate_edge() {
    let view = refreshed(outlined(board(2)));
    let copper = view
        .slabs
        .iter()
        .find(|slab| slab.kind == SlabKind::Copper)
        .expect("a copper row");
    let dielectric = view
        .slabs
        .iter()
        .find(|slab| slab.kind == SlabKind::Dielectric)
        .expect("a dielectric row");
    assert_ne!(
        copper.edge, dielectric.edge,
        "each material's cut line has its own colour"
    );
    let [r, g, b, _] = copper.edge.to_array();
    assert!(
        r > g && g > b,
        "the copper cut line is a dark amber, not white"
    );
    let [r, g, b, _] = dielectric.edge.to_array();
    assert!(
        g >= r && g >= b && r < 60,
        "the laminate cut line is a near-black green"
    );
    for slab in &view.slabs {
        assert_ne!(slab.edge, slab.top, "the edge is not the face fill");
        assert_ne!(slab.edge, slab.side, "the edge is not the wall fill");
        let [r, g, b, _] = slab.edge.to_array();
        assert!(
            !(r > 200 && g < 80 && b < 80),
            "no plate is outlined in bright red"
        );
        assert!(
            !(r > 200 && g > 200 && b > 200),
            "no plate is outlined in white"
        );
    }
}

#[test]
fn a_copper_row_paints_one_solid_face_and_one_darker_artwork() {
    let board = traced(
        outlined(board(2)),
        0,
        Point::new(Nm::new(90_000_000), Nm::new(70_000_000)),
        Point::new(Nm::new(110_000_000), Nm::new(70_000_000)),
        200_000,
    );
    let view = refreshed(board);
    let copper = view
        .slabs
        .iter()
        .find(|slab| slab.kind == SlabKind::Copper)
        .expect("a copper row");
    let dielectric = view
        .slabs
        .iter()
        .find(|slab| slab.kind == SlabKind::Dielectric)
        .expect("a dielectric row");
    for slab in [copper, dielectric] {
        assert_eq!(
            slab.side.to_array(),
            [44, 50, 42, 255],
            "the wall is the darker shade"
        );
    }
    assert_eq!(
        copper.top.to_array(),
        [214, 148, 58, 255],
        "the copper row's face is the flat amber of the table, not laminate"
    );
    assert_eq!(
        dielectric.top.to_array(),
        [70, 78, 68, 255],
        "laminate keeps its body tone"
    );
    assert_eq!(
        dielectric.inlay.to_array(),
        [70, 78, 68, 255],
        "a dielectric plate carries no darker artwork"
    );
    let face = copper.top.to_array();
    let art = copper.inlay.to_array();
    assert!(
        art[..3]
            .iter()
            .zip(&face[..3])
            .all(|(art, face)| art < face),
        "the artwork is one tone darker than the face: {art:?} over {face:?}"
    );
    assert!(
        !copper.inlays.is_empty(),
        "the trace is laid over the solid face as texture"
    );
    let band = view
        .bands
        .iter()
        .find(|band| band.slab == SlabKind::Copper)
        .expect("the copper band");
    assert_eq!(
        band.fill.to_array(),
        face,
        "the 2D band reads the same solid copper as the 2.5D face"
    );
}

#[test]
fn the_height_bar_reads_the_stackup_total() {
    let view = refreshed(outlined(board(4)));
    let total: f64 = view
        .rows
        .iter()
        .map(|row| Nm::new(row.row.thickness_nm).to_mm())
        .sum();
    assert!(
        (f64::from(view.lift) - total * THICKNESS_SCALE).abs() < 1e-2,
        "the bar is the material's proportional height"
    );
    assert_eq!(view.total_label, format!("{total:.3} mm"));
    assert!(
        view.stack > view.lift,
        "the seams are not counted into the bar"
    );
}

#[test]
fn the_cache_key_still_covers_the_stackup_and_the_board() {
    let mut board = SharedBoard::new(outlined(board(2)));
    let localizer = locale();
    let mut view = StackupView::default();
    view.refresh(&board, BOUNDS, &localizer, "en");
    let slabs = view.built;
    assert!(slabs > 0, "the first frame built the diagram");

    view.refresh(&board, BOUNDS, &localizer, "en");
    assert_eq!(view.built, 0, "the stackup and the board are unchanged");

    board.edit_stackup(|stackup| stackup.layers[1].thickness_nm += 10_000);
    view.refresh(&board, BOUNDS, &localizer, "en");
    assert_eq!(view.built, slabs, "a row edit still rebuilds the diagram");

    board.layers[0].add_object(
        ObjectKind::Trace,
        0,
        Nm::new(200_000),
        &[
            Point::new(Nm::new(10_000_000), Nm::new(10_000_000)),
            Point::new(Nm::new(20_000_000), Nm::new(10_000_000)),
        ],
        &[],
    );
    view.refresh(&board, BOUNDS, &localizer, "en");
    assert_eq!(view.built, slabs, "a board edit still rebuilds the diagram");
}

#[test]
fn an_internal_outline_cutout_is_a_hole_in_the_plate() {
    let view = refreshed(cut_outline(board(2)));
    let plate = view
        .slabs
        .iter()
        .find(|slab| slab.kind == SlabKind::Dielectric)
        .map(|slab| &slab.bodies[0])
        .expect("the dielectric plate is the outline");
    assert_eq!(plate.outer.len(), 4, "the outer ring keeps its rectangle");
    assert_eq!(plate.holes.len(), 1, "the routed cutout is one hole");
    assert_eq!(plate.holes[0].len(), 4, "the hole keeps its own ring");
}

#[test]
fn a_drill_hit_appears_in_every_plate_and_its_side_walls() {
    let view = refreshed(drilled(outlined(board(2)), 1));
    assert_eq!(view.slabs.len(), 3);
    for slab in &view.slabs {
        assert_eq!(slab.holes.len(), 1, "the hole reaches every plate");
        let hole = &slab.holes[0];
        assert!(
            hole.ring.len() >= 3,
            "the hole keeps a plan ring to extrude a wall from"
        );
        assert!(slab.drop > 0.0, "the wall descends through the plate");
    }
}

#[test]
fn a_copper_face_follows_its_layer_not_the_outline_rectangle() {
    let board = traced(
        outlined(board(2)),
        0,
        Point::new(Nm::new(90_000_000), Nm::new(70_000_000)),
        Point::new(Nm::new(110_000_000), Nm::new(70_000_000)),
        200_000,
    );
    let view = refreshed(board);
    let top = view
        .slabs
        .iter()
        .find(|slab| slab.kind == SlabKind::Copper && !slab.inlays.is_empty())
        .expect("the top copper row draws its trace");
    assert_eq!(top.inlays.len(), 1, "one trace segment is one silhouette");
    let face = &top.inlays[0];
    assert_eq!(face.outer.len(), 4, "the trace is a band, not the plate");
    let (min, max) = face
        .outer
        .iter()
        .fold((f32::INFINITY, f32::NEG_INFINITY), |(min, max), point| {
            (min.min(point[0]), max.max(point[0]))
        });
    assert!(
        max - min < view.plan[0] * 0.3,
        "a trace in the middle is a small shape, not a full plate"
    );
}

/// The window's body, drawn on a board a test can inspect.
struct Probe {
    board: SharedBoard,
    view: StackupView,
    localizer: Localizer,
    open: bool,
    bounds: [f32; 4],
}

impl Probe {
    fn new(copper: usize) -> Self {
        Self {
            board: SharedBoard::new(board(copper)),
            view: StackupView::default(),
            localizer: locale(),
            open: true,
            bounds: BOUNDS,
        }
    }
}

#[test]
fn drawing_the_window_leaves_the_board_revision_alone() {
    let mut harness = Harness::new_ui_state(
        |ui, probe: &mut Probe| {
            crate::Theme::Dark.apply(ui.ctx());
            probe
                .view
                .refresh(&probe.board, probe.bounds, &probe.localizer, "en");
            egui::ScrollArea::vertical().show(ui, |ui| {
                header(ui, &mut probe.board, &probe.view, &probe.localizer);
                rows(ui, &mut probe.view, &mut probe.board, &probe.localizer);
                actions(ui, &probe.view, &mut probe.board, &probe.localizer);
                issues(ui, &probe.view);
                preview(ui, &mut probe.view, crate::Theme::Dark, &probe.localizer);
            });
        },
        Probe::new(10),
    );
    for _ in 0..3 {
        harness.run();
    }
    assert_eq!(
        harness.state().board.revision(),
        0,
        "no frame takes a mutable borrow of the board"
    );
    assert_eq!(harness.state().view.built, 0, "the copy is not rebuilt");
}

#[test]
fn the_title_bar_closes_the_window_on_the_first_frames() {
    let mut harness = Harness::new_ui_state(
        |ui, probe: &mut Probe| {
            crate::Theme::Dark.apply(ui.ctx());
            probe
                .view
                .refresh(&probe.board, probe.bounds, &probe.localizer, "en");
            floating_window(None, "stackup-probe", "Stackup", [600.0, 640.0])
                .open(&mut probe.open)
                .show(ui.ctx(), |ui| {
                    header(ui, &mut probe.board, &probe.view, &probe.localizer);
                    rows(ui, &mut probe.view, &mut probe.board, &probe.localizer);
                    preview(ui, &mut probe.view, crate::Theme::Dark, &probe.localizer);
                });
        },
        Probe::new(10),
    );
    harness.run();
    harness.get_by_label("Close window").click();
    harness.run();
    assert!(!harness.state().open, "the title cross closes the window");
}

/// The measurement behind `docs/metrics-log.md` 0.0.777.
///
/// The window body on a synthetic ten-layer board with 400 drill hits: the
/// first frame builds the cached copy, the frames after it read it. A second
/// pass times the preview alone, which is the draw cost the cache protects.
/// Run with `cargo test -p etcharion-ui the_stackup_window_measures --
/// --ignored --nocapture`.
#[test]
#[ignore]
fn the_stackup_window_measures_its_frames() {
    let mut probe = Probe::new(10);
    probe.board = SharedBoard::new(drilled(ringed(board(10), 10_000), 10_000));
    let ctx = egui::Context::default();
    crate::Theme::Dark.apply(&ctx);
    let input = |frame: usize| {
        let mut input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(1280.0, 720.0),
            )),
            ..egui::RawInput::default()
        };
        input.time = Some(frame as f64 / 60.0);
        input
    };
    let mut frames = Vec::new();
    let mut built = 0;
    let mut built_holes = 0;
    for frame in 0..30 {
        let started = std::time::Instant::now();
        let mut output = ctx.run_ui(input(frame), |ctx| {
            probe
                .view
                .refresh(&probe.board, probe.bounds, &probe.localizer, "en");
            floating_window(None, "stackup-measure", "Stackup", [600.0, 640.0]).show(ctx, |ui| {
                header(ui, &mut probe.board, &probe.view, &probe.localizer);
                rows(ui, &mut probe.view, &mut probe.board, &probe.localizer);
                actions(ui, &probe.view, &mut probe.board, &probe.localizer);
                issues(ui, &probe.view);
                preview(ui, &mut probe.view, crate::Theme::Dark, &probe.localizer);
            });
        });
        output.textures_delta.clear();
        built += probe.view.built;
        built_holes += probe.view.built_holes;
        frames.push(started.elapsed().as_secs_f64() * 1000.0);
    }
    let first = frames[0];
    let mut warm = frames[4..].to_vec();
    warm.sort_by(f64::total_cmp);
    let window_median = warm[warm.len() / 2];

    let mut draws = Vec::new();
    for frame in 0..30 {
        let started = std::time::Instant::now();
        let mut output = ctx.run_ui(input(frame), |ui| {
            egui::CentralPanel::default().show(ui, |ui| {
                preview(ui, &mut probe.view, crate::Theme::Dark, &probe.localizer)
            });
        });
        output.textures_delta.clear();
        draws.push(started.elapsed().as_secs_f64() * 1000.0);
    }
    let mut warm_draws = draws[4..].to_vec();
    warm_draws.sort_by(f64::total_cmp);
    println!(
        "19 rows, {} holes: first frame {first:.3} ms, window median {window_median:.3} ms, \
         preview draw {:.3} ms, idle builds {built} slabs / {built_holes} holes over 30 frames, \
         revision {}",
        probe.view.holes.len(),
        warm_draws[warm_draws.len() / 2],
        probe.board.revision()
    );
}

#[test]
fn the_section_is_the_default_view() {
    let view = StackupView::default();
    assert_eq!(view.options.mode, StackView::Section);
    assert!(view.options.real_heights, "a fresh view keeps real heights");
    assert!(!view.options.gaps, "a fresh view draws the stack tight");
    assert!(view.options.names, "a fresh view names its rows");
    for mode in [StackView::Cutaway, StackView::Exploded] {
        let view = StackupView {
            options: super::ViewOptions {
                mode,
                ..super::ViewOptions::default()
            },
            ..StackupView::default()
        };
        assert_eq!(view.options.mode, mode, "both 2.5D views are offered");
    }
}

#[path = "stackup_section_tests.rs"]
mod section;

#[path = "stackup_face_tests.rs"]
mod face;
