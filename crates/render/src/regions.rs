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

/// Maps a global vertex range onto one chunk, or None when they do not meet.
pub(crate) fn chunk_range(
    range: &std::ops::Range<u32>,
    start: u32,
    end: u32,
) -> Option<std::ops::Range<u32>> {
    let from = range.start.max(start);
    let to = range.end.min(end);
    if from >= to {
        return None;
    }
    // `then_some` would evaluate the subtraction even when the ranges miss,
    // and a range below this chunk would underflow.
    Some((from - start)..(to - start))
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_range_below_a_later_chunk_is_none_and_does_not_underflow() {
        assert_eq!(chunk_range(&(0..100), 4_000_000, 8_000_000), None);
        assert_eq!(chunk_range(&(9_000_000..9_100_000), 0, 4_000_000), None);
    }

    #[test]
    fn a_global_range_maps_onto_each_chunk() {
        let range = 10..30;
        assert_eq!(chunk_range(&range, 0, 20), Some(10..20));
        assert_eq!(chunk_range(&range, 20, 40), Some(0..10));
        assert_eq!(chunk_range(&range, 30, 40), None);
        assert_eq!(chunk_range(&range, 0, 10), None);
    }
}
