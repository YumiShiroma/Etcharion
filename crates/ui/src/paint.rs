//! The wgpu paint callback for the board and its grid.
//!
//! The callback renders the board into an offscreen [`CanvasTarget`] during
//! `prepare`, then paints the resolved texture over its rectangle during
//! `paint`. The extra pass is what buys multisampling and a render scale: an
//! egui paint pass cannot change its own sample count, and a multisampled
//! attachment cannot be sampled by the interface.

use eframe::egui;
use eframe::egui_wgpu::{CallbackResources, CallbackTrait, ScreenDescriptor, wgpu};
use std::sync::{Arc, Mutex};

use etcharion_render::{
    BoardGpu, CLEAR, Camera, CanvasTarget, CursorMark, GridSpec, LabelAnchor, OverlayLine,
    SampleSupport,
};

/// Selection and measurement lines, shared with the paint callback.
#[derive(Clone, Default)]
pub(crate) struct Overlay {
    /// World-space line segments, each with its own colour.
    pub(crate) lines: Arc<Vec<OverlayLine>>,
    /// Bumped whenever `lines` changes.
    pub(crate) generation: u64,
    /// Camera and viewport the culled lines were built for.
    ///
    /// The part overlay keeps only the frames in view when the lines are built,
    /// so a pan, zoom, fit or resize must rebuild it; otherwise a frame culled
    /// at one zoom stays missing until the next edit or click.
    pub(crate) view: Option<([u32; 2], u32, [u32; 2])>,
}

/// One board callback, recorded into the egui paint list.
pub(crate) struct BoardPaint {
    pub(crate) camera: Camera,
    pub(crate) size_points: [f32; 2],
    pub(crate) visible: Vec<bool>,
    /// Grid origin and step.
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
    /// Format of the interface target, which the offscreen target copies.
    pub(crate) target_format: wgpu::TextureFormat,
    /// Canvas pixels per screen pixel.
    pub(crate) render_scale: f32,
    /// Requested samples per pixel.
    pub(crate) msaa_samples: u32,
    /// The counts the adapter reports for `target_format`.
    pub(crate) supported_samples: SampleSupport,
}

impl BoardPaint {
    /// Resizes the offscreen target and uploads this frame's buffers.
    fn render_offscreen(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        resources: &mut CallbackResources,
        ppp: f32,
    ) {
        let screen = [
            (self.size_points[0] * ppp).max(1.0),
            (self.size_points[1] * ppp).max(1.0),
        ];
        // The mutable borrow of the resource map ends with this block; the
        // frame only needs the numbers and asks for the views again below.
        let previous = resources
            .get::<CanvasTarget>()
            .map(|target| target.samples());
        let (scale, samples, viewport) = {
            let target = resources
                .entry::<CanvasTarget>()
                .or_insert_with(|| CanvasTarget::new(device, self.target_format));
            target.fit(
                device,
                screen,
                self.render_scale,
                self.msaa_samples,
                self.supported_samples,
            );
            let size = target.size();
            (
                target.scale(),
                target.samples(),
                [size[0] as f32, size[1] as f32],
            )
        };
        if previous != Some(samples) {
            crate::startup::note(&format!(
                "canvas: {samples} sample(s), scale {scale:.2}, target {}x{}",
                viewport[0].round() as u32,
                viewport[1].round() as u32
            ));
        }
        let camera = self.camera.scaled(scale);
        let ppp = ppp * scale;
        {
            let Some(gpu) = resources.get_mut::<BoardGpu>() else {
                return;
            };
            gpu.ensure_samples(device, samples);
            gpu.write_camera(queue, camera, viewport);
            gpu.set_grid(device, queue, camera, viewport, self.grid);
            gpu.set_cursor(
                device,
                queue,
                camera,
                viewport,
                self.cursor.map(|mut mark| {
                    mark.pixels_per_point = ppp;
                    mark
                }),
            );
            gpu.set_labels(
                device,
                queue,
                etcharion_render::label_key(self.labels_key, camera, ppp),
                camera,
                ppp,
                self.labels.as_slice(),
            );
            gpu.set_overlay(
                device,
                queue,
                self.overlay.generation,
                camera.scale,
                self.overlay_px * scale,
                self.overlay.lines.as_slice(),
            );
        }

        let (Some(gpu), Some(target)) =
            (resources.get::<BoardGpu>(), resources.get::<CanvasTarget>())
        else {
            return;
        };
        let Some((view, resolve)) = target.attachment() else {
            return;
        };
        let store = if samples > 1 {
            wgpu::StoreOp::Discard
        } else {
            wgpu::StoreOp::Store
        };
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("board-offscreen"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view,
                depth_slice: None,
                resolve_target: resolve,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(CLEAR),
                    store,
                },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        gpu.draw_with_samples(&mut pass, &self.visible, self.under, samples);
    }
}

impl CallbackTrait for BoardPaint {
    fn prepare(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        screen_descriptor: &ScreenDescriptor,
        encoder: &mut wgpu::CommandEncoder,
        resources: &mut CallbackResources,
    ) -> Vec<wgpu::CommandBuffer> {
        if let Ok(mut pending) = self.pending_gpu.lock()
            && let Some(gpu) = pending.take()
        {
            resources.insert(gpu);
        }
        self.render_offscreen(
            device,
            queue,
            encoder,
            resources,
            screen_descriptor.pixels_per_point,
        );
        Vec::new()
    }

    fn paint(
        &self,
        info: egui::PaintCallbackInfo,
        pass: &mut wgpu::RenderPass<'static>,
        resources: &CallbackResources,
    ) {
        let Some(target) = resources.get::<CanvasTarget>() else {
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
        target.blit(pass);
    }
}
