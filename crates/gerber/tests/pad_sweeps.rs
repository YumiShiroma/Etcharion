//! A draw with a non-circular aperture sweeps that aperture's outline.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use etcharion_gerber::parse;
use etcharion_model::{ApertureShape, Layer, Nm, ObjectKind, Point};

/// Shoelace area of a ring, in square millimetres.
fn area_mm2(points: &[Point]) -> f64 {
    let mut twice = 0.0;
    for index in 0..points.len() {
        let a = points[index];
        let b = points[(index + 1) % points.len()];
        twice += (a.x.get() as f64 / 1e6) * (b.y.get() as f64 / 1e6)
            - (b.x.get() as f64 / 1e6) * (a.y.get() as f64 / 1e6);
    }
    twice.abs() / 2.0
}

fn region(layer: &Layer) -> Vec<Point> {
    assert_eq!(layer.objects.len(), 1, "one object");
    let object = &layer.objects[0];
    assert_eq!(object.kind, ObjectKind::Region, "a swept region");
    layer.object_points(object).to_vec()
}

#[test]
fn a_rectangular_aperture_draw_becomes_its_swept_region() {
    let text = "%FSLAX36Y36*%\n%MOMM*%\n%ADD10R,1.000000X0.500000*%\nD10*\n\
G01*\nX0Y0D02*\nX2000000Y0D01*\nM02*\n";
    let parsed = parse("pad.gbr", text.as_bytes()).expect("parsed");
    assert_eq!(parsed.stats.draws, 1);
    let layer = &parsed.layer;
    let points = region(layer);
    let bounds = layer
        .object_bounds(layer.objects.first().unwrap())
        .expect("bounds");
    assert_eq!(bounds.width().get(), 3_000_000);
    assert_eq!(bounds.height().get(), 500_000);
    assert!((area_mm2(&points) - 1.5).abs() < 1e-4, "area is 3.0 x 0.5");
}

#[test]
fn a_zero_length_draw_keeps_the_aperture_shape() {
    let text = "%FSLAX36Y36*%\n%MOMM*%\n%ADD10R,1.000000X0.500000*%\nD10*\n\
G01*\nX1000000Y1000000D02*\nX1000000Y1000000D01*\nM02*\n";
    let parsed = parse("pad.gbr", text.as_bytes()).expect("parsed");
    let layer = &parsed.layer;
    let points = region(layer);
    let bounds = layer.object_bounds(&layer.objects[0]).expect("bounds");
    assert_eq!(bounds.width().get(), 1_000_000);
    assert_eq!(bounds.height().get(), 500_000);
    assert_eq!(bounds.min().x.get(), 500_000);
    assert_eq!(bounds.min().y.get(), 750_000);
    assert!((area_mm2(&points) - 0.5).abs() < 1e-4);
}

#[test]
fn an_obround_aperture_draw_becomes_a_stadium_sweep() {
    let text = "%FSLAX36Y36*%\n%MOMM*%\n%ADD10O,1.000000X0.500000*%\nD10*\n\
G01*\nX0Y0D02*\nX2000000Y0D01*\nM02*\n";
    let parsed = parse("pad.gbr", text.as_bytes()).expect("parsed");
    let layer = &parsed.layer;
    let points = region(layer);
    let bounds = layer.object_bounds(&layer.objects[0]).expect("bounds");
    assert_eq!(bounds.width().get(), 3_000_000);
    assert_eq!(bounds.height().get(), 500_000);
    let straight = 2.5_f64;
    let expected = straight * 0.5 + std::f64::consts::PI * 0.25 * 0.25;
    let area = area_mm2(&points);
    assert!(
        (area - expected).abs() < 0.02,
        "stadium area {area} vs {expected}"
    );
}

#[test]
fn a_circular_aperture_draw_stays_a_trace() {
    let text = "%FSLAX36Y36*%\n%MOMM*%\n%ADD10C,0.500000*%\nD10*\n\
G01*\nX0Y0D02*\nX2000000Y0D01*\nM02*\n";
    let parsed = parse("trace.gbr", text.as_bytes()).expect("parsed");
    let layer = &parsed.layer;
    assert_eq!(layer.objects.len(), 1);
    let object = &layer.objects[0];
    assert_eq!(object.kind, ObjectKind::Trace);
    assert_eq!(object.width, Nm::new(500_000));
    assert!(
        layer
            .apertures
            .values()
            .all(|aperture| matches!(aperture.shape, ApertureShape::Circle { .. }))
    );
}

#[test]
fn an_arc_with_a_rectangular_aperture_covers_the_sweep() {
    let text = "%FSLAX36Y36*%\n%MOMM*%\n%ADD10R,0.500000X0.200000*%\nD10*\n\
G75*\nG03*\nX1000000Y0D02*\nX0Y1000000I-1000000J0D01*\nM02*\n";
    let parsed = parse("arc.gbr", text.as_bytes()).expect("parsed");
    assert_eq!(parsed.stats.arcs, 1);
    let layer = &parsed.layer;
    region(layer);
    let bounds = layer.object_bounds(&layer.objects[0]).expect("bounds");
    assert!(
        bounds.max().x.get() >= 1_200_000,
        "the start end reaches 1.25 mm"
    );
    assert!(
        bounds.max().y.get() >= 1_050_000,
        "the finish end reaches 1.1 mm"
    );
    assert!(
        bounds.min().x.get() <= -200_000,
        "the finish end reaches -0.25 mm"
    );
    assert!(
        bounds.min().y.get() <= -50_000,
        "the start end reaches -0.1 mm"
    );
}

#[test]
fn a_turned_rectangular_draw_turns_with_the_aperture() {
    let text = "%FSLAX36Y36*%\n%MOMM*%\n%ADD10R,1.000000X0.500000*%\nD10*\n\
%LR90*%\nG01*\nX0Y0D02*\nX2000000Y0D01*\nM02*\n";
    let parsed = parse("turned.gbr", text.as_bytes()).expect("parsed");
    let layer = &parsed.layer;
    region(layer);
    let bounds = layer.object_bounds(&layer.objects[0]).expect("bounds");
    assert_eq!(bounds.width().get(), 2_500_000);
    assert_eq!(bounds.height().get(), 1_000_000);
}

#[test]
fn a_swept_region_keeps_its_object_attributes() {
    let text = "%FSLAX36Y36*%\n%MOMM*%\n%ADD10R,1.000000X0.500000*%\nD10*\n\
%TO.N,VCC*%\nG01*\nX0Y0D02*\nX2000000Y0D01*\n%TD*%\nM02*\n";
    let parsed = parse("pad.gbr", text.as_bytes()).expect("parsed");
    let layer = &parsed.layer;
    let object = &layer.objects[0];
    assert_eq!(object.kind, ObjectKind::Region);
    let attributes = layer.object_attributes(object).expect("attributes");
    assert_eq!(attributes.get(".N").map(String::as_str), Some("VCC"));
}
