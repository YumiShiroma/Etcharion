//! Which net every object belongs to, kept until the board changes.
//!
//! The selection filter can switch a net off, and picking asks the question once
//! per object under the cursor — thousands of times per drag. Extracting the
//! connectivity on each question would make the pointer lag, so the answer is
//! computed once per board revision and thrown away on the next edit.
//!
//! The cache holds what the question needs and nothing else: the identifier per
//! object, and how many objects each identifier has.

use std::collections::BTreeMap;

use etcharion_model::Board;

/// Object-to-net answers for one revision of a board.
#[derive(Debug, Default)]
pub(crate) struct NetCache {
    /// The revision the answers belong to; `None` until the first build.
    revision: Option<u64>,
    /// Net identifier per `(layer, object)`.
    map: BTreeMap<(usize, usize), u32>,
    /// Objects in each net, indexed by the identifier.
    sizes: Vec<usize>,
}

impl NetCache {
    /// The net an object belongs to, if the connectivity pass found one.
    #[must_use]
    pub(crate) fn net_of(&self, layer: usize, object: usize) -> Option<u32> {
        self.map.get(&(layer, object)).copied()
    }

    /// How many objects each net has, by identifier.
    #[must_use]
    pub(crate) fn sizes(&self) -> &[usize] {
        &self.sizes
    }

    /// Rebuilds the answers when the board has changed since they were made.
    ///
    /// Called from the frame, which is the only place that knows the board may
    /// have moved; picking only reads.
    pub(crate) fn refresh(&mut self, board: &Board, revision: u64) {
        if self.revision == Some(revision) {
            return;
        }
        let netlist = etcharion_netlist::extract(board);
        self.map = netlist.net_map();
        let mut sizes = vec![0; netlist.nets.len()];
        for net in &netlist.nets {
            let index = net.id as usize;
            if index >= sizes.len() {
                sizes.resize(index + 1, 0);
            }
            sizes[index] = net.objects.len();
        }
        self.sizes = sizes;
        self.revision = Some(revision);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use etcharion_model::{
        Aperture, ApertureShape, Layer, LayerKind, LayerSide, Nm, ObjectKind, Point,
    };

    /// Two pads joined by a trace: one net, three objects on it.
    fn board() -> Board {
        let mut layer = Layer::new("F.CU", LayerKind::Copper, LayerSide::Top);
        layer.apertures.insert(
            10,
            Aperture {
                code: 10,
                shape: ApertureShape::Circle {
                    diameter: Nm::new(2_000_000),
                },
            },
        );
        layer.add_object(
            ObjectKind::Flash,
            10,
            Nm::ZERO,
            &[Point::new(Nm::ZERO, Nm::ZERO)],
            &[],
        );
        layer.add_object(
            ObjectKind::Flash,
            10,
            Nm::ZERO,
            &[Point::new(Nm::new(5_000_000), Nm::ZERO)],
            &[],
        );
        layer.add_object(
            ObjectKind::Trace,
            10,
            Nm::new(500_000),
            &[
                Point::new(Nm::ZERO, Nm::ZERO),
                Point::new(Nm::new(5_000_000), Nm::ZERO),
            ],
            &[],
        );
        let mut board = Board::new();
        board.push(layer);
        board
    }

    #[test]
    fn the_same_revision_keeps_the_answers_and_a_new_one_rebuilds_them() {
        let board = board();
        let mut cache = NetCache::default();
        cache.refresh(&board, 1);
        assert_eq!(cache.sizes().iter().sum::<usize>(), 3);
        let first = cache.net_of(0, 0);
        assert!(first.is_some(), "the pad is in the only net");
        // The same revision is not recomputed: the answer stays, even though the
        // board has since been modified in place.
        let mut changed = board.clone();
        changed.layers.clear();
        cache.refresh(&changed, 1);
        assert_eq!(cache.net_of(0, 0), first);
        // A new revision is a new answer.
        cache.refresh(&changed, 2);
        assert_eq!(cache.net_of(0, 0), None);
    }
}
