//! wgpu renderer: pipelines, tiles, LOD, glyph atlas and GPU selection.
//!
//! The board and the interface share one surface, so the renderer owns the
//! device, the queue and the swapchain configuration. It knows nothing about
//! egui and nothing about editing.
//!
//! At 0.0.1 it draws a parsed board with three pipelines and lets the
//! application choose the physical device explicitly.

#![forbid(unsafe_code)]
#![warn(missing_docs)]
#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used, clippy::panic))]

mod adapter;
mod error;
mod probe;
mod scene;
mod viewer;

pub use adapter::{
    AdapterChoice, GpuPreference, adapter_pairs, describe, device_type_label, list_adapters,
    select_index,
};
pub use error::RenderError;
pub use probe::{ProbeOptions, ProbeReport, run_probe};
pub use scene::{LayerRange, RegionVertex, Scene, SegmentInstance, ShapeInstance, layer_colour};
pub use viewer::{ViewerOptions, ViewerReport, run_viewer};
