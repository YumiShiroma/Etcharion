//! Regression tests for geometry that crosses command boundaries.

use etcharion_model::{
    Aperture, ApertureShape, Board, Layer, LayerKind, LayerSide, Nm, ObjectKind, OriginKind, Point,
};

/// The repository's example template, read as the user would import it.
fn example_template() -> etcharion_dfm::Template {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../docs/templates/rezonit-rigid.json");
    etcharion_dfm::Template::read(&path).expect("the example template is valid")
}

/// One copper pad with a drill through it: a 1.0 mm pad, a 0.5 mm hole.
fn pad_with_hole() -> Board {
    let at = Point::new(Nm::new(5_000_000), Nm::new(5_000_000));
    let mut board = Board::new();

    let mut copper = Layer::new("board.gtl", LayerKind::Copper, LayerSide::Top);
    copper.apertures.insert(
        10,
        Aperture {
            code: 10,
            shape: ApertureShape::Circle {
                diameter: Nm::new(1_000_000),
            },
        },
    );
    copper.add_object(ObjectKind::Flash, 10, Nm::ZERO, &[at], &[]);
    board.push(copper);

    let mut drill = Layer::new("board.drl", LayerKind::Drill, LayerSide::None);
    drill.apertures.insert(
        1,
        Aperture {
            code: 1,
            shape: ApertureShape::Circle {
                diameter: Nm::new(500_000),
            },
        },
    );
    drill.add_object(ObjectKind::Flash, 1, Nm::ZERO, &[at], &[]);
    board.push(drill);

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
            Point::new(Nm::new(20_000_000), Nm::ZERO),
            Point::new(Nm::new(20_000_000), Nm::new(10_000_000)),
            Point::new(Nm::ZERO, Nm::new(10_000_000)),
            Point::new(Nm::ZERO, Nm::ZERO),
        ],
        &[],
    );
    board.push(outline);
    board
}

fn annular(board: &Board) -> usize {
    let profile =
        example_template().create_profile("test", "Test", etcharion_dfm::Level::Advanced, 35, 2);
    etcharion_dfm::run(board, &profile)
        .findings
        .iter()
        .filter(|finding| finding.rule == "drill.annular_ring")
        .count()
}

#[test]
fn a_pad_with_a_ring_is_not_a_finding() {
    assert_eq!(annular(&pad_with_hole()), 0);
}

#[test]
fn panelising_does_not_invent_annular_findings() {
    let spec = etcharion_ops::PanelSpec {
        columns: 1,
        rows: 1,
        gap_mm: 0.0,
        rail_mm: 0.0,
        fiducial_mm: 0.0,
        attachment: etcharion_ops::FrameAttachment::Tabs,
        ..etcharion_ops::PanelSpec::default()
    };
    let (panel, _) = etcharion_ops::panelize(&pad_with_hole(), &spec).unwrap();
    assert_eq!(
        annular(&panel),
        0,
        "a 1x1 panel must analyse like the source board"
    );
}

#[test]
fn a_panel_exports_its_mouse_bites_as_drill_hits() {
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
    let (panel, summary) = etcharion_ops::panelize(&pad_with_hole(), &spec).unwrap();
    assert_eq!(summary.mouse_bites, 240, "24 bridges, two rows of five");
    let drill = panel
        .layers
        .iter()
        .find(|layer| layer.name == "Mouse-bite_Drill")
        .expect("the mouse-bite drill layer");
    let text = etcharion_excellon::excellon_text(drill);
    let hits = text.lines().filter(|line| line.starts_with('X')).count();
    assert_eq!(hits, summary.mouse_bites);
    assert!(text.contains("C0.500"), "one 0.5 mm tool: {text}");
}

/// Measures the snapshot cost the worker used to pay on the UI thread.
///
/// Run with `ETCHARION_FIXTURES=<dir with openair-max>` and `--ignored`.
#[test]
#[ignore = "manual measurement; needs ETCHARION_FIXTURES"]
fn measure_board_clone() {
    let Ok(root) = std::env::var("ETCHARION_FIXTURES") else {
        return;
    };
    let path = std::path::Path::new(&root).join("openair-max");
    let loaded = crate::cli::load(&path).unwrap();
    let objects = loaded.board.object_count();
    let start = std::time::Instant::now();
    for _ in 0..10 {
        let copy = loaded.board.clone();
        std::hint::black_box(&copy);
    }
    let clone_ms = start.elapsed().as_secs_f64() * 100.0;
    let shared = std::sync::Arc::new(loaded.board);
    let start = std::time::Instant::now();
    for _ in 0..100_000 {
        std::hint::black_box(std::sync::Arc::clone(&shared));
    }
    let arc_ns = start.elapsed().as_secs_f64() * 1e9 / 100_000.0;
    println!("clone: {objects} objects, {clone_ms:.2} ms each; arc: {arc_ns:.1} ns");
}

#[test]
fn a_project_archive_loads_like_any_other_source() {
    // Found by the diff work: `load` ignored `.etchio` and returned an empty
    // board, so every command except `project read` saw nothing.
    let mut board = etcharion_model::Board::new();
    let mut layer = etcharion_model::Layer::new(
        "F.Cu",
        etcharion_model::LayerKind::Copper,
        etcharion_model::LayerSide::Top,
    );
    layer.add_object(
        etcharion_model::ObjectKind::Trace,
        0,
        etcharion_model::Nm::new(100_000),
        &[
            etcharion_model::Point::new(etcharion_model::Nm::ZERO, etcharion_model::Nm::ZERO),
            etcharion_model::Point::new(
                etcharion_model::Nm::new(1_000_000),
                etcharion_model::Nm::ZERO,
            ),
        ],
        &[],
    );
    board.push(layer);

    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("archive.etchio");
    let sources = vec![etcharion_project::SourceFile {
        member: "gerbers/F.Cu.gbr".to_owned(),
        name: "F.Cu.gbr".to_owned(),
        kind: etcharion_model::LayerKind::Copper,
        side: etcharion_model::LayerSide::Top,
        bytes: b"G04*".to_vec(),
    }];
    etcharion_project::write_board(&path, "archive", &sources, &board).unwrap();
    let loaded = crate::cli::load(&path).unwrap();
    assert_eq!(loaded.board_name, "archive");
    assert_eq!(loaded.board.layers.len(), 1);
    assert_eq!(loaded.board.object_count(), 1);
    assert_eq!(loaded.sources.len(), 1);
}

#[test]
fn importing_two_files_merges_their_layers() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join("conformance/cases/dfm-multilayer-width-clean/input");
    let paths = vec![root.join("F_Cu.gbr"), root.join("B_Cu.gbr")];
    let loaded = crate::cli::load_many(&paths).expect("load");
    assert_eq!(loaded.board.layers.len(), 2);
    assert_eq!(loaded.board.layers[0].name, "F_Cu.gbr");
    assert_eq!(loaded.board.layers[1].name, "B_Cu.gbr");
}

#[test]
fn importing_the_same_file_twice_renames_the_second_layer() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join("conformance/cases/dfm-multilayer-width-clean/input/F_Cu.gbr");
    let loaded = crate::cli::load_many(&[path.clone(), path]).expect("load");
    assert_eq!(loaded.board.layers.len(), 2);
    assert_eq!(loaded.board.layers[1].name, "F_Cu.gbr (2)");
}

#[test]
fn stencil_output_writes_only_paste_layers() {
    let root_dir = tempfile::tempdir().unwrap();
    let root = root_dir.path();
    std::fs::write(
        root.join("board.gtl"),
        "G04 conformance fixture*\n%FSLAX46Y46*%\n%MOMM*%\n%ADD10C,1.000000*%\nD10*\nX10000000Y10000000D03*\nM02*\n",
    )
    .expect("input file");
    let out_dir = tempfile::tempdir().unwrap();
    let out = out_dir.path();
    let code = crate::cli::stencil_cli(&[
        root.display().to_string(),
        "-o".to_owned(),
        out.display().to_string(),
    ]);
    assert_eq!(code, 0);
    let names = std::fs::read_dir(out)
        .expect("output directory")
        .filter_map(Result::ok)
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .collect::<Vec<_>>();
    assert_eq!(names.len(), 1, "{names:?}");
    assert!(names[0].contains("Paste"), "{names:?}");
    assert!(names[0].ends_with(".gbr"), "{names:?}");
}

/// One copper Gerber and, when asked, one drill file in a folder.
fn export_input(with_drill: bool) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(
        dir.path().join("board.gtl"),
        "G04 test*\n%FSLAX46Y46*%\n%MOMM*%\n%ADD10C,1.000000*%\nD10*\nX1000000Y2000000D03*\nM02*\n",
    )
    .unwrap();
    if with_drill {
        std::fs::write(
            dir.path().join("board.drl"),
            "M48\nMETRIC\nT1C0.800\n%\nT1\nX10.0Y5.0\nM30\n",
        )
        .unwrap();
    }
    dir
}

fn file_names(dir: &std::path::Path) -> Vec<String> {
    let mut names = std::fs::read_dir(dir)
        .unwrap()
        .filter_map(Result::ok)
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .collect::<Vec<_>>();
    names.sort();
    names
}

#[test]
fn export_format_dxf_writes_one_drawing() {
    let input = export_input(true);
    let out_dir = tempfile::tempdir().unwrap();
    let out = out_dir.path().join("dxf");
    let code = crate::cli::export(&[
        input.path().display().to_string(),
        "-o".to_owned(),
        out.display().to_string(),
        "--format".to_owned(),
        "dxf".to_owned(),
    ]);
    assert_eq!(code, 0);
    let names = file_names(&out);
    assert_eq!(names.len(), 1, "{names:?}");
    assert!(names[0].ends_with(".dxf"), "{names:?}");
}

#[test]
fn export_format_ncdrill_writes_only_drill_files() {
    let input = export_input(true);
    let out_dir = tempfile::tempdir().unwrap();
    let out = out_dir.path().join("drill");
    let code = crate::cli::export(&[
        input.path().display().to_string(),
        "-o".to_owned(),
        out.display().to_string(),
        "--format".to_owned(),
        "ncdrill".to_owned(),
    ]);
    assert_eq!(code, 0);
    let names = file_names(&out);
    assert!(!names.is_empty(), "the drill file is written");
    assert!(names.iter().all(|name| name.ends_with(".drl")), "{names:?}");
}

#[test]
fn export_format_unknown_fails_without_writing() {
    let input = export_input(true);
    let out_dir = tempfile::tempdir().unwrap();
    let out = out_dir.path().join("nothing");
    let code = crate::cli::export(&[
        input.path().display().to_string(),
        "-o".to_owned(),
        out.display().to_string(),
        "--format".to_owned(),
        "nope".to_owned(),
    ]);
    assert_eq!(code, 2);
    assert!(!out.exists(), "an unknown format wrote a directory");
}

#[test]
fn a_cancelled_export_writes_no_files() {
    let mut board = Board::new();
    board.push(Layer::new("F.Cu", LayerKind::Copper, LayerSide::Top));
    let progress = etcharion_ui::Progress::new(1);
    progress.cancel();
    let out_dir = tempfile::tempdir().unwrap();
    let out = out_dir.path();
    let error = crate::cli::export::write_selected_at(
        &board,
        out,
        "test",
        &[0],
        Some(&progress),
        Some(board.origins.space()),
    )
    .expect_err("cancelled");
    assert_eq!(error, "cancelled");
    assert_eq!(std::fs::read_dir(out).unwrap().count(), 0);
}

/// A name with Cyrillic letters is valid UTF-8 on every platform; every file
/// the owner tried must still open from one folder, layer for layer.
#[test]
fn non_ascii_file_names_are_read() {
    const GERBER: &[u8] =
        b"G04 test*\n%FSLAX44Y44*%\n%MOMM*%\n%ADD10C,0.1*%\nD10*\nX0Y0D03*\nM02*\n";
    const DRILL: &[u8] = b"M48\nMETRIC\nT1C0.800\n%\nT1\nX10.0Y5.0\nM30\n";
    let scratch = tempfile::tempdir().unwrap();
    let dir = scratch.path();
    for name in ["плата.gbr", "Плата 1.gbr", "top – копия.gbr"] {
        std::fs::write(dir.join(name), GERBER).expect("write a Gerber");
    }
    std::fs::write(dir.join("схема (2).drl"), DRILL).expect("write a drill");

    let loaded = crate::cli::load(dir).expect("every Unicode name is read");
    assert_eq!(loaded.board.layers.len(), 4, "{}", loaded.summary);
    let names = loaded
        .board
        .layers
        .iter()
        .map(|layer| layer.name.as_str())
        .collect::<Vec<_>>();
    for expected in [
        "плата.gbr",
        "Плата 1.gbr",
        "top – копия.gbr",
        "схема (2).drl",
    ] {
        assert!(
            names.contains(&expected),
            "{expected} missing from {names:?}"
        );
    }
}

/// Three exports of one board describe the same copper, and a reader that only
/// understands one of them silently loses whole layers. The fixture is the
/// sample project output folder, which holds Gerber X2, ODB++ and IPC-2581B of
/// the same design; the test runs when `ETCHARION_FIXTURE` points at it.
#[test]
fn three_exports_of_one_board_agree() {
    let Ok(root) = std::env::var("ETCHARION_FIXTURE") else {
        eprintln!("formats: set ETCHARION_FIXTURE to the Project Outputs folder");
        return;
    };
    let root = std::path::PathBuf::from(root);
    let mut boards = Vec::new();
    for (name, path) in [
        ("gerber", root.join("gerbers")),
        ("odb", root.join("odb")),
        ("ipc", root.join("ipc").join("sample.cvg")),
    ] {
        let loaded = crate::cli::load(&path).unwrap_or_else(|error| panic!("{name}: {error}"));
        let copper = loaded
            .board
            .layers
            .iter()
            .filter(|layer| layer.kind() == LayerKind::Copper)
            .count();
        // Copper, not the whole board: a drawing frame or a courtyard belongs to
        // one export and not to the other, and the copper is what must agree.
        let extent = loaded
            .board
            .layers
            .iter()
            .filter(|layer| layer.kind() == LayerKind::Copper)
            .filter_map(etcharion_model::Layer::bounds)
            .reduce(|acc, bbox| acc.union(&bbox))
            .unwrap_or_else(|| panic!("{name}: no copper bounds"));
        let bounds = [
            extent.min().x.get() as f32 / 1e6,
            extent.min().y.get() as f32 / 1e6,
            extent.max().x.get() as f32 / 1e6,
            extent.max().y.get() as f32 / 1e6,
        ];
        eprintln!(
            "{name}: {} layers, {} objects, {copper} copper, copper bounds {bounds:?}",
            loaded.board.layers.len(),
            loaded.board.object_count(),
        );
        assert!(copper >= 2, "{name}: {copper} copper layers");
        boards.push((name, loaded.board.object_count(), bounds));
    }

    for (name, count, bounds) in &boards {
        // The source carries no pads for its placed parts yet, so it is smaller
        // than the exports; the box is what all three must agree on.
        assert!(*count > 8_000, "{name}: only {count} objects");
        for side in 0..4 {
            let edge = bounds[side];
            for (other, _, theirs) in &boards {
                let gap = (edge - theirs[side]).abs();
                assert!(gap < 2.0, "{name} vs {other}: bounds differ by {gap} mm");
            }
        }
    }
}

#[test]
fn adding_an_import_keeps_the_open_board() {
    use etcharion_model::{Board, Layer, LayerKind, LayerSide};

    let mut open = Board::new();
    open.push(Layer::new(
        "Top Silk",
        LayerKind::Silkscreen,
        LayerSide::Top,
    ));
    let mut extra_board = Board::new();
    extra_board.push(Layer::new(
        "Top Silk",
        LayerKind::Silkscreen,
        LayerSide::Top,
    ));
    extra_board.push(Layer::new(
        "Bot Silk",
        LayerKind::Silkscreen,
        LayerSide::Bottom,
    ));
    let extra = crate::cli::load::Loaded {
        board: extra_board,
        board_name: "gerbers".to_owned(),
        summary: String::new(),
        sources: Vec::new(),
        unknown_macros: 0,
        unsupported: 0,
        panel_spec: None,
        film: None,
    };
    let merged = crate::cli::merge_into(open, "sample".to_owned(), extra);
    assert_eq!(merged.board_name, "sample");
    let names = merged
        .board
        .layers
        .iter()
        .map(|layer| layer.name.as_str())
        .collect::<Vec<_>>();
    assert_eq!(names, ["Top Silk", "Top Silk (2)", "Bot Silk"]);
}

#[test]
fn a_bare_launch_resolves_to_the_interface_not_to_a_banner() {
    use crate::{Command, command_of};

    // An empty command line is the window, with no board: it used to print the
    // banner and exit, so the interface was unreachable without a path.
    assert_eq!(command_of(&[]), Command::Ui(None));
    // `view` with no path is the same launch, not an argument error.
    let no_options: &[String] = &[];
    assert_eq!(
        command_of(&["view".to_owned()]),
        Command::Ui(Some(no_options))
    );
    // Everything else keeps its own route.
    assert_eq!(command_of(&["info".to_owned()]), Command::Run("info"));
    assert_eq!(command_of(&["--help".to_owned()]), Command::Help);
    assert_eq!(command_of(&["version".to_owned()]), Command::Version);
    assert_eq!(command_of(&["--version".to_owned()]), Command::Version);
    assert_eq!(command_of(&["-V".to_owned()]), Command::Version);
}

#[test]
fn the_load_summary_names_the_border() {
    use etcharion_model::{Board, Layer, LayerKind, LayerSide, Nm, ObjectKind, Point};

    let mut board = Board::new();
    let mut outline = Layer::new("Edge", LayerKind::Outline, LayerSide::None);
    outline.add_object(
        ObjectKind::Trace,
        0,
        Nm::new(10_000),
        &[
            Point::new(Nm::new(0), Nm::new(0)),
            Point::new(Nm::new(10_000_000), Nm::new(5_000_000)),
        ],
        &[],
    );
    board.push(outline);
    let loaded = crate::cli::load::Loaded::new(board, "panel".to_owned(), "\n1 layers".to_owned());
    assert!(
        loaded.summary.ends_with("\nborder: 10.000 × 5.000 mm"),
        "{}",
        loaded.summary
    );
}

#[test]
fn a_placed_tab_exports_its_edge_rows_as_drill_hits() {
    let spec = etcharion_ops::PanelSpec {
        placed_tabs: vec![etcharion_ops::Tab {
            at: [100.0, 50.0],
            angle_deg: 0.0,
            depth_mm: 2.0,
            width_mm: 2.0,
            holes: 4,
            pitch_mm: 0.75,
            hole_mm: 0.5,
            copper_free: true,
            rows: etcharion_ops::TabRows::Both,
        }],
        ..etcharion_ops::PanelSpec::default()
    };
    let (panel, summary) = etcharion_ops::panelize(&pad_with_hole(), &spec).unwrap();
    assert_eq!(
        summary.mouse_bites, 8,
        "two rows keep all four requested holes inside the 0.4 mm waist"
    );
    let drill = panel
        .layers
        .iter()
        .find(|layer| layer.name == "Mouse-bite_Drill")
        .expect("the placed tab's drill layer");
    let text = etcharion_excellon::excellon_text(drill);
    assert_eq!(
        text.lines().filter(|line| line.starts_with('X')).count(),
        summary.mouse_bites
    );
    assert!(text.contains("C0.500"), "one 0.5 mm tool: {text}");
}

#[test]
fn the_old_identifier_is_refused_with_both_profile_sources_named() {
    let error = super::load_profile("jlcpcb").expect_err("no built-in lookup");
    assert!(error.contains("profile store"), "{error}");
    assert!(error.contains("--profile"), "{error}");
}

/// A two-inner-layer ODB++ job with one drill and, when `pad_mm` is set, a pad
/// flashed on both inner layers at the hole's centre.
///
/// The geometry is invented here, not copied from a job: the reader and the
/// annular rule are the subject, and a real board would only add noise.
fn synthetic_via_job(_tag: &str, pad_mm: Option<f64>) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    std::fs::create_dir_all(root.join("matrix")).unwrap();

    let mut matrix = String::from("STEP {\n    NAME=PCB\n}\n");
    for (kind, name) in [
        ("SIGNAL", "SIGNAL_LAYER_1"),
        ("SIGNAL", "SIGNAL_LAYER_2"),
        ("DRILL", "DRILL_PLATED"),
    ] {
        matrix.push_str(&format!(
            "\nLAYER {{\n    CONTEXT=BOARD\n    TYPE={kind}\n    NAME={name}\n    POLARITY=POSITIVE\n}}\n"
        ));
    }
    std::fs::write(root.join("matrix/matrix"), matrix).unwrap();

    for layer in ["signal_layer_1", "signal_layer_2"] {
        let (x, y, diameter) = match pad_mm {
            Some(diameter) => (10.0, 10.0, diameter),
            // A pad elsewhere on the layer: the drill has copper on the layer
            // but none at its centre, which is the no-pad case.
            None => (30.0, 30.0, 0.6),
        };
        let features = format!(
            "UNITS=MM\n$0 r{:.4}\nP {x} {y} 0 P 0 0\n",
            diameter * 1_000.0
        );
        let dir = root.join("steps/pcb/layers").join(layer);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("features"), features).unwrap();
    }
    let drill_dir = root.join("steps/pcb/layers/drill_plated");
    std::fs::create_dir_all(&drill_dir).unwrap();
    std::fs::write(
        drill_dir.join("features"),
        "UNITS=MM\n$0 r300.0000\nP 10.0 10.0 0 P 0 0\n",
    )
    .unwrap();
    dir
}

fn synthetic_report(pad_mm: Option<f64>, tag: &str) -> etcharion_dfm::Report {
    let root = synthetic_via_job(tag, pad_mm);
    let parsed = etcharion_odbpp::read(root.path()).unwrap();
    let profile =
        example_template().create_profile("test", "Test", etcharion_dfm::Level::Advanced, 35, 2);
    etcharion_dfm::run(&parsed.board, &profile)
}

#[test]
fn a_via_pad_wider_than_its_drill_has_no_ring_finding() {
    // 0.6 mm pad, 0.3 mm drill: the 0.15 mm ring meets the 0.15 mm limit. The
    // pad is a flash on each inner layer, and the rule reads its diameter.
    let report = synthetic_report(Some(0.6000), "wide");
    assert!(
        !report
            .findings
            .iter()
            .any(|finding| finding.rule == "drill.annular_ring"),
        "{:?}",
        report.findings
    );
}

#[test]
fn a_narrow_via_ring_is_reported_with_its_real_measurement() {
    // 0.35 mm pad on a 0.3 mm drill is a 0.025 mm ring, not a missing pad.
    let report = synthetic_report(Some(0.3500), "narrow");
    let ring = report
        .findings
        .iter()
        .find(|finding| finding.rule == "drill.annular_ring")
        .expect("one ring finding");
    assert_eq!(ring.measured_nm, 25_000);
    assert_eq!(ring.limit_nm, 150_000);
}

#[test]
fn a_drill_with_no_pad_is_not_a_thin_ring() {
    // Copper exists on both inner layers, just not at the hole. The finding
    // must name the missing pad instead of measuring a zero-width ring.
    let report = synthetic_report(None, "none");
    assert!(
        !report
            .findings
            .iter()
            .any(|finding| finding.rule == "drill.annular_ring"),
        "a missing pad is not a ring: {:?}",
        report.findings
    );
    let missing = report
        .findings
        .iter()
        .find(|finding| finding.rule == "drill.no_pad")
        .expect("no-pad finding");
    assert_eq!(missing.measured_nm, 0);
    assert_eq!(missing.message, "drill has no pad on any copper layer");
}

/// A one-layer ODB++ job whose features are the given body, with an optional
/// `eda/data` netlist.
fn named_odb_job(_tag: &str, features: &str, eda: Option<&str>) -> tempfile::TempDir {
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
    std::fs::write(layer.join("features"), features).unwrap();
    if let Some(eda) = eda {
        std::fs::create_dir_all(root.join("steps/pcb/eda")).unwrap();
        std::fs::write(root.join("steps/pcb/eda/data"), eda).unwrap();
    }
    dir
}

fn test_profile() -> etcharion_dfm::Profile {
    example_template().create_profile("test", "Test", etcharion_dfm::Level::Advanced, 35, 2)
}

const TWO_PADS_AND_A_BRIDGE: &str = "UNITS=MM\n\
$0 r1000.0\n\
P 2.0 2.0 0 P 0 0\n\
P 6.0 2.0 0 P 0 0\n\
L 2.0 2.0 6.0 2.0 0 P 0\n";

const TWO_PADS_AND_A_GAP: &str = "UNITS=MM\n\
$0 r1000.0\n\
P 2.0 2.0 0 P 0 0\n\
P 6.0 2.0 0 P 0 0\n\
L 3.5 2.0 4.5 2.0 0 P 0\n";

const TWO_NETS: &str = "UNITS=MM\n\
LYR F.CU\n\
NET ALPHA\n\
FID C 0 0\n\
FID C 0 2\n\
NET BETA\n\
FID C 0 1\n";

#[test]
fn a_bridge_between_two_named_odb_nets_is_one_short() {
    let root = named_odb_job("bridge", TWO_PADS_AND_A_BRIDGE, Some(TWO_NETS));
    let parsed = etcharion_odbpp::read(root.path()).unwrap();
    let report = super::net::run_dfm(&parsed.board, &test_profile());
    let shorts = report
        .findings
        .iter()
        .filter(|finding| finding.rule == "copper.short")
        .collect::<Vec<_>>();
    assert_eq!(shorts.len(), 1, "{:?}", report.findings);
    assert!(shorts[0].message.contains("ALPHA"), "{}", shorts[0].message);
    assert!(shorts[0].message.contains("BETA"), "{}", shorts[0].message);
    assert_eq!(
        report.net_source,
        Some(etcharion_model::NetSource::Imported)
    );
    assert!(report.to_markdown().contains("Nets: 2 imported"));
}

#[test]
fn a_gap_between_the_same_two_named_odb_nets_is_not_a_short() {
    let root = named_odb_job("gap", TWO_PADS_AND_A_GAP, Some(TWO_NETS));
    let parsed = etcharion_odbpp::read(root.path()).unwrap();
    let report = super::net::run_dfm(&parsed.board, &test_profile());
    assert!(
        !report
            .findings
            .iter()
            .any(|finding| finding.rule == "copper.short"),
        "{:?}",
        report.findings
    );
    assert_eq!(
        report.net_source,
        Some(etcharion_model::NetSource::Imported)
    );
}

#[test]
fn a_net_less_odb_job_falls_back_to_extracted_and_reports_no_short() {
    let root = named_odb_job("bare", TWO_PADS_AND_A_BRIDGE, None);
    let parsed = etcharion_odbpp::read(root.path()).unwrap();
    let report = super::net::run_dfm(&parsed.board, &test_profile());
    assert_eq!(
        report.net_source,
        Some(etcharion_model::NetSource::Extracted)
    );
    assert!(report.to_markdown().contains("extracted"));
    assert!(
        !report
            .findings
            .iter()
            .any(|finding| finding.rule == "copper.short"),
        "{:?}",
        report.findings
    );
}

const X2_NETS: &str = "%FSLAX36Y36*%\n\
%MOMM*%\n\
%ADD10C,1.000000*%\n\
%ADD11C,0.200000*%\n\
%TO.N,ALPHA*%\n\
D10*\nX0Y0D03*\n\
D11*\nX0Y0D02*\nX3000000Y0D01*\n\
%TD*%\n\
%TO.N,BETA/1+5V*%\n\
D10*\nX3000000Y0D03*\n\
D11*\nX3000000Y0D02*\nX5000000Y0D01*\n\
%TD*%\n\
%TO.N,GAMMA*%\n\
G36*\nX0Y10000000D02*\nX2000000Y10000000D01*\n\
X2000000Y12000000D01*\nX0Y12000000D01*\nX0Y10000000D01*\nG37*\n\
%TD*%\n\
D10*\nX10000000Y10000000D03*\n\
M02*\n";

#[test]
fn gerber_net_attributes_make_the_dfm_imported_and_name_a_short() {
    let parsed = etcharion_gerber::parse("x2.gtl", X2_NETS.as_bytes()).expect("parsed");
    let mut board = etcharion_model::Board::new();
    board.push(parsed.layer);
    let region = board.layers[0]
        .objects
        .iter()
        .find(|object| object.kind == etcharion_model::ObjectKind::Region)
        .expect("the region is kept");
    assert_eq!(
        board.layers[0]
            .object_attributes(region)
            .and_then(|attributes| attributes.get(".N"))
            .map(String::as_str),
        Some("GAMMA"),
        "a region carries the net it was drawn under"
    );

    let report = super::net::run_dfm(&board, &test_profile());
    assert_eq!(
        report.net_source,
        Some(etcharion_model::NetSource::Imported)
    );
    assert_eq!(report.nets, 3);
    assert!(report.to_markdown().contains("Nets: 3 imported"));
    let shorts = report
        .findings
        .iter()
        .filter(|finding| finding.rule == "copper.short")
        .collect::<Vec<_>>();
    assert_eq!(shorts.len(), 1, "{:?}", report.findings);
    assert!(shorts[0].message.contains("ALPHA"), "{}", shorts[0].message);
    assert!(
        shorts[0].message.contains("BETA/1+5V"),
        "{}",
        shorts[0].message
    );
    let unattributed = report
        .findings
        .iter()
        .find(|finding| finding.rule == "copper.unattributed")
        .expect("the unnamed pad is visible");
    assert_eq!(unattributed.count, 1);
}

const GERBER_WITHOUT_NETS: &str = "%FSLAX36Y36*%\n\
%MOMM*%\n\
%ADD10C,0.200000*%\n\
D10*\n\
X0Y0D02*\nX4000000Y0D01*\n\
X2000000Y-2000000D02*\nX2000000Y2000000D01*\n\
M02*\n";

#[test]
fn a_gerber_without_net_attributes_keeps_extracted_connectivity() {
    let parsed =
        etcharion_gerber::parse("plain.gtl", GERBER_WITHOUT_NETS.as_bytes()).expect("parsed");
    let mut board = etcharion_model::Board::new();
    board.push(parsed.layer);
    let report = super::net::run_dfm(&board, &test_profile());
    assert_eq!(
        report.net_source,
        Some(etcharion_model::NetSource::Extracted)
    );
    assert!(report.to_markdown().contains("extracted"));
    assert!(
        !report
            .findings
            .iter()
            .any(|finding| finding.rule == "copper.short"),
        "{:?}",
        report.findings
    );
}

const IPC_SHORT: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<IPC-2581 revision="C" xmlns="http://webstds.ipc.org/2581">
  <Content>
    <CadHeader units="MILLIMETER"/>
    <Layer name="top" layerFunction="CONDUCTOR" side="TOP"/>
    <Step name="board">
      <LayerFeature layerRef="top">
        <Set net="ALPHA">
          <Line startX="0" startY="0" endX="6" endY="0"></Line>
        </Set>
        <Set net="BETA">
          <Line startX="3" startY="-2" endX="3" endY="2"></Line>
        </Set>
      </LayerFeature>
    </Step>
  </Content>
</IPC-2581>"#;

#[test]
fn a_crossing_between_two_named_ipc_nets_is_one_short() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let path = root.join("board.cvg");
    std::fs::write(&path, IPC_SHORT).unwrap();
    let parsed = etcharion_ipc2581::read(&path).unwrap();
    let report = super::net::run_dfm(&parsed.board, &test_profile());
    let shorts = report
        .findings
        .iter()
        .filter(|finding| finding.rule == "copper.short")
        .collect::<Vec<_>>();
    assert_eq!(shorts.len(), 1, "{:?}", report.findings);
    assert!(shorts[0].message.contains("ALPHA"), "{}", shorts[0].message);
    assert!(shorts[0].message.contains("BETA"), "{}", shorts[0].message);
    assert!(report.to_markdown().contains("Nets: 2 imported"));
}

#[test]
fn one_name_on_two_layers_is_one_imported_net() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    std::fs::create_dir_all(root.join("matrix")).unwrap();
    std::fs::write(
        root.join("matrix/matrix"),
        "STEP {\n    NAME=PCB\n}\n\nLAYER {\n    CONTEXT=BOARD\n    TYPE=SIGNAL\n    NAME=F.CU\n    POLARITY=POSITIVE\n}\n\nLAYER {\n    CONTEXT=BOARD\n    TYPE=SIGNAL\n    NAME=B.CU\n    POLARITY=POSITIVE\n}\n",
    )
    .unwrap();
    for name in ["f.cu", "b.cu"] {
        let dir = root.join("steps/pcb/layers").join(name);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            dir.join("features"),
            "UNITS=MM\n$0 r200.0\nL 0.0 0.0 5.0 0.0 0 P 0\n",
        )
        .unwrap();
    }
    std::fs::create_dir_all(root.join("steps/pcb/eda")).unwrap();
    std::fs::write(
        root.join("steps/pcb/eda/data"),
        "UNITS=MM\nLYR F.CU B.CU\nNET ALPHA\nFID C 0 0\nFID C 1 0\n",
    )
    .unwrap();
    let parsed = etcharion_odbpp::read(root).unwrap();
    let imported = etcharion_dfm::imported_nets(&parsed.board).expect("named copper");
    assert_eq!(imported.len(), 1, "one name is one net on both layers");
    let report = super::net::run_dfm(&parsed.board, &test_profile());
    assert!(report.to_markdown().contains("Nets: 1 imported"));
}

#[test]
fn a_stencil_export_reads_from_the_stencil_datum_when_it_is_set() {
    let point = |x, y| Point::new(Nm::new(x), Nm::new(y));
    let mut board = Board::new();
    let mut paste = Layer::new("F_Paste", LayerKind::Paste, LayerSide::Top);
    paste.add_object(
        ObjectKind::Trace,
        0,
        Nm::new(200_000),
        &[point(35_000_000, 45_000_000), point(40_000_000, 50_000_000)],
        &[],
    );
    board.push(paste);
    board
        .origins
        .set(OriginKind::Space, Some(point(10_000_000, 20_000_000)));
    board
        .origins
        .set(OriginKind::Stencil, Some(point(30_000_000, 40_000_000)));

    let dir = tempfile::tempdir().unwrap();
    crate::cli::convert::write_paste(&board, dir.path()).expect("the stencil is written");
    let bytes = std::fs::read(dir.path().join("F_Paste.gbr")).expect("the file exists");
    let parsed = etcharion_gerber::parse("F_Paste.gbr", &bytes).expect("a valid Gerber");
    let points = parsed.layer.object_points(&parsed.layer.objects[0]);
    assert_eq!(points[0], point(5_000_000, 5_000_000));
    assert_eq!(points[1], point(10_000_000, 10_000_000));

    // With no stencil datum the export follows the project origin, and space
    // itself is still where it was.
    board.origins.set(OriginKind::Stencil, None);
    assert_eq!(board.origins.space(), point(10_000_000, 20_000_000));
    let dir = tempfile::tempdir().unwrap();
    crate::cli::convert::write_paste(&board, dir.path()).expect("the stencil is written");
    let bytes = std::fs::read(dir.path().join("F_Paste.gbr")).expect("the file exists");
    let parsed = etcharion_gerber::parse("F_Paste.gbr", &bytes).expect("a valid Gerber");
    assert_eq!(
        parsed.layer.object_points(&parsed.layer.objects[0])[0],
        point(25_000_000, 25_000_000)
    );
}

mod ipc356;
mod save;
