//! Face tests for the 2.5D stackup pane: artwork strokes and top-face holes.
//!
//! The plate's face stays the flat copper of its row; the layer's artwork is
//! laid over it as one-point outlines, and a hole is a dark ellipse with a
//! hairline rim that grows a wall only above `2×`. The tests paint the real
//! preview into a harness and read the shapes that reached the painter, so a
//! fill cannot slip back in unnoticed.

use super::super::zoom::Fitted;
use super::stackup_preview::MAX_ARTWORK_STROKES;
use super::*;
use egui_kittest::kittest::Queryable;

/// The pane the painted tests draw in.
fn pane() -> egui::Rect {
    egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(900.0, 340.0))
}

/// A refreshed probe on `board`, switched to the 2.5D cutaway.
fn probe_for(board: Board) -> Probe {
    let mut probe = Probe::new(2);
    probe.board = SharedBoard::new(board);
    probe
        .view
        .refresh(&probe.board, probe.bounds, &probe.localizer, "en");
    probe.view.options.mode = StackView::Cutaway;
    probe
}

/// The copper and artwork tones of a painted pane, and its shapes.
struct Painted {
    copper: egui::Color32,
    artwork: egui::Color32,
    shapes: Vec<egui::Shape>,
}

/// Paints the 2.5D preview at `zoom` and returns what reached the painter.
fn painted(board: Board, zoom: f32) -> Painted {
    let mut probe = probe_for(board);
    let fitted = Fitted {
        pane: pane(),
        body: pane(),
    };
    probe
        .view
        .transform
        .zoom_about(fitted, pane().center(), zoom);
    let mut harness = Harness::builder().with_size([900.0, 500.0]).build_ui_state(
        |ui, probe: &mut Probe| {
            crate::Theme::Dark.apply(ui.ctx());
            render::preview(ui, &mut probe.view, crate::Theme::Dark, &probe.localizer);
        },
        probe,
    );
    harness.run();
    let slab = harness
        .state()
        .view
        .slabs
        .iter()
        .find(|slab| slab.kind == SlabKind::Copper)
        .expect("a copper row");
    let (copper, artwork) = (slab.top, slab.inlay);
    let shapes = harness
        .output()
        .shapes
        .iter()
        .map(|clipped| clipped.shape.clone())
        .collect();
    Painted {
        copper,
        artwork,
        shapes,
    }
}

/// The fill of a painted path, when the shape is a path.
fn fill_of(shape: &egui::Shape) -> Option<egui::Color32> {
    match shape {
        egui::Shape::Path(path) => Some(path.fill),
        _ => None,
    }
}

/// The stroke colour of a painted path, when the shape is a path.
fn stroke_colour(shape: &egui::Shape) -> Option<egui::Color32> {
    match shape {
        egui::Shape::Path(path) => match path.stroke.color {
            egui::epaint::ColorMode::Solid(colour) => Some(colour),
            _ => None,
        },
        _ => None,
    }
}

/// Whether a mesh carries `colour` on any of its vertices.
fn mesh_has(shape: &egui::Shape, colour: egui::Color32) -> bool {
    matches!(shape, egui::Shape::Mesh(mesh) if mesh.vertices.iter().any(|v| v.color == colour))
}

/// Adds `count` horizontal traces to the first copper layer, inside the board.
fn dense(mut board: Board, count: usize) -> Board {
    for index in 0..count {
        let y = 4_000_000 + index as i64 * 250_000;
        board = traced(
            board,
            0,
            Point::new(Nm::new(20_000_000), Nm::new(y)),
            Point::new(Nm::new(180_000_000), Nm::new(y)),
            150_000,
        );
    }
    board
}

#[test]
fn the_face_is_flat_copper_and_the_artwork_is_strokes_only() {
    let board = traced(
        outlined(board(2)),
        0,
        Point::new(Nm::new(90_000_000), Nm::new(70_000_000)),
        Point::new(Nm::new(110_000_000), Nm::new(70_000_000)),
        200_000,
    );
    let painted = painted(board, 1.0);
    assert_eq!(
        painted.copper.to_array(),
        [214, 148, 58, 255],
        "the plate's face stays the flat amber copper"
    );
    let strokes: Vec<&egui::Shape> = painted
        .shapes
        .iter()
        .filter(|shape| stroke_colour(shape) == Some(painted.artwork))
        .collect();
    assert_eq!(strokes.len(), 1, "the trace is one outline, not a field");
    for shape in &strokes {
        let egui::Shape::Path(path) = shape else {
            panic!("the artwork is a line, not a filled shape");
        };
        assert!(path.closed, "a trace outline closes");
        assert_eq!(path.stroke.width, 1.0, "the line is one point wide");
        assert_eq!(
            path.fill,
            egui::Color32::TRANSPARENT,
            "the artwork contributes no fill"
        );
    }
    assert!(
        !painted.shapes.iter().any(
            |shape| fill_of(shape) == Some(painted.artwork) || mesh_has(shape, painted.artwork)
        ),
        "no artwork shape is filled"
    );
    assert!(
        painted
            .shapes
            .iter()
            .any(|shape| mesh_has(shape, painted.copper)),
        "the plate below the strokes is one flat copper mesh"
    );
}

#[test]
fn the_stroke_cap_is_per_plate_and_the_header_says_so_when_it_bites() {
    let view = refreshed(dense(outlined(board(2)), 300));
    assert!(view.artwork_thinned, "300 traces pass the per-plate cap");
    let slab = view
        .slabs
        .iter()
        .find(|slab| slab.kind == SlabKind::Copper)
        .expect("a copper row");
    let screen = |point: [f32; 2], down: f32| egui::pos2(point[0] * 3.0, point[1] * 3.0 + down);
    let row = render::row(&screen, &view, slab, false, 1.0);
    let (rings, thinned) = render::artwork_strokes(&row, slab.inlays.iter(), MAX_ARTWORK_STROKES);
    assert_eq!(
        rings.len(),
        MAX_ARTWORK_STROKES,
        "the cap bounds the strokes drawn on one plate"
    );
    assert!(thinned, "the cap reports that it left artwork out");

    let probe = probe_for(dense(outlined(board(2)), 300));
    let mut harness = Harness::new_ui_state(
        |ui, probe: &mut Probe| {
            crate::Theme::Dark.apply(ui.ctx());
            header(ui, &mut probe.board, &probe.view, &probe.localizer);
        },
        probe,
    );
    harness.run();
    assert!(
        harness.query_by_label("artwork thinned").is_some(),
        "the header says it once when the cap bites"
    );
}

#[test]
fn a_hole_is_a_dark_fill_with_a_hairline_rim_and_no_wall_at_the_fit() {
    let painted = painted(drilled_with(outlined(board(2)), 1, 5_000_000), 1.0);
    let holes: Vec<&egui::Shape> = painted
        .shapes
        .iter()
        .filter(|shape| fill_of(shape) == Some(render::HOLE_FILL))
        .collect();
    assert!(!holes.is_empty(), "the drill is visible on the face");
    for shape in &holes {
        let egui::Shape::Path(path) = shape else {
            panic!("a hole is a filled ellipse, not a mesh");
        };
        assert!(path.closed, "the rim closes around the hole");
        assert_eq!(path.stroke.width, 1.0, "the rim is a hairline");
        assert_eq!(
            stroke_colour(shape),
            Some(render::PLATING),
            "the rim is the plating tone"
        );
    }
    assert!(
        !painted
            .shapes
            .iter()
            .any(|shape| mesh_has(shape, render::HOLE_FILL)),
        "no hole wall is drawn at the fit"
    );
}

#[test]
fn a_hole_grows_its_wall_only_above_twice_the_fit() {
    let at_two = painted(drilled_with(outlined(board(2)), 1, 5_000_000), 2.0);
    assert!(
        !at_two
            .shapes
            .iter()
            .any(|shape| mesh_has(shape, render::HOLE_FILL)),
        "exactly 2× is still the fit's rule"
    );
    let above = painted(drilled_with(outlined(board(2)), 1, 5_000_000), 3.0);
    assert!(
        above
            .shapes
            .iter()
            .any(|shape| mesh_has(shape, render::HOLE_FILL)),
        "above 2× the wall appears"
    );
}

#[test]
fn a_hole_under_one_and_a_half_points_is_skipped() {
    let ring = |width: f32| -> Vec<egui::Pos2> {
        (0..12)
            .map(|index| {
                let angle = std::f32::consts::TAU * index as f32 / 12.0;
                egui::pos2(
                    10.0 + width * 0.5 * angle.cos(),
                    10.0 + width * 0.16 * angle.sin(),
                )
            })
            .collect()
    };
    assert!(
        render::hole_mark(&ring(1.4), 4.0, 1.0).is_none(),
        "a hit under 1.5 points is skipped, not grown into a dot"
    );
    let mark = render::hole_mark(&ring(5.0), 4.0, 1.0).expect("a 5-point hit is drawn");
    assert_eq!(mark.rim.len(), 12, "the hole keeps its real ring");
    assert!(mark.foot.is_none(), "no wall at the fit");
    let walled = render::hole_mark(&ring(5.0), 4.0, 2.5).expect("it is still drawn");
    let foot = walled.foot.expect("above 2× it has a wall");
    assert_eq!(foot.len(), 12);
    assert!(
        (foot[0].y - mark.rim[0].y - 4.0).abs() < 1e-4,
        "the wall follows the plate's drop, not the hole"
    );
}
