//! Rule tests: one behaviour per name.

use super::*;

use etcharion_model::{Aperture, ApertureShape, Layer, LayerSide};

mod annular;
mod assembly;
mod board;
mod clearance_tolerance;
mod coherence;
mod copper;
mod drill;
mod ipc;
mod ipc2221;
mod mask;
mod silkscreen;
mod stackup;
mod template;

/// The example template from the repository, loaded as user data.
///
/// It is a file under `docs/templates/`, not a compiled-in constant: no test
/// can create a profile without reading it.
pub(crate) fn example_template() -> Template {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../docs/templates/rezonit-rigid.json");
    Template::read(&path).expect("the example template is valid")
}

/// The second example, whose levels are the tiers of one board type.
pub(crate) fn jlcpcb_template() -> Template {
    named_template("jlcpcb-rigid")
}

/// One example file by stem, loaded as user data.
pub(crate) fn named_template(name: &str) -> Template {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join(format!("../../docs/templates/{name}.json"));
    Template::read(&path).unwrap_or_else(|error| panic!("{name}: {error}"))
}

/// The limits the rule tests were written against, kept explicit now that no
/// profile ships with the engine.
fn profile() -> Profile {
    let mut profile = Profile::empty("test", "Test");
    profile.trace_width_nm = 100_000;
    profile.trace_width_multilayer_nm = Some(90_000);
    profile.spacing_nm = 100_000;
    profile.spacing_multilayer_nm = Some(90_000);
    profile.copper_to_edge_nm = 200_000;
    profile.drill_min_nm = 300_000;
    profile.drill_min_nm_multilayer = Some(150_000);
    profile.drill_max_nm = 6_300_000;
    profile.microvia_min_nm = Some(100_000);
    profile.microvia_max_nm = Some(150_000);
    profile.board_min_nm = [5_000_000, 5_000_000];
    profile.board_max_nm = [576_000_000, 469_000_000];
    profile.annular_nm = 180_000;
    profile.annular_multilayer_nm = Some(150_000);
    profile.aspect_max = 8.0;
    profile.mask_expansion_min_nm = 0;
    profile.mask_expansion_max_nm = 200_000;
    profile.silkscreen_width_nm = 150_000;
    profile.silkscreen_clearance_nm = 150_000;
    profile.mask_web_nm = 100_000;
    profile.hole_spacing_nm = 450_000;
    profile.mask_trace_clearance_nm = 90_000;
    profile.paste_wall_nm = 60_000;
    profile
}

#[test]
fn a_nan_waiver_position_is_refused_with_its_key() {
    let waiver = Waiver {
        rule: "copper.spacing".to_owned(),
        layer: None,
        position_mm: Some([f64::NAN, 1.0]),
        profile: None,
        reason: None,
        created: None,
        count_at_time: None,
    };
    let error = waiver.validate().expect_err("NaN");
    let text = error.to_string();
    assert!(text.contains("position_mm[0]"), "{text}");
    assert!(text.contains("NaN"), "{text}");
}

#[test]
fn a_waiver_position_beyond_the_nanometre_range_is_refused() {
    let waiver = Waiver {
        rule: "copper.spacing".to_owned(),
        layer: None,
        position_mm: Some([1.0e13, 0.0]),
        profile: None,
        reason: None,
        created: None,
        count_at_time: None,
    };
    let error = waiver.validate().expect_err("out of range");
    assert!(error.to_string().contains("position_mm[0]"), "{error}");
}

#[test]
fn an_ordinary_waiver_position_passes() {
    let waiver = Waiver {
        rule: "copper.spacing".to_owned(),
        layer: Some("F.Cu".to_owned()),
        position_mm: Some([12.5, -3.25]),
        profile: None,
        reason: None,
        created: None,
        count_at_time: None,
    };
    waiver.validate().expect("a real position");
}

fn close_pair() -> Board {
    let mut layer = Layer::new("F.CU", LayerKind::Copper, LayerSide::Top);
    layer.add_object(
        ObjectKind::Trace,
        0,
        Nm::new(200_000),
        &[point(0.0, 0.0), point(5.0, 0.0)],
        &[],
    );
    layer.add_object(
        ObjectKind::Trace,
        0,
        Nm::new(200_000),
        &[point(0.0, 0.25), point(5.0, 0.25)],
        &[],
    );
    let mut board = Board::new();
    board.push(layer);
    board
}

fn pad_and_drill(drill_nm: i64) -> Board {
    let mut copper = Layer::new("F.CU", LayerKind::Copper, LayerSide::Top);
    copper.apertures.insert(
        10,
        Aperture {
            code: 10,
            shape: ApertureShape::Circle {
                diameter: Nm::new(1_000_000),
            },
        },
    );
    copper.add_object(ObjectKind::Flash, 10, Nm::ZERO, &[point(1.0, 1.0)], &[]);

    let mut drill = Layer::new("drill", LayerKind::Drill, LayerSide::None);
    drill.apertures.insert(
        1,
        Aperture {
            code: 1,
            shape: ApertureShape::Circle {
                diameter: Nm::new(drill_nm),
            },
        },
    );
    drill.add_object(ObjectKind::Flash, 1, Nm::ZERO, &[point(1.0, 1.0)], &[]);

    let mut board = Board::new();
    board.push(copper);
    board.push(drill);
    board
}

fn mask_and_copper(mask_diameter_nm: i64) -> Board {
    let mut copper = Layer::new("F.CU", LayerKind::Copper, LayerSide::Top);
    copper.apertures.insert(
        10,
        Aperture {
            code: 10,
            shape: ApertureShape::Circle {
                diameter: Nm::new(1_000_000),
            },
        },
    );
    copper.add_object(ObjectKind::Flash, 10, Nm::ZERO, &[point(1.0, 1.0)], &[]);

    let mut mask = Layer::new("F.Mask", LayerKind::SolderMask, LayerSide::Top);
    mask.apertures.insert(
        11,
        Aperture {
            code: 11,
            shape: ApertureShape::Circle {
                diameter: Nm::new(mask_diameter_nm),
            },
        },
    );
    mask.add_object(ObjectKind::Flash, 11, Nm::ZERO, &[point(1.0, 1.0)], &[]);

    let mut board = Board::new();
    board.push(copper);
    board.push(mask);
    board
}

fn component_board() -> Board {
    use etcharion_model::Component;

    let mut outline = Layer::new("outline", LayerKind::Outline, LayerSide::None);
    outline.add_object(
        ObjectKind::Trace,
        0,
        Nm::new(100_000),
        &[
            point(0.0, 0.0),
            point(20.0, 0.0),
            point(20.0, 20.0),
            point(0.0, 20.0),
        ],
        &[],
    );
    let mut board = Board::new();
    board.push(outline);
    let mut component = Component::new(
        "R1",
        "10k",
        "R0402",
        LayerSide::Top,
        point(5.0, 5.0),
        etcharion_model::Deg::ZERO,
    );
    component.reference = "R1".to_owned();
    board.components.push(component);
    board
}

fn pour_and_trace(trace_x: f64, same_net: bool) -> (Board, NetMap) {
    let mut layer = Layer::new("F.CU", LayerKind::Copper, LayerSide::Top);
    layer.add_object(
        ObjectKind::Region,
        0,
        Nm::ZERO,
        &[
            point(0.0, 0.0),
            point(10.0, 0.0),
            point(10.0, 10.0),
            point(0.0, 10.0),
        ],
        &[],
    );
    layer.add_object(
        ObjectKind::Trace,
        0,
        Nm::new(100_000),
        &[point(trace_x, 5.0), point(trace_x + 2.0, 5.0)],
        &[],
    );
    let mut board = Board::new();
    board.push(layer);
    let mut nets = NetMap::new();
    if same_net {
        nets.insert((0, 0), 7);
        nets.insert((0, 1), 7);
    }
    (board, nets)
}

fn two_pours(gap_mm: f64) -> Board {
    let mut layer = Layer::new("F.CU", LayerKind::Copper, LayerSide::Top);
    layer.add_object(
        ObjectKind::Region,
        0,
        Nm::ZERO,
        &[
            point(0.0, 0.0),
            point(10.0, 0.0),
            point(10.0, 10.0),
            point(0.0, 10.0),
        ],
        &[],
    );
    let start = 10.0 + gap_mm;
    layer.add_object(
        ObjectKind::Region,
        0,
        Nm::ZERO,
        &[
            point(start, 0.0),
            point(start + 10.0, 0.0),
            point(start + 10.0, 10.0),
            point(start, 10.0),
        ],
        &[],
    );
    let mut board = Board::new();
    board.push(layer);
    board
}

#[test]
fn the_report_header_names_the_ipc_class() {
    let mut outline = Layer::new("Edge", LayerKind::Outline, LayerSide::None);
    outline.add_object(
        ObjectKind::Trace,
        0,
        Nm::new(100_000),
        &[
            Point::new(Nm::ZERO, Nm::ZERO),
            Point::new(Nm::new(20_000_000), Nm::ZERO),
            Point::new(Nm::new(20_000_000), Nm::new(20_000_000)),
            Point::new(Nm::ZERO, Nm::new(20_000_000)),
            Point::new(Nm::ZERO, Nm::ZERO),
        ],
        &[],
    );
    let mut board = Board::new();
    board.push(outline);
    let mut profile = profile();
    profile.ipc_class = 3;
    let report = run(&board, &profile);
    assert_eq!(report.ipc_class, 3);
    assert!(report.to_markdown().contains("IPC class: 3"));
}

#[test]
fn the_report_header_names_the_net_source() {
    let mut nets = NetMap::new();
    nets.insert((0, 0), 1);
    nets.insert((0, 1), 2);
    let extracted = run_with_nets(&close_pair(), &profile(), Some(Nets::extracted(&nets)));
    assert_eq!(extracted.nets, 2);
    assert_eq!(extracted.net_source, Some(NetSource::Extracted));
    assert!(extracted.to_markdown().contains("Nets: 2 extracted"));

    let imported = run_with_nets(&close_pair(), &profile(), Some(Nets::imported(&nets)));
    assert_eq!(imported.net_source, Some(NetSource::Imported));
    assert!(imported.to_markdown().contains("Nets: 2 imported"));

    let bare = run(&close_pair(), &profile());
    assert!(bare.to_markdown().contains("Nets: not checked"));
}

#[test]
fn an_artwork_that_names_its_copper_is_imported_not_extracted() {
    let mut layer = Layer::new("F.CU", LayerKind::Copper, LayerSide::Top);
    layer.add_object(
        ObjectKind::Trace,
        0,
        Nm::new(200_000),
        &[point(0.0, 0.0), point(5.0, 0.0)],
        &[],
    );
    layer.add_object(
        ObjectKind::Trace,
        0,
        Nm::new(200_000),
        &[point(5.0, 0.0), point(5.0, 5.0)],
        &[],
    );
    let same = layer.intern_attributes(&std::collections::BTreeMap::from([(
        ".N".to_owned(),
        "SIGNAL".to_owned(),
    )]));
    layer.assign_attributes(0, same);
    layer.assign_attributes(1, same);
    let mut board = Board::new();
    board.push(layer);

    let imported = imported_nets(&board).expect("the objects name a net");
    assert_eq!(imported.len(), 1);
    assert_eq!(imported.objects(), 2);
    let report = run_with_nets(&board, &profile(), Some(imported.nets()));
    assert_eq!(report.net_source, Some(NetSource::Imported));
    assert!(report.to_markdown().contains("Nets: 1 imported"));
    // The two touching traces are one name, so they are a connection.
    assert!(
        !report
            .findings
            .iter()
            .any(|finding| finding.rule == "copper.short")
    );

    // A board with no name at all leaves the caller to the extractor.
    let mut unnamed = Board::new();
    unnamed.push(Layer::new("F.CU", LayerKind::Copper, LayerSide::Top));
    assert!(imported_nets(&unnamed).is_none());
}
