use super::*;
use etcharion_model::{Layer, NM_PER_MM, Nm, ObjectKind, Point};
use std::io::Write;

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
fn imported_layers_follow_the_default_render_order() {
    // The files arrive mask → bottom → silk, which is not the stack order;
    // the template puts silk over mask over the bottom copper.
    let sources = vec![
        SourceFile {
            member: "mask.gts".to_owned(),
            name: "board-F_Mask.gts".to_owned(),
            kind: LayerKind::SolderMask,
            side: LayerSide::Top,
            bytes: GERBER.as_bytes().to_vec(),
        },
        SourceFile {
            member: "bottom.gbl".to_owned(),
            name: "board-B_Cu.gbl".to_owned(),
            kind: LayerKind::Copper,
            side: LayerSide::Bottom,
            bytes: GERBER.as_bytes().to_vec(),
        },
        SourceFile {
            member: "silk.gto".to_owned(),
            name: "board-F_Silkscreen.gto".to_owned(),
            kind: LayerKind::Silkscreen,
            side: LayerSide::Top,
            bytes: GERBER.as_bytes().to_vec(),
        },
    ];
    let board = parse_sources(&sources);
    let ranks = board
        .layers
        .iter()
        .map(|layer| layer.ty.render_rank())
        .collect::<Vec<_>>();
    let mut sorted = ranks.clone();
    sorted.sort_unstable();
    assert_eq!(ranks, sorted, "the stack is not in template order");
    assert_eq!(
        board.layers[0].ty,
        etcharion_model::LayerType::SilkscreenTop
    );
}

#[test]
fn a_fallback_source_takes_its_file_function() {
    // The name says nothing: a damaged archive re-reads this source, and only
    // the X2 attribute knows it is the top mask.
    let gerber = "%TF.FileFunction,Soldermask,Top*%\n\
%FSLAX46Y46*%\n%MOMM*%\n%ADD10C,1.0*%\nD10*\n\
X10000000Y10000000D03*\nM02*\n";
    let sources = vec![SourceFile {
        member: "gerbers/board".to_owned(),
        name: "board".to_owned(),
        kind: LayerKind::Other,
        side: LayerSide::None,
        bytes: gerber.as_bytes().to_vec(),
    }];
    let board = parse_sources(&sources);
    assert_eq!(board.layers.len(), 1);
    assert_eq!(board.layers[0].kind(), LayerKind::SolderMask);
    assert_eq!(
        board.layers[0].ty,
        etcharion_model::LayerType::SoldermaskTop
    );
}

#[test]
fn a_written_archive_reads_back() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("roundtrip.etchio");

    let sources = sample();
    write_board(&path, "roundtrip", &sources, &parse_sources(&sources)).unwrap();
    let project = read(&path).unwrap();

    assert_eq!(project.title, "roundtrip");
    assert_eq!(project.board.layers.len(), 1);
    assert_eq!(project.board.object_count(), 1);
    assert_eq!(project.sources.len(), 1);
}

#[test]
fn a_written_project_is_an_encrypted_container_not_a_zip() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("secret.etchio");
    let sources = vec![SourceFile {
        member: "gerbers/SECRET-BOARD.gbr".to_owned(),
        name: "SECRET-BOARD.gbr".to_owned(),
        kind: LayerKind::Copper,
        side: LayerSide::Top,
        bytes: GERBER.as_bytes().to_vec(),
    }];
    write_board(&path, "SECRET-PROJECT", &sources, &parse_sources(&sources)).unwrap();
    let bytes = std::fs::read(&path).unwrap();
    assert_eq!(&bytes[..8], b"ETCHIO7\0");
    for marker in [
        b"SECRET-PROJECT".as_slice(),
        b"SECRET-BOARD",
        b"project.json",
        b"gerbers/",
        b"PK\x03\x04",
    ] {
        assert!(
            !bytes.windows(marker.len()).any(|window| window == marker),
            "the plaintext marker {marker:?} survived"
        );
    }
    assert_eq!(read(&path).unwrap().title, "SECRET-PROJECT");
}

#[test]
fn a_shared_copy_opens_with_its_password() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("shared.etchio");
    let sources = sample();
    let password = "correct horse battery staple";
    write_board_with_documents_shared(
        &path,
        "shared",
        &sources,
        &parse_sources(&sources),
        WriteDocuments::default(),
        password,
    )
    .unwrap();
    assert!(matches!(read(&path), Err(ProjectError::PasswordRequired)));
    assert!(matches!(
        read_with_password(&path, "wrong password"),
        Err(ProjectError::WrongPassword)
    ));
    let opened = read_with_password(&path, password).unwrap();
    assert_eq!(opened.title, "shared");
    let bytes = std::fs::read(&path).unwrap();
    assert!(
        !bytes
            .windows(password.len())
            .any(|window| window == password.as_bytes())
    );
}

#[test]
fn a_recovery_slot_opens_with_its_password_without_the_device_key() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("recovery.etchio");
    let sources = sample();
    let password = "correct horse battery staple";
    let recovery = container::RecoveryKey::from_password(password).unwrap();
    let board = parse_sources(&sources);
    crate::write::write_project_protected(
        &path,
        "recovery",
        &sources,
        Some(&board),
        WriteDocuments::default(),
        crate::write::ProjectProtection::Encrypted {
            password: None,
            recovery: Some(&recovery),
        },
    )
    .unwrap();
    assert_eq!(read(&path).unwrap().title, "recovery");
    let opened = read_with_password(&path, password).unwrap();
    assert_eq!(opened.title, "recovery");
    assert!(matches!(
        read_with_password(&path, "wrong password"),
        Err(ProjectError::WrongPassword)
    ));
}
#[test]
fn an_unprotected_copy_is_a_plain_v6_zip() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("plain.etchio");
    let sources = sample();
    let board = parse_sources(&sources);
    write_board_with_documents_unprotected(
        &path,
        "unprotected",
        &sources,
        &board,
        WriteDocuments::default(),
    )
    .unwrap();
    let bytes = std::fs::read(&path).unwrap();
    assert_eq!(&bytes[..4], b"PK\x03\x04");
    assert!(bytes.windows(12).any(|window| window == b"project.json"));
    assert_eq!(read(&path).unwrap().title, "unprotected");
    assert_eq!(read(&path).unwrap().sources.len(), 1);
}

#[test]
fn a_tampered_encrypted_project_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("tampered.etchio");
    let sources = sample();
    write_board(&path, "tampered", &sources, &parse_sources(&sources)).unwrap();
    let mut bytes = std::fs::read(&path).unwrap();
    let middle = bytes.len() / 2;
    bytes[middle] ^= 0x80;
    std::fs::write(&path, bytes).unwrap();
    let error = read(&path).unwrap_err();
    assert!(matches!(error, ProjectError::Archive(_)), "{error}");
}

#[test]
fn the_stackup_round_trips() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("stackup.etchio");
    let sources = sample();
    let mut board = parse_sources(&sources);
    let mut stackup = etcharion_model::Stackup::default();
    stackup
        .layers
        .push(etcharion_model::StackupLayer::copper("top", 0, 70_000));
    stackup.layers[0].copper_weight_oz = Some(2.0);
    stackup
        .layers
        .push(etcharion_model::StackupLayer::dielectric(
            "core", 1_600_000, "FR-4",
        ));
    stackup.layers[1].dielectric_constant = Some(4.2);
    board.stackup = stackup.clone();

    write_board(&path, "stackup", &sources, &board).unwrap();
    let project = read(&path).unwrap();

    assert_eq!(
        project.board.stackup, stackup,
        "the stackup did not survive write → read"
    );
}

#[test]
fn a_net_voltage_survives_a_project_archive() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("voltages.etchio");
    let sources = sample();
    let mut board = parse_sources(&sources);
    board.set_net_voltage("VBUS", Some(240.0)).expect("set");
    board.set_net_voltage("GND", Some(0.5)).expect("set");

    write_board(&path, "voltages", &sources, &board).unwrap();
    let project = read(&path).unwrap();

    assert_eq!(project.board.net_voltage("VBUS"), Some(240.0));
    assert_eq!(project.board.net_voltage("GND"), Some(0.5));
    assert_eq!(project.board.net_voltages.len(), 2);
}

#[test]
fn an_invalid_net_voltage_in_the_manifest_is_refused() {
    let mut board = Board::new();
    let manifest = serde_json::json!({
        "board": { "net_voltages": { "VBUS": 0.0 } }
    });
    let error = apply_net_voltages(&mut board, &manifest).expect_err("zero volts");
    assert!(error.to_string().contains("VBUS"), "{error}");
    assert!(board.net_voltages.is_empty());
}

#[test]
fn a_missing_net_voltage_object_reads_as_empty() {
    let mut board = Board::new();
    apply_net_voltages(&mut board, &serde_json::json!({ "board": {} })).expect("default");
    assert!(board.net_voltages.is_empty());
}

#[test]
fn a_panel_spec_survives_a_project_archive() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("panel.etchio");
    let sources = sample();
    let mut board = parse_sources(&sources);
    let mut outline = Layer::new(
        "Edge",
        etcharion_model::LayerKind::Outline,
        etcharion_model::LayerSide::None,
    );
    outline.add_object(
        ObjectKind::Trace,
        0,
        Nm::new(100_000),
        &[
            Point::new(Nm::ZERO, Nm::ZERO),
            Point::new(Nm::new(20 * NM_PER_MM), Nm::ZERO),
            Point::new(Nm::new(20 * NM_PER_MM), Nm::new(10 * NM_PER_MM)),
            Point::new(Nm::ZERO, Nm::new(10 * NM_PER_MM)),
            Point::new(Nm::ZERO, Nm::ZERO),
        ],
        &[],
    );
    board.push(outline);
    let spec = etcharion_ops::PanelSpec {
        columns: 3,
        rows: 2,
        gap_mm: 2.5,
        tab_mm: 2.5,
        inner_rails: etcharion_ops::InnerRails::Cross,
        inner_rail_mm: 5.0,
        ..etcharion_ops::PanelSpec::default()
    };

    write_board_with_panel(&path, "panel", &sources, &board, Some(&spec)).unwrap();
    let project = read(&path).unwrap();
    assert_eq!(project.panel_spec, Some(spec));
    assert_eq!(
        project.panel_spec.clone().map(|spec| spec.tab_mm),
        Some(2.5),
        "the archive wrote the tab width back as a whole number"
    );
    assert_eq!(
        project.panel_spec.map(|spec| spec.inner_rails),
        Some(etcharion_ops::InnerRails::Cross),
        "the archive lost the inner rails"
    );
}

#[test]
fn a_panels_scribe_layer_survives_the_archive() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("scribe.etchio");
    let sources = sample();
    let board = parse_sources(&sources);
    let (panel, summary) =
        etcharion_ops::panelize(&board, &etcharion_ops::PanelSpec::default()).unwrap();
    assert_eq!(summary.seams, 6);

    write_board(&path, "scribe", &sources, &panel).unwrap();
    let project = read(&path).unwrap();
    let scribe = project
        .board
        .layers
        .iter()
        .find(|layer| layer.name == "V-Cut")
        .expect("the scribe layer");
    assert_eq!(scribe.kind(), LayerKind::Other);
    assert_eq!(scribe.objects.len(), 6, "six lines came back");
}

#[test]
fn a_panels_mouse_bite_layer_survives_the_archive() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("bites.etchio");
    let sources = sample();
    let mut board = parse_sources(&sources);
    let mut outline = Layer::new(
        "Edge",
        etcharion_model::LayerKind::Outline,
        etcharion_model::LayerSide::None,
    );
    outline.add_object(
        ObjectKind::Trace,
        0,
        Nm::new(100_000),
        &[
            Point::new(Nm::ZERO, Nm::ZERO),
            Point::new(Nm::new(20 * NM_PER_MM), Nm::ZERO),
            Point::new(Nm::new(20 * NM_PER_MM), Nm::new(10 * NM_PER_MM)),
            Point::new(Nm::ZERO, Nm::new(10 * NM_PER_MM)),
            Point::new(Nm::ZERO, Nm::ZERO),
        ],
        &[],
    );
    board.push(outline);
    let spec = etcharion_ops::PanelSpec {
        columns: 2,
        rows: 2,
        attachment: etcharion_ops::FrameAttachment::Tabs,
        tab_mm: 3.0,
        tabs_per_edge: 2,
        tab_holes: 5,
        mouse_bite_mm: 0.5,
        ..etcharion_ops::PanelSpec::default()
    };
    let (panel, summary) = etcharion_ops::panelize(&board, &spec).unwrap();
    assert_eq!(summary.mouse_bites, 240, "24 bridges, two rows of five");

    write_board(&path, "bites", &sources, &panel).unwrap();
    let project = read(&path).unwrap();
    let drawing = project
        .board
        .layers
        .iter()
        .find(|layer| layer.name == "Mouse-bite")
        .expect("the mouse-bite layer");
    assert_eq!(drawing.kind(), LayerKind::Other);
    let drill = project
        .board
        .layers
        .iter()
        .find(|layer| layer.name == "Mouse-bite_Drill")
        .expect("the drill layer");
    assert_eq!(drill.kind(), LayerKind::Drill);
}

#[test]
fn a_panel_tab_exports_arcs_and_reopens_within_a_micrometre() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("arcs.etchio");
    let sources = sample();
    let mut board = parse_sources(&sources);
    let mut outline = Layer::new("Edge", LayerKind::Outline, LayerSide::None);
    outline.add_object(
        ObjectKind::Trace,
        0,
        Nm::new(100_000),
        &[
            Point::new(Nm::ZERO, Nm::ZERO),
            Point::new(Nm::new(20 * NM_PER_MM), Nm::ZERO),
            Point::new(Nm::new(20 * NM_PER_MM), Nm::new(10 * NM_PER_MM)),
            Point::new(Nm::ZERO, Nm::new(10 * NM_PER_MM)),
            Point::new(Nm::ZERO, Nm::ZERO),
        ],
        &[],
    );
    board.push(outline);
    let spec = etcharion_ops::PanelSpec {
        columns: 2,
        rows: 2,
        attachment: etcharion_ops::FrameAttachment::Tabs,
        tab_mm: 3.0,
        tabs_per_edge: 1,
        tab_holes: 3,
        mouse_bite_mm: 0.5,
        ..etcharion_ops::PanelSpec::default()
    };
    let (panel, _) = etcharion_ops::panelize(&board, &spec).unwrap();
    let drawing = panel
        .layers
        .iter()
        .find(|layer| layer.name == "Mouse-bite")
        .expect("the mouse-bite layer");
    let body = drawing
        .objects
        .iter()
        .find(|object| object.kind == ObjectKind::Polygon)
        .expect("a bridge contour");
    let ring = drawing.object_points(body).to_vec();
    let text = etcharion_gerber::gerber_text(drawing, "test");
    assert!(
        text.contains("G02*") || text.contains("G03*"),
        "the tab's waist goes out as an arc:\n{text}"
    );

    write_board(&path, "arcs", &sources, &panel).unwrap();
    let project = read(&path).unwrap();
    let reopened = project
        .board
        .layers
        .iter()
        .find(|layer| layer.name == "Mouse-bite")
        .expect("the mouse-bite layer survives");
    let points = reopened
        .objects
        .iter()
        .flat_map(|object| reopened.object_points(object))
        .copied()
        .collect::<Vec<_>>();
    for point in ring {
        assert!(
            points.iter().any(|other| {
                (other.x.get() - point.x.get()).abs() <= 1_000
                    && (other.y.get() - point.y.get()).abs() <= 1_000
            }),
            "{point:?} is missing from the reopened contour"
        );
    }
}

#[test]
fn a_film_note_survives_a_project_archive() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("film.etchio");
    let sources = sample();
    let board = parse_sources(&sources);
    let spec = etcharion_ops::FilmSpec {
        per_side_nm: Some(14_333),
        scale_x_ppm: 25,
        ..etcharion_ops::FilmSpec::default()
    };
    let note = etcharion_ops::FilmNote {
        spec: spec.clone(),
        applied: vec![("F.Cu".to_owned(), 14_333)],
        ..Default::default()
    };

    write_board_with(
        &path,
        "film",
        &sources,
        &board,
        Extras {
            panel: None,
            film: Some(&note),
        },
    )
    .unwrap();
    let project = read(&path).unwrap();
    assert_eq!(
        project.film.as_ref().map(etcharion_ops::FilmNote::total),
        Some(14_333)
    );
    assert_eq!(project.film.map(|note| note.spec), Some(spec));
}
#[test]
fn an_archive_without_a_panel_loads_without_one() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("board.etchio");
    let sources = sample();
    write_board(&path, "board", &sources, &parse_sources(&sources)).unwrap();
    let project = read(&path).unwrap();
    assert_eq!(project.panel_spec, None);
    assert!(project.stencil.is_none());
}

#[test]
fn components_survive_a_project_archive() {
    use etcharion_model::{Component, ComponentPin};

    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("components.etchio");

    let sources = sample();
    let mut board = parse_sources(&sources);
    let mut component = Component::new(
        "R1",
        "10k",
        "R0402",
        LayerSide::Top,
        Point::new(Nm::new(2_000_000), Nm::new(3_000_000)),
        etcharion_model::Deg::new(90.0),
    );
    let mut pin = ComponentPin::new("1", Point::new(Nm::new(2_000_000), Nm::new(3_000_000)));
    pin.net = Some("GND".to_owned());
    component.pins.push(pin);
    component
        .properties
        .insert("LCSC_Part".to_owned(), "C1".to_owned());
    board.components.push(component);

    write_board(&path, "components", &sources, &board).unwrap();
    let project = read(&path).unwrap();
    assert_eq!(project.board.components.len(), 1);
    let component = &project.board.components[0];
    assert_eq!(component.reference, "R1");
    assert_eq!(component.value, "10k");
    assert_eq!(component.footprint, "R0402");
    assert_eq!(component.rotation.get(), 90.0);
    assert_eq!(component.pins[0].net.as_deref(), Some("GND"));
    assert_eq!(
        component.properties.get("LCSC_Part").map(String::as_str),
        Some("C1")
    );
}

#[test]
fn the_layer_type_survives_a_round_trip() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("layer-types.etchio");
    let sources = sample();
    let mut board = parse_sources(&sources);
    board.layers[0].ty = LayerType::NegativePlane;
    board.layers[0].side = etcharion_model::LayerSide::Inner;
    board.layers[0].colors.flash = [1, 2, 3, 4];
    board.layers[0].colors.draw = [5, 6, 7, 8];

    write_board(&path, "types", &sources, &board).unwrap();
    let project = read(&path).unwrap();
    assert_eq!(project.board.layers[0].ty, LayerType::NegativePlane);
    assert_eq!(project.board.layers[0].colors.flash, [1, 2, 3, 4]);
    assert_eq!(project.board.layers[0].colors.draw, [5, 6, 7, 8]);
}

#[test]
fn the_manifest_still_carries_only_the_version_six_fields() {
    // The manifest is the Python oracle's format: the layer type must not
    // leak into it, or a project written here stops opening there.
    let value = manifest_value("t", &sample());
    assert!(value.get("layer_types").is_none());
    assert!(value["layers"][0].get("type").is_none());
}

#[test]
fn the_manifest_matches_the_reference_shape() {
    let value = manifest_value("t", &sample());
    assert_eq!(value["format"], FORMAT);
    assert_eq!(value["version"], 6);
    assert_eq!(value["layers"][0]["path"], "gerbers/top-F_Cu.gtl");
    assert_eq!(value["layers"][0]["kind"], "copper");
    assert_eq!(value["layers"][0]["side"], "top");
    assert!(value["board"]["metadata"].is_object());
}

#[test]
fn a_broken_board_member_still_opens_the_sources() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("broken-member.etchio");
    let sources = sample();
    let mut manifest = manifest_value("broken", &sources);
    manifest["board"]["layers"] = serde_json::json!([{
        "path": "board/000-top.gbr",
        "name": "top-F_Cu.gtl",
        "kind": "copper",
        "side": "top",
    }]);

    let file = std::fs::File::create(&path).unwrap();
    let mut zip = zip::ZipWriter::new(file);
    zip.start_file(MANIFEST, zip::write::SimpleFileOptions::default())
        .unwrap();
    zip.write_all(manifest.to_string().as_bytes()).unwrap();
    for source in &sources {
        zip.start_file(&source.member, zip::write::SimpleFileOptions::default())
            .unwrap();
        zip.write_all(&source.bytes).unwrap();
    }
    zip.start_file(
        "board/000-top.gbr",
        zip::write::SimpleFileOptions::default(),
    )
    .unwrap();
    zip.write_all(b"%FSLAX36Y36*%\n%MOMM*%\n%SRX4000000000Y1I1J0*%\n%SR*%\nM02*\n")
        .unwrap();
    zip.finish().unwrap();

    let project = read(&path).unwrap();

    assert_eq!(
        project.board.layers.len(),
        1,
        "the unreadable edited member hid the source layer"
    );
    assert_eq!(project.board.object_count(), 1);
}

#[test]
fn a_foreign_archive_is_rejected() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("foreign.etchio");

    let file = std::fs::File::create(&path).unwrap();
    let mut zip = zip::ZipWriter::new(file);
    zip.start_file(MANIFEST, zip::write::SimpleFileOptions::default())
        .unwrap();
    zip.write_all(br#"{"format":"something-else","version":6}"#)
        .unwrap();
    zip.finish().unwrap();

    assert!(matches!(read(&path), Err(ProjectError::Manifest(_))));
}

#[test]
fn a_future_version_is_rejected() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("future.etchio");

    let file = std::fs::File::create(&path).unwrap();
    let mut zip = zip::ZipWriter::new(file);
    zip.start_file(MANIFEST, zip::write::SimpleFileOptions::default())
        .unwrap();
    zip.write_all(br#"{"format":"etcharion-project","version":7}"#)
        .unwrap();
    zip.finish().unwrap();

    assert!(matches!(read(&path), Err(ProjectError::Version(7))));
}

#[test]
fn a_drill_source_becomes_a_drill_layer() {
    let drill = "M48\nMETRIC\nT1C0.8\n%\nT1\nX10.0Y10.0\nM30\n";
    let sources = vec![SourceFile {
        member: "drills/board.drl".to_owned(),
        name: "board.drl".to_owned(),
        kind: LayerKind::Drill,
        side: LayerSide::None,
        bytes: drill.as_bytes().to_vec(),
    }];
    let value = manifest_value("t", &sources);
    assert_eq!(value["drills"][0]["nc_role"], "primary");

    let board = parse_sources(&sources);
    assert_eq!(board.layers.len(), 1);
    assert_eq!(board.layers[0].kind(), LayerKind::Drill);
    assert_eq!(board.layers[0].objects[0].kind, ObjectKind::Flash);
}

#[test]
fn the_gerber_fixture_parses_into_the_expected_point() {
    let board = parse_sources(&sample());
    let layer = &board.layers[0];
    assert_eq!(layer.len(), 1);
    let point = layer.object_points(&layer.objects[0])[0];
    assert_eq!(
        point,
        Point::new(Nm::new(10 * NM_PER_MM), Nm::new(10 * NM_PER_MM))
    );
    let _ = Layer::new("unused", LayerKind::Other, LayerSide::None);
}

#[test]
fn an_edited_board_survives_the_archive() {
    let sources = sample();
    let mut board = parse_sources(&sources);
    let layer = &mut board.layers[0];
    layer.name = "renamed-top".to_owned();
    let object = layer.objects[0];
    let moved = Point::new(Nm::new(20_000_000), Nm::new(10_000_000));
    layer.replace_object(
        0,
        etcharion_model::ObjectSpec {
            kind: object.kind,
            aperture: object.aperture,
            width: object.width,
            clear: object.clear,
        },
        &[moved],
        &[],
    );

    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("edited.etchio");
    write_board(&path, "edited", &sources, &board).unwrap();
    let project = read(&path).unwrap();

    assert_eq!(project.board.layers[0].name, "renamed-top");
    let point = project.board.layers[0].object_points(&project.board.layers[0].objects[0])[0];
    assert_eq!(point.x, Nm::new(20_000_000), "the move was saved");
}

#[test]
fn origins_survive_the_archive() {
    use etcharion_model::OriginKind;

    let sources = sample();
    let mut board = parse_sources(&sources);
    board.origins.set(
        OriginKind::Space,
        Some(Point::new(Nm::new(5_000_000), Nm::new(-2_000_000))),
    );
    board.origins.set(
        OriginKind::Grid,
        Some(Point::new(Nm::new(1_000_000), Nm::new(2_000_000))),
    );
    board.origins.set(OriginKind::FilmBox, None);
    board.origins.set(
        OriginKind::Stencil,
        Some(Point::new(Nm::new(3_000_000), Nm::new(-4_000_000))),
    );

    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("origins.etchio");
    write_board(&path, "origins", &sources, &board).unwrap();
    let project = read(&path).unwrap();

    assert_eq!(project.board.origins.space(), board.origins.space());
    assert_eq!(project.board.origins.grid(), board.origins.grid());
    assert_eq!(project.board.origins.film_box(), board.origins.film_box());
    assert_eq!(project.board.origins.stencil(), board.origins.stencil());
    assert!(project.board.origins.is_set(OriginKind::Grid));
    assert!(project.board.origins.is_set(OriginKind::Stencil));
}

#[test]
fn an_archive_without_a_stencil_origin_reads_none() {
    // Version 6 written before the key existed carries the other origins and
    // no `stencil`; the reader must leave the datum absent, not copy `space`.
    let mut board = parse_sources(&sample());
    let manifest = serde_json::json!({
        "board": {
            "origins": {
                "space": [5_000_000, -2_000_000],
                "grid": null,
                "film_box": null,
                "panel_array": null
            }
        }
    });
    document::apply_origins(&mut board, &manifest);
    assert_eq!(
        board.origins.space(),
        Point::new(Nm::new(5_000_000), Nm::new(-2_000_000))
    );
    assert_eq!(board.origins.stencil(), None);
    assert_eq!(board.origins.stencil_or_grid(), board.origins.space());
}

#[test]
fn a_library_survives_the_archive() {
    let sources = sample();
    let mut board = parse_sources(&sources);
    board.library.insert(etcharion_model::LibraryItem::new(
        "aperture/test/1",
        etcharion_model::LibraryKind::Aperture,
        "Round 0.3",
        serde_json::json!({"shape": "circle"}),
    ));

    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("library.etchio");
    write_board(&path, "library", &sources, &board).unwrap();
    let project = read(&path).unwrap();
    assert_eq!(project.board.library.len(), 1);
    assert_eq!(
        project.board.library.get("aperture/test/1").unwrap().name,
        "Round 0.3"
    );
}

fn zip_path(
    label: &str,
    entries: &[(&str, &[u8], u32)],
) -> (tempfile::TempDir, std::path::PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join(format!("{label}.etchio"));
    let file = std::fs::File::create(&path).unwrap();
    let mut zip = zip::ZipWriter::new(file);
    for (name, data, attributes) in entries {
        let mut options = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Deflated);
        if *attributes != 0 {
            options = options.external_attributes(*attributes);
        }
        zip.start_file(*name, options).unwrap();
        zip.write_all(data).unwrap();
    }
    zip.finish().unwrap();
    (dir, path)
}

fn manifest_bytes(path: &str, title: &str) -> Vec<u8> {
    serde_json::json!({
        "format": FORMAT,
        "version": VERSION,
        "title": title,
        "layers": [{ "path": path }],
    })
    .to_string()
    .into_bytes()
}

#[test]
fn a_parent_component_is_refused_before_a_member_is_read() {
    let (_dir, path) = zip_path(
        "parent",
        &[
            (MANIFEST, &manifest_bytes("a.gbr", "parent"), 0),
            ("../escape.gbr", b"owned", 0),
        ],
    );
    let error = read(&path).unwrap_err();
    assert!(error.to_string().contains("../escape.gbr"), "{error}");
    assert!(matches!(error, ProjectError::Archive(_)));
}

#[test]
fn an_absolute_entry_is_refused() {
    let (_dir, path) = zip_path(
        "absolute",
        &[
            (MANIFEST, &manifest_bytes("a.gbr", "absolute"), 0),
            ("/etc/etcharion-escape", b"owned", 0),
        ],
    );
    let error = read(&path).unwrap_err();
    assert!(
        error.to_string().contains("/etc/etcharion-escape"),
        "{error}"
    );
    assert!(matches!(error, ProjectError::Archive(_)));
}

#[test]
fn a_member_that_inflates_a_thousandfold_is_refused() {
    let zeros = vec![b'0'; 1024 * 1024];
    let (_dir, path) = zip_path(
        "ratio",
        &[
            (MANIFEST, &manifest_bytes("bomb.gbr", "ratio"), 0),
            ("bomb.gbr", &zeros, 0),
        ],
    );
    let error = read(&path).unwrap_err();
    assert!(error.to_string().contains("ratio"), "{error}");
    assert!(matches!(error, ProjectError::Archive(_)));
}

#[test]
fn a_symlink_entry_is_refused() {
    let (_dir, path) = zip_path(
        "symlink",
        &[
            (MANIFEST, &manifest_bytes("a.gbr", "symlink"), 0),
            ("link.gbr", b"../../outside", 0o120777 << 16),
        ],
    );
    let error = read(&path).unwrap_err();
    assert!(error.to_string().contains("symlink"), "{error}");
    assert!(matches!(error, ProjectError::Archive(_)));
}

#[test]
fn an_empty_file_is_refused_not_a_panic() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("empty.etchio");
    std::fs::write(&path, b"").unwrap();
    let error = read(&path).unwrap_err();
    assert!(matches!(error, ProjectError::Archive(_)), "{error}");
}

#[test]
fn a_refused_temporary_leaves_the_previous_project_intact() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("board.etchio");
    let sources = sample();
    write_board(&path, "before", &sources, &parse_sources(&sources)).unwrap();
    // A folder where the temporary belongs refuses the write before it starts.
    std::fs::create_dir(crate::archive::temporary_path(&path)).unwrap();
    let error = write_board(&path, "after", &sources, &parse_sources(&sources)).unwrap_err();
    assert!(matches!(error, ProjectError::Io { .. }), "{error}");
    assert_eq!(read(&path).unwrap().title, "before");
}

#[test]
fn a_truncated_archive_is_refused_not_a_panic() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("cut.etchio");
    let sources = sample();
    let board = parse_sources(&sources);
    write_board(&path, "cut", &sources, &board).unwrap();
    let bytes = std::fs::read(&path).unwrap();
    std::fs::write(&path, &bytes[..bytes.len() / 2]).unwrap();
    let error = read(&path).unwrap_err();
    assert!(matches!(error, ProjectError::Archive(_)), "{error}");
}

#[test]
fn a_manifest_nested_a_thousand_deep_is_refused_not_a_parse_panic() {
    let manifest = format!("{}null{}", "[".repeat(1000), "]".repeat(1000));
    let (_dir, path) = zip_path("nested", &[(MANIFEST, manifest.as_bytes(), 0)]);
    let error = read(&path).unwrap_err();
    assert!(error.to_string().contains("nests deeper"), "{error}");
    assert!(matches!(error, ProjectError::Manifest(_)));
}

/// A title that already carries the window prefix, repeated as an older build
/// left it, gives the board name alone.
#[test]
fn a_stored_window_title_reads_as_the_board_name() {
    assert_eq!(display_name("st500-hfv3_panel2x2"), "st500-hfv3_panel2x2");
    assert_eq!(display_name("Etcharion — st500"), "st500");
    assert_eq!(
        display_name("Etcharion — Etcharion — Etcharion — st500"),
        "st500"
    );
    assert_eq!(display_name("Etcharion — "), "project");
    assert_eq!(display_name(""), "project");
}

/// Saving an archive that was opened from a legacy title does not add a prefix
/// to the name on every save.
#[test]
fn a_legacy_window_title_is_cleaned_once_and_stays_clean() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("legacy-title.etchio");

    let sources = sample();
    write_board(
        &path,
        "Etcharion — Etcharion — st500",
        &sources,
        &parse_sources(&sources),
    )
    .unwrap();
    let opened = read(&path).unwrap();
    assert_eq!(opened.title, "st500");

    write_board(&path, &opened.title, &opened.sources, &opened.board).unwrap();
    let again = read(&path).unwrap();
    assert_eq!(again.title, "st500");
}
