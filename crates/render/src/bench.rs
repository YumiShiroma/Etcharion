//! Offscreen throughput benchmark.
//!
//! A compositor paces a window to the display refresh, so a viewer can only
//! prove that it reaches the refresh rate, not how much headroom it has. This
//! module renders the same scene into an offscreen texture and waits for the
//! GPU after every frame, which gives a number that is independent of the
//! compositor and of vertical sync.

use std::time::{Duration, Instant};

use etcharion_model::Board;

use crate::adapter::{self, GpuPreference};
use crate::board_gpu::{BoardGpu, CLEAR, Camera, default_visibility};
use crate::error::RenderError;
use crate::scene::Scene;

/// Benchmark options.
#[derive(Clone, Debug)]
pub struct BenchOptions {
    /// Which adapter to ask for.
    pub preference: GpuPreference,
    /// Measured frames.
    pub frames: u32,
    /// Render target width in pixels.
    pub width: u32,
    /// Render target height in pixels.
    pub height: u32,
    /// Draw documentation layers too instead of the default fabrication view.
    pub all_layers: bool,
}

impl Default for BenchOptions {
    fn default() -> Self {
        Self {
            preference: GpuPreference::default(),
            frames: 200,
            width: 1920,
            height: 1080,
            all_layers: false,
        }
    }
}

/// Benchmark result.
#[derive(Clone, Debug)]
pub struct BenchReport {
    /// Chosen adapter.
    pub adapter: String,
    /// Parsed primitives.
    pub objects: usize,
    /// Instances drawn with the default visibility.
    pub drawn_instances: usize,
    /// Render target size.
    pub size: (u32, u32),
    /// Measured frames.
    pub frames: u32,
    /// Median frame time, GPU included.
    pub median: Duration,
}

impl BenchReport {
    /// Frames per second implied by the median.
    #[must_use]
    pub fn fps(&self) -> f64 {
        if self.median.is_zero() {
            0.0
        } else {
            1.0 / self.median.as_secs_f64()
        }
    }

    /// Multi-line summary.
    #[must_use]
    pub fn summary(&self) -> String {
        format!(
            "adapter: {}\nobjects: {}\ndrawn instances: {}\nresolution: {}x{}\nframes: {}\nmedian frame: {:.3} ms ({:.1} fps)",
            self.adapter,
            self.objects,
            self.drawn_instances,
            self.size.0,
            self.size.1,
            self.frames,
            self.median.as_secs_f64() * 1_000.0,
            self.fps(),
        )
    }
}

/// Renders `board` offscreen and measures the frame time.
///
/// # Errors
///
/// Returns [`RenderError`] when no adapter matches or the device is refused.
pub fn run_bench(board: &Board, options: BenchOptions) -> Result<BenchReport, RenderError> {
    let mut descriptor = wgpu::InstanceDescriptor::new_without_display_handle();
    descriptor.backends = wgpu::Backends::VULKAN;
    let instance = wgpu::Instance::new(descriptor);

    let adapters = pollster::block_on(instance.enumerate_adapters(wgpu::Backends::VULKAN));
    let chosen = adapter::select_index(&adapters, options.preference)?;
    let adapter = &adapters[chosen];
    let adapter_name = adapter::describe(chosen, &adapter.get_info());

    let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
        label: Some("etcharion-bench"),
        ..Default::default()
    }))
    .map_err(|error| RenderError::Device(error.to_string()))?;

    let scene = Scene::build(board);
    let format = wgpu::TextureFormat::Rgba8UnormSrgb;
    let gpu = BoardGpu::new(&device, &queue, format, &scene);
    let visible = if options.all_layers {
        vec![true; gpu.layers().len()]
    } else {
        default_visibility(gpu.layers())
    };

    let (width, height) = (options.width.max(16), options.height.max(16));
    let target = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("bench"),
        size: wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[],
    });
    let view = target.create_view(&wgpu::TextureViewDescriptor::default());
    let camera = Camera::fit(gpu.bounds(), [width as f32, height as f32]);
    let viewport = [width as f32, height as f32];

    const WARMUP: u32 = 20;
    let mut times = Vec::with_capacity(options.frames as usize);

    for frame in 0..options.frames + WARMUP {
        let started = Instant::now();
        gpu.write_camera(&queue, camera, viewport);
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("bench"),
        });
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("bench"),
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
            gpu.draw(&mut pass, &visible, false);
        }
        queue.submit(Some(encoder.finish()));
        let _ = device.poll(wgpu::PollType::wait_indefinitely());
        if frame >= WARMUP {
            times.push(started.elapsed());
        }
    }

    times.sort_unstable();
    let median = times
        .get(times.len() / 2)
        .copied()
        .unwrap_or(Duration::ZERO);

    Ok(BenchReport {
        adapter: adapter_name,
        objects: board.object_count(),
        drawn_instances: if options.all_layers {
            gpu.scene_instances()
        } else {
            gpu.drawn_instances()
        },
        size: (width, height),
        frames: options.frames,
        median,
    })
}
