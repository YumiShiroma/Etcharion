//! Which layer is a picture of the drills and which one is the drill data.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use etcharion_ipc2581::parse;
use etcharion_model::LayerKind;

const DRILL_DRAWING_AND_GUIDE: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<IPC-2581 revision="C" xmlns="http://webstds.ipc.org/2581">
  <Content>
    <CadHeader units="MILLIMETER"/>
    <CadData>
      <Layer name="Drill Drawing" layerFunction="DOCUMENT" side="INTERNAL"/>
      <Layer name="Drill Guide" layerFunction="DRILL" side="INTERNAL"/>
      <Step name="board">
        <LayerFeature layerRef="Drill Drawing">
          <Line startX="0" startY="0" endX="5" endY="0"/>
        </LayerFeature>
        <LayerFeature layerRef="Drill Guide">
          <Hole x="1" y="1" diameter="0.4"/>
        </LayerFeature>
      </Step>
    </CadData>
  </Content>
</IPC-2581>"#;

#[test]
fn a_drill_drawing_is_not_drill_data() {
    // The declared function is the file's own statement: a drawing of the drills
    // is `DOCUMENT`, the hole data is `DRILL`. Reading both by name put a
    // 6 630-object legend on the drill layer and counted it as holes.
    let parsed = parse(DRILL_DRAWING_AND_GUIDE).unwrap();
    let drills = parsed
        .board
        .layers
        .iter()
        .filter(|layer| layer.kind() == LayerKind::Drill)
        .map(|layer| layer.name.as_str())
        .collect::<Vec<_>>();
    assert_eq!(drills, ["Drill Guide"]);
}
