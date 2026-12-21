use super::*;
use etcharion_model::{Aperture, LayerKind, LayerSide};

fn board() -> Board {
    let mut layer = Layer::new("F.CU", LayerKind::Copper, LayerSide::Top);
    layer.apertures.insert(
        10,
        Aperture {
            code: 10,
            shape: ApertureShape::Circle {
                diameter: Nm::new(1_000_000),
            },
        },
    );
    let mut board = Board::new();
    board.push(layer);
    board
}

#[test]
fn apertures_are_collected_and_applied() {
    let mut board = board();
    assert_eq!(collect_apertures(&mut board), 1);

    let item = board.library.items[0].id.clone();
    let code = apply_aperture(&mut board, 0, &item).unwrap();
    assert_eq!(board.layers[0].apertures.len(), 2);
    assert!(board.layers[0].apertures.contains_key(&code));
}

#[test]
fn every_shape_survives_the_library_payload() {
    use crate::aperture_json::{aperture_payload, shape_from_payload};
    use etcharion_model::{CornerStyle, Deg, HomePlateVariant, MacroShape, Mirror};
    let shapes = [
        ApertureShape::Circle {
            diameter: Nm::new(1_000_000),
        },
        ApertureShape::Rectangle {
            width: Nm::new(2_000_000),
            height: Nm::new(900_000),
            rotation: Deg::new(30.0),
            corner: CornerStyle::Round,
            mirror: Mirror::X,
            corner_size: Nm::new(250_000),
        },
        ApertureShape::RoundedRectangle {
            width: Nm::new(1_500_000),
            height: Nm::new(800_000),
            radius: Nm::new(200_000),
            rotation: Deg::new(-15.0),
        },
        ApertureShape::Obround {
            width: Nm::new(1_500_000),
            height: Nm::new(700_000),
            rotation: Deg::new(90.0),
        },
        ApertureShape::Polygon {
            diameter: Nm::new(1_200_000),
            vertices: 8,
            rotation: Deg::new(22.5),
        },
        ApertureShape::Outline {
            points: vec![
                Point::new(Nm::ZERO, Nm::ZERO),
                Point::new(Nm::new(1_000_000), Nm::ZERO),
                Point::new(Nm::new(500_000), Nm::new(800_000)),
            ],
        },
        ApertureShape::Macro {
            shapes: vec![
                MacroShape::Circle {
                    centre: Point::new(Nm::ZERO, Nm::ZERO),
                    diameter: Nm::new(600_000),
                },
                MacroShape::Rectangle {
                    centre: Point::new(Nm::new(900_000), Nm::ZERO),
                    width: Nm::new(400_000),
                    height: Nm::new(200_000),
                    rotation: Deg::new(45.0),
                },
            ],
        },
        ApertureShape::Donut {
            width: Nm::new(1_300_000),
            height: Nm::new(1_300_000),
            thickness: Nm::new(300_000),
            rotation: Deg::ZERO,
        },
        ApertureShape::Thermal {
            outer: Nm::new(1_400_000),
            inner: Nm::new(700_000),
            spokes: 4,
            spoke_angle: Deg::new(45.0),
            gap: Nm::new(200_000),
            rotation: Deg::ZERO,
        },
        ApertureShape::DPack {
            width: Nm::new(1_000_000),
            height: Nm::new(1_000_000),
            gap_x: Nm::new(150_000),
            gap_y: Nm::new(150_000),
            columns: 3,
            rows: 2,
            corner: Nm::ZERO,
            rotation: Deg::ZERO,
        },
        ApertureShape::HomePlate {
            width: Nm::new(1_200_000),
            height: Nm::new(900_000),
            cut: Nm::new(300_000),
            corner_radius: Nm::ZERO,
            rotation: Deg::ZERO,
            variant: HomePlateVariant::Radius,
        },
    ];
    for shape in shapes {
        let payload = aperture_payload(&shape);
        assert_eq!(
            shape_from_payload(&payload),
            Some(shape.clone()),
            "{shape:?} did not survive its payload"
        );
        // The name and the parameters stay for the inspector's table.
        assert!(payload.get("shape").and_then(Value::as_str).is_some());
    }
}

#[test]
fn the_first_payload_format_still_reads() {
    use crate::aperture_json::shape_from_payload;
    let circle = json!({"shape": "circle", "parameters": [600_000]});
    assert_eq!(
        shape_from_payload(&circle),
        Some(ApertureShape::Circle {
            diameter: Nm::new(600_000)
        })
    );
    let outline = json!({
        "shape": "outline",
        "parameters": [0, 0, 1_000_000, 0, 500_000, 800_000],
    });
    assert!(matches!(
        shape_from_payload(&outline),
        Some(ApertureShape::Outline { points }) if points.len() == 3
    ));
}

#[test]
fn an_import_says_what_it_added_and_what_it_replaced() {
    let mut board = board();
    collect_apertures(&mut board);
    let mut history = History::new(4);
    let before = count_aperture_items(&board);
    let item = board.library.items[0].clone();
    let report = import_library_report(&mut board, &mut history, vec![item.clone()]);
    assert_eq!(
        report,
        ImportReport {
            added: 0,
            replaced: 1
        }
    );
    assert_eq!(count_aperture_items(&board), before);

    let fresh = LibraryItem::new(
        "aperture/custom/one",
        LibraryKind::Aperture,
        "One",
        json!({"shape": "circle", "parameters": [1_000_000]}),
    );
    let report = import_library_report(&mut board, &mut history, vec![fresh]);
    assert_eq!(
        report,
        ImportReport {
            added: 1,
            replaced: 0
        }
    );
    assert_eq!(count_aperture_items(&board), before + 1);
}

#[test]
fn a_deleted_item_comes_back_with_undo() {
    let mut board = board();
    let mut history = History::new(4);
    collect_apertures(&mut board);
    let id = board.library.items[0].id.clone();
    assert!(delete_library_item(&mut board, &mut history, &id));
    assert!(board.library.get(&id).is_none());
    history.undo(&mut board).unwrap();
    assert!(board.library.get(&id).is_some());
    assert!(!delete_library_item(&mut board, &mut history, "nope"));
}

fn count_aperture_items(board: &Board) -> usize {
    board
        .library
        .items
        .iter()
        .filter(|item| item.kind == LibraryKind::Aperture)
        .count()
}

#[test]
fn an_archive_round_trips_through_its_json_member() {
    let mut board = board();
    collect_apertures(&mut board);
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("apertures.zip");
    let path_text = path.to_string_lossy().to_string();
    assert_eq!(export_apertures_zip(&board, &path_text).unwrap(), 1);

    let mut other = Board::new();
    other.push(Layer::new("B.CU", LayerKind::Copper, LayerSide::Bottom));
    let mut history = History::new(4);
    let report = import_apertures_from(&mut other, &mut history, &path_text).unwrap();
    assert_eq!(report.added, 1);
    let item = &other.library.items[0];
    assert_eq!(
        aperture_shape_of(item),
        Some(ApertureShape::Circle {
            diameter: Nm::new(1_000_000)
        })
    );
}

#[test]
fn a_foreign_library_file_is_refused() {
    let error = parse_aperture_items(r#"{"format":"kicad","version":1,"items":[]}"#).unwrap_err();
    assert!(error.0.contains("marker"), "{}", error.0);
    let error = parse_aperture_items(r#"{"format":"etcharion-library","version":9,"items":[]}"#)
        .unwrap_err();
    assert!(error.0.contains("version 9"), "{}", error.0);
}

#[test]
fn a_repeated_id_is_refused() {
    let item = json!({
        "id": "aperture/custom/one",
        "kind": "aperture",
        "name": "One",
        "version": 1,
        "tags": [],
        "payload": {"shape": "circle", "parameters": [1_000_000]},
    });
    let document = json!({
        "format": "etcharion-library",
        "version": 1,
        "items": [item, item],
    });
    let error = parse_aperture_items(&document.to_string()).unwrap_err();
    assert!(error.0.contains("twice"), "{}", error.0);
}

#[test]
fn a_negative_aperture_size_is_refused_with_its_key() {
    let item = json!({
        "id": "aperture/custom/bad",
        "kind": "aperture",
        "name": "Bad",
        "version": 1,
        "tags": [],
        "payload": {"shape": "circle", "parameters": [-1_000_000]},
    });
    let document = json!({
        "format": "etcharion-library",
        "version": 1,
        "items": [item],
    });
    let error = parse_aperture_items(&document.to_string()).unwrap_err();
    assert!(error.0.contains("diameter"), "{}", error.0);
    assert!(error.0.contains("-1000000"), "{}", error.0);
}

#[test]
fn the_bare_list_written_before_the_marker_still_reads() {
    let items = json!([{
        "id": "aperture/custom/one",
        "kind": "aperture",
        "name": "One",
        "version": 1,
        "tags": [],
        "payload": {"shape": "circle", "parameters": [1_000_000]},
    }]);
    let items = parse_aperture_items(&items.to_string()).unwrap();
    assert_eq!(items.len(), 1);
}

#[test]
fn a_missing_item_is_an_error() {
    let mut board = board();
    assert!(matches!(
        apply_aperture(&mut board, 0, "nope"),
        Err(LibraryError::Missing(_))
    ));
}

#[test]
fn a_footprint_places_its_pads() {
    let mut board = board();
    let pads = [
        FootprintPad {
            x_nm: -500_000,
            y_nm: 0,
            diameter_nm: 600_000,
        },
        FootprintPad {
            x_nm: 500_000,
            y_nm: 0,
            diameter_nm: 600_000,
        },
    ];
    let id = add_footprint(&mut board.library, "0603", &pads);
    let placed = place_footprint(
        &mut board,
        0,
        &id,
        Point::new(Nm::new(2_000_000), Nm::new(3_000_000)),
    )
    .unwrap();

    assert_eq!(placed, 2);
    assert_eq!(board.layers[0].objects.len(), 2);
    let first = board.layers[0].object_points(&board.layers[0].objects[0])[0];
    assert_eq!(first, Point::new(Nm::new(1_500_000), Nm::new(3_000_000)));
    let item = board.library.get(&id).unwrap();
    assert_eq!(footprint_pins_of(item), Some(Vec::new()));
    assert_eq!(footprint_symbol_of(item), None);
}

#[test]
fn a_footprint_carries_pins_and_a_symbol_and_places_its_component() {
    let mut board = board();
    let pads = [
        FootprintPad {
            x_nm: -500_000,
            y_nm: 0,
            diameter_nm: 600_000,
        },
        FootprintPad {
            x_nm: 500_000,
            y_nm: 0,
            diameter_nm: 600_000,
        },
    ];
    let pins = [
        FootprintPin {
            number: "1".to_owned(),
            name: "IN".to_owned(),
            pad: 0,
        },
        FootprintPin {
            number: "2".to_owned(),
            name: "OUT".to_owned(),
            pad: 1,
        },
    ];
    let symbol = add_symbol(&mut board.library, "Op-amp", &[]);
    let id = add_footprint_with(&mut board.library, "Op-amp", &pads, &pins, Some(&symbol));
    let item = board.library.get(&id).unwrap();
    assert_eq!(footprint_pins_of(item), Some(pins.to_vec()));
    assert_eq!(footprint_symbol_of(item), Some(symbol.clone()));

    let placement = place_footprint_part(
        &mut board,
        0,
        &id,
        Point::new(Nm::new(2_000_000), Nm::new(3_000_000)),
        "U1",
    )
    .unwrap();
    assert_eq!(placement.pads, 2);
    assert_eq!(placement.component, Some(0));
    assert_eq!(board.layers[0].objects.len(), 2);
    let component = &board.components[0];
    assert_eq!(component.reference, "U1");
    assert_eq!(component.footprint, "Op-amp");
    assert_eq!(component.pins.len(), 2);
    assert_eq!(component.pins[0].number, "1");
    assert_eq!(
        component.pins[0].position,
        Point::new(Nm::new(1_500_000), Nm::new(3_000_000))
    );
}

#[test]
fn a_footprint_pin_naming_a_missing_pad_is_refused_before_writing() {
    let mut board = board();
    let pads = [FootprintPad {
        x_nm: 0,
        y_nm: 0,
        diameter_nm: 600_000,
    }];
    let pins = [FootprintPin {
        number: "1".to_owned(),
        name: String::new(),
        pad: 1,
    }];
    let id = add_footprint_with(&mut board.library, "Broken", &pads, &pins, None);
    assert!(place_footprint_part(&mut board, 0, &id, Point::ORIGIN, "U1").is_err());
    assert!(board.layers[0].objects.is_empty());
    assert!(board.components.is_empty());
}

#[test]
fn a_custom_aperture_round_trips_into_a_layer() {
    let mut library = etcharion_model::Library::default();
    let shape = ApertureShape::RoundedRectangle {
        width: Nm::new(1_600_000),
        height: Nm::new(900_000),
        radius: Nm::new(150_000),
        rotation: etcharion_model::Deg::ZERO,
    };
    let id = add_aperture(&mut library, "SOIC pad", &shape);

    let mut board = board();
    board.library = library;
    let code = apply_aperture(&mut board, 0, &id).unwrap();
    assert_eq!(board.layers[0].apertures[&code].shape, shape);
}

#[test]
fn a_stencil_and_a_symbol_can_be_authored() {
    let mut library = Library::default();
    let stencil = add_stencil(&mut library, "Fine pitch 0.12", 120_000, 50_000);
    let symbol = add_symbol(
        &mut library,
        "Op-amp",
        &[
            ("1".to_owned(), "OUT".to_owned()),
            ("2".to_owned(), "IN-".to_owned()),
        ],
    );
    assert_eq!(library.by_kind(LibraryKind::Stencil).len(), 1);
    assert_eq!(library.by_kind(LibraryKind::Symbol).len(), 1);
    let stencil_item = library.get(&stencil).unwrap();
    assert_eq!(stencil_item.payload["thickness_nm"], 120_000);
    assert_eq!(
        library.get(&symbol).unwrap().payload["pins"][1]["name"],
        "IN-"
    );
    assert_eq!(
        symbol_pins_of(library.get(&symbol).unwrap()),
        Some(vec![
            ("1".to_owned(), "OUT".to_owned()),
            ("2".to_owned(), "IN-".to_owned())
        ])
    );
}

#[test]
fn importing_a_library_is_one_undo_step() {
    let mut board = board();
    let mut history = History::new(10);
    let items = vec![
        LibraryItem::new("aperture/a", LibraryKind::Aperture, "A", json!({})),
        LibraryItem::new("part/b", LibraryKind::Part, "B", json!({})),
    ];
    assert_eq!(import_library(&mut board, &mut history, items), 2);
    assert_eq!(board.library.len(), 2);
    assert_eq!(history.depth(), 1);
    history.undo(&mut board);
    assert_eq!(board.library.len(), 0);
    history.redo(&mut board);
    assert_eq!(board.library.len(), 2);
}
