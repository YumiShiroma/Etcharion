//! wgpu renderer: pipelines, tiles, LOD, glyph atlas and GPU selection.
//!
//! The board and the interface share one surface, so the renderer owns the
//! device, the queue and the swapchain configuration. It knows nothing about
//! egui and nothing about editing.
//!
//! Version 0.0.1 ships only the GPU selection and a presentation probe: enough
//! to prove that the application, not the driver or the compositor, chooses the
//! physical device.

#![forbid(unsafe_code)]
#![warn(missing_docs)]
#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used, clippy::panic))]

mod adapter;
mod error;
mod probe;

pub use adapter::{
    AdapterChoice, GpuPreference, adapter_pairs, describe, device_type_label, list_adapters,
    select_index,
};
pub use error::RenderError;
pub use probe::{ProbeOptions, ProbeReport, run_probe};
