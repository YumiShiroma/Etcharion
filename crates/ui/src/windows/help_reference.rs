//! The full reference pages shown after the sixteen guide topics.
//!
//! The pages live in four submodules by group so each file stays well under
//! the source limit; `help_blocks::page` re-exports them by topic.

mod commands;
mod screens;
mod settings;
mod windows_group;

pub(crate) use commands::*;
pub(crate) use screens::*;
pub(crate) use settings::*;
pub(crate) use windows_group::*;
