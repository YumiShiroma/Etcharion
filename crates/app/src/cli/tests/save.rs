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
        ..Default::default()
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
    let code = crate::cli::project_write(&[
        source.display().to_string(),
        "-o".to_owned(),
        saved.display().to_string(),
    ]);
    assert_eq!(code, 0);

    let read = etcharion_project::read(&saved).unwrap();
    assert_eq!(read.panel_spec, Some(spec));
    assert_eq!(read.film, Some(film));
}

#[test]
fn a_cli_share_copy_needs_its_password() {
    let dir = tempfile::tempdir().unwrap();
    let source = dir.path().join("source.etchio");
    let sources = vec![etcharion_project::SourceFile {
        member: "gerbers/F.Cu.gbr".to_owned(),
        name: "F.Cu.gbr".to_owned(),
        kind: LayerKind::Copper,
        side: LayerSide::Top,
        bytes: b"G04*".to_vec(),
    }];
    etcharion_project::write_board(&source, "shared", &sources, &super::pad_with_hole()).unwrap();
    let output = dir.path().join("shared.etchio");
    let password_file = dir.path().join("password.txt");
    std::fs::write(&password_file, "correct horse\n").unwrap();
    let code = crate::cli::project_share(&[
        source.display().to_string(),
        "-o".to_owned(),
        output.display().to_string(),
        "--password-file".to_owned(),
        password_file.display().to_string(),
    ]);
    assert_eq!(code, 0);
    assert!(matches!(
        etcharion_project::read(&output),
        Err(etcharion_project::ProjectError::PasswordRequired)
    ));
    assert_eq!(
        etcharion_project::read_with_password(&output, "correct horse")
            .unwrap()
            .title,
        "shared"
    );
    let code = crate::cli::project_read(&[
        output.display().to_string(),
        "--password-file".to_owned(),
        password_file.display().to_string(),
    ]);
    assert_eq!(code, 0);
}

#[test]
fn a_cli_unprotected_copy_is_a_plain_zip() {
    let dir = tempfile::tempdir().unwrap();
    let source = dir.path().join("source.etchio");
    let sources = vec![etcharion_project::SourceFile {
        member: "gerbers/F.Cu.gbr".to_owned(),
        name: "F.Cu.gbr".to_owned(),
        kind: LayerKind::Copper,
        side: LayerSide::Top,
        bytes: b"G04*".to_vec(),
    }];
    etcharion_project::write_board(&source, "plain", &sources, &super::pad_with_hole()).unwrap();
    let output = dir.path().join("plain.etchio");
    let code = crate::cli::project_share(&[
        source.display().to_string(),
        "-o".to_owned(),
        output.display().to_string(),
        "--plain".to_owned(),
    ]);
    assert_eq!(code, 0);
    let bytes = std::fs::read(&output).unwrap();
    assert_eq!(&bytes[..4], b"PK\x03\x04");
    assert!(bytes.windows(12).any(|window| window == b"project.json"));
    assert_eq!(etcharion_project::read(&output).unwrap().title, "plain");
}
