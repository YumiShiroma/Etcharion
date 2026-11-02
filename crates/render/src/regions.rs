//! Region vertices, split into buffers small enough for wgpu.
//!
//! A million-object board can carry more than the 256 MB a single buffer may
//! hold, so triangles are uploaded in fixed chunks. Draw ranges stay global;
//! the renderer maps a range onto each chunk it crosses.

use wgpu::{Buffer, BufferUsages, Device, Queue};

use crate::scene::RegionVertex;

/// Vertices per chunk: 4M × 24 bytes = 96 MB, below the 256 MB limit.
const REGION_CHUNK: usize = 4_000_000;

/// One uploaded slice of the region vertex buffer.
pub(crate) struct RegionChunk {
    /// GPU buffer.
    pub(crate) buffer: Buffer,
    /// First global vertex index in this chunk.
    pub(crate) start: u32,
    /// One past the last global vertex index.
    pub(crate) end: u32,
}

/// Uploads region vertices in chunks small enough for one wgpu buffer.
pub(crate) fn upload_regions(
    device: &Device,
    queue: &Queue,
    triangles: &[RegionVertex],
) -> Vec<RegionChunk> {
    triangles
        .chunks(REGION_CHUNK)
        .enumerate()
        .filter_map(|(index, slice)| {
            let buffer = upload(
                device,
                queue,
                &format!("regions-{index}"),
                bytemuck::cast_slice(slice),
            )?;
            let start = (index * REGION_CHUNK) as u32;
            Some(RegionChunk {
                buffer,
                start,
                end: start + slice.len() as u32,
            })
        })
        .collect()
}

fn upload(device: &Device, queue: &Queue, label: &str, bytes: &[u8]) -> Option<Buffer> {
    if bytes.is_empty() {
        return None;
    }
    let buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some(label),
        size: bytes.len() as u64,
        usage: BufferUsages::VERTEX | BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    queue.write_buffer(&buffer, 0, bytes);
    Some(buffer)
}
