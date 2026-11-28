//! IPC-D-356 import: synthetic netlist and synthetic Gerber.

use super::*;

/// One `327` record in the columns the real format uses.
fn d356_record(net: &str, refdes: &str, pin: &str, x_um: i64, y_um: i64) -> String {
    format!(
        "327{:<14}   {:<6} {:<4}      PA01X{x_um:+07}Y{y_um:+07} S0\r\n",
        net, refdes, pin
    )
}

const D356_HEAD: &str = "C  synthetic test netlist\r\nP  UNITS CUST 1\r\nP  VER IPC-D-356A\r\n";

/// Three 1 mm pads; the first two are joined by a trace when `bridge` is true.
const THREE_PADS: &str = "%FSLAX36Y36*%\n\
%MOMM*%\n\
%ADD10C,1.000000*%\n\
%ADD11C,0.200000*%\n\
D10*\n\
X2000000Y2000000D03*\n\
X6000000Y2000000D03*\n\
X10000000Y10000000D03*\n\
D11*\n\
X2000000Y2000000D02*\n";
const BRIDGE: &str = "X6000000Y2000000D01*\nM02*\n";
const NO_BRIDGE: &str = "X3500000Y2000000D01*\nM02*\n";

fn gerber_board(text: &str) -> Board {
    let parsed = etcharion_gerber::parse("x2.gtl", text.as_bytes()).expect("parsed");
    let mut board = Board::new();
    board.push(parsed.layer);
    board
}

fn apply_d356(board: &mut Board, text: &str) -> etcharion_dfm::NetlistReport {
    let netlist = etcharion_dfm::d356::parse(text.as_bytes()).expect("netlist");
    etcharion_dfm::apply_netlist(board, &netlist, "synthetic.ipc")
}

fn three_nets() -> String {
    format!(
        "{D356_HEAD}{}{}{}999\r\n",
        d356_record("ALPHA", "R1", "-1", 2000, 2000),
        d356_record("BETA", "R2", "-1", 6000, 2000),
        d356_record("GAMMA", "R3", "-1", 10000, 10000),
    )
}

#[test]
fn a_d356_netlist_names_a_bridge_as_one_short() {
    let mut board = gerber_board(&format!("{THREE_PADS}{BRIDGE}"));
    let note = apply_d356(&mut board, &three_nets());
    assert_eq!(note.nets, 3);
    assert_eq!(note.matched, 3);
    assert_eq!(note.unmatched, 0);

    let report = crate::cli::net::run_dfm_with_note(&board, &test_profile(), Some(&note));
    assert_eq!(
        report.net_source,
        Some(etcharion_model::NetSource::Imported)
    );
    let shorts = report
        .findings
        .iter()
        .filter(|finding| finding.rule == "copper.short")
        .collect::<Vec<_>>();
    assert_eq!(shorts.len(), 1, "{:?}", report.findings);
    assert!(shorts[0].message.contains("ALPHA"), "{}", shorts[0].message);
    assert!(shorts[0].message.contains("BETA"), "{}", shorts[0].message);
    let markdown = report.to_markdown();
    assert!(
        markdown.contains("Nets: 3 imported (netlist)"),
        "{markdown}"
    );
    assert!(markdown.contains("Netlist: synthetic.ipc"), "{markdown}");
}

#[test]
fn a_gap_between_two_d356_nets_is_not_a_short() {
    let mut board = gerber_board(&format!("{THREE_PADS}{NO_BRIDGE}"));
    let note = apply_d356(&mut board, &three_nets());
    let report = crate::cli::net::run_dfm_with_note(&board, &test_profile(), Some(&note));
    assert!(
        !report
            .findings
            .iter()
            .any(|finding| finding.rule == "copper.short"),
        "{:?}",
        report.findings
    );
}

const TINY_PADS: &str = "%FSLAX36Y36*%\n\
%MOMM*%\n\
%ADD10C,0.008000*%\n\
D10*\n\
X5000000Y5000000D03*\n\
X10000000Y5000000D03*\n\
M02*\n";

#[test]
fn a_point_within_the_match_tolerance_names_a_pad_and_a_farther_one_does_not() {
    let mut board = gerber_board(TINY_PADS);
    let text = format!(
        "{D356_HEAD}{}{}999\r\n",
        d356_record("ALPHA", "R1", "-1", 5004, 5000),
        d356_record("BETA", "R2", "-1", 10010, 5000),
    );
    let note = apply_d356(&mut board, &text);
    assert_eq!(note.matched, 1, "{note:?}");
    assert_eq!(note.unmatched, 1, "{note:?}");
    let named = board.layers[0]
        .object_attributes(&board.layers[0].objects[0])
        .and_then(|attributes| attributes.get(".N"))
        .map(String::as_str);
    assert_eq!(named, Some("ALPHA"));
    assert!(note.conflicts == 0);
}

#[test]
fn an_nc_record_is_not_a_net_and_leaves_its_pad_unattributed() {
    let mut board = gerber_board(
        "%FSLAX36Y36*%\n%MOMM*%\n%ADD10C,1.000000*%\nD10*\nX2000000Y2000000D03*\nX6000000Y2000000D03*\nM02*\n",
    );
    let text = format!(
        "{D356_HEAD}{}{}999\r\n",
        d356_record("ALPHA", "R1", "-1", 2000, 2000),
        d356_record("N/C", "R2", "-1", 6000, 2000),
    );
    let note = apply_d356(&mut board, &text);
    assert_eq!(note.nets, 1);
    assert_eq!(note.matched, 1);
    assert_eq!(note.unmatched, 0);
    let report = crate::cli::net::run_dfm_with_note(&board, &test_profile(), Some(&note));
    let unattributed = report
        .findings
        .iter()
        .find(|finding| finding.rule == "copper.unattributed")
        .expect("the N/C pad is unnamed");
    assert_eq!(unattributed.count, 1);
}

#[test]
fn a_netlist_beside_the_gerbers_is_found_without_a_flag() {
    let folder = std::env::temp_dir().join(format!("etcharion-d356-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("board.ipc"), format!("{D356_HEAD}999\r\n")).unwrap();
    std::fs::write(folder.join("board.gtl"), THREE_PADS).unwrap();
    let found = crate::cli::netlist_file::find(&folder, None)
        .expect("read")
        .expect("one netlist");
    assert_eq!(found.label, "board.ipc");
    // A second candidate makes auto-detection decline rather than guess.
    std::fs::write(folder.join("copy.ipc"), format!("{D356_HEAD}999\r\n")).unwrap();
    assert!(
        crate::cli::netlist_file::find(&folder, None)
            .expect("read")
            .is_none()
    );
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn a_file_without_the_d356_header_is_refused_with_a_message() {
    let folder = std::env::temp_dir().join(format!("etcharion-d356-bad-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    let file = folder.join("board.ipc");
    std::fs::write(&file, "this is not a netlist\n").unwrap();
    let error = crate::cli::netlist_file::find(&folder, Some(&file)).expect_err("refused");
    assert!(error.contains("IPC-D-356"), "{error}");
    // Auto-detection ignores the same file rather than selecting it.
    assert!(
        crate::cli::netlist_file::find(&folder, None)
            .expect("read")
            .is_none()
    );
    let _ = std::fs::remove_dir_all(&folder);
}
