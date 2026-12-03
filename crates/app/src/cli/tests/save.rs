//! A CLI save keeps the archive extras the window keeps.

use etcharion_model::{LayerKind, LayerSide};

#[test]
fn a_cli_save_keeps_the_panel_and_the_film() {
    let dir = tempfile::tempdir().unwrap();
    let source = dir.path().join("source.etchio");
    let sources = vec![etcharion_project::SourceFile {
        member: "gerbers/F.Cu.gbr".to_owned(),
        name: "F.Cu.gbr".to_owned(),
        kind: LayerKind::Copper,
        side: LayerSide::Top,
        bytes: b"G04*".to_vec(),
    }];
    let spec = etcharion_ops::PanelSpec {
        columns: 2,
        rows: 1,
        ..etcharion_ops::PanelSpec::default()
    };
    let film = etcharion_ops::FilmNote {
        spec: etcharion_ops::FilmSpec {
            per_side_nm: Some(1_000),
            ..etcharion_ops::FilmSpec::default()
        },
        applied: vec![("board.gtl".to_owned(), 1_000)],
    };
    etcharion_project::write_board_with(
        &source,
        "archive",
        &sources,
        &super::pad_with_hole(),
        etcharion_project::Extras {
            panel: Some(&spec),
            film: Some(&film),
        },
    )
    .unwrap();

    let saved = dir.path().join("saved.etchio");
    let code = crate::cli::convert::project_write(&[
        source.display().to_string(),
        "-o".to_owned(),
        saved.display().to_string(),
    ]);
    assert_eq!(code, 0);

    let read = etcharion_project::read(&saved).unwrap();
    assert_eq!(read.panel_spec, Some(spec));
    assert_eq!(read.film, Some(film));
}
