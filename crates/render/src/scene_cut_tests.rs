//! Tests for the instanced cut-pad path.

use super::*;

#[test]
fn a_rotated_pad_puts_an_off_centre_hole_in_its_local_frame() {
    let mut copper = Layer::new("F.Cu", LayerKind::Copper, LayerSide::Top);
    copper.apertures.insert(
        10,
        Aperture {
            code: 10,
            shape: ApertureShape::Rectangle {
                width: Nm::new(6_000_000),
                height: Nm::new(4_000_000),
                rotation: etcharion_model::Deg::new(90.0),
                corner: etcharion_model::CornerStyle::Square,
                mirror: etcharion_model::Mirror::None,
                corner_size: Nm::ZERO,
            },
        },
    );
    copper.add_object(ObjectKind::Flash, 10, Nm::ZERO, &[point(0, 0)], &[]);
    let mut drill = Layer::new("drill", LayerKind::Drill, LayerSide::None);
    drill.apertures.insert(
        1,
        Aperture {
            code: 1,
            shape: ApertureShape::Circle {
                diameter: Nm::new(400_000),
            },
        },
    );
    drill.add_object(ObjectKind::Flash, 1, Nm::ZERO, &[point(1_000_000, 0)], &[]);
    let mut board = Board::new();
    board.push(copper);
    board.push(drill);

    let scene = Scene::build(&board);
    let copper = scene
        .layers
        .iter()
        .find(|layer| layer.kind == LayerKind::Copper)
        .expect("copper range");
    let gated = &copper.gated_shapes[0];
    let cut = &scene.gated_shapes[gated.cut.start as usize..gated.cut.end as usize];
    assert_eq!(cut.len(), 1);
    assert!(cut[0].hole_centre[0].abs() < 1e-5);
    assert!((cut[0].hole_centre[1] + 1.0).abs() < 1e-5);
    assert!((cut[0].hole_radius - 0.2).abs() < 1e-5);
}

#[test]
fn recolouring_a_drilled_pad_keeps_its_hole() {
    let mut copper = Layer::new("F.Cu", LayerKind::Copper, LayerSide::Top);
    copper.apertures.insert(
        10,
        Aperture {
            code: 10,
            shape: ApertureShape::Circle {
                diameter: Nm::new(2_000_000),
            },
        },
    );
    copper.add_object(ObjectKind::Flash, 10, Nm::ZERO, &[point(0, 0)], &[]);
    let mut drill = Layer::new("drill", LayerKind::Drill, LayerSide::None);
    drill.apertures.insert(
        1,
        Aperture {
            code: 1,
            shape: ApertureShape::Circle {
                diameter: Nm::new(800_000),
            },
        },
    );
    drill.add_object(ObjectKind::Flash, 1, Nm::ZERO, &[point(0, 0)], &[]);
    let mut board = Board::new();
    board.push(copper);
    board.push(drill);

    let mut scene = Scene::build(&board);
    let before = geometry(&scene);
    scene.recolour(0, [0.0, 0.0, 1.0, 1.0], [1.0, 1.0, 0.0, 1.0]);
    let cut = &scene.gated_shapes[scene.layers[0].gated_shapes[0].cut.start as usize
        ..scene.layers[0].gated_shapes[0].cut.end as usize];
    let fallback = &scene.gated_shapes[scene.layers[0].gated_shapes[0].fallback.start as usize
        ..scene.layers[0].gated_shapes[0].fallback.end as usize];
    assert_eq!(cut[0].colour, [0.0, 0.0, 1.0, 1.0]);
    assert_eq!(fallback[0].colour, [0.0, 0.0, 1.0, 1.0]);
    assert!((cut[0].hole_radius - 0.4).abs() < 1e-5);
    assert_eq!(cut[0].hole_centre, [0.0, 0.0]);
    assert_eq!(fallback[0].hole_radius, 0.0);
    assert_eq!(scene.bounds, before.5.0);
    assert_eq!(scene.primitive_count(), before.5.1);
}
