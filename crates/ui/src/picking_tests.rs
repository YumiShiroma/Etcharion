use super::*;
use crate::commands::Picks;
use etcharion_model::LayerSide;

#[test]
fn a_pick_set_grows_across_the_board_and_drops_on_a_second_click() {
    let first = Hit {
        layer: 0,
        object: 1,
    };
    let second = Hit {
        layer: 3,
        object: 7,
    };
    let mut primary = None;
    let mut multi = Vec::new();

    toggle_hit(&mut primary, &mut multi, first);
    assert_eq!(primary, Some(first), "the first pick becomes the primary");
    assert!(multi.is_empty());

    toggle_hit(&mut primary, &mut multi, second);
    assert_eq!(primary, Some(second));
    assert_eq!(multi, vec![first], "a pick in another place joins the set");

    toggle_hit(&mut primary, &mut multi, second);
    assert_eq!(primary, Some(first), "a second click takes it back out");
    assert!(multi.is_empty());

    toggle_hit(&mut primary, &mut multi, first);
    assert_eq!(primary, None);
    assert!(multi.is_empty(), "an empty set has no primary");
}

/// A layer with one object, for the band tests.
fn one(kind: ObjectKind, points: &[(f64, f64)]) -> etcharion_model::Layer {
    let mut layer = etcharion_model::Layer::new(
        "F.Cu",
        etcharion_model::LayerKind::Copper,
        etcharion_model::LayerSide::Top,
    );
    let points: Vec<etcharion_model::Point> = points
        .iter()
        .map(|(x, y)| {
            etcharion_model::Point::new(
                etcharion_model::Nm::new((x * 1e6) as i64),
                etcharion_model::Nm::new((y * 1e6) as i64),
            )
        })
        .collect();
    layer.add_object(kind, 0, etcharion_model::Nm::new(100_000), &points, &[]);
    layer
}

/// A band in millimetres as the nanometre tuple the selection uses.
fn band(x0: f64, y0: f64, x1: f64, y1: f64) -> (i64, i64, i64, i64) {
    (
        (x0 * 1e6) as i64,
        (y0 * 1e6) as i64,
        (x1 * 1e6) as i64,
        (y1 * 1e6) as i64,
    )
}

#[test]
fn a_band_ignores_a_trace_it_does_not_touch() {
    // The box of this diagonal covers the band, the line does not: the old
    // bounding-box test caught it.
    let layer = one(ObjectKind::Trace, &[(0.0, 0.0), (10.0, 10.0)]);
    let object = &layer.objects[0];
    assert!(
        !object_meets_band(&layer, object, band(4.0, 0.0, 6.0, 1.0)),
        "a trace beside the band stays out"
    );
    assert!(
        object_meets_band(&layer, object, band(4.0, 4.0, 6.0, 6.0)),
        "a band the line crosses takes it"
    );
}

#[test]
fn a_band_takes_a_trace_that_crosses_it() {
    let layer = one(ObjectKind::Trace, &[(4.0, -1.0), (4.0, 2.0)]);
    assert!(object_meets_band(
        &layer,
        &layer.objects[0],
        band(4.0, 0.0, 6.0, 1.0)
    ));
}

#[test]
fn a_region_that_surrounds_the_band_is_taken() {
    let layer = one(
        ObjectKind::Region,
        &[(0.0, 0.0), (10.0, 0.0), (10.0, 10.0), (0.0, 10.0)],
    );
    assert!(object_meets_band(
        &layer,
        &layer.objects[0],
        band(4.0, 4.0, 6.0, 6.0)
    ));
    assert!(!object_meets_band(
        &layer,
        &layer.objects[0],
        band(20.0, 20.0, 22.0, 22.0)
    ));
}

#[test]
fn a_band_ignores_an_object_outside_it() {
    let layer = one(ObjectKind::Trace, &[(20.0, 20.0), (22.0, 22.0)]);
    assert!(!object_meets_band(
        &layer,
        &layer.objects[0],
        band(4.0, 0.0, 6.0, 1.0)
    ));
}

#[test]
fn a_switched_off_aperture_is_out_of_reach() {
    let mut filter = crate::SelectionFilter::default();
    assert!(filter.allows_aperture(167));
    filter.apertures_off.insert(167);
    assert!(!filter.allows_aperture(167));
    assert!(filter.allows_aperture(168));
    assert!(
        !filter.allows_aperture(0),
        "traces and regions leave the reach while the code filter is narrowed"
    );
    filter.apertures_off.clear();
    assert!(filter.allows_aperture(0), "all codes checked restores them");
}

fn boxed(layer: usize, object: usize, kind: ObjectKind) -> BoxHit {
    BoxHit {
        hit: Hit { layer, object },
        kind,
        layer: commands::LayerClass {
            kind: LayerKind::Copper,
            side: LayerSide::Top,
        },
    }
}

fn boxed_on(
    layer: usize,
    object: usize,
    kind: ObjectKind,
    kind_of_layer: LayerKind,
    side: LayerSide,
) -> BoxHit {
    BoxHit {
        hit: Hit { layer, object },
        kind,
        layer: commands::LayerClass {
            kind: kind_of_layer,
            side,
        },
    }
}

fn count(primary: Option<Hit>, multi: Vec<Hit>) -> usize {
    Picks::from_selection(primary, multi).count()
}

#[test]
fn a_box_with_delete_armed_collects_every_kind_it_caught() {
    let found = vec![
        boxed(0, 0, ObjectKind::Trace),
        boxed(0, 1, ObjectKind::Trace),
        boxed(1, 0, ObjectKind::Polygon),
    ];
    let (mut primary, mut multi) = (None, Vec::new());
    let added = apply_boxed(
        &mut primary,
        &mut multi,
        found,
        Some(Pending::Delete),
        false,
    );
    assert_eq!(added, 3, "the box put all three in the command's set");
    let picks = Picks::from_selection(primary, multi);
    assert_eq!(picks.count(), 3);
    assert!(
        picks.targets().contains(&(1, 0)),
        "the polygon on the other layer is a mark too"
    );
}

#[test]
fn a_box_with_the_object_trim_armed_takes_only_what_it_can_cut() {
    let found = vec![
        boxed(0, 0, ObjectKind::Flash),
        boxed(0, 1, ObjectKind::Trace),
        boxed(1, 0, ObjectKind::Polygon),
    ];
    let (mut primary, mut multi) = (None, Vec::new());
    let added = apply_boxed(
        &mut primary,
        &mut multi,
        found,
        Some(Pending::Trim(TrimMode::Object)),
        false,
    );
    assert_eq!(added, 1);
    assert_eq!(
        primary,
        Some(Hit {
            layer: 0,
            object: 1
        })
    );
    assert!(multi.is_empty(), "the pad and the polygon were passed over");
}

#[test]
fn a_box_armed_for_the_stencil_aperture_takes_only_outer_copper_flashes() {
    let found = vec![
        boxed_on(0, 0, ObjectKind::Flash, LayerKind::Copper, LayerSide::Top),
        boxed_on(
            1,
            0,
            ObjectKind::Flash,
            LayerKind::Copper,
            LayerSide::Bottom,
        ),
        boxed_on(2, 0, ObjectKind::Flash, LayerKind::Copper, LayerSide::Inner),
        boxed_on(3, 0, ObjectKind::Flash, LayerKind::Paste, LayerSide::Top),
        boxed_on(4, 0, ObjectKind::Trace, LayerKind::Copper, LayerSide::Top),
    ];
    let (mut primary, mut multi) = (None, Vec::new());
    let added = apply_boxed(
        &mut primary,
        &mut multi,
        found,
        Some(Pending::StencilAperture),
        false,
    );
    assert_eq!(added, 2, "only the two outer pads joined the set");
    let picks = Picks::from_selection(primary, multi);
    assert_eq!(picks.count(), 2);
    assert!(picks.targets().contains(&(0, 0)));
    assert!(picks.targets().contains(&(1, 0)));
}

#[test]
fn a_box_that_catches_nothing_keeps_the_command_set() {
    let marked = Hit {
        layer: 2,
        object: 5,
    };
    let (mut primary, mut multi) = (Some(marked), Vec::new());
    let added = apply_boxed(
        &mut primary,
        &mut multi,
        Vec::<BoxHit>::new(),
        Some(Pending::Delete),
        false,
    );
    assert_eq!(added, 0);
    assert_eq!(primary, Some(marked));
    assert!(multi.is_empty());
}

#[test]
fn a_second_box_joins_the_command_set_without_doubling() {
    let first = boxed(0, 0, ObjectKind::Trace);
    let (mut primary, mut multi) = (None, Vec::new());
    apply_boxed(
        &mut primary,
        &mut multi,
        vec![first],
        Some(Pending::Delete),
        false,
    );
    let added = apply_boxed(
        &mut primary,
        &mut multi,
        vec![first, boxed(0, 1, ObjectKind::Trace)],
        Some(Pending::Delete),
        false,
    );
    assert_eq!(added, 1, "the object already in the set is not added twice");
    assert_eq!(count(primary, multi), 2);
}

fn aperture_board() -> etcharion_model::Board {
    let mut layer = etcharion_model::Layer::new(
        "F.Cu",
        etcharion_model::LayerKind::Copper,
        etcharion_model::LayerSide::Top,
    );
    layer.apertures.insert(
        10,
        etcharion_model::Aperture {
            code: 10,
            shape: etcharion_model::ApertureShape::Circle {
                diameter: etcharion_model::Nm::new(1_000_000),
            },
        },
    );
    layer.apertures.insert(
        20,
        etcharion_model::Aperture {
            code: 20,
            shape: etcharion_model::ApertureShape::Circle {
                diameter: etcharion_model::Nm::new(2_000_000),
            },
        },
    );
    layer.add_object(
        ObjectKind::Flash,
        10,
        etcharion_model::Nm::ZERO,
        &[etcharion_model::Point::new(
            etcharion_model::Nm::ZERO,
            etcharion_model::Nm::ZERO,
        )],
        &[],
    );
    layer.add_object(
        ObjectKind::Flash,
        20,
        etcharion_model::Nm::ZERO,
        &[etcharion_model::Point::new(
            etcharion_model::Nm::new(2_000_000),
            etcharion_model::Nm::ZERO,
        )],
        &[],
    );
    layer.add_object(
        ObjectKind::Trace,
        0,
        etcharion_model::Nm::new(100_000),
        &[
            etcharion_model::Point::new(
                etcharion_model::Nm::ZERO,
                etcharion_model::Nm::new(1_000_000),
            ),
            etcharion_model::Point::new(
                etcharion_model::Nm::new(2_000_000),
                etcharion_model::Nm::new(1_000_000),
            ),
        ],
        &[],
    );
    layer.add_object(
        ObjectKind::Region,
        0,
        etcharion_model::Nm::ZERO,
        &[
            etcharion_model::Point::new(
                etcharion_model::Nm::new(-2_000_000),
                etcharion_model::Nm::new(-2_000_000),
            ),
            etcharion_model::Point::new(
                etcharion_model::Nm::new(-1_000_000),
                etcharion_model::Nm::new(-2_000_000),
            ),
            etcharion_model::Point::new(
                etcharion_model::Nm::new(-1_000_000),
                etcharion_model::Nm::new(-1_000_000),
            ),
        ],
        &[],
    );
    let mut board = etcharion_model::Board::new();
    board.push(layer);
    board
}

#[test]
fn select_checked_apertures_includes_regions_when_every_code_is_checked() {
    let board = aperture_board();
    let filter = crate::SelectionFilter::default();
    let (hits, skipped) = aperture_selection_hits(&board, &[true], &filter, |_, _| None);
    let targets: Vec<(usize, usize)> = hits.iter().map(|hit| (hit.layer, hit.object)).collect();
    assert_eq!(
        targets,
        vec![(0, 0), (0, 1), (0, 2), (0, 3)],
        "both pads, the trace and the region are selected"
    );
    assert!(!skipped);
}

#[test]
fn select_checked_apertures_skips_objects_without_a_code_and_reports_it() {
    let board = aperture_board();
    let mut filter = crate::SelectionFilter::default();
    filter.apertures_off.insert(10);
    let (hits, skipped) = aperture_selection_hits(&board, &[true], &filter, |_, _| None);
    let targets: Vec<(usize, usize)> = hits.iter().map(|hit| (hit.layer, hit.object)).collect();
    assert_eq!(targets, vec![(0, 1)], "only the checked D20 pad remains");
    assert!(skipped, "the zero-code objects were skipped");

    filter.apertures_off.insert(20);
    let (hits, skipped) = aperture_selection_hits(&board, &[true], &filter, |_, _| None);
    assert!(hits.is_empty());
    assert!(skipped);

    let (hidden, skipped) = aperture_selection_hits(&board, &[false], &filter, |_, _| None);
    assert!(hidden.is_empty());
    assert!(!skipped, "a hidden layer has nothing to select");
}

#[test]
fn select_checked_apertures_respects_the_kind_and_net_filters() {
    let board = aperture_board();
    let mut filter = crate::SelectionFilter::default();
    filter.nets_off.insert(7);
    let (hits, skipped) = aperture_selection_hits(&board, &[true], &filter, |_, object| {
        (object == 1).then_some(7)
    });
    assert!(
        !hits.iter().any(|hit| hit.object == 1),
        "the switched-off net stays out"
    );
    assert_eq!(
        hits.len(),
        3,
        "the other objects, including the zero-code ones, stay"
    );
    assert!(!skipped, "every aperture is still checked");

    let mut filter = crate::SelectionFilter::default();
    let copper = crate::SelectionFilter::KINDS
        .iter()
        .position(|kind| *kind == LayerKind::Copper)
        .expect("copper is a kind");
    filter.kinds[copper] = false;
    let (hits, skipped) = aperture_selection_hits(&board, &[true], &filter, |_, _| None);
    assert!(hits.is_empty(), "a closed layer kind is out of reach");
    assert!(!skipped);
    for locale in ["en", "ru"] {
        let localizer = etcharion_i18n::Localizer::new(locale).expect("the test locale loads");
        assert!(localizer.has("tab-select-apertures-hint"));
        assert!(localizer.has("tab-select-apertures-partial"));
    }
}

#[test]
fn aperture_selection_skips_locked_layers_and_reports_them() {
    let mut board = aperture_board();
    let mut second = board.layers[0].clone();
    second.name = "locked".to_owned();
    board.push(second);
    let filter = crate::SelectionFilter::default();
    let (hits, skipped_without, skipped_locked) =
        aperture_selection_hits_locked(&board, &[true, true], &[false, true], &filter, |_, _| None);
    assert_eq!(hits.len(), 4, "the unlocked layer keeps every object");
    assert!(hits.iter().all(|hit| hit.layer == 0));
    assert!(!skipped_without);
    assert_eq!(
        skipped_locked, 4,
        "the locked layer's four objects are counted"
    );
}

#[test]
fn a_box_without_a_command_still_replaces_the_selection() {
    let found = vec![
        boxed(0, 0, ObjectKind::Trace),
        boxed(0, 1, ObjectKind::Trace),
        boxed(1, 0, ObjectKind::Polygon),
    ];
    let (mut primary, mut multi) = (None, Vec::new());
    let added = apply_boxed(&mut primary, &mut multi, found, None, false);
    assert_eq!(added, 3);
    assert_eq!(
        primary,
        Some(Hit {
            layer: 0,
            object: 0
        })
    );
    assert_eq!(multi.len(), 3, "a plain box keeps the whole area");
}
