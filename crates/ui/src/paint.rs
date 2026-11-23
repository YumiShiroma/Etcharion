//! The wgpu paint callback for the board and its grid.

use eframe::egui;
use eframe::egui_wgpu::{CallbackResources, CallbackTrait, ScreenDescriptor, wgpu};
use std::sync::{Arc, Mutex};

use etcharion_render::{BoardGpu, Camera, CursorMark, GridSpec, LabelAnchor, OverlayLine};

/// Selection and measurement lines, shared with the paint callback.
#[derive(Clone, Default)]
pub(crate) struct Overlay {
    /// World-space line segments, each with its own colour.
    pub(crate) lines: Arc<Vec<OverlayLine>>,
    /// Bumped whenever `lines` changes.
    pub(crate) generation: u64,
}

/// One board callback, recorded into the egui paint list.
pub(crate) struct BoardPaint {
    pub(crate) camera: Camera,
    pub(crate) size_points: [f32; 2],
    pub(crate) visible: Vec<bool>,
    /// Grid origin, step and the space origin.
    pub(crate) grid: GridSpec,
    /// Crosshair and snap glyph, in the same pass as the board.
    pub(crate) cursor: Option<CursorMark>,
    /// Selection and measurement lines, in world millimetres.
    pub(crate) overlay: Overlay,
    /// Stroke width, in screen pixels.
    pub(crate) overlay_px: f32,
    /// A rebuilt board to install before drawing.
    pub(crate) pending_gpu: Arc<Mutex<Option<BoardGpu>>>,
    /// D-code anchors in view, empty when labels are off.
    pub(crate) labels: Arc<Vec<LabelAnchor>>,
    /// Fingerprint of that set and of the zoom, which are what the glyph
    /// geometry depends on; the camera centre is not part of it.
    pub(crate) labels_key: u64,
    /// Whether the stack is drawn from the top down or the bottom up.
    pub(crate) under: bool,
}

impl CallbackTrait for BoardPaint {
    fn prepare(
        &self,
        _device: &wgpu::Device,
        queue: &wgpu::Queue,
        screen_descriptor: &ScreenDescriptor,
        _encoder: &mut wgpu::CommandEncoder,
        resources: &mut CallbackResources,
    ) -> Vec<wgpu::CommandBuffer> {
        if let Ok(mut pending) = self.pending_gpu.lock()
            && let Some(gpu) = pending.take()
        {
            resources.insert(gpu);
        }
        if let Some(gpu) = resources.get_mut::<BoardGpu>() {
            let ppp = screen_descriptor.pixels_per_point;
            let viewport = [self.size_points[0] * ppp, self.size_points[1] * ppp];
            gpu.write_camera(queue, self.camera, viewport);
            gpu.set_grid(_device, queue, self.camera, viewport, self.grid);
            gpu.set_cursor(_device, queue, self.camera, viewport, self.cursor);
            gpu.set_labels(
                _device,
                queue,
                self.labels_key,
                self.camera,
                ppp,
                self.labels.as_slice(),
            );
            gpu.set_overlay(
                _device,
                queue,
                self.overlay.generation,
                self.camera.scale,
                self.overlay_px,
                self.overlay.lines.as_slice(),
            );
        }
        Vec::new()
    }

    fn paint(
        &self,
        info: egui::PaintCallbackInfo,
        pass: &mut wgpu::RenderPass<'static>,
        resources: &CallbackResources,
    ) {
        let Some(gpu) = resources.get::<BoardGpu>() else {
            return;
        };
        let viewport = info.viewport_in_pixels();
        pass.set_viewport(
            viewport.left_px as f32,
            viewport.top_px as f32,
            viewport.width_px as f32,
            viewport.height_px as f32,
            0.0,
            1.0,
        );
        gpu.draw(pass, &self.visible, self.under);
    }
}
