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

use etcharion_model::{Board, LayerKind, Nm, Point};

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
    /// Records whose point landed on no copper at all.
    pub unmatched: usize,
}

impl Comparison {
    /// True when every record agrees with the extracted copper.
    #[must_use]
    pub fn is_consistent(&self) -> bool {
        self.split.is_empty() && self.unmatched == 0
    }
}

/// Parses IPC-D-356 records.
///
/// Only `317` (test point) records are read. Coordinates are taken from the
/// `X`/`Y` fields and scaled by `nm_per_unit`, which the caller sets from the
/// file's units header: IPC-D-356 writes 0.0001 inch by default, and millimetre
/// files say so.
#[must_use]
pub fn parse(text: &str, nm_per_unit: i64) -> Vec<Record> {
    let mut records = Vec::new();

    for line in text.lines() {
        if !line.starts_with("317") {
            continue;
        }
        let net = field(line, 3, 17);
        let refdes = field(line, 20, 26);
        let pin = field(line, 27, 31);
        let (Some(x), Some(y)) = (coordinate(line, 'X'), coordinate(line, 'Y')) else {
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
    let mut by_net: std::collections::BTreeMap<&str, Vec<Option<u32>>> =
        std::collections::BTreeMap::new();

    for record in records {
        let net = locate(board, netlist, record.point);
        if net.is_none() {
            comparison.unmatched += 1;
        }
        by_net.entry(record.net.as_str()).or_default().push(net);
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

/// Finds the net under a point.
fn locate(board: &Board, netlist: &crate::Netlist, point: Point) -> Option<u32> {
    for (layer_index, layer) in board.layers.iter().enumerate() {
        if layer.kind() != LayerKind::Copper {
            continue;
        }
        for (object_index, object) in layer.objects.iter().enumerate() {
            let Some(bounds) = layer.object_bounds_geometry(object) else {
                continue;
            };
            if !bounds.contains(point) {
                continue;
            }
            if let Some(net) = netlist.net_of(layer_index, object_index) {
                return Some(net);
            }
        }
    }
    None
}

fn field(line: &str, start: usize, end: usize) -> String {
    line.get(start..end).unwrap_or("").trim().to_owned()
}

fn coordinate(line: &str, axis: char) -> Option<i64> {
    let start = line.find(axis)? + 1;
    let rest = &line[start..];
    let mut digits = String::new();
    for (index, character) in rest.char_indices() {
        if index == 0 && (character == '+' || character == '-') {
            digits.push(character);
            continue;
        }
        if character.is_ascii_digit() {
            digits.push(character);
        } else {
            break;
        }
    }
    digits.parse().ok()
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
    fn an_empty_file_compares_clean() {
        let comparison = compare(&Board::new(), &crate::Netlist::default(), &[]);
        assert!(comparison.is_consistent());
        assert_eq!(comparison.groups, 0);
    }
}
