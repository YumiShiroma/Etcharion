use super::*;

const MATRIX: &str = "STEP {\n    NAME=PCB\n}\n\nLAYER {\n    CONTEXT=BOARD\n    TYPE=SIGNAL\n    NAME=F.CU\n    POLARITY=POSITIVE\n}\n\nLAYER {\n    CONTEXT=BOARD\n    TYPE=SOLDER_MASK\n    NAME=B.MASK\n    POLARITY=NEGATIVE\n}\n";

/// A board whose only copper is one region centred on a part's only pin.
fn board_around_region(width: i64, height: i64) -> etcharion_model::Board {
    use etcharion_model::{Board, ObjectKind};

    let centre = Point::new(Nm::new(10_000_000), Nm::new(500_000));
    let left = centre.x.get() - width / 2;
    let top = centre.y.get() - height / 2;
    let ring = [
        Point::new(Nm::new(left), Nm::new(top)),
        Point::new(Nm::new(left + width), Nm::new(top)),
        Point::new(Nm::new(left + width), Nm::new(top + height)),
        Point::new(Nm::new(left), Nm::new(top + height)),
    ];
    let mut layer = Layer::new("F.CU", LayerKind::Copper, LayerSide::Top);
    layer.add_object(ObjectKind::Region, 0, Nm::ZERO, &ring, &[]);

    let mut board = Board::new();
    board.push(layer);
    let mut part = Component::new("L1", "", "", LayerSide::Top, centre, Deg::ZERO);
    part.pins.push(ComponentPin::new("1", centre));
    board.components.push(part);
    board
}

/// A board whose only copper is one rectangular flash per `(x, y, w, h)`.
fn board_with_flashes(pads: &[(i64, i64, i64, i64)]) -> etcharion_model::Board {
    use etcharion_model::{Aperture, ApertureShape, Board, CornerStyle, Mirror, ObjectKind};

    let mut layer = Layer::new("F.CU", LayerKind::Copper, LayerSide::Top);
    let mut code = 0u32;
    for (x, y, width, height) in pads {
        code += 1;
        layer.apertures.insert(
            code,
            Aperture {
                code,
                shape: ApertureShape::Rectangle {
                    width: Nm::new(*width),
                    height: Nm::new(*height),
                    rotation: Deg::ZERO,
                    corner: CornerStyle::Square,
                    mirror: Mirror::None,
                    corner_size: Nm::ZERO,
                },
            },
        );
        layer.add_object(
            ObjectKind::Flash,
            code,
            Nm::ZERO,
            &[Point::new(Nm::new(*x), Nm::new(*y))],
            &[],
        );
    }
    let mut board = Board::new();
    board.push(layer);
    board
}

/// A part with one pin at `(x, y)`.
fn part_with_pin(reference: &str, x: i64, y: i64) -> Component {
    let position = Point::new(Nm::new(x), Nm::new(y));
    let mut part = Component::new(reference, "", "", LayerSide::Top, position, Deg::ZERO);
    part.pins.push(ComponentPin::new("1", position));
    part
}

#[test]
fn a_part_outline_is_the_box_of_its_pads() {
    // A pin is a point at the centre of its pad; the frame drawn from the
    // points alone was a sliver through a two-pad part.
    use etcharion_model::{Aperture, ApertureShape, Board, CornerStyle, Mirror, ObjectKind};

    let mut layer = Layer::new("F.CU", LayerKind::Copper, LayerSide::Top);
    layer.apertures.insert(
        10,
        Aperture {
            code: 10,
            shape: ApertureShape::Rectangle {
                width: Nm::new(2_000_000),
                height: Nm::new(1_000_000),
                rotation: Deg::ZERO,
                corner: CornerStyle::Square,
                mirror: Mirror::None,
                corner_size: Nm::ZERO,
            },
        },
    );
    for y in [1_000_000, 3_000_000] {
        layer.add_object(
            ObjectKind::Flash,
            10,
            Nm::ZERO,
            &[Point::new(Nm::new(10_000_000), Nm::new(y))],
            &[],
        );
    }
    let mut board = Board::new();
    board.push(layer);
    let mut part = Component::new(
        "R1",
        "",
        "",
        LayerSide::Top,
        Point::new(Nm::new(10_000_000), Nm::new(1_000_000)),
        Deg::ZERO,
    );
    for y in [1_000_000, 3_000_000] {
        part.pins.push(ComponentPin::new(
            "1",
            Point::new(Nm::new(10_000_000), Nm::new(y)),
        ));
    }
    board.components.push(part);

    attach_pad_boxes(&mut board);
    assert_eq!(
        board.components[0].properties["outline"],
        "9000000,500000,11000000,3500000"
    );
}

#[test]
fn a_pad_half_a_millimetre_from_the_pin_never_joins_the_outline() {
    // A 0.45 mm hole pad sits a fraction of a millimetre from a real pin;
    // only the pad centred on the pin may frame the part.
    let mut board = board_with_flashes(&[
        (10_000_000, 10_000_000, 1_270_000, 1_800_000),
        (10_500_000, 10_000_000, 450_000, 450_000),
    ]);
    board
        .components
        .push(part_with_pin("J1", 10_000_000, 10_000_000));
    attach_pad_boxes(&mut board);
    assert_eq!(
        board.components[0].properties["outline"],
        "9365000,9100000,10635000,10900000"
    );
}

#[test]
fn the_pad_centred_on_the_pin_beats_a_smaller_pad_that_contains_it() {
    // 6C2, 8C2 and 4H1 of a real job: the flash sat one nanometre from its
    // pin, in the next micrometre bucket, so the lookup missed it and a
    // 0.45 mm neighbour that contained the pin won - one pad and the gap.
    let mut board = board_with_flashes(&[
        (9_999_999, 9_999_999, 1_270_000, 1_800_000),
        (10_200_000, 10_000_000, 450_000, 450_000),
    ]);
    board
        .components
        .push(part_with_pin("R6", 10_000_000, 10_000_000));
    attach_pad_boxes(&mut board);
    assert_eq!(
        board.components[0].properties["outline"],
        "9364999,9099999,10634999,10899999"
    );
}

#[test]
fn a_surface_pad_becomes_the_outline_of_a_part_with_no_flash() {
    // An inductor's pads are surfaces, so the reader makes regions and no
    // flash sits at the pin; the frame was then the pin box plus a margin.
    let mut board = board_around_region(2_000_000, 1_000_000);
    attach_pad_boxes(&mut board);
    assert_eq!(
        board.components[0].properties["outline"],
        "9000000,0,11000000,1000000"
    );
}

#[test]
fn a_pour_is_too_large_to_be_a_pad() {
    // Thirty millimetres across is a plane, not a pad; taking it would give
    // the part the outline of the copper it sits in.
    let mut board = board_around_region(30_000_000, 30_000_000);
    attach_pad_boxes(&mut board);
    assert!(!board.components[0].properties.contains_key("outline"));
}

#[test]
fn a_bottom_component_file_puts_its_parts_on_the_bottom() {
    // The record's fifth field is the mirror flag, not the side; the CAD
    // export writes `180 N` for a bottom part, and reading the side from it
    // put all 147 bottom parts of a real job on the top.
    let text = "UNITS=MM\n\
CMP 25 150.37500024 180.49999968 180 N DD5 empty_part_name\n";
    let nets = std::collections::BTreeMap::new();
    let components = parse_components(text, LayerSide::Bottom, &nets);
    assert_eq!(components.len(), 1);
    assert_eq!(components[0].side, LayerSide::Bottom);
    assert_eq!(components[0].reference, "DD5");
}

#[test]
fn the_matrix_names_and_types_layers() {
    let (step, layers) = parse_matrix(MATRIX);
    assert_eq!(step, "PCB");
    assert_eq!(layers.len(), 2);
    assert_eq!(layers[0].name, "F.CU");
    assert_eq!(layers[0].kind, LayerKind::Copper);
    assert_eq!(layers[0].side, LayerSide::Top);
    assert_eq!(layers[1].kind, LayerKind::SolderMask);
    assert_eq!(layers[1].side, LayerSide::Bottom);
    assert_eq!(layers[1].polarity, etcharion_model::Polarity::Negative);
}

#[test]
fn a_matrix_layer_without_features_keeps_its_ordinal() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    std::fs::create_dir_all(root.join("matrix")).unwrap();
    std::fs::write(
        root.join("matrix/matrix"),
        "STEP {\n    NAME=PCB\n}\n\n\
LAYER {\n    CONTEXT=BOARD\n    TYPE=SIGNAL\n    NAME=F.CU\n    POLARITY=POSITIVE\n}\n\n\
LAYER {\n    CONTEXT=BOARD\n    TYPE=SOLDER_MASK\n    NAME=F.MASK\n    POLARITY=POSITIVE\n}\n",
    )
    .unwrap();
    std::fs::create_dir_all(root.join("steps/pcb/layers/f.cu")).unwrap();
    std::fs::write(
        root.join("steps/pcb/layers/f.cu/features"),
        "UNITS=MM\n$0 r1000.0\nP 1.0 1.0 0 P 0 0\n",
    )
    .unwrap();
    std::fs::create_dir_all(root.join("steps/pcb/netlists/cadnet")).unwrap();
    std::fs::write(
        root.join("steps/pcb/netlists/cadnet/netlist"),
        "UNITS=MM\n$0 $NONE$\n",
    )
    .unwrap();

    let parsed = read_job(root).unwrap();
    assert_eq!(parsed.board.layers.len(), 2, "the empty layer stays");
    let mask = parsed
        .board
        .layers
        .iter()
        .find(|layer| layer.name == "F.MASK")
        .expect("the mask layer was not dropped");
    assert_eq!(mask.kind(), LayerKind::SolderMask);
    assert!(mask.objects.is_empty());
    assert!(parsed.board.layers.iter().any(|layer| layer.name == "F.CU"));
}

#[test]
fn an_inner_boundary_becomes_a_hole() {
    let text = "UNITS=MM\n\
S P 1\n\
OB 0.0 0.0 I\n\
OS 1.0 0.0\n\
OS 1.0 1.0\n\
OS 0.0 1.0\n\
OE\n\
IB 0.2 0.2 I\n\
IS 0.4 0.2\n\
IS 0.4 0.4\n\
IS 0.2 0.4\n\
IE\n\
SE\n";
    let mut layer = Layer::new("F.CU", LayerKind::Copper, LayerSide::Top);
    let stats = features::parse_features_with_font(text, &mut layer, None);

    assert_eq!(stats.surfaces, 1);
    assert_eq!(layer.objects.len(), 1);
    let object = &layer.objects[0];
    assert_eq!(object.kind, etcharion_model::ObjectKind::Region);
    assert_eq!(layer.object_points(object).len(), 4);
    assert_eq!(layer.object_holes(object).count(), 1, "the inner boundary");
}

#[test]
fn a_hole_outer_boundary_is_cut_from_the_island() {
    // Some writers give a hole as `OB ... H` rather than `IB ... I`. Reading
    // it as a second island painted the counter of a letter instead of
    // cutting it out.
    // The second island does not contain the hole, and the hole is written
    // after both: it belongs to the first by containment, not to the last
    // island by position.
    let text = "UNITS=MM\n\
S P 0\n\
OB 0.0 0.0 I\n\
OS 1.0 0.0\n\
OS 1.0 1.0\n\
OS 0.0 1.0\n\
OE\n\
OB 2.0 0.0 I\n\
OS 3.0 0.0\n\
OS 3.0 1.0\n\
OS 2.0 1.0\n\
OE\n\
OB 0.2 0.2 H\n\
OS 0.4 0.2\n\
OS 0.4 0.4\n\
OS 0.2 0.4\n\
OE\n\
SE\n";
    let mut layer = Layer::new("F.CU", LayerKind::Copper, LayerSide::Top);
    let stats = features::parse_features_with_font(text, &mut layer, None);

    assert_eq!(stats.surfaces, 1);
    assert_eq!(layer.objects.len(), 2, "the hole is not a third region");
    let first = &layer.objects[0];
    assert_eq!(layer.object_points(first).len(), 4);
    let holes = layer.object_holes(first).collect::<Vec<_>>();
    assert_eq!(holes.len(), 1, "the outer hole boundary");
    assert_eq!(holes[0].len(), 4);
    assert_eq!(holes[0][0].x.get(), 200_000);
    assert_eq!(holes[0][0].y.get(), 200_000);
    assert_eq!(
        layer.object_holes(&layer.objects[1]).count(),
        0,
        "the second island does not take the first one's hole"
    );
}

#[test]
fn two_outer_islands_stay_two_regions() {
    let text = "UNITS=MM\n\
S P 2\n\
OB 0.0 0.0 I\n\
OS 1.0 0.0\n\
OS 1.0 1.0\n\
OS 0.0 1.0\n\
OE\n\
OB 2.0 0.0 I\n\
OS 3.0 0.0\n\
OS 3.0 1.0\n\
OS 2.0 1.0\n\
OE\n\
SE\n";
    let mut layer = Layer::new("F.CU", LayerKind::Copper, LayerSide::Top);
    let stats = features::parse_features_with_font(text, &mut layer, None);

    assert_eq!(stats.surfaces, 1);
    assert_eq!(layer.objects.len(), 2, "neither island is lost");
    assert!(
        layer
            .objects
            .iter()
            .all(|object| object.kind == etcharion_model::ObjectKind::Region)
    );
    assert!(
        layer
            .objects
            .iter()
            .all(|object| layer.object_holes(object).count() == 0),
        "a disjoint island is not a hole"
    );
    assert_eq!(layer.object_points(&layer.objects[0]).len(), 4);
    assert_eq!(layer.object_points(&layer.objects[1]).len(), 4);
}

#[test]
fn a_job_without_units_defaults_to_inches() {
    // ODB++'s absent UNITS directive means imperial, not metric. Altium's
    // inch export writes no UNITS lines at all: its coordinates are inches
    // and its symbol numbers are mils.
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    std::fs::create_dir_all(root.join("matrix")).unwrap();
    std::fs::write(
        root.join("matrix/matrix"),
        "STEP {\n    NAME=PCB\n}\n\nLAYER {\n    CONTEXT=BOARD\n    TYPE=SIGNAL\n    NAME=F.CU\n    POLARITY=POSITIVE\n}\n",
    )
    .unwrap();
    let layer = root.join("steps/pcb/layers/f.cu");
    std::fs::create_dir_all(&layer).unwrap();
    std::fs::write(layer.join("features"), "$0 r1000.0\nP 1.0 2.0 0 P 0 0\n").unwrap();
    let parsed = read_job(root).unwrap();
    assert_eq!(parsed.stats.pads, 1);
    assert_eq!(parsed.stats.unknown_symbols, 0);
    let layer = &parsed.board.layers[0];
    let object = &layer.objects[0];
    // A 1000 mil pad is one inch across; its centre is at (1, 2) inches.
    assert_eq!(
        layer.apertures[&object.aperture].shape,
        etcharion_model::ApertureShape::Circle {
            diameter: Nm::new(25_400_000)
        }
    );
    let points = layer.object_points(object);
    assert_eq!(
        points[0],
        Point::new(Nm::new(25_400_000), Nm::new(50_800_000))
    );
}

#[test]
fn an_inch_surface_keeps_the_file_units() {
    // The pour reader had its own millimetre factor while every other
    // feature read `UNITS=`; an inch job came out 25.4 times too small.
    let text = "UNITS=INCH\n\
S P 0\n\
OB 0.0 0.0 I\n\
OS 0.1 0.0\n\
OS 0.1 0.1\n\
OS 0.0 0.1\n\
OE\n\
SE\n";
    let mut layer = Layer::new("F.CU", LayerKind::Copper, LayerSide::Top);
    let stats = features::parse_features_with_font(text, &mut layer, None);
    assert_eq!(stats.surfaces, 1);
    let object = &layer.objects[0];
    let points = layer.object_points(object);
    // 0.1 inch is 2.54 mm, i.e. 2 540 000 nanometres.
    assert_eq!(points[1].x.get(), 2_540_000);
    assert_eq!(points[2].x.get(), 2_540_000);
    assert_eq!(points[2].y.get(), 2_540_000);
}

#[test]
fn a_matrix_name_cannot_leave_the_job_root() {
    let root = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(root.path().join("matrix")).unwrap();

    let step = "STEP {\n    NAME=../../../..\n}\n\nLAYER {\n    CONTEXT=BOARD\n    TYPE=SIGNAL\n    NAME=F.CU\n    POLARITY=POSITIVE\n}\n";
    std::fs::write(root.path().join("matrix/matrix"), step).unwrap();
    let error = read_job(root.path()).expect_err("a traversing step is refused");
    assert!(
        matches!(&error, OdbError::Escape(name) if name == "../../../.."),
        "{error}"
    );

    let layer = "STEP {\n    NAME=PCB\n}\n\nLAYER {\n    CONTEXT=BOARD\n    TYPE=SIGNAL\n    NAME=../outside\n    POLARITY=POSITIVE\n}\n";
    std::fs::write(root.path().join("matrix/matrix"), layer).unwrap();
    let error = read_job(root.path()).expect_err("a traversing layer is refused");
    assert!(
        matches!(&error, OdbError::Escape(name) if name == "../outside"),
        "{error}"
    );
}

#[test]
fn a_miscellaneous_layer_belongs_to_the_job() {
    let text = "STEP {\n    NAME=PCB\n}\n\nLAYER {\n    CONTEXT=MISC\n    TYPE=DOCUMENT\n    NAME=EDGE.CUTS\n    POLARITY=POSITIVE\n}\n";
    let (_, layers) = parse_matrix(text);
    assert_eq!(layers.len(), 1);
    assert_eq!(layers[0].name, "EDGE.CUTS");
    assert_eq!(layers[0].kind, LayerKind::Mechanical);
}

#[test]
fn altiums_board_keep_out_is_the_outline() {
    let text = "STEP {\n    NAME=PCB\n}\n\nLAYER {\n    CONTEXT=MISC\n    TYPE=DOCUMENT\n    NAME=KEEP-OUT_LAYER__BOARD\n    POLARITY=POSITIVE\n}\n";
    let (_, layers) = parse_matrix(text);
    assert_eq!(layers.len(), 1);
    assert_eq!(layers[0].kind, LayerKind::Outline);
    assert_eq!(layers[0].side, LayerSide::None);
}

#[test]
fn pads_and_lines_become_objects() {
    let text = "UNITS=MM\n\
$0 r100.0\n\
$1 rect1700.0x1700.0\n\
@0 GND\n\
P 10.0 20.0 0 P 0 8 270.0\n\
L 0.0 0.0 5.0 0.0 0 P 0\n";
    let mut layer = Layer::new("F.CU", LayerKind::Copper, LayerSide::Top);
    let stats = features::parse_features_with_font(text, &mut layer, None);

    assert_eq!(stats.pads, 1);
    assert_eq!(stats.lines, 1);
    assert_eq!(layer.objects.len(), 2);
    assert_eq!(layer.apertures.len(), 1);
    let point = layer.object_points(&layer.objects[0])[0];
    assert_eq!(point, Point::new(Nm::new(10_000_000), Nm::new(20_000_000)));
}

#[test]
fn a_rotated_pad_is_drawn_at_its_angle() {
    // `P x y apt P 0 8 <angle>`: Altium writes the angle last, clockwise.
    let text = "UNITS=MM\n$0 rect200.0x100.0\nP 10.0 20.0 0 P 0 8 45.0\n";
    let mut layer = Layer::new("F.CU", LayerKind::Copper, LayerSide::Top);
    let stats = features::parse_features_with_font(text, &mut layer, None);
    assert_eq!(stats.pads, 1);
    // The rotated copy takes the next normal D-code instead of an internal
    // million-range id that showed up in Info Selected.
    assert_eq!(layer.apertures.keys().copied().collect::<Vec<_>>(), [11]);
    assert_eq!(layer.objects[0].aperture, 11);
    let rings = layer.object_rings(&layer.objects[0]);
    let points = rings.first().expect("a ring");
    // A record angle of 45° turns the pad clockwise a quarter less a right
    // angle: the corner at (+0.1, +0.05) mm lands at (+0.106, −0.035) mm from
    // the centre at (10, 20) mm.
    assert!(
        points
            .iter()
            .any(|point| (point.x.get() - 10_106_066).abs() <= 200
                && (point.y.get() - 19_964_645).abs() <= 200),
        "the corner must land clockwise, not mirrored"
    );
}

#[test]
fn the_pad_angle_is_measured_from_the_y_axis() {
    // The Gerbers put a record angle of 135° on a pad whose long side runs to
    // the upper right, i.e. +45° from the horizontal.
    let text = "UNITS=MM\n$0 rect200.0x100.0\nP 10.0 20.0 0 P 0 8 135.0\n";
    let mut layer = Layer::new("F.CU", LayerKind::Copper, LayerSide::Top);
    features::parse_features_with_font(text, &mut layer, None);
    let rings = layer.object_rings(&layer.objects[0]);
    let points = rings.first().expect("a ring");
    assert!(
        points
            .iter()
            .any(|point| (point.x.get() - 10_035_355).abs() <= 200
                && (point.y.get() - 20_106_066).abs() <= 200),
        "135° must land at +45°, the angle the Gerber macro draws"
    );
}

#[test]
fn a_kicad_job_keeps_its_pad_orientation() {
    let root = synthetic_job("kicad-angle", None);
    std::fs::create_dir_all(root.path().join("misc")).unwrap();
    std::fs::write(
        root.path().join("misc/info"),
        "UNITS=MM\nODB_SOURCE=KiCad EDA\nSAVE_APP=KiCad EDA 10.0.9\n",
    )
    .unwrap();
    std::fs::write(
        root.path().join("steps/pcb/layers/f.cu/features"),
        "UNITS=MM\n$0 rect1200.0x400.0\nP 1.0 1.0 0 P 0 8 330.0\n",
    )
    .unwrap();
    let parsed = read_job(root.path()).unwrap();
    let layer = &parsed.board.layers[0];
    let shape = &layer.apertures[&layer.objects[0].aperture].shape;
    match shape {
        etcharion_model::ApertureShape::Rectangle { rotation, .. } => {
            assert!((rotation.get() - 30.0).abs() < 1e-6, "{rotation:?}");
        }
        other => panic!("expected a rectangle, got {other:?}"),
    }
}

#[test]
fn a_symbol_the_job_defines_is_read_from_its_folder() {
    // `$0 uds_rotatedRect_45` names `symbols/uds_rotatedRect_45/features`.
    let text = "UNITS=MM\n$0 uds_diamond_45\nP 10.0 20.0 0 P 0 0\n";
    let mut layer = Layer::new("F.CU", LayerKind::Copper, LayerSide::Top);
    let mut user = std::collections::BTreeMap::new();
    user.insert(
        "uds_diamond_45".to_owned(),
        symbols::parse_user_symbol(
            "UNITS=MM\nS P 0\nOB 0.0 1.0 I\nOS 1.0 0.0\nOS 0.0 -1.0\nOS -1.0 0.0\nOE\nSE\n",
        )
        .expect("a symbol"),
    );
    let stats = features::read_features(
        text,
        &mut layer,
        None,
        &user,
        features::PadRotation::default(),
    )
    .stats;
    assert_eq!(stats.pads, 1);
    assert_eq!(stats.unknown, 0);
    let rings = layer.object_rings(&layer.objects[0]);
    let points = rings.first().expect("a ring");
    assert_eq!(points.len(), 4);
    assert_eq!(
        points[0],
        Point::new(Nm::new(10_000_000), Nm::new(21_000_000))
    );
}

#[test]
fn unknown_symbols_are_counted_not_guessed() {
    let text = "UNITS=MM\n$0 trap900.0x500.0x100.0\nP 0 0 0 P 0 8 0.0\n";
    let mut layer = Layer::new("F.CU", LayerKind::Copper, LayerSide::Top);
    let stats = features::parse_features_with_font(text, &mut layer, None);
    assert_eq!(stats.unknown, 1);
    assert_eq!(stats.pads, 0);
    assert!(layer.is_empty());
}

/// A synthetic one-layer job, with an `eda/data` netlist when one is given.
fn synthetic_job(_tag: &str, eda: Option<&str>) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    std::fs::create_dir_all(root.join("matrix")).unwrap();
    std::fs::write(
        root.join("matrix/matrix"),
        "STEP {\n    NAME=PCB\n}\n\nLAYER {\n    CONTEXT=BOARD\n    TYPE=SIGNAL\n    NAME=F.CU\n    POLARITY=POSITIVE\n}\n",
    )
    .unwrap();
    let layer = root.join("steps/pcb/layers/f.cu");
    std::fs::create_dir_all(&layer).unwrap();
    std::fs::write(
        layer.join("features"),
        "UNITS=MM\n\
$0 r1000.0\n\
P 1.0 1.0 0 P 0 0\n\
P 4.0 1.0 0 P 0 0\n\
L 1.0 1.0 4.0 1.0 0 P 0\n",
    )
    .unwrap();
    let netlists = root.join("steps/pcb/netlists/cadnet");
    std::fs::create_dir_all(&netlists).unwrap();
    std::fs::write(netlists.join("netlist"), "UNITS=MM\n$0 $NONE$\n").unwrap();
    if let Some(eda) = eda {
        std::fs::create_dir_all(root.join("steps/pcb/eda")).unwrap();
        std::fs::write(root.join("steps/pcb/eda/data"), eda).unwrap();
    }
    dir
}

fn net_names(board: &etcharion_model::Board) -> Vec<Option<String>> {
    board.layers[0]
        .objects
        .iter()
        .map(|object| {
            board.layers[0]
                .object_attributes(object)
                .and_then(|attributes| attributes.get(".N"))
                .cloned()
        })
        .collect()
}

#[test]
fn the_eda_netlist_names_each_feature_it_owns() {
    let eda = "UNITS=MM\n\
LYR F.CU\n\
NET $NONE$\n\
NET ALPHA\n\
FID C 0 0\n\
FID C 0 2\n\
NET BETA\n\
FID C 0 1\n";
    let root = synthetic_job("named", Some(eda));
    let parsed = read_job(root.path()).unwrap();
    assert_eq!(parsed.stats.nets, 2);
    assert_eq!(parsed.stats.net_conflicts, 0);
    assert_eq!(
        net_names(&parsed.board),
        [
            Some("ALPHA".to_owned()),
            Some("BETA".to_owned()),
            Some("ALPHA".to_owned())
        ]
    );
}

#[test]
fn a_feature_named_by_two_nets_is_counted_and_left_unattributed() {
    let eda = "UNITS=MM\nLYR F.CU\nNET ALPHA\nFID C 0 0\nNET BETA\nFID C 0 0\n";
    let root = synthetic_job("conflict", Some(eda));
    let parsed = read_job(root.path()).unwrap();
    assert_eq!(parsed.stats.net_conflicts, 1);
    assert_eq!(parsed.stats.nets, 0);
    assert_eq!(net_names(&parsed.board)[0], None);
}

#[test]
fn a_job_with_no_netlist_names_nothing() {
    let root = synthetic_job("bare", None);
    let parsed = read_job(root.path()).unwrap();
    assert_eq!(parsed.stats.nets, 0);
    assert!(net_names(&parsed.board).iter().all(Option::is_none));
}

#[test]
fn cp1251_component_files_survive_invalid_utf8() {
    let root = synthetic_job("cp1251-components", None);
    let layer = root.path().join("steps/pcb/layers/comp_+_top");
    std::fs::create_dir_all(&layer).unwrap();
    let mut bytes = b"UNITS=MM\r\n\
CMP 0 10.0 20.0 90.0 N R1 R0402\r\n\
PRP Value '10"
        .to_vec();
    bytes.push(0xEA);
    bytes.extend_from_slice(
        b"'\r\n\
PRP Value_BOM '\xCA\xEE\xED\xF2\xE0\xEA\xF2\xED\xFB\xE5 \xEF\xEB\xEE\xF9\xE0\xE4\xEA\xE8'\r\n\
TOP 0 9.0 20.0 90.0 N 0 1 1\r\n\
TOP 1 11.0 20.0 90.0 N 0 2 2\r\n",
    );
    std::fs::write(layer.join("components"), bytes).unwrap();
    let parsed = read_job(root.path()).unwrap();
    assert_eq!(parsed.stats.components, 1);
    let part = &parsed.board.components[0];
    assert_eq!(part.reference, "R1");
    assert_eq!(part.footprint, "R0402");
    assert_eq!(part.value, "10к");
    assert_eq!(part.pins.len(), 2);
    assert_eq!(part.pins[0].number, "1");
    assert_eq!(
        part.properties.get("Value_BOM").map(String::as_str),
        Some("Контактные площадки")
    );
}

#[test]
fn cp1251_eda_net_names_are_decoded() {
    let root = synthetic_job("cp1251-nets", None);
    let eda = root.path().join("steps/pcb/eda");
    std::fs::create_dir_all(&eda).unwrap();
    let bytes = b"UNITS=MM\r\nLYR F.CU\r\nNET \xCF\xE5\xF7\xE0\xF2\xFC\r\nFID C 0 0\r\n";
    std::fs::write(eda.join("data"), bytes).unwrap();
    let parsed = read_job(root.path()).unwrap();
    assert_eq!(net_names(&parsed.board)[0].as_deref(), Some("Печать"));
}

const PROFILE: &str = "UNITS=MM\n\
S P 0\n\
OB 0 0 I\n\
OS 0 10.0\n\
OS 10.0 10.0\n\
OS 10.0 0\n\
OS 0 0\n\
OE\n\
SE\n";

/// A job whose matrix already names an outline layer, plus a different profile.
fn job_with_matrix_outline(type_name: &str, name: &str) -> tempfile::TempDir {
    let root = synthetic_job("matrix-outline", None);
    std::fs::write(
        root.path().join("matrix/matrix"),
        format!(
            "STEP {{\n    NAME=PCB\n}}\n\n\
LAYER {{\n    CONTEXT=BOARD\n    TYPE=SIGNAL\n    NAME=F.CU\n    POLARITY=POSITIVE\n}}\n\n\
LAYER {{\n    CONTEXT=MISC\n    TYPE={type_name}\n    NAME={name}\n    POLARITY=POSITIVE\n}}\n"
        ),
    )
    .unwrap();
    let directory = root
        .path()
        .join("steps/pcb/layers")
        .join(name.to_lowercase());
    std::fs::create_dir_all(&directory).unwrap();
    std::fs::write(
        directory.join("features"),
        "UNITS=MM\n\
S P 0\n\
OB 0 0 I\n\
OS 20.0 0\n\
OS 20.0 10.0\n\
OS 0 10.0\n\
OS 0 0\n\
OE\n\
SE\n",
    )
    .unwrap();
    std::fs::write(root.path().join("steps/pcb/profile"), PROFILE).unwrap();
    root
}

#[test]
fn the_step_profile_becomes_the_board_outline() {
    let root = synthetic_job("profile", None);
    std::fs::write(root.path().join("steps/pcb/profile"), PROFILE).unwrap();

    let parsed = read_job(root.path()).unwrap();
    let outline = parsed
        .board
        .layers
        .iter()
        .find(|layer| layer.kind() == LayerKind::Outline)
        .expect("the profile is the outline layer");
    assert_eq!(outline.name, "Profile");
    assert_eq!(outline.side, LayerSide::None);
    assert_eq!(outline.ty, etcharion_model::LayerType::Border);
    assert_eq!(outline.objects.len(), 1);
    let bounds = parsed
        .board
        .outline_bounds()
        .expect("the profile gives the board bounds");
    assert_eq!(bounds.min(), Point::new(Nm::new(0), Nm::new(0)));
    assert_eq!(
        bounds.max(),
        Point::new(Nm::new(10_000_000), Nm::new(10_000_000))
    );
    assert_eq!(parsed.stats.layers, 2);
    assert_eq!(parsed.stats.surfaces, 1);
}

#[test]
fn a_profile_does_not_duplicate_an_outline_in_the_matrix() {
    for (type_name, name) in [("ROUT", "BOARD_EDGE"), ("DOCUMENT", "EDGE.CUTS")] {
        let root = job_with_matrix_outline(type_name, name);
        let parsed = read_job(root.path()).unwrap();
        let outlines = parsed
            .board
            .layers
            .iter()
            .filter(|layer| layer.kind() == LayerKind::Outline)
            .collect::<Vec<_>>();
        assert_eq!(
            outlines.len(),
            1,
            "{type_name} {name}: profile was duplicated"
        );
        assert_eq!(outlines[0].name, name);
        let bounds = parsed
            .board
            .outline_bounds()
            .expect("the matrix outline has bounds");
        assert_eq!(
            bounds.max(),
            Point::new(Nm::new(20_000_000), Nm::new(10_000_000)),
            "the matrix outline, not the profile, defines the border"
        );
        assert_eq!(parsed.stats.layers, 2);
    }
}

#[test]
fn a_job_with_neither_profile_nor_matrix_outline_has_no_outline() {
    let root = synthetic_job("no-outline", None);
    let parsed = read_job(root.path()).unwrap();
    assert!(
        parsed
            .board
            .layers
            .iter()
            .all(|layer| layer.kind() != LayerKind::Outline)
    );
    assert!(parsed.board.outline_bounds().is_none());
    assert_eq!(parsed.stats.layers, 1);
}

#[test]
fn any_common_encoding_decodes_to_the_same_text() {
    let chinese = "元器件清单：电容、电阻、集成电路与连接器。".repeat(3);
    let gbk = [
        0xd4, 0xaa, 0xc6, 0xf7, 0xbc, 0xfe, 0xc7, 0xe5, 0xb5, 0xa5, 0xa3, 0xba, 0xb5, 0xe7, 0xc8,
        0xdd, 0xa1, 0xa2, 0xb5, 0xe7, 0xd7, 0xe8, 0xa1, 0xa2, 0xbc, 0xaf, 0xb3, 0xc9, 0xb5, 0xe7,
        0xc2, 0xb7, 0xd3, 0xeb, 0xc1, 0xac, 0xbd, 0xd3, 0xc6, 0xf7, 0xa1, 0xa3,
    ];
    let gbk = gbk.repeat(3);
    assert_eq!(decode_text(&gbk), chinese);

    let russian = "Список элементов: конденсаторы, резисторы и микросхемы.".repeat(3);
    let koi = [
        0xf3, 0xd0, 0xc9, 0xd3, 0xcf, 0xcb, 0x20, 0xdc, 0xcc, 0xc5, 0xcd, 0xc5, 0xce, 0xd4, 0xcf,
        0xd7, 0x3a, 0x20, 0xcb, 0xcf, 0xce, 0xc4, 0xc5, 0xce, 0xd3, 0xc1, 0xd4, 0xcf, 0xd2, 0xd9,
        0x2c, 0x20, 0xd2, 0xc5, 0xda, 0xc9, 0xd3, 0xd4, 0xcf, 0xd2, 0xd9, 0x20, 0xc9, 0x20, 0xcd,
        0xc9, 0xcb, 0xd2, 0xcf, 0xd3, 0xc8, 0xc5, 0xcd, 0xd9, 0x2e,
    ];
    let koi = koi.repeat(3);
    assert_eq!(decode_text(&koi), russian);

    let french = "Résumé des composants électroniques: condensateurs et résistances.".repeat(3);
    let cp1252 =
        b"R\xe9sum\xe9 des composants \xe9lectroniques: condensateurs et r\xe9sistances.".repeat(3);
    assert_eq!(decode_text(&cp1252), french);

    let with_bom = [0xFF, 0xFE, 0x4F, 0x00, 0x4B, 0x00, 0x20, 0x00, 0x16, 0x04];
    assert_eq!(decode_text(&with_bom), "OK Ж");
    let be = [0xFE, 0xFF, 0x00, 0x4F, 0x00, 0x4B, 0x00, 0x20, 0x04, 0x16];
    assert_eq!(decode_text(&be), "OK Ж");
    let no_bom = [0x4F, 0x00, 0x4B, 0x00, 0x20, 0x00, 0x16, 0x04];
    assert_eq!(decode_text(&no_bom), "OK Ж");
    let utf32 = [
        0xFF, 0xFE, 0x00, 0x00, 0x4F, 0x00, 0x00, 0x00, 0x16, 0x04, 0x00, 0x00,
    ];
    assert_eq!(decode_text(&utf32), "OЖ");

    // A single Cyrillic letter is too little for per-file detection; the job
    // hint decides between the CP1251 and CP1252 readings of `0xD1`.
    let net = b"NET SO\xd1H1\n";
    assert_eq!(
        decode_with_hint(net, Some(encoding_rs::WINDOWS_1251)),
        "NET SOСH1\n"
    );
    assert_eq!(
        decode_with_hint(net, Some(encoding_rs::WINDOWS_1252)),
        "NET SOÑH1\n"
    );
}
