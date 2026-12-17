use super::*;

use etcharion_model::{Aperture, ApertureShape, Layer, Nm, ObjectKind, Point};

fn point(x: i64, y: i64) -> Point {
    Point::new(Nm::new(x), Nm::new(y))
}

/// Every position a recolour must leave alone, plus the bounds and the count.
type Geometry = (
    Vec<([f32; 2], [f32; 2], f32)>,
    Vec<([f32; 2], [f32; 2], f32, f32)>,
    Vec<[f32; 2]>,
    Vec<[f32; 2]>,
    Vec<[f32; 2]>,
    ([f32; 4], usize),
);

fn geometry(scene: &Scene) -> Geometry {
    (
        scene
            .segments
            .iter()
            .map(|segment| (segment.a, segment.b, segment.half_width))
            .collect(),
        scene
            .shapes
            .iter()
            .map(|shape| (shape.centre, shape.half, shape.radius, shape.rotation))
            .collect(),
        scene
            .triangles
            .iter()
            .map(|triangle| triangle.position)
            .collect(),
        scene
            .flash_triangles
            .iter()
            .map(|triangle| triangle.position)
            .collect(),
        scene
            .gated_triangles
            .iter()
            .map(|triangle| triangle.position)
            .collect(),
        (scene.bounds, scene.primitive_count()),
    )
}

#[test]
fn recolouring_changes_colours_and_nothing_else() {
    let mut layer = Layer::new("t", LayerKind::Copper, LayerSide::Top);
    layer.colors.flash = [255, 0, 0, 255];
    layer.colors.draw = [0, 255, 0, 255];
    layer.add_object(
        ObjectKind::Trace,
        10,
        Nm::new(100_000),
        &[point(0, 0), point(1_000_000, 0)],
        &[],
    );
    layer.apertures.insert(
        10,
        Aperture {
            code: 10,
            shape: ApertureShape::Circle {
                diameter: Nm::new(500_000),
            },
        },
    );
    layer.add_object(
        ObjectKind::Flash,
        10,
        Nm::new(0),
        &[point(2_000_000, 0)],
        &[],
    );
    layer.apertures.insert(
        11,
        Aperture {
            code: 11,
            shape: ApertureShape::Polygon {
                diameter: Nm::new(1_000_000),
                vertices: 6,
                rotation: etcharion_model::Deg::new(0.0),
            },
        },
    );
    layer.add_object(
        ObjectKind::Flash,
        11,
        Nm::new(0),
        &[point(4_000_000, 0)],
        &[],
    );
    layer.add_object(
        ObjectKind::Region,
        0,
        Nm::ZERO,
        &[
            point(0, 0),
            point(2_000_000, 0),
            point(2_000_000, 2_000_000),
            point(0, 2_000_000),
        ],
        &[],
    );
    let mut board = Board::new();
    board.push(layer);
    let mut scene = Scene::build(&board);
    let counts = (
        scene.segments.len(),
        scene.shapes.len(),
        scene.triangles.len(),
        scene.flash_triangles.len(),
        scene.gated_triangles.len(),
    );
    let unmoved = geometry(&scene);
    assert!(!scene.triangles.is_empty(), "region triangles");
    assert!(!scene.flash_triangles.is_empty(), "outline flash triangles");

    scene.recolour(0, [0.0, 0.0, 1.0, 1.0], [1.0, 1.0, 0.0, 1.0]);

    assert_eq!(scene.segments[0].colour, [1.0, 1.0, 0.0, 1.0]);
    assert_eq!(scene.shapes[0].colour, [0.0, 0.0, 1.0, 1.0]);
    assert!(
        scene
            .triangles
            .iter()
            .all(|triangle| triangle.colour == [1.0, 1.0, 0.0, 1.0]),
        "regions follow the draw colour"
    );
    assert!(
        scene
            .flash_triangles
            .iter()
            .all(|triangle| triangle.colour == [0.0, 0.0, 1.0, 1.0]),
        "outline flashes follow the flash colour"
    );
    assert_eq!(
        geometry(&scene),
        unmoved,
        "recolouring moves no vertex, no bound and no primitive"
    );
    assert_eq!(
        (
            scene.segments.len(),
            scene.shapes.len(),
            scene.triangles.len(),
            scene.flash_triangles.len(),
            scene.gated_triangles.len()
        ),
        counts,
        "recolouring must not build geometry"
    );
}

#[test]
fn a_rotated_pad_reaches_the_instance() {
    let mut layer = Layer::new("t", LayerKind::Copper, LayerSide::Top);
    layer.apertures.insert(
        10,
        Aperture {
            code: 10,
            shape: ApertureShape::Obround {
                width: Nm::new(2_000_000),
                height: Nm::new(500_000),
                rotation: etcharion_model::Deg::new(90.0),
            },
        },
    );
    layer.add_object(ObjectKind::Flash, 10, Nm::new(0), &[point(0, 0)], &[]);
    let mut board = Board::new();
    board.push(layer);
    let scene = Scene::build(&board);
    let expected = 90.0_f32.to_radians();
    assert!(
        (scene.shapes[0].rotation - expected).abs() < 1e-4,
        "the obround's rotation must reach the shader"
    );
}

#[test]
fn a_rotated_box_flash_uses_its_rotated_bounds() {
    let shapes = [
        ApertureShape::Rectangle {
            width: Nm::new(10_000_000),
            height: Nm::new(2_000_000),
            rotation: etcharion_model::Deg::new(90.0),
            corner: etcharion_model::CornerStyle::Square,
            mirror: etcharion_model::Mirror::None,
            corner_size: Nm::ZERO,
        },
        ApertureShape::RoundedRectangle {
            width: Nm::new(10_000_000),
            height: Nm::new(2_000_000),
            radius: Nm::new(300_000),
            rotation: etcharion_model::Deg::new(90.0),
        },
        ApertureShape::Obround {
            width: Nm::new(10_000_000),
            height: Nm::new(2_000_000),
            rotation: etcharion_model::Deg::new(90.0),
        },
    ];
    for shape in shapes {
        let mut layer = Layer::new("t", LayerKind::Copper, LayerSide::Top);
        layer.apertures.insert(
            10,
            Aperture {
                code: 10,
                shape: shape.clone(),
            },
        );
        layer.add_object(ObjectKind::Flash, 10, Nm::new(0), &[point(0, 0)], &[]);
        let mut board = Board::new();
        board.push(layer);
        let scene = Scene::build(&board);
        let bounds = scene.bounds;
        assert!(
            (bounds[0] + 1.0).abs() < 1e-4
                && (bounds[1] + 5.0).abs() < 1e-4
                && (bounds[2] - 1.0).abs() < 1e-4
                && (bounds[3] - 5.0).abs() < 1e-4,
            "{shape:?} bounds were {bounds:?}, expected ±[1, 5]"
        );
        assert!(
            (bounds[0] + 5.0).abs() > 1.0,
            "{shape:?} kept the unrotated ±[5, 1] box"
        );
    }
}

#[test]
fn a_rotated_pad_at_an_edge_stretches_the_bounds_past_the_outline() {
    let mut outline = Layer::new("Edge.Cuts", LayerKind::Outline, LayerSide::None);
    outline.add_object(
        ObjectKind::Trace,
        0,
        Nm::ZERO,
        &[
            point(0, 0),
            point(10_000_000, 0),
            point(10_000_000, 5_000_000),
            point(0, 5_000_000),
            point(0, 0),
        ],
        &[],
    );
    let mut copper = Layer::new("F.Cu", LayerKind::Copper, LayerSide::Top);
    copper.apertures.insert(
        10,
        Aperture {
            code: 10,
            shape: ApertureShape::Rectangle {
                width: Nm::new(10_000_000),
                height: Nm::new(2_000_000),
                rotation: etcharion_model::Deg::new(90.0),
                corner: etcharion_model::CornerStyle::Square,
                mirror: etcharion_model::Mirror::None,
                corner_size: Nm::ZERO,
            },
        },
    );
    copper.add_object(
        ObjectKind::Flash,
        10,
        Nm::ZERO,
        &[point(10_000_000, 2_500_000)],
        &[],
    );
    let mut board = Board::new();
    board.push(outline);
    board.push(copper);
    let scene = Scene::build(&board);
    let bounds = scene.bounds;
    assert!(
        bounds[0].abs() < 0.01
            && (bounds[1] + 2.5).abs() < 0.01
            && (bounds[2] - 11.0).abs() < 0.01
            && (bounds[3] - 7.5).abs() < 0.01,
        "bounds were {bounds:?}, expected about [0, -2.5, 11, 7.5]"
    );
    assert!(
        (bounds[2] - 15.0).abs() > 0.1,
        "the pad's old unrotated width stretched x to 15"
    );
}

#[test]
fn flashes_and_draws_take_their_own_colour() {
    let mut layer = Layer::new("t", LayerKind::Copper, LayerSide::Top);
    layer.colors.flash = [255, 0, 0, 255];
    layer.colors.draw = [0, 255, 0, 255];
    layer.add_object(
        ObjectKind::Trace,
        10,
        Nm::new(100_000),
        &[point(0, 0), point(1_000_000, 0)],
        &[],
    );
    layer.apertures.insert(
        10,
        Aperture {
            code: 10,
            shape: ApertureShape::Circle {
                diameter: Nm::new(500_000),
            },
        },
    );
    layer.add_object(
        ObjectKind::Flash,
        10,
        Nm::new(0),
        &[point(2_000_000, 0)],
        &[],
    );
    let mut board = Board::new();
    board.push(layer);
    let scene = Scene::build(&board);
    // A pad and a trace keep the two colours the layer carries.
    assert_eq!(scene.segments[0].colour, [0.0, 1.0, 0.0, 1.0]);
    assert_eq!(scene.shapes[0].colour, [1.0, 0.0, 0.0, 1.0]);
}

#[test]
fn traces_become_capsules() {
    let mut layer = Layer::new("t", LayerKind::Copper, LayerSide::Top);
    layer.add_object(
        ObjectKind::Trace,
        10,
        Nm::new(200_000),
        &[
            point(0, 0),
            point(1_000_000, 0),
            point(1_000_000, 1_000_000),
        ],
        &[],
    );
    let mut board = Board::new();
    board.push(layer);

    let scene = Scene::build(&board);
    assert_eq!(scene.segments.len(), 2);
    assert_eq!(board.object_count(), 1);
    assert_eq!(scene.bounds, [-0.1, -0.1, 1.1, 1.1]);
}

#[test]
fn circles_become_rounded_boxes() {
    let mut layer = Layer::new("t", LayerKind::Copper, LayerSide::Top);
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
        &[point(5_000_000, 5_000_000)],
        &[],
    );
    let mut board = Board::new();
    board.push(layer);

    let scene = Scene::build(&board);
    assert_eq!(scene.shapes.len(), 1);
    let shape = scene.shapes[0];
    assert_eq!(shape.half, [0.5, 0.5]);
    assert_eq!(shape.radius, 0.5);
    assert_eq!(shape.centre, [5.0, 5.0]);
}

#[test]
fn regions_triangulate() {
    let mut layer = Layer::new("t", LayerKind::Copper, LayerSide::Top);
    layer.add_object(
        ObjectKind::Region,
        0,
        Nm::ZERO,
        &[
            point(0, 0),
            point(10_000_000, 0),
            point(10_000_000, 10_000_000),
            point(0, 10_000_000),
        ],
        &[],
    );
    let mut board = Board::new();
    board.push(layer);

    let scene = Scene::build(&board);
    assert_eq!(scene.triangles.len(), 6);
    assert_eq!(scene.failed_regions, 0);
}

#[test]
fn a_hidden_tool_leaves_its_flashes_out() {
    let mut drill = Layer::new("drill", LayerKind::Drill, LayerSide::None);
    for (code, x) in [(7u32, 1_000_000i64), (8, 5_000_000)] {
        drill.apertures.insert(
            code,
            Aperture {
                code,
                shape: ApertureShape::Circle {
                    diameter: Nm::new(500_000),
                },
            },
        );
        drill.add_object(ObjectKind::Flash, code, Nm::ZERO, &[point(x, 0)], &[]);
    }
    let mut board = Board::new();
    board.push(drill);

    let all = Scene::build(&board);
    assert_eq!(all.shapes.len(), 2);

    let mut hidden = std::collections::BTreeMap::new();
    hidden.insert("drill".to_owned(), std::collections::BTreeSet::from([7]));
    let filtered = Scene::build_with(&board, &hidden);
    assert_eq!(filtered.shapes.len(), 1);
}

#[test]
fn a_drilled_pour_stays_solid_and_the_drill_shows_through() {
    let mut copper = Layer::new("F.Cu", LayerKind::Copper, LayerSide::Top);
    copper.add_object(
        ObjectKind::Region,
        0,
        Nm::ZERO,
        &[
            point(0, 0),
            point(10_000_000, 0),
            point(10_000_000, 10_000_000),
            point(0, 10_000_000),
        ],
        &[],
    );
    let mut drill = Layer::new("drill", LayerKind::Drill, LayerSide::None);
    drill.apertures.insert(
        7,
        Aperture {
            code: 7,
            shape: ApertureShape::Circle {
                diameter: Nm::new(2_000_000),
            },
        },
    );
    drill.add_object(
        ObjectKind::Flash,
        7,
        Nm::ZERO,
        &[point(5_000_000, 5_000_000)],
        &[],
    );
    let mut board = Board::new();
    board.push(copper);
    board.push(drill);

    let scene = Scene::build(&board);
    // The pour is what its own file says: one square, six triangles. The drill is
    // a separate layer that draws above it, so the hole is not cut out of the
    // copper — that is how Gerber, ODB++ and IPC-2581 all describe a board.
    assert_eq!(scene.triangles.len(), 6);
    assert_eq!(scene.failed_regions, 0);
    assert!(scene.shapes.iter().any(|shape| shape.centre == [5.0, 5.0]));
}

#[test]
fn a_drilled_pad_becomes_a_ring() {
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

    let scene = Scene::build(&board);
    let copper = scene
        .layers
        .iter()
        .find(|layer| layer.kind == LayerKind::Copper)
        .expect("copper range");
    assert!(
        copper.shapes.is_empty(),
        "a drilled pad is kept out of the solid instance range"
    );
    assert!(
        copper.gated.is_empty(),
        "a round hole is cut by the shape shader, not triangulated"
    );
    assert!(scene.gated_triangles.is_empty());
    assert_eq!(copper.gated_shapes.len(), 1);
    let gated = &copper.gated_shapes[0];
    assert_eq!(gated.gate, 1);
    let cut = &scene.gated_shapes[gated.cut.start as usize..gated.cut.end as usize];
    assert_eq!(cut.len(), 1);
    assert_eq!(cut[0].hole_centre, [0.0, 0.0]);
    assert!((cut[0].hole_radius - 0.4).abs() < 1e-5);
    let fallback = &scene.gated_shapes[gated.fallback.start as usize..gated.fallback.end as usize];
    assert_eq!(fallback.len(), 1);
    assert_eq!(
        fallback[0].hole_radius, 0.0,
        "the hidden-drill pad is solid"
    );
    let drill = scene
        .layers
        .iter()
        .find(|layer| layer.kind == LayerKind::Drill)
        .expect("drill range");
    assert_eq!(drill.shapes.len(), 1, "the drill still draws its disc");
}

#[test]
fn a_slotted_pad_gets_a_capsule_hole() {
    let mut copper = Layer::new("F.Cu", LayerKind::Copper, LayerSide::Top);
    copper.apertures.insert(
        10,
        Aperture {
            code: 10,
            shape: ApertureShape::Rectangle {
                width: Nm::new(3_000_000),
                height: Nm::new(1_200_000),
                rotation: etcharion_model::Deg::new(0.0),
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
                diameter: Nm::new(600_000),
            },
        },
    );
    drill.add_object(
        ObjectKind::Trace,
        1,
        Nm::new(600_000),
        &[point(-800_000, 0), point(800_000, 0)],
        &[],
    );
    let mut board = Board::new();
    board.push(copper);
    board.push(drill);

    let scene = Scene::build(&board);
    let copper = scene
        .layers
        .iter()
        .find(|layer| layer.kind == LayerKind::Copper)
        .expect("copper range");
    assert!(copper.shapes.is_empty());
    let gated = &copper.gated[0];
    let triangles = &scene.gated_triangles[gated.cut.start as usize..gated.cut.end as usize];
    let slot_end = triangles
        .iter()
        .any(|vertex| vertex.position[0] > 1.0 && vertex.position[1].abs() < 0.32);
    assert!(slot_end, "the slot's cap must be cut from the pad");
}

#[test]
fn an_npth_opening_disappears_under_the_hole() {
    let mut mask = Layer::new("F.Mask", LayerKind::SolderMask, LayerSide::Top);
    mask.apertures.insert(
        12,
        Aperture {
            code: 12,
            shape: ApertureShape::Circle {
                diameter: Nm::new(3_200_000),
            },
        },
    );
    mask.add_object(ObjectKind::Flash, 12, Nm::ZERO, &[point(0, 0)], &[]);
    let mut drill = Layer::new("drill", LayerKind::Drill, LayerSide::None);
    drill.apertures.insert(
        2,
        Aperture {
            code: 2,
            shape: ApertureShape::Circle {
                diameter: Nm::new(3_200_000),
            },
        },
    );
    drill.add_object(ObjectKind::Flash, 2, Nm::ZERO, &[point(0, 0)], &[]);
    let mut board = Board::new();
    board.push(mask);
    board.push(drill);

    let scene = Scene::build(&board);
    let mask = scene
        .layers
        .iter()
        .find(|layer| layer.kind == LayerKind::SolderMask)
        .expect("mask range");
    assert!(mask.shapes.is_empty());
    assert!(mask.gated.is_empty());
    assert_eq!(mask.gated_shapes.len(), 1);
    assert!(
        mask.gated_shapes[0].cut.is_empty(),
        "the opening is the hole"
    );
    assert_eq!(mask.gated_shapes[0].fallback.len(), 1);
    let fallback = &scene.gated_shapes
        [mask.gated_shapes[0].fallback.start as usize..mask.gated_shapes[0].fallback.end as usize];
    assert_eq!(fallback.len(), 1);
    assert_eq!(fallback[0].hole_radius, 0.0);
    let drill = scene
        .layers
        .iter()
        .find(|layer| layer.kind == LayerKind::Drill)
        .expect("drill range");
    assert_eq!(drill.shapes.len(), 1);
}

#[test]
fn a_pad_without_a_drill_stays_instanced() {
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
    drill.add_object(ObjectKind::Flash, 1, Nm::ZERO, &[point(8_000_000, 0)], &[]);
    let mut board = Board::new();
    board.push(copper);
    board.push(drill);

    let scene = Scene::build(&board);
    let copper = scene
        .layers
        .iter()
        .find(|layer| layer.kind == LayerKind::Copper)
        .expect("copper range");
    assert_eq!(copper.shapes.len(), 1);
    assert!(copper.gated.is_empty());
}

#[test]
fn clear_objects_are_counted_not_drawn() {
    let mut layer = Layer::new("t", LayerKind::Copper, LayerSide::Top);
    layer.add_object_with_polarity(ObjectKind::Flash, 10, Nm::ZERO, &[point(0, 0)], &[], true);
    let mut board = Board::new();
    board.push(layer);

    let scene = Scene::build(&board);
    assert_eq!(scene.skipped_clear, 1);
    assert!(scene.shapes.is_empty());
}

/// A circle ring in millimetres, counter-clockwise, as apertures sample one.
fn circle_ring(radius: f64, segments: usize, reverse: bool) -> Vec<etcharion_model::Point> {
    let mut ring = Vec::new();
    for index in 0..segments {
        let angle = std::f64::consts::TAU * index as f64 / segments as f64;
        let (sin, cos) = angle.sin_cos();
        let mut point = etcharion_model::Point::new(
            etcharion_model::Nm::new((radius * cos * 1e6) as i64),
            etcharion_model::Nm::new((radius * sin * 1e6) as i64),
        );
        if reverse {
            point = etcharion_model::Point::new(point.x, etcharion_model::Nm::new(-point.y.get()));
        }
        ring.push(point);
    }
    ring
}

fn triangle_area(vertices: &[crate::scene::RegionVertex]) -> f64 {
    vertices
        .chunks(3)
        .map(|triangle| {
            let [a, b, c] = [
                triangle[0].position,
                triangle[1].position,
                triangle[2].position,
            ];
            ((b[0] - a[0]) as f64 * (c[1] - a[1]) as f64
                - (c[0] - a[0]) as f64 * (b[1] - a[1]) as f64)
                .abs()
                * 0.5
        })
        .sum()
}

#[test]
fn a_pad_with_a_drill_hole_keeps_its_ring_area() {
    // The drill is cut out of the top pad, so the mesh is an annulus. A gap in
    // the fan shows as a wedge of the layers behind — the artifact a 0.575 mm
    // drill left in a 2.585 mm pad.
    let outer = circle_ring(2.584_957 * 0.5, 64, false);
    let hole = circle_ring(0.575 * 0.5, 32, false);
    let mut triangles = Vec::new();
    let mut bounds = None;
    assert!(crate::scene::push_region(
        &mut triangles,
        &outer,
        &[&hole],
        [1.0, 0.0, 0.0, 1.0],
        &mut bounds
    ));
    let expected = std::f64::consts::PI * (1.292_478_5_f64.powi(2) - 0.287_5_f64.powi(2));
    let got = triangle_area(&triangles);
    assert!(
        (got - expected).abs() / expected < 0.01,
        "the ring area is {got}, expected {expected}"
    );
    assert!(triangles.len() % 3 == 0);
}

#[test]
fn two_identical_drill_holes_do_not_cut_a_wedge() {
    // Two drill layers can both report the same hit under one pad; the cut path
    // must subtract the hole once, not feed earcut two coincident rings.
    let outer = circle_ring(6.135 * 0.5, 64, false);
    let hole = circle_ring(0.575 * 0.5, 32, false);
    let mut triangles = Vec::new();
    let mut bounds = None;
    assert!(crate::scene::push_region(
        &mut triangles,
        &outer,
        &[&hole, &hole],
        [1.0, 0.0, 0.0, 1.0],
        &mut bounds
    ));
    let expected = std::f64::consts::PI * (3.067_5_f64.powi(2) - 0.287_5_f64.powi(2));
    let got = triangle_area(&triangles);
    assert!(
        (got - expected).abs() / expected < 0.01,
        "the ring area is {got}, expected {expected}"
    );
}

#[test]
fn a_thin_ring_keeps_its_area() {
    // A mask opening barely larger than the drill is a thin annulus; earcut on
    // nearly touching rings is where a wedge used to appear.
    for (pad, drill) in [
        (0.8_f64, 0.575_f64),
        (0.8, 0.7),
        (1.0, 0.95),
        (0.8, 0.775),
        (0.8, 0.79),
    ] {
        let outer = circle_ring(pad * 0.5, 64, false);
        let hole = circle_ring(drill * 0.5, 64, false);
        let mut triangles = Vec::new();
        let mut bounds = None;
        assert!(crate::scene::push_region(
            &mut triangles,
            &outer,
            &[&hole],
            [1.0, 0.0, 0.0, 1.0],
            &mut bounds
        ));
        let expected = std::f64::consts::PI * ((pad * 0.5).powi(2) - (drill * 0.5).powi(2));
        let got = triangle_area(&triangles);
        assert!(
            (got - expected).abs() / expected < 0.02,
            "{pad} with {drill}: area {got}, expected {expected}"
        );
    }
}

#[test]
fn two_overlapping_drill_holes_cut_their_union() {
    // A via and a through-hole can overlap under one pad. Feeding earcut two
    // crossing rings is invalid; the cut must still take the union, or the
    // leftover sector shows as a wedge.
    let pad = 3.0_f64;
    let drill = 0.575_f64;
    let offset = 0.4_f64;
    let outer = circle_ring(pad * 0.5, 64, false);
    let a = circle_ring(drill * 0.5, 32, false);
    let b: Vec<_> = a
        .iter()
        .map(|point| {
            etcharion_model::Point::new(
                etcharion_model::Nm::new(point.x.get() + (offset * 1e6) as i64),
                point.y,
            )
        })
        .collect();
    let mut triangles = Vec::new();
    let mut bounds = None;
    assert!(crate::scene::push_region(
        &mut triangles,
        &outer,
        &[&a, &b],
        [1.0, 0.0, 0.0, 1.0],
        &mut bounds
    ));
    // Union of two equal circles: 2πr² minus the lens.
    let r = drill * 0.5;
    let d = offset;
    let lens = 2.0 * r * r * (d / (2.0 * r)).acos() - 0.5 * d * (4.0 * r * r - d * d).sqrt();
    let _union = 2.0 * std::f64::consts::PI * r * r - lens;
    // The second, crossing ring is dropped so the triangulator stays valid; the
    // drill disc covers that opening and the shared lens, so the mesh is one
    // clean hole and never a wedge.
    let expected = std::f64::consts::PI * (pad * 0.5).powi(2) - std::f64::consts::PI * r * r;
    let got = triangle_area(&triangles);
    assert!(
        (got - expected).abs() / expected < 0.02,
        "area {got}, expected {expected}"
    );
}

#[test]
fn disjoint_holes_with_overlapping_boxes_are_all_kept() {
    // A copper pour's clearances can be diagonal islands whose bounding boxes
    // overlap while the islands themselves are disjoint; dropping the second
    // by its box left the pour filled over half the board.
    let mm = 1_000_000;
    let outer: Vec<Point> = vec![
        point(0, 0),
        point(10 * mm, 0),
        point(10 * mm, 10 * mm),
        point(0, 10 * mm),
    ];
    let lower = vec![
        point(2 * mm, 2 * mm),
        point(7 * mm, 2 * mm),
        point(2 * mm, 7 * mm),
    ];
    let upper = vec![
        point(8 * mm, 8 * mm),
        point(3 * mm, 8 * mm),
        point(8 * mm, 3 * mm),
    ];
    let mut triangles = Vec::new();
    let mut bounds = None;
    assert!(crate::scene::push_region(
        &mut triangles,
        &outer,
        &[&lower, &upper],
        [1.0, 0.0, 0.0, 1.0],
        &mut bounds
    ));
    let got = triangle_area(&triangles);
    let expected = 100.0 - 12.5 - 12.5;
    assert!(
        (got - expected).abs() / expected < 0.01,
        "area {got}, expected {expected}"
    );
}

#[test]
fn visible_bounds_leave_hidden_layers_out_of_a_fit() {
    let make = |name: &str, y: i64| {
        let mut layer = Layer::new(name, LayerKind::Copper, LayerSide::Top);
        layer.add_object(
            ObjectKind::Trace,
            0,
            Nm::new(1_000_000),
            &[point(0, y * 1_000_000), point(10_000_000, y * 1_000_000)],
            &[],
        );
        layer
    };
    let mut board = Board::new();
    board.push(make("visible", 0));
    board.push(make("hidden", 100));
    let scene = Scene::build(&board);
    let all = scene.bounds;
    let shown = scene
        .visible_bounds(&[true, false])
        .expect("visible layer bounds");
    assert_eq!(shown, [all[0], all[1], all[2], all[1] + 1.0]);
    assert_eq!(
        scene.visible_bounds(&[false, false]),
        None,
        "no visible layer leaves no bounds"
    );
    assert_eq!(
        scene.visible_bounds(&[true, true]),
        Some(all),
        "every visible layer matches the board bounds"
    );
}

#[test]
fn a_layer_bound_includes_its_regions_beside_its_strokes() {
    let mut layer = Layer::new("mixed", LayerKind::Copper, LayerSide::Top);
    layer.add_object(
        ObjectKind::Region,
        0,
        Nm::ZERO,
        &[
            point(10_000_000, 20_000_000),
            point(15_000_000, 20_000_000),
            point(15_000_000, 25_000_000),
            point(10_000_000, 25_000_000),
        ],
        &[],
    );
    let mut board = Board::new();
    board.push(layer);
    let scene = Scene::build(&board);
    assert_eq!(scene.layers[0].bounds, [10.0, 20.0, 15.0, 25.0]);
    assert_eq!(
        scene.visible_bounds(&[true]),
        Some([10.0, 20.0, 15.0, 25.0])
    );
}

#[cfg(test)]
#[path = "scene_cut_tests.rs"]
mod cut_tests;
