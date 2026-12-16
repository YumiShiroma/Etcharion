//! Report tables: D-codes, BOM, netlist, part centroids and NC tools.
//!
//! A report is data: fixed headers and rows of text. The interface localises the
//! tab and column names it owns, while the cells say what the board says — a
//! Gerber shape keeps its technical name in every language.

use etcharion_model::{ApertureShape, Board, LayerKind, Nm, ObjectKind};
use std::collections::{BTreeMap, BTreeSet};

/// One report: its headers and its rows.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Report {
    /// Column titles.
    pub headers: Vec<String>,
    /// Cells, one vector per row.
    pub rows: Vec<Vec<String>>,
    /// One lowercased haystack per row, for the dock's search field.
    ///
    /// It is built once with the report; the nets table used to lowercase three
    /// cells per row on every frame it was open.
    pub search: Vec<String>,
    /// The datum the coordinate cells are measured from, when they are ones.
    ///
    /// A report that leaves the board as a file must say where its numbers
    /// start; the window prints the same point through the same origin.
    pub datum: Option<String>,
}

impl Report {
    fn new(headers: &[&str]) -> Self {
        Self {
            headers: headers.iter().map(|header| (*header).to_owned()).collect(),
            rows: Vec::new(),
            search: Vec::new(),
            datum: None,
        }
    }
}

/// D-codes of the scope: shape, angle, flashes, draws and the total.
///
/// `undefined_only` keeps the apertures without a standard shape (macros the
/// evaluator could not build and unsupported commands), which is the list a CAM
/// engineer cleans up first.
#[must_use]
pub fn d_code_report(board: &Board, layer: Option<usize>, undefined_only: bool) -> Report {
    let mut report = Report::new(&[
        "Layer", "D-code", "Shape", "Angle", "Flashes", "Draws", "Total",
    ]);
    for index in scope(board, layer) {
        let row = &board.layers[index];
        let mut counts: BTreeMap<u32, (usize, usize)> = BTreeMap::new();
        for object in &row.objects {
            if object.aperture == 0 {
                continue;
            }
            let entry = counts.entry(object.aperture).or_default();
            if object.kind == ObjectKind::Flash {
                entry.0 += 1;
            } else {
                entry.1 += 1;
            }
        }
        for (code, aperture) in &row.apertures {
            let (flashes, draws) = counts.get(code).copied().unwrap_or_default();
            let shape = &aperture.shape;
            if undefined_only
                && !matches!(
                    shape,
                    ApertureShape::Macro { .. } | ApertureShape::Unsupported
                )
            {
                continue;
            }
            report.rows.push(vec![
                row.name.clone(),
                format!("D{code}"),
                shape_text(shape),
                format!("{:.1}", shape_rotation(shape)),
                flashes.to_string(),
                draws.to_string(),
                (flashes + draws).to_string(),
            ]);
        }
    }
    report
}

/// Bill of materials: parts grouped by value and footprint.
#[must_use]
pub fn bom_report(board: &Board, undefined_only: bool) -> Report {
    let mut report = Report::new(&["Value", "Footprint", "Qty", "References"]);
    let mut groups: BTreeMap<(String, String), Vec<String>> = BTreeMap::new();
    for component in &board.components {
        if undefined_only && component.value.trim().is_empty() {
            continue;
        }
        groups
            .entry((component.value.clone(), component.footprint.clone()))
            .or_default()
            .push(component.reference.clone());
    }
    for ((value, footprint), references) in groups {
        let mut references = references;
        references.sort();
        report.rows.push(vec![
            value,
            footprint,
            references.len().to_string(),
            references.join(", "),
        ]);
    }
    report
}

/// How many nets the component pins name.
///
/// The row count of [`netlist_report`] without building the rows, which the test
/// below pins together. The data dock reads the report's rows now, so this is the
/// cheap answer for a caller that wants only the number.
#[must_use]
pub fn netlist_count(board: &Board) -> usize {
    let mut nets: BTreeSet<&str> = BTreeSet::new();
    for component in &board.components {
        for pin in &component.pins {
            if let Some(net) = &pin.net {
                nets.insert(net.as_str());
            }
        }
    }
    nets.len()
}

/// Nets named by component pins, with the pins that carry them.
#[must_use]
pub fn netlist_report(board: &Board) -> Report {
    let mut report = Report::new(&["Net", "Pins", "References"]);
    let mut nets: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for component in &board.components {
        for pin in &component.pins {
            if let Some(net) = &pin.net {
                nets.entry(net.clone())
                    .or_default()
                    .insert(format!("{}.{}", component.reference, pin.number));
            }
        }
    }
    for (net, pins) in nets {
        let count = pins.len();
        let references = pins.into_iter().collect::<Vec<_>>().join(", ");
        let row = vec![net, count.to_string(), references];
        report.search.push(row.join(" ").to_lowercase());
        report.rows.push(row);
    }
    report
}

/// Part centroids: where each part sits and which way it faces.
///
/// The coordinates are read from the board's space origin, the datum the
/// operator set and every readout uses; the artwork behind the parts keeps its
/// absolute numbers.
#[must_use]
pub fn centroid_report(board: &Board) -> Report {
    let mut report = Report::new(&["Reference", "X (mm)", "Y (mm)", "Angle", "Side", "Name"]);
    let mut components = board.components.iter().collect::<Vec<_>>();
    components.sort_by(|left, right| left.reference.cmp(&right.reference));
    for component in components {
        // A pick-and-place machine wants the middle of the land pattern, not
        // the placement origin: a CAD export writes pin 1 there.
        let centroid = board.origins.read(component.centroid());
        report.rows.push(vec![
            component.reference.clone(),
            mm(centroid.x),
            mm(centroid.y),
            format!("{:.1}", component.rotation.get()),
            format!("{:?}", component.side),
            component.value.clone(),
        ]);
    }
    let space = board.origins.space();
    report.datum = Some(format!(
        "space origin absolute X {:.4} Y {:.4} mm; X and Y are mm from it",
        space.x.to_mm(),
        space.y.to_mm()
    ));
    report
}

/// Drill tools of every NC layer: diameter, hits, slots and plating.
#[must_use]
pub fn nc_tools_report(board: &Board) -> Report {
    let mut report = Report::new(&[
        "Layer",
        "Tool",
        "Diameter (mm)",
        "Hits",
        "Slots",
        "Plated",
        "Hole",
        "Type",
    ]);
    for row in board
        .layers
        .iter()
        .filter(|row| row.kind() == LayerKind::Drill)
    {
        let mut hits: BTreeMap<u32, usize> = BTreeMap::new();
        let mut slots: BTreeMap<u32, usize> = BTreeMap::new();
        for object in &row.objects {
            if object.aperture == 0 {
                continue;
            }
            match object.kind {
                etcharion_model::ObjectKind::Flash => {
                    *hits.entry(object.aperture).or_default() += 1;
                }
                etcharion_model::ObjectKind::Trace | etcharion_model::ObjectKind::Arc => {
                    *slots.entry(object.aperture).or_default() += 1;
                }
                _ => {}
            }
        }
        for (code, aperture) in &row.apertures {
            let diameter = match &aperture.shape {
                ApertureShape::Circle { diameter } => mm(*diameter),
                _ => shape_text(&aperture.shape),
            };
            let tool = row.drill_tools.get(code).copied().unwrap_or_default();
            report.rows.push(vec![
                row.name.clone(),
                format!("T{code}"),
                diameter,
                hits.get(code).copied().unwrap_or(0).to_string(),
                slots.get(code).copied().unwrap_or(0).to_string(),
                plating_text(tool.plating).to_owned(),
                hole_text(tool.hole).to_owned(),
                drill_kind_text(tool.kind).to_owned(),
            ]);
        }
    }
    report
}

/// PTH, NPTH, or a dash when the file does not say.
fn plating_text(plating: etcharion_model::Plating) -> &'static str {
    match plating {
        etcharion_model::Plating::Plated => "PTH",
        etcharion_model::Plating::NonPlated => "NPTH",
        etcharion_model::Plating::Unknown => "—",
    }
}

/// Via, component or through.
fn hole_text(hole: etcharion_model::HoleKind) -> &'static str {
    match hole {
        etcharion_model::HoleKind::Via => "via",
        etcharion_model::HoleKind::Component => "component",
        etcharion_model::HoleKind::Through => "through",
        etcharion_model::HoleKind::Unknown => "—",
    }
}

/// Drill or mill.
fn drill_kind_text(kind: etcharion_model::DrillKind) -> &'static str {
    match kind {
        etcharion_model::DrillKind::Drill => "drill",
        etcharion_model::DrillKind::Mill => "mill",
    }
}

/// The layers a report covers: one index or every layer in stack order.
fn scope(board: &Board, layer: Option<usize>) -> Vec<usize> {
    match layer {
        Some(index) if index < board.layers.len() => vec![index],
        Some(_) => Vec::new(),
        None => (0..board.layers.len()).collect(),
    }
}

/// The technical name of a shape, with its size.
pub(crate) fn shape_text(shape: &ApertureShape) -> String {
    match shape {
        ApertureShape::Circle { diameter } => format!("circle {}", mm(*diameter)),
        ApertureShape::Rectangle {
            width,
            height,
            corner,
            mirror,
            corner_size,
            ..
        } => {
            let mut text = format!("rect {}x{}", mm(*width), mm(*height));
            match corner {
                etcharion_model::CornerStyle::Square => {}
                etcharion_model::CornerStyle::Round => {
                    text.push_str(&format!(" round r{}", mm(*corner_size)));
                }
                etcharion_model::CornerStyle::Chamfer => {
                    text.push_str(&format!(" chamfer c{}", mm(*corner_size)));
                }
            }
            match mirror {
                etcharion_model::Mirror::None => {}
                etcharion_model::Mirror::X => text.push_str(" mirror X"),
                etcharion_model::Mirror::Y => text.push_str(" mirror Y"),
            }
            text
        }
        ApertureShape::Obround { width, height, .. } => {
            format!("obround {}x{}", mm(*width), mm(*height))
        }
        ApertureShape::RoundedRectangle {
            width,
            height,
            radius,
            ..
        } => format!("rounded {}x{} r{}", mm(*width), mm(*height), mm(*radius)),
        ApertureShape::Polygon {
            diameter, vertices, ..
        } => format!("polygon n={vertices} {}", mm(*diameter)),
        ApertureShape::Outline { points } => format!("outline {} pts", points.len()),
        ApertureShape::Donut { width, height, .. } => {
            format!("donut {}x{}", mm(*width), mm(*height))
        }
        ApertureShape::Thermal { outer, spokes, .. } => {
            format!("thermal {} spokes={spokes}", mm(*outer))
        }
        ApertureShape::DPack { width, height, .. } => {
            format!("dpack {}x{}", mm(*width), mm(*height))
        }
        ApertureShape::HomePlate { width, height, .. } => {
            format!("home plate {}x{}", mm(*width), mm(*height))
        }
        ApertureShape::Macro { shapes } => format!("macro {} shapes", shapes.len()),
        ApertureShape::Unsupported => "unsupported".to_owned(),
    }
}

/// The aperture's rotation, zero when the shape has none.
fn shape_rotation(shape: &ApertureShape) -> f64 {
    match shape {
        ApertureShape::Rectangle { rotation, .. }
        | ApertureShape::Obround { rotation, .. }
        | ApertureShape::RoundedRectangle { rotation, .. }
        | ApertureShape::Polygon { rotation, .. }
        | ApertureShape::Donut { rotation, .. }
        | ApertureShape::Thermal { rotation, .. }
        | ApertureShape::DPack { rotation, .. }
        | ApertureShape::HomePlate { rotation, .. } => rotation.get(),
        _ => 0.0,
    }
}

fn mm(value: Nm) -> String {
    format!("{:.3}", value.to_mm())
}

#[cfg(test)]
mod tests {
    use super::*;
    use etcharion_model::{Aperture, Component, ComponentPin, Deg, Layer, LayerSide, Point};

    fn board() -> Board {
        let mut layer = Layer::new("top", LayerKind::Copper, LayerSide::Top);
        layer.apertures.insert(
            10,
            Aperture {
                code: 10,
                shape: ApertureShape::Circle {
                    diameter: Nm::new(500_000),
                },
            },
        );
        layer.add_object(
            ObjectKind::Flash,
            10,
            Nm::ZERO,
            &[Point::new(Nm::new(1_000_000), Nm::ZERO)],
            &[],
        );
        layer.add_object(
            ObjectKind::Trace,
            10,
            Nm::new(100_000),
            &[
                Point::new(Nm::ZERO, Nm::ZERO),
                Point::new(Nm::new(2_000_000), Nm::ZERO),
            ],
            &[],
        );
        let mut board = Board::new();
        board.push(layer);
        board
    }

    #[test]
    fn the_centroid_report_uses_the_middle_of_the_pads() {
        // The placement origin is pin 1 in an ODB++ export; a pick-and-place
        // row that repeats it drops the part at its corner.
        let mut board = board();
        let mut part = Component::new(
            "U1",
            "",
            "QFN",
            LayerSide::Top,
            Point::new(Nm::ZERO, Nm::ZERO),
            Deg::ZERO,
        );
        for (x, y) in [
            (0, 0),
            (10_000_000, 0),
            (0, 4_000_000),
            (10_000_000, 4_000_000),
        ] {
            part.pins.push(ComponentPin {
                number: "1".to_owned(),
                net: None,
                position: Point::new(Nm::new(x), Nm::new(y)),
                rotation: Deg::ZERO,
            });
        }
        board.components.push(part);
        let report = centroid_report(&board);
        assert_eq!(report.rows[0][1], "5.000");
        assert_eq!(report.rows[0][2], "2.000");
    }

    #[test]
    fn the_centroid_report_reads_from_the_space_origin() {
        // The datum the operator set is what a readout is measured from; the
        // pads stay where the artwork put them.
        let mut board = board();
        board.origins.set(
            etcharion_model::OriginKind::Space,
            Some(Point::new(Nm::new(31_610_000), Nm::new(87_730_000))),
        );
        let mut part = Component::new(
            "U1",
            "",
            "QFN",
            LayerSide::Top,
            Point::new(Nm::new(31_610_000), Nm::new(77_730_000)),
            Deg::ZERO,
        );
        part.pins.push(ComponentPin::new("1", part.position));
        board.components.push(part);
        let report = centroid_report(&board);
        assert_eq!(report.rows[0][1], "0.000");
        assert_eq!(report.rows[0][2], "-10.000");
    }

    #[test]
    fn the_centroid_report_names_the_datum_it_reads_from() {
        // A CSV that leaves the program has to name the point its numbers are
        // measured from; the table shows the same point, and the header says so.
        let mut board = board();
        board.origins.set(
            etcharion_model::OriginKind::Space,
            Some(Point::new(Nm::new(31_610_000), Nm::new(87_730_000))),
        );
        let report = centroid_report(&board);
        let datum = report.datum.as_deref().unwrap_or_default();
        assert!(datum.contains("X 31.6100 Y 87.7300 mm"), "{datum}");
        assert!(datum.contains("mm from it"), "{datum}");
    }

    #[test]
    fn a_panel_row_is_its_own_instance_and_not_the_sources() {
        // The source document and a panel instance both carry C1; a report of
        // either names the coordinate of the board it was built from.
        let part_at = |x: i64| {
            let mut part = Component::new(
                "C1",
                "",
                "",
                LayerSide::Top,
                Point::new(Nm::new(x), Nm::ZERO),
                Deg::ZERO,
            );
            part.pins.push(ComponentPin::new(
                "1",
                Point::new(Nm::new(x - 1_000_000), Nm::ZERO),
            ));
            part.pins.push(ComponentPin::new(
                "2",
                Point::new(Nm::new(x + 1_000_000), Nm::ZERO),
            ));
            part
        };
        let mut source = board();
        source.components.push(part_at(0));
        let mut panel = board();
        panel.components.push(part_at(100_000_000));
        assert_eq!(centroid_report(&source).rows[0][1], "0.000");
        assert_eq!(centroid_report(&panel).rows[0][1], "100.000");
    }

    #[test]
    fn the_net_count_matches_the_table() {
        let mut board = board();
        let pin = |reference: &str, number: &str, net: &str| {
            let mut component =
                Component::new(reference, "", "", LayerSide::Top, Point::ORIGIN, Deg::ZERO);
            component.pins.push(ComponentPin {
                number: number.to_owned(),
                net: Some(net.to_owned()),
                position: Point::ORIGIN,
                rotation: Deg::ZERO,
            });
            component
        };
        board.components.push(pin("U1", "1", "GND"));
        board.components.push(pin("U1", "2", "VCC"));
        board.components.push(pin("R1", "1", "GND"));
        assert_eq!(netlist_count(&board), netlist_report(&board).rows.len());
        assert_eq!(netlist_count(&board), 2);
        let report = netlist_report(&board);
        assert_eq!(
            report.search.len(),
            report.rows.len(),
            "every row has a search haystack"
        );
        assert!(
            report
                .search
                .iter()
                .any(|haystack| haystack.contains("u1.1")),
            "the references are searchable in lower case"
        );
    }

    #[test]
    fn the_d_code_report_counts_flashes_and_draws() {
        let board = board();
        let report = d_code_report(&board, None, false);
        assert_eq!(report.rows.len(), 1);
        let row = &report.rows[0];
        assert_eq!(row[0], "top");
        assert_eq!(row[1], "D10");
        assert_eq!(row[2], "circle 0.500");
        assert_eq!(row[4], "1", "flashes");
        assert_eq!(row[5], "1", "draws");
        assert_eq!(row[6], "2", "total");
    }

    #[test]
    fn the_shape_text_names_a_styled_rectangle_corner_and_mirror() {
        let plain = ApertureShape::Rectangle {
            width: Nm::new(1_000_000),
            height: Nm::new(500_000),
            rotation: Deg::ZERO,
            corner: etcharion_model::CornerStyle::Square,
            mirror: etcharion_model::Mirror::None,
            corner_size: Nm::ZERO,
        };
        assert_eq!(shape_text(&plain), "rect 1.000x0.500");
        let rounded = ApertureShape::Rectangle {
            width: Nm::new(1_000_000),
            height: Nm::new(500_000),
            rotation: Deg::ZERO,
            corner: etcharion_model::CornerStyle::Round,
            mirror: etcharion_model::Mirror::None,
            corner_size: Nm::new(100_000),
        };
        assert_eq!(shape_text(&rounded), "rect 1.000x0.500 round r0.100");
        let chamfered = ApertureShape::Rectangle {
            width: Nm::new(1_000_000),
            height: Nm::new(500_000),
            rotation: Deg::ZERO,
            corner: etcharion_model::CornerStyle::Chamfer,
            mirror: etcharion_model::Mirror::X,
            corner_size: Nm::new(50_000),
        };
        assert_eq!(
            shape_text(&chamfered),
            "rect 1.000x0.500 chamfer c0.050 mirror X"
        );
    }

    #[test]
    fn the_d_code_report_scope_lists_only_the_chosen_layer() {
        let mut board = board();
        let mut second = Layer::new("bottom", LayerKind::Copper, LayerSide::Bottom);
        second.apertures.insert(
            20,
            Aperture {
                code: 20,
                shape: ApertureShape::Rectangle {
                    width: Nm::new(1_000_000),
                    height: Nm::new(500_000),
                    rotation: Deg::ZERO,
                    corner: etcharion_model::CornerStyle::Round,
                    mirror: etcharion_model::Mirror::None,
                    corner_size: Nm::new(100_000),
                },
            },
        );
        board.push(second);
        assert_eq!(d_code_report(&board, None, false).rows.len(), 2);
        let second_only = d_code_report(&board, Some(1), false);
        assert_eq!(second_only.rows.len(), 1);
        assert_eq!(second_only.rows[0][0], "bottom");
        assert_eq!(second_only.rows[0][1], "D20");
        assert!(d_code_report(&board, Some(9), false).rows.is_empty());
    }

    #[test]
    fn the_undefined_filter_keeps_only_shapeless_apertures() {
        let mut board = board();
        board.layers[0].apertures.insert(
            11,
            Aperture {
                code: 11,
                shape: ApertureShape::Unsupported,
            },
        );
        assert_eq!(d_code_report(&board, None, false).rows.len(), 2);
        let undefined = d_code_report(&board, None, true);
        assert_eq!(undefined.rows.len(), 1);
        assert_eq!(undefined.rows[0][1], "D11");
    }

    #[test]
    fn the_bom_groups_by_value_and_footprint() {
        let mut board = board();
        let mut first = Component::new(
            "R1",
            "10k",
            "R0402",
            LayerSide::Top,
            Point::ORIGIN,
            Deg::ZERO,
        );
        first.pins.push(ComponentPin::new("1", Point::ORIGIN));
        let mut second = Component::new(
            "R2",
            "10k",
            "R0402",
            LayerSide::Top,
            Point::ORIGIN,
            Deg::ZERO,
        );
        second.pins.push(ComponentPin::new("1", Point::ORIGIN));
        board.components.push(first);
        board.components.push(second);
        let report = bom_report(&board, false);
        assert_eq!(report.rows.len(), 1);
        assert_eq!(report.rows[0][2], "2");
        assert_eq!(report.rows[0][3], "R1, R2");
    }

    #[test]
    fn drill_tools_list_their_diameter_and_hits() {
        let mut drill = Layer::new("drill", LayerKind::Drill, LayerSide::None);
        drill.apertures.insert(
            1,
            Aperture {
                code: 1,
                shape: ApertureShape::Circle {
                    diameter: Nm::new(300_000),
                },
            },
        );
        drill.add_object(
            ObjectKind::Flash,
            1,
            Nm::ZERO,
            &[Point::new(Nm::ZERO, Nm::ZERO)],
            &[],
        );
        let mut board = board();
        board.push(drill);
        let report = nc_tools_report(&board);
        assert_eq!(report.rows.len(), 1);
        assert_eq!(report.rows[0][2], "0.300");
        assert_eq!(report.rows[0][3], "1");
        assert_eq!(report.rows[0][4], "0");
        assert_eq!(report.rows[0][5], "—");
        assert_eq!(report.rows[0][7], "drill");
    }
}
