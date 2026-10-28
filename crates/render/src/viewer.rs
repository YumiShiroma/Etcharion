//! The 0.0.1 board viewer.
//!
//! A raw winit window and three wgpu pipelines: capsules for traces and arcs,
//! rounded boxes for flashes, triangles for regions. There is no egui yet; the
//! interface arrives with the shell in a later step. The point of this binary is
//! to answer whether a million primitives can be drawn at frame rate, on a real
//! board, on both GPUs.

use std::sync::Arc;
use std::time::{Duration, Instant};

use etcharion_model::Board;
use wgpu::RenderPipeline;
use winit::application::ApplicationHandler;
use winit::dpi::LogicalSize;
use winit::event::{ElementState, MouseButton, MouseScrollDelta, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::{Key, NamedKey};
use winit::window::{Window, WindowId};

use crate::adapter::{self, GpuPreference};
use crate::error::RenderError;
use crate::scene::{RegionVertex, Scene, SegmentInstance, ShapeInstance};

const SEGMENT_SHADER: &str = include_str!("../shaders/segment.wgsl");
const SHAPE_SHADER: &str = include_str!("../shaders/shape.wgsl");
const REGION_SHADER: &str = include_str!("../shaders/region.wgsl");

/// Viewer options.
#[derive(Clone, Debug)]
pub struct ViewerOptions {
    /// Which adapter to ask for.
    pub preference: GpuPreference,
    /// Window title.
    pub title: String,
    /// Exit after this many frames; `None` keeps the window open.
    pub frames: Option<u32>,
    /// Request vertical sync. Off by default so throughput is measurable.
    pub vsync: bool,
    /// Skip mechanical and unclassified layers, which hold documentation
    /// artwork rather than fabrication geometry. On by default, as in every
    /// CAM viewer: those layers duplicate the copper and cost four times the
    /// frame time.
    pub hide_documentation: bool,
    /// Window size in logical pixels.
    pub width: u32,
    /// Window height in logical pixels.
    pub height: u32,
}

impl Default for ViewerOptions {
    fn default() -> Self {
        Self {
            preference: GpuPreference::default(),
            title: "Etcharion".to_owned(),
            frames: None,
            vsync: false,
            hide_documentation: true,
            width: 1600,
            height: 900,
        }
    }
}

/// What the viewer measured.
#[derive(Clone, Debug)]
pub struct ViewerReport {
    /// Chosen adapter.
    pub adapter: String,
    /// Layers in the board.
    pub layers: usize,
    /// Parsed primitives.
    pub objects: usize,
    /// GPU instances and vertices built from them.
    pub instances: usize,
    /// Instances actually drawn after the documentation filter.
    pub drawn_instances: usize,
    /// Clear-polarity objects that were not composited.
    pub skipped_clear: usize,
    /// Regions whose triangulation failed.
    pub failed_regions: usize,
    /// Frames presented.
    pub frames: u64,
    /// Measured frame intervals.
    pub frame_times: Vec<Duration>,
    /// Pixels lit by the offscreen verification frame.
    pub lit_pixels: u32,
    /// Pixels in the verification frame.
    pub total_pixels: u32,
}

impl ViewerReport {
    /// Median frame interval.
    #[must_use]
    pub fn median_frame(&self) -> Duration {
        if self.frame_times.is_empty() {
            return Duration::ZERO;
        }
        let mut sorted = self.frame_times.clone();
        sorted.sort_unstable();
        sorted[sorted.len() / 2]
    }

    /// Frames per second implied by the median interval.
    #[must_use]
    pub fn fps(&self) -> f64 {
        let median = self.median_frame();
        if median.is_zero() {
            0.0
        } else {
            1.0 / median.as_secs_f64()
        }
    }

    /// Multi-line summary for stdout and the benchmark log.
    #[must_use]
    pub fn summary(&self) -> String {
        format!(
            "adapter: {}\nlayers: {}\nobjects: {}\ngpu instances: {}\ndrawn instances: {}\nskipped clear: {}\nfailed regions: {}\nframes: {}\nmedian frame: {:.3} ms ({:.1} fps)\nlit pixels: {}/{}",
            self.adapter,
            self.layers,
            self.objects,
            self.instances,
            self.drawn_instances,
            self.skipped_clear,
            self.failed_regions,
            self.frames,
            self.median_frame().as_secs_f64() * 1_000.0,
            self.fps(),
            self.lit_pixels,
            self.total_pixels,
        )
    }
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct CameraUniform {
    centre: [f32; 2],
    scale: f32,
    _pad: f32,
    viewport: [f32; 2],
    _pad2: [f32; 2],
}

#[derive(Clone, Copy, Debug)]
struct Camera {
    centre: [f32; 2],
    scale: f32,
}

impl Camera {
    fn fit(bounds: [f32; 4], viewport: [f32; 2]) -> Self {
        let width = (bounds[2] - bounds[0]).max(0.001);
        let height = (bounds[3] - bounds[1]).max(0.001);
        let scale = (viewport[0] / width).min(viewport[1] / height) * 0.92;
        Self {
            centre: [(bounds[0] + bounds[2]) * 0.5, (bounds[1] + bounds[3]) * 0.5],
            scale: scale.max(0.001),
        }
    }

    fn screen_to_world(self, point: [f32; 2], viewport: [f32; 2]) -> [f32; 2] {
        [
            self.centre[0] + (point[0] - viewport[0] * 0.5) / self.scale,
            self.centre[1] - (point[1] - viewport[1] * 0.5) / self.scale,
        ]
    }

    fn uniform(self, viewport: [f32; 2]) -> CameraUniform {
        CameraUniform {
            centre: self.centre,
            scale: self.scale,
            _pad: 0.0,
            viewport,
            _pad2: [0.0; 2],
        }
    }
}

/// Runs the viewer until the window closes.
///
/// # Errors
///
/// Returns [`RenderError`] when adapter selection, surface configuration or
/// device creation fails.
pub fn run_viewer(board: Board, options: ViewerOptions) -> Result<ViewerReport, RenderError> {
    let event_loop = EventLoop::new().map_err(|error| RenderError::EventLoop(error.to_string()))?;
    event_loop.set_control_flow(ControlFlow::Poll);

    let mut app = ViewerApp {
        scene: Scene::build(&board),
        objects: board.object_count(),
        layers: board.layers.len(),
        options,
        state: None,
        report: None,
        failure: None,
    };

    event_loop
        .run_app(&mut app)
        .map_err(|error| RenderError::EventLoop(error.to_string()))?;

    if let Some(failure) = app.failure {
        return Err(failure);
    }

    app.report.ok_or_else(|| {
        RenderError::EventLoop("the viewer exited before presenting a frame".to_owned())
    })
}

struct Gpu {
    window: Arc<Window>,
    surface: wgpu::Surface<'static>,
    device: wgpu::Device,
    queue: wgpu::Queue,
    config: wgpu::SurfaceConfiguration,
    segments: RenderPipeline,
    shapes: RenderPipeline,
    regions: RenderPipeline,
    bind_group: wgpu::BindGroup,
    camera_buffer: wgpu::Buffer,
    segment_buffer: Option<wgpu::Buffer>,
    shape_buffer: Option<wgpu::Buffer>,
    triangle_buffer: Option<wgpu::Buffer>,
    adapter_name: String,
    camera: Camera,
    viewport: [f32; 2],
    cursor: [f32; 2],
    dragging: bool,
    frames: u64,
    lit_pixels: u32,
    total_pixels: u32,
    frame_times: Vec<Duration>,
    last_frame: Option<Instant>,
}

struct ViewerApp {
    scene: Scene,
    objects: usize,
    layers: usize,
    options: ViewerOptions,
    state: Option<Gpu>,
    report: Option<ViewerReport>,
    failure: Option<RenderError>,
}

impl ViewerApp {
    fn fail(&mut self, event_loop: &ActiveEventLoop, error: RenderError) {
        self.failure = Some(error);
        event_loop.exit();
    }

    fn finish(&mut self, event_loop: &ActiveEventLoop) {
        if let Some(state) = self.state.as_ref() {
            let drawn_instances: usize = self
                .scene
                .layers
                .iter()
                .filter(|layer| {
                    !(self.options.hide_documentation
                        && matches!(
                            layer.kind,
                            etcharion_model::LayerKind::Mechanical
                                | etcharion_model::LayerKind::Other
                        ))
                })
                .map(|layer| layer.segments.len() + layer.shapes.len())
                .sum();

            self.report = Some(ViewerReport {
                adapter: state.adapter_name.clone(),
                layers: self.layers,
                objects: self.objects,
                instances: self.scene.primitive_count(),
                drawn_instances,
                skipped_clear: self.scene.skipped_clear,
                failed_regions: self.scene.failed_regions,
                frames: state.frames,
                frame_times: state.frame_times.clone(),
                lit_pixels: state.lit_pixels,
                total_pixels: state.total_pixels,
            });
        }
        event_loop.exit();
    }

    fn fit(&mut self) {
        if let Some(state) = self.state.as_mut() {
            state.camera = Camera::fit(self.scene.bounds, state.viewport);
        }
    }

    fn render(&mut self, event_loop: &ActiveEventLoop) {
        let Some(state) = self.state.as_mut() else {
            return;
        };

        let now = Instant::now();
        if let Some(previous) = state.last_frame {
            state.frame_times.push(now - previous);
        }
        state.last_frame = Some(now);

        let frame = match state.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(frame)
            | wgpu::CurrentSurfaceTexture::Suboptimal(frame) => frame,
            wgpu::CurrentSurfaceTexture::Outdated | wgpu::CurrentSurfaceTexture::Lost => {
                state.surface.configure(&state.device, &state.config);
                state.window.request_redraw();
                return;
            }
            wgpu::CurrentSurfaceTexture::Timeout | wgpu::CurrentSurfaceTexture::Occluded => {
                state.window.request_redraw();
                return;
            }
            other => {
                self.fail(
                    event_loop,
                    RenderError::Surface(format!("cannot acquire a frame: {other:?}")),
                );
                return;
            }
        };

        let view = frame
            .texture
            .create_view(&wgpu::TextureViewDescriptor::default());

        let uniform = state.camera.uniform(state.viewport);
        state
            .queue
            .write_buffer(&state.camera_buffer, 0, bytemuck::bytes_of(&uniform));

        let mut encoder = state
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("etcharion-frame"),
            });

        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("board"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color {
                            r: 0.05,
                            g: 0.06,
                            b: 0.08,
                            a: 1.0,
                        }),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });

            pass.set_bind_group(0, &state.bind_group, &[]);

            for layer in &self.scene.layers {
                if self.options.hide_documentation
                    && matches!(
                        layer.kind,
                        etcharion_model::LayerKind::Mechanical | etcharion_model::LayerKind::Other
                    )
                {
                    continue;
                }
                if !layer.triangles.is_empty()
                    && let Some(buffer) = state.triangle_buffer.as_ref()
                {
                    pass.set_pipeline(&state.regions);
                    pass.set_vertex_buffer(0, buffer.slice(..));
                    pass.draw(layer.triangles.clone(), 0..1);
                }
                if !layer.segments.is_empty()
                    && let Some(buffer) = state.segment_buffer.as_ref()
                {
                    pass.set_pipeline(&state.segments);
                    pass.set_vertex_buffer(0, buffer.slice(..));
                    pass.draw(0..6, layer.segments.clone());
                }
                if !layer.shapes.is_empty()
                    && let Some(buffer) = state.shape_buffer.as_ref()
                {
                    pass.set_pipeline(&state.shapes);
                    pass.set_vertex_buffer(0, buffer.slice(..));
                    pass.draw(0..6, layer.shapes.clone());
                }
            }
        }

        state.queue.submit(Some(encoder.finish()));
        state.queue.present(frame);
        state.frames += 1;

        if let Some(limit) = self.options.frames
            && state.frames >= u64::from(limit)
        {
            self.finish(event_loop);
            return;
        }

        state.window.request_redraw();
    }
}

impl ApplicationHandler for ViewerApp {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.state.is_some() {
            return;
        }

        let attributes = Window::default_attributes()
            .with_title(self.options.title.clone())
            .with_inner_size(LogicalSize::new(
                f64::from(self.options.width),
                f64::from(self.options.height),
            ));

        let window = match event_loop.create_window(attributes) {
            Ok(window) => Arc::new(window),
            Err(error) => {
                self.fail(event_loop, RenderError::Window(error.to_string()));
                return;
            }
        };

        let mut descriptor = wgpu::InstanceDescriptor::new_with_display_handle(Box::new(
            event_loop.owned_display_handle(),
        ));
        descriptor.backends = wgpu::Backends::VULKAN;
        let instance = wgpu::Instance::new(descriptor);

        let surface = match instance.create_surface(window.clone()) {
            Ok(surface) => surface,
            Err(error) => {
                self.fail(event_loop, RenderError::Surface(error.to_string()));
                return;
            }
        };

        let adapters = pollster::block_on(instance.enumerate_adapters(wgpu::Backends::VULKAN));
        let index = match adapter::select_index(&adapters, self.options.preference) {
            Ok(index) => index,
            Err(error) => {
                self.fail(event_loop, error);
                return;
            }
        };
        let adapter = &adapters[index];
        let adapter_name = adapter::describe(index, &adapter.get_info());

        let (device, queue) =
            match pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
                label: Some("etcharion"),
                ..Default::default()
            })) {
                Ok(pair) => pair,
                Err(error) => {
                    self.fail(event_loop, RenderError::Device(error.to_string()));
                    return;
                }
            };

        let size = window.inner_size();
        let Some(mut config) = surface.get_default_config(adapter, size.width, size.height) else {
            self.fail(
                event_loop,
                RenderError::SurfaceConfig {
                    width: size.width,
                    height: size.height,
                },
            );
            return;
        };
        config.present_mode = if self.options.vsync {
            wgpu::PresentMode::AutoVsync
        } else {
            wgpu::PresentMode::AutoNoVsync
        };
        surface.configure(&device, &config);

        let camera_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("camera"),
            size: std::mem::size_of::<CameraUniform>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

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

        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("board"),
            bind_group_layouts: &[Some(&bind_group_layout)],
            immediate_size: 0,
        });

        let blend = Some(wgpu::BlendState::ALPHA_BLENDING);

        let segments = build_pipeline(
            &device,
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
            config.format,
        );

        let shapes = build_pipeline(
            &device,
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
            config.format,
        );

        let regions = build_pipeline(
            &device,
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
            config.format,
        );

        let segment_buffer = upload(
            &device,
            &queue,
            "segments",
            bytemuck::cast_slice(&self.scene.segments),
        );
        let shape_buffer = upload(
            &device,
            &queue,
            "shapes",
            bytemuck::cast_slice(&self.scene.shapes),
        );
        let triangle_buffer = upload(
            &device,
            &queue,
            "regions",
            bytemuck::cast_slice(&self.scene.triangles),
        );

        let (lit_pixels, total_pixels) = verify_frame(
            &device,
            &queue,
            config.format,
            &bind_group,
            &camera_buffer,
            (&segments, &shapes, &regions),
            (
                segment_buffer.as_ref(),
                shape_buffer.as_ref(),
                triangle_buffer.as_ref(),
            ),
            &self.scene.layers,
            self.scene.bounds,
        );
        println!("verify: {lit_pixels}/{total_pixels} pixels lit in an offscreen frame");

        let viewport = [size.width as f32, size.height as f32];
        let camera = Camera::fit(self.scene.bounds, viewport);

        self.state = Some(Gpu {
            window,
            surface,
            device,
            queue,
            config,
            segments,
            shapes,
            regions,
            bind_group,
            camera_buffer,
            segment_buffer,
            shape_buffer,
            triangle_buffer,
            adapter_name,
            camera,
            viewport,
            cursor: [0.0, 0.0],
            dragging: false,
            frames: 0,
            lit_pixels,
            total_pixels,
            frame_times: Vec::new(),
            last_frame: None,
        });

        if let Some(state) = self.state.as_ref() {
            state.window.request_redraw();
        }
    }

    fn window_event(
        &mut self,
        event_loop: &ActiveEventLoop,
        _window_id: WindowId,
        event: WindowEvent,
    ) {
        match event {
            WindowEvent::CloseRequested => self.finish(event_loop),
            WindowEvent::KeyboardInput { event, .. } => {
                if event.state != ElementState::Pressed {
                    return;
                }
                match event.logical_key {
                    Key::Named(NamedKey::Escape) => self.finish(event_loop),
                    Key::Character(key) if key.eq_ignore_ascii_case("f") => self.fit(),
                    _ => {}
                }
            }
            WindowEvent::CursorMoved { position, .. } => {
                let point = [position.x as f32, position.y as f32];
                if let Some(state) = self.state.as_mut() {
                    let previous = state.cursor;
                    state.cursor = point;
                    if state.dragging {
                        let dx = (point[0] - previous[0]) / state.camera.scale;
                        let dy = (point[1] - previous[1]) / state.camera.scale;
                        state.camera.centre[0] -= dx;
                        state.camera.centre[1] += dy;
                    }
                }
            }
            WindowEvent::MouseInput {
                state: pressed,
                button,
                ..
            } => {
                if button == MouseButton::Left
                    && let Some(gpu) = self.state.as_mut()
                {
                    gpu.dragging = pressed == ElementState::Pressed;
                }
            }
            WindowEvent::MouseWheel { delta, .. } => {
                let steps = match delta {
                    MouseScrollDelta::LineDelta(_, y) => f32::from(y as i16),
                    MouseScrollDelta::PixelDelta(position) => (position.y / 60.0) as f32,
                };
                if let Some(state) = self.state.as_mut() {
                    let before = state.camera.screen_to_world(state.cursor, state.viewport);
                    state.camera.scale *= 1.15_f32.powf(steps);
                    let after = state.camera.screen_to_world(state.cursor, state.viewport);
                    state.camera.centre[0] += before[0] - after[0];
                    state.camera.centre[1] += before[1] - after[1];
                }
            }
            WindowEvent::Resized(size) => {
                if let Some(state) = self.state.as_mut()
                    && size.width > 0
                    && size.height > 0
                {
                    state.config.width = size.width;
                    state.config.height = size.height;
                    state.viewport = [size.width as f32, size.height as f32];
                    state.surface.configure(&state.device, &state.config);
                }
            }
            WindowEvent::RedrawRequested => self.render(event_loop),
            _ => {}
        }
    }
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

#[allow(clippy::too_many_arguments)]
fn verify_frame(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    format: wgpu::TextureFormat,
    bind_group: &wgpu::BindGroup,
    camera_buffer: &wgpu::Buffer,
    pipelines: (
        &wgpu::RenderPipeline,
        &wgpu::RenderPipeline,
        &wgpu::RenderPipeline,
    ),
    buffers: (
        Option<&wgpu::Buffer>,
        Option<&wgpu::Buffer>,
        Option<&wgpu::Buffer>,
    ),
    layers: &[crate::scene::LayerRange],
    bounds: [f32; 4],
) -> (u32, u32) {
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
        format,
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
    let camera = Camera::fit(bounds, viewport);
    queue.write_buffer(
        camera_buffer,
        0,
        bytemuck::bytes_of(&camera.uniform(viewport)),
    );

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
                    load: wgpu::LoadOp::Clear(wgpu::Color {
                        r: 0.05,
                        g: 0.06,
                        b: 0.08,
                        a: 1.0,
                    }),
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });

        pass.set_bind_group(0, bind_group, &[]);
        for layer in layers {
            if let Some(buffer) = buffers.2
                && !layer.triangles.is_empty()
            {
                pass.set_pipeline(pipelines.2);
                pass.set_vertex_buffer(0, buffer.slice(..));
                pass.draw(layer.triangles.clone(), 0..1);
            }
            if let Some(buffer) = buffers.0
                && !layer.segments.is_empty()
            {
                pass.set_pipeline(pipelines.0);
                pass.set_vertex_buffer(0, buffer.slice(..));
                pass.draw(0..6, layer.segments.clone());
            }
            if let Some(buffer) = buffers.1
                && !layer.shapes.is_empty()
            {
                pass.set_pipeline(pipelines.1);
                pass.set_vertex_buffer(0, buffer.slice(..));
                pass.draw(0..6, layer.shapes.clone());
            }
        }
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
