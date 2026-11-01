//! Physical stackup.
//!
//! The stackup is data, not geometry: copper and dielectric rows with thickness,
//! material and electrical properties. It is what turns a board into a physical
//! object, and what impedance and 3D rules will read.
//!
//! Rows are ordered top to bottom. A copper row may link to one copper layer; a
//! dielectric row may not. Validation reports problems instead of refusing to
//! load, because a half-filled stackup from an importer is still worth showing.

use serde::{Deserialize, Serialize};

use crate::board::{Board, LayerKind, LayerSide};
use crate::units::Nm;

/// Whether a row is copper or dielectric.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum StackupKind {
    /// A copper layer.
    Copper,
    /// Insulating material between copper.
    #[default]
    Dielectric,
}

/// One physical row.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct StackupLayer {
    /// Row name, usually the layer name for copper.
    pub name: String,
    /// Copper or dielectric.
    pub kind: StackupKind,
    /// Index into `Board::layers` for a copper row.
    pub layer_index: Option<usize>,
    /// Thickness in nanometres.
    pub thickness_nm: i64,
    /// Material name, for dielectrics and for the copper finish.
    pub material: String,
    /// Copper weight in ounces, when known.
    pub copper_weight_oz: Option<f32>,
    /// Dielectric constant, for dielectrics.
    pub dielectric_constant: Option<f32>,
    /// Loss tangent, for dielectrics.
    pub loss_tangent: Option<f32>,
}

impl StackupLayer {
    /// Creates a copper row.
    #[must_use]
    pub fn copper(name: impl Into<String>, layer_index: usize, thickness_nm: i64) -> Self {
        Self {
            name: name.into(),
            kind: StackupKind::Copper,
            layer_index: Some(layer_index),
            thickness_nm,
            material: "Copper".to_owned(),
            copper_weight_oz: None,
            dielectric_constant: None,
            loss_tangent: None,
        }
    }

    /// Creates a dielectric row.
    #[must_use]
    pub fn dielectric(name: impl Into<String>, thickness_nm: i64, material: &str) -> Self {
        Self {
            name: name.into(),
            kind: StackupKind::Dielectric,
            layer_index: None,
            thickness_nm,
            material: material.to_owned(),
            copper_weight_oz: None,
            dielectric_constant: None,
            loss_tangent: None,
        }
    }

    /// Thickness of this row.
    #[must_use]
    pub fn thickness(&self) -> Nm {
        Nm::new(self.thickness_nm)
    }
}

/// The whole stackup, top to bottom.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Stackup {
    /// Rows in physical order.
    pub layers: Vec<StackupLayer>,
}

/// A problem with the stackup.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StackupIssue {
    /// A row has no thickness or a negative one.
    Thickness {
        /// Row name.
        name: String,
    },
    /// A copper row points at a layer that is not copper.
    Link {
        /// Row name.
        name: String,
    },
    /// Two copper rows point at the same layer.
    Duplicate {
        /// Layer index repeated.
        layer_index: usize,
    },
    /// A dielectric row claims a copper link.
    DielectricLink {
        /// Row name.
        name: String,
    },
}

impl Stackup {
    /// Total thickness.
    #[must_use]
    pub fn total_thickness(&self) -> Nm {
        Nm::new(
            self.layers
                .iter()
                .map(|layer| layer.thickness_nm.max(0))
                .sum(),
        )
    }

    /// Reports rows that cannot be trusted.
    #[must_use]
    pub fn validate(&self, board: &Board) -> Vec<StackupIssue> {
        let mut issues = Vec::new();
        let mut seen = Vec::new();

        for row in &self.layers {
            if row.thickness_nm <= 0 {
                issues.push(StackupIssue::Thickness {
                    name: row.name.clone(),
                });
            }
            match (row.kind, row.layer_index) {
                (StackupKind::Copper, Some(index)) => {
                    let is_copper = board
                        .layers
                        .get(index)
                        .is_some_and(|layer| layer.kind() == LayerKind::Copper);
                    if !is_copper {
                        issues.push(StackupIssue::Link {
                            name: row.name.clone(),
                        });
                    }
                    if seen.contains(&index) {
                        issues.push(StackupIssue::Duplicate { layer_index: index });
                    } else {
                        seen.push(index);
                    }
                }
                (StackupKind::Copper, None) => issues.push(StackupIssue::Link {
                    name: row.name.clone(),
                }),
                (StackupKind::Dielectric, Some(_)) => issues.push(StackupIssue::DielectricLink {
                    name: row.name.clone(),
                }),
                (StackupKind::Dielectric, None) => {}
            }
        }

        issues
    }

    /// Builds a plausible stackup from the copper layers present.
    ///
    /// Copper rows follow the physical order of the board: top side, inner
    /// layers by index, bottom side. A dielectric row is inserted between every
    /// pair, because a board with copper touching copper is not a stackup.
    #[must_use]
    pub fn auto_build(board: &Board) -> Self {
        let mut copper: Vec<(usize, &str)> = board
            .layers
            .iter()
            .enumerate()
            .filter(|(_, layer)| layer.kind() == LayerKind::Copper)
            .map(|(index, layer)| (index, layer.name.as_str()))
            .collect();

        copper.sort_by_key(|(_, name)| {
            let lower = name.to_ascii_lowercase();
            let side = if lower.contains("-f_") || lower.contains("f.cu") || lower.contains("top") {
                0
            } else if lower.contains("-b_") || lower.contains("b.cu") || lower.contains("bottom") {
                2
            } else {
                1
            };
            (side, lower.clone())
        });

        let mut stackup = Stackup::default();
        for (position, (index, name)) in copper.iter().enumerate() {
            if position > 0 {
                stackup.layers.push(StackupLayer::dielectric(
                    format!("Prepreg {position}"),
                    200_000,
                    "FR-4",
                ));
            }
            stackup
                .layers
                .push(StackupLayer::copper(*name, *index, 35_000));
        }
        stackup
    }

    /// Number of copper rows.
    #[must_use]
    pub fn copper_count(&self) -> usize {
        self.layers
            .iter()
            .filter(|layer| layer.kind == StackupKind::Copper)
            .count()
    }

    /// Returns the copper row linked to a layer, if any.
    #[must_use]
    pub fn row_for_layer(&self, layer_index: usize) -> Option<&StackupLayer> {
        self.layers
            .iter()
            .find(|row| row.layer_index == Some(layer_index))
    }
}

/// Physical top-to-bottom height of a layer in the stackup, for previews.
#[must_use]
pub fn layer_elevation(stackup: &Stackup, layer_index: usize) -> Option<Nm> {
    let mut height = 0i64;
    for row in &stackup.layers {
        if row.layer_index == Some(layer_index) {
            return Some(Nm::new(height.max(0)));
        }
        height += row.thickness_nm.max(0);
    }
    None
}

/// Board sides in physical order, used by the auto-builder and by previews.
#[must_use]
pub fn side_order(side: LayerSide) -> u8 {
    match side {
        LayerSide::Top => 0,
        LayerSide::Inner => 1,
        LayerSide::Bottom => 2,
        LayerSide::None => 1,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::board::Layer;

    fn board() -> Board {
        let mut board = Board::new();
        board.push(Layer::new("board-F_Cu", LayerKind::Copper, LayerSide::Top));
        board.push(Layer::new(
            "board-In1_Cu",
            LayerKind::Copper,
            LayerSide::Inner,
        ));
        board.push(Layer::new(
            "board-B_Cu",
            LayerKind::Copper,
            LayerSide::Bottom,
        ));
        board.push(Layer::new("edge", LayerKind::Outline, LayerSide::None));
        board
    }

    #[test]
    fn auto_build_puts_a_dielectric_between_copper() {
        let stackup = Stackup::auto_build(&board());
        assert_eq!(stackup.layers.len(), 5);
        assert_eq!(stackup.copper_count(), 3);
        assert_eq!(stackup.layers[0].kind, StackupKind::Copper);
        assert_eq!(stackup.layers[1].kind, StackupKind::Dielectric);
        assert!(stackup.total_thickness().get() > 0);
    }

    #[test]
    fn a_fresh_stackup_validates() {
        let board = board();
        let stackup = Stackup::auto_build(&board);
        assert!(stackup.validate(&board).is_empty());
    }

    #[test]
    fn a_zero_thickness_row_is_reported() {
        let board = board();
        let mut stackup = Stackup::auto_build(&board);
        stackup.layers[1].thickness_nm = 0;
        assert!(
            stackup
                .validate(&board)
                .iter()
                .any(|issue| matches!(issue, StackupIssue::Thickness { .. }))
        );
    }

    #[test]
    fn a_copper_row_pointing_at_an_outline_is_reported() {
        let board = board();
        let mut stackup = Stackup::auto_build(&board);
        stackup.layers[0].layer_index = Some(3);
        assert!(
            stackup
                .validate(&board)
                .iter()
                .any(|issue| matches!(issue, StackupIssue::Link { .. }))
        );
    }

    #[test]
    fn elevations_follow_the_stack() {
        let board = board();
        let stackup = Stackup::auto_build(&board);
        let top = layer_elevation(&stackup, 0).unwrap();
        let bottom = layer_elevation(&stackup, 2).unwrap();
        assert_eq!(top.get(), 0);
        assert!(bottom.get() > top.get());
    }
}
