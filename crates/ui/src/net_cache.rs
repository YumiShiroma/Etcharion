//! Net answers kept until the board changes.
//!
//! The selection filter can switch a net off, and picking asks the question once
//! per object under the cursor — thousands of times per drag. Extracting the
//! connectivity on each question would make the pointer lag, so the answer is
//! computed once per board and thrown away on the next edit.
//!
//! The first cache holds what the picking question needs and nothing else: the
//! identifier per object, and how many objects each identifier has. The second
//! holds the pin report the nets table prints, which formats a reference per pin
//! and would otherwise be rebuilt on every frame the tab is open.

use std::collections::BTreeMap;
use std::sync::Arc;

use crate::shared::SharedBoard;

/// Object-to-net answers for one version of a board.
#[derive(Debug, Default)]
pub(crate) struct NetCache {
    /// The board the answers belong to, by identity and revision; `None` until
    /// the first build.
    key: Option<(usize, u64)>,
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
    /// have moved; picking only reads. A document switch and a fresh load keep
    /// the revision at zero, so the board's identity is half of the key.
    pub(crate) fn refresh(&mut self, board: &SharedBoard) {
        let key = (board.identity(), board.revision());
        if self.key == Some(key) {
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
        self.key = Some(key);
    }
}

/// The pin report of one version of a board.
///
/// `etcharion_ops::netlist_report` builds a reference string per pin and joins
/// the references of every net, and the nets table asked for it on each frame it
/// was open. The report is kept here, keyed like the answers above by the board's
/// identity and revision, and the footer count reads its rows instead of walking
/// the pins a second time.
#[derive(Debug, Default)]
pub(crate) struct NetReportCache {
    /// The board the report belongs to, by identity and revision; `None` until
    /// the first build.
    key: Option<(usize, u64)>,
    /// The report; shared so a panel can hold it across its borrow of the shell.
    report: Arc<etcharion_ops::Report>,
}

impl NetReportCache {
    /// The report built for the board in front.
    #[must_use]
    pub(crate) fn report(&self) -> Arc<etcharion_ops::Report> {
        Arc::clone(&self.report)
    }

    /// Rebuilds the report when the board has changed since it was made.
    ///
    /// Called beside [`NetCache::refresh`], from the same frame, load, document
    /// switch and panel build, so a panel drawn this frame never prints the
    /// previous board's pins. A fresh load and a document switch both start at
    /// revision zero, which is why the identity is half of the key.
    pub(crate) fn refresh(&mut self, board: &SharedBoard) {
        let key = (board.identity(), board.revision());
        if self.key == Some(key) {
            return;
        }
        self.report = Arc::new(etcharion_ops::netlist_report(board));
        self.key = Some(key);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use etcharion_model::{
        Aperture, ApertureShape, Board, Layer, LayerKind, LayerSide, Nm, ObjectKind, Point,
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
    fn a_new_board_at_the_same_revision_gets_its_own_answers() {
        let first = SharedBoard::new(board());
        let mut cache = NetCache::default();
        cache.refresh(&first);
        assert!(cache.net_of(0, 0).is_some(), "the pad is in the only net");
        // A board that was loaded or built starts at revision zero too, so the
        // revision alone would keep the previous board's nets and sizes.
        let second = SharedBoard::new(Board::new());
        cache.refresh(&second);
        assert_eq!(cache.net_of(0, 0), None, "the answers are the new board's");
        assert!(
            cache.sizes().is_empty(),
            "no net survives from the other board"
        );
    }

    #[test]
    fn an_edit_of_the_board_in_front_rebuilds_the_answers() {
        let mut front = SharedBoard::new(board());
        let mut cache = NetCache::default();
        cache.refresh(&front);
        let first = cache.net_of(0, 0);
        assert!(first.is_some(), "the pad is in the only net");
        // The same board is not recomputed for the same revision.
        cache.refresh(&front);
        assert_eq!(cache.net_of(0, 0), first);
        // An edit bumps the revision, which is the other half of the key.
        front.layers.clear();
        cache.refresh(&front);
        assert_eq!(cache.net_of(0, 0), None, "the edit changed the answer");
    }

    /// A board with one component whose only pin names a net.
    fn board_with_pin(net: &str) -> Board {
        let mut board = Board::new();
        let mut pin = etcharion_model::ComponentPin::new("1", Point::ORIGIN);
        pin.net = Some(net.to_owned());
        let mut component = etcharion_model::Component::new(
            "R1",
            "",
            "",
            LayerSide::Top,
            Point::ORIGIN,
            etcharion_model::Deg::ZERO,
        );
        component.pins.push(pin);
        board.components.push(component);
        board
    }

    #[test]
    fn a_new_board_at_the_same_revision_gets_its_own_pin_report() {
        let first = SharedBoard::new(board_with_pin("VCC"));
        let mut cache = NetReportCache::default();
        cache.refresh(&first);
        assert_eq!(cache.report().rows[0][0], "VCC", "the one net is listed");
        // A board that was loaded or switched to starts at revision zero too.
        let second = SharedBoard::new(board_with_pin("GND"));
        cache.refresh(&second);
        assert_eq!(
            cache.report().rows[0][0],
            "GND",
            "the rows are the new board's"
        );
    }

    #[test]
    fn an_edit_of_the_board_in_front_rebuilds_the_pin_report() {
        let mut front = SharedBoard::new(board_with_pin("VCC"));
        let mut cache = NetReportCache::default();
        cache.refresh(&front);
        let first = cache.report();
        // The same board is not rebuilt for the same revision.
        cache.refresh(&front);
        assert!(Arc::ptr_eq(&first, &cache.report()), "the report is reused");
        // An edit bumps the revision, which is the other half of the key.
        front.components.clear();
        cache.refresh(&front);
        assert!(cache.report().rows.is_empty(), "the edit removed the pin");
    }
}
