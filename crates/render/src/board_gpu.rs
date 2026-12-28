//! Board geometry on the GPU, shared by the viewer and the interactive shell.
//!
//! One [`BoardGpu`] owns the three pipelines, the instance buffers and the
//! camera uniform. Both the offscreen blank-frame check and the egui paint
//! callback go through the same draw call, so the picture in the window and the
//! picture in the test are produced by the same code.

mod buffers;
mod frame;

use etcharion_model::LayerKind;

use crate::grid::{CursorMark, GridSpec};
use crate::regions::RegionChunk;
use crate::scene::{GatedRange, GatedShapeRange, LayerRange, Scene};
use buffers::{PipelineSet, ShaderModules, TriangleChunks, build_pipeline_set, upload_scene};

pub use buffers::BoardBuffers;
pub(crate) use buffers::upload;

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

    /// The same view on a target `factor` times the screen size.
    ///
    /// A render-scale target carries more pixels for the same world view, so
    /// the camera's pixels per millimetre grow with it. Picking keeps the
    /// screen camera; this is only what the offscreen pass is handed.
    #[must_use]
    pub fn scaled(self, factor: f32) -> Self {
        Self {
            centre: self.centre,
            scale: self.scale * factor,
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

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct CameraUniform {
    centre: [f32; 2],
    scale: f32,
    /// Keeps `viewport` on its sixteen-byte boundary.
    _pad: f32,
    viewport: [f32; 2],
    _pad2: [f32; 2],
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
    /// `None` until the list has been uploaded. A rebuilt [`BoardGpu`] starts
    /// empty even when the fingerprint is the same, so it cannot skip the
    /// first upload after recovery.
    key: Option<u64>,
}

/// The board, ready to draw into any render pass.
pub struct BoardGpu {
    /// The pipeline sets built so far, one per sample count the target used.
    ///
    /// A format may support four samples but not two, so a set is built when a
    /// target first asks for its count instead of assuming the whole ladder.
    pipelines: Vec<PipelineSet>,
    layout: wgpu::PipelineLayout,
    modules: ShaderModules,
    bind_group: wgpu::BindGroup,
    camera_buffer: wgpu::Buffer,
    segment_buffer: Option<wgpu::Buffer>,
    shape_buffer: Option<wgpu::Buffer>,
    /// Instanced cut pads and their solid fallbacks.
    gated_shape_buffer: Option<wgpu::Buffer>,
    /// Region, outline-flash and gated vertices, each split into chunks.
    triangle_chunks: TriangleChunks,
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
        let modules = ShaderModules::new(device);
        let pipelines = vec![build_pipeline_set(device, &layout, &modules, format, 1)];
        let (segment_buffer, shape_buffer, gated_shape_buffer, triangle_chunks) =
            upload_scene(device, queue, scene);
        Self {
            pipelines,
            layout,
            modules,
            bind_group,
            camera_buffer,
            segment_buffer,
            shape_buffer,
            gated_shape_buffer,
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
                .zip(default_visibility(&scene.layers))
                .filter(|(_, on)| *on)
                .map(|(layer, _)| {
                    layer.segments.len()
                        + layer.shapes.len()
                        + layer
                            .gated_shapes
                            .iter()
                            .map(|gated| gated.cut.len())
                            .sum::<usize>()
                })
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

    /// Puts the layer ranges in a new draw order without re-uploading.
    ///
    /// `order[new_index] = old_index`; false unless it is a permutation.
    pub fn reorder_layers(&mut self, order: &[usize]) -> bool {
        crate::order::reorder_ranges(&mut self.layers, order)
    }

    /// A handle on the vertex buffers this pass uploaded.
    ///
    /// The shell keeps one so a colour change rewrites the layer's vertices
    /// where they already are, instead of building a pipeline and uploading the
    /// whole board for a hue.
    #[must_use]
    pub fn buffers(&self) -> BoardBuffers {
        BoardBuffers::capture(self)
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
            _pad: 0.0,
            viewport,
            _pad2: [0.0; 2],
        };
        queue.write_buffer(&self.camera_buffer, 0, bytemuck::bytes_of(&uniform));
    }

    /// Records the board draw calls.
    ///
    /// `visible` is indexed by layer position; a missing entry is treated as
    /// visible so a caller that does not track layers still draws the board.
    ///
    /// `under` reverses the stack: every layer paints before the one it used to
    /// paint after, so the bottom of the board wins the overlaps. It is the
    /// compositing switch — the same geometry, read from the other side.
    pub fn draw(&self, pass: &mut wgpu::RenderPass<'_>, visible: &[bool], under: bool) {
        self.draw_with_samples(pass, visible, under, 1);
    }

    /// Builds the pipeline set for `samples` if this board pass lacks it.
    ///
    /// Called from the paint callback with the count the offscreen target
    /// actually got. Building here rather than in [`Self::new`] avoids asking
    /// for a sample count the format does not offer: four samples does not
    /// imply two.
    pub fn ensure_samples(&mut self, device: &wgpu::Device, samples: u32) {
        if self.pipelines.iter().any(|set| set.samples == samples) {
            return;
        }
        let set = build_pipeline_set(
            device,
            &self.layout,
            &self.modules,
            self.format,
            samples.max(1),
        );
        self.pipelines.push(set);
    }

    /// The pipeline set for a sample count, falling back to the first set.
    fn pipelines_for(&self, samples: u32) -> Option<&PipelineSet> {
        self.pipelines
            .iter()
            .find(|set| set.samples == samples)
            .or_else(|| self.pipelines.first())
    }

    /// Records the board draw calls against a target with `samples` samples.
    ///
    /// The multisample count is pipeline state, so an offscreen target has to
    /// ask for the set built for its own count. A count with no set falls back
    /// to a single sample instead of failing validation.
    pub fn draw_with_samples(
        &self,
        pass: &mut wgpu::RenderPass<'_>,
        visible: &[bool],
        under: bool,
        samples: u32,
    ) {
        let Some(pipelines) = self.pipelines_for(samples) else {
            return;
        };
        pass.set_bind_group(0, &self.bind_group, &[]);

        if let Some(buffer) = self.grid_buffer.as_ref()
            && self.grid_count > 0
        {
            pass.set_pipeline(&pipelines.segments);
            pass.set_vertex_buffer(0, buffer.slice(..));
            pass.draw(0..4, 0..self.grid_count);
        }

        let order = draw_order(&self.layers, under);

        for index in order {
            let layer = &self.layers[index];
            if !visible.get(index).copied().unwrap_or(true) {
                continue;
            }
            self.draw_regions(
                pass,
                pipelines,
                &self.triangle_chunks.regions,
                layer.triangles.clone(),
            );
            // Traces go under the pads, as they do in the files: a pad is the
            // copper a trace reaches, not a window the trace shows through.
            if let Some(buffer) = self.segment_buffer.as_ref()
                && !layer.segments.is_empty()
            {
                pass.set_pipeline(&pipelines.segments);
                pass.set_vertex_buffer(0, buffer.slice(..));
                pass.draw(0..4, layer.segments.clone());
            }
            for gated in &layer.gated {
                self.draw_regions(
                    pass,
                    pipelines,
                    &self.triangle_chunks.gated,
                    gated_range(gated, visible).clone(),
                );
            }
            // Pads last, whatever shape they are: a flash drawn as an outline
            // used to sit under the traces and read as an unfinished picture.
            self.draw_regions(
                pass,
                pipelines,
                &self.triangle_chunks.flashes,
                layer.flash_triangles.clone(),
            );
            if let Some(buffer) = self.shape_buffer.as_ref()
                && !layer.shapes.is_empty()
            {
                pass.set_pipeline(&pipelines.shapes);
                pass.set_vertex_buffer(0, buffer.slice(..));
                pass.draw(0..4, layer.shapes.clone());
            }
            if let Some(buffer) = self.gated_shape_buffer.as_ref() {
                let mut bound = false;
                for gated in &layer.gated_shapes {
                    let range = gated_shape_range(gated, visible).clone();
                    if range.is_empty() {
                        continue;
                    }
                    if !bound {
                        pass.set_pipeline(&pipelines.shapes);
                        pass.set_vertex_buffer(0, buffer.slice(..));
                        bound = true;
                    }
                    pass.draw(0..4, range);
                }
            }
        }

        if let Some(buffer) = self.labels.buffer.as_ref()
            && self.labels.count > 0
        {
            pass.set_pipeline(&pipelines.segments);
            pass.set_vertex_buffer(0, buffer.slice(..));
            pass.draw(0..4, 0..self.labels.count);
        }

        if let Some(buffer) = self.overlay_buffer.as_ref()
            && self.overlay_count > 0
        {
            pass.set_pipeline(&pipelines.segments);
            pass.set_vertex_buffer(0, buffer.slice(..));
            pass.draw(0..4, 0..self.overlay_count);
        }

        if let Some(buffer) = self.cursor_buffer.as_ref()
            && self.cursor_count > 0
        {
            pass.set_pipeline(&pipelines.segments);
            pass.set_vertex_buffer(0, buffer.slice(..));
            pass.draw(0..4, 0..self.cursor_count);
        }
    }

    /// Draws a global region-vertex range, crossing chunk boundaries.
    fn draw_regions(
        &self,
        pass: &mut wgpu::RenderPass<'_>,
        pipelines: &PipelineSet,
        chunks: &[RegionChunk],
        range: std::ops::Range<u32>,
    ) {
        if range.is_empty() {
            return;
        }
        pass.set_pipeline(&pipelines.regions);
        for chunk in chunks {
            let Some(local) = crate::regions::chunk_range(&range, chunk.start, chunk.end) else {
                continue;
            };
            pass.set_vertex_buffer(0, chunk.buffer.slice(..));
            pass.draw(local, 0..1);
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
            self.draw(&mut pass, &visible, false);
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

/// The order the layers paint in: bottom first, drills over everything.
///
/// The board order is the table order, top of the stack first, so the draw order
/// is its reverse. Drill data is lifted to the end: a hole is drawn as a dark
/// disc, and a disc under a pad can only be seen through the hole the pad cuts
/// for it — the cut is a triangle fan, which covers nothing at a zoom where the
/// hole is a fraction of a pixel, and the hole vanished. Over the top the disc is
/// antialiased like any other shape and stays visible at every zoom.
///
/// `under` reverses the result: the compositing view reads the same geometry
/// from the other side.
pub(crate) fn draw_order(layers: &[LayerRange], under: bool) -> Vec<usize> {
    let mut order = (0..layers.len()).rev().collect::<Vec<_>>();
    order.sort_by_key(|index| layers[*index].kind == LayerKind::Drill);
    if under {
        order.reverse();
    }
    order
}

/// The clear colour, shared by every pass so the offscreen check and the window
/// agree on what "background" means.
pub const CLEAR: wgpu::Color = wgpu::Color {
    r: 0.05,
    g: 0.06,
    b: 0.08,
    a: 1.0,
};

fn gated_range<'a>(gated: &'a GatedRange, visible: &[bool]) -> &'a std::ops::Range<u32> {
    if visible.get(gated.gate).copied().unwrap_or(true) {
        &gated.cut
    } else {
        &gated.fallback
    }
}

fn gated_shape_range<'a>(gated: &'a GatedShapeRange, visible: &[bool]) -> &'a std::ops::Range<u32> {
    if visible.get(gated.gate).copied().unwrap_or(true) {
        &gated.cut
    } else {
        &gated.fallback
    }
}

/// Builds the visibility vector for a default view.
///
/// The viewer opens on the fabrication layers, as the window does: mechanical
/// and other documentation layers are in the table with their counts and a
/// click away, but a board whose fab drawings were drawn by default measured
/// four times slower than the one on screen.
#[must_use]
pub fn default_visibility(layers: &[LayerRange]) -> Vec<bool> {
    layers
        .iter()
        .map(|layer| !matches!(layer.kind, LayerKind::Mechanical | LayerKind::Other))
        .collect()
}

/// World half-width that draws `pixels` at the given zoom.
fn overlay_half_width(scale: f32, pixels: f32) -> f32 {
    0.5 * pixels.max(0.25) / scale.max(0.000_1)
}

#[cfg(test)]
#[path = "board_gpu_tests.rs"]
mod tests;
