//! The copper layers a drilled hit spans, derived from pads and the stackup.
//!
//! A drill file states a hole's position and diameter, not the layers it
//! connects. The model therefore has no span to read. This module derives one:
//! every copper flash whose centre is within [`PAD_TOLERANCE_NM`] of the hit is
//! a pad on that layer, and the first and last such copper layer in stackup
//! order are the span. A hit with copper on one layer has no span; a span whose
//! stackup rows are missing or zero has an unknown depth.
//!
//! The index is built once per DFM run. A run already works on a board
//! snapshot, so a second cache keyed by revision would only add a lookup; the
//! cost measured on 2 000 vias is in `docs/metrics-log.md`.

use std::collections::BTreeMap;

use rstar::RTree;

use crate::*;

/// Exact drill points to (layer, diameter) pairs.
type ExactPads = BTreeMap<(i64, i64), Vec<(usize, Option<i64>)>>;

/// Distance within which a flash counts as a pad on the drilled point.
pub(crate) const PAD_TOLERANCE_NM: i64 = 5_000;

/// One copper flash indexed by the point a drill can hit.
struct PadAt {
    x: i64,
    y: i64,
    /// Index into `Board::layers`.
    layer: usize,
    /// Diameter when the flash is a circle; a non-circular land has none.
    diameter_nm: Option<i64>,
}

impl rstar::RTreeObject for PadAt {
    type Envelope = rstar::AABB<[f64; 2]>;

    fn envelope(&self) -> Self::Envelope {
        rstar::AABB::from_point([Nm::new(self.x).to_mm(), Nm::new(self.y).to_mm()])
    }
}

/// What the pads under one drill hit say about its span.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum DerivedSpan {
    /// Copper on at least two layers and a usable stackup.
    Layers {
        /// First copper layer in stackup order.
        first: usize,
        /// Last copper layer in stackup order.
        last: usize,
        /// Sum of the rows strictly between them, in nanometres.
        depth_nm: i64,
    },
    /// Copper on one layer, or none: there is no span to measure.
    NoSpan,
    /// Copper on two or more layers but no stackup can give the depth.
    Unknown,
}

/// Pads and stackup rows, built once for a run.
pub(crate) struct ViaSpanIndex {
    pads: RTree<PadAt>,
    /// Pads whose centre is exactly on a drill point, the common case, with
    /// their layer and diameter.
    exact: ExactPads,
    /// Layer index to (stackup row index, thickness).
    rows: BTreeMap<usize, (usize, i64)>,
    /// Thickness of every stackup row, indexed by row.
    thicknesses: Vec<i64>,
}

impl ViaSpanIndex {
    /// Indexes every copper flash and the copper rows of the stored stackup.
    #[must_use]
    pub(crate) fn new(board: &Board) -> Self {
        let mut pads = Vec::new();
        let mut exact: ExactPads = BTreeMap::new();
        for (layer_index, layer) in board.layers.iter().enumerate() {
            if layer.kind() != LayerKind::Copper {
                continue;
            }
            for object in &layer.objects {
                if object.kind != ObjectKind::Flash {
                    continue;
                }
                let Some(point) = layer.object_points(object).first() else {
                    continue;
                };
                let diameter_nm = layer.apertures.get(&object.aperture).and_then(|aperture| {
                    let etcharion_model::ApertureShape::Circle { diameter } = aperture.shape else {
                        return None;
                    };
                    Some(diameter.get())
                });
                exact
                    .entry((point.x.get(), point.y.get()))
                    .or_default()
                    .push((layer_index, diameter_nm));
                pads.push(PadAt {
                    x: point.x.get(),
                    y: point.y.get(),
                    layer: layer_index,
                    diameter_nm,
                });
            }
        }
        let mut rows = BTreeMap::new();
        for (row_index, row) in board.stackup.layers.iter().enumerate() {
            if row.kind != etcharion_model::StackupKind::Copper {
                continue;
            }
            if let Some(layer) = row.layer_index {
                rows.entry(layer).or_insert((row_index, row.thickness_nm));
            }
        }
        Self {
            pads: RTree::bulk_load(pads),
            exact,
            rows,
            thicknesses: board
                .stackup
                .layers
                .iter()
                .map(|row| row.thickness_nm)
                .collect(),
        }
    }

    /// The span and depth of one drilled point.
    #[must_use]
    pub(crate) fn span(&self, point: Point) -> DerivedSpan {
        let mut layers = if let Some(exact) = self.exact.get(&(point.x.get(), point.y.get())) {
            exact.iter().map(|(layer, _)| *layer).collect()
        } else {
            let reach = Nm::new(PAD_TOLERANCE_NM).to_mm();
            let centre = [point.x.to_mm(), point.y.to_mm()];
            let query = rstar::AABB::from_corners(
                [centre[0] - reach, centre[1] - reach],
                [centre[0] + reach, centre[1] + reach],
            );
            self.pads
                .locate_in_envelope_intersecting(query)
                .filter(|pad| {
                    let dx = i128::from(pad.x) - i128::from(point.x.get());
                    let dy = i128::from(pad.y) - i128::from(point.y.get());
                    dx * dx + dy * dy <= i128::from(PAD_TOLERANCE_NM) * i128::from(PAD_TOLERANCE_NM)
                })
                .map(|pad| pad.layer)
                .collect::<Vec<_>>()
        };
        layers.sort_unstable();
        layers.dedup();
        if layers.len() < 2 {
            return DerivedSpan::NoSpan;
        }
        let mut ordered = Vec::with_capacity(layers.len());
        for layer in layers {
            let Some(&(row, _)) = self.rows.get(&layer) else {
                return DerivedSpan::Unknown;
            };
            ordered.push((row, layer));
        }
        ordered.sort_unstable();
        let (first_row, first) = ordered[0];
        let (last_row, last) = ordered[ordered.len() - 1];
        let mut depth = 0i64;
        for index in (first_row + 1)..last_row {
            let Some(row) = self.thicknesses.get(index) else {
                return DerivedSpan::Unknown;
            };
            if *row <= 0 {
                return DerivedSpan::Unknown;
            }
            depth += *row;
        }
        if depth <= 0 {
            return DerivedSpan::Unknown;
        }
        DerivedSpan::Layers {
            first,
            last,
            depth_nm: depth,
        }
    }

    /// Diameter of the circular pad on `layer` at a drilled point, if any.
    ///
    /// A land drawn as a rectangle or an oblong has no single diameter, so it
    /// returns `None` and the land rule leaves it alone rather than guessing.
    #[must_use]
    pub(crate) fn pad_diameter(&self, layer: usize, point: Point) -> Option<i64> {
        if let Some(exact) = self.exact.get(&(point.x.get(), point.y.get())) {
            return exact
                .iter()
                .find(|(index, _)| *index == layer)
                .and_then(|(_, diameter)| *diameter);
        }
        let reach = Nm::new(PAD_TOLERANCE_NM).to_mm();
        let centre = [point.x.to_mm(), point.y.to_mm()];
        let query = rstar::AABB::from_corners(
            [centre[0] - reach, centre[1] - reach],
            [centre[0] + reach, centre[1] + reach],
        );
        self.pads
            .locate_in_envelope_intersecting(query)
            .filter(|pad| {
                let dx = i128::from(pad.x) - i128::from(point.x.get());
                let dy = i128::from(pad.y) - i128::from(point.y.get());
                pad.layer == layer
                    && dx * dx + dy * dy
                        <= i128::from(PAD_TOLERANCE_NM) * i128::from(PAD_TOLERANCE_NM)
            })
            .filter_map(|pad| pad.diameter_nm)
            .max()
    }
}
