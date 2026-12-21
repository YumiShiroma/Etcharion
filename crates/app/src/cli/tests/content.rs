//! Content checks that overrule a fabrication name.

use etcharion_model::{
    Aperture, ApertureShape, Board, Layer, LayerKind, LayerSide, LayerType, Nm, ObjectKind, Point,
};

use super::super::content;

/// A 20 × 10 mm panel outline on the given layer name.
fn outline(name: &str, kind: LayerKind) -> Layer {
    let mut layer = Layer::new(name, kind, LayerSide::None);
    let corners = square(0, 0, 20_000_000, 10_000_000);
    layer.add_object(ObjectKind::Trace, 0, Nm::new(100_000), &corners, &[]);
    layer
}

/// A closed square, repeated at the start so the contour is explicit.
fn square(x0: i64, y0: i64, x1: i64, y1: i64) -> Vec<Point> {
    vec![
        Point::new(Nm::new(x0), Nm::new(y0)),
        Point::new(Nm::new(x1), Nm::new(y0)),
        Point::new(Nm::new(x1), Nm::new(y1)),
        Point::new(Nm::new(x0), Nm::new(y1)),
        Point::new(Nm::new(x0), Nm::new(y0)),
    ]
}

/// A filled rectangle as a region.
fn region(x0: i64, y0: i64, x1: i64, y1: i64) -> Vec<Point> {
    let mut points = square(x0, y0, x1, y1);
    points.pop();
    points
}

/// A flash at a point.
fn flash(layer: &mut Layer, code: u32, at: i64) {
    let point = Point::new(Nm::new(at), Nm::new(at));
    layer.add_object(ObjectKind::Flash, code, Nm::ZERO, &[point], &[]);
}

/// A layer with one circular aperture.
fn round_layer(name: &str, kind: LayerKind, side: LayerSide) -> Layer {
    let mut layer = Layer::new(name, kind, side);
    layer.apertures.insert(
        10,
        Aperture {
            code: 10,
            shape: ApertureShape::Circle {
                diameter: Nm::new(400_000),
            },
        },
    );
    layer
}

#[test]
fn a_round_gerber_named_as_drill_becomes_a_drill() {
    let mut board = Board::new();
    let mut drill = round_layer("panel.szdrl", LayerKind::Drill, LayerSide::None);
    flash(&mut drill, 10, 1_000_000);
    flash(&mut drill, 10, 2_000_000);
    flash(&mut drill, 10, 3_000_000);
    board.push(drill);
    board.push(outline("panel.rout", LayerKind::Outline));

    let notes = content::apply(&mut board);
    let layer = &board.layers[0];
    assert_eq!(layer.kind(), LayerKind::Drill);
    assert_eq!(layer.objects.len(), 3);
    assert_eq!(layer.drill_tools.len(), 1);
    assert!(notes.iter().any(|note| note.contains("is a drill")));
}

#[test]
fn a_copper_layer_of_round_pads_is_not_a_drill() {
    let mut board = Board::new();
    let mut copper = round_layer("panel.cs", LayerKind::Copper, LayerSide::Top);
    flash(&mut copper, 10, 1_000_000);
    board.push(copper);
    board.push(outline("panel.rout", LayerKind::Outline));

    content::apply(&mut board);
    assert_eq!(board.layers[0].kind(), LayerKind::Copper);
    assert!(board.layers[0].drill_tools.is_empty());
}

#[test]
fn a_drill_name_over_a_drawing_stays_artwork() {
    let mut board = Board::new();
    let mut layer = Layer::new("panel.drl", LayerKind::Drill, LayerSide::None);
    layer.add_object(
        ObjectKind::Region,
        0,
        Nm::ZERO,
        &square(0, 0, 1_000_000, 1_000_000),
        &[],
    );
    board.push(layer);

    let notes = content::apply(&mut board);
    assert_eq!(board.layers[0].kind(), LayerKind::Other);
    assert!(board.layers[0].drill_tools.is_empty());
    assert!(
        notes
            .iter()
            .any(|note| note.contains("stays a graphic layer"))
    );
}

#[test]
fn one_closed_contour_named_rout_is_the_profile() {
    let mut board = Board::new();
    board.push(outline("panel.rout", LayerKind::Outline));

    content::apply(&mut board);
    assert_eq!(board.layers[0].kind(), LayerKind::Outline);
    assert!(board.outline_bounds().is_some());
}

/// A layer of separate closed rectangular contours.
fn contours(name: &str, kind: LayerKind, boxes: &[(i64, i64, i64, i64)]) -> Layer {
    let mut layer = Layer::new(name, kind, LayerSide::None);
    let width = Nm::new(250_000);
    for &(x0, y0, x1, y1) in boxes {
        layer.add_object(ObjectKind::Trace, 0, width, &square(x0, y0, x1, y1), &[]);
    }
    layer
}

#[test]
fn a_named_border_with_separate_contours_stays_the_outline() {
    for name in ["Border", "Edge_Cuts", "layer_5.gko", "layer_5-gko"] {
        let mut board = Board::new();
        board.push(contours(
            name,
            LayerKind::Outline,
            &[
                (0, 0, 34_000_000, 70_000_000),
                (40_000_000, 0, 74_000_000, 70_000_000),
                (80_000_000, 0, 114_000_000, 70_000_000),
            ],
        ));

        let notes = content::apply(&mut board);
        assert_eq!(board.layers[0].kind(), LayerKind::Outline, "{name}");
        assert_eq!(board.layers[0].ty, LayerType::Border, "{name}");
        assert!(board.outline_bounds().is_some(), "{name}");
        assert!(
            !notes.iter().any(|note| note.contains("a route rather")),
            "{name} was demoted"
        );
    }
}

#[test]
fn a_fab_pthrou_panel_route_stays_mechanical() {
    let mut board = Board::new();
    let boxes = (0..15)
        .map(|index| {
            let x = index * 40_000_000;
            (x, 0, x + 34_000_000, 70_000_000)
        })
        .collect::<Vec<_>>();
    board.push(contours("panel.pthrou", LayerKind::Mechanical, &boxes));

    content::apply(&mut board);
    assert_eq!(board.layers[0].kind(), LayerKind::Mechanical);
    assert!(board.outline_bounds().is_none());
}

#[test]
fn a_route_of_many_contours_is_not_the_profile() {
    let mut board = Board::new();
    let mut route = Layer::new("panel.pthrou", LayerKind::Mechanical, LayerSide::None);
    let width = Nm::new(250_000);
    route.add_object(
        ObjectKind::Trace,
        0,
        width,
        &square(0, 0, 2_000_000, 2_000_000),
        &[],
    );
    route.add_object(
        ObjectKind::Trace,
        0,
        width,
        &square(4_000_000, 4_000_000, 6_000_000, 6_000_000),
        &[],
    );
    board.push(route);

    content::apply(&mut board);
    assert_eq!(board.layers[0].kind(), LayerKind::Mechanical);
    assert!(board.outline_bounds().is_none());
}

#[test]
fn an_outline_with_cutouts_stays_the_profile() {
    let mut board = Board::new();
    let mut layer = Layer::new("panel.rout", LayerKind::Outline, LayerSide::None);
    let width = Nm::new(250_000);
    layer.add_object(
        ObjectKind::Trace,
        0,
        width,
        &square(0, 0, 10_000_000, 10_000_000),
        &[],
    );
    layer.add_object(
        ObjectKind::Trace,
        0,
        width,
        &square(2_000_000, 2_000_000, 4_000_000, 4_000_000),
        &[],
    );
    layer.add_object(
        ObjectKind::Trace,
        0,
        width,
        &square(6_000_000, 6_000_000, 8_000_000, 8_000_000),
        &[],
    );
    board.push(layer);

    content::apply(&mut board);
    assert_eq!(board.layers[0].kind(), LayerKind::Outline);
}

#[test]
fn an_outline_name_with_two_contours_is_demoted_to_a_route() {
    let mut board = Board::new();
    let mut layer = Layer::new("panel.rout", LayerKind::Outline, LayerSide::None);
    let width = Nm::new(250_000);
    layer.add_object(
        ObjectKind::Trace,
        0,
        width,
        &square(0, 0, 2_000_000, 2_000_000),
        &[],
    );
    layer.add_object(
        ObjectKind::Trace,
        0,
        width,
        &square(4_000_000, 4_000_000, 6_000_000, 6_000_000),
        &[],
    );
    board.push(layer);

    let notes = content::apply(&mut board);
    assert_eq!(board.layers[0].kind(), LayerKind::Mechanical);
    assert!(board.outline_bounds().is_none());
    assert!(notes.iter().any(|note| note.contains("a route rather")));
}

#[test]
fn a_solid_mask_is_inverted_into_openings() {
    let mut board = Board::new();
    board.push(outline("panel.rout", LayerKind::Outline));
    let mut mask = Layer::new("panel.bs", LayerKind::SolderMask, LayerSide::Bottom);
    let left = region(0, 0, 9_500_000, 10_000_000);
    let right = region(10_500_000, 0, 20_000_000, 10_000_000);
    mask.add_object(ObjectKind::Region, 0, Nm::ZERO, &left, &[]);
    mask.add_object(ObjectKind::Region, 0, Nm::ZERO, &right, &[]);
    board.push(mask);

    let notes = content::apply(&mut board);
    let layer = &board.layers[1];
    assert_eq!(layer.kind(), LayerKind::SolderMask);
    assert_eq!(layer.objects.len(), 1);
    assert_eq!(layer.objects[0].kind, ObjectKind::Region);
    assert!(
        notes
            .iter()
            .any(|note| note.contains("inverted to 1 openings"))
    );
}

#[test]
fn a_solid_mask_without_an_outline_is_reported_not_inverted() {
    let mut board = Board::new();
    let mut mask = Layer::new("panel.bs", LayerKind::SolderMask, LayerSide::Bottom);
    let left = region(0, 0, 9_500_000, 10_000_000);
    let right = region(10_500_000, 0, 20_000_000, 10_000_000);
    mask.add_object(ObjectKind::Region, 0, Nm::ZERO, &left, &[]);
    mask.add_object(ObjectKind::Region, 0, Nm::ZERO, &right, &[]);
    board.push(mask);

    let notes = content::apply(&mut board);
    assert_eq!(board.layers[0].objects.len(), 2);
    assert!(
        notes
            .iter()
            .any(|note| note.contains("no outline to invert"))
    );
}

#[test]
fn a_mask_drawn_as_pads_is_left_as_openings() {
    let mut board = Board::new();
    board.push(outline("panel.rout", LayerKind::Outline));
    let mut mask = round_layer("panel.ts", LayerKind::SolderMask, LayerSide::Top);
    mask.apertures.insert(
        10,
        Aperture {
            code: 10,
            shape: ApertureShape::Circle {
                diameter: Nm::new(500_000),
            },
        },
    );
    flash(&mut mask, 10, 5_000_000);
    board.push(mask);

    let notes = content::apply(&mut board);
    let layer = &board.layers[1];
    assert_eq!(layer.objects.len(), 1);
    assert_eq!(layer.objects[0].kind, ObjectKind::Flash);
    assert!(notes.iter().any(|note| note.contains("drawn as openings")));
}

#[test]
fn a_solid_paste_layer_is_read_as_a_mask() {
    let mut board = Board::new();
    board.push(outline("panel.rout", LayerKind::Outline));
    let mut paste = Layer::new("panel-tp", LayerKind::Paste, LayerSide::Top);
    let left = region(0, 0, 9_500_000, 10_000_000);
    paste.add_object(ObjectKind::Region, 0, Nm::ZERO, &left, &[]);
    let right = region(10_500_000, 0, 20_000_000, 10_000_000);
    paste.add_object(ObjectKind::Region, 0, Nm::ZERO, &right, &[]);
    board.push(paste);

    content::apply(&mut board);
    assert_eq!(board.layers[1].kind(), LayerKind::SolderMask);
    assert_eq!(board.layers[1].ty, LayerType::SoldermaskTop);
    assert_eq!(board.layers[1].objects.len(), 1);
}

#[test]
fn untyped_serial_named_artwork_is_typed_from_its_content_and_stack_order() {
    fn untyped(name: &str) -> Layer {
        Layer::new(name, LayerKind::Other, LayerSide::None)
    }
    fn aperture(layer: &mut Layer, code: u32, mm: f64) {
        layer.apertures.insert(
            code,
            Aperture {
                code,
                shape: ApertureShape::Circle {
                    diameter: Nm::from_mm(mm),
                },
            },
        );
    }
    fn pin(layer: &mut Layer, code: u32, x: f64, y: f64) {
        let at = Point::new(Nm::from_mm(x), Nm::from_mm(y));
        layer.add_object(ObjectKind::Flash, code, Nm::ZERO, &[at], &[]);
    }
    fn stroke(layer: &mut Layer) {
        let at = |x: f64, y: f64| Point::new(Nm::from_mm(x), Nm::from_mm(y));
        layer.add_object(
            ObjectKind::Trace,
            0,
            Nm::from_mm(0.15),
            &[at(0.0, 0.0), at(1.0, 0.0), at(1.0, 1.0)],
            &[],
        );
    }

    let mut board = Board::new();
    let mut top_silk = untyped("serial_01.gbr");
    stroke(&mut top_silk);
    board.push(top_silk);

    let mut top_mask = untyped("serial_02.gbr");
    aperture(&mut top_mask, 10, 1.2);
    pin(&mut top_mask, 10, 1.0, 1.0);
    pin(&mut top_mask, 10, 2.0, 2.0);
    board.push(top_mask);

    let mut top = untyped("serial_03.gbr");
    top.physical_order = Some(1);
    aperture(&mut top, 10, 1.0);
    pin(&mut top, 10, 1.0, 1.0);
    pin(&mut top, 10, 2.0, 2.0);
    board.push(top);

    for (name, order) in [("serial_04.gbr", 2), ("serial_05.gbr", 3)] {
        let mut inner = untyped(name);
        inner.physical_order = Some(order);
        aperture(&mut inner, 10, 0.5);
        pin(&mut inner, 10, 3.0, 3.0);
        board.push(inner);
    }

    let mut bottom = untyped("serial_06.gbr");
    bottom.physical_order = Some(4);
    aperture(&mut bottom, 10, 1.0);
    pin(&mut bottom, 10, 5.0, 5.0);
    board.push(bottom);

    let mut bottom_mask = untyped("serial_07.gbr");
    aperture(&mut bottom_mask, 10, 1.2);
    pin(&mut bottom_mask, 10, 5.0, 5.0);
    board.push(bottom_mask);

    let mut bottom_silk = untyped("serial_08.gbr");
    stroke(&mut bottom_silk);
    board.push(bottom_silk);

    let mut profile = untyped("serial_09.gbr");
    profile.add_object(
        ObjectKind::Trace,
        0,
        Nm::from_mm(0.1),
        &square(0, 0, 20_000_000, 20_000_000),
        &[],
    );
    board.push(profile);

    let notes = content::apply(&mut board);
    let types = board
        .layers
        .iter()
        .map(|layer| layer.ty)
        .collect::<Vec<_>>();
    assert_eq!(
        types,
        vec![
            LayerType::SilkscreenTop,
            LayerType::SoldermaskTop,
            LayerType::Top,
            LayerType::Internal,
            LayerType::Internal,
            LayerType::Bottom,
            LayerType::SoldermaskBottom,
            LayerType::SilkscreenBottom,
            LayerType::Border,
        ],
        "{notes:?}"
    );
}

#[test]
fn an_untyped_drawing_without_a_stack_hint_is_not_guessed() {
    let mut board = Board::new();
    let mut drawing = Layer::new("board.gbr", LayerKind::Other, LayerSide::None);
    drawing.add_object(
        ObjectKind::Trace,
        0,
        Nm::from_mm(0.15),
        &[
            Point::new(Nm::ZERO, Nm::ZERO),
            Point::new(Nm::from_mm(1.0), Nm::ZERO),
        ],
        &[],
    );
    board.push(drawing);
    let notes = content::apply(&mut board);
    assert_eq!(board.layers[0].kind(), LayerKind::Other, "{notes:?}");
    assert_eq!(board.layers[0].ty, LayerType::Graphic);
}

#[test]
fn named_copper_layers_take_a_missing_side_from_the_stack_order() {
    let mut board = Board::new();
    let mut top = Layer::new("Copper_Signal_Top", LayerKind::Copper, LayerSide::Top);
    top.physical_order = Some(1);
    let mut inner = Layer::new("Copper_Signal_1", LayerKind::Copper, LayerSide::None);
    inner.physical_order = Some(2);
    let mut bottom = Layer::new("Copper_Signal_Bot", LayerKind::Copper, LayerSide::Bottom);
    bottom.physical_order = Some(3);
    board.push(top);
    board.push(inner);
    board.push(bottom);
    let notes = content::apply(&mut board);
    assert_eq!(board.layers[0].ty, LayerType::Top);
    assert_eq!(board.layers[1].ty, LayerType::Internal);
    assert_eq!(board.layers[1].side, LayerSide::Inner);
    assert_eq!(board.layers[2].ty, LayerType::Bottom);
    assert!(
        notes
            .iter()
            .any(|note| note.contains("Copper_Signal_1") && note.contains("Internal")),
        "{notes:?}"
    );
}
