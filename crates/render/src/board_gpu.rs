//! Board geometry on the GPU, shared by the viewer and the interactive shell.
//!
//! One [`BoardGpu`] owns the three pipelines, the instance buffers and the
//! camera uniform. Both the offscreen blank-frame check and the egui paint
//! callback go through the same draw call, so the picture in the window and the
//! picture in the test are produced by the same code.

use etcharion_model::LayerKind;
use wgpu::RenderPipeline;

use crate::grid::{
    CursorMark, GridSpec, cursor_instances, push_grid, push_origin, upload_segments,
};
use crate::labels::{LabelAnchor, label_segments};
use crate::regions::{RegionChunk, upload_regions};
use crate::scene::{GatedRange, LayerRange, RegionVertex, Scene, SegmentInstance, ShapeInstance};

const SEGMENT_SHADER: &str = include_str!("../shaders/segment.wgsl");
const SHAPE_SHADER: &str = include_str!("../shaders/shape.wgsl");
const REGION_SHADER: &str = include_str!("../shaders/region.wgsl");

/// A 2D camera in millimetres.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Camera {
    /// World point at the centre of the viewport.
    pub centre: [f32; 2],
    /// Pixels per millimetre.
    pub scale: f32,
}

impl Camera {
    /// Fits `bounds` into a viewport with a small margin.
    #[must_use]
    pub fn fit(bounds: [f32; 4], viewport: [f32; 2]) -> Self {
        let width = (bounds[2] - bounds[0]).max(0.001);
        let height = (bounds[3] - bounds[1]).max(0.001);
        let scale = (viewport[0] / width).min(viewport[1] / height) * 0.92;
        Self {
            centre: [(bounds[0] + bounds[2]) * 0.5, (bounds[1] + bounds[3]) * 0.5],
            scale: scale.max(0.000_5),
        }
    }

    /// Converts a viewport position, in pixels from the top left, to world
    /// millimetres.
    #[must_use]
    pub fn screen_to_world(self, point: [f32; 2], viewport: [f32; 2]) -> [f32; 2] {
        [
            self.centre[0] + (point[0] - viewport[0] * 0.5) / self.scale,
            self.centre[1] - (point[1] - viewport[1] * 0.5) / self.scale,
        ]
    }

    /// Zooms by `factor` while keeping the world point under `anchor` fixed.
    pub fn zoom_at(&mut self, anchor: [f32; 2], viewport: [f32; 2], factor: f32) {
        let before = self.screen_to_world(anchor, viewport);
        self.scale = (self.scale * factor).clamp(0.000_5, 10_000.0);
        let after = self.screen_to_world(anchor, viewport);
        self.centre[0] += before[0] - after[0];
        self.centre[1] += before[1] - after[1];
    }

    /// Pans by a delta in pixels.
    pub fn pan(&mut self, delta: [f32; 2]) {
        self.centre[0] -= delta[0] / self.scale;
        self.centre[1] += delta[1] / self.scale;
    }
}

/// Everything the grid geometry depends on; unchanged means no upload.
#[derive(Clone, Copy, PartialEq)]
struct GridKey {
    camera: Camera,
    viewport: [f32; 2],
    spec: GridSpec,
}

/// Everything the cursor geometry depends on.
#[derive(Clone, Copy, PartialEq)]
struct CursorKey {
    camera: Camera,
    viewport: [f32; 2],
    mark: Option<CursorMark>,
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct CameraUniform {
    centre: [f32; 2],
    scale: f32,
    min_px: f32,
    viewport: [f32; 2],
    _pad: [f32; 2],
}

/// Builds the camera uniform layout and its bind group.
fn camera_bindings(
    device: &wgpu::Device,
    camera_buffer: &wgpu::Buffer,
) -> (wgpu::BindGroupLayout, wgpu::BindGroup) {
    let bind_group_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("camera"),
        entries: &[wgpu::BindGroupLayoutEntry {
            binding: 0,
            visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Uniform,
                has_dynamic_offset: false,
                min_binding_size: None,
            },
            count: None,
        }],
    });
    let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("camera"),
        layout: &bind_group_layout,
        entries: &[wgpu::BindGroupEntry {
            binding: 0,
            resource: camera_buffer.as_entire_binding(),
        }],
    });
    (bind_group_layout, bind_group)
}

/// One cached buffer and the fingerprint of what it holds.
#[derive(Default)]
struct DrawList {
    buffer: Option<wgpu::Buffer>,
    count: u32,
    key: u64,
}

/// The board, ready to draw into any render pass.
pub struct BoardGpu {
    segments: RenderPipeline,
    shapes: RenderPipeline,
    regions: RenderPipeline,
    bind_group: wgpu::BindGroup,
    camera_buffer: wgpu::Buffer,
    segment_buffer: Option<wgpu::Buffer>,
    shape_buffer: Option<wgpu::Buffer>,
    /// Region vertices, split so a million-object board stays under the
    /// per-buffer limit.
    triangle_chunks: Vec<RegionChunk>,
    overlay_buffer: Option<wgpu::Buffer>,
    overlay_count: u32,
    overlay_generation: u64,
    overlay_scale: f32,
    overlay_px: f32,
    labels: DrawList,
    grid_buffer: Option<wgpu::Buffer>,
    grid_count: u32,
    cursor_buffer: Option<wgpu::Buffer>,
    cursor_count: u32,
    grid_key: Option<GridKey>,
    cursor_key: Option<CursorKey>,
    layers: Vec<LayerRange>,
    format: wgpu::TextureFormat,
    bounds: [f32; 4],
    drawn_instances: usize,
    scene_instances: usize,
    skipped_clear: usize,
    failed_regions: usize,
}

impl BoardGpu {
    /// Uploads a scene and builds the pipelines for `format`.
    #[must_use]
    pub fn new(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        format: wgpu::TextureFormat,
        scene: &Scene,
    ) -> Self {
        let camera_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("camera"),
            size: std::mem::size_of::<CameraUniform>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let (bind_group_layout, bind_group) = camera_bindings(device, &camera_buffer);
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("board"),
            bind_group_layouts: &[Some(&bind_group_layout)],
            immediate_size: 0,
        });
        let blend = Some(wgpu::BlendState::ALPHA_BLENDING);
        let segments = build_pipeline(
            device,
            &layout,
            SEGMENT_SHADER,
            "segment",
            &[Some(wgpu::VertexBufferLayout {
                array_stride: SegmentInstance::SIZE,
                step_mode: wgpu::VertexStepMode::Instance,
                attributes: &[
                    wgpu::VertexAttribute {
                        format: wgpu::VertexFormat::Float32x2,
                        offset: 0,
                        shader_location: 0,
                    },
                    wgpu::VertexAttribute {
                        format: wgpu::VertexFormat::Float32x2,
                        offset: 8,
                        shader_location: 1,
                    },
                    wgpu::VertexAttribute {
                        format: wgpu::VertexFormat::Float32,
                        offset: 16,
                        shader_location: 2,
                    },
                    wgpu::VertexAttribute {
                        format: wgpu::VertexFormat::Float32x4,
                        offset: 24,
                        shader_location: 3,
                    },
                ],
            })],
            blend,
            format,
        );
        let shapes = build_pipeline(
            device,
            &layout,
            SHAPE_SHADER,
            "shape",
            &[Some(wgpu::VertexBufferLayout {
                array_stride: ShapeInstance::SIZE,
                step_mode: wgpu::VertexStepMode::Instance,
                attributes: &[
                    wgpu::VertexAttribute {
                        format: wgpu::VertexFormat::Float32x2,
                        offset: 0,
                        shader_location: 0,
                    },
                    wgpu::VertexAttribute {
                        format: wgpu::VertexFormat::Float32x2,
                        offset: 8,
                        shader_location: 1,
                    },
                    wgpu::VertexAttribute {
                        format: wgpu::VertexFormat::Float32,
                        offset: 16,
                        shader_location: 2,
                    },
                    wgpu::VertexAttribute {
                        format: wgpu::VertexFormat::Float32,
                        offset: 20,
                        shader_location: 3,
                    },
                    wgpu::VertexAttribute {
                        format: wgpu::VertexFormat::Float32x4,
                        offset: 24,
                        shader_location: 4,
                    },
                ],
            })],
            blend,
            format,
        );
        let regions = build_pipeline(
            device,
            &layout,
            REGION_SHADER,
            "region",
            &[Some(wgpu::VertexBufferLayout {
                array_stride: RegionVertex::SIZE,
                step_mode: wgpu::VertexStepMode::Vertex,
                attributes: &[
                    wgpu::VertexAttribute {
                        format: wgpu::VertexFormat::Float32x2,
                        offset: 0,
                        shader_location: 0,
                    },
                    wgpu::VertexAttribute {
                        format: wgpu::VertexFormat::Float32x4,
                        offset: 8,
                        shader_location: 1,
                    },
                ],
            })],
            blend,
            format,
        );
        let segment_buffer = upload(
            device,
            queue,
            "segments",
            bytemuck::cast_slice(&scene.segments),
        );
        let shape_buffer = upload(device, queue, "shapes", bytemuck::cast_slice(&scene.shapes));
        let triangle_chunks = upload_regions(device, queue, &scene.triangles);
        Self {
            segments,
            shapes,
            regions,
            bind_group,
            camera_buffer,
            segment_buffer,
            shape_buffer,
            triangle_chunks,
            overlay_buffer: None,
            overlay_count: 0,
            overlay_generation: 0,
            overlay_scale: 0.0,
            overlay_px: 0.0,
            labels: DrawList::default(),
            grid_buffer: None,
            grid_count: 0,
            cursor_buffer: None,
            cursor_count: 0,
            grid_key: None,
            cursor_key: None,
            layers: scene.layers.clone(),
            format,
            bounds: scene.bounds,
            drawn_instances: scene
                .layers
                .iter()
                .filter(|layer| !matches!(layer.kind, LayerKind::Mechanical | LayerKind::Other))
                .map(|layer| layer.segments.len() + layer.shapes.len())
                .sum(),
            scene_instances: scene.primitive_count(),
            skipped_clear: scene.skipped_clear,
            failed_regions: scene.failed_regions,
        }
    }

    /// World bounds of the board, in millimetres.
    #[must_use]
    pub fn bounds(&self) -> [f32; 4] {
        self.bounds
    }

    /// Instances and vertices in the whole scene.
    #[must_use]
    pub fn scene_instances(&self) -> usize {
        self.scene_instances
    }

    /// Instances that a default view actually draws.
    #[must_use]
    pub fn drawn_instances(&self) -> usize {
        self.drawn_instances
    }

    /// Clear-polarity objects that are parsed but not composited.
    #[must_use]
    pub fn skipped_clear(&self) -> usize {
        self.skipped_clear
    }

    /// Regions whose triangulation failed.
    #[must_use]
    pub fn failed_regions(&self) -> usize {
        self.failed_regions
    }

    /// Layer metadata, in draw order.
    #[must_use]
    pub fn layers(&self) -> &[LayerRange] {
        &self.layers
    }

    /// Writes the camera uniform. Call before [`Self::draw`].
    pub fn write_camera(&self, queue: &wgpu::Queue, camera: Camera, viewport: [f32; 2]) {
        let uniform = CameraUniform {
            centre: camera.centre,
            scale: camera.scale,
            min_px: MIN_PIXEL_SIZE,
            viewport,
            _pad: [0.0; 2],
        };
        queue.write_buffer(&self.camera_buffer, 0, bytemuck::bytes_of(&uniform));
    }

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

    /// Records the board draw calls.
    ///
    /// `visible` is indexed by layer position; a missing entry is treated as
    /// visible so a caller that does not track layers still draws the board.
    pub fn draw(&self, pass: &mut wgpu::RenderPass<'_>, visible: &[bool]) {
        pass.set_bind_group(0, &self.bind_group, &[]);

        if let Some(buffer) = self.grid_buffer.as_ref()
            && self.grid_count > 0
        {
            pass.set_pipeline(&self.segments);
            pass.set_vertex_buffer(0, buffer.slice(..));
            pass.draw(0..6, 0..self.grid_count);
        }

        // Draw by the type's place in the default stack: the template's rank 1
        // is the top of the board and paints last, so the order is the rank
        // reversed. The sort is stable, so two layers of one type keep the order
        // the importer gave them.
        let mut order = (0..self.layers.len()).collect::<Vec<_>>();
        order.sort_by_key(|index| std::cmp::Reverse(draw_rank(&self.layers[*index])));

        for index in order {
            let layer = &self.layers[index];
            if !visible.get(index).copied().unwrap_or(true) {
                continue;
            }
            self.draw_regions(pass, layer.triangles.clone());
            if let Some(buffer) = self.segment_buffer.as_ref()
                && !layer.segments.is_empty()
            {
                pass.set_pipeline(&self.segments);
                pass.set_vertex_buffer(0, buffer.slice(..));
                pass.draw(0..6, layer.segments.clone());
            }
            if let Some(buffer) = self.shape_buffer.as_ref()
                && !layer.shapes.is_empty()
            {
                pass.set_pipeline(&self.shapes);
                pass.set_vertex_buffer(0, buffer.slice(..));
                pass.draw(0..6, layer.shapes.clone());
            }
            for gated in &layer.gated {
                self.draw_regions(pass, gated_range(gated, visible).clone());
            }
        }

        if let Some(buffer) = self.labels.buffer.as_ref()
            && self.labels.count > 0
        {
            pass.set_pipeline(&self.segments);
            pass.set_vertex_buffer(0, buffer.slice(..));
            pass.draw(0..6, 0..self.labels.count);
        }

        if let Some(buffer) = self.overlay_buffer.as_ref()
            && self.overlay_count > 0
        {
            pass.set_pipeline(&self.segments);
            pass.set_vertex_buffer(0, buffer.slice(..));
            pass.draw(0..6, 0..self.overlay_count);
        }

        if let Some(buffer) = self.cursor_buffer.as_ref()
            && self.cursor_count > 0
        {
            pass.set_pipeline(&self.segments);
            pass.set_vertex_buffer(0, buffer.slice(..));
            pass.draw(0..6, 0..self.cursor_count);
        }
    }

    /// Draws a global region-vertex range, crossing chunk boundaries.
    fn draw_regions(&self, pass: &mut wgpu::RenderPass<'_>, range: std::ops::Range<u32>) {
        if range.is_empty() {
            return;
        }
        pass.set_pipeline(&self.regions);
        for chunk in &self.triangle_chunks {
            let start = range.start.max(chunk.start);
            let end = range.end.min(chunk.end);
            if start >= end {
                continue;
            }
            pass.set_vertex_buffer(0, chunk.buffer.slice(..));
            pass.draw((start - chunk.start)..(end - chunk.start), 0..1);
        }
    }

    /// Renders one offscreen frame and counts the pixels that are not the clear
    /// colour.
    #[must_use]
    pub fn verify(&self, device: &wgpu::Device, queue: &wgpu::Queue) -> (u32, u32) {
        const SIZE: u32 = 512;
        let total = SIZE * SIZE;

        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("verify"),
            size: wgpu::Extent3d {
                width: SIZE,
                height: SIZE,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: self.format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());

        let bytes_per_row = SIZE * 4;
        let readback = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("verify-readback"),
            size: u64::from(bytes_per_row * SIZE),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });

        let viewport = [SIZE as f32, SIZE as f32];
        let camera = Camera::fit(self.bounds, viewport);
        self.write_camera(queue, camera, viewport);

        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("verify"),
        });
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("verify"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(CLEAR),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            let visible = vec![true; self.layers.len()];
            self.draw(&mut pass, &visible);
        }

        encoder.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo {
                texture: &texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyBufferInfo {
                buffer: &readback,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(bytes_per_row),
                    rows_per_image: Some(SIZE),
                },
            },
            wgpu::Extent3d {
                width: SIZE,
                height: SIZE,
                depth_or_array_layers: 1,
            },
        );
        queue.submit(Some(encoder.finish()));

        let slice = readback.slice(..);
        let (sender, receiver) = std::sync::mpsc::channel();
        slice.map_async(wgpu::MapMode::Read, move |result| {
            let _ = sender.send(result);
        });
        let _ = device.poll(wgpu::PollType::wait_indefinitely());
        let _ = receiver.recv();

        let Ok(data) = slice.get_mapped_range() else {
            return (0, total);
        };
        let mut lit = 0u32;
        if data.len() >= 4 {
            let background = [data[0], data[1], data[2]];
            let (pixels, _) = data.as_chunks::<4>();
            for pixel in pixels {
                let differs = (0..3).any(|channel| {
                    (i32::from(pixel[channel]) - i32::from(background[channel])).abs() > 6
                });
                if differs {
                    lit += 1;
                }
            }
        }
        drop(data);
        readback.unmap();

        (lit, total)
    }
}

/// Objects smaller than this many pixels are dropped in the vertex shader.
///
/// A feature below a pixel is a dotted mess and costs a rasterised triangle
/// each, so it is cheaper and clearer to skip it. The threshold is deliberately
/// under one pixel: a trace that is one pixel wide must still be visible.
/// Kept in the camera uniform for layout compatibility; geometry is no longer
/// culled by size. Only the D-code labels are zoom-gated, in the UI.
pub const MIN_PIXEL_SIZE: f32 = 0.0;

/// The clear colour, shared by every pass so the offscreen check and the window
/// agree on what "background" means.
pub const CLEAR: wgpu::Color = wgpu::Color {
    r: 0.05,
    g: 0.06,
    b: 0.08,
    a: 1.0,
};

/// Where a layer draws, with drills lifted above both copper sides.
///
/// The template keeps drill data under the board (rank 210), but a hole that
/// is under the top pad cannot be seen. Drawing the drill pass at 45 puts it
/// after the top copper (50) and before the top mask (40): the disc punches
/// through both sides, while the top pads are the only ones cut.
fn draw_rank(layer: &LayerRange) -> u16 {
    if layer.kind == LayerKind::Drill {
        45
    } else {
        layer.ty.render_rank()
    }
}

/// The cut pad while the drill is visible, the solid pad while it is hidden.
fn gated_range<'a>(gated: &'a GatedRange, visible: &[bool]) -> &'a std::ops::Range<u32> {
    if visible.get(gated.gate).copied().unwrap_or(true) {
        &gated.cut
    } else {
        &gated.fallback
    }
}

/// Builds the visibility vector for a default view.
///
/// A Gerber viewer shows what the files contain. Hiding documentation layers by
/// default made files with objects in them look empty: the counts were in the
/// table, nothing was on the canvas, and the dim dot was the only clue.
#[must_use]
pub fn default_visibility(layers: &[LayerRange]) -> Vec<bool> {
    vec![true; layers.len()]
}

/// World half-width that draws `pixels` at the given zoom.
fn overlay_half_width(scale: f32, pixels: f32) -> f32 {
    0.5 * pixels.max(0.25) / scale.max(0.000_1)
}

fn build_pipeline(
    device: &wgpu::Device,
    layout: &wgpu::PipelineLayout,
    source: &str,
    label: &str,
    buffers: &[Option<wgpu::VertexBufferLayout<'_>>],
    blend: Option<wgpu::BlendState>,
    format: wgpu::TextureFormat,
) -> RenderPipeline {
    let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some(label),
        source: wgpu::ShaderSource::Wgsl(source.into()),
    });

    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some(label),
        layout: Some(layout),
        vertex: wgpu::VertexState {
            module: &module,
            entry_point: Some("vs_main"),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            buffers,
        },
        fragment: Some(wgpu::FragmentState {
            module: &module,
            entry_point: Some("fs_main"),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format,
                blend,
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        primitive: wgpu::PrimitiveState {
            topology: wgpu::PrimitiveTopology::TriangleList,
            ..Default::default()
        },
        depth_stencil: None,
        multisample: wgpu::MultisampleState::default(),
        multiview_mask: None,
        cache: None,
    })
}

fn upload(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    label: &str,
    bytes: &[u8],
) -> Option<wgpu::Buffer> {
    if bytes.is_empty() {
        return None;
    }
    let buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some(label),
        size: bytes.len() as u64,
        usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    queue.write_buffer(&buffer, 0, bytes);
    Some(buffer)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_stack_follows_the_default_rendering_order() {
        use etcharion_model::LayerType;
        // Rank 1 is the top of the template stack: silkscreen over paste over
        // mask over copper, bottom copper under the inner layers, the border
        // under the documentation, drills under everything.
        let silk = LayerType::SilkscreenTop.render_rank();
        let paste = LayerType::PasteMaskTop.render_rank();
        let mask = LayerType::SoldermaskTop.render_rank();
        let top = LayerType::Top.render_rank();
        let inner = LayerType::Internal.render_rank();
        let bottom = LayerType::Bottom.render_rank();
        let border = LayerType::Border.render_rank();
        let graphic = LayerType::Graphic.render_rank();
        let drill = LayerType::NcPrimary.render_rank();
        assert!(silk < paste && paste < mask && mask < top);
        assert!(top < inner && inner < bottom);
        assert!(bottom < border && border < graphic && graphic < drill);
    }

    #[test]
    fn the_drill_pass_sits_between_top_copper_and_top_mask() {
        let top = LayerRange {
            kind: LayerKind::Copper,
            ty: etcharion_model::LayerType::Top,
            ..LayerRange::default()
        };
        let mask = LayerRange {
            kind: LayerKind::SolderMask,
            ty: etcharion_model::LayerType::SoldermaskTop,
            ..LayerRange::default()
        };
        let drill = LayerRange {
            kind: LayerKind::Drill,
            ty: etcharion_model::LayerType::NcPrimary,
            ..LayerRange::default()
        };
        assert!(draw_rank(&drill) < draw_rank(&top));
        assert!(draw_rank(&mask) < draw_rank(&drill));
    }

    #[test]
    fn a_cut_pad_follows_the_drill_visibility() {
        let gated = GatedRange {
            gate: 1,
            cut: 0..6,
            fallback: 6..12,
        };
        assert_eq!(gated_range(&gated, &[true, true]), &(0..6));
        assert_eq!(gated_range(&gated, &[true, false]), &(6..12));
        assert_eq!(
            gated_range(&gated, &[]),
            &(0..6),
            "a caller without flags sees the hole"
        );
    }

    #[test]
    fn every_layer_is_visible_by_default() {
        let layers = [
            LayerRange {
                kind: LayerKind::Mechanical,
                ..LayerRange::default()
            },
            LayerRange {
                kind: LayerKind::Other,
                ..LayerRange::default()
            },
            LayerRange {
                kind: LayerKind::Copper,
                ..LayerRange::default()
            },
        ];
        assert_eq!(default_visibility(&layers), vec![true, true, true]);
    }

    #[test]
    fn the_shader_mapping_matches_screen_to_world() {
        // The shader sends `(world - centre) * scale` to NDC with y up; the
        // framebuffer turns that into `y * height * 0.5`. If either step flips
        // the sign, the pointer and the board end up on opposite sides of the
        // canvas centre.
        let camera = Camera {
            centre: [10.0, 20.0],
            scale: 8.0,
        };
        let viewport = [1600.0, 900.0];
        let world = [12.0, 22.0];
        let clip = [
            (world[0] - camera.centre[0]) * camera.scale / (viewport[0] * 0.5),
            (world[1] - camera.centre[1]) * camera.scale / (viewport[1] * 0.5),
        ];
        let screen = [
            (clip[0] + 1.0) * viewport[0] * 0.5,
            (1.0 - clip[1]) * viewport[1] * 0.5,
        ];
        let back = camera.screen_to_world(screen, viewport);
        assert!((back[0] - world[0]).abs() < 0.001);
        assert!((back[1] - world[1]).abs() < 0.001);
        assert!(
            screen[1] < viewport[1] * 0.5,
            "world y above the centre is above the screen centre"
        );
    }

    #[test]
    fn the_selection_frame_is_the_same_number_of_pixels_at_any_zoom() {
        for scale in [0.5, 3.46, 150.0, 10_000.0] {
            for pixels in [1.0, 1.5, 3.0] {
                let width = overlay_half_width(scale, pixels) * 2.0 * scale;
                assert!((width - pixels).abs() < 0.001, "scale {scale}: {width}");
            }
        }
    }

    #[test]
    fn zoom_keeps_the_world_point_under_the_cursor() {
        let mut camera = Camera {
            centre: [10.0, 20.0],
            scale: 8.0,
        };
        let viewport = [1600.0, 900.0];
        let anchor = [1200.0, 300.0];
        let before = camera.screen_to_world(anchor, viewport);
        camera.zoom_at(anchor, viewport, 2.0);
        let after = camera.screen_to_world(anchor, viewport);
        assert!((before[0] - after[0]).abs() < 0.001);
        assert!((before[1] - after[1]).abs() < 0.001);
        assert!((camera.scale - 16.0).abs() < 0.001);
    }
}
