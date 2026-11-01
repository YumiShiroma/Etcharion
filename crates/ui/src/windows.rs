//! Floating windows: palette, help, workspaces and editors.
//!
//! One file per window. They share `Shell`, but nothing else; keeping them
//! together made a thousand-line file that was edited for every dialog.

mod about;
mod aperture_editor;
mod datum;
mod dfm;
mod film;
mod footprint_editor;
mod help;
mod palette;
mod shortcuts;
mod stackup;
mod tables;
mod workspaces;
