//! The scene side of the board pass: vertex buffers, their chunks and the three
//! pipelines.
//!
//! The vertex layouts here are the bridge between a `scene` instance and the
//! shaders in `shaders/`, so they sit next to the uploads that fill them rather
//! than next to the draw call that binds them.

use wgpu::RenderPipeline;

use crate::board_gpu::BoardGpu;
use crate::regions::{RegionChunk, chunk_range, upload_regions};
use crate::scene::{LayerRange, RegionVertex, Scene, SegmentInstance, ShapeInstance};

const SEGMENT_SHADER: &str = include_str!("../../shaders/segment.wgsl");
const SHAPE_SHADER: &str = include_str!("../../shaders/shape.wgsl");
const REGION_SHADER: &str = include_str!("../../shaders/region.wgsl");

/// The three vertex streams, each split into per-buffer chunks.
#[derive(Clone, Default)]
pub(super) struct TriangleChunks {
    /// Draw-coloured region vertices.
    pub(super) regions: Vec<RegionChunk>,
    /// Flash-coloured outline and macro vertices.
    pub(super) flashes: Vec<RegionChunk>,
    /// Cut pads and their solid fallbacks.
    pub(super) gated: Vec<RegionChunk>,
}

/// Uploads the region, flash and gated vertex streams.
fn upload_triangle_chunks(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    scene: &Scene,
) -> TriangleChunks {
    TriangleChunks {
        regions: upload_regions(device, queue, &scene.triangles),
        flashes: upload_regions(device, queue, &scene.flash_triangles),
        gated: upload_regions(device, queue, &scene.gated_triangles),
    }
}

/// The segment instance's four attributes, in buffer order.
const SEGMENT_ATTRIBUTES: [wgpu::VertexAttribute; 4] = [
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
];

/// The shape instance's seven attributes, in buffer order.
const SHAPE_ATTRIBUTES: [wgpu::VertexAttribute; 7] = [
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
    wgpu::VertexAttribute {
        format: wgpu::VertexFormat::Float32x2,
        offset: 40,
        shader_location: 5,
    },
    wgpu::VertexAttribute {
        format: wgpu::VertexFormat::Float32,
        offset: 48,
        shader_location: 6,
    },
];

/// The region vertex's position and colour.
const REGION_ATTRIBUTES: [wgpu::VertexAttribute; 2] = [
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
];

/// The three pipelines for one sample count.
pub(super) struct PipelineSet {
    pub(super) samples: u32,
    pub(super) segments: RenderPipeline,
    pub(super) shapes: RenderPipeline,
    pub(super) regions: RenderPipeline,
}

/// The shader modules, compiled once and shared by every sample-count set.
pub(super) struct ShaderModules {
    segment: wgpu::ShaderModule,
    shape: wgpu::ShaderModule,
    region: wgpu::ShaderModule,
}

impl ShaderModules {
    pub(super) fn new(device: &wgpu::Device) -> Self {
        Self {
            segment: shader_module(device, "segment", SEGMENT_SHADER),
            shape: shader_module(device, "shape", SHAPE_SHADER),
            region: shader_module(device, "region", REGION_SHADER),
        }
    }
}

/// What a pipeline is built for: the target format and its shape.
struct PipelineTarget {
    format: wgpu::TextureFormat,
    /// A four-vertex strip rather than a triangle list.
    quad: bool,
    samples: u32,
}

/// Builds the segment, shape and region pipelines for one sample count.
///
/// The set is built on demand for the sample count the offscreen target
/// actually got: a format may support four samples but not two, so no count
/// may be assumed from the highest one.
pub(super) fn build_pipeline_set(
    device: &wgpu::Device,
    layout: &wgpu::PipelineLayout,
    modules: &ShaderModules,
    format: wgpu::TextureFormat,
    samples: u32,
) -> PipelineSet {
    let segments = build_pipeline(
        device,
        layout,
        &modules.segment,
        "segment",
        &[Some(wgpu::VertexBufferLayout {
            array_stride: SegmentInstance::SIZE,
            step_mode: wgpu::VertexStepMode::Instance,
            attributes: &SEGMENT_ATTRIBUTES,
        })],
        PipelineTarget {
            format,
            quad: true,
            samples,
        },
    );
    let shapes = build_pipeline(
        device,
        layout,
        &modules.shape,
        "shape",
        &[Some(wgpu::VertexBufferLayout {
            array_stride: ShapeInstance::SIZE,
            step_mode: wgpu::VertexStepMode::Instance,
            attributes: &SHAPE_ATTRIBUTES,
        })],
        PipelineTarget {
            format,
            quad: true,
            samples,
        },
    );
    let regions = build_pipeline(
        device,
        layout,
        &modules.region,
        "region",
        &[Some(wgpu::VertexBufferLayout {
            array_stride: RegionVertex::SIZE,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &REGION_ATTRIBUTES,
        })],
        PipelineTarget {
            format,
            quad: false,
            samples,
        },
    );
    PipelineSet {
        samples,
        segments,
        shapes,
        regions,
    }
}

fn shader_module(device: &wgpu::Device, label: &str, source: &str) -> wgpu::ShaderModule {
    device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some(label),
        source: wgpu::ShaderSource::Wgsl(source.into()),
    })
}

/// The vertex buffers a scene needs.
pub(super) fn upload_scene(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    scene: &Scene,
) -> (
    Option<wgpu::Buffer>,
    Option<wgpu::Buffer>,
    Option<wgpu::Buffer>,
    TriangleChunks,
) {
    let segment_buffer = upload(
        device,
        queue,
        "segments",
        bytemuck::cast_slice(&scene.segments),
    );
    let shape_buffer = upload(device, queue, "shapes", bytemuck::cast_slice(&scene.shapes));
    let gated_shape_buffer = upload(
        device,
        queue,
        "gated-shapes",
        bytemuck::cast_slice(&scene.gated_shapes),
    );
    let triangle_chunks = upload_triangle_chunks(device, queue, scene);
    (
        segment_buffer,
        shape_buffer,
        gated_shape_buffer,
        triangle_chunks,
    )
}

/// The vertex buffers a built board pass uploaded, kept apart from the pass.
///
/// A colour change rewrites one layer's vertices in place. The buffers are
/// handles to the same GPU memory the pass draws from, so a caller outside the
/// paint callback — where the board pass lives — can repaint a hue without
/// building a pipeline, a scene or a second upload of the board.
#[derive(Clone, Default)]
pub struct BoardBuffers {
    segments: Option<wgpu::Buffer>,
    shapes: Option<wgpu::Buffer>,
    gated_shapes: Option<wgpu::Buffer>,
    triangles: TriangleChunks,
    layers: Vec<LayerRange>,
}

impl BoardBuffers {
    /// Copies the handles out of a board pass.
    pub(super) fn capture(gpu: &BoardGpu) -> Self {
        Self {
            segments: gpu.segment_buffer.clone(),
            shapes: gpu.shape_buffer.clone(),
            gated_shapes: gpu.gated_shape_buffer.clone(),
            triangles: gpu.triangle_chunks.clone(),
            layers: gpu.layers.clone(),
        }
    }

    /// Puts the stored layer ranges in a new draw order.
    ///
    /// The buffer handles stay the same; only the index a later recolour reads
    /// follows the board stack. False unless `order` is a permutation.
    pub fn reorder_layers(&mut self, order: &[usize]) -> bool {
        crate::order::reorder_ranges(&mut self.layers, order)
    }

    /// Repaints one layer's vertices already on the GPU.
    ///
    /// The scene holds the new colours and the positions it held before, so the
    /// rewritten slices are the same bytes with a new hue: no pipeline is
    /// built, no region is triangulated and no other layer is uploaded.
    pub fn recolour(&self, queue: &wgpu::Queue, scene: &Scene, layer: usize) {
        let Some(range) = self.layers.get(layer) else {
            return;
        };
        write_instances(
            queue,
            &self.segments,
            &range.segments,
            &scene.segments,
            SegmentInstance::SIZE,
        );
        write_instances(
            queue,
            &self.shapes,
            &range.shapes,
            &scene.shapes,
            ShapeInstance::SIZE,
        );
        write_regions(
            queue,
            &self.triangles.regions,
            &range.triangles,
            &scene.triangles,
        );
        write_regions(
            queue,
            &self.triangles.flashes,
            &range.flash_triangles,
            &scene.flash_triangles,
        );
        for gated in &range.gated {
            write_regions(
                queue,
                &self.triangles.gated,
                &gated.cut,
                &scene.gated_triangles,
            );
            write_regions(
                queue,
                &self.triangles.gated,
                &gated.fallback,
                &scene.gated_triangles,
            );
        }
        for gated in &range.gated_shapes {
            write_instances(
                queue,
                &self.gated_shapes,
                &gated.cut,
                &scene.gated_shapes,
                ShapeInstance::SIZE,
            );
            write_instances(
                queue,
                &self.gated_shapes,
                &gated.fallback,
                &scene.gated_shapes,
                ShapeInstance::SIZE,
            );
        }
    }
}

/// Rewrites one instance range of a single-buffer stream.
fn write_instances<T: bytemuck::Pod>(
    queue: &wgpu::Queue,
    buffer: &Option<wgpu::Buffer>,
    range: &std::ops::Range<u32>,
    data: &[T],
    stride: u64,
) {
    let Some(buffer) = buffer else {
        return;
    };
    let Some(slice) = data.get(range.start as usize..range.end as usize) else {
        return;
    };
    if slice.is_empty() {
        return;
    }
    queue.write_buffer(
        buffer,
        u64::from(range.start) * stride,
        bytemuck::cast_slice(slice),
    );
}

/// Rewrites one vertex range of a chunked stream, chunk by chunk.
fn write_regions(
    queue: &wgpu::Queue,
    chunks: &[RegionChunk],
    range: &std::ops::Range<u32>,
    vertices: &[RegionVertex],
) {
    for chunk in chunks {
        let Some(local) = chunk_range(range, chunk.start, chunk.end) else {
            continue;
        };
        let first = (chunk.start + local.start) as usize;
        let last = (chunk.start + local.end) as usize;
        let Some(slice) = vertices.get(first..last) else {
            continue;
        };
        queue.write_buffer(
            &chunk.buffer,
            u64::from(local.start) * RegionVertex::SIZE,
            bytemuck::cast_slice(slice),
        );
    }
}

fn build_pipeline(
    device: &wgpu::Device,
    layout: &wgpu::PipelineLayout,
    module: &wgpu::ShaderModule,
    label: &str,
    buffers: &[Option<wgpu::VertexBufferLayout<'_>>],
    target: PipelineTarget,
) -> RenderPipeline {
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some(label),
        layout: Some(layout),
        vertex: wgpu::VertexState {
            module,
            entry_point: Some("vs_main"),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            buffers,
        },
        fragment: Some(wgpu::FragmentState {
            module,
            entry_point: Some("fs_main"),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format: target.format,
                blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        primitive: wgpu::PrimitiveState {
            // An instanced quad is a four-vertex strip: two triangles with four
            // vertex shader runs instead of six. On the heavy board that is a
            // sixth of the frame.
            topology: if target.quad {
                wgpu::PrimitiveTopology::TriangleStrip
            } else {
                wgpu::PrimitiveTopology::TriangleList
            },
            ..Default::default()
        },
        depth_stencil: None,
        multisample: wgpu::MultisampleState {
            count: target.samples,
            ..Default::default()
        },
        multiview_mask: None,
        cache: None,
    })
}

/// Makes one vertex buffer, or nothing when there are no bytes to hold.
///
/// Shared with the region pass: the two uploads were identical, and one copy
/// cannot drift from the other.
pub(crate) fn upload(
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
