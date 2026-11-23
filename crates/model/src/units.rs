//! Length and angle units.
//!
//! The canonical length unit is the integer nanometre. Floating point is only
//! accepted at the boundaries: parsers round once, the UI converts for display.
//! Everything in between is exact integer arithmetic.

use serde::{Deserialize, Serialize};
use std::fmt;
use std::ops::{Add, AddAssign, Neg, Sub, SubAssign};

/// Nanometres in one micrometre.
pub const NM_PER_UM: i64 = 1_000;
/// Nanometres in one millimetre.
pub const NM_PER_MM: i64 = 1_000_000;
/// Nanometres in one inch.
pub const NM_PER_INCH: i64 = 25_400_000;

/// A length in integer nanometres.
///
/// The inner value is deliberately private: a stray `i64` in a public signature
/// is exactly the mistake this type exists to prevent.
#[derive(
    Copy, Clone, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
#[serde(transparent)]
pub struct Nm(i64);

impl Nm {
    /// Zero length.
    pub const ZERO: Self = Self(0);

    /// Wraps a raw nanometre count.
    #[must_use]
    pub const fn new(nm: i64) -> Self {
        Self(nm)
    }

    /// Returns the raw nanometre count.
    #[must_use]
    pub const fn get(self) -> i64 {
        self.0
    }

    /// Converts millimetres to nanometres, rounding to the nearest nanometre.
    ///
    /// The `as` cast saturates at the `i64` limits, so an absurd input yields a
    /// saturated value rather than undefined behaviour.
    #[must_use]
    pub fn from_mm(mm: f64) -> Self {
        Self((mm * NM_PER_MM as f64).round() as i64)
    }

    /// Converts micrometres to nanometres, rounding to the nearest nanometre.
    #[must_use]
    pub fn from_um(um: f64) -> Self {
        Self((um * NM_PER_UM as f64).round() as i64)
    }

    /// Converts millimetres to nanometres, or `None` when the value is not
    /// finite or does not fit the `i64` nanometre range.
    ///
    /// Use this at a file boundary: [`Self::from_mm`] saturates because a
    /// parser may have already accepted an absurd value, while a setting that
    /// came from a document should be refused and named instead.
    #[must_use]
    pub fn from_mm_checked(mm: f64) -> Option<Self> {
        let nm = mm * NM_PER_MM as f64;
        let max = i64::MAX as f64;
        if nm.is_finite() && (-max..=max).contains(&nm) {
            Some(Self(nm.round() as i64))
        } else {
            None
        }
    }

    /// True when a millimetre value fits the nanometre range.
    #[must_use]
    pub fn mm_fits(mm: f64) -> bool {
        Self::from_mm_checked(mm).is_some()
    }

    /// Converts to millimetres. Display and geometry boundaries only.
    #[must_use]
    pub fn to_mm(self) -> f64 {
        self.0 as f64 / NM_PER_MM as f64
    }

    /// Returns the absolute value, saturating at `i64::MAX` for `i64::MIN`.
    #[must_use]
    pub const fn abs(self) -> Self {
        Self(self.0.saturating_abs())
    }
}

impl fmt::Display for Nm {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}nm", self.0)
    }
}

impl Add for Nm {
    type Output = Self;

    /// Saturating: two coordinates at the `i64` limits meet at the bound
    /// instead of overflowing. Parsed data is untrusted, so an operation on it
    /// must not panic in debug or wrap to the wrong side in release.
    fn add(self, rhs: Self) -> Self {
        Self(self.0.saturating_add(rhs.0))
    }
}

impl Sub for Nm {
    type Output = Self;

    /// Saturating: see [`Add`].
    fn sub(self, rhs: Self) -> Self {
        Self(self.0.saturating_sub(rhs.0))
    }
}

impl Neg for Nm {
    type Output = Self;

    /// Saturating: `-i64::MIN` is `i64::MAX`, not an overflow.
    fn neg(self) -> Self {
        Self(self.0.saturating_neg())
    }
}

impl AddAssign for Nm {
    fn add_assign(&mut self, rhs: Self) {
        self.0 = self.0.saturating_add(rhs.0);
    }
}

impl SubAssign for Nm {
    fn sub_assign(&mut self, rhs: Self) {
        self.0 = self.0.saturating_sub(rhs.0);
    }
}

/// An angle in degrees.
///
/// Gerber stores aperture rotation in degrees and CAM conventions are
/// counter-clockwise, so degrees stay the canonical angle unit.
#[derive(Copy, Clone, Debug, Default, PartialEq, PartialOrd, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Deg(f64);

impl Deg {
    /// Zero degrees.
    pub const ZERO: Self = Self(0.0);

    /// Wraps an angle in degrees.
    #[must_use]
    pub const fn new(deg: f64) -> Self {
        Self(deg)
    }

    /// Returns the angle in degrees.
    #[must_use]
    pub const fn get(self) -> f64 {
        self.0
    }

    /// Converts to radians.
    #[must_use]
    pub fn to_radians(self) -> f64 {
        self.0.to_radians()
    }

    /// Normalises into `[0, 360)`.
    #[must_use]
    pub fn normalized(self) -> Self {
        let r = self.0 % 360.0;
        Self(if r < 0.0 { r + 360.0 } else { r })
    }
}

impl fmt::Display for Deg {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}°", self.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn millimetres_round_to_the_nearest_nanometre() {
        assert_eq!(Nm::from_mm(1.0).get(), 1_000_000);
        assert_eq!(Nm::from_mm(0.000_000_4).get(), 0);
        assert_eq!(Nm::from_mm(0.000_000_6).get(), 1);
        assert_eq!(Nm::from_mm(-0.000_000_6).get(), -1);
    }

    #[test]
    fn inches_are_exact() {
        assert_eq!(Nm::new(NM_PER_INCH).to_mm(), 25.4);
    }

    #[test]
    fn angles_normalise_into_the_first_turn() {
        assert_eq!(Deg::new(-90.0).normalized().get(), 270.0);
        assert_eq!(Deg::new(720.0).normalized().get(), 0.0);
        assert_eq!(Deg::new(45.0).normalized().get(), 45.0);
    }

    #[test]
    fn arithmetic_stays_integer() {
        let a = Nm::new(1_500);
        let b = Nm::new(500);
        assert_eq!((a - b).get(), 1_000);
        assert_eq!((-a).get(), -1_500);
        assert_eq!(Nm::new(-7).abs().get(), 7);
    }

    #[test]
    fn extreme_lengths_saturate_instead_of_panicking() {
        let max = Nm::new(i64::MAX);
        let min = Nm::new(i64::MIN);
        assert_eq!((max + Nm::new(1)).get(), i64::MAX);
        assert_eq!((min - Nm::new(1)).get(), i64::MIN);
        assert_eq!((min + Nm::new(-1)).get(), i64::MIN);
        assert_eq!((-min).get(), i64::MAX);
        assert_eq!(min.abs().get(), i64::MAX);

        let mut step = max;
        step += Nm::new(1_000);
        assert_eq!(step.get(), i64::MAX);
        step -= Nm::new(1);
        assert_eq!(step.get(), i64::MAX - 1);
    }
}
