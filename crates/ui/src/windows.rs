//! Floating windows: palette, help, workspaces and editors.
//!
//! One file per window. They share `Shell`, but nothing else; keeping them
//! together made a thousand-line file that was edited for every dialog.

mod about;
mod align;
mod aperture_editor;
mod aperture_import;
mod aperture_library;
mod aperture_load;
mod aperture_params;
mod aperture_preview;
mod aperture_state;
mod connect;
mod cut;
mod export;
mod measure;
mod net;
mod print;
mod profile;
mod quick;
mod reports;
mod save;
mod stencil_aperture;
mod stencil_aperture_source;
mod stencil_pads;
mod stencil_shape;
mod stencil_widgets;
mod text;
mod via;
pub(crate) use align::AlignUi;
pub(crate) use connect::ConnectUi;
pub(crate) use cut::CutUi;
pub(crate) use dfm::DfmUi;
pub(crate) use export::ExportUi;
pub(crate) use measure::{MeasureUi, available as measure_available};
pub(crate) use net::NetUi;
pub(crate) use print::PrintUi;
pub(crate) use profile::ProfileUi;
pub(crate) use quick::{QuickUi, reference_available};
pub(crate) use reports::ReportsUi;
pub(crate) use stencil_aperture::StencilPasteUi;
pub(crate) use text::TextUi;
pub(crate) use via::ViaUi;
mod oversize;
mod parts;
pub(crate) use aperture_state::ApertureState;
pub(crate) use oversize::OversizeUi;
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
