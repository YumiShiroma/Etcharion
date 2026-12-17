//! Top bar, toolbar, menus and the actions they invoke.
//!
//! The rendering and the commands are separate modules: a menu should decide
//! what to do, not how to draw it, and the tool table is data.

mod actions;
mod menus;
mod panel_controls;
mod ribbon_cell;
mod ribbon_layout;
mod status;
pub(crate) mod toolbar;
mod top_bar;
mod view_menu;

pub(crate) use panel_controls::side_collapse_button_hinted;
