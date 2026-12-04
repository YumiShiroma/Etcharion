//! Length and coordinate formatting shared by the emitters.

use std::fmt::Write as _;

use etcharion_model::{Nm, Point};

/// Fractional digits of a Gerber coordinate.
///
/// The integer part is four digits in every variant; only the fractional
/// digits change, so the file states 4:4, 4:5 or 4:6 and the geometry is
/// rounded to that unit. 4:6 is one nanometre per unit, which is the model's
/// own resolution and the bytes this writer produced before the option.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub enum Precision {
    /// Four decimals: 0.1 µm per unit.
    Four,
    /// Five decimals: 0.01 µm per unit.
    Five,
    /// Six decimals: 1 nm per unit.
    #[default]
    Six,
}

impl Precision {
    /// Fractional digits as the file states them.
    #[must_use]
    pub fn digits(self) -> u32 {
        match self {
            Self::Four => 4,
            Self::Five => 5,
            Self::Six => 6,
        }
    }

    /// Nanometres in one coordinate unit.
    fn scale(self) -> i64 {
        match self {
            Self::Four => 100,
            Self::Five => 10,
            Self::Six => 1,
        }
    }

    /// One nanometre value in the file's own units, rounded to nearest.
    pub(super) fn unit(self, nm: i64) -> i64 {
        let scale = self.scale();
        if scale == 1 {
            return nm;
        }
        if nm >= 0 {
            (nm + scale / 2) / scale
        } else {
            (nm - scale / 2) / scale
        }
    }
}

/// A length in millimetres, ready for `{:.6}`.
pub(super) fn mm(value: Nm) -> f64 {
    value.to_mm()
}

/// Writes an `X`/`Y` pair in the file's units.
pub(super) fn write_xy(out: &mut String, value: Point, precision: Precision) {
    let _ = write!(
        out,
        "X{}Y{}",
        precision.unit(value.x.get()),
        precision.unit(value.y.get())
    );
}

/// Writes an `I`/`J` offset from two points, in the file's units.
pub(super) fn offset(from: Point, to: Point, precision: Precision) -> (i64, i64) {
    (
        precision.unit(to.x.get() - from.x.get()),
        precision.unit(to.y.get() - from.y.get()),
    )
}

/// Distance between two points, in nanometres.
pub(super) fn distance(left: Point, right: Point) -> f64 {
    let dx = (left.x - right.x).get() as f64;
    let dy = (left.y - right.y).get() as f64;
    dx.hypot(dy)
}
