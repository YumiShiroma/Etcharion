//! Length and coordinate formatting shared by the emitters.

use std::fmt::Write as _;

use etcharion_model::{Nm, Point};

/// A length in millimetres, ready for `{:.6}`.
pub(super) fn mm(value: Nm) -> f64 {
    value.to_mm()
}

/// Writes an `X`/`Y` pair. Leading zero suppression means the raw nanometre
/// count, because six decimals and one unit per nanometre cancel out.
pub(super) fn write_xy(out: &mut String, value: Point) {
    let _ = write!(out, "X{}Y{}", value.x.get(), value.y.get());
}

/// Distance between two points, in nanometres.
pub(super) fn distance(left: Point, right: Point) -> f64 {
    let dx = (left.x - right.x).get() as f64;
    let dy = (left.y - right.y).get() as f64;
    dx.hypot(dy)
}
