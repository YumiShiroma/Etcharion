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

/// Units a Gerber file is written in.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub enum Units {
    /// Millimetres: `%MOMM`.
    #[default]
    Millimetres,
    /// Inches: `%MOIN`. The figures are the inch form of a mil package; the
    /// operator reads them in mils, the file never says so.
    Inches,
}

impl Units {
    /// The file's own unit command.
    pub(super) fn command(self) -> &'static str {
        match self {
            Self::Millimetres => "%MOMM",
            Self::Inches => "%MOIN",
        }
    }
}

/// The units and coordinate precision of one written file.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub struct Format {
    /// `%MOMM` or `%MOIN`.
    pub units: Units,
    /// Digits after the point.
    pub precision: Precision,
}

impl Format {
    /// One nanometre value in the file's coordinate units, rounded to nearest.
    pub(super) fn unit(self, nm: i64) -> i64 {
        match self.units {
            Units::Millimetres => self.precision.unit(nm),
            Units::Inches => {
                // 1/10^digits inch, in nanometres.
                let divisor = 25_400_000.0 / 10f64.powi(self.precision.digits() as i32);
                (nm as f64 / divisor).round() as i64
            }
        }
    }
}

/// A length in the file's unit, ready for `{:.6}`.
pub(super) fn length(value: Nm, format: Format) -> f64 {
    match format.units {
        Units::Millimetres => value.to_mm(),
        Units::Inches => value.to_mm() / 25.4,
    }
}

/// Writes an `X`/`Y` pair in the file's units.
pub(super) fn write_xy(out: &mut String, value: Point, format: Format) {
    let _ = write!(
        out,
        "X{}Y{}",
        format.unit(value.x.get()),
        format.unit(value.y.get())
    );
}

/// Writes an `I`/`J` offset from two points, in the file's units.
pub(super) fn offset(from: Point, to: Point, format: Format) -> (i64, i64) {
    (
        format.unit(to.x.get() - from.x.get()),
        format.unit(to.y.get() - from.y.get()),
    )
}

/// Distance between two points, in nanometres.
pub(super) fn distance(left: Point, right: Point) -> f64 {
    let dx = (left.x - right.x).get() as f64;
    let dy = (left.y - right.y).get() as f64;
    dx.hypot(dy)
}
