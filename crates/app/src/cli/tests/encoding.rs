//! The source encodings: a legacy byte must not cost a file or a layer.
//!
//! Synthetic heads only; the fixtures are built in the test, not taken from a
//! customer folder.

use crate::cli::load::load;

#[test]
fn a_signature_past_the_probe_is_loaded_by_its_extension() {
    // A comment longer than the 512-byte probe, carrying a CP1251 byte,
    // hides `%FS` from the signature scan. The extension is the only
    // evidence left, and the parse still has to produce the object.
    let dir = tempfile::TempDir::new().expect("a temporary folder");
    let mut bytes = b"G04 ".to_vec();
    bytes.extend(std::iter::repeat_n(0xF5u8, 700));
    bytes.extend_from_slice(b"*\n%FSLAX36Y36*%\n%MOMM*%\n%ADD10C,1.0*%\nD10*\nX0Y0D03*\nM02*\n");
    std::fs::write(dir.path().join("layer_1.gtl"), &bytes).expect("the fixture is written");
    let loaded = load(dir.path()).expect("the folder loads");
    assert_eq!(loaded.board.layers.len(), 1, "the file was dropped");
    assert_eq!(loaded.board.layers[0].len(), 1, "the object was dropped");
}

#[test]
fn a_named_file_that_parses_to_nothing_stays_out_of_the_load() {
    let dir = tempfile::TempDir::new().expect("a temporary folder");
    std::fs::write(dir.path().join("empty.gtl"), b"; nothing here\n")
        .expect("the fixture is written");
    match load(dir.path()) {
        Ok(_) => panic!("a folder with no layers must not load"),
        Err(error) => assert!(error.contains("no Gerber or Excellon layers"), "{error}"),
    }
}

#[test]
fn a_cp1251_dxf_in_a_folder_loads_as_one_drawing() {
    let dir = tempfile::TempDir::new().expect("a temporary folder");
    let drawing = dir.path().join("board.DXF");
    // The header declares the ANSI-1251 code page and the body carries a
    // CP1251 byte in a comment. Geometry and layer names are ASCII.
    let mut bytes = b"0\r\nSECTION\r\n2\r\nHEADER\r\n9\r\n$DWGCODEPAGE\r\n3\r\nansi_1251\r\n\
9\r\n$INSUNITS\r\n70\r\n4\r\n0\r\nENDSEC\r\n0\r\nSECTION\r\n2\r\nENTITIES\r\n\
0\r\nLINE\r\n8\r\nTop Layer\r\n10\r\n0\r\n20\r\n0\r\n11\r\n2\r\n21\r\n0\r\n\
0\r\nTEXT\r\n8\r\nTop Overlay\r\n10\r\n0\r\n20\r\n0\r\n1\r\n"
        .to_vec();
    bytes.push(0xF5);
    bytes.extend_from_slice(b"\r\n0\r\nENDSEC\r\n0\r\nEOF\r\n");
    std::fs::write(&drawing, bytes).expect("the fixture is written");
    std::fs::write(dir.path().join("settings.png"), b"not geometry").expect("the image is written");
    let loaded = load(dir.path()).expect("the DXF folder loads");
    assert_eq!(loaded.board.layers.len(), 1);
    assert_eq!(loaded.board.layers[0].name, "Top Layer");
    assert_eq!(loaded.board.layers[0].len(), 1);
}
