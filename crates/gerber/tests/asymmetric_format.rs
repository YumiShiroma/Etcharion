//! An asymmetric coordinate format reads each axis with its own digits.
//!
//! `%FSLAX46Y25*%` means six decimal digits on X and five on Y. Reading an
//! offset or a repeat step with the X format for both axes put every Y distance
//! ten times too far.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use etcharion_gerber::parse;
use etcharion_model::Nm;

#[test]
fn a_y_offset_uses_the_y_format() {
    let text = b"%FSLAX46Y25*%\n%MOMM*%\n%ADD10C,0.1*%\n\
%OFA100000B100000*%\nD10*\nX0Y0D03*\nM02*\n";
    let parsed = parse("offset.gbr", text).expect("parsed");
    let point = parsed.layer.object_points(&parsed.layer.objects[0])[0];
    assert_eq!(point.x, Nm::new(100_000), "X46: 0.1 mm");
    assert_eq!(point.y, Nm::new(1_000_000), "Y25: 1 mm");
}

#[test]
fn a_y_repeat_step_uses_the_y_format() {
    let text = b"%FSLAX46Y25*%\n%MOMM*%\n%ADD10C,0.1*%\nD10*\n\
%SRX2Y2I100000J100000*%\nX0Y0D03*\n%SR*%\nM02*\n";
    let parsed = parse("repeat.gbr", text).expect("parsed");
    assert_eq!(parsed.layer.objects.len(), 4, "two by two copies");
    let points = parsed
        .layer
        .objects
        .iter()
        .map(|object| parsed.layer.object_points(object)[0])
        .collect::<Vec<_>>();
    assert!(points.contains(&etcharion_model::Point::new(
        Nm::new(100_000),
        Nm::new(1_000_000)
    )));
}
