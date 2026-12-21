//! Unit tests for the IPC-2581 reader and writer.

use crate::*;

const SAMPLE: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<IPC-2581 revision="C" xmlns="http://webstds.ipc.org/2581">
  <Content>
<CadHeader units="MILLIMETER"/>
<CadData>
  <Layer name="top_copper" layerFunction="CONDUCTOR" side="TOP"/>
  <Step name="board">
    <DictionaryStandard units="MILLIMETER">
      <EntryStandard id="c1"><Circle diameter="1.0"/></EntryStandard>
    </DictionaryStandard>
    <DictionaryLineDesc units="MILLIMETER">
      <EntryLineDesc id="l1"><LineDesc lineWidth="0.25"/></EntryLineDesc>
    </DictionaryLineDesc>
    <LayerFeature layerRef="top_copper">
      <Set net="GND">
        <Line startX="0" startY="0" endX="5" endY="0"><LineDescRef id="l1"/></Line>
      </Set>
      <Polygon>
        <PolyBegin x="6" y="0"/>
        <PolyStepSegment x="8" y="0"/>
        <PolyStepSegment x="8" y="2"/>
        <PolyStepSegment x="6" y="2"/>
      </Polygon>
      <Pad>
        <StandardPrimitiveRef id="c1"/>
        <Location x="1" y="1"/>
      </Pad>
    </LayerFeature>
  </Step>
</CadData>
  </Content>
</IPC-2581>"#;

#[test]
fn pads_lines_and_polygons_are_read() {
    let parsed = parse(SAMPLE).unwrap();
    assert_eq!(parsed.stats.layers, 1);
    assert_eq!(parsed.stats.pads, 1);
    assert_eq!(parsed.stats.traces, 1);
    assert_eq!(parsed.stats.regions, 1);
    // One `Set net` names the line; the pad and the polygon sit outside one.
    assert_eq!(parsed.stats.nets, 1);

    let layer = &parsed.board.layers[0];
    assert_eq!(layer.kind(), LayerKind::Copper);
    assert_eq!(layer.side, LayerSide::Top);
    assert_eq!(layer.objects.len(), 3);

    let pad = layer
        .objects
        .iter()
        .find(|object| object.kind == ObjectKind::Flash)
        .unwrap();
    let point = layer.object_points(pad)[0];
    assert_eq!(point, Point::new(Nm::new(1_000_000), Nm::new(1_000_000)));
    assert_eq!(layer.apertures.len(), 1);
}

const POUR_WITH_A_CUTOUT: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<IPC-2581 revision="C" xmlns="http://webstds.ipc.org/2581">
  <Content>
<CadHeader units="MILLIMETER"/>
<CadData>
  <Layer name="top_copper" layerFunction="CONDUCTOR" side="TOP"/>
  <Step name="board">
    <LayerFeature layerRef="top_copper">
      <Contour>
        <Polygon>
          <PolyBegin x="0" y="0"/>
          <PolyStepSegment x="10" y="0"/>
          <PolyStepSegment x="10" y="10"/>
          <PolyStepSegment x="0" y="10"/>
        </Polygon>
        <Cutout>
          <PolyBegin x="2" y="2"/>
          <PolyStepSegment x="4" y="2"/>
          <PolyStepSegment x="4" y="4"/>
        </Cutout>
      </Contour>
    </LayerFeature>
  </Step>
</CadData>
  </Content>
</IPC-2581>"#;

#[test]
fn a_pour_keeps_the_cutouts_that_open_it() {
    let parsed = parse(POUR_WITH_A_CUTOUT).unwrap();
    assert_eq!(parsed.stats.regions, 1);
    let layer = &parsed.board.layers[0];
    let region = layer
        .objects
        .iter()
        .find(|object| object.kind == ObjectKind::Region)
        .unwrap();
    let rings = layer.object_holes(region).collect::<Vec<_>>();
    assert_eq!(rings.len(), 1);
    assert_eq!(rings[0].len(), 3);
}

const OUTLINE_PRIMITIVE: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<IPC-2581 revision="C" xmlns="http://webstds.ipc.org/2581">
  <Content>
<CadHeader units="MILLIMETER"/>
<CadData>
  <Layer name="top_copper" layerFunction="CONDUCTOR" side="TOP"/>
  <Step name="board">
    <DictionaryStandard units="MILLIMETER">
      <EntryStandard id="POLYLINE_1">
        <Contour>
          <Polygon>
            <PolyBegin x="-1" y="-0.5"/>
            <PolyStepSegment x="1" y="-0.5"/>
            <PolyStepSegment x="1" y="0.5"/>
            <PolyStepSegment x="-1" y="0.5"/>
          </Polygon>
        </Contour>
      </EntryStandard>
    </DictionaryStandard>
    <LayerFeature layerRef="top_copper">
      <Pad>
        <StandardPrimitiveRef id="POLYLINE_1"/>
        <Location x="5" y="5"/>
      </Pad>
    </LayerFeature>
  </Step>
</CadData>
  </Content>
</IPC-2581>"#;

#[test]
fn a_primitive_described_by_its_outline_becomes_a_pad() {
    let parsed = parse(OUTLINE_PRIMITIVE).unwrap();
    assert_eq!(parsed.stats.pads, 1);
    // The dictionary outline is a pad shape, not a piece of copper.
    assert_eq!(parsed.stats.regions, 0);
    let layer = &parsed.board.layers[0];
    let aperture = layer.apertures.values().next().unwrap();
    match &aperture.shape {
        etcharion_model::ApertureShape::Outline { points } => assert_eq!(points.len(), 4),
        other => panic!("expected an outline, got {other:?}"),
    }
}

const PAD_STACK: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<IPC-2581 revision="C" xmlns="http://webstds.ipc.org/2581">
  <Content>
<CadHeader units="MILLIMETER"/>
<CadData>
  <Layer name="top_copper" layerFunction="CONDUCTOR" side="TOP"/>
  <Step name="board">
    <DictionaryStandard units="MILLIMETER">
      <EntryStandard id="c1"><Circle diameter="1.0"/></EntryStandard>
    </DictionaryStandard>
    <DictionaryLineDesc units="MILLIMETER">
      <EntryLineDesc id="l1"><LineDesc lineWidth="0.25"/></EntryLineDesc>
    </DictionaryLineDesc>
    <LayerFeature layerRef="top_copper">
      <Line startX="0" startY="0" endX="5" endY="0"><LineDescRef id="l1"/></Line>
    </LayerFeature>
    <PadStack net="GND">
      <LayerPad layerRef="top_copper">
        <Location x="3" y="4"/>
        <StandardPrimitiveRef id="c1"/>
      </LayerPad>
    </PadStack>
  </Step>
</CadData>
  </Content>
</IPC-2581>"#;

#[test]
fn a_pad_stack_pad_lands_where_the_file_puts_it() {
    let parsed = parse(PAD_STACK).unwrap();
    assert_eq!(parsed.stats.pads, 1);
    let layer = &parsed.board.layers[0];
    let pad = layer
        .objects
        .iter()
        .find(|object| object.kind == ObjectKind::Flash)
        .unwrap();
    assert_eq!(
        layer.object_points(pad),
        &[Point::new(Nm::new(3_000_000), Nm::new(4_000_000))]
    );
}

const INLINE_WIDTH: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<IPC-2581 revision="C" xmlns="http://webstds.ipc.org/2581">
  <Content>
<CadHeader units="MILLIMETER"/>
<CadData>
  <Layer name="top_copper" layerFunction="CONDUCTOR" side="TOP"/>
  <Step name="board">
    <LayerFeature layerRef="top_copper">
      <Line startX="0" startY="0" endX="5" endY="0">
        <LineDesc lineEnd="ROUND" lineWidth="0.17"/>
      </Line>
    </LayerFeature>
  </Step>
</CadData>
  </Content>
</IPC-2581>"#;

#[test]
fn a_line_carries_the_width_of_its_own_descriptor() {
    let parsed = parse(INLINE_WIDTH).unwrap();
    let layer = &parsed.board.layers[0];
    let trace = layer
        .objects
        .iter()
        .find(|object| object.kind == ObjectKind::Trace)
        .unwrap();
    // 0.17 mm, not the 0.1 mm fallback a missing descriptor leaves behind.
    assert_eq!(trace.width, Nm::new(170_000));
}

const ARC: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<IPC-2581 revision="C" xmlns="http://webstds.ipc.org/2581">
  <Content>
<CadHeader units="MILLIMETER"/>
<CadData>
  <Layer name="top_silk" layerFunction="LEGEND" side="TOP"/>
  <Step name="board">
    <LayerFeature layerRef="top_silk">
      <Arc startX="1" startY="0" endX="0" endY="1" centerX="0" centerY="0" clockwise="false">
        <LineDesc lineEnd="ROUND" lineWidth="0.2"/>
      </Arc>
    </LayerFeature>
  </Step>
</CadData>
  </Content>
</IPC-2581>"#;

#[test]
fn an_arc_becomes_a_stroked_polyline() {
    let parsed = parse(ARC).unwrap();
    let layer = &parsed.board.layers[0];
    let object = &layer.objects[0];
    assert_eq!(object.kind, ObjectKind::Arc);
    assert_eq!(object.width, Nm::new(200_000));
    let points = layer.object_points(object);
    assert!(points.len() > 4, "the quarter circle is sampled");
    assert_eq!(
        points.first().copied(),
        Some(Point::new(Nm::new(1_000_000), Nm::ZERO))
    );
    let last = points.last().copied().unwrap();
    // The sampling lands on the end of the quarter circle within a nanometre.
    assert!(last.x.get().abs() <= 1 && (last.y.get() - 1_000_000).abs() <= 1);
}

#[test]
fn a_curved_contour_step_becomes_a_sampled_arc() {
    let text = r#"<?xml version="1.0" encoding="UTF-8"?>
<IPC-2581 revision="C" xmlns="http://webstds.ipc.org/2581">
  <Content>
<CadHeader units="MILLIMETER"/>
<CadData>
  <Layer name="top_copper" layerFunction="CONDUCTOR" side="TOP"/>
  <Step name="board">
    <LayerFeature layerRef="top_copper">
      <Polygon>
        <PolyBegin x="1" y="0"/>
        <PolyStepCurve x="0" y="1" centerX="0" centerY="0" clockwise="false"/>
        <PolyStepSegment x="0" y="0"/>
      </Polygon>
    </LayerFeature>
  </Step>
</CadData>
  </Content>
</IPC-2581>"#;
    let parsed = parse(text).unwrap();
    let layer = &parsed.board.layers[0];
    let region = &layer.objects[0];
    let points = layer.object_points(region);
    assert!(points.len() > 4, "the quarter circle is sampled");
    assert_eq!(points[0], Point::new(Nm::new(1_000_000), Nm::ZERO));
    let corner = points
        .iter()
        .position(|point| point.x.get().abs() <= 1000 && (point.y.get() - 1_000_000).abs() <= 1000)
        .expect("the curve reaches its end");
    assert!(corner > 1, "the end is not the first sample");
}

#[test]
fn a_self_closing_arc_is_drawn_not_skipped() {
    let text = r#"<?xml version="1.0" encoding="UTF-8"?>
<IPC-2581 revision="C" xmlns="http://webstds.ipc.org/2581">
  <Content>
<CadHeader units="MILLIMETER"/>
<CadData>
  <Layer name="top_copper" layerFunction="CONDUCTOR" side="TOP"/>
  <Step name="board">
    <LayerFeature layerRef="top_copper">
      <Arc startX="1" startY="0" endX="0" endY="1" centerX="0" centerY="0" clockwise="false"/>
    </LayerFeature>
  </Step>
</CadData>
  </Content>
</IPC-2581>"#;
    let parsed = parse(text).unwrap();
    let layer = &parsed.board.layers[0];
    assert_eq!(layer.objects.len(), 1);
    assert_eq!(layer.objects[0].kind, ObjectKind::Arc);
    assert!(layer.object_points(&layer.objects[0]).len() > 4);
}

#[test]
fn a_dictionary_states_its_own_units() {
    let text = r#"<?xml version="1.0" encoding="UTF-8"?>
<IPC-2581 revision="C" xmlns="http://webstds.ipc.org/2581">
  <Content>
<CadHeader units="MILLIMETER"/>
<CadData>
  <Layer name="top_copper" layerFunction="CONDUCTOR" side="TOP"/>
  <Step name="board">
    <DictionaryStandard units="INCH">
      <EntryStandard id="c1"><Circle diameter="0.04"/></EntryStandard>
    </DictionaryStandard>
    <DictionaryStandard>
      <EntryStandard id="c2"><Circle diameter="1.0"/></EntryStandard>
    </DictionaryStandard>
    <LayerFeature layerRef="top_copper">
      <Pad><StandardPrimitiveRef id="c1"/><Location x="1" y="1"/></Pad>
      <Pad><StandardPrimitiveRef id="c2"/><Location x="5" y="5"/></Pad>
    </LayerFeature>
  </Step>
</CadData>
  </Content>
</IPC-2581>"#;
    let parsed = parse(text).unwrap();
    let layer = &parsed.board.layers[0];
    let diameters = layer
        .apertures
        .values()
        .filter_map(|aperture| match aperture.shape {
            etcharion_model::ApertureShape::Circle { diameter } => Some(diameter.get()),
            _ => None,
        })
        .collect::<Vec<_>>();
    // The inch dictionary gives 0.04" = 1.016 mm; the next one is back on
    // the header's millimetres, so 1.0 stays 1 mm.
    assert!(diameters.contains(&1_016_000), "{diameters:?}");
    assert!(diameters.contains(&1_000_000), "{diameters:?}");
}

#[test]
fn an_empty_document_reads_as_an_empty_board() {
    let parsed = parse("<IPC-2581><Content><CadData/></Content></IPC-2581>").unwrap();
    assert_eq!(parsed.board.layers.len(), 0);
}

#[test]
fn a_written_board_reads_back() {
    use etcharion_model::{Aperture, ApertureShape};

    let mut layer = Layer::new("top_copper", LayerKind::Copper, LayerSide::Top);
    layer.apertures.insert(
        10,
        Aperture {
            code: 10,
            shape: ApertureShape::Circle {
                diameter: Nm::new(1_000_000),
            },
        },
    );
    layer.add_object(
        ObjectKind::Flash,
        10,
        Nm::ZERO,
        &[Point::new(Nm::new(1_000_000), Nm::new(1_000_000))],
        &[],
    );
    layer.add_object(
        ObjectKind::Trace,
        0,
        Nm::new(250_000),
        &[
            Point::new(Nm::new(0), Nm::new(0)),
            Point::new(Nm::new(5_000_000), Nm::new(0)),
        ],
        &[],
    );
    layer.add_object(
        ObjectKind::Region,
        0,
        Nm::ZERO,
        &[
            Point::new(Nm::new(6_000_000), Nm::new(0)),
            Point::new(Nm::new(8_000_000), Nm::new(0)),
            Point::new(Nm::new(8_000_000), Nm::new(2_000_000)),
        ],
        &[],
    );
    let mut board = Board::new();
    board.push(layer);

    let text = to_string(&board);
    let parsed = parse(&text).unwrap();
    assert_eq!(parsed.stats.layers, 1);
    assert_eq!(parsed.stats.pads, 1);
    assert_eq!(parsed.stats.traces, 1);
    assert_eq!(parsed.stats.regions, 1);
    assert_eq!(parsed.board.object_count(), 3);
    assert_eq!(parsed.board.layers[0].kind(), LayerKind::Copper);
    assert_eq!(parsed.board.layers[0].side, LayerSide::Top);
}

#[test]
fn a_polygon_pad_survives_the_writer() {
    use etcharion_model::{Aperture, ApertureShape, Deg};

    let mut layer = Layer::new("top_copper", LayerKind::Copper, LayerSide::Top);
    layer.apertures.insert(
        10,
        Aperture {
            code: 10,
            shape: ApertureShape::Polygon {
                diameter: Nm::new(2_000_000),
                vertices: 6,
                rotation: Deg::new(15.0),
            },
        },
    );
    layer.add_object(
        ObjectKind::Flash,
        10,
        Nm::ZERO,
        &[Point::new(Nm::new(1_000_000), Nm::new(2_000_000))],
        &[],
    );
    let mut board = Board::new();
    board.push(layer);

    let (text, written) = to_string_with_stats(&board);
    assert_eq!(written.pads, 1);
    assert!(written.skipped_shapes.is_empty(), "{written:?}");

    let parsed = parse(&text).expect("the written polygon pad parses");
    assert_eq!(parsed.stats.pads, 1, "the pad is not dropped");
    let layer = &parsed.board.layers[0];
    let pad = layer
        .objects
        .iter()
        .find(|object| object.kind == ObjectKind::Flash)
        .expect("the pad survives");
    assert_eq!(
        layer.object_points(pad),
        &[Point::new(Nm::new(1_000_000), Nm::new(2_000_000))]
    );
    match &layer.apertures[&pad.aperture].shape {
        ApertureShape::Outline { points } => assert_eq!(points.len(), 6),
        other => panic!("expected a six-sided outline, got {other:?}"),
    }
}

#[test]
fn a_stroked_polygon_reopens_as_a_stroke_not_a_pour() {
    use etcharion_model::Aperture;

    let ring = [
        Point::new(Nm::new(0), Nm::new(0)),
        Point::new(Nm::new(2_000_000), Nm::new(0)),
        Point::new(Nm::new(2_000_000), Nm::new(1_000_000)),
        Point::new(Nm::new(0), Nm::new(1_000_000)),
    ];
    let mut layer = Layer::new("top_silk", LayerKind::Silkscreen, LayerSide::Top);
    layer.apertures.insert(
        10,
        Aperture {
            code: 10,
            shape: ApertureShape::Circle {
                diameter: Nm::new(150_000),
            },
        },
    );
    layer.add_object(ObjectKind::Polygon, 10, Nm::new(150_000), &ring, &[]);
    let mut board = Board::new();
    board.push(layer);

    let parsed = parse(&to_string(&board)).expect("the written stroke parses");
    assert_eq!(parsed.stats.regions, 0, "a stroke is not a pour");
    assert_eq!(parsed.stats.traces, 1);
    let layer = &parsed.board.layers[0];
    let object = &layer.objects[0];
    assert_ne!(object.kind, ObjectKind::Region);
    assert_eq!(object.width, Nm::new(150_000));
    let points = layer.object_points(object);
    assert_eq!(points.first(), points.last(), "the ring is closed");
}

#[test]
fn net_names_round_trip_through_the_writer() {
    use std::collections::BTreeMap;

    let mut layer = Layer::new("top_copper", LayerKind::Copper, LayerSide::Top);
    layer.add_object(
        ObjectKind::Trace,
        0,
        Nm::new(250_000),
        &[
            Point::new(Nm::new(0), Nm::ZERO),
            Point::new(Nm::new(2_000_000), Nm::ZERO),
        ],
        &[],
    );
    layer.add_object(
        ObjectKind::Trace,
        0,
        Nm::new(250_000),
        &[
            Point::new(Nm::new(0), Nm::new(1_000_000)),
            Point::new(Nm::new(2_000_000), Nm::new(1_000_000)),
        ],
        &[],
    );
    layer.add_object(
        ObjectKind::Trace,
        0,
        Nm::new(250_000),
        &[
            Point::new(Nm::new(0), Nm::new(2_000_000)),
            Point::new(Nm::new(2_000_000), Nm::new(2_000_000)),
        ],
        &[],
    );
    for (object, name) in [(0, "VCC"), (1, "GND")] {
        let attributes = BTreeMap::from([(".N".to_owned(), name.to_owned())]);
        let index = layer.intern_attributes(&attributes);
        layer.assign_attributes(object, index);
    }
    let mut board = Board::new();
    board.push(layer);

    let text = to_string(&board);
    assert!(text.contains("<Set net=\"VCC\">"), "{text}");
    assert!(text.contains("<Set net=\"GND\">"), "{text}");
    let parsed = parse(&text).expect("the written nets parse");
    let layer = &parsed.board.layers[0];
    assert_eq!(net_of(layer, 0), Some("VCC"));
    assert_eq!(net_of(layer, 1), Some("GND"));
    assert_eq!(net_of(layer, 2), None, "an unnamed object stays unnamed");
}

#[test]
fn a_pour_with_a_hole_keeps_the_cutout_through_the_writer() {
    let outer = [
        Point::new(Nm::new(0), Nm::new(0)),
        Point::new(Nm::new(4_000_000), Nm::new(0)),
        Point::new(Nm::new(4_000_000), Nm::new(4_000_000)),
        Point::new(Nm::new(0), Nm::new(4_000_000)),
    ];
    let hole = [
        Point::new(Nm::new(1_000_000), Nm::new(1_000_000)),
        Point::new(Nm::new(2_000_000), Nm::new(1_000_000)),
        Point::new(Nm::new(2_000_000), Nm::new(2_000_000)),
    ];
    let mut layer = Layer::new("top_copper", LayerKind::Copper, LayerSide::Top);
    layer.add_object(ObjectKind::Region, 0, Nm::ZERO, &outer, &[&hole]);
    let mut board = Board::new();
    board.push(layer);

    let parsed = parse(&to_string(&board)).expect("the written pour parses");
    assert_eq!(parsed.stats.regions, 1);
    let layer = &parsed.board.layers[0];
    let region = layer
        .objects
        .iter()
        .find(|object| object.kind == ObjectKind::Region)
        .expect("the pour survives");
    let holes = layer.object_holes(region).collect::<Vec<_>>();
    assert_eq!(holes.len(), 1, "the cut-out is written and read back");
    assert_eq!(holes[0], hole);
}

#[test]
fn repeated_pads_share_one_aperture() {
    let mut pads = String::new();
    for x in 0..4 {
        pads.push_str(&format!(
            "<Pad><StandardPrimitiveRef id=\"c1\"/><Location x=\"{x}\" y=\"0\"/></Pad>"
        ));
    }
    let text = format!(
        "<?xml version=\"1.0\"?><IPC-2581><Content><CadHeader units=\"MILLIMETER\"/>\
<CadData><Layer name=\"top\" layerFunction=\"CONDUCTOR\" side=\"TOP\"/>\
<Step name=\"board\"><DictionaryStandard units=\"MILLIMETER\">\
<EntryStandard id=\"c1\"><Circle diameter=\"1.0\"/></EntryStandard>\
</DictionaryStandard><LayerFeature layerRef=\"top\">{pads}</LayerFeature>\
</Step></CadData></Content></IPC-2581>"
    );
    let parsed = parse(&text).expect("parsed");
    assert_eq!(parsed.stats.pads, 4);
    assert_eq!(
        parsed.board.layers[0].apertures.len(),
        1,
        "one shape is one aperture, not one per pad"
    );
}

#[test]
fn a_multi_ring_pad_is_reported_instead_of_written_without_a_primitive() {
    use etcharion_model::{Aperture, ApertureShape, Deg};

    let mut layer = Layer::new("top_copper", LayerKind::Copper, LayerSide::Top);
    layer.apertures.insert(
        10,
        Aperture {
            code: 10,
            shape: ApertureShape::Donut {
                width: Nm::new(2_000_000),
                height: Nm::new(2_000_000),
                thickness: Nm::new(300_000),
                rotation: Deg::ZERO,
            },
        },
    );
    layer.add_object(
        ObjectKind::Flash,
        10,
        Nm::ZERO,
        &[Point::new(Nm::ZERO, Nm::ZERO)],
        &[],
    );
    let mut board = Board::new();
    board.push(layer);

    let (text, written) = to_string_with_stats(&board);
    assert_eq!(written.skipped_shapes.get("donut"), Some(&1));
    assert_eq!(written.pads_without_shape, 1);
    assert_eq!(written.pads, 0);
    assert!(
        !text.contains("<Pad>"),
        "a dangling reference is not written"
    );
}

#[test]
fn an_unknown_document_reads_as_an_empty_board() {
    let parsed = parse("<Other><Thing/></Other>").unwrap();
    assert!(parsed.board.layers.is_empty());
    assert_eq!(parsed.stats.pads, 0);
}

#[test]
fn a_set_net_names_the_line_and_the_trace_under_it() {
    let text = r#"<?xml version="1.0" encoding="UTF-8"?>
<IPC-2581 revision="C" xmlns="http://webstds.ipc.org/2581">
  <Content>
    <CadHeader units="MILLIMETER"/>
    <CadData>
      <Layer name="top" layerFunction="CONDUCTOR" side="TOP"/>
      <Layer name="bottom" layerFunction="CONDUCTOR" side="BOTTOM"/>
      <Step name="board">
        <LayerFeature layerRef="top">
          <Set net="POWER">
            <Line startX="0" startY="0" endX="5" endY="0"></Line>
          </Set>
          <Set net="GROUND">
            <Line startX="0" startY="1" endX="5" endY="1"></Line>
          </Set>
        </LayerFeature>
        <LayerFeature layerRef="bottom">
          <Set net="POWER">
            <Line startX="0" startY="0" endX="5" endY="0"></Line>
          </Set>
        </LayerFeature>
      </Step>
    </CadData>
  </Content>
</IPC-2581>"#;
    let parsed = parse(text).unwrap();
    assert_eq!(parsed.stats.nets, 2);
    let top = &parsed.board.layers[0];
    assert_eq!(net_of(top, 0), Some("POWER"));
    assert_eq!(net_of(top, 1), Some("GROUND"));
    // The same name on the other layer is the same net, not a third one.
    let bottom = &parsed.board.layers[1];
    assert_eq!(net_of(bottom, 0), Some("POWER"));
}

#[test]
fn a_pad_stack_net_reaches_the_pad_it_names() {
    let text = r#"<?xml version="1.0" encoding="UTF-8"?>
<IPC-2581 revision="C" xmlns="http://webstds.ipc.org/2581">
  <Content>
    <CadHeader units="MILLIMETER"/>
    <CadData>
      <Layer name="top" layerFunction="CONDUCTOR" side="TOP"/>
      <Step name="board">
        <DictionaryStandard units="MILLIMETER">
          <EntryStandard id="c1"><Circle diameter="1.0"/></EntryStandard>
        </DictionaryStandard>
        <Component refDes="R1" part="R" layerRef="top">
          <PadStack net="SIGNAL">
            <LayerPad layerRef="top">
              <StandardPrimitiveRef id="c1"/>
              <Location x="1" y="1"/>
            </LayerPad>
          </PadStack>
        </Component>
        <LayerFeature layerRef="top">
          <Set net="SIGNAL">
            <Line startX="0" startY="0" endX="3" endY="1"></Line>
          </Set>
        </LayerFeature>
      </Step>
    </CadData>
  </Content>
</IPC-2581>"#;
    let parsed = parse(text).unwrap();
    assert_eq!(parsed.stats.nets, 1);
    let top = &parsed.board.layers[0];
    assert_eq!(top.objects.len(), 2);
    // The loose pad was merged into the layer and kept its name.
    assert_eq!(net_of(top, 0), Some("SIGNAL"));
    assert_eq!(net_of(top, 1), Some("SIGNAL"));
}

#[test]
fn a_nested_set_that_contradicts_its_parent_is_a_counted_conflict() {
    let text = r#"<?xml version="1.0" encoding="UTF-8"?>
<IPC-2581 revision="C">
  <Content>
    <CadHeader units="MILLIMETER"/>
    <Layer name="top" layerFunction="CONDUCTOR" side="TOP"/>
    <Step name="board">
      <LayerFeature layerRef="top">
        <Set net="POWER">
          <Set net="GROUND">
            <Line startX="0" startY="0" endX="5" endY="0"></Line>
          </Set>
        </Set>
      </LayerFeature>
    </Step>
  </Content>
</IPC-2581>"#;
    let parsed = parse(text).unwrap();
    assert_eq!(parsed.stats.net_conflicts, 1);
    // The innermost name wins; the conflict is reported, not hidden.
    assert_eq!(net_of(&parsed.board.layers[0], 0), Some("GROUND"));
}

fn net_of(layer: &Layer, index: usize) -> Option<&str> {
    layer
        .object_attributes(&layer.objects[index])
        .and_then(|attributes| attributes.get(".N"))
        .map(String::as_str)
}

mod component_tests {
    use crate::*;

    #[test]
    fn a_component_carries_placement_pins_and_nets() {
        let xml = r#"<?xml version="1.0"?>
    <IPC-2581 revision="C" xmlns="http://webstds.ipc.org/2581">
      <Content><CadData>
    <Layer name="top_copper" layerFunction="CONDUCTOR" side="TOP"/>
    <Step name="board">
      <Component refDes="R1" part="10k" layerRef="top_copper">
        <Location x="1.0" y="2.0"/>
        <Xform rotation="90"/>
        <Pin number="1" name="A" net="GND"><Location x="1.0" y="1.0"/></Pin>
        <Pin number="2" name="B" net="VCC"><Location x="3.0" y="1.0"/></Pin>
      </Component>
    </Step>
      </CadData></Content>
    </IPC-2581>"#;
        let parsed = parse(xml).unwrap();
        assert_eq!(parsed.board.components.len(), 1);
        let component = &parsed.board.components[0];
        assert_eq!(component.reference, "R1");
        assert_eq!(component.value, "10k");
        assert_eq!(component.side, LayerSide::Top);
        assert_eq!(component.position.x.get(), 1_000_000);
        assert_eq!(component.position.y.get(), 2_000_000);
        assert_eq!(component.rotation.get(), 90.0);
        assert_eq!(component.pins.len(), 2);
        assert_eq!(component.pins[0].net.as_deref(), Some("GND"));
        assert_eq!(component.pins[1].position.x.get(), 3_000_000);
    }

    #[test]
    fn components_round_trip_through_the_writer() {
        use etcharion_model::{Board, Component, ComponentPin};

        let mut layer = Layer::new("top_copper", LayerKind::Copper, LayerSide::Top);
        layer.apertures.insert(
            10,
            Aperture {
                code: 10,
                shape: ApertureShape::Circle {
                    diameter: Nm::new(1_000_000),
                },
            },
        );
        layer.add_object(
            ObjectKind::Flash,
            10,
            Nm::ZERO,
            &[Point::new(Nm::new(0), Nm::new(0))],
            &[],
        );
        let mut board = Board::new();
        board.push(layer);
        let mut component = Component::new(
            "R1",
            "10k",
            "R0402",
            LayerSide::Top,
            Point::new(Nm::new(1_000_000), Nm::new(2_000_000)),
            Deg::new(90.0),
        );
        let mut pin = ComponentPin::new("1", Point::new(Nm::new(1_000_000), Nm::new(1_000_000)));
        pin.net = Some("GND".to_owned());
        component.pins.push(pin);
        board.components.push(component);

        let text = to_string(&board);
        let dictionary = text.find("<DictionaryStandard").unwrap();
        let dictionary_end = text.find("</DictionaryStandard>").unwrap();
        assert!(
            !text[dictionary..dictionary_end].contains("<Component"),
            "components are not standard-primitive dictionary entries"
        );
        let parsed = parse(&text).unwrap();
        assert_eq!(parsed.board.components.len(), 1);
        let component = &parsed.board.components[0];
        assert_eq!(component.reference, "R1");
        assert_eq!(component.value, "10k");
        assert_eq!(component.footprint, "R0402");
        assert_eq!(component.rotation.get(), 90.0);
        assert_eq!(component.pins.len(), 1);
        assert_eq!(component.pins[0].net.as_deref(), Some("GND"));
    }

    #[test]
    fn an_arc_at_the_coordinate_limits_does_not_panic() {
        // A document may put the ends and the centre at opposite `i64` limits;
        // the sampler's subtraction overflowed a debug build.
        let text = r#"<?xml version="1.0" encoding="UTF-8"?>
<IPC-2581 revision="C">
  <Content>
    <CadHeader units="MILLIMETER"/>
    <Layer name="top_copper" layerFunction="CONDUCTOR" side="TOP"/>
    <Step name="board">
      <LayerFeature layerRef="top_copper">
        <Arc startX="1e300" startY="0" endX="0" endY="1e300" centerX="-1e300" centerY="0"/>
      </LayerFeature>
    </Step>
  </Content>
</IPC-2581>"#;
        let parsed = parse(text).expect("parsed");
        assert_eq!(parsed.stats.traces, 1);
        assert!(parsed.board.layers[0].objects[0].len > 1);
    }

    #[test]
    fn an_attribute_key_ignores_a_namespace_prefix() {
        assert!(key_is("units", "units"));
        assert!(key_is("ipc:units", "units"));
        assert!(key_is("a:b:units", "units"));
        assert!(!key_is("ipc:unit", "units"));
        assert!(!key_is("unitsx", "units"));
    }
}

#[test]
fn a_self_closing_cad_header_sets_the_document_units() {
    let text = r#"<?xml version="1.0" encoding="UTF-8"?>
<IPC-2581 revision="C" xmlns="http://webstds.ipc.org/2581">
  <Content>
<CadHeader units="INCH"/>
<CadData>
  <Layer name="top" layerFunction="CONDUCTOR" side="TOP"/>
  <Step name="board">
    <LayerFeature layerRef="top">
      <Line startX="0" startY="0" endX="1" endY="0"></Line>
    </LayerFeature>
  </Step>
</CadData>
  </Content>
</IPC-2581>"#;
    let parsed = parse(text).unwrap();
    let end = parsed.board.layers[0].object_points(&parsed.board.layers[0].objects[0])[1];
    assert_eq!(end, Point::new(Nm::new(25_400_000), Nm::ZERO));
}

#[test]
fn a_step_profile_becomes_the_board_outline() {
    let text = r#"<?xml version="1.0" encoding="UTF-8"?>
<IPC-2581 revision="C" xmlns="http://webstds.ipc.org/2581">
  <Content>
<CadHeader units="MILLIMETER"/>
<CadData>
  <Step name="board">
    <Profile>
      <Polygon>
        <PolyBegin x="0" y="0"/>
        <PolyStepSegment x="0" y="10"/>
        <PolyStepSegment x="20" y="10"/>
        <PolyStepSegment x="20" y="0"/>
      </Polygon>
    </Profile>
  </Step>
</CadData>
  </Content>
</IPC-2581>"#;
    let parsed = parse(text).unwrap();
    let outline = parsed
        .board
        .layers
        .iter()
        .find(|layer| layer.kind() == LayerKind::Outline)
        .expect("the step profile is an outline layer");
    assert_eq!(outline.name, "Profile");
    assert_eq!(outline.objects.len(), 1);
    assert_eq!(outline.objects[0].kind, ObjectKind::Region);
    let border = parsed.board.outline_bounds().expect("a border");
    assert_eq!(border.width().get(), 20_000_000);
    assert_eq!(border.height().get(), 10_000_000);
}

#[test]
fn a_full_mode_dielectric_is_not_copper() {
    let text = r#"<?xml version="1.0" encoding="UTF-8"?>
<IPC-2581 revision="C" xmlns="http://webstds.ipc.org/2581">
  <Content>
<CadHeader units="MILLIMETER"/>
<CadData>
  <Layer name="Dielectric 1" layerFunction="CONDUCTOR" side="NONE"/>
  <Layer name="Dielectric 2" layerFunction="DIELCORE" side="NONE"/>
  <Step name="board">
    <LayerFeature layerRef="Dielectric 1">
      <Polygon>
        <PolyBegin x="0" y="0"/>
        <PolyStepSegment x="1" y="0"/>
        <PolyStepSegment x="1" y="1"/>
      </Polygon>
    </LayerFeature>
    <LayerFeature layerRef="Dielectric 2">
      <Polygon>
        <PolyBegin x="0" y="0"/>
        <PolyStepSegment x="1" y="0"/>
        <PolyStepSegment x="1" y="1"/>
      </Polygon>
    </LayerFeature>
  </Step>
</CadData>
  </Content>
</IPC-2581>"#;
    let parsed = parse(text).unwrap();
    for layer in &parsed.board.layers {
        assert_eq!(layer.kind(), LayerKind::Other, "{}", layer.name);
    }
}
