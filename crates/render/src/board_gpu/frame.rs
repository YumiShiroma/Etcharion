//! The per-frame uploads: the overlay, label, grid and cursor buffers.
//!
//! Each setter rebuilds its buffer only when the thing that feeds it changed, so
//! a still frame records its draw calls without touching the device. The draw
//! call itself stays in `board_gpu.rs`, the scene uploads in `buffers.rs`.

use super::{BoardGpu, Camera, CursorKey, GridKey, overlay_half_width};
use crate::grid::{
    CursorMark, GridSpec, cursor_instances, push_grid, push_origin, upload_segments,
};
use crate::labels::{LabelAnchor, label_segments};
use crate::scene::SegmentInstance;

impl BoardGpu {
    /// Replaces the overlay geometry: selection boxes and measurement lines.
    ///
    /// The buffer is rebuilt on change rather than per frame, so a frame with a
    /// selection costs one extra draw call and no upload.
    pub fn set_overlay(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        generation: u64,
        camera_scale: f32,
        pixels: f32,
        lines: &[([f32; 2], [f32; 2])],
    ) {
        // The stroke is a constant number of pixels, not a constant number of
        // millimetres: at 200 px/mm a 0.08 mm line covers a pad.
        if generation == self.overlay_generation
            && camera_scale == self.overlay_scale
            && pixels == self.overlay_px
        {
            return;
        }
        self.overlay_generation = generation;
        self.overlay_scale = camera_scale;
        self.overlay_px = pixels;
        if lines.is_empty() {
            self.overlay_buffer = None;
            self.overlay_count = 0;
            return;
        }

        let instances = lines
            .iter()
            .map(|(a, b)| SegmentInstance {
                a: *a,
                b: *b,
                half_width: overlay_half_width(camera_scale, pixels),
                _pad: 0.0,
                colour: [1.0, 0.82, 0.18, 1.0],
            })
            .collect::<Vec<_>>();

        let bytes = bytemuck::cast_slice(&instances);
        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("overlay"),
            size: bytes.len() as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        queue.write_buffer(&buffer, 0, bytes);

        self.overlay_buffer = Some(buffer);
        self.overlay_count = instances.len() as u32;
    }

    /// Rebuilds the D-code labels when their set or size changes.
    ///
    /// The labels are stroke segments in the board pass, so a pan cannot move
    /// the copper away from its text.
    pub fn set_labels(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        key: u64,
        camera: Camera,
        pixels_per_point: f32,
        anchors: &[LabelAnchor],
    ) {
        if key == self.labels.key {
            return;
        }
        self.labels.key = key;
        let instances = label_segments(anchors, camera, pixels_per_point);
        match upload_segments(device, queue, "labels", &instances) {
            Some((buffer, count)) => {
                self.labels.buffer = Some(buffer);
                self.labels.count = count;
            }
            None => {
                self.labels.buffer = None;
                self.labels.count = 0;
            }
        }
    }

    /// Rebuilds the grid and the origin markers for this camera.
    ///
    /// They are wgpu lines, not an interface overlay, so they are written and
    /// drawn in the same pass as the board. A separate 2D layer could be one
    /// frame behind during a pan.
    pub fn set_grid(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        camera: Camera,
        viewport: [f32; 2],
        spec: GridSpec,
    ) {
        let key = GridKey {
            camera,
            viewport,
            spec,
        };
        if self.grid_key == Some(key) {
            return;
        }
        self.grid_key = Some(key);
        let mut instances = Vec::new();
        if spec.show {
            push_grid(&mut instances, camera, viewport, spec);
        }
        push_origin(&mut instances, camera, spec);
        match upload_segments(device, queue, "grid", &instances) {
            Some((buffer, count)) => {
                self.grid_buffer = Some(buffer);
                self.grid_count = count;
            }
            None => {
                self.grid_buffer = None;
                self.grid_count = 0;
            }
        }
    }

    /// Rebuilds the crosshair and the snap glyph.
    ///
    /// It shares the camera and the pass with the board, so the marker cannot
    /// be a frame behind the copper under the pointer.
    pub fn set_cursor(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        camera: Camera,
        viewport: [f32; 2],
        mark: Option<CursorMark>,
    ) {
        let key = CursorKey {
            camera,
            viewport,
            mark,
        };
        if self.cursor_key == Some(key) {
            return;
        }
        self.cursor_key = Some(key);
        let instances = mark.map_or_else(Vec::new, |mark| cursor_instances(camera, viewport, mark));
        match upload_segments(device, queue, "cursor", &instances) {
            Some((buffer, count)) => {
                self.cursor_buffer = Some(buffer);
                self.cursor_count = count;
            }
            None => {
                self.cursor_buffer = None;
                self.cursor_count = 0;
            }
        }
    }
}
