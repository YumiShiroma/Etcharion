//! What a file asked for, counted by shape.
//!
//! The counters exist so a file can be compared against another reader's
//! fabrication report: a total that says "3 410 objects" cannot tell a missing
//! flash from a merged polyline, and a report always names the shape.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use etcharion_gerber::parse;

/// A file with one draw, one arc, one flash and one region.
const FILE: &str = "\
%FSLAX46Y46*%
%MOMM*%
%ADD10C,0.100000*%
%ADD11C,0.500000*%
D10*
X0Y0D02*
G01*
X1000000Y0D01*
G75*
G03*
X2000000Y1000000I500000J0D01*
D11*
X5000000Y5000000D03*
G36*
X0Y0D02*
X1000000Y0D01*
X1000000Y1000000D01*
X0Y1000000D01*
X0Y0D01*
G37*
M02*
";

#[test]
fn the_counters_name_each_shape() {
    let parsed = parse("stats.gbr", FILE.as_bytes()).expect("a layer");
    let stats = parsed.stats;
    assert_eq!(stats.flashes, 1, "flashes");
    assert_eq!(stats.draws, 1, "draws");
    assert_eq!(stats.arcs, 1, "arcs");
    assert_eq!(stats.regions, 1, "regions");
}

#[test]
fn a_region_contour_is_one_region_however_many_edges() {
    // The contour's five `D01` operations are edges of one region, not five
    // draws: a report counts `G36` blocks.
    let text = FILE.replace(
        "G37*",
        "G37*\nG36*\nX9000000Y0D02*\nX10000000Y0D01*\nX10000000Y1000000D01*\nX9000000Y1000000D01*\nX9000000Y0D01*\nG37*",
    );
    let parsed = parse("stats2.gbr", text.as_bytes()).expect("a layer");
    assert_eq!(parsed.stats.regions, 2);
    assert_eq!(parsed.stats.draws, 1);
}
