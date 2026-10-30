//! The wgpu paint callback for the board and its grid.

use eframe::egui;
use eframe::egui_wgpu::{CallbackResources, CallbackTrait, ScreenDescriptor, wgpu};
use etcharion_render::{BoardGpu, Camera, CursorMark, GridSpec};

/// One board callback, recorded into the egui paint list.
pub(crate) struct BoardPaint {
    pub(crate) camera: Camera,
    pub(crate) size_points: [f32; 2],
    pub(crate) visible: Vec<bool>,
    /// Grid origin, step and the space origin.
    pub(crate) grid: GridSpec,
    /// Crosshair and snap glyph, in the same pass as the board.
    pub(crate) cursor: Option<CursorMark>,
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
        if let Some(gpu) = resources.get_mut::<BoardGpu>() {
            let ppp = screen_descriptor.pixels_per_point;
            let viewport = [self.size_points[0] * ppp, self.size_points[1] * ppp];
            gpu.write_camera(queue, self.camera, viewport);
            gpu.set_grid(_device, queue, self.camera, viewport, self.grid);
            gpu.set_cursor(_device, queue, self.camera, viewport, self.cursor);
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
        gpu.draw(pass, &self.visible);
    }
}
