//! DXF geometry import.
//!
//! The reader accepts the geometry a CAM drawing needs: `LINE`, `CIRCLE`,
//! `ARC`, `LWPOLYLINE`, the R12 2D `POLYLINE`/`VERTEX`/`SEQEND` sequence,
//! `SOLID`, single-loop solid `HATCH` boundaries (line, circular-arc and
//! polyline edges), block definitions and `INSERT` references. Bulges are
//! sampled as arcs and constant widths are kept, so a drawing made of strokes
//! imports with its geometry intact. Text, dimensions, 3D/polyface meshes,
//! multi-loop hatches and inserts of missing blocks are skipped and counted.
//! A file is untrusted
//! input: its size, entity count and point count are bounded before the model
//! is built, and a non-finite or unrepresentable coordinate skips the entity
//! instead of saturating or panicking.

#![forbid(unsafe_code)]
#![warn(missing_docs)]
#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used, clippy::panic))]

use etcharion_model::Board;

mod emit;
mod layer;
mod parse;

/// Largest DXF file the reader accepts, in bytes.
pub const MAX_BYTES: u64 = 256 * 1024 * 1024;
/// Largest number of top-level entities the reader processes.
pub const MAX_ENTITIES: usize = 1_000_000;
/// Largest number of vertices the reader turns into model points.
pub const MAX_POINTS: usize = 4_000_000;

/// Counters from one DXF read.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DxfStats {
    /// Entities that produced a model object.
    pub entities: usize,
    /// Unsupported or malformed entities that were skipped.
    pub skipped: usize,
    /// Model points stored by the accepted entities.
    pub points: usize,
}

impl DxfStats {
    /// Add one accepted geometry entity and its points.
    pub(crate) fn accept(&mut self, points: usize) {
        self.entities += 1;
        self.points += points;
    }

    /// Add one skipped or unsupported entity.
    pub(crate) fn skip(&mut self) {
        self.skipped += 1;
    }
}

/// Why a DXF drawing was refused.
#[derive(Debug, thiserror::Error)]
pub enum DxfError {
    /// The input has no DXF pairs at all.
    #[error("the DXF is empty")]
    Empty,
    /// A pair starts with a line that is not a decimal group code.
    #[error("`{0}` is not a DXF group code")]
    GroupCode(String),
    /// A group code is not followed by a value line.
    #[error("DXF group code `{0}` has no value")]
    Unpaired(String),
    /// No accepted entity and therefore no layer reached the board.
    #[error("the DXF has no entities")]
    NoEntities,
    /// The file is above [`MAX_BYTES`].
    #[error("DXF is {bytes} bytes; the limit is {max} bytes")]
    TooLarge {
        /// Size reported for the file.
        bytes: u64,
        /// The cap in [`MAX_BYTES`].
        max: u64,
    },
    /// The drawing has more top-level entities than [`MAX_ENTITIES`].
    #[error("DXF has more than {max} entities")]
    TooManyEntities {
        /// The entity cap.
        max: usize,
    },
    /// The drawing would store more vertices than [`MAX_POINTS`].
    #[error("DXF has more than {max} points")]
    TooManyPoints {
        /// The point cap.
        max: usize,
    },
}

/// Refuse a file larger than [`MAX_BYTES`] before it is read into memory.
///
/// # Errors
///
/// Returns [`DxfError::TooLarge`] with the reported size and the cap.
pub fn check_size(bytes: u64) -> Result<(), DxfError> {
    if bytes > MAX_BYTES {
        return Err(DxfError::TooLarge {
            bytes,
            max: MAX_BYTES,
        });
    }
    Ok(())
}

/// Reads a DXF string into a board, ignoring the statistics.
///
/// # Errors
///
/// Returns a [`DxfError`] when the pair stream is malformed, the input is over
/// a limit, or no entity reaches the board.
pub fn read_dxf(text: &str) -> Result<Board, DxfError> {
    read_dxf_with_stats(text).map(|(board, _)| board)
}

/// Reads a DXF string into a board and its parse statistics.
///
/// # Errors
///
/// Returns a [`DxfError`] when the pair stream is malformed, the input is over
/// a limit, or no entity reaches the board.
pub fn read_dxf_with_stats(text: &str) -> Result<(Board, DxfStats), DxfError> {
    let drawing = parse::parse(text)?;
    emit::build(drawing)
}

/// Refuses a file whose processed entity count reached the cap.
pub(crate) fn ensure_entity_budget(stats: &DxfStats) -> Result<(), DxfError> {
    if stats.entities.saturating_add(stats.skipped) >= MAX_ENTITIES {
        return Err(DxfError::TooManyEntities { max: MAX_ENTITIES });
    }
    Ok(())
}

/// Refuses an entity that would take the stored point count over the cap.
pub(crate) fn ensure_point_budget(stats: &DxfStats, add: usize) -> Result<(), DxfError> {
    if add > MAX_POINTS.saturating_sub(stats.points) {
        return Err(DxfError::TooManyPoints { max: MAX_POINTS });
    }
    Ok(())
}

#[cfg(test)]
mod tests;
