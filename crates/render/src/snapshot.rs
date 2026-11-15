//! Renders a board once and writes it as a PPM image.
//!
//! The window is paced by the compositor, so a picture of what the renderer
//! actually drew is only available offscreen. A PPM needs no encoder, and a
//! converter turns it into a PNG for a human or a test to look at.

use std::path::Path;

use etcharion_model::Board;

use crate::adapter::{self, GpuPreference};
use crate::board_gpu::{BoardGpu, CLEAR, Camera};
use crate::error::RenderError;
use crate::scene::Scene;

/// What to render.
#[derive(Clone, Debug)]
pub struct SnapshotOptions {
    /// Which adapter to ask for.
    pub preference: GpuPreference,
    /// Image width in pixels.
    pub width: u32,
    /// Image height in pixels.
    pub height: u32,
    /// Draw only the layer at this index or with this name.
    pub only: Option<String>,
    /// Camera bounds in millimetres, so two pictures share one scale.
    pub bounds: Option<[f32; 4]>,
}

impl Default for SnapshotOptions {
    fn default() -> Self {
        Self {
            preference: GpuPreference::default(),
            width: 1600,
            height: 900,
            only: None,
            bounds: None,
        }
    }
}

/// Renders `board` and writes it to `path` as a PPM.
///
/// # Errors
///
/// Returns [`RenderError`] when no adapter matches, the device is refused, or the
/// file cannot be written.
pub fn run_snapshot(
    board: &Board,
    options: SnapshotOptions,
    path: &Path,
) -> Result<(), RenderError> {
    let mut descriptor = wgpu::InstanceDescriptor::new_without_display_handle();
    descriptor.backends = wgpu::Backends::VULKAN;
    let instance = wgpu::Instance::new(descriptor);
    let adapters = pollster::block_on(instance.enumerate_adapters(wgpu::Backends::VULKAN));
    let chosen = adapter::select_index(&adapters, options.preference)?;
    let adapter = &adapters[chosen];
    let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
        label: Some("etcharion-snapshot"),
        ..Default::default()
    }))
    .map_err(|error| RenderError::Device(error.to_string()))?;

    let scene = Scene::build(board);
    let format = wgpu::TextureFormat::Rgba8UnormSrgb;
    let gpu = BoardGpu::new(&device, &queue, format, &scene);
    let visible = visible_layers(&options, board, gpu.layers())?;

    let (width, height) = (options.width.max(16), options.height.max(16));
    let target = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("snapshot"),
        size: wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let view = target.create_view(&wgpu::TextureViewDescriptor::default());
    let bounds = options.bounds.unwrap_or_else(|| gpu.bounds());
    let camera = Camera::fit(bounds, [width as f32, height as f32]);
    gpu.write_camera(&queue, camera, [width as f32, height as f32]);

    // A copy needs rows a multiple of 256 bytes.
    let unpadded = width * 4;
    let padded = unpadded.div_ceil(256) * 256;
    let readback = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("snapshot-readback"),
        size: u64::from(padded) * u64::from(height),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });

    let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
        label: Some("snapshot"),
    });
    {
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("snapshot"),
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
    encoder.copy_texture_to_buffer(
        wgpu::TexelCopyTextureInfo {
            texture: &target,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        wgpu::TexelCopyBufferInfo {
            buffer: &readback,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(padded),
                rows_per_image: Some(height),
            },
        },
        wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
    );
    queue.submit(Some(encoder.finish()));
    let slice = readback.slice(..);
    slice.map_async(wgpu::MapMode::Read, |_| {});
    let _ = device.poll(wgpu::PollType::wait_indefinitely());
    let data = slice
        .get_mapped_range()
        .map_err(|error| RenderError::EventLoop(format!("cannot read back the frame: {error}")))?;

    let written = write_ppm(path, width, height, padded, &data);
    drop(data);
    readback.unmap();
    written
}

/// Which layers to draw: all of them, or the one `--only` named.
fn visible_layers(
    options: &SnapshotOptions,
    board: &Board,
    layers: &[crate::scene::LayerRange],
) -> Result<Vec<bool>, RenderError> {
    // A picture tool shows what the files contain: a drawing of a drill or an
    // assembly layer is a picture, not a layer the window would hide.
    let mut visible = vec![true; layers.len()];
    let Some(only) = options.only.as_deref() else {
        return Ok(visible);
    };
    let index = only.parse::<usize>().ok().or_else(|| {
        board
            .layers
            .iter()
            .position(|layer| layer.name.contains(only))
    });
    let Some(index) = index.filter(|index| *index < layers.len()) else {
        return Err(RenderError::EventLoop(format!("no layer called {only}")));
    };
    for (position, shown) in visible.iter_mut().enumerate() {
        *shown = position == index;
    }
    Ok(visible)
}

/// Writes RGBA rows as a binary PPM, dropping the alpha channel.
fn write_ppm(
    path: &Path,
    width: u32,
    height: u32,
    padded: u32,
    data: &[u8],
) -> Result<(), RenderError> {
    let mut ppm = Vec::with_capacity((width * height * 3) as usize + 32);
    ppm.extend_from_slice(format!("P6\n{width} {height}\n255\n").as_bytes());
    for row in 0..height {
        let start = (row * padded) as usize;
        for column in 0..width {
            let pixel = start + (column * 4) as usize;
            ppm.extend_from_slice(&data[pixel..pixel + 3]);
        }
    }
    std::fs::write(path, ppm).map_err(|error| {
        RenderError::EventLoop(format!("cannot write {}: {error}", path.display()))
    })
}
