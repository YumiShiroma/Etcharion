//! Rule implementations, grouped by the object family they inspect.

mod assembly;
mod board;
mod copper;
mod drill;
mod mask;
mod paste;
mod silkscreen;

pub(crate) use assembly::*;
pub(crate) use board::*;
pub(crate) use copper::*;
pub(crate) use drill::*;
pub(crate) use mask::*;
pub(crate) use paste::*;
pub(crate) use silkscreen::*;
