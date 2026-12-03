//! One arc, two formats, one set of samples.
//!
//! The Gerber parser used its own step rule while IPC-2581 and ODB++ called the
//! model sampler, so the same quarter circle had a different vertex count and
//! different points depending on which file it came from.

#![allow(clippy::unwrap_used, clippy::expect_used)]

const GERBER: &str = "\
%FSLAX46Y46*%
%MOMM*%
%ADD10C,0.200000*%
D10*
X1000000Y0D02*
G75*
G03*
X0Y1000000I-1000000J0D01*
M02*
";

const IPC2581: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<IPC-2581 revision="C" xmlns="http://webstds.ipc.org/2581">
  <Content>
<CadHeader units="MILLIMETER"/>
<CadData>
  <Layer name="top_copper" layerFunction="CONDUCTOR" side="TOP"/>
  <Step name="board">
    <LayerFeature layerRef="top_copper">
      <Arc startX="1" startY="0" endX="0" endY="1" centerX="0" centerY="0" clockwise="false">
        <LineDesc lineEnd="ROUND" lineWidth="0.2"/>
      </Arc>
    </LayerFeature>
  </Step>
</CadData>
  </Content>
</IPC-2581>"#;

#[test]
fn a_quarter_arc_is_the_same_vertices_in_gerber_and_ipc2581() {
    let gerber = etcharion_gerber::parse("arc.gbr", GERBER.as_bytes()).expect("gerber parses");
    let gerber_points = gerber.layer.object_points(&gerber.layer.objects[0]);

    let ipc = etcharion_ipc2581::parse(IPC2581).expect("ipc-2581 parses");
    let layer = &ipc.board.layers[0];
    let arc = layer
        .objects
        .iter()
        .find(|object| object.kind == etcharion_model::ObjectKind::Arc)
        .expect("the arc is read");
    let ipc_points = layer.object_points(arc);

    assert_eq!(gerber_points, ipc_points);
    assert_eq!(gerber_points.first().copied(), ipc_points.first().copied());
    assert_eq!(gerber_points.last().copied(), ipc_points.last().copied());
}
