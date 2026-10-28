//! Чтение и запись RS-274X/X2/X3, включая макроапертуры и атрибуты объектов.
//!
//! Инварианты и разрешённые зависимости описаны в `README.md` этого крейта и в
//! `docs/architecture.md`. Нарушение границ ловит `cargo xtask check-arch`.

#![forbid(unsafe_code)]
#![warn(missing_docs)]
#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used, clippy::panic))]
