//! The section line: which Y the 2D section is cut on and what it crosses.
//!
//! The line is chosen by the holes, not by the board's box: the default is the
//! row of hits with the most holes on it, and a slider moves it between the
//! board's lowest and highest Y. The strip is one cut across the whole
//! document: every body the line crosses contributes its material, and every
//! hole on the line becomes a gap at the hole's own x. A panel is therefore one
//! strip with four boards' holes in it, not four strips side by side.
//!
//! A hit is a drill flash with a plating flag. Vias and component holes count
//! alike: the section is a cut through the board, not a via report. A hit is on
//! the line when the line passes through its circle, not only through its
//! centre, so a 0.3 mm tool gives the line some tolerance.
//!
//! The line's Y is the document's own Y: a panel's rows sit at their own
//! heights, and a line between two rows crosses no board at all. The strip is
//! still one continuous band, because the rows do not stop being the same
//! stackup where a moat is.

use super::section::SectionHit;

/// One sampled drill hit, in board millimetres.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Drill {
    /// Centre in the document's coordinates.
    pub(crate) point: [f64; 2],
    /// Hit radius in millimetres.
    pub(crate) radius: f64,
    /// Whether it is large enough to cut through every plate.
    pub(crate) cut: bool,
    /// Whether the wall is a copper barrel.
    pub(crate) plated: bool,
    /// The plate the hit belongs to.
    pub(crate) plate: usize,
}

/// What the section strip should say about the current line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SectionNote {
    /// The line crosses material and holes, or only material with holes.
    None,
    /// The line crosses no board at all.
    Empty,
    /// The line crosses a board but no hole.
    NoHoles,
}

/// One body's local extent.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Extent {
    origin: [f64; 2],
    height: f32,
}

/// The section line, its range and the hits it crosses.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct SectionModel {
    drills: Vec<Drill>,
    extents: Vec<Extent>,
    /// The line's Y, in the document's millimetres.
    pub(crate) y: f32,
    /// Lowest Y any body reaches.
    pub(crate) min_y: f32,
    /// Highest Y any body reaches.
    pub(crate) max_y: f32,
    /// Hits of every body on the line, at their document x.
    hits: Vec<SectionHit>,
    /// Whether the line passes through any body.
    crossed: bool,
}

impl SectionModel {
    /// Builds the model and puts the line on the busiest row of hits.
    pub(crate) fn new(drills: Vec<Drill>, plates: &[Vec<[f64; 2]>]) -> Self {
        let extents: Vec<Extent> = plates.iter().map(|outer| extent(outer)).collect();
        let min_y = extents
            .iter()
            .map(|extent| extent.origin[1] as f32)
            .fold(f32::INFINITY, f32::min);
        let max_y = extents
            .iter()
            .map(|extent| (extent.origin[1] + f64::from(extent.height)) as f32)
            .fold(f32::NEG_INFINITY, f32::max);
        let (min_y, max_y) = if min_y.is_finite() && max_y.is_finite() {
            (min_y, max_y)
        } else {
            (0.0, 0.0)
        };
        let mut model = Self {
            y: 0.0,
            min_y,
            max_y,
            hits: Vec::new(),
            crossed: false,
            extents,
            drills,
        };
        model.y = model.busiest();
        model.recompute();
        model
    }

    /// Moves the line, clamped to the board's own range.
    pub(crate) fn set_y(&mut self, y: f32) {
        if !y.is_finite() {
            return;
        }
        self.y = y.clamp(self.min_y, self.max_y.max(self.min_y));
        self.recompute();
    }

    /// The hits on the line, in document millimetres along x.
    pub(crate) fn hits(&self) -> &[SectionHit] {
        &self.hits
    }

    /// Total holes the line crosses.
    pub(crate) fn count(&self) -> usize {
        self.hits.len()
    }

    /// Whether any body has material on the line.
    pub(crate) fn crossed(&self) -> bool {
        self.crossed
    }

    /// The note the strip shows when the line finds nothing.
    pub(crate) fn note(&self) -> SectionNote {
        if !self.crossed {
            SectionNote::Empty
        } else if self.hits.is_empty() {
            SectionNote::NoHoles
        } else {
            SectionNote::None
        }
    }

    /// The busiest row of hits: the Y with the most holes on it.
    ///
    /// Ties go to the row nearest the middle of the board, so a repeated panel
    /// row is not chosen merely because it was sampled first.
    fn busiest(&self) -> f32 {
        let middle = (self.min_y + self.max_y) * 0.5;
        let mut best = (0usize, f32::INFINITY, middle);
        for drill in &self.drills {
            let y = (drill.point[1] as f32).clamp(self.min_y, self.max_y);
            let count = self
                .drills
                .iter()
                .filter(|other| (other.point[1] as f32 - y).abs() <= other.radius as f32)
                .count();
            let distance = (y - middle).abs();
            if count > best.0 || (count == best.0 && distance < best.1) {
                best = (count, distance, y);
            }
        }
        best.2
    }

    /// Rebuilds the strip and its hits for the current line.
    fn recompute(&mut self) {
        self.hits.clear();
        self.crossed = self.extents.iter().any(|extent| {
            self.y >= extent.origin[1] as f32
                && self.y <= (extent.origin[1] + f64::from(extent.height)) as f32
        });
        if !self.crossed {
            return;
        }
        self.hits = self
            .drills
            .iter()
            .filter(|drill| (drill.point[1] as f32 - self.y).abs() <= drill.radius as f32)
            .map(|drill| SectionHit {
                centre: drill.point[0] as f32,
                radius: drill.radius as f32,
                plated: drill.plated,
            })
            .collect();
    }
}

/// The local extent of one plate's outer ring.
fn extent(outer: &[[f64; 2]]) -> Extent {
    let mut min = [f64::INFINITY; 2];
    let mut max = [f64::NEG_INFINITY; 2];
    for point in outer {
        min[0] = min[0].min(point[0]);
        min[1] = min[1].min(point[1]);
        max[0] = max[0].max(point[0]);
        max[1] = max[1].max(point[1]);
    }
    if !min[0].is_finite() || !min[1].is_finite() {
        return Extent {
            origin: [0.0, 0.0],
            height: 0.0,
        };
    }
    Extent {
        origin: min,
        height: (max[1] - min[1]) as f32,
    }
}
