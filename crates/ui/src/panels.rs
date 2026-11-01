//! Panel bodies, one module per surface.
//!
//! `Shell` is still the shared state, but a panel is a self-contained block of
//! UI code. Keeping them out of `lib.rs` is what makes the event loop readable;
//! keeping each panel out of its neighbour is what makes the files readable.

mod coords;
mod filter;
mod inspector;
mod layers;
mod modes;
mod status;
mod tables;
