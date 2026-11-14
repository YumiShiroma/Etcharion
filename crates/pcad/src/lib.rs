//! P-CAD ASCII, the `ACCEL_ASCII` text export.
//!
//! The file is a list of S-expressions: a header, a library of pad styles, and
//! then one record per object. This module turns the text into that tree; the
//! mapping onto [`etcharion_model::Board`] builds on it.

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used, clippy::panic))]

mod board;
mod design;
mod error;
mod footprints;
mod layers;
mod patterns;
mod pour;
mod styles;
pub mod text;
pub mod texts;
mod tree;

pub use board::{PcadStats, to_board, to_board_reported};
pub use design::{ApertureDef, Via, read_apertures, read_vias};
pub use error::PcadError;
pub use footprints::{Footprint, Graphic, Shape, read_footprints};
pub use layers::{LayerDef, LayerType, read_layers};
pub use patterns::{Pattern, read_patterns};
pub(crate) use styles::{EXPORT_PEN, TextStyle};
pub use styles::{LayerRef, PadShape, Style, read_library};
pub use texts::extent;
pub use texts::{Source, TextRecord, read_texts};
pub use tree::{Node, parse};

/// The head atom of a list node, which names the record.
pub(crate) fn head_of(node: &Node) -> Option<&str> {
    node.items()
        .and_then(|items| items.first())
        .and_then(Node::atom)
}

/// The text of the first atom inside a node, as `(ref "value")` writes it.
pub(crate) fn text_of(node: &Node) -> String {
    node.items()
        .and_then(|inner| inner.get(1))
        .and_then(Node::atom)
        .unwrap_or_default()
        .to_owned()
}

/// Every node of the tree, depth first.
pub(crate) fn walk_all(tree: &Tree) -> Vec<&Node> {
    fn push<'a>(node: &'a Node, found: &mut Vec<&'a Node>) {
        found.push(node);
        if let Some(items) = node.items() {
            for item in items {
                push(item, found);
            }
        }
    }
    let mut found = Vec::new();
    for node in &tree.nodes {
        push(node, &mut found);
    }
    found
}

/// Parses a P-CAD ASCII board into a tree.
///
/// # Errors
///
/// Returns [`PcadError`] when the file does not start with the `ACCEL_ASCII`
/// banner, or when a parenthesis is unbalanced or a string is not closed.
pub fn parse_board(text: &str) -> Result<Tree, PcadError> {
    let nodes = parse(text)?;
    Ok(Tree { nodes })
}

/// The parsed document.
#[derive(Clone, Debug, Default)]
pub struct Tree {
    /// Top-level records, in file order.
    pub nodes: Vec<Node>,
}

impl Tree {
    /// The value of the first top-level list called `name`.
    #[must_use]
    pub fn find(&self, name: &str) -> Option<&Node> {
        self.nodes
            .iter()
            .find(|node| matches!(node, Node::List(items) if items.first().is_some_and(|head| head.atom() == Some(name))))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The real board runs only when `ETCHARION_PCAD` points at a `.pcb` export.
    #[test]
    fn a_real_board_parses_into_a_tree() {
        let Ok(path) = std::env::var("ETCHARION_PCAD") else {
            eprintln!("pcad: set ETCHARION_PCAD to a P-CAD ASCII board");
            return;
        };
        // P-CAD writes 8-bit text, so the bytes are decoded lossily: a stray
        // copyright sign must not reject a whole board.
        let bytes = std::fs::read(&path).unwrap_or_default();
        assert!(!bytes.is_empty(), "cannot read {path}");
        let text = String::from_utf8_lossy(&bytes);
        let parsed = parse_board(&text);
        assert!(parsed.is_ok(), "{parsed:?}");
        let tree = parsed.unwrap_or_default();
        let mut names: Vec<String> = tree
            .nodes
            .iter()
            .filter_map(|node| node.items()?.first()?.atom().map(str::to_owned))
            .collect();
        names.sort();
        names.dedup();
        eprintln!("pcad: {} top-level records: {names:?}", tree.nodes.len());
        assert!(tree.find("asciiHeader").is_some(), "no header");
        assert!(tree.find("library").is_some(), "no library");
        assert!(tree.find("pcbDesign").is_some(), "no design body");
        assert!(tree.find("netlist").is_some(), "no netlist");
    }
}

#[cfg(test)]
mod style_tests {
    use super::*;

    const SAMPLE: &str = r#"(library "Library_1"
  (padStyleDef "(Default)"
    (holeDiam 0.9652)
    (StartRange 1)
    (EndRange 2)
    (padShape (layerNumRef 1) (padShapeType Ellipse) (shapeWidth 1.524) (shapeHeight 1.524) )
    (padShape (layerType Signal) (padShapeType Ellipse) (shapeWidth 1.27) (shapeHeight 1.27) )
    (padShape (layerType Plane) (padShapeType Thrm4_45) (outsideDiam 2.1336) (insideDiam 1.524) )
  )
)"#;

    #[test]
    fn a_style_carries_its_drill_and_its_layer_shapes() {
        let tree = parse_board(SAMPLE).unwrap_or_default();
        let styles = read_library(&tree);
        let Some(style) = styles.get("(Default)") else {
            return;
        };
        assert_eq!(style.hole, etcharion_model::Nm::new(965_200));
        assert_eq!(style.shapes.len(), 3);
        assert_eq!(
            style.shape_on(1),
            Some(&etcharion_model::ApertureShape::Circle {
                diameter: etcharion_model::Nm::new(1_524_000)
            })
        );
        // A layer without its own entry falls back to the signal shape.
        assert_eq!(
            style.shape_on(4),
            Some(&etcharion_model::ApertureShape::Circle {
                diameter: etcharion_model::Nm::new(1_270_000)
            })
        );
    }

    #[test]
    fn the_real_library_has_styles_with_drills() {
        let Ok(path) = std::env::var("ETCHARION_PCAD") else {
            eprintln!("pcad: set ETCHARION_PCAD to a P-CAD ASCII board");
            return;
        };
        let bytes = std::fs::read(&path).unwrap_or_default();
        assert!(!bytes.is_empty(), "cannot read {path}");
        let text = String::from_utf8_lossy(&bytes);
        let tree = parse_board(&text).unwrap_or_default();
        let styles = read_library(&tree);
        eprintln!("pcad: {} pad styles", styles.len());
        assert!(styles.len() > 50, "only {} styles", styles.len());
        assert!(
            styles.values().any(|style| style.hole.get() > 0),
            "no style has a drill"
        );
    }
}

#[cfg(test)]
mod layer_tests {
    use super::*;

    #[test]
    fn layers_come_with_their_numbers_and_kinds() {
        let sample = r#"(pcbDesign "D"
  (pcbDesignHeader
    (layerDef "Top" (layerNum 1) (layerType Signal))
    (layerDef "Top Silk" (layerNum 6) (layerType NonSignal))
  )
)"#;
        let tree = parse_board(sample).unwrap_or_default();
        let layers = read_layers(&tree);
        assert_eq!(layers.len(), 2);
        assert_eq!(layers[0].name, "Top");
        assert_eq!(layers[0].number, 1);
        assert_eq!(layers[0].kind, LayerType::Signal);
        assert_eq!(layers[1].kind, LayerType::NonSignal);
    }

    #[test]
    fn the_real_board_lists_its_layers() {
        let Ok(path) = std::env::var("ETCHARION_PCAD") else {
            eprintln!("pcad: set ETCHARION_PCAD to a P-CAD ASCII board");
            return;
        };
        let bytes = std::fs::read(&path).unwrap_or_default();
        assert!(!bytes.is_empty(), "cannot read {path}");
        let text = String::from_utf8_lossy(&bytes);
        let tree = parse_board(&text).unwrap_or_default();
        let layers = read_layers(&tree);
        let signal = layers
            .iter()
            .filter(|layer| layer.kind == LayerType::Signal)
            .count();
        eprintln!("pcad: {} layers, {signal} signal", layers.len());
        assert!(layers.len() > 10, "only {} layers", layers.len());
        assert_eq!(signal, 2, "expected a two-layer board");
    }
}

#[cfg(test)]
mod design_tests {
    use super::*;

    #[test]
    fn apertures_and_vias_keep_their_numbers() {
        let sample = r#"(pcbDesign "D"
  (apertureDef (dCode 10) (apertureShape Ellipse) (width 0.254) (height 0.254) (holeDiam 0.0) (apertureType draw))
  (apertureDef (dCode 12) (apertureShape Rect) (width 1.5) (height 0.8) (holeDiam 0.0) (apertureType draw))
  (via (viaStyleRef "D40") (pt 99.873 121.213) (netNameRef "GND"))
)"#;
        let tree = parse_board(sample).unwrap_or_default();
        let apertures = read_apertures(&tree);
        assert_eq!(apertures.len(), 2);
        let Some(round) = apertures.get(&10) else {
            return;
        };
        assert_eq!(
            round.shape,
            etcharion_model::ApertureShape::Circle {
                diameter: etcharion_model::Nm::new(254_000)
            }
        );
        assert!(matches!(
            apertures.get(&12).map(|aperture| &aperture.shape),
            Some(etcharion_model::ApertureShape::RoundedRectangle { .. })
        ));
        let vias = read_vias(&tree);
        assert_eq!(vias.len(), 1);
        assert_eq!(vias[0].style, "D40");
        assert_eq!(vias[0].net, "GND");
        assert!((vias[0].at[0] - 99.873).abs() < 1e-9);
    }

    #[test]
    fn the_real_design_has_apertures_and_vias() {
        let Ok(path) = std::env::var("ETCHARION_PCAD") else {
            eprintln!("pcad: set ETCHARION_PCAD to a P-CAD ASCII board");
            return;
        };
        let bytes = std::fs::read(&path).unwrap_or_default();
        assert!(!bytes.is_empty(), "cannot read {path}");
        let text = String::from_utf8_lossy(&bytes);
        let tree = parse_board(&text).unwrap_or_default();
        let apertures = read_apertures(&tree);
        let vias = read_vias(&tree);
        let nets: std::collections::BTreeSet<&str> = vias
            .iter()
            .map(|via| via.net.as_str())
            .filter(|net| !net.is_empty())
            .collect();
        eprintln!(
            "pcad: {} apertures, {} vias, {} nets on vias",
            apertures.len(),
            vias.len(),
            nets.len()
        );
        assert!(apertures.len() > 50, "only {} apertures", apertures.len());
        assert!(vias.len() > 100, "only {} vias", vias.len());
        assert!(!nets.is_empty(), "no net names on vias");
    }
}

#[cfg(test)]
mod board_tests {
    use super::*;

    #[test]
    fn a_design_becomes_a_board_with_copper_and_flashed_vias() {
        let sample = r#"(library "L"
  (padStyleDef "D40.PS" (holeDiam 0.5)
    (padShape (layerNumRef 1) (padShapeType Ellipse) (shapeWidth 1.0) (shapeHeight 1.0))
  )
)
(pcbDesign "D"
  (layerDef "Top" (layerNum 1) (layerType Signal))
  (layerDef "Bottom" (layerNum 2) (layerType Signal))
  (apertureDef (dCode 10) (apertureShape Ellipse) (width 0.254) (height 0.254) (holeDiam 0.0))
  (via (viaStyleRef "D40") (pt 10.0 20.0) (netNameRef "GND"))
)"#;
        let tree = parse_board(sample).unwrap_or_default();
        let board = to_board(&tree);
        assert_eq!(board.layers.len(), 2);
        let copper: Vec<_> = board
            .layers
            .iter()
            .filter(|layer| layer.kind() == etcharion_model::LayerKind::Copper)
            .collect();
        assert_eq!(copper.len(), 2);
        // One via, flashed on both copper layers.
        assert_eq!(copper[0].objects.len(), 1);
        assert_eq!(copper[1].objects.len(), 1);
    }

    #[test]
    fn the_real_design_becomes_a_board() {
        let Ok(path) = std::env::var("ETCHARION_PCAD") else {
            eprintln!("pcad: set ETCHARION_PCAD to a P-CAD ASCII board");
            return;
        };
        let bytes = std::fs::read(&path).unwrap_or_default();
        assert!(!bytes.is_empty(), "cannot read {path}");
        let text = String::from_utf8_lossy(&bytes);
        let tree = parse_board(&text).unwrap_or_default();
        let board = to_board(&tree);
        let copper = board
            .layers
            .iter()
            .filter(|layer| layer.kind() == etcharion_model::LayerKind::Copper)
            .count();
        let top = board
            .layers
            .iter()
            .filter(|layer| layer.kind() == etcharion_model::LayerKind::Copper)
            .map(|layer| layer.objects.len())
            .max()
            .unwrap_or(0);
        let traces: usize = board
            .layers
            .iter()
            .map(|layer| {
                layer
                    .objects
                    .iter()
                    .filter(|object| object.kind == etcharion_model::ObjectKind::Trace)
                    .count()
            })
            .sum();
        eprintln!(
            "pcad: board {} layers, {copper} copper, {traces} traces, {top} objects on a side, {} total",
            board.layers.len(),
            board.object_count()
        );
        assert_eq!(copper, 2);
        assert!(traces > 4000, "only {traces} traces");
        assert!(top > 2500, "only {top} objects on a copper layer");
    }
}

#[cfg(test)]
mod pattern_tests {
    use super::*;

    #[test]
    fn placements_keep_their_component_and_pose() {
        let sample = r#"(pcbDesign "D"
  (pattern (patternRef "1210_1") (refDesRef "C4") (pt 101.25 126.375) (rotation 180.0) (isFlipped True))
)"#;
        let tree = parse_board(sample).unwrap_or_default();
        let patterns = read_patterns(&tree);
        assert_eq!(patterns.len(), 1);
        assert_eq!(patterns[0].refdes, "C4");
        assert_eq!(patterns[0].footprint, "1210_1");
        assert!((patterns[0].rotation - 180.0).abs() < 1e-9);
        assert!(patterns[0].flipped);
    }

    #[test]
    fn the_real_board_places_its_components() {
        let Ok(path) = std::env::var("ETCHARION_PCAD") else {
            return;
        };
        let bytes = std::fs::read(&path).unwrap_or_default();
        assert!(!bytes.is_empty(), "cannot read {path}");
        let text = String::from_utf8_lossy(&bytes);
        let tree = parse_board(&text).unwrap_or_default();
        let patterns = read_patterns(&tree);
        let flipped = patterns.iter().filter(|pattern| pattern.flipped).count();
        eprintln!(
            "pcad: {} placed patterns, {flipped} on the bottom",
            patterns.len()
        );
        assert!(patterns.len() > 100, "only {} placements", patterns.len());
    }
}

#[cfg(test)]
mod report_tests {
    use super::*;

    #[test]
    fn a_design_with_nothing_unread_reports_nothing() {
        let tree = parse_board("(asciiVersion 3 0)").expect("parsed");
        let (board, stats) = to_board_reported(&tree);
        assert!(board.layers.is_empty());
        assert_eq!(stats.pads_without_style, 0);
        assert_eq!(stats.pads_without_shape, 0);
        assert_eq!(stats.texts_without_style, 0);
        assert_eq!(stats.pours_unfilled, 0);
    }
}
