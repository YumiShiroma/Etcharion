use super::*;
use etcharion_model::{
    Aperture, ApertureShape, Layer, LayerKind, LayerSide, Nm, ObjectKind, OriginKind, Point,
};

const GERBER: &str = "%FSLAX46Y46*%
%MOMM*%
%ADD10C,1.0*%
D10*
X10000000Y10000000D03*
M02*
";

fn sample() -> Vec<SourceFile> {
    vec![SourceFile {
        member: "gerbers/top-F_Cu.gtl".to_owned(),
        name: "top-F_Cu.gtl".to_owned(),
        kind: LayerKind::Copper,
        side: LayerSide::Top,
        bytes: GERBER.as_bytes().to_vec(),
    }]
}

#[test]
fn a_stored_panel_loads_as_it_was_built() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("stored-panel.etchio");
    let sources = sample();
    let board = parse_sources(&sources);
    let spec = etcharion_ops::PanelSpec::default();
    let (panel, summary) = etcharion_ops::panelize(&board, &spec).unwrap();
    let metrics = etcharion_ops::measure_panel(&board, &spec).ok();
    assert!(panel.layers.iter().any(|layer| layer.name == "V-Cut"));

    write_board_with_documents(
        &path,
        "panel",
        &sources,
        &board,
        Extras {
            panel: Some(&spec),
            film: None,
        },
        Some(PanelWrite {
            board: &panel,
            summary,
            metrics,
        }),
        None,
    )
    .unwrap();

    let project = read(&path).unwrap();
    let stored = project.panel.expect("the stored panel");
    assert_eq!(stored.summary, summary);
    assert_eq!(stored.metrics, metrics);
    assert_eq!(stored.board.layers.len(), panel.layers.len());
    assert!(
        stored
            .board
            .layers
            .iter()
            .any(|layer| layer.name == "V-Cut"),
        "the stored panel is the built array"
    );
    // The source board stays the source: the array did not replace it.
    assert!(
        project
            .board
            .layers
            .iter()
            .all(|layer| layer.name != "V-Cut"),
        "the panel leaked into the source board"
    );
}

#[test]
fn a_stencil_document_round_trips_beside_the_board() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("stencil.etchio");
    let sources = sample();
    let board = parse_sources(&sources);
    let mut stencil = board.clone();
    stencil.origins.set(
        OriginKind::Space,
        Some(Point::new(Nm::new(1_000_000), Nm::new(2_000_000))),
    );
    let mut paste = Layer::new("Stencil.Paste", LayerKind::Paste, LayerSide::Top);
    paste.apertures.insert(
        10,
        Aperture {
            code: 10,
            shape: ApertureShape::Circle {
                diameter: Nm::new(1_000_000),
            },
        },
    );
    paste.add_object(
        ObjectKind::Flash,
        10,
        Nm::ZERO,
        &[Point::new(Nm::new(5_000_000), Nm::new(6_000_000))],
        &[],
    );
    stencil.push(paste);
    stencil.library.insert(etcharion_model::LibraryItem::new(
        "stencil-opening",
        etcharion_model::LibraryKind::Aperture,
        "Opening",
        serde_json::Value::Null,
    ));

    write_board_with_stencil(
        &path,
        "stencil",
        &sources,
        &board,
        Extras::default(),
        Some(&stencil),
    )
    .unwrap();
    let project = read(&path).unwrap();
    let restored = project.stencil.expect("the stencil document");
    assert_eq!(restored.layers.len(), stencil.layers.len());
    assert!(
        restored
            .layers
            .iter()
            .any(|layer| layer.name == "Stencil.Paste"),
        "the stencil paste layer is missing"
    );
    assert_eq!(
        restored.origins.space(),
        Point::new(Nm::new(1_000_000), Nm::new(2_000_000))
    );
    assert!(
        restored
            .library
            .items
            .iter()
            .any(|item| item.id == "stencil-opening"),
        "the stencil library is missing"
    );
    // The source board is what it was: the stencil is a document of its own.
    assert_eq!(project.board.layers.len(), board.layers.len());
    assert!(
        project
            .board
            .layers
            .iter()
            .all(|layer| layer.name != "Stencil.Paste")
    );
}
