//! Moiré, thermal and lower-left line macros produce real geometry.
//!
//! These three primitives used to be counted and thrown away, so a pad with a
//! thermal lost its spokes while the reader reported success.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use etcharion_gerber::parse;

#[test]
fn thermal_moire_and_lower_left_line_are_drawn_and_not_counted() {
    let text = b"%FSLAX36Y36*%\n%MOMM*%\n%AMMIX*\
6,1,0,0,4,0.2,0.2,2,0.1,2,0*\
7,1,0,0,2,1,0.2,0*\
22,1,1,0.5,2,3,0*\
1,1,0.3,0,0*%\
%ADD10MIX*%\nD10*\nX0Y0D03*\nM02*\n";
    let parsed = parse("mix.gbr", text).expect("parsed");
    assert_eq!(parsed.stats.macro_primitives_dropped, 0);
    let aperture = parsed.layer.apertures.get(&10).expect("aperture");
    assert!(
        !matches!(aperture.shape, etcharion_model::ApertureShape::Unsupported),
        "the macro has real geometry"
    );
}
