//! Целочисленная геометрия: булевы операции, офсеты, тесселяция, аппроксимация дуг.
//!
//! Инварианты и разрешённые зависимости описаны в `README.md` этого крейта и в
//! `docs/architecture.md`. Нарушение границ ловит `cargo xtask check-arch`.

#![forbid(unsafe_code)]
#![warn(missing_docs)]
#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used, clippy::panic))]

pub mod boolean;

pub use boolean::{
    BooleanOp, Compound, GeomError, area, bounds, grow, shrink, signed_area, stroke, union_all,
};
