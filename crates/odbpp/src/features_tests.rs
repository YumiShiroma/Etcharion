use super::*;

#[test]
fn kicad_pad_angles_follow_kicad_not_the_altium_axis() {
    // KiCad writes the pad orientation negated: a pad turned 30° counter-
    // clockwise arrives as 330°. The model rotation is the negated record
    // angle, not the Altium `angle - 90°`.
    let text = "UNITS=MM\n$0 rect1200.0x400.0\nP 10.0 20.0 0 P 0 8 330.0\n";
    let mut layer = Layer::new(
        "F.CU",
        etcharion_model::LayerKind::Copper,
        etcharion_model::LayerSide::Top,
    );
    let stats = read_features(
        text,
        &mut layer,
        None,
        &BTreeMap::new(),
        PadRotation::KiCadClockwise,
    )
    .stats;
    assert_eq!(stats.pads, 1);
    let shape = &layer
        .apertures
        .get(&11)
        .expect("a rotated pad aperture")
        .shape;
    match shape {
        ApertureShape::Rectangle { rotation, .. } => {
            assert!((rotation.get() - 30.0).abs() < 1e-6, "{rotation:?}");
        }
        other => panic!("expected a rectangle, got {other:?}"),
    }
}

#[test]
fn kicad_is_detected_from_the_job_info() {
    assert_eq!(
        PadRotation::from_info(Some(
            "UNITS=MM\nODB_SOURCE=KiCad EDA\nSAVE_APP=KiCad EDA 10.0.9\n"
        )),
        PadRotation::KiCadClockwise
    );
    assert_eq!(
        PadRotation::from_info(Some("ODB_SOURCE=KiCad EDA\n")),
        PadRotation::KiCadClockwise,
        "ODB_SOURCE is the fallback when SAVE_APP is absent"
    );
    assert_eq!(
        PadRotation::from_info(Some(
            "ODB_SOURCE=KiCad EDA\nSAVE_APP=Altium Designer 24.0\n"
        )),
        PadRotation::FromVertical,
        "the writer wins over the source program"
    );
    assert_eq!(
        PadRotation::from_info(None),
        PadRotation::FromVertical,
        "an absent info file keeps the Altium convention"
    );
}

#[test]
fn a_rounded_rectangle_pad_is_read_as_a_pad() {
    // The shape a CAM tool silently drops. A reader that leaves the symbol
    // unknown loses the pad, and the layer comes out short by however many
    // of them the board has.
    let text = "UNITS=MM\n\
$1 rect1200.00014x660.00122xr164.9984\n\
P 255.024 131.33 1 P 0 0\n";
    let mut layer = Layer::new(
        "top",
        etcharion_model::LayerKind::Copper,
        etcharion_model::LayerSide::Top,
    );
    let stats = parse_features_with_font(text, &mut layer, None);
    assert_eq!(stats.pads, 1);
    assert_eq!(stats.unknown, 0);
    assert_eq!(layer.objects.len(), 1);
    assert!(matches!(
        layer
            .apertures
            .values()
            .next()
            .map(|aperture| &aperture.shape),
        Some(etcharion_model::ApertureShape::RoundedRectangle { .. })
    ));
}

#[test]
fn a_text_feature_uses_the_job_font_when_it_has_one() {
    const FONT: &str = "XSIZE  0.302000\n\
YSIZE  0.302000\n\
CHAR A\n\
LINE -0.100000 -0.100000 0.000000 0.200000 P R 0.012000\n\
LINE 0.000000 0.200000 0.100000 -0.100000 P R 0.012000\n\
ECHAR\n";
    let font = crate::font::parse_font(FONT);
    let mut layer = Layer::new(
        "text",
        etcharion_model::LayerKind::Silkscreen,
        etcharion_model::LayerSide::Top,
    );
    // Without the job font the model's own glyphs draw the letter.
    let plain = Layer::new(
        "plain",
        etcharion_model::LayerKind::Silkscreen,
        etcharion_model::LayerSide::Top,
    );
    let mut plain = plain;
    parse_features_with_font("UNITS=MM\nT 10.0 20.0 standard P 0 A\n", &mut plain, None);
    let stats = parse_features_with_font(
        "UNITS=MM\nT 10.0 20.0 standard P 0 A\n",
        &mut layer,
        Some(&font),
    );
    assert_eq!(stats.texts, 1);
    // The job font draws this letter as two strokes; the model's font as
    // more, so the two pictures differ and the job's one won.
    assert_eq!(layer.objects.len(), 2);
    assert_ne!(layer.objects.len(), plain.objects.len());
    // The stroke width comes from the file: 0.012 of a 1 mm cell.
    assert_eq!(layer.objects[0].width, Nm::new(39_735));
}

#[test]
fn a_text_feature_is_drawn_from_the_stroke_font() {
    let mut layer = Layer::new(
        "text",
        etcharion_model::LayerKind::Silkscreen,
        etcharion_model::LayerSide::Top,
    );
    let text = "UNITS=MM\nT 10.0 20.0 standard_1_0 P 0 R12\n";
    let stats = parse_features_with_font(text, &mut layer, None);
    assert_eq!(stats.texts, 1);
    assert!(stats.skipped == 0);
    assert_eq!(layer.apertures.keys().copied().collect::<Vec<_>>(), [10]);
    // Three characters, drawn as several strokes each.
    assert!(layer.objects.len() > 6, "{} strokes", layer.objects.len());
    let first = layer.object_points(&layer.objects[0]);
    // The text starts at the point the record names.
    assert!(first[0].x.get() >= 10_000_000 && first[0].y.get() >= 19_000_000);
}

#[test]
fn a_symbol_index_at_the_u32_limit_is_skipped_not_a_panic() {
    // The D-code is the file's symbol index plus ten; `u32::MAX + 10`
    // aborted a debug build. The feature is counted as skipped instead.
    let mut layer = Layer::new(
        "pads",
        etcharion_model::LayerKind::Copper,
        etcharion_model::LayerSide::Top,
    );
    let text = "UNITS=MM\n$4294967295 r100\nP 0 0 4294967295 P 0 0\n";
    let stats = parse_features_with_font(text, &mut layer, None);
    assert_eq!(stats.pads, 0);
    assert_eq!(stats.skipped, 1);
    assert!(layer.objects.is_empty());
}

#[test]
fn an_arc_at_the_coordinate_limits_does_not_panic() {
    // The sampler subtracts the centre from the ends; a job that puts them
    // at opposite `i64` limits must produce a polyline, not an abort.
    let mut layer = Layer::new(
        "arcs",
        etcharion_model::LayerKind::Copper,
        etcharion_model::LayerSide::Top,
    );
    let text = "UNITS=MM\n$1 r100\nA 1e300 0 0 1e300 -1e300 0 1 P 0\n";
    let stats = parse_features_with_font(text, &mut layer, None);
    assert_eq!(stats.arcs, 1);
    assert!(!layer.objects.is_empty());
}

#[test]
fn a_polygon_symbol_count_above_the_limit_is_unknown() {
    // A symbol is optional, so an absurd count makes it unknown rather
    // than a ring of four billion points when the pad is drawn.
    assert!(crate::symbols::parse_symbol("p1000x1e30x0", crate::NM_PER_MM).is_none());
    assert!(crate::symbols::parse_symbol("p1000x4294967295x0", crate::NM_PER_MM).is_none());
    assert!(crate::symbols::parse_symbol("p1000x6x0", crate::NM_PER_MM).is_some());
}

#[test]
fn a_symbol_with_a_negative_size_is_unknown() {
    // A negative pad side is not a shape this reader can draw, and drawing
    // it would put a negative diameter into the layer. The symbol is
    // refused, so the pad is counted as unknown like any foreign family.
    for symbol in ["r-100", "rect-100x200", "e100x-200", "rect100x200xr-5"] {
        assert!(
            crate::symbols::parse_symbol(symbol, crate::NM_PER_MM).is_none(),
            "{symbol} was accepted"
        );
    }
    let mut layer = Layer::new(
        "pads",
        etcharion_model::LayerKind::Copper,
        etcharion_model::LayerSide::Top,
    );
    let text = "UNITS=MM\n$1 r-100\nP 0 0 1 P 0 0\n";
    let stats = parse_features_with_font(text, &mut layer, None);
    assert_eq!(stats.pads, 0);
    assert_eq!(stats.unknown, 1);
    assert!(layer.objects.is_empty());
}
#[test]
fn a_fractured_surface_ring_is_split_into_outer_and_holes() {
    // KiCad writes a pour with a cutout as one contour whose slit goes in and
    // comes back along the same two vertices. The triangulator needs the cutout
    // as a separate hole ring, not a self-touching outer boundary.
    let text = "UNITS=MM\n\
S P 1\n\
OB 0.0 0.0 I\n\
OS 10.0 0.0\n\
OS 10.0 10.0\n\
OS 0.0 10.0\n\
OS 0.0 4.0\n\
OS 4.0 4.0\n\
OS 4.0 6.0\n\
OS 6.0 6.0\n\
OS 6.0 4.0\n\
OS 4.0 4.0\n\
OS 0.0 4.0\n\
OS 0.0 0.0\n\
OE\n\
SE\n";
    let mut layer = Layer::new(
        "F.CU",
        etcharion_model::LayerKind::Copper,
        etcharion_model::LayerSide::Top,
    );
    let stats = parse_features_with_font(text, &mut layer, None);
    assert_eq!(stats.surfaces, 1);
    assert_eq!(stats.skipped, 0);
    let object = &layer.objects[0];
    let outer = layer.object_points(object);
    assert_eq!(
        outer,
        &[
            Point::new(Nm::ZERO, Nm::ZERO),
            Point::new(Nm::new(10_000_000), Nm::ZERO),
            Point::new(Nm::new(10_000_000), Nm::new(10_000_000)),
            Point::new(Nm::ZERO, Nm::new(10_000_000)),
            Point::new(Nm::ZERO, Nm::new(4_000_000)),
        ]
    );
    let holes = layer.object_holes(object).collect::<Vec<_>>();
    assert_eq!(holes.len(), 1);
    assert_eq!(holes[0].len(), 4);
    assert_eq!(
        holes[0],
        &[
            Point::new(Nm::new(4_000_000), Nm::new(4_000_000)),
            Point::new(Nm::new(4_000_000), Nm::new(6_000_000)),
            Point::new(Nm::new(6_000_000), Nm::new(6_000_000)),
            Point::new(Nm::new(6_000_000), Nm::new(4_000_000)),
        ]
    );
}

#[test]
fn an_arc_feature_becomes_a_stroked_arc() {
    let mut layer = Layer::new(
        "arcs",
        etcharion_model::LayerKind::Copper,
        etcharion_model::LayerSide::Top,
    );
    let text = "UNITS=MM\n$3 r254.0\nA 1.0 0.0 0.0 1.0 0.0 0.0 3 P 0\n";
    let stats = parse_features_with_font(text, &mut layer, None);
    assert_eq!(stats.arcs, 1);
    let object = &layer.objects[0];
    assert_eq!(object.kind, ObjectKind::Arc);
    let points = layer.object_points(object);
    assert!(points.len() > 4);
    // Without the trailing direction word the historical counter-clockwise
    // reading is kept: the quarter arc from (1, 0) to (0, 1) passes the upper
    // right quadrant.
    assert!(
        points
            .iter()
            .any(|p| p.x.get() > 500_000 && p.y.get() > 500_000)
    );
    assert!(
        !points
            .iter()
            .any(|p| p.x.get() > 500_000 && p.y.get() < -500_000)
    );
}

#[test]
fn an_arc_feature_honours_its_direction_word() {
    // `A ... P 0 Y`: the same ends around the origin, walked clockwise, go
    // the long way through the lower right instead of the short upper arc.
    let mut layer = Layer::new(
        "arcs",
        etcharion_model::LayerKind::Copper,
        etcharion_model::LayerSide::Top,
    );
    let text = "UNITS=MM\n$3 r254.0\nA 1.0 0.0 0.0 1.0 0.0 0.0 3 P 0 Y\n";
    let stats = parse_features_with_font(text, &mut layer, None);
    assert_eq!(stats.arcs, 1);
    let points = layer.object_points(&layer.objects[0]);
    assert!(
        points
            .iter()
            .any(|p| p.x.get() > 500_000 && p.y.get() < -500_000)
    );

    let mut counter = Layer::new(
        "arcs",
        etcharion_model::LayerKind::Copper,
        etcharion_model::LayerSide::Top,
    );
    let text = "UNITS=MM\n$3 r254.0\nA 1.0 0.0 0.0 1.0 0.0 0.0 3 P 0 N\n";
    parse_features_with_font(text, &mut counter, None);
    let points = counter.object_points(&counter.objects[0]);
    assert!(
        points
            .iter()
            .any(|p| p.x.get() > 500_000 && p.y.get() > 500_000)
    );
    assert!(
        !points
            .iter()
            .any(|p| p.x.get() > 500_000 && p.y.get() < -500_000)
    );
}

#[test]
fn a_pad_surface_becomes_an_outline_flash() {
    // KiCad writes a custom outline pad as a surface carrying `.pad_usage`
    // instead of a `P` record. It must stay a pad (flash colour and identity),
    // while an equally plain surface without the attribute stays a region.
    let text = "UNITS=MM\n\
@0 .string\n\
@1 .pad_usage\n\
@2 .smd\n\
F 2\n\
S P 0 ;1=0,2\n\
OB 8.0 0.0 I\n\
OS 8.0 0.0\n\
OS 8.0 2.0\n\
OS 10.0 2.0\n\
OS 10.0 0.0\n\
OS 12.0 0.0\n\
OS 12.0 2.0\n\
OS 12.0 4.0\n\
OS 8.0 4.0\n\
OS 8.0 0.0\n\
OE\n\
SE\n\
S P 0\n\
OB 0.0 0.0 I\n\
OS 4.0 0.0\n\
OS 4.0 4.0\n\
OS 0.0 4.0\n\
OS 0.0 0.0\n\
OE\n\
SE\n";
    let mut layer = Layer::new(
        "F.CU",
        etcharion_model::LayerKind::Copper,
        etcharion_model::LayerSide::Top,
    );
    let stats = parse_features_with_font(text, &mut layer, None);
    assert_eq!(stats.pads, 1);
    assert_eq!(stats.surfaces, 1);
    assert_eq!(stats.skipped, 0);
    assert_eq!(layer.objects[0].kind, ObjectKind::Flash);
    assert_eq!(layer.objects[1].kind, ObjectKind::Region);
    let flash = &layer.objects[0];
    let centre = layer.object_points(flash)[0];
    assert_eq!(centre, Point::new(Nm::new(10_000_000), Nm::new(2_000_000)));
    let aperture = layer.apertures.get(&flash.aperture).expect("outline pad");
    let ApertureShape::Outline { points } = &aperture.shape else {
        panic!("expected an outline aperture, got {:?}", aperture.shape);
    };
    assert_eq!(points.len(), 8);
    let xs = points
        .iter()
        .map(|point| point.x.get() + centre.x.get())
        .collect::<Vec<_>>();
    let ys = points
        .iter()
        .map(|point| point.y.get() + centre.y.get())
        .collect::<Vec<_>>();
    assert_eq!(xs.iter().min(), Some(&8_000_000));
    assert_eq!(xs.iter().max(), Some(&12_000_000));
    assert_eq!(ys.iter().min(), Some(&0));
    assert_eq!(ys.iter().max(), Some(&4_000_000));
}

#[test]
fn a_pad_surface_with_a_hole_stays_a_region() {
    let text = "UNITS=MM\n\
@0 .pad_usage\n\
F 1\n\
S P 0 ;0=0\n\
OB 0.0 0.0 I\n\
OS 10.0 0.0\n\
OS 10.0 10.0\n\
OS 0.0 10.0\n\
OS 0.0 0.0\n\
OE\n\
IB 2.0 2.0\n\
IS 4.0 2.0\n\
IS 4.0 4.0\n\
IS 2.0 4.0\n\
IE\n\
SE\n";
    let mut layer = Layer::new(
        "F.CU",
        etcharion_model::LayerKind::Copper,
        etcharion_model::LayerSide::Top,
    );
    let stats = parse_features_with_font(text, &mut layer, None);
    assert_eq!(stats.pads, 0);
    assert_eq!(stats.surfaces, 1);
    assert_eq!(layer.objects.len(), 1);
    assert_eq!(layer.objects[0].kind, ObjectKind::Region);
    assert_eq!(layer.object_holes(&layer.objects[0]).count(), 1);
}

#[test]
fn identical_pad_surfaces_share_one_outline_aperture() {
    let text = "UNITS=MM\n\
@0 .pad_usage\n\
F 2\n\
S P 0 ;0=0\n\
OB 0.0 0.0 I\n\
OS 0.0 0.0\n\
OS 3.000001 0.0\n\
OS 3.000001 2.0\n\
OS 0.0 2.0\n\
OS 0.0 0.0\n\
OE\n\
SE\n\
S P 0 ;0=0\n\
OB 10.0 0.0 I\n\
OS 10.0 0.0\n\
OS 13.0 0.0\n\
OS 13.0 2.0\n\
OS 10.0 2.0\n\
OS 10.0 0.0\n\
OE\n\
SE\n";
    let mut layer = Layer::new(
        "F.CU",
        etcharion_model::LayerKind::Copper,
        etcharion_model::LayerSide::Top,
    );
    let stats = parse_features_with_font(text, &mut layer, None);
    assert_eq!(stats.pads, 2);
    assert_eq!(stats.surfaces, 0);
    assert_eq!(layer.objects[0].kind, ObjectKind::Flash);
    assert_eq!(layer.objects[1].kind, ObjectKind::Flash);
    assert_eq!(
        layer.objects[0].aperture, layer.objects[1].aperture,
        "two pads of one shape share one D-code"
    );
}
