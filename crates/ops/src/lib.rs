//! Операции над моделью: команды правок, булевы, панелизация, трафареты, теардропы.
//!
//! Инварианты и разрешённые зависимости описаны в `README.md` этого крейта и в
//! `docs/architecture.md`. Нарушение границ ловит `cargo xtask check-arch`.

#![forbid(unsafe_code)]
#![warn(missing_docs)]
#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used, clippy::panic))]

pub mod edit;
pub mod library;
pub mod panel;
pub mod pour;
pub mod shapes;

pub use edit::{Commit, EditError, History, delete, mirror, rotate, set_width, translate};
pub use library::{
    FootprintPad, LibraryError, add_footprint, apply_aperture, collect_apertures, place_footprint,
};
pub use panel::{PanelError, PanelSpec, PanelSummary, panelize};
pub use pour::{PourError, PourSummary, pour_layer};
pub use shapes::object_rings;
