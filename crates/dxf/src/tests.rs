use super::*;
use etcharion_model::{LayerKind, LayerSide, Nm, ObjectKind, Point};

const SAMPLE: &str = "0\nSECTION\n2\nHEADER\n9\n$INSUNITS\n70\n4\n0\nENDSEC\n0\nSECTION\n2\nENTITIES\n\
0\nLINE\n8\nTop\n10\n0.0\n20\n0.0\n11\n5.0\n21\n0.0\n\
0\nCIRCLE\n8\nTop\n10\n2.0\n20\n3.0\n40\n0.5\n\
0\nLWPOLYLINE\n8\nTop\n70\n1\n10\n0.0\n20\n0.0\n10\n1.0\n20\n0.0\n10\n1.0\n20\n1.0\n\
0\nARC\n8\nBottom\n10\n0.0\n20\n0.0\n40\n2.0\n50\n0.0\n51\n90.0\n\
0\nTEXT\n8\nTop\n10\n0.0\n20\n0.0\n1\nhello\n\
0\nENDSEC\n0\nEOF\n";

#[test]
fn reads_lines_circles_polylines_and_arcs_and_counts_skipped() {
    let (board, stats) = read_dxf_with_stats(SAMPLE).unwrap();
    assert_eq!(board.layers.len(), 2, "Top and Bottom");
    let top = board
        .layers
        .iter()
        .find(|layer| layer.name == "Top")
        .unwrap();
    assert_eq!(top.len(), 3, "line, circle, closed polyline; text skipped");
    assert_eq!(top.objects[0].kind, ObjectKind::Trace);
    assert_eq!(top.objects[1].kind, ObjectKind::Region, "circle filled");
    assert_eq!(top.objects[2].kind, ObjectKind::Region, "closed polyline");
    assert_eq!(stats.entities, 4);
    assert_eq!(stats.skipped, 1);
    assert_eq!(stats.points, 2 + 32 + 3 + 33);
    let start = top.object_points(&top.objects[0])[0];
    assert_eq!(start, Point::new(Nm::ZERO, Nm::ZERO));
    let end = top.object_points(&top.objects[0])[1];
    assert_eq!(end, Point::new(Nm::new(5_000_000), Nm::ZERO));
}

#[test]
fn the_insunits_scale_the_coordinates() {
    let inches = SAMPLE.replace("70\n4\n", "70\n1\n");
    let (board, _) = read_dxf_with_stats(&inches).unwrap();
    let top = board
        .layers
        .iter()
        .find(|layer| layer.name == "Top")
        .unwrap();
    let end = top.object_points(&top.objects[0])[1];
    assert_eq!(end, Point::new(Nm::new(127_000_000), Nm::ZERO), "5 inches");
}

#[test]
fn reads_the_r12_polyline_vertex_sequence() {
    let source = "0\nSECTION\n2\nENTITIES\n\
0\nPOLYLINE\n8\nTop\n66\n1\n70\n1\n\
0\nVERTEX\n8\nTop\n10\n0.0\n20\n0.0\n\
0\nVERTEX\n8\nTop\n10\n2.0\n20\n0.0\n\
0\nVERTEX\n8\nTop\n10\n2.0\n20\n1.0\n\
0\nSEQEND\n8\nTop\n0\nENDSEC\n0\nEOF\n";
    let (board, stats) = read_dxf_with_stats(source).unwrap();
    let layer = &board.layers[0];
    assert_eq!(stats.entities, 1);
    assert_eq!(stats.skipped, 0);
    assert_eq!(layer.len(), 1);
    assert_eq!(layer.objects[0].kind, ObjectKind::Region);
    assert_eq!(layer.object_points(&layer.objects[0]).len(), 3);
}

#[test]
fn non_finite_and_overflowing_numbers_skip_their_entity() {
    let source = "0\nSECTION\n2\nENTITIES\n\
0\nLINE\n8\nTop\n10\nNaN\n20\n0.0\n11\n5.0\n21\n0.0\n\
0\nCIRCLE\n8\nTop\n10\n0.0\n20\n0.0\n40\ninf\n\
0\nLINE\n8\nTop\n10\n0.0\n20\n0.0\n11\n1e308\n21\n0.0\n\
0\nLINE\n8\nTop\n10\n0.0\n20\n0.0\n11\n1.0\n21\n1.0\n\
0\nLWPOLYLINE\n8\nTop\n70\n0\n10\n0.0\n20\n0.0\n10\nNaN\n20\n1.0\n\
0\nENDSEC\n0\nEOF\n";
    let (board, stats) = read_dxf_with_stats(source).unwrap();
    assert_eq!(stats.entities, 1);
    assert_eq!(stats.skipped, 4);
    assert_eq!(board.layers[0].len(), 1);
    let end = board.layers[0].object_points(&board.layers[0].objects[0])[1];
    assert_eq!(end, Point::new(Nm::new(1_000_000), Nm::new(1_000_000)));
}

#[test]
fn an_unpaired_group_code_is_an_error() {
    let error = read_dxf("0\nSECTION\n2\nENTITIES\n0\n").unwrap_err();
    assert!(matches!(error, DxfError::Unpaired(_)), "{error}");
}

#[test]
fn empty_and_entityless_inputs_are_errors() {
    assert!(matches!(read_dxf(""), Err(DxfError::Empty)));
    assert!(matches!(
        read_dxf("0\nSECTION\n2\nHEADER\n0\nENDSEC\n0\nEOF\n"),
        Err(DxfError::NoEntities)
    ));
}

#[test]
fn the_size_and_budget_limits_refuse_before_allocating() {
    assert!(check_size(MAX_BYTES).is_ok());
    assert!(matches!(
        check_size(MAX_BYTES + 1),
        Err(DxfError::TooLarge { .. })
    ));
    let stats = DxfStats {
        entities: MAX_ENTITIES,
        skipped: 0,
        points: 0,
    };
    assert!(matches!(
        ensure_entity_budget(&stats),
        Err(DxfError::TooManyEntities { .. })
    ));
    let stats = DxfStats {
        entities: 0,
        skipped: 0,
        points: MAX_POINTS,
    };
    assert!(matches!(
        ensure_point_budget(&stats, 1),
        Err(DxfError::TooManyPoints { .. })
    ));
}

#[test]
fn measurement_and_missing_units_scale_altium_drawings() {
    // Altium's metric export writes $INSUNITS=1 (inches) beside
    // $MEASUREMENT=1; the measurement is the authored unit.
    let metric = "0\nSECTION\n2\nHEADER\n9\n$INSUNITS\n70\n1\n9\n$MEASUREMENT\n70\n1\n\
0\nENDSEC\n0\nSECTION\n2\nENTITIES\n0\nLINE\n8\nTop\n10\n0\n20\n0\n11\n1\n21\n0\n\
0\nENDSEC\n0\nEOF\n";
    let (board, _) = read_dxf_with_stats(metric).unwrap();
    let end = board.layers[0].object_points(&board.layers[0].objects[0])[1];
    assert_eq!(end, Point::new(Nm::new(1_000_000), Nm::ZERO));

    let imperial = metric.replace("$MEASUREMENT\n70\n1", "$MEASUREMENT\n70\n0");
    let (board, _) = read_dxf_with_stats(&imperial).unwrap();
    let end = board.layers[0].object_points(&board.layers[0].objects[0])[1];
    assert_eq!(end, Point::new(Nm::new(25_400_000), Nm::ZERO));

    // R12/R13 carries neither key; its drawing limits distinguish the unit.
    let legacy = "0\nSECTION\n2\nHEADER\n9\n$LIMMAX\n10\n20\n20\n10\n\
0\nENDSEC\n0\nSECTION\n2\nENTITIES\n0\nLINE\n8\nTop\n10\n0\n20\n0\n11\n1\n21\n0\n\
0\nENDSEC\n0\nEOF\n";
    let (board, _) = read_dxf_with_stats(legacy).unwrap();
    let end = board.layers[0].object_points(&board.layers[0].objects[0])[1];
    assert_eq!(end, Point::new(Nm::new(25_400_000), Nm::ZERO));
}

#[test]
fn an_r14_metre_drawing_with_measurement_zero_uses_its_extents() {
    let drawing = "0\nSECTION\n2\nHEADER\n9\n$ACADVER\n1\nAC1014\n\
9\n$EXTMIN\n10\n-37.85\n20\n-109.22\n9\n$EXTMAX\n10\n166.5\n20\n168.6\n\
9\n$LIMMAX\n10\n0.0\n20\n0.0\n9\n$MEASUREMENT\n70\n0\n0\nENDSEC\n\
0\nSECTION\n2\nENTITIES\n0\nLINE\n8\nTop\n10\n0\n20\n0\n11\n204.35\n21\n277.82\n\
0\nENDSEC\n0\nEOF\n";
    let (board, _) = read_dxf_with_stats(drawing).unwrap();
    let end = board.layers[0].object_points(&board.layers[0].objects[0])[1];
    assert_eq!(
        end,
        Point::new(Nm::new(204_350_000), Nm::new(277_820_000)),
        "a 204 x 278 drawing is millimetres, not inches"
    );

    let small = drawing
        .replace("166.5", "10.0")
        .replace("168.6", "10.0")
        .replace("-37.85", "0.0")
        .replace("-109.22", "0.0");
    let (board, _) = read_dxf_with_stats(&small).unwrap();
    let end = board.layers[0].object_points(&board.layers[0].objects[0])[1];
    assert_eq!(
        end.x.get(),
        5_190_490_000,
        "a sub-50 extent switches to inches"
    );
}

#[test]
fn a_bulged_closed_polyline_keeps_its_width() {
    let source = "0\nSECTION\n2\nENTITIES\n0\nLWPOLYLINE\n8\nTop\n70\n1\n43\n0.5\n\
10\n0\n20\n0\n42\n1.0\n10\n0.5\n20\n0\n42\n1.0\n0\nENDSEC\n0\nEOF\n";
    let (board, _) = read_dxf_with_stats(source).unwrap();
    let layer = &board.layers[0];
    assert_eq!(layer.objects.len(), 1);
    let object = &layer.objects[0];
    assert_eq!(object.kind, ObjectKind::Polygon);
    assert_eq!(object.width.get(), 500_000);
    assert!(
        layer.object_points(object).len() > 20,
        "the arcs are sampled"
    );
}

#[test]
fn a_block_insert_places_and_rotates_its_geometry() {
    let source = "0\nSECTION\n2\nBLOCKS\n0\nBLOCK\n2\nPAD\n10\n0\n20\n0\n\
0\nLINE\n8\nTop Layer\n10\n0\n20\n0\n11\n1\n21\n0\n0\nENDBLK\n\
0\nENDSEC\n0\nSECTION\n2\nENTITIES\n0\nINSERT\n8\n0\n2\nPAD\n10\n10\n20\n20\n50\n90\n\
0\nENDSEC\n0\nEOF\n";
    let (board, _) = read_dxf_with_stats(source).unwrap();
    let layer = &board.layers[0];
    assert_eq!(layer.name, "Top Layer");
    assert_eq!(layer.kind(), LayerKind::Copper);
    assert_eq!(layer.side, LayerSide::Top);
    let points = layer.object_points(&layer.objects[0]);
    assert_eq!(
        points[0],
        Point::new(Nm::new(10_000_000), Nm::new(20_000_000))
    );
    assert_eq!(
        points[1],
        Point::new(Nm::new(10_000_000), Nm::new(21_000_000))
    );
}

#[test]
fn duplicate_copper_lines_become_one_filled_region() {
    let source = "0\nSECTION\n2\nENTITIES\n\
0\nLINE\n8\nGND(1)\n10\n0\n20\n0\n11\n10\n21\n0\n\
0\nLINE\n8\nGND(1)\n10\n10\n20\n0\n11\n10\n21\n10\n\
0\nLINE\n8\nGND(1)\n10\n10\n20\n10\n11\n0\n21\n10\n\
0\nLINE\n8\nGND(1)\n10\n0\n20\n10\n11\n0\n21\n0\n\
0\nLINE\n8\nGND(1)\n10\n0\n20\n0\n11\n10\n21\n0\n\
0\nENDSEC\n0\nEOF\n";
    let (board, stats) = read_dxf_with_stats(source).unwrap();
    let layer = &board.layers[0];
    assert_eq!(layer.objects.len(), 1);
    assert_eq!(layer.objects[0].kind, ObjectKind::Region);
    assert_eq!(layer.object_points(&layer.objects[0]).len(), 4);
    assert_eq!(stats.entities, 1);
}

#[test]
fn a_solid_hatch_boundary_becomes_a_filled_region() {
    let source = "0\nSECTION\n2\nENTITIES\n0\nHATCH\n8\nTop Layer\n10\n0\n20\n0\n30\n0\n\
2\nSOLID\n70\n1\n71\n1\n91\n1\n92\n1\n93\n4\n72\n1\n\
10\n0\n20\n0\n11\n10\n21\n0\n72\n1\n10\n10\n20\n0\n11\n10\n21\n10\n\
72\n1\n10\n10\n20\n10\n11\n0\n21\n10\n72\n1\n10\n0\n20\n10\n11\n0\n21\n0\n97\n1\n\
0\nENDSEC\n0\nEOF\n";
    let (board, _) = read_dxf_with_stats(source).unwrap();
    let layer = &board.layers[0];
    assert_eq!(layer.objects.len(), 1);
    assert_eq!(layer.objects[0].kind, ObjectKind::Region);
    assert_eq!(layer.object_points(&layer.objects[0]).len(), 4);
}

#[test]
fn polyface_mesh_vertices_are_skipped_not_drawn_to_the_origin() {
    let source = "0\nSECTION\n2\nENTITIES\n\
0\nLINE\n8\nTop\n10\n0\n20\n0\n11\n1\n21\n0\n\
0\nPOLYLINE\n8\nTop\n66\n1\n70\n64\n\
0\nVERTEX\n8\nTop\n10\n0\n20\n0\n70\n192\n\
0\nVERTEX\n8\nTop\n10\n1\n20\n0\n70\n192\n\
0\nVERTEX\n8\nTop\n10\n1\n20\n1\n70\n192\n\
0\nVERTEX\n8\nTop\n10\n0\n20\n1\n70\n192\n\
0\nVERTEX\n8\nTop\n10\n0\n20\n0\n70\n128\n71\n3\n72\n4\n\
0\nSEQEND\n8\nTop\n0\nENDSEC\n0\nEOF\n";
    let (board, stats) = read_dxf_with_stats(source).unwrap();
    assert_eq!(stats.skipped, 1);
    let layer = &board.layers[0];
    assert_eq!(layer.len(), 1, "only the line reaches the board");
    assert_eq!(layer.objects[0].kind, ObjectKind::Trace);
}

#[test]
fn a_hatch_of_circular_arc_edges_is_sampled_on_the_arcs() {
    let source = "0\nSECTION\n2\nENTITIES\n\
0\nHATCH\n8\nTop Layer\n2\nSOLID\n70\n1\n91\n1\n92\n1\n93\n4\n\
72\n2\n10\n0\n20\n0\n40\n1\n50\n0\n51\n90\n73\n1\n\
72\n2\n10\n0\n20\n0\n40\n1\n50\n90\n51\n180\n73\n1\n\
72\n2\n10\n0\n20\n0\n40\n1\n50\n180\n51\n270\n73\n1\n\
72\n2\n10\n0\n20\n0\n40\n1\n50\n270\n51\n360\n73\n1\n\
97\n1\n75\n0\n76\n1\n98\n0\n0\nENDSEC\n0\nEOF\n";
    let (board, _) = read_dxf_with_stats(source).unwrap();
    let layer = &board.layers[0];
    assert_eq!(layer.objects[0].kind, ObjectKind::Region);
    let points = layer.object_points(&layer.objects[0]);
    assert_eq!(points.len(), 32, "four quarter arcs sampled at 32 steps");
    assert!(
        !points.contains(&Point::new(Nm::ZERO, Nm::ZERO)),
        "arc centres are not boundary vertices"
    );
}

#[test]
fn a_hatch_polyline_boundary_keeps_its_bulges() {
    let source = "0\nSECTION\n2\nENTITIES\n\
0\nHATCH\n8\nTop Layer\n2\nSOLID\n70\n1\n91\n1\n92\n3\n\
72\n1\n73\n1\n93\n2\n10\n0\n20\n0\n42\n1\n\
10\n2\n20\n0\n42\n1\n97\n1\n75\n0\n76\n1\n98\n0\n\
0\nENDSEC\n0\nEOF\n";
    let (board, _) = read_dxf_with_stats(source).unwrap();
    let layer = &board.layers[0];
    assert_eq!(layer.objects[0].kind, ObjectKind::Region);
    assert!(layer.object_points(&layer.objects[0]).len() > 20);
}

#[test]
fn layer_names_pick_their_type_and_side() {
    use etcharion_model::LayerType;
    let cases = [
        (
            "ASSEMBLY_OUTLINES_TOP",
            LayerType::AssemblyTop,
            LayerSide::Top,
        ),
        (
            "ASSEMBLY_OUTLINES_BTM",
            LayerType::AssemblyBottom,
            LayerSide::Bottom,
        ),
        (
            "ASSEMBLY_PART_NUMBERS_BTM",
            LayerType::AssemblyBottom,
            LayerSide::Bottom,
        ),
        ("ASSEMBLY_REF_DES_TOP", LayerType::RefDesTop, LayerSide::Top),
        ("BOARD_ORIGIN", LayerType::Graphic, LayerSide::None),
        ("BOARD_OUTLINE", LayerType::Border, LayerSide::None),
        ("DRILL_DRAWING", LayerType::Graphic, LayerSide::None),
        ("NC_DRILL_ORIGIN", LayerType::Graphic, LayerSide::None),
        ("FIDUCIAL_PADS_TOP", LayerType::Top, LayerSide::Top),
        ("FIDUCIAL_PADS_BTM", LayerType::Bottom, LayerSide::Bottom),
        (
            "GENERATED_SILKSCREEN_TOP",
            LayerType::SilkscreenTop,
            LayerSide::Top,
        ),
        (
            "GENERATED_SILKSCREEN_BTM",
            LayerType::SilkscreenBottom,
            LayerSide::Bottom,
        ),
        (
            "MOUNTING_HOLES_LAYER_BOT17",
            LayerType::NcPrimary,
            LayerSide::None,
        ),
        (
            "MOUNTING_HOLES_LAYER_TOP",
            LayerType::NcPrimary,
            LayerSide::None,
        ),
        (
            "PART_HOLES_LAYER_BOTTOM",
            LayerType::NcPrimary,
            LayerSide::None,
        ),
        (
            "PART_HOLES_LAYER_TOP",
            LayerType::NcPrimary,
            LayerSide::None,
        ),
        (
            "PART_PADS_LAYER_BOTTOM",
            LayerType::Bottom,
            LayerSide::Bottom,
        ),
        ("PART_PADS_LAYER_TOP", LayerType::Top, LayerSide::Top),
        ("PART_PADS_SMD_BTM", LayerType::Bottom, LayerSide::Bottom),
        ("PART_PADS_SMD_TOP", LayerType::Top, LayerSide::Top),
    ];
    let mut source = String::from(
        "0\nSECTION\n2\nHEADER\n9\n$INSUNITS\n70\n4\n0\nENDSEC\n0\nSECTION\n2\nENTITIES\n",
    );
    for (index, (name, _, _)) in cases.iter().enumerate() {
        source.push_str(&format!(
            "0\nLINE\n8\n{name}\n10\n0\n20\n{index}\n11\n1\n21\n{index}\n"
        ));
    }
    source.push_str("0\nENDSEC\n0\nEOF\n");
    let (board, _) = read_dxf_with_stats(&source).unwrap();
    for (name, expected_type, expected_side) in cases {
        let layer = board
            .layers
            .iter()
            .find(|layer| layer.name == name)
            .unwrap_or_else(|| panic!("missing {name}"));
        assert_eq!(layer.ty, expected_type, "type of {name}");
        assert_eq!(layer.side, expected_side, "side of {name}");
    }
}

#[test]
fn a_nameless_copper_side_falls_back_to_the_layer_table_colour() {
    use etcharion_model::LayerType;
    let source = "0\nSECTION\n2\nTABLES\n\
0\nLAYER\n2\nTOP_PADS\n70\n0\n62\n70\n\
0\nLAYER\n2\nBOTTOM_PADS\n70\n0\n62\n10\n\
0\nLAYER\n2\nPADS_LAYER14\n70\n0\n62\n70\n\
0\nLAYER\n2\nPADS_LAYER15\n70\n0\n62\n10\n0\nENDSEC\n\
0\nSECTION\n2\nHEADER\n9\n$INSUNITS\n70\n4\n0\nENDSEC\n\
0\nSECTION\n2\nENTITIES\n\
0\nLINE\n8\nTOP_PADS\n10\n0\n20\n0\n11\n1\n21\n0\n\
0\nLINE\n8\nBOTTOM_PADS\n10\n0\n20\n1\n11\n1\n21\n1\n\
0\nLINE\n8\nPADS_LAYER14\n10\n0\n20\n2\n11\n1\n21\n2\n\
0\nLINE\n8\nPADS_LAYER15\n10\n0\n20\n3\n11\n1\n21\n3\n\
0\nENDSEC\n0\nEOF\n";
    let (board, _) = read_dxf_with_stats(source).unwrap();
    let find = |name: &str| {
        board
            .layers
            .iter()
            .find(|layer| layer.name == name)
            .unwrap()
    };
    assert_eq!(find("PADS_LAYER14").ty, LayerType::Top);
    assert_eq!(find("PADS_LAYER14").side, LayerSide::Top);
    assert_eq!(find("PADS_LAYER15").ty, LayerType::Bottom);
    assert_eq!(find("PADS_LAYER15").side, LayerSide::Bottom);
}
