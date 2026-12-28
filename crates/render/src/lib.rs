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
mod bench;
mod board_gpu;
mod error;
mod grid;
mod holes;
mod labels;
mod order;
mod pick;
mod probe;
mod regions;
mod scene;
mod smooth;
mod snapshot;
mod target;

pub use adapter::{
    AdapterChoice, GpuPreference, adapter_pairs, backend_rank, backends, describe,
    device_type_label, list_adapters, no_adapter_message, select_index,
};
pub use bench::{BenchOptions, BenchReport, run_bench};
pub use board_gpu::{BoardBuffers, BoardGpu, CLEAR, Camera, default_visibility};
pub use error::RenderError;
pub use grid::{CursorKind, CursorMark, GridSpec};
pub use labels::{
    LabelAnchor, anchor_set_key, label_font_points, label_key, label_segments, label_world_box,
};
pub use pick::{Hit, PickIndex, Snap, SnapKind};
pub use probe::{ProbeOptions, ProbeReport, run_probe};
pub use scene::{
    LayerRange, OverlayLine, RegionVertex, Scene, SegmentInstance, ShapeInstance, layer_colour,
    linear,
};
pub use snapshot::{SnapshotOptions, run_snapshot};
pub use target::{
    CanvasTarget, MAX_RENDER_SCALE, MAX_SAMPLES, MIN_RENDER_SCALE, SampleSupport, achieved_scale,
    choose_samples, target_size,
};
