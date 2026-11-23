//! Net answers kept until the board changes.
//!
//! The selection filter can switch a net off, and picking asks the question once
//! per object under the cursor — thousands of times per drag. Extracting the
//! connectivity on each question would make the pointer lag, so the answer is
//! computed once per board and thrown away on the next edit.
//!
//! The extraction itself is not cheap either: one pass over a 38 060-object
//! board measured 1 230 ms in debug, and it used to run inside the frame that
//! followed every edit. It now runs in [`crate::refresh`] on a worker, so this
//! type is the place the answer is kept, not the place it is made: the frame
//! installs a finished answer, records a failure, or forgets answers that name
//! another board.
//!
//! The first cache holds what the picking question needs and nothing else: the
//! identifier per object, and how many objects each identifier has. The second
//! holds the pin report the nets table prints, which formats a reference per pin
//! and would otherwise be rebuilt on every frame the tab is open.

use std::collections::BTreeMap;
use std::sync::Arc;

use crate::shared::{BoardKey, SharedBoard};

/// Object-to-net answers for one version of a board.
#[derive(Debug, Default)]
pub(crate) struct NetCache {
    /// The board the answers belong to, by identity; `None` until a board has
    /// been adopted.
    identity: Option<usize>,
    /// The revision of that board the answers were built from.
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

    /// Whether the answers describe the board in front.
    ///
    /// A failure is recorded under its key too, so a board whose extraction
    /// failed is asked about once, not on every frame.
    #[must_use]
    pub(crate) fn covers(&self, board: &SharedBoard) -> bool {
        self.identity == Some(board.identity()) && self.revision == Some(board.revision())
    }

    /// Forgets answers that name another board.
    ///
    /// The map is keyed by object index, so it only means anything on the board
    /// it was built from: a loaded board and a document switch must not read the
    /// previous one's nets, even at revision zero. An edit of the same board
    /// keeps the answers until the worker's new ones land — a net that no longer
    /// exists cannot be picked, because the object that named it is gone.
    pub(crate) fn adopt(&mut self, board: &SharedBoard) {
        if self.identity != Some(board.identity()) {
            self.map.clear();
            self.sizes.clear();
            self.identity = Some(board.identity());
            self.revision = None;
        }
    }

    /// Takes the answers a worker built.
    pub(crate) fn install(
        &mut self,
        key: BoardKey,
        map: BTreeMap<(usize, usize), u32>,
        sizes: Vec<usize>,
    ) {
        self.map = map;
        self.sizes = sizes;
        self.identity = Some(key.identity());
        self.revision = Some(key.revision());
    }

    /// Records that an extraction failed.
    ///
    /// The old answers describe a board that is no longer in front, so they go:
    /// the filter then allows every net instead of gating on nets that may have
    /// moved, and the status line says why the table is empty.
    pub(crate) fn fail(&mut self, key: BoardKey) {
        self.map.clear();
        self.sizes.clear();
        self.identity = Some(key.identity());
        self.revision = Some(key.revision());
    }
}

/// The pin report of one version of a board.
///
/// `etcharion_ops::netlist_report` builds a reference string per pin and joins
/// the references of every net, and the nets table asked for it on each frame it
/// was open. It is built by the same worker as the answers above and installed
/// here, keyed by the board's identity and revision, and the footer count reads
/// its rows instead of walking the pins a second time.
#[derive(Debug, Default)]
pub(crate) struct NetReportCache {
    /// The board the report belongs to, by identity and revision.
    identity: Option<usize>,
    revision: Option<u64>,
    /// The report; shared so a panel can hold it across its borrow of the shell.
    report: Arc<etcharion_ops::Report>,
}

impl NetReportCache {
    /// The report built for the board in front.
    #[must_use]
    pub(crate) fn report(&self) -> Arc<etcharion_ops::Report> {
        Arc::clone(&self.report)
    }

    /// Forgets the report of another board.
    pub(crate) fn adopt(&mut self, board: &SharedBoard) {
        if self.identity != Some(board.identity()) {
            self.report = Arc::new(etcharion_ops::Report::default());
            self.identity = Some(board.identity());
            self.revision = None;
        }
    }

    /// Takes the report a worker built.
    pub(crate) fn install(&mut self, key: BoardKey, report: etcharion_ops::Report) {
        self.report = Arc::new(report);
        self.identity = Some(key.identity());
        self.revision = Some(key.revision());
    }

    /// Records that the report could not be built: the old one described
    /// another board and is not shown as if it were this one's.
    pub(crate) fn fail(&mut self, key: BoardKey) {
        self.report = Arc::new(etcharion_ops::Report::default());
        self.identity = Some(key.identity());
        self.revision = Some(key.revision());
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

    fn answers(board: &Board, key: BoardKey) -> NetCache {
        let netlist = etcharion_netlist::extract(board);
        let sizes = netlist
            .nets
            .iter()
            .map(|net| net.objects.len())
            .collect::<Vec<_>>();
        let mut cache = NetCache::default();
        cache.install(key, netlist.net_map(), sizes);
        cache
    }

    #[test]
    fn a_new_board_at_the_same_revision_gets_its_own_answers() {
        let first = SharedBoard::new(board());
        let mut cache = answers(&first, first.key());
        assert!(cache.net_of(0, 0).is_some(), "the pad is in the only net");
        assert!(cache.covers(&first));

        // A board that was loaded or built starts at revision zero too, so the
        // revision alone would keep the previous board's nets and sizes.
        let second = SharedBoard::new(Board::new());
        cache.adopt(&second);
        assert!(!cache.covers(&second), "the new board has no answers yet");
        assert_eq!(cache.net_of(0, 0), None, "the answers are the new board's");
        assert!(
            cache.sizes().is_empty(),
            "no net survives from the other board"
        );
    }

    #[test]
    fn an_edit_of_the_board_in_front_asks_for_new_answers() {
        let mut front = SharedBoard::new(board());
        let mut cache = answers(&front, front.key());
        assert!(cache.covers(&front), "the answers describe this board");
        // An edit bumps the revision, which is half of the key.
        front.layers.clear();
        cache.adopt(&front);
        assert!(!cache.covers(&front), "the edit needs a fresh pass");
        // The answers of the previous revision stay readable until it lands, and
        // a net that no longer exists cannot be picked because its object is gone.
        assert!(cache.net_of(0, 0).is_some());
        let rebuilt = answers(&front, front.key());
        cache = rebuilt;
        assert_eq!(cache.net_of(0, 0), None, "the edit changed the answer");
    }

    #[test]
    fn a_failed_extraction_drops_the_old_answers() {
        let mut front = SharedBoard::new(board());
        let mut cache = answers(&front, front.key());
        assert!(cache.net_of(0, 0).is_some());

        front.layers.clear();
        cache.fail(front.key());

        assert_eq!(
            cache.net_of(0, 0),
            None,
            "the old net belonged to the old board, so it is not installed as the new one's"
        );
        assert!(cache.sizes().is_empty());
        assert!(
            cache.covers(&front),
            "a failure is recorded, so the frame does not retry every frame"
        );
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
        cache.install(first.key(), etcharion_ops::netlist_report(&first));
        assert_eq!(cache.report().rows[0][0], "VCC", "the one net is listed");

        // A board that was loaded or switched to starts at revision zero too.
        let second = SharedBoard::new(board_with_pin("GND"));
        cache.adopt(&second);
        assert!(
            cache.report().rows.is_empty(),
            "the old board's rows are not shown as the new one's"
        );
        cache.install(second.key(), etcharion_ops::netlist_report(&second));
        assert_eq!(
            cache.report().rows[0][0],
            "GND",
            "the rows are the new board's"
        );
    }

    #[test]
    fn a_report_that_failed_to_build_leaves_no_rows() {
        let front = SharedBoard::new(board_with_pin("VCC"));
        let mut cache = NetReportCache::default();
        cache.install(front.key(), etcharion_ops::netlist_report(&front));
        assert!(!cache.report().rows.is_empty());

        cache.fail(front.key());
        assert!(
            cache.report().rows.is_empty(),
            "a failed pass does not leave the previous net table on screen"
        );
    }
}
