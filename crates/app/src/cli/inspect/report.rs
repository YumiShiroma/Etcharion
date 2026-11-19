//! The info document and the CSV reports the inspection commands print.

use super::*;

/// Drill bookkeeping a conformance case can assert: how many tools are used and
/// how many objects are routed slots rather than single hits.
pub(super) fn drill_metrics(board: &Board) -> (usize, usize) {
    use etcharion_model::{LayerKind, ObjectKind};
    let mut tools = std::collections::BTreeSet::new();
    let mut slots = 0;
    for layer in board
        .layers
        .iter()
        .filter(|layer| layer.kind() == LayerKind::Drill)
    {
        for object in &layer.objects {
            tools.insert(object.aperture);
            if object.kind != ObjectKind::Flash {
                slots += 1;
            }
        }
    }
    (tools.len(), slots)
}

/// The `border:` line `info` prints, which names the drawn edge the job is cut
/// to rather than the drawing's own bounds.
pub(super) fn border_note(board: &Board) -> Option<String> {
    board.outline_bounds().map(|border| {
        format!(
            "  border: {:.3} × {:.3} mm",
            border.width().to_mm(),
            border.height().to_mm()
        )
    })
}

/// The machine-readable `info` document.
pub(super) fn info_json(
    board: &Board,
    board_name: &str,
    artwork_layers: usize,
    artwork_objects: usize,
    drill_count: usize,
    net_count: Option<usize>,
) -> serde_json::Value {
    let bbox_mm = geometry_bounds(board).map(|bbox| {
        [
            bbox.min().x.to_mm(),
            bbox.min().y.to_mm(),
            bbox.max().x.to_mm(),
            bbox.max().y.to_mm(),
        ]
    });
    let border_mm = board.outline_bounds().map(|bbox| {
        [
            bbox.min().x.to_mm(),
            bbox.min().y.to_mm(),
            bbox.max().x.to_mm(),
            bbox.max().y.to_mm(),
        ]
    });
    let mut object_attributes: std::collections::BTreeMap<String, usize> =
        std::collections::BTreeMap::new();
    for layer in &board.layers {
        for object in &layer.objects {
            if let Some(set) = layer.object_attributes(object) {
                for key in set.keys() {
                    *object_attributes.entry(key.clone()).or_default() += 1;
                }
            }
        }
    }
    let layers = board
        .layers
        .iter()
        .map(|layer| {
            let bounds = layer_geometry_bounds(layer).map(|bbox| {
                [
                    bbox.min().x.to_mm(),
                    bbox.min().y.to_mm(),
                    bbox.max().x.to_mm(),
                    bbox.max().y.to_mm(),
                ]
            });
            serde_json::json!({
                "name": layer.name,
                "type": layer.ty.to_string(),
                "kind": format!("{:?}", layer.kind()).to_lowercase(),
                "side": format!("{:?}", layer.side).to_lowercase(),
                "objects": layer.objects.len(),
                "bbox_mm": bounds,
            })
        })
        .collect::<Vec<_>>();
    serde_json::json!({
        "title": board_name,
        "layer_count": artwork_layers,
        "object_count": artwork_objects,
        "drill_count": drill_count,
        "component_count": board.component_count(),
        "net_count": net_count,
        "bbox_mm": bbox_mm,
        "border_mm": border_mm,
        "stackup_thickness_mm": board.stackup.total_thickness().to_mm(),
        "object_attributes": object_attributes,
        "layers": layers,
    })
}

/// Bounds of the whole board including apertures, matching the reference report.
///
/// The union lives in the model beside the border, because the panel prints the
/// same two sizes and a second copy of the fold would drift.
pub(super) fn geometry_bounds(board: &Board) -> Option<etcharion_model::BBox> {
    board.drawing_bounds()
}

/// The bill of materials as CSV, sorted by reference.
pub(crate) fn bom_csv(board: &Board) -> String {
    let mut components = board.components.clone();
    components.sort_by(|left, right| {
        reference_key(&left.reference).cmp(&reference_key(&right.reference))
    });
    let mut csv = String::from("Reference,Value,Footprint,Side,LCSC,MPN,Pins,Connected\n");
    for component in components {
        let lcsc = component
            .properties
            .get("LCSC_Part")
            .map_or("", String::as_str);
        let mpn = component.properties.get("MPN").map_or("", String::as_str);
        csv.push_str(&format!(
            "{},{},{},{:?},{},{},{},{}\n",
            csv_field(&component.reference),
            csv_field(&component.value),
            csv_field(&component.footprint),
            component.side,
            csv_field(lcsc),
            csv_field(mpn),
            component.pins.len(),
            component.connected_pins()
        ));
    }
    csv
}

/// Pick-and-place positions as CSV, or `None` when the board has no components.
///
/// The numbers are read from the board's space origin, the same datum the
/// window shows and the operator set, so a report row and a part on screen
/// state one coordinate. The header names that datum in absolute millimetres
/// and states the unit, because a machine cannot see the window; the artwork
/// itself stays absolute and is not touched here.
pub(crate) fn positions_csv(board: &Board) -> Option<String> {
    if board.components.is_empty() {
        return None;
    }
    let space = board.origins.space();
    let mut components = board.components.clone();
    components.sort_by(|left, right| {
        reference_key(&left.reference).cmp(&reference_key(&right.reference))
    });
    let mut csv = format!(
        "# datum: space origin absolute X {:.4} Y {:.4} mm; X_mm and Y_mm are mm from it\n",
        space.x.to_mm(),
        space.y.to_mm()
    );
    csv.push_str("Ref,Value,Footprint,Side,X_mm,Y_mm,Rotation,Pins,Connected\n");
    for component in components {
        // The same coordinate the centroid report and the Parts table read:
        // the middle of the pads, measured from the space origin.
        let centroid = board.origins.read(component.centroid());
        csv.push_str(&format!(
            "{},{},{},{:?},{:.4},{:.4},{:.1},{},{}\n",
            csv_field(&component.reference),
            csv_field(&component.value),
            csv_field(&component.footprint),
            component.side,
            centroid.x.to_mm(),
            centroid.y.to_mm(),
            component.rotation.get(),
            component.pins.len(),
            component.connected_pins()
        ));
    }
    Some(csv)
}

#[cfg(test)]
mod tests {
    use super::*;
    use etcharion_model::{
        Component, ComponentPin, Deg, Layer, LayerKind, LayerSide, Nm, ObjectKind, OriginKind,
        Point,
    };

    #[test]
    fn the_positions_row_is_the_centroid_report_row() {
        // The dialog's table and the position export must name one coordinate
        // for C1: the middle of the pads, not the placement origin.
        let mut board = Board::new();
        let mut part = Component::new("C1", "", "", LayerSide::Top, Point::ORIGIN, Deg::ZERO);
        for (number, x, y) in [("1", 0, 0), ("2", 3_000_000, 4_000_000)] {
            part.pins.push(ComponentPin::new(
                number,
                Point::new(Nm::new(x), Nm::new(y)),
            ));
        }
        board.components.push(part);
        board.origins.set(
            OriginKind::Space,
            Some(Point::new(Nm::new(31_610_000), Nm::new(87_730_000))),
        );
        let csv = positions_csv(&board).expect("positions");
        let cells: Vec<&str> = csv.lines().nth(2).unwrap().split(',').collect();
        let report = etcharion_ops::centroid_report(&board);
        let expected = &report.rows[0];
        let value = |cell: &str| cell.parse::<f64>().expect("a millimetre");
        assert_eq!(cells[0], expected[0], "reference");
        assert!((value(cells[4]) - value(&expected[1])).abs() < 1e-6, "x");
        assert!((value(cells[5]) - value(&expected[2])).abs() < 1e-6, "y");
    }

    #[test]
    fn info_prints_the_shared_border_and_drawing_sizes() {
        // `info` and the panel read the same pair of model helpers: the border
        // is the outline's centre line, the bounds are everything drawn.
        let mut board = Board::new();
        let mut outline = Layer::new("Edge", LayerKind::Outline, LayerSide::None);
        outline.add_object(
            ObjectKind::Trace,
            0,
            Nm::ZERO,
            &[
                Point::new(Nm::ZERO, Nm::ZERO),
                Point::new(Nm::new(10_000_000), Nm::ZERO),
                Point::new(Nm::new(10_000_000), Nm::new(5_000_000)),
            ],
            &[],
        );
        let mut copper = Layer::new("F.CU", LayerKind::Copper, LayerSide::Top);
        copper.add_object(
            ObjectKind::Trace,
            0,
            Nm::ZERO,
            &[
                Point::new(Nm::ZERO, Nm::ZERO),
                Point::new(Nm::new(12_000_000), Nm::ZERO),
                Point::new(Nm::new(12_000_000), Nm::new(5_000_000)),
            ],
            &[],
        );
        board.push(outline);
        board.push(copper);

        let drawing = geometry_bounds(&board).expect("the drawing has bounds");
        assert_eq!(drawing.width().to_mm(), 12.0);
        assert_eq!(drawing.height().to_mm(), 5.0);
        assert_eq!(
            border_note(&board).as_deref(),
            Some("  border: 10.000 × 5.000 mm")
        );
    }
}
