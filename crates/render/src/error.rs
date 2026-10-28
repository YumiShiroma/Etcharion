//! Renderer errors.
//!
//! Every fallible step names what failed and why, because a GPU problem that
//! reads as "it did not start" is useless in a bug report.

use crate::adapter::GpuPreference;
use thiserror::Error;

/// A failure while selecting a GPU or presenting a frame.
#[derive(Debug, Error)]
pub enum RenderError {
    /// No adapter exists for the requested preference.
    #[error("no GPU adapter is available for the `{0}` preference")]
    NoAdapter(GpuPreference),

    /// The requested adapter index does not exist.
    #[error("adapter index {index} is out of range; {available} adapters were found")]
    IndexOutOfRange {
        /// Requested index.
        index: usize,
        /// Number of adapters that were enumerated.
        available: usize,
    },

    /// The compositor refused to create a surface for the window.
    #[error("surface creation failed: {0}")]
    Surface(String),

    /// The adapter refused to create a device.
    #[error("device request failed: {0}")]
    Device(String),

    /// The surface has no usable configuration for the window size.
    #[error("the surface has no default configuration for a {width}x{height} window")]
    SurfaceConfig {
        /// Requested width in pixels.
        width: u32,
        /// Requested height in pixels.
        height: u32,
    },

    /// The event loop could not be created or failed while running.
    #[error("event loop failed: {0}")]
    EventLoop(String),

    /// The window could not be created.
    #[error("window creation failed: {0}")]
    Window(String),
}
