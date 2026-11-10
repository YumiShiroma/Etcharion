use super::*;

#[test]
fn the_stack_follows_the_default_rendering_order() {
    use etcharion_model::LayerType;
    // Rank 1 is the top of the template stack: silkscreen over paste over
    // mask over copper, bottom copper under the inner layers, the border
    // under the documentation, drills under everything.
    let silk = LayerType::SilkscreenTop.render_rank();
    let paste = LayerType::PasteMaskTop.render_rank();
    let mask = LayerType::SoldermaskTop.render_rank();
    let top = LayerType::Top.render_rank();
    let inner = LayerType::Internal.render_rank();
    let bottom = LayerType::Bottom.render_rank();
    let border = LayerType::Border.render_rank();
    let graphic = LayerType::Graphic.render_rank();
    let drill = LayerType::NcPrimary.render_rank();
    assert!(silk < paste && paste < mask && mask < top);
    assert!(top < inner && inner < bottom);
    assert!(bottom < border && border < graphic && graphic < drill);
}

#[test]
fn the_drill_pass_sits_between_inner_and_top_copper() {
    // The order used to be sorted here, per frame, which silently undid a layer
    // moved in the table. It now comes from the board, one rule for both: a
    // drill draws after the inner layers and before the top copper.
    let mut board = etcharion_model::Board::new();
    for (name, ty, side, kind) in [
        (
            "F.Cu",
            etcharion_model::LayerType::Top,
            etcharion_model::LayerSide::Top,
            LayerKind::Copper,
        ),
        (
            "In1.Cu",
            etcharion_model::LayerType::Internal,
            etcharion_model::LayerSide::Inner,
            LayerKind::Copper,
        ),
        (
            "F.Mask",
            etcharion_model::LayerType::SoldermaskTop,
            etcharion_model::LayerSide::Top,
            LayerKind::SolderMask,
        ),
        (
            "board.drl",
            etcharion_model::LayerType::NcPrimary,
            etcharion_model::LayerSide::None,
            LayerKind::Drill,
        ),
    ] {
        let mut layer = etcharion_model::Layer::with_type(name, ty, side);
        assert_eq!(layer.kind(), kind, "{name} is {kind:?}");
        layer.ty = ty;
        board.push(layer);
    }
    etcharion_model::order_for_render(&mut board);
    let index = |ty: etcharion_model::LayerType| {
        board
            .layers
            .iter()
            .position(|layer| layer.ty == ty)
            .expect("the layer is in the board")
    };
    let (inner, drill, top, mask) = (
        index(etcharion_model::LayerType::Internal),
        index(etcharion_model::LayerType::NcPrimary),
        index(etcharion_model::LayerType::Top),
        index(etcharion_model::LayerType::SoldermaskTop),
    );
    // The board order is the table's: the top of the stack comes first, and the
    // renderer draws it in reverse. A drill belongs under the top copper and
    // over the inner layers.
    assert!(mask < top, "the mask sits above the copper it covers");
    assert!(top < drill, "the drill is under the top copper");
    assert!(drill < inner, "and over the inner layers");
    // Reversing gives the draw sequence, which is what the pass walks.
    let draw = |a: usize, b: usize| a > b;
    assert!(draw(inner, drill) && draw(drill, top) && draw(top, mask));
}

#[test]
fn a_cut_pad_follows_the_drill_visibility() {
    let gated = GatedRange {
        gate: 1,
        cut: 0..6,
        fallback: 6..12,
    };
    assert_eq!(gated_range(&gated, &[true, true]), &(0..6));
    assert_eq!(gated_range(&gated, &[true, false]), &(6..12));
    assert_eq!(
        gated_range(&gated, &[]),
        &(0..6),
        "a caller without flags sees the hole"
    );
}

#[test]
fn every_layer_is_visible_by_default() {
    let layers = [
        LayerRange {
            kind: LayerKind::Mechanical,
            ..LayerRange::default()
        },
        LayerRange {
            kind: LayerKind::Other,
            ..LayerRange::default()
        },
        LayerRange {
            kind: LayerKind::Copper,
            ..LayerRange::default()
        },
    ];
    assert_eq!(default_visibility(&layers), vec![true, true, true]);
}

#[test]
fn the_shader_mapping_matches_screen_to_world() {
    // The shader sends `(world - centre) * scale` to NDC with y up; the
    // framebuffer turns that into `y * height * 0.5`. If either step flips
    // the sign, the pointer and the board end up on opposite sides of the
    // canvas centre.
    let camera = Camera {
        centre: [10.0, 20.0],
        scale: 8.0,
    };
    let viewport = [1600.0, 900.0];
    let world = [12.0, 22.0];
    let clip = [
        (world[0] - camera.centre[0]) * camera.scale / (viewport[0] * 0.5),
        (world[1] - camera.centre[1]) * camera.scale / (viewport[1] * 0.5),
    ];
    let screen = [
        (clip[0] + 1.0) * viewport[0] * 0.5,
        (1.0 - clip[1]) * viewport[1] * 0.5,
    ];
    let back = camera.screen_to_world(screen, viewport);
    assert!((back[0] - world[0]).abs() < 0.001);
    assert!((back[1] - world[1]).abs() < 0.001);
    assert!(
        screen[1] < viewport[1] * 0.5,
        "world y above the centre is above the screen centre"
    );
}

#[test]
fn the_selection_frame_is_the_same_number_of_pixels_at_any_zoom() {
    for scale in [0.5, 3.46, 150.0, 10_000.0] {
        for pixels in [1.0, 1.5, 3.0] {
            let width = overlay_half_width(scale, pixels) * 2.0 * scale;
            assert!((width - pixels).abs() < 0.001, "scale {scale}: {width}");
        }
    }
}

#[test]
fn zoom_keeps_the_world_point_under_the_cursor() {
    let mut camera = Camera {
        centre: [10.0, 20.0],
        scale: 8.0,
    };
    let viewport = [1600.0, 900.0];
    let anchor = [1200.0, 300.0];
    let before = camera.screen_to_world(anchor, viewport);
    camera.zoom_at(anchor, viewport, 2.0);
    let after = camera.screen_to_world(anchor, viewport);
    assert!((before[0] - after[0]).abs() < 0.001);
    assert!((before[1] - after[1]).abs() < 0.001);
    assert!((camera.scale - 16.0).abs() < 0.001);
}
