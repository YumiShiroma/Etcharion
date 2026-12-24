use super::*;

#[test]
fn the_panel_in_front_is_one_answer_for_every_call_site() {
    assert!(!panel_in_front(DocumentId::Source));
    assert!(panel_in_front(DocumentId::Panel));
    assert!(
        crate::panels::panel_mode::tabs_actions::switch_cancels_panel_tool(
            DocumentId::Source,
            DocumentId::Panel
        ),
        "a switch away from the panel must still cancel its tool"
    );
    let mut board = Board::new();
    let point = Point::new(Nm::new(1_000_000), Nm::new(2_000_000));
    assert!(write_datum(
        &mut board,
        DocumentId::Panel,
        OriginKind::Space,
        Some(point)
    ));
    assert_eq!(board.origins.space(), point);
    assert!(write_datum(
        &mut board,
        DocumentId::Source,
        OriginKind::Space,
        Some(point)
    ));
}

#[test]
fn a_datum_edit_on_a_stored_panel_is_accepted() {
    let mut board = Board::new();
    let set = Point::new(Nm::new(1_000_000), Nm::new(2_000_000));
    let other = Point::new(Nm::new(3_000_000), Nm::new(4_000_000));
    board.origins.set(OriginKind::Stencil, Some(set));

    // The canvas entry point: a pending datum point.
    assert!(write_datum(
        &mut board,
        DocumentId::Panel,
        OriginKind::Stencil,
        Some(other)
    ));
    assert_eq!(board.origins.stencil(), Some(other));

    // The dialog entry point: Clear.
    assert!(write_datum(
        &mut board,
        DocumentId::Panel,
        OriginKind::Stencil,
        None
    ));
    assert_eq!(board.origins.stencil(), None, "the datum was not cleared");

    // The source still accepts the same edit.
    assert!(write_datum(
        &mut board,
        DocumentId::Source,
        OriginKind::Stencil,
        Some(other)
    ));
    assert_eq!(board.origins.stencil(), Some(other));
}

#[test]
fn the_panel_reset_asks_before_anything_changes() {
    let mut reset = PanelReset::default();
    assert!(!reset.pending(), "nothing was asked before the button");
    reset.ask();
    assert!(reset.pending(), "Reset asks before it discards anything");
}

#[test]
fn cancelling_the_panel_reset_runs_no_reset() {
    let mut reset = PanelReset::default();
    reset.ask();
    reset.cancel();
    assert!(!reset.pending());
    assert!(
        !reset.confirm(),
        "Cancel answers no, so the caller runs no reset"
    );
}

#[test]
fn confirming_the_panel_reset_answers_once() {
    let mut reset = PanelReset::default();
    reset.ask();
    assert!(reset.confirm(), "Reset runs on the confirmed answer");
    assert!(!reset.pending(), "the question is spent");
    assert!(!reset.confirm(), "one question, one answer");
}

#[test]
fn a_panel_preference_waits_for_a_panel() {
    assert_eq!(
        resolve_target(StencilTarget::Panel, false),
        StencilTarget::Source
    );
    assert_eq!(
        resolve_target(StencilTarget::Panel, true),
        StencilTarget::Panel
    );
    assert_eq!(
        resolve_target(StencilTarget::Source, true),
        StencilTarget::Source
    );
}

fn small_board() -> Board {
    let mut board = Board::new();
    board.push(etcharion_model::Layer::new(
        "F.Cu",
        etcharion_model::LayerKind::Copper,
        etcharion_model::LayerSide::Top,
    ));
    let mut outline = etcharion_model::Layer::new(
        "Outline",
        etcharion_model::LayerKind::Outline,
        etcharion_model::LayerSide::None,
    );
    let mm = |value: i64| etcharion_model::Nm::new(value * 1_000_000);
    outline.add_object(
        etcharion_model::ObjectKind::Region,
        0,
        etcharion_model::Nm::ZERO,
        &[
            etcharion_model::Point::new(etcharion_model::Nm::ZERO, etcharion_model::Nm::ZERO),
            etcharion_model::Point::new(mm(10), etcharion_model::Nm::ZERO),
            etcharion_model::Point::new(mm(10), mm(10)),
            etcharion_model::Point::new(etcharion_model::Nm::ZERO, mm(10)),
        ],
        &[],
    );
    board.push(outline);
    board
}

#[test]
fn a_saved_camera_round_trips_or_is_rejected() {
    let camera = etcharion_render::Camera {
        centre: [12.5, -3.0],
        scale: 8.0,
    };
    let restored = saved_camera(Some(camera_value(camera))).expect("camera");
    assert_eq!(restored.centre, camera.centre);
    assert_eq!(restored.scale, camera.scale);
    assert!(saved_camera(Some([1.0, 2.0, 0.0])).is_none());
    assert!(saved_camera(Some([1.0, 2.0, f32::NAN])).is_none());
}

#[test]
fn a_restored_panel_keeps_the_numbers_of_its_build() {
    let spec = PanelSpec {
        columns: 2,
        rows: 2,
        ..PanelSpec::default()
    };
    let restored = restored_panel(&small_board(), spec.clone()).expect("panel");
    assert_eq!(restored.spec, spec);
    assert_eq!(restored.summary.instances, 4);
    assert!(restored.board.layers.len() > 2);
    assert!(restored.metrics.is_some());
}
#[test]
fn a_changed_target_makes_the_stencil_copy_stale() {
    let key = |identity, revision| {
        Some(StencilBaseKey {
            target: StencilTarget::Source,
            identity,
            revision,
        })
    };
    assert!(!stencil_is_stale(key(1, 0), key(1, 0)));
    assert!(stencil_is_stale(key(1, 0), key(1, 1)));
    assert!(stencil_is_stale(key(1, 0), key(2, 0)));
    assert!(stencil_is_stale(None, key(1, 0)));
    assert!(!stencil_is_stale(key(1, 0), None));
}

#[test]
fn refreshing_the_stencil_keeps_fiducials_and_its_datum() {
    let mut base = small_board();
    let paste = etcharion_model::Layer::new(
        "F.Paste",
        etcharion_model::LayerKind::Paste,
        etcharion_model::LayerSide::Top,
    );
    base.push(paste);
    let mut old = base.clone();
    old.layers
        .iter_mut()
        .find(|layer| layer.name == "F.Paste")
        .expect("paste layer")
        .add_object(
            etcharion_model::ObjectKind::Flash,
            10,
            etcharion_model::Nm::ZERO,
            &[etcharion_model::Point::ORIGIN],
            &[],
        );
    let fid = etcharion_model::Point::new(
        etcharion_model::Nm::new(12_000_000),
        etcharion_model::Nm::new(34_000_000),
    );
    old.origins
        .set(etcharion_model::OriginKind::Stencil, Some(fid));
    let mut fiducials = etcharion_model::Layer::new(
        "Fiducials",
        etcharion_model::LayerKind::Other,
        etcharion_model::LayerSide::Top,
    );
    fiducials.ty = etcharion_model::LayerType::Fiducial;
    fiducials.add_object(
        etcharion_model::ObjectKind::Flash,
        1,
        etcharion_model::Nm::ZERO,
        &[etcharion_model::Point::ORIGIN],
        &[],
    );
    old.push(fiducials);
    let source_layers = std::collections::BTreeSet::from([
        "F.Cu".to_owned(),
        "Outline".to_owned(),
        "F.Paste".to_owned(),
    ]);
    let refreshed = refreshed_stencil_board(&base, Some(&old), Some(&source_layers));
    let paste = refreshed
        .layers
        .iter()
        .find(|layer| layer.name == "F.Paste")
        .expect("paste layer");
    assert_eq!(paste.objects.len(), 0, "the target paste wins");
    assert!(
        refreshed
            .layers
            .iter()
            .any(|layer| layer.name == "Fiducials")
    );
    assert_eq!(refreshed.origins.stencil(), Some(fid));
}

#[test]
fn refreshing_the_stencil_drops_a_source_layer_deleted_in_cam() {
    let base = small_board();
    let mut before_delete = base.clone();
    before_delete.push(etcharion_model::Layer::new(
        "paste",
        etcharion_model::LayerKind::Copper,
        etcharion_model::LayerSide::Top,
    ));
    let source_layers = before_delete
        .layers
        .iter()
        .map(|layer| layer.name.clone())
        .collect::<std::collections::BTreeSet<_>>();
    let mut old = before_delete.clone();
    let mut fiducials = etcharion_model::Layer::new(
        "Fiducials",
        etcharion_model::LayerKind::Other,
        etcharion_model::LayerSide::Top,
    );
    fiducials.ty = etcharion_model::LayerType::Fiducial;
    old.push(fiducials);
    let refreshed = refreshed_stencil_board(&base, Some(&old), Some(&source_layers));
    assert!(
        !refreshed.layers.iter().any(|layer| layer.name == "paste"),
        "a source layer deleted in CAM is dropped from the stencil copy"
    );
    assert!(
        refreshed
            .layers
            .iter()
            .any(|layer| layer.name == "Fiducials"),
        "a stencil-only layer stays"
    );
}
