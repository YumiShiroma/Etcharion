//! P-CAD ASCII, the `ACCEL_ASCII` text export.
//!
//! The file is a list of S-expressions: a header, a library of pad styles, and
//! then one record per object. This module turns the text into that tree; the
//! mapping onto [`etcharion_model::Board`] builds on it.

mod error;
mod tree;

pub use error::PcadError;
pub use tree::{Node, parse};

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
