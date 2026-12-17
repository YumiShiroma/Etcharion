use super::*;

#[test]
fn a_rebuilt_board_uploaded_its_labels_once_even_at_the_same_fingerprint() {
    // A new `BoardGpu` owns no label buffer, so its cached key must say
    // "never uploaded". The old `0` sentinel would skip the first `set_labels`
    // whenever the label fingerprint happened to be zero.
    let list = DrawList::default();
    assert_eq!(list.key, None);
    assert_eq!(list.count, 0);
}

#[test]
fn a_scaled_camera_lands_a_world_point_on_the_same_fraction_of_the_target() {
    // The render-scale target is the screen multiplied by the factor, and the
    // camera is scaled with it. The same world point must land at twice the
    // pixel, so the picture is the same view at more samples; picking keeps the
    // screen camera and is therefore untouched.
    let camera = Camera {
        centre: [10.0, -4.0],
        scale: 7.0,
    };
    let screen = [800.0, 600.0];
    let screen_point = [210.0, 480.0];
    let target = [1600.0, 1200.0];
    let target_point = [420.0, 960.0];
    let on_screen = camera.screen_to_world(screen_point, screen);
    let on_target = camera.scaled(2.0).screen_to_world(target_point, target);
    assert!((on_screen[0] - on_target[0]).abs() < 1e-4);
    assert!((on_screen[1] - on_target[1]).abs() < 1e-4);
}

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
fn drills_paint_over_the_artwork_and_the_stack_stays_reversed() {
    let layer = |kind: LayerKind| LayerRange {
        kind,
        ..LayerRange::default()
    };
    let layers = vec![
        layer(LayerKind::Silkscreen),
        layer(LayerKind::Copper),
        layer(LayerKind::Drill),
        layer(LayerKind::SolderMask),
    ];
    // The table lists the top first, so the draw runs bottom-up; the drill is
    // lifted over the artwork whatever its row says.
    assert_eq!(draw_order(&layers, false), vec![3, 1, 0, 2]);
    // Compositing reads the same stack from the other side.
    assert_eq!(draw_order(&layers, true), vec![2, 0, 1, 3]);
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
fn a_gated_shape_follows_the_drill_visibility() {
    use crate::scene::GatedShapeRange;
    let gated = GatedShapeRange {
        gate: 1,
        cut: 0..2,
        fallback: 2..4,
    };
    assert_eq!(super::gated_shape_range(&gated, &[true, true]), &(0..2));
    assert_eq!(super::gated_shape_range(&gated, &[true, false]), &(2..4));
}

#[test]
fn documentation_is_not_drawn_by_default() {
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
    assert_eq!(default_visibility(&layers), vec![false, false, true]);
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
