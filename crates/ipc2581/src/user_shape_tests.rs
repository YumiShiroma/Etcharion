//! Tests for user primitives, inline features and pin reference links.

use crate::*;

fn document(body: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<IPC-2581 revision="C" xmlns="http://webstds.ipc.org/2581">
  <Content>
    <CadHeader units="MILLIMETER"/>
    <CadData>
{body}
    </CadData>
  </Content>
</IPC-2581>"#
    )
}

const LAYERS: &str = r#"
      <Layer name="top" layerFunction="CONDUCTOR" side="TOP"/>
      <Layer name="bottom" layerFunction="CONDUCTOR" side="BOTTOM"/>
"#;

#[test]
fn a_user_circle_pad_is_read_as_a_filled_or_hollow_shape() {
    let body = format!(
        r#"{LAYERS}
      <Step name="board">
        <DictionaryUser units="MILLIMETER">
          <EntryUser id="UCIRCLE_H">
            <UserSpecial>
              <Circle diameter="0.60">
                <LineDesc lineWidth="0.10" lineEnd="ROUND"/>
                <FillDesc fillProperty="HOLLOW"/>
              </Circle>
            </UserSpecial>
          </EntryUser>
          <EntryUser id="UCIRCLE_F">
            <UserSpecial>
              <Circle diameter="0.80">
                <FillDesc fillProperty="FILL"/>
              </Circle>
            </UserSpecial>
          </EntryUser>
        </DictionaryUser>
        <LayerFeature layerRef="top">
          <Set net="GND">
            <Pad>
              <Location x="1" y="2"/>
              <UserPrimitiveRef id="UCIRCLE_H"/>
            </Pad>
            <Pad>
              <Location x="3" y="2"/>
              <UserPrimitiveRef id="UCIRCLE_F"/>
            </Pad>
          </Set>
        </LayerFeature>
      </Step>"#
    );
    let parsed = parse(&document(&body)).expect("the document reads");
    assert_eq!(parsed.stats.pads, 2);
    let layer = &parsed.board.layers[0];
    assert_eq!(layer.objects.len(), 2);
    let hollow = &layer.apertures[&layer.objects[0].aperture].shape;
    let ApertureShape::Macro { shapes } = hollow else {
        panic!("a hollow circle should be a ring macro, got {hollow:?}");
    };
    assert_eq!(shapes.len(), 64);
    assert!(
        shapes
            .iter()
            .all(|shape| matches!(shape, etcharion_model::MacroShape::Polygon { points } if points.len() == 4))
    );
    let points = match &shapes[0] {
        etcharion_model::MacroShape::Polygon { points } => points,
        _ => unreachable!(),
    };
    assert_eq!(points[0].x, Nm::new(350_000));
    assert_eq!(points[3].x, Nm::new(250_000));
    let filled = &layer.apertures[&layer.objects[1].aperture].shape;
    assert_eq!(
        filled,
        &ApertureShape::Circle {
            diameter: Nm::new(800_000)
        }
    );
}

#[test]
fn a_user_shape_does_not_overwrite_a_standard_primitive() {
    let body = format!(
        r#"{LAYERS}
      <Step name="board">
        <DictionaryStandard units="MILLIMETER">
          <EntryStandard id="c1"><Circle diameter="1.0"/></EntryStandard>
        </DictionaryStandard>
        <DictionaryUser units="MILLIMETER">
          <EntryUser id="u1">
            <UserSpecial><Circle diameter="4.0"/></UserSpecial>
          </EntryUser>
        </DictionaryUser>
        <LayerFeature layerRef="top">
          <Pad>
            <Location x="1" y="1"/>
            <StandardPrimitiveRef id="c1"/>
          </Pad>
        </LayerFeature>
      </Step>"#
    );
    let parsed = parse(&document(&body)).expect("the document reads");
    let layer = &parsed.board.layers[0];
    assert_eq!(
        layer.apertures[&layer.objects[0].aperture].shape,
        ApertureShape::Circle {
            diameter: Nm::new(1_000_000)
        }
    );
}

#[test]
fn an_inline_features_rect_is_a_flash_at_its_location() {
    let body = format!(
        r#"{LAYERS}
      <Step name="board">
        <LayerFeature layerRef="top">
          <Features>
            <Location x="2" y="3"/>
            <RectCenter width="1.0" height="0.5"/>
          </Features>
          <Pad>
            <Location x="5" y="6"/>
            <RectRound width="2.0" height="1.0" radius="0.25"/>
          </Pad>
        </LayerFeature>
      </Step>"#
    );
    let parsed = parse(&document(&body)).expect("the document reads");
    assert_eq!(parsed.stats.pads, 2);
    let layer = &parsed.board.layers[0];
    let point = layer.object_points(&layer.objects[0]);
    assert_eq!(point, &[Point::new(Nm::new(2_000_000), Nm::new(3_000_000))]);
    assert_eq!(
        layer.apertures[&layer.objects[0].aperture].shape,
        ApertureShape::Rectangle {
            width: Nm::new(1_000_000),
            height: Nm::new(500_000),
            rotation: Deg::ZERO,
            corner: etcharion_model::CornerStyle::Square,
            mirror: etcharion_model::Mirror::None,
            corner_size: Nm::ZERO,
        }
    );
    assert_eq!(
        layer.apertures[&layer.objects[1].aperture].shape,
        ApertureShape::RoundedRectangle {
            width: Nm::new(2_000_000),
            height: Nm::new(1_000_000),
            radius: Nm::new(250_000),
            rotation: Deg::ZERO,
        }
    );
}

#[test]
fn a_user_polygon_reference_is_an_outline_flash() {
    let body = format!(
        r#"{LAYERS}
      <Step name="board">
        <DictionaryUser units="MILLIMETER">
          <EntryUser id="UPOLY_1">
            <UserSpecial>
              <Contour><Polygon>
                <PolyBegin x="0" y="0"/>
                <PolyStepSegment x="1" y="0"/>
                <PolyStepSegment x="0" y="1"/>
              </Polygon></Contour>
              <Contour><Polygon>
                <PolyBegin x="0" y="0"/>
                <PolyStepSegment x="1" y="0"/>
                <PolyStepSegment x="0" y="1"/>
              </Polygon></Contour>
            </UserSpecial>
          </EntryUser>
        </DictionaryUser>
        <LayerFeature layerRef="top">
          <Features>
            <Location x="5" y="6"/>
            <UserPrimitiveRef id="UPOLY_1"/>
          </Features>
        </LayerFeature>
      </Step>"#
    );
    let parsed = parse(&document(&body)).expect("the document reads");
    assert_eq!(parsed.stats.pads, 1);
    let layer = &parsed.board.layers[0];
    assert_eq!(
        layer.object_points(&layer.objects[0]),
        &[Point::new(Nm::new(5_000_000), Nm::new(6_000_000))]
    );
    match &layer.apertures[&layer.objects[0].aperture].shape {
        ApertureShape::Outline { points } => assert_eq!(points.len(), 3),
        other => panic!("expected an outline, got {other:?}"),
    }
}

#[test]
fn pin_refs_attach_one_pin_per_component_pin_with_net_and_position() {
    let body = format!(
        r#"{LAYERS}
      <Step name="board">
        <DictionaryStandard units="MILLIMETER">
          <EntryStandard id="c1"><Circle diameter="1.0"/></EntryStandard>
        </DictionaryStandard>
        <Component refDes="U1" part="IC" layerRef="top">
          <Location x="0" y="0"/>
        </Component>
        <LayerFeature layerRef="top">
          <Set net="GND">
            <Pad>
              <Location x="1" y="1"/>
              <StandardPrimitiveRef id="c1"/>
              <PinRef componentRef="U1" pin="1"/>
            </Pad>
          </Set>
          <Set net="VCC">
            <Pad>
              <Location x="2" y="2"/>
              <StandardPrimitiveRef id="c1"/>
              <PinRef componentRef="U1" pin="2"/>
            </Pad>
          </Set>
        </LayerFeature>
        <LayerFeature layerRef="bottom">
          <Set net="GND">
            <Pad>
              <Location x="1" y="1"/>
              <StandardPrimitiveRef id="c1"/>
              <PinRef componentRef="U1" pin="1"/>
            </Pad>
          </Set>
        </LayerFeature>
      </Step>"#
    );
    let parsed = parse(&document(&body)).expect("the document reads");
    assert_eq!(parsed.stats.components, 1);
    assert_eq!(parsed.stats.component_pins, 2);
    let component = &parsed.board.components[0];
    assert_eq!(component.pins.len(), 2);
    assert_eq!(component.pins[0].number, "1");
    assert_eq!(component.pins[0].net.as_deref(), Some("GND"));
    assert_eq!(
        component.pins[0].position,
        Point::new(Nm::new(1_000_000), Nm::new(1_000_000))
    );
    assert_eq!(component.pins[1].number, "2");
    assert_eq!(component.pins[1].net.as_deref(), Some("VCC"));
}
