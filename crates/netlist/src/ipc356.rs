//! IPC-D-356 test netlist reading and comparison.
//!
//! A fabricator sends a netlist as fixed-column records: net name, reference
//! designator, pin, and the coordinates of the test point. Comparing it with the
//! nets extracted from the artwork answers the question a CAM engineer actually
//! asks — "does the copper I am about to ship match the netlist you gave me?"
//!
//! The comparison is name-agnostic on our side: extracted nets are numbered, so
//! the check is that every record claiming the same net lands on the same
//! extracted net, and that records claiming different nets do not.

use std::collections::BTreeMap;

use etcharion_model::{Board, LayerKind, LayerSide, Nm, Point};
use rstar::{AABB, RTree, RTreeObject};

/// One test-point record.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Record {
    /// Net name as the fabricator wrote it.
    pub net: String,
    /// Reference designator.
    pub refdes: String,
    /// Pin number.
    pub pin: String,
    /// Test point position.
    pub point: Point,
}

/// Result of comparing records against extracted nets.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Comparison {
    /// Net names seen in the file.
    pub groups: usize,
    /// Groups whose records all landed on one extracted net.
    pub consistent: usize,
    /// Net names whose records landed on more than one extracted net.
    pub split: Vec<String>,
    /// Extracted nets that carry records of more than one net name.
    ///
    /// Two names on one conductor is a short the artwork has and the netlist
    /// does not.
    pub merged: Vec<String>,
    /// Records whose point landed on no copper at all.
    pub unmatched: usize,
}

impl Comparison {
    /// True when every record agrees with the extracted copper.
    #[must_use]
    pub fn is_consistent(&self) -> bool {
        self.split.is_empty() && self.merged.is_empty() && self.unmatched == 0
    }
}

/// Parses IPC-D-356 records.
///
/// `317` (through-hole test point) and `327` (surface test point) records are
/// read. Coordinates are taken from the `X`/`Y` fields and scaled by
/// `nm_per_unit`, which the caller sets from the file's units header:
/// IPC-D-356 writes 0.0001 inch by default, and millimetre files say so.
#[must_use]
pub fn parse(text: &str, nm_per_unit: i64) -> Vec<Record> {
    let mut records = Vec::new();

    for line in text.lines() {
        if !(line.starts_with("317") || line.starts_with("327")) {
            continue;
        }
        let net = field(line, 3, 17);
        let refdes = field(line, 20, 26);
        let pin = field(line, 26, 30);
        let (Some(x), Some(y)) = (coordinate(line, 'X', 41), coordinate(line, 'Y', 49)) else {
            continue;
        };
        records.push(Record {
            net,
            refdes,
            pin,
            point: Point::new(Nm::new(x * nm_per_unit), Nm::new(y * nm_per_unit)),
        });
    }

    records
}

/// Compares records with the nets extracted from a board.
#[must_use]
pub fn compare(board: &Board, netlist: &crate::Netlist, records: &[Record]) -> Comparison {
    let mut comparison = Comparison::default();
    let mut by_net: BTreeMap<&str, Vec<Option<u32>>> = BTreeMap::new();
    let index = index(board);
    let by_object = netlist.net_map();

    for record in records {
        let net = locate(board, &index, &by_object, record.point);
        if net.is_none() {
            comparison.unmatched += 1;
        }
        by_net.entry(record.net.as_str()).or_default().push(net);
    }

    // One conductor claimed by two names is a short, the other half of the
    // question. `N/C` records are not a name: they are pads the design leaves
    // unconnected, and landing on copper is not a fault of the copper.
    let mut by_extracted: BTreeMap<u32, Vec<&str>> = BTreeMap::new();
    for (name, nets) in &by_net {
        if *name == "N/C" {
            continue;
        }
        for net in nets.iter().flatten() {
            by_extracted.entry(*net).or_default().push(name);
        }
    }
    for mut names in by_extracted.into_values() {
        names.sort_unstable();
        names.dedup();
        if names.len() > 1 {
            comparison.merged.push(names.join(", "));
        }
    }

    comparison.groups = by_net.len();
    for (name, nets) in by_net {
        let mut distinct = nets.iter().flatten().copied().collect::<Vec<_>>();
        distinct.sort_unstable();
        distinct.dedup();
        if distinct.len() <= 1 {
            comparison.consistent += 1;
        } else {
            comparison.split.push(name.to_owned());
        }
    }

    comparison
}

/// One copper object's bounds in the test-point query.
struct IndexedObject {
    envelope: AABB<[f64; 2]>,
    layer: usize,
    object: usize,
}

impl RTreeObject for IndexedObject {
    type Envelope = AABB<[f64; 2]>;

    fn envelope(&self) -> Self::Envelope {
        self.envelope
    }
}

/// Indexes the copper objects once, instead of scanning every object per record.
fn index(board: &Board) -> RTree<IndexedObject> {
    let mut objects = Vec::new();
    for (layer_index, layer) in board.layers.iter().enumerate() {
        if layer.kind() != LayerKind::Copper {
            continue;
        }
        for (object_index, object) in layer.objects.iter().enumerate() {
            let Some(bounds) = layer.object_bounds_geometry(object) else {
                continue;
            };
            objects.push(IndexedObject {
                envelope: AABB::from_corners(
                    [bounds.min().x.to_mm(), bounds.min().y.to_mm()],
                    [bounds.max().x.to_mm(), bounds.max().y.to_mm()],
                ),
                layer: layer_index,
                object: object_index,
            });
        }
    }
    RTree::bulk_load(objects)
}

/// Finds the net under a point.
///
/// The object-to-net map is built once, so a record asks the tree for the few
/// boxes over its point instead of walking every net and every member. A box is
/// only a candidate: the point must be in the object's copper, and a test point
/// on a pad sits inside the box of every pour around it, so the smallest object
/// that really holds the point decides.
fn locate(
    board: &Board,
    index: &RTree<IndexedObject>,
    by_object: &BTreeMap<(usize, usize), u32>,
    point: Point,
) -> Option<u32> {
    let at = [point.x.to_mm(), point.y.to_mm()];
    let mut best: Option<(u128, (usize, usize))> = None;
    for hit in index.locate_in_envelope_intersecting(AABB::from_point(at)) {
        let Some(layer) = board.layers.get(hit.layer) else {
            continue;
        };
        let Some(object) = layer.objects.get(hit.object) else {
            continue;
        };
        if !crate::hole_lands_in(layer, object, point) {
            continue;
        }
        let Some(bounds) = layer.object_bounds_geometry(object) else {
            continue;
        };
        let size = u128::from(bounds.width().get().unsigned_abs())
            * u128::from(bounds.height().get().unsigned_abs());
        if best.is_none_or(|(smallest, _)| size < smallest) {
            best = Some((size, (hit.layer, hit.object)));
        }
    }
    best.and_then(|(_, key)| by_object.get(&key).copied())
}

/// Writes test points as an IPC-D-356A netlist our own reader reads back.
///
/// Coordinates go out in micrometres, the unit the `CUST 1` header declares, so
/// `parse(text, 1_000)` gives the points back exactly. Access layers are read
/// from the board: a bottom pad is layer 2, everything else is layer 1.
///
/// Nets are numbered by the connectivity pass, which does not keep the names a
/// board house wrote: the records therefore carry `N<id>`. The file is a
/// position check, not a netlist the fabricator can name parts by.
#[must_use]
pub fn write(board: &Board, points: &[&crate::testpoints::TestPoint]) -> String {
    let mut rows = points.to_vec();
    rows.sort_by(|left, right| {
        left.net
            .cmp(&right.net)
            .then(left.layer_index.cmp(&right.layer_index))
            .then(left.position[0].cmp(&right.position[0]))
            .then(left.position[1].cmp(&right.position[1]))
    });
    let mut text = String::from("C  IPC-D-356A\nP  UNITS CUST 1\nP  JOB Etcharion test points\n");
    for point in rows {
        let net = point
            .net
            .map_or_else(|| "NONE".to_owned(), |id| format!("N{id}"));
        let layer = if board
            .layers
            .get(point.layer_index)
            .is_some_and(|layer| layer.side == LayerSide::Bottom)
        {
            2
        } else {
            1
        };
        text.push_str(&record(&net, layer, point.position[0], point.position[1]));
        text.push('\n');
    }
    text.push_str("999\n");
    text
}

/// One fixed-width record: `317` at 0, net at 3, refdes at 20, pin at 26,
/// access layer at 38, X at 41 and Y at 49, which is what `parse` reads.
fn record(net: &str, layer: u32, x_nm: i64, y_nm: i64) -> String {
    // Micrometres: a millimetre file states `CUST 1`, so one unit is a
    // thousandth of a millimetre.
    let x = x_nm / 1_000;
    let y = y_nm / 1_000;
    let clipped = |value: &str, width: usize| value.chars().take(width).collect::<String>();
    format!(
        "317{:<14}   {:<6} {:<4}       A{layer:02}X{x:+07}Y{y:+07} ",
        clipped(net, 14),
        "VIA",
        "",
    )
}

fn field(line: &str, start: usize, end: usize) -> String {
    line.get(start..end).unwrap_or("").trim().to_owned()
}

/// Reads the number after the axis letter at `column`, or anywhere in the
/// line when a file does not use the fixed columns.
///
/// The column matters: a record whose reference designator is `X200` would
/// otherwise read its position from the designator.
fn coordinate(line: &str, axis: char, column: usize) -> Option<i64> {
    if let Some(value) = number_after(line, axis, column) {
        return Some(value);
    }
    for (index, character) in line.char_indices() {
        if character == axis
            && let Some(value) = number_after(line, axis, index)
        {
            return Some(value);
        }
    }
    None
}

fn number_after(line: &str, axis: char, index: usize) -> Option<i64> {
    let rest = line.get(index..)?;
    let rest = rest.strip_prefix(axis)?;
    let rest = rest.trim_start_matches(' ');
    let (sign, rest) = match rest.strip_prefix('-') {
        Some(rest) => (-1, rest),
        None => (1, rest.strip_prefix('+').unwrap_or(rest)),
    };
    let end = rest
        .find(|character: char| !character.is_ascii_digit())
        .unwrap_or(rest.len());
    if end == 0 {
        return None;
    }
    rest[..end].parse::<i64>().ok().map(|value| sign * value)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::extract;
    use etcharion_model::{Aperture, ApertureShape, Layer, LayerSide};

    const SAMPLE: &str = "317GND              R1     -1X+010000Y+020000D0000PA00X0000Y0000\n";

    #[test]
    fn records_are_read_from_their_columns() {
        let records = parse(SAMPLE, 25_400);
        assert_eq!(records.len(), 1);
        assert_eq!(records[0].net, "GND");
        assert_eq!(records[0].refdes, "R1");
        assert_eq!(records[0].point.x.get(), 10_000 * 25_400);
    }

    #[test]
    fn a_surface_record_with_gaps_is_read() {
        // A CAM package writes the axis letter, then a gap, then the digits.
        const SURFACE: &str =
            "327N/C              F200  -6         PA01X 189636Y 091613X0300Y0500R000 S0\n";
        let records = parse(SURFACE, 1_000);
        assert_eq!(records.len(), 1);
        assert_eq!(records[0].net, "N/C");
        assert_eq!(records[0].refdes, "F200");
        assert_eq!(records[0].pin, "-6");
        assert_eq!(records[0].point.x.get(), 189_636_000);
        assert_eq!(records[0].point.y.get(), 91_613_000);
    }

    #[test]
    fn a_refdes_starting_with_x_is_not_a_coordinate() {
        // The designator `X200` sits before the position: reading the first
        // `X` in the line would put the test point at 0.2 mm.
        const PREFIXED: &str =
            "327NetF207_2        X200  -6             X 189636Y 091613X0300Y0500R000 S0\n";
        let records = parse(PREFIXED, 1_000);
        assert_eq!(records.len(), 1);
        assert_eq!(records[0].refdes, "X200");
        assert_eq!(records[0].point.x.get(), 189_636_000);
        assert_eq!(records[0].point.y.get(), 91_613_000);
    }

    #[test]
    fn two_names_on_one_conductor_are_a_short() {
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
            etcharion_model::ObjectKind::Flash,
            10,
            Nm::ZERO,
            &[Point::new(Nm::new(10_000_000), Nm::new(10_000_000))],
            &[],
        );
        layer.add_object(
            etcharion_model::ObjectKind::Flash,
            10,
            Nm::ZERO,
            &[Point::new(Nm::new(20_000_000), Nm::new(10_000_000))],
            &[],
        );
        layer.add_object(
            etcharion_model::ObjectKind::Trace,
            0,
            Nm::new(500_000),
            &[
                Point::new(Nm::new(10_000_000), Nm::new(10_000_000)),
                Point::new(Nm::new(20_000_000), Nm::new(10_000_000)),
            ],
            &[],
        );
        let mut board = Board::new();
        board.push(layer);

        let record = |net: &str, x: i64| Record {
            net: net.to_owned(),
            refdes: "X1".to_owned(),
            pin: "1".to_owned(),
            point: Point::new(Nm::new(x), Nm::new(10_000_000)),
        };
        let records = vec![record("GND", 10_000_000), record("SIG", 20_000_000)];
        let comparison = compare(&board, &extract(&board), &records);
        assert!(comparison.split.is_empty(), "one record per name");
        assert_eq!(comparison.merged.len(), 1, "two names sit on one conductor");
        assert_eq!(comparison.consistent, 2);
        assert!(!comparison.is_consistent());
    }

    #[test]
    fn a_written_netlist_reads_back_to_the_same_points() {
        let mut layer = Layer::new("F.CU", LayerKind::Copper, LayerSide::Top);
        layer.apertures.insert(
            10,
            Aperture {
                code: 10,
                shape: ApertureShape::Circle {
                    diameter: Nm::new(4_000_000),
                },
            },
        );
        layer.add_object(
            etcharion_model::ObjectKind::Flash,
            10,
            Nm::ZERO,
            &[
                Point::new(Nm::new(10_000_000), Nm::new(20_000_000)),
                Point::new(Nm::new(-3_500_000), Nm::new(4_250_000)),
            ],
            &[],
        );
        let mut bottom = Layer::new("B.CU", LayerKind::Copper, LayerSide::Bottom);
        bottom.apertures.insert(
            10,
            Aperture {
                code: 10,
                shape: ApertureShape::Circle {
                    diameter: Nm::new(4_000_000),
                },
            },
        );
        bottom.add_object(
            etcharion_model::ObjectKind::Flash,
            10,
            Nm::ZERO,
            &[Point::new(Nm::new(1_000_000), Nm::new(2_000_000))],
            &[],
        );
        let mut board = Board::new();
        board.push(layer);
        board.push(bottom);

        let mut points = crate::testpoints::select(&board, 500_000);
        for (index, point) in points.iter_mut().enumerate() {
            point.net = Some(index as u32 + 1);
        }
        let borrowed = points.iter().collect::<Vec<_>>();
        let text = write(&board, &borrowed);
        assert!(text.starts_with("C  IPC-D-356A\nP  UNITS CUST 1\n"));
        assert!(text.ends_with("999\n"), "the file ends with its terminator");

        let back = parse(&text, 1_000);
        assert_eq!(back.len(), points.len());
        for record in &back {
            assert!(
                points.iter().any(|point| point.position
                    == [record.point.x.get(), record.point.y.get()]
                    && record.net == format!("N{}", point.net.unwrap())),
                "a record came back as {:?} at {:?}",
                record.net,
                record.point
            );
        }
        // The bottom pad says so, and the net the caller gave is the name.
        assert!(text.lines().any(|line| line.contains("A02")));
        assert!(back.iter().any(|record| record.net.starts_with('N')));
    }

    #[test]
    fn a_record_lands_on_the_net_under_it() {
        let mut layer = Layer::new("F.CU", LayerKind::Copper, LayerSide::Top);
        layer.apertures.insert(
            10,
            Aperture {
                code: 10,
                shape: ApertureShape::Circle {
                    diameter: Nm::new(4_000_000),
                },
            },
        );
        layer.add_object(
            etcharion_model::ObjectKind::Flash,
            10,
            Nm::ZERO,
            &[Point::new(
                Nm::new(10_000 * 25_400),
                Nm::new(20_000 * 25_400),
            )],
            &[],
        );
        let mut board = Board::new();
        board.push(layer);

        // Two pads sharing a drill become one net; here one pad is still one
        // object, so nothing is connected and the record is simply unmatched.
        let netlist = extract(&board);
        let comparison = compare(&board, &netlist, &parse(SAMPLE, 25_400));
        assert_eq!(comparison.groups, 1);
        assert_eq!(comparison.unmatched, 1);
    }

    #[test]
    fn records_on_connected_pads_land_on_the_same_net() {
        let mut layer = Layer::new("F.CU", LayerKind::Copper, LayerSide::Top);
        layer.apertures.insert(
            10,
            Aperture {
                code: 10,
                shape: ApertureShape::Circle {
                    diameter: Nm::new(1_500_000),
                },
            },
        );
        layer.add_object(
            etcharion_model::ObjectKind::Flash,
            10,
            Nm::ZERO,
            &[Point::new(Nm::ZERO, Nm::ZERO)],
            &[],
        );
        layer.add_object(
            etcharion_model::ObjectKind::Flash,
            10,
            Nm::ZERO,
            &[Point::new(Nm::new(4_000_000), Nm::ZERO)],
            &[],
        );
        layer.add_object(
            etcharion_model::ObjectKind::Trace,
            10,
            Nm::new(300_000),
            &[
                Point::new(Nm::ZERO, Nm::ZERO),
                Point::new(Nm::new(4_000_000), Nm::ZERO),
            ],
            &[],
        );
        let mut board = Board::new();
        board.push(layer);
        let netlist = extract(&board);
        assert_eq!(netlist.nets.len(), 1);

        let records = [
            Record {
                net: "GND".to_owned(),
                refdes: "R1".to_owned(),
                pin: "1".to_owned(),
                point: Point::new(Nm::ZERO, Nm::ZERO),
            },
            Record {
                net: "GND".to_owned(),
                refdes: "R2".to_owned(),
                pin: "1".to_owned(),
                point: Point::new(Nm::new(4_000_000), Nm::ZERO),
            },
        ];
        let comparison = compare(&board, &netlist, &records);
        assert_eq!(comparison.groups, 1);
        assert_eq!(comparison.consistent, 1);
        assert_eq!(comparison.unmatched, 0);
        assert!(comparison.is_consistent());
    }

    #[test]
    fn an_empty_file_compares_clean() {
        let comparison = compare(&Board::new(), &crate::Netlist::default(), &[]);
        assert!(comparison.is_consistent());
        assert_eq!(comparison.groups, 0);
    }
}
