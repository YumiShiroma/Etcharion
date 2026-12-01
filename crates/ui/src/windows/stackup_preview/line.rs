//! The section line: which Y the 2D section is cut on and what it crosses.
//!
//! The line is chosen by the holes, not by the board's box: the default is the
//! row of hits with the most holes on it, and a slider moves it between the
//! board's lowest and highest Y. Every plate gets a column of its own in the
//! strip, so a panel shows one section per instance rather than one anonymous
//! stack.
//!
//! A hit is a drill flash with a plating flag. Vias and component holes count
//! alike: the section is a cut through the board, not a via report. A hit is on
//! the line when the line passes through its circle, not only through its
//! centre, so a 0.3 mm tool gives the line some tolerance.
//!
//! The line's Y is the document's own Y: a panel's rows sit at their own
//! heights, and a line between two rows crosses no board at all. The hole's x
//! is measured from its plate's lower-left corner, because each board is drawn
//! in its own column.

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

/// One plate's local extent and the hits the line crosses there.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct SectionColumn {
    /// The plate's local x span.
    pub(crate) span: [f32; 2],
    /// Whether the line crosses the plate at all.
    pub(crate) crossed: bool,
    /// Hits of this plate on the line.
    pub(crate) hits: Vec<SectionHit>,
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
    width: f32,
    height: f32,
}

/// The section line, its range and what each plate shows on it.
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
    /// One column per plate, in the order the plates were built.
    pub(crate) columns: Vec<SectionColumn>,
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
            columns: Vec::new(),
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

    /// Total holes the line crosses across every plate.
    pub(crate) fn count(&self) -> usize {
        self.columns.iter().map(|column| column.hits.len()).sum()
    }

    /// Whether any plate has material on the line.
    pub(crate) fn crossed(&self) -> bool {
        self.columns.iter().any(|column| column.crossed)
    }

    /// The note the strip shows when the line finds nothing.
    pub(crate) fn note(&self) -> SectionNote {
        if !self.crossed() {
            SectionNote::Empty
        } else if self.count() == 0 {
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

    /// Rebuilds each plate's column for the current line.
    fn recompute(&mut self) {
        self.columns.clear();
        for (index, extent) in self.extents.iter().enumerate() {
            let top = (extent.origin[1] + f64::from(extent.height)) as f32;
            let crossed = self.y >= extent.origin[1] as f32 && self.y <= top;
            let mut hits = Vec::new();
            if crossed {
                for drill in self.drills.iter().filter(|drill| drill.plate == index) {
                    let on_line = (drill.point[1] as f32 - self.y).abs() <= drill.radius as f32;
                    if on_line {
                        hits.push(SectionHit {
                            centre: (drill.point[0] - extent.origin[0]) as f32,
                            radius: drill.radius as f32,
                            plated: drill.plated,
                        });
                    }
                }
            }
            self.columns.push(SectionColumn {
                span: [0.0, extent.width],
                crossed,
                hits,
            });
        }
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
            width: 0.0,
            height: 0.0,
        };
    }
    Extent {
        origin: min,
        width: (max[0] - min[0]) as f32,
        height: (max[1] - min[1]) as f32,
    }
}
