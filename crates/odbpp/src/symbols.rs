//! ODB++ pad symbols, one small reader per family.
//!
//! A features file names each pad's shape as `$<index> <symbol>`, and a symbol
//! is a letter and a few numbers: `r100`, `rect1700x1700xr165`, `donut_r3x2`.
//! Every family the format defines is read here; a symbol this code does not
//! know stays `None` and the reader counts it rather than guessing a shape.

use etcharion_model::{ApertureShape, MAX_APERTURE_VERTICES, Nm, Point};

/// Converts a symbol dimension to nanometres.
///
/// ODB++ says symbol sizes use the file's units. KiCad writes them in
/// micrometres while declaring millimetres, which turns a 1.7 mm pad into a
/// 1700 mm one. Every symbol in the fixtures is in that convention, so this
/// reader treats the number as micrometres and says so.
///
/// The unit is a whole micrometre: the sub-micrometre digits are the exporter's
/// millimetre arithmetic, not a dimension. A 0.5 mm pad arrives as `r499.999`,
/// and keeping the fraction stored a 499 999 nm pad whose 0.15 mm ring measured
/// 149 999 nm against a 150 000 nm limit - one nanometre of noise turned every
/// such via into a DFM error. Rounding the micrometre first gives the pad the
/// file means.
fn symbol_nm(value: f64) -> Nm {
    Nm::new((value.round() * 1_000.0) as i64)
}

/// A symbol dimension: finite and not negative.
///
/// A pad cannot have a negative side; a file that writes one is naming a shape
/// the reader does not know, so the symbol becomes `None` and the pad is
/// counted, never drawn as a negative-size aperture.
fn dimension(value: f64) -> Option<Nm> {
    (value.is_finite() && value >= 0.0).then(|| symbol_nm(value))
}

fn split_pair(text: &str) -> Option<(Nm, Nm)> {
    let (width, height) = text.split_once('x')?;
    Some((
        dimension(width.parse().ok()?)?,
        dimension(height.parse().ok()?)?,
    ))
}

pub(crate) fn parse_symbol(text: &str) -> Option<ApertureShape> {
    let text = text.trim();
    if let Some(rest) = text.strip_prefix("rect") {
        return rectangle(rest);
    }
    // `s<side>` is a square pad.
    if let Some(rest) = text.strip_prefix('s') {
        return square(rest);
    }
    if let Some(rest) = text.strip_prefix("oval") {
        return ellipse(rest);
    }
    if let Some(rest) = text.strip_prefix("donut_r") {
        return donut(rest);
    }
    // `e<w>x<h>` and `el<w>x<h>` are ellipses.
    if let Some(rest) = text.strip_prefix("el").or_else(|| text.strip_prefix('e')) {
        return ellipse(rest);
    }
    if let Some(rest) = text.strip_prefix("oct") {
        return octagon(rest);
    }
    if let Some(rest) = text.strip_prefix("th") {
        return thermal(rest);
    }
    if let Some(rest) = text.strip_prefix("tri") {
        return triangle(rest);
    }
    // `h<diameter>` is a hole: a layer that carries drilled holes pads with a
    // plain circle.
    if let Some(rest) = text.strip_prefix('h') {
        return circle(rest);
    }
    // `r<diameter>` and `c<diameter>` are both a round pad.
    if let Some(rest) = text.strip_prefix('r').or_else(|| text.strip_prefix('c')) {
        return circle(rest);
    }
    if let Some(rest) = text.strip_prefix('p') {
        return polygon(rest);
    }
    None
}

/// `rectWxH` or `rectWxHxrR`: the third field is a corner radius.
fn rectangle(rest: &str) -> Option<ApertureShape> {
    let mut fields = rest.split('x');
    let width = dimension(fields.next()?.parse().ok()?)?;
    let height = dimension(fields.next()?.parse().ok()?)?;
    let radius = match fields.next() {
        Some(field) => dimension(field.strip_prefix('r')?.parse().ok()?)?,
        None => Nm::ZERO,
    };
    if radius == Nm::ZERO {
        return Some(ApertureShape::Rectangle {
            width,
            height,
            rotation: etcharion_model::Deg::ZERO,
            corner: etcharion_model::CornerStyle::Square,
            mirror: etcharion_model::Mirror::None,
            corner_size: Nm::ZERO,
        });
    }
    Some(ApertureShape::RoundedRectangle {
        width,
        height,
        radius,
        rotation: etcharion_model::Deg::ZERO,
    })
}

fn square(rest: &str) -> Option<ApertureShape> {
    let side = dimension(rest.parse().ok()?)?;
    Some(ApertureShape::Rectangle {
        width: side,
        height: side,
        rotation: etcharion_model::Deg::ZERO,
        corner: etcharion_model::CornerStyle::Square,
        mirror: etcharion_model::Mirror::None,
        corner_size: Nm::ZERO,
    })
}

fn circle(rest: &str) -> Option<ApertureShape> {
    Some(ApertureShape::Circle {
        diameter: dimension(rest.parse().ok()?)?,
    })
}

fn ellipse(rest: &str) -> Option<ApertureShape> {
    let (width, height) = split_pair(rest)?;
    Some(ApertureShape::Obround {
        width,
        height,
        rotation: etcharion_model::Deg::ZERO,
    })
}

/// `p<diameter>x<sides>x<rotation>`.
fn polygon(rest: &str) -> Option<ApertureShape> {
    let mut parts = rest.split('x');
    let diameter = dimension(parts.next()?.parse::<f64>().ok()?)?;
    let sides = parts.next()?.parse::<f64>().ok()?;
    // A file can spell a count that no pad has; refusing it here keeps a
    // degenerate symbol out of the layer instead of building a ring of four
    // billion points when it is drawn.
    if !(3.0..=f64::from(MAX_APERTURE_VERTICES)).contains(&sides) {
        return None;
    }
    let rotation = parts
        .next()
        .and_then(|value| value.parse::<f64>().ok())
        .unwrap_or(0.0);
    Some(ApertureShape::Polygon {
        diameter,
        vertices: sides as u32,
        rotation: etcharion_model::Deg::new(rotation),
    })
}

/// `oct<w>x<h>x<r>`: the first two fields give its diameter.
fn octagon(rest: &str) -> Option<ApertureShape> {
    let mut fields = rest.split('x');
    let width = dimension(fields.next()?.parse().ok()?)?;
    let height = dimension(fields.next()?.parse().ok()?)?;
    Some(ApertureShape::Polygon {
        diameter: width.max(height),
        vertices: 8,
        rotation: etcharion_model::Deg::ZERO,
    })
}

/// `donut_r<outer>x<inner>`: a ring whose thickness is half the difference.
fn donut(rest: &str) -> Option<ApertureShape> {
    let (outer, inner) = split_pair(rest)?;
    let thickness = Nm::new((outer.get() - inner.get()) / 2);
    Some(ApertureShape::Donut {
        width: outer,
        height: outer,
        thickness: thickness.max(Nm::ZERO),
        rotation: etcharion_model::Deg::ZERO,
    })
}

/// `th<outer>x<inner>x<gap>x<spoke width>`: four spokes, and the spoke width
/// becomes an angle at the outer rim, which is what the model stores.
fn thermal(rest: &str) -> Option<ApertureShape> {
    let mut fields = rest.split('x');
    let outer = dimension(fields.next()?.parse().ok()?)?;
    let inner = dimension(fields.next()?.parse().ok()?)?;
    let gap = match fields.next() {
        Some(value) => dimension(value.parse().ok()?)?,
        None => Nm::ZERO,
    };
    let spoke = match fields.next() {
        Some(value) => Some(dimension(value.parse().ok()?)?),
        None => None,
    };
    if outer <= inner {
        return None;
    }
    let spoke_angle = spoke.map_or(45.0, |width| {
        let ratio = (width.get() as f64 / outer.get() as f64).clamp(0.0, 1.0);
        2.0 * ratio.asin().to_degrees()
    });
    Some(ApertureShape::Thermal {
        outer,
        inner,
        spokes: 4,
        spoke_angle: etcharion_model::Deg::new(spoke_angle),
        gap,
        rotation: etcharion_model::Deg::ZERO,
    })
}

/// `tri<w>x<h>`: the larger side becomes the circumscribed diameter.
fn triangle(rest: &str) -> Option<ApertureShape> {
    let (width, height) = split_pair(rest)?;
    Some(ApertureShape::Polygon {
        diameter: width.max(height),
        vertices: 3,
        rotation: etcharion_model::Deg::ZERO,
    })
}

/// The outline of a symbol the job defines in `symbols/<name>/features`.
///
/// A user symbol is a surface, so its outer island is the pad outline. The
/// record names it by the folder; more than one island is not a shape this
/// build models, so the first island wins.
pub(crate) fn parse_user_symbol(text: &str) -> Option<ApertureShape> {
    let mut scale = crate::NM_PER_MM;
    let mut points: Vec<Point> = Vec::new();
    let mut reading = false;
    for line in text.lines() {
        let line = line.trim();
        if let Some(units) = line.strip_prefix("UNITS=") {
            scale = if units.starts_with("INCH") {
                crate::NM_PER_INCH
            } else {
                crate::NM_PER_MM
            };
            continue;
        }
        let mut fields = line.split_whitespace();
        match fields.next() {
            Some("OB") => {
                if reading && !points.is_empty() {
                    break;
                }
                reading = true;
                points.push(user_point(fields.next(), fields.next(), scale));
            }
            Some("OS") if reading => {
                points.push(user_point(fields.next(), fields.next(), scale));
            }
            Some("OE") => reading = false,
            _ => {}
        }
    }
    (points.len() >= 3).then_some(ApertureShape::Outline { points })
}

/// One coordinate of a user symbol, in the units its file declared.
fn user_point(x: Option<&str>, y: Option<&str>, scale: i64) -> Point {
    let nm = |value: Option<&str>| {
        Nm::new((value.and_then(|text| text.parse().ok()).unwrap_or(0.0) * scale as f64) as i64)
    };
    Point::new(nm(x), nm(y))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn symbols_map_to_apertures() {
        assert_eq!(
            parse_symbol("r100.0"),
            Some(ApertureShape::Circle {
                diameter: Nm::new(100_000)
            })
        );
        assert_eq!(
            parse_symbol("rect1700.0x1700.0"),
            Some(ApertureShape::Rectangle {
                width: Nm::new(1_700_000),
                height: Nm::new(1_700_000),
                rotation: etcharion_model::Deg::ZERO,
                corner: etcharion_model::CornerStyle::Square,
                mirror: etcharion_model::Mirror::None,
                corner_size: etcharion_model::Nm::ZERO,
            })
        );
        // `rectWxHxrR` is the shape a CAM tool drops without a word: it is the
        // only symbol family that must never fall back to "unknown".
        assert_eq!(
            parse_symbol("rect1200.00014x660.00122xr164.9984"),
            Some(ApertureShape::RoundedRectangle {
                width: Nm::new(1_200_000),
                height: Nm::new(660_000),
                radius: Nm::new(165_000),
                rotation: etcharion_model::Deg::ZERO,
            })
        );
        // A millimetre-derived value carries sub-micrometre noise: 0.5 mm is
        // written 499.999 µm. The symbol's resolution is one micrometre, so the
        // pad is 500 µm and not 499.999 µm; the difference was a 1 nm ring loss.
        assert_eq!(
            parse_symbol("r499.999"),
            Some(ApertureShape::Circle {
                diameter: Nm::new(500_000)
            })
        );
        assert_eq!(
            parse_symbol("donut_r3450.0x3350.0"),
            Some(ApertureShape::Donut {
                width: Nm::new(3_450_000),
                height: Nm::new(3_450_000),
                thickness: Nm::new(50_000),
                rotation: etcharion_model::Deg::ZERO,
            })
        );
        assert_eq!(
            parse_symbol("h1000.0"),
            Some(ApertureShape::Circle {
                diameter: Nm::new(1_000_000)
            })
        );
        assert_eq!(
            parse_symbol("e1200.0x800.0"),
            Some(ApertureShape::Obround {
                width: Nm::new(1_200_000),
                height: Nm::new(800_000),
                rotation: etcharion_model::Deg::ZERO,
            })
        );
        assert_eq!(
            parse_symbol("el1200.0x800.0"),
            Some(ApertureShape::Obround {
                width: Nm::new(1_200_000),
                height: Nm::new(800_000),
                rotation: etcharion_model::Deg::ZERO,
            })
        );
        match parse_symbol("oct1600.0x1600.0x200.0") {
            Some(ApertureShape::Polygon { vertices, .. }) => assert_eq!(vertices, 8),
            other => panic!("expected an octagon, got {other:?}"),
        }
        match parse_symbol("th2000.0x1200.0x300.0x400.0") {
            Some(ApertureShape::Thermal {
                outer,
                inner,
                spokes,
                gap,
                ..
            }) => {
                assert_eq!(outer, Nm::new(2_000_000));
                assert_eq!(inner, Nm::new(1_200_000));
                assert_eq!(spokes, 4);
                assert_eq!(gap, Nm::new(300_000));
            }
            other => panic!("expected a thermal, got {other:?}"),
        }
        match parse_symbol("tri1000.0x900.0") {
            Some(ApertureShape::Polygon { vertices, .. }) => assert_eq!(vertices, 3),
            other => panic!("expected a triangle, got {other:?}"),
        }
    }
}
