//! Hit-testing regressions: picking, snapping and cycling.

use super::*;
use etcharion_model::{ApertureShape, Layer, LayerKind, LayerSide, Nm, ObjectKind};

fn point(x: i64, y: i64) -> Point {
    Point::new(Nm::new(x), Nm::new(y))
}

fn board_with(objects: impl FnOnce(&mut Layer)) -> Board {
    let mut layer = Layer::new("t", LayerKind::Copper, LayerSide::Top);
    objects(&mut layer);
    let mut board = Board::new();
    board.push(layer);
    board
}

#[test]
fn a_trace_is_picked_near_its_axis() {
    let board = board_with(|layer| {
        layer.add_object(
            ObjectKind::Trace,
            10,
            Nm::new(200_000),
            &[point(0, 0), point(10_000_000, 0)],
            &[],
        );
    });
    let index = PickIndex::build(&board);
    let visible = [true];

    assert!(
        index
            .pick(&board, point(5_000_000, 0), 10_000, &visible)
            .is_some()
    );
    assert!(
        index
            .pick(&board, point(5_000_000, 105_000), 10_000, &visible)
            .is_some()
    );
    assert!(
        index
            .pick(&board, point(5_000_000, 500_000), 10_000, &visible)
            .is_none()
    );
}

#[test]
fn a_flash_is_picked_inside_its_aperture() {
    let board = board_with(|layer| {
        layer.apertures.insert(
            10,
            etcharion_model::Aperture {
                code: 10,
                shape: ApertureShape::Circle {
                    diameter: Nm::new(2_000_000),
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
    });
    let index = PickIndex::build(&board);
    let visible = [true];

    assert!(
        index
            .pick(&board, point(5_500_000, 5_000_000), 0, &visible)
            .is_some()
    );
    assert!(
        index
            .pick(&board, point(8_000_000, 5_000_000), 0, &visible)
            .is_none()
    );
}

#[test]
fn a_rotated_obround_is_picked_along_its_turned_axis() {
    let board = board_with(|layer| {
        layer.apertures.insert(
            10,
            etcharion_model::Aperture {
                code: 10,
                shape: ApertureShape::Obround {
                    width: Nm::new(1_550_000),
                    height: Nm::new(350_000),
                    rotation: etcharion_model::Deg::new(90.0),
                },
            },
        );
        layer.apertures.insert(
            11,
            etcharion_model::Aperture {
                code: 11,
                shape: ApertureShape::Obround {
                    width: Nm::new(550_000),
                    height: Nm::new(350_000),
                    rotation: etcharion_model::Deg::new(90.0),
                },
            },
        );
        // The second pad sits beside the first's unrotated box but not its
        // turned one: clicking the first along its tall side must win.
        layer.add_object(ObjectKind::Flash, 10, Nm::ZERO, &[Point::ORIGIN], &[]);
        layer.add_object(
            ObjectKind::Flash,
            11,
            Nm::ZERO,
            &[point(700_000, 600_000)],
            &[],
        );
    });
    let index = PickIndex::build(&board);
    let visible = [true];
    let hit = index
        .pick(&board, point(0, 600_000), 0, &visible)
        .expect("the tall side of the rotated pad");
    assert_eq!(hit.object, 0);
    assert!(
        index.pick(&board, point(600_000, 0), 0, &visible).is_none(),
        "the rotated pad is narrow along its old width"
    );
}

#[test]
fn a_region_is_picked_inside_its_outline() {
    let board = board_with(|layer| {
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
    });
    let index = PickIndex::build(&board);
    let visible = [true];

    assert!(
        index
            .pick(&board, point(5_000_000, 5_000_000), 0, &visible)
            .is_some()
    );
    assert!(
        index
            .pick(&board, point(15_000_000, 5_000_000), 0, &visible)
            .is_none()
    );
}

#[test]
fn hidden_layers_are_not_picked() {
    let board = board_with(|layer| {
        layer.apertures.insert(
            10,
            etcharion_model::Aperture {
                code: 10,
                shape: ApertureShape::Circle {
                    diameter: Nm::new(1_000_000),
                },
            },
        );
        layer.add_object(ObjectKind::Flash, 10, Nm::ZERO, &[point(0, 0)], &[]);
    });
    let index = PickIndex::build(&board);
    assert_eq!(index.len(), 1);
    assert!(index.pick(&board, point(0, 0), 0, &[false]).is_none());
}

#[test]
fn the_smallest_candidate_wins() {
    let board = board_with(|layer| {
        layer.apertures.insert(
            10,
            etcharion_model::Aperture {
                code: 10,
                shape: ApertureShape::Circle {
                    diameter: Nm::new(1_000_000),
                },
            },
        );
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
        layer.add_object(
            ObjectKind::Flash,
            10,
            Nm::ZERO,
            &[point(5_000_000, 5_000_000)],
            &[],
        );
    });
    let index = PickIndex::build(&board);
    let hit = index
        .pick(&board, point(5_000_000, 5_000_000), 0, &[true])
        .unwrap();
    assert_eq!(hit.object, 1, "the small flash should win over the pour");
}

#[test]
fn a_pad_wins_the_snap_over_a_nearby_trace() {
    use etcharion_model::{Aperture, ObjectKind};

    let board = board_with(|layer| {
        layer.apertures.insert(
            10,
            Aperture {
                code: 10,
                shape: ApertureShape::Circle {
                    diameter: Nm::new(2_000_000),
                },
            },
        );
        layer.add_object(
            ObjectKind::Flash,
            10,
            Nm::ZERO,
            &[point(1_000_000, 1_000_000)],
            &[],
        );
        layer.add_object(
            ObjectKind::Trace,
            0,
            Nm::new(100_000),
            &[point(0, 0), point(0, 2_000_000)],
            &[],
        );
    });
    let index = PickIndex::build(&board);
    let snap = index
        .nearest_snap(&board, point(1_050_000, 1_000_000), 300_000, &[true])
        .expect("snap");
    assert_eq!(
        board.layers[snap.hit.layer].objects[snap.hit.object].kind,
        ObjectKind::Flash
    );
    assert_eq!(snap.point, point(1_000_000, 1_000_000));
    assert_eq!(snap.kind, SnapKind::Vertex);
}

#[test]
fn a_trace_axis_is_a_snap_target_away_from_its_ends() {
    let board = board_with(|layer| {
        layer.add_object(
            ObjectKind::Trace,
            0,
            Nm::new(100_000),
            &[point(0, 0), point(10_000_000, 0)],
            &[],
        );
    });
    let index = PickIndex::build(&board);
    let snap = index
        .nearest_snap(&board, point(5_000_000, 300_000), 500_000, &[true])
        .expect("snap");
    assert_eq!(snap.point, point(5_000_000, 0));
    assert_eq!(snap.kind, SnapKind::Edge);
}

#[test]
fn a_region_ring_snaps_on_its_closing_edge() {
    let board = board_with(|layer| {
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
    });
    let index = PickIndex::build(&board);
    let snap = index
        .nearest_snap(&board, point(5_000_000, 200_000), 500_000, &[true])
        .expect("snap");
    assert_eq!(snap.point, point(5_000_000, 0));
    assert_eq!(snap.kind, SnapKind::Edge);

    // The closing segment runs from the last vertex back to the first, so a
    // point near the left edge must find it rather than fall through.
    let snap = index
        .nearest_snap(&board, point(200_000, 5_000_000), 500_000, &[true])
        .expect("snap");
    assert_eq!(snap.point, point(0, 5_000_000));
}

#[test]
fn cycling_follows_the_stack_the_board_is_drawn_in() {
    let board = {
        let aperture = etcharion_model::Aperture {
            code: 10,
            shape: ApertureShape::Circle {
                diameter: Nm::new(1_000_000),
            },
        };
        let mut mask = Layer::new("F.Mask", LayerKind::SolderMask, LayerSide::Top);
        mask.apertures.insert(10, aperture.clone());
        mask.add_object(ObjectKind::Flash, 10, Nm::ZERO, &[point(0, 0)], &[]);
        let mut copper = Layer::new("F.Cu", LayerKind::Copper, LayerSide::Top);
        copper.apertures.insert(10, aperture);
        copper.add_object(
            ObjectKind::Trace,
            0,
            Nm::new(100_000),
            &[point(-2_000_000, 0), point(2_000_000, 0)],
            &[],
        );
        copper.add_object(ObjectKind::Flash, 10, Nm::ZERO, &[point(0, 0)], &[]);
        let mut board = Board::new();
        board.push(mask);
        board.push(copper);
        board
    };
    let index = PickIndex::build(&board);
    let hits = index.pick_all(&board, point(0, 0), 100_000, &[true, true]);
    assert_eq!(hits.len(), 3);
    // The mask is drawn over the copper, so the mask opening is the first
    // click; inside the copper layer the pad beats the trace under it.
    assert_eq!(board.layers[hits[0].layer].kind(), LayerKind::SolderMask);
    assert_eq!(
        board.layers[hits[1].layer].objects[hits[1].object].kind,
        ObjectKind::Flash,
        "the copper pad comes before the trace under it"
    );
    assert_eq!(
        board.layers[hits[2].layer].objects[hits[2].object].kind,
        ObjectKind::Trace
    );
    let ranks = hits
        .iter()
        .map(|hit| board.layers[hit.layer].ty.render_rank())
        .collect::<Vec<_>>();
    let mut sorted = ranks.clone();
    sorted.sort_unstable();
    assert_eq!(ranks, sorted, "the click order is the stack order");
    assert_eq!(
        index.rank(&board, hits[0]).0,
        board.layers[hits[0].layer].ty.render_rank()
    );
}

#[test]
fn a_region_hits_near_its_top_edge() {
    let board = board_with(|layer| {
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
    });
    let index = PickIndex::build(&board);
    // A ray-cast that clamps a negative edge slope to a tiny positive value
    // used to miss the whole upper half of a ring like this one.
    for y in [9_000_000, 9_900_000, 9_999_000] {
        assert!(
            index
                .pick(&board, point(5_000_000, y), 0, &[true])
                .is_some(),
            "y={y}"
        );
    }
}

#[test]
fn an_outline_flash_hits_near_its_top_edge() {
    let board = board_with(|layer| {
        layer.apertures.insert(
            10,
            etcharion_model::Aperture {
                code: 10,
                shape: ApertureShape::Outline {
                    points: vec![
                        point(-500_000, -500_000),
                        point(500_000, -500_000),
                        point(500_000, 500_000),
                        point(-500_000, 500_000),
                    ],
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
    });
    let index = PickIndex::build(&board);
    assert!(
        index
            .pick(&board, point(5_000_000, 5_499_000), 0, &[true])
            .is_some()
    );
}

#[test]
fn the_top_copper_layer_wins_over_the_inner_one() {
    let mut top = Layer::new("F.Cu", LayerKind::Copper, LayerSide::Top);
    let mut inner = Layer::new("In1.Cu", LayerKind::Copper, LayerSide::Inner);
    for layer in [&mut top, &mut inner] {
        layer.apertures.insert(
            10,
            etcharion_model::Aperture {
                code: 10,
                shape: ApertureShape::Circle {
                    diameter: Nm::new(2_000_000),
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
    }
    let mut board = Board::new();
    // Inner first on purpose: the layer order must not decide the pick.
    board.push(inner);
    board.push(top);

    let index = PickIndex::build(&board);
    let visible = [true, true];
    let hit = index
        .pick(&board, point(5_000_000, 5_000_000), 0, &visible)
        .expect("hit");
    assert_eq!(
        board.layers[hit.layer].side,
        LayerSide::Top,
        "the top pad is the first click"
    );

    let order = index.pick_all(&board, point(5_000_000, 5_000_000), 0, &visible);
    assert_eq!(order.len(), 2);
    assert_eq!(board.layers[order[0].layer].side, LayerSide::Top);
    assert_eq!(board.layers[order[1].layer].side, LayerSide::Inner);
}

#[test]
fn a_snap_ignores_hidden_layers() {
    let board = board_with(|layer| {
        layer.add_object(ObjectKind::Flash, 10, Nm::ZERO, &[point(0, 0)], &[]);
    });
    let index = PickIndex::build(&board);
    assert!(
        index
            .nearest_snap(&board, point(50_000, 0), 100_000, &[false])
            .is_none()
    );
}

#[test]
fn the_layer_drawn_on_top_is_the_first_click() {
    let mut mask = Layer::new("F.Mask", LayerKind::SolderMask, LayerSide::Top);
    mask.apertures.insert(
        2,
        etcharion_model::Aperture {
            code: 2,
            shape: ApertureShape::Circle {
                diameter: Nm::new(2_200_000),
            },
        },
    );
    mask.add_object(
        ObjectKind::Flash,
        2,
        Nm::ZERO,
        &[point(5_000_000, 5_000_000)],
        &[],
    );
    let mut copper = Layer::new("F.Cu", LayerKind::Copper, LayerSide::Top);
    copper.apertures.insert(
        1,
        etcharion_model::Aperture {
            code: 1,
            shape: ApertureShape::Circle {
                diameter: Nm::new(2_000_000),
            },
        },
    );
    copper.add_object(
        ObjectKind::Flash,
        1,
        Nm::ZERO,
        &[point(5_000_000, 5_000_000)],
        &[],
    );
    let mut board = Board::new();
    // Mask first, as a Gerber directory sorts it: the old tie-break let the
    // iteration order decide.
    board.push(mask);
    board.push(copper);

    let index = PickIndex::build(&board);
    let hit = index
        .pick(&board, point(5_000_000, 5_000_000), 100_000, &[true, true])
        .expect("hit");
    // The mask is painted over the copper, so a click takes the mask: the stack
    // decides the painting and the picking alike.
    assert_eq!(board.layers[hit.layer].kind(), LayerKind::SolderMask);
}

#[test]
fn a_pad_on_a_trace_is_picked_first() {
    use etcharion_model::{Aperture, ObjectKind};

    let board = board_with(|layer| {
        layer.apertures.insert(
            10,
            Aperture {
                code: 10,
                shape: ApertureShape::Circle {
                    diameter: Nm::new(2_000_000),
                },
            },
        );
        layer.add_object(
            ObjectKind::Trace,
            0,
            Nm::new(100_000),
            &[point(-2_000_000, 0), point(2_000_000, 0)],
            &[],
        );
        layer.add_object(ObjectKind::Flash, 10, Nm::ZERO, &[point(0, 0)], &[]);
    });
    let index = PickIndex::build(&board);
    let hit = index
        .pick(&board, point(0, 0), 100_000, &[true])
        .expect("hit");
    assert_eq!(
        board.layers[hit.layer].objects[hit.object].kind,
        ObjectKind::Flash
    );
}

#[test]
fn remapping_layers_after_a_stack_move_keeps_the_hit_on_its_object() {
    let mut top = Layer::new("top", LayerKind::Copper, LayerSide::Top);
    top.apertures.insert(
        1,
        etcharion_model::Aperture {
            code: 1,
            shape: ApertureShape::Circle {
                diameter: Nm::new(1_000_000),
            },
        },
    );
    top.add_object(ObjectKind::Flash, 1, Nm::ZERO, &[point(2_000_000, 0)], &[]);
    let mut bottom = Layer::new("bottom", LayerKind::Copper, LayerSide::Bottom);
    bottom.apertures.insert(
        1,
        etcharion_model::Aperture {
            code: 1,
            shape: ApertureShape::Circle {
                diameter: Nm::new(1_000_000),
            },
        },
    );
    bottom.add_object(ObjectKind::Flash, 1, Nm::ZERO, &[point(8_000_000, 0)], &[]);
    let mut board = Board::new();
    board.push(top);
    board.push(bottom);
    let mut index = PickIndex::build(&board);

    // Move the first layer to the end; the index must follow it.
    let moved = board.layers.remove(0);
    board.layers.push(moved);
    assert!(index.remap_layers(&[1, 0]));
    let hit = index
        .pick(&board, point(2_000_000, 0), 0, &[true, true])
        .expect("hit");
    assert_eq!(hit.layer, 1);
    assert_eq!(board.layers[hit.layer].name, "top");
}
