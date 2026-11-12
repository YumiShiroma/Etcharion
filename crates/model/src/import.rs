//! Reading a number a file writes with a unit, and placing a part's geometry.
//!
//! Every importer met the same two shapes of data. A measure arrives either as
//! `30mil` — the unit glued to the number — or as `-0.00001 mm`, with the unit
//! as its own word; a bare number is in the file's own unit. Getting this wrong
//! silently moves a board: a P-CAD ASCII export written in mils collapsed to a
//! six-tenths-of-a-millimetre square because `100mil` parsed as nothing.
//!
//! A placement is the other shared shape: a part states where it sits, how far
//! it is turned and whether it is flipped, and every shape of its footprint —
//! a pad, a silk line, a caption — is moved by the same rule. Each importer
//! wrote that rule again, and the flipped case is the one that went wrong.

use crate::geometry::Point;
use crate::units::Nm;

/// The millimetre factor of a unit word, if the word is one.
#[must_use]
pub fn unit(word: &str) -> Option<f64> {
    match word {
        "mil" | "mils" | "th" => Some(0.0254),
        "mm" => Some(1.0),
        "um" | "µm" => Some(0.001),
        "in" | "inch" => Some(25.4),
        _ => None,
    }
}

/// Splits a number that may carry its unit: `(value, factor)`.
///
/// The factor is `None` for a bare number, which keeps the file's own unit.
#[must_use]
pub fn split(text: &str) -> Option<(f64, Option<f64>)> {
    let text = text.trim();
    if text.is_empty() {
        return None;
    }
    // The suffix is the trailing run of letters, if any.
    let split_at = text
        .find(|character: char| character.is_ascii_alphabetic())
        .unwrap_or(text.len());
    let (number, suffix) = text.split_at(split_at);
    let value: f64 = number.parse().ok()?;
    match suffix.trim() {
        "" => Some((value, None)),
        word => unit(word).map(|factor| (value, Some(factor))),
    }
}

/// The value in millimetres, when the text states its unit.
///
/// A bare number returns `None`: only the caller knows the file's own unit.
#[must_use]
pub fn millimetres(text: &str) -> Option<f64> {
    split(text).and_then(|(value, factor)| factor.map(|factor| value * factor))
}

/// Where a placement puts the geometry of its footprint.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placement {
    /// Its origin, in millimetres.
    pub at: [f64; 2],
    /// Counter-clockwise turn, in degrees.
    pub rotation: f64,
    /// Whether it sits on the other side.
    pub flipped: bool,
}

impl Placement {
    /// A local point of the footprint, in nanometres.
    ///
    /// A flipped part mirrors along the local X axis first, which is what
    /// "the same part seen from the other side" means for artwork.
    #[must_use]
    pub fn point(&self, local: [f64; 2]) -> Point {
        let x = if self.flipped { -local[0] } else { local[0] };
        let (sin, cos) = self.rotation.to_radians().sin_cos();
        Point::new(
            mm(self.at[0] + x * cos - local[1] * sin),
            mm(self.at[1] + x * sin + local[1] * cos),
        )
    }

    /// The same point, in millimetres, for a reader that works in those.
    #[must_use]
    pub fn local(&self, local: [f64; 2]) -> [f64; 2] {
        let point = self.point(local);
        [
            point.x.get() as f64 / 1_000_000.0,
            point.y.get() as f64 / 1_000_000.0,
        ]
    }

    /// A local angle in the board's frame.
    ///
    /// A flip reverses the turn, because the part is seen from the other side.
    #[must_use]
    pub fn angle(&self, local: f64) -> f64 {
        if self.flipped {
            self.rotation - local
        } else {
            self.rotation + local
        }
    }
}

fn mm(value: f64) -> Nm {
    Nm::new((value * 1_000_000.0).round() as i64)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_unit_glued_to_the_number_is_read() {
        assert_eq!(millimetres("30mil"), Some(0.762));
        assert_eq!(millimetres("1.5mm"), Some(1.5));
        assert_eq!(millimetres("0.04in"), Some(1.016));
        // A bare number keeps the file's unit, so the caller decides.
        assert_eq!(millimetres("100"), None);
        assert_eq!(split("100"), Some((100.0, None)));
    }

    #[test]
    fn a_unit_in_its_own_word_is_read() {
        assert_eq!(unit("mm"), Some(1.0));
        assert_eq!(unit("mil"), Some(0.0254));
        assert_eq!(unit("furlong"), None);
    }

    #[test]
    fn a_placement_moves_a_point_by_its_turn() {
        let placed = Placement {
            at: [10.0, 0.0],
            rotation: 90.0,
            flipped: false,
        };
        assert_eq!(
            placed.point([1.0, 0.0]),
            Point::new(Nm::new(10_000_000), Nm::new(1_000_000))
        );
    }

    #[test]
    fn a_flipped_placement_mirrors_and_reverses_the_turn() {
        let placed = Placement {
            at: [0.0, 0.0],
            rotation: 30.0,
            flipped: true,
        };
        let mirrored = placed.point([1.0, 0.0]);
        // A flipped part mirrors along its own X, so the point lands on the
        // other side of the origin and the turn reverses with it.
        let (sin, cos) = 30f64.to_radians().sin_cos();
        assert!((mirrored.x.get() as f64 + cos * 1_000_000.0).abs() < 2.0);
        assert!((mirrored.y.get() as f64 + sin * 1_000_000.0).abs() < 2.0);
        assert_eq!(placed.angle(10.0), 20.0);
    }
}
