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
fn the_file_count_and_progress_follow_the_writer_plan() {
    // A stencil writes the selected paste layers plus the frame and fiducials.
    assert_eq!(file_count(0, "stencil", 2, 0, true, false), 3);
    assert_eq!(progress_units(0, 2, 0, true, false), 3);
    assert_eq!(file_count(0, "stencil", 2, 0, false, true), 3);
    assert_eq!(progress_units(0, 2, 0, false, true), 3);
    assert_eq!(file_count(0, "stencil", 2, 0, true, true), 4);
    assert_eq!(progress_units(0, 2, 0, true, true), 4);
    // Without the extras the plan is the selection alone.
    assert_eq!(file_count(0, "stencil", 2, 0, false, false), 2);
    assert_eq!(progress_units(0, 2, 0, false, false), 2);
    // A board Gerber never writes a frame or fiducials, even when selected.
    assert_eq!(file_count(0, "board", 2, 0, true, true), 2);

    // NC Drill hands the dialog every layer but writes only drill layers.
    assert_eq!(file_count(3, "board", 8, 2, false, false), 2);
    assert_eq!(progress_units(3, 8, 2, false, false), 2);

    // Whole-board packages are one file and one step.
    assert_eq!(file_count(1, "board", 8, 2, false, false), 1);
    assert_eq!(progress_units(1, 8, 2, false, false), 1);

    // DXF is one file but advances once per selected layer.
    assert_eq!(file_count(4, "board", 3, 0, false, false), 1);
    assert_eq!(progress_units(4, 3, 0, false, false), 3);
}

#[test]
fn the_dialog_opens_at_the_height_of_its_content() {
    assert_eq!(EXPORT_WINDOW.default, [800.0, 560.0]);
    // The untouched old default is replaced once; a hand-set size is kept.
    assert_eq!(kept_export_size(Some([40.0, 30.0, 800.0, 680.0])), None);
    let chosen = [40.0, 30.0, 800.0, 700.0];
    assert_eq!(kept_export_size(Some(chosen)), Some(chosen));
}

#[test]
fn a_frame_alone_can_be_exported_from_the_stencil_scope() {
    // Nothing ticked: the frame is the file, so the run is enabled.
    assert!(run_enabled("/out/export", 0, 0, true, 1));
    // The same empty selection without a frame is still refused.
    assert!(!run_enabled("/out/export", 0, 0, false, 0));
    // A board Gerber has no frame and needs a layer.
    assert!(!run_enabled("/out/export", 0, 0, false, 2));
    // A whole-board format needs no selection at all.
    assert!(run_enabled("/out/export/board.ipc2581", 2, 0, false, 1));
    // The destination is still required.
    assert!(!run_enabled("  ", 0, 1, false, 1));
}

#[test]
fn the_export_scope_asks_the_panel_predicate() {
    use crate::documents::DocumentId;
    assert_eq!(export_scope_name(Mode::Cam, DocumentId::Source), "board");
    assert_eq!(export_scope_name(Mode::Cam, DocumentId::Panel), "panel");
    assert_eq!(
        export_scope_name(Mode::Panelize, DocumentId::Panel),
        "panel"
    );
    // Stencil writes its own document whatever the panel says.
    assert_eq!(
        export_scope_name(Mode::Stencil, DocumentId::Source),
        "stencil"
    );
}

#[test]
fn a_frame_with_a_missing_source_is_not_counted_and_writes_nothing() {
    use crate::frame_book::{FrameEntry, FrameKind};
    let dir = tempfile::tempdir().unwrap();
    let missing = FrameEntry {
        id: "gone".to_owned(),
        name: "gone".to_owned(),
        kind: FrameKind::Gerber {
            path: dir.path().join("missing.gbr"),
            width_mm: 20.0,
            height_mm: 20.0,
            segments: 4,
            arcs: 0,
        },
    };
    let artwork = missing.artwork();
    assert!(artwork.is_err(), "a missing source read as a frame");
    // `stencil_frame_layer` returns `None` for this entry, so the writer gets
    // no frame and the footer must promise the selection alone.
    let frame = artwork.is_ok();
    assert_eq!(
        file_count(0, "stencil", 2, 0, frame, false),
        2,
        "the footer promised a file the writer skips"
    );
    assert_eq!(progress_units(0, 2, 0, frame, false), 2);

    let rectangle = FrameEntry {
        id: "sheet".to_owned(),
        name: "sheet".to_owned(),
        kind: FrameKind::Rectangle {
            width_mm: 20.0,
            height_mm: 20.0,
            corner_mm: 1.0,
            line_mm: 0.3,
        },
    };
    let frame = rectangle.artwork().is_ok();
    assert!(frame, "a rectangle frame has no source to lose");
    assert_eq!(file_count(0, "stencil", 2, 0, frame, false), 3);
    assert_eq!(progress_units(0, 2, 0, frame, false), 3);
}

#[test]
fn a_stencil_scope_offers_only_the_stencil_layers() {
    use crate::layer_row::in_stencil_scope;
    use etcharion_model::LayerType;

    assert!(in_stencil_scope(LayerType::PasteMaskTop));
    assert!(in_stencil_scope(LayerType::Bottom));
    assert!(in_stencil_scope(LayerType::Border));
    assert!(in_stencil_scope(LayerType::Fiducial));
    assert!(!in_stencil_scope(LayerType::NcPrimary));
    assert!(!in_stencil_scope(LayerType::Internal));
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

#[test]
fn the_completion_note_names_what_each_format_writes() {
    let en = Localizer::new("en").expect("the English locale loads");
    assert_eq!(wrote_note(&en, 0, 3), "3 layer files");
    assert_eq!(wrote_note(&en, 0, 1), "one layer file");
    // ODB++ writes one folder even though its writer returns the layer count.
    assert_eq!(wrote_note(&en, 1, 12), "one folder");
    assert_eq!(wrote_note(&en, 2, 8), "one file");
    assert_eq!(wrote_note(&en, 3, 2), "2 layer files");
    // DXF writes one file even though its writer returns the layers it drew.
    assert_eq!(wrote_note(&en, 4, 5), "one file");

    let ru = Localizer::new("ru").expect("the Russian locale loads");
    assert_eq!(wrote_note(&ru, 1, 12), "одна папка");
    assert_eq!(wrote_note(&ru, 4, 5), "один файл");
}
