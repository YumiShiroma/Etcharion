use super::*;

#[test]
fn a_stencil_starts_on_its_paste_layers() {
    let mut board = Board::new();
    board.push(etcharion_model::Layer::new(
        "F.Cu",
        etcharion_model::LayerKind::Copper,
        etcharion_model::LayerSide::Top,
    ));
    assert_eq!(export_selection(&board, "stencil"), vec![true]);
    assert_eq!(export_selection(&board, "panel"), vec![true]);
    board.push(etcharion_model::Layer::new(
        "F.Paste",
        etcharion_model::LayerKind::Paste,
        etcharion_model::LayerSide::Top,
    ));
    assert_eq!(export_selection(&board, "stencil"), vec![false, true]);
    assert_eq!(export_selection(&board, "board"), vec![true, true]);
}

#[test]
fn a_typed_export_path_survives_a_scope_change() {
    assert_eq!(next_export_path("", "", "/out/export"), "/out/export");
    assert_eq!(
        next_export_path("/out/export", "/out/export", "/out/export-panel"),
        "/out/export-panel"
    );
    assert_eq!(
        next_export_path("/mine", "/out/export", "/out/export-panel"),
        "/mine"
    );
}

#[test]
fn a_stale_layer_selection_is_refilled() {
    let mut selected = vec![true];
    fit_selection(&mut selected, 3);
    assert_eq!(selected, vec![true; 3]);
    fit_selection(&mut selected, 2);
    assert_eq!(selected, vec![true; 2]);
}

#[test]
fn a_typed_destination_survives_a_format_switch() {
    // Folder to file: the folder stays, the format's name is added.
    assert_eq!(
        switched_path("/tmp/out", 0, 2).as_deref(),
        Some("/tmp/out/board.ipc2581")
    );
    // File to file: the stem stays, the extension follows the format.
    assert_eq!(
        switched_path("/tmp/out/panel.ipc2581", 2, 4).as_deref(),
        Some("/tmp/out/panel.dxf")
    );
    // File to folder: the file's folder is the new destination.
    assert_eq!(
        switched_path("/tmp/out/panel.dxf", 4, 0).as_deref(),
        Some("/tmp/out")
    );
    // Nothing typed: the caller's default is used.
    assert_eq!(switched_path("  ", 0, 2), None);
}

#[test]
fn formats_know_whether_they_write_a_folder() {
    assert!(folder_destination(0));
    assert!(folder_destination(1));
    assert!(!folder_destination(2));
    assert!(folder_destination(3));
    assert!(!folder_destination(4));
    assert!(per_layer(0));
    assert!(!per_layer(1));
    assert!(per_layer(4));
}

#[test]
fn a_group_is_all_partial_or_none() {
    let selected = [true, false, true];
    assert_eq!(tri_state(&selected, &[0, 2]), Tri::All);
    assert_eq!(tri_state(&selected, &[0, 1]), Tri::Partial);
    assert_eq!(tri_state(&selected, &[1]), Tri::None);
    assert_eq!(tri_state(&selected, &[]), Tri::None);
}

#[test]
fn a_layer_matches_a_case_insensitive_query() {
    assert!(matches_query("Top copper", ""));
    assert!(matches_query("Top copper", "top"));
    assert!(!matches_query("Top copper", "mask"));
}

#[test]
fn every_format_has_a_card() {
    assert_eq!(FORMATS.len(), 5);
    for (index, info) in FORMATS.iter().enumerate() {
        assert_eq!(folder_destination(index), info.folder);
        assert!(!info.title.is_empty());
        assert!(!info.desc.is_empty());
    }
}

#[test]
fn a_stencil_offers_only_gerber() {
    assert!(format_enabled("board", 1));
    assert!(format_enabled("panel", 3));
    assert!(format_enabled("stencil", 0));
    assert!(!format_enabled("stencil", 1));
}
