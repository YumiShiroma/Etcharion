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

/// A stackup row arranged against the board's copper list.
///
/// `source` is the index of the row in the stored stackup, or `None` when the
/// row was derived because the board has a copper layer the stackup does not
/// mention. `added` marks that derivation for the window.
#[derive(Clone, Debug, PartialEq)]
pub struct StackupRow {
    /// The row itself, with any position-based dielectric name applied.
    pub row: StackupLayer,
    /// Index of the stored row this came from.
    pub source: Option<usize>,
    /// Whether the row was derived rather than stored.
    pub added: bool,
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
    /// Copper rows follow the board's layer list, which is the authoritative
    /// top-to-bottom order. A dielectric row is inserted between every pair,
    /// because a board with copper touching copper is not a stackup.
    #[must_use]
    pub fn auto_build(board: &Board) -> Self {
        Self {
            layers: Stackup::default()
                .arranged(board)
                .into_iter()
                .map(|row| row.row)
                .collect(),
        }
    }

    /// Arranges the stored rows against the board's copper list.
    ///
    /// The board's layer list decides the order: a copper layer the stored
    /// stackup mentions keeps its material, thickness and electrical values,
    /// and one it does not mention gets a default copper row marked `added`.
    /// A dielectric goes between every neighbouring pair. A stored dielectric
    /// before the first copper row or after the last one stays there as a
    /// cover layer; the rest are consumed in stored order. Every dielectric is
    /// named from its position in the arranged stack, not from its stored
    /// index.
    #[must_use]
    pub fn arranged(&self, board: &Board) -> Vec<StackupRow> {
        let copper: Vec<(usize, &str)> = board
            .layers
            .iter()
            .enumerate()
            .filter(|(_, layer)| layer.kind() == LayerKind::Copper)
            .map(|(index, layer)| (index, layer.name.as_str()))
            .collect();

        let mut linked: Vec<Option<usize>> = vec![None; board.layers.len()];
        for (index, row) in self.layers.iter().enumerate() {
            if row.kind == StackupKind::Copper
                && let Some(layer) = row.layer_index
                && layer < linked.len()
                && linked[layer].is_none()
            {
                linked[layer] = Some(index);
            }
        }

        let first_copper = self
            .layers
            .iter()
            .position(|row| row.kind == StackupKind::Copper);
        let last_copper = self
            .layers
            .iter()
            .rposition(|row| row.kind == StackupKind::Copper);
        let top_cover = first_copper.and_then(|first| {
            self.layers[..first]
                .iter()
                .position(|row| row.kind == StackupKind::Dielectric)
        });
        let bottom_cover = last_copper.and_then(|last| {
            self.layers[last + 1..]
                .iter()
                .rposition(|row| row.kind == StackupKind::Dielectric)
                .map(|index| last + 1 + index)
        });
        let mut pool: Vec<usize> = self
            .layers
            .iter()
            .enumerate()
            .filter(|(index, row)| {
                row.kind == StackupKind::Dielectric
                    && Some(*index) != top_cover
                    && Some(*index) != bottom_cover
            })
            .map(|(index, _)| index)
            .collect();

        let last_copper_row = self
            .layers
            .iter()
            .rev()
            .find(|row| row.kind == StackupKind::Copper);
        let last_dielectric_row = self
            .layers
            .iter()
            .rev()
            .find(|row| row.kind == StackupKind::Dielectric);

        let mut rows = Vec::new();
        let mut dielectric = 0usize;
        let mut push_dielectric = |rows: &mut Vec<StackupRow>, source: Option<usize>| {
            dielectric += 1;
            let (mut row, added) = match source {
                Some(index) => (self.layers[index].clone(), false),
                None => match last_dielectric_row {
                    Some(row) => (row.clone(), true),
                    None => (StackupLayer::dielectric("", 200_000, "FR-4"), true),
                },
            };
            row.kind = StackupKind::Dielectric;
            row.layer_index = None;
            row.name = format!("Prepreg {dielectric}");
            rows.push(StackupRow { row, source, added });
        };

        if let Some(index) = top_cover {
            push_dielectric(&mut rows, Some(index));
        }
        for (position, (layer_index, name)) in copper.iter().enumerate() {
            let (row, source, added) = match linked[*layer_index] {
                Some(index) => (self.layers[index].clone(), Some(index), false),
                None => {
                    let mut row = last_copper_row
                        .cloned()
                        .unwrap_or_else(|| StackupLayer::copper(*name, *layer_index, 35_000));
                    row.name = (*name).to_owned();
                    row.kind = StackupKind::Copper;
                    row.layer_index = Some(*layer_index);
                    (row, None, true)
                }
            };
            rows.push(StackupRow { row, source, added });
            if position + 1 < copper.len() {
                let source = if pool.is_empty() {
                    None
                } else {
                    Some(pool.remove(0))
                };
                push_dielectric(&mut rows, source);
            }
        }
        if let Some(index) = bottom_cover {
            push_dielectric(&mut rows, Some(index));
        }
        rows
    }

    /// Total thickness of the arranged stack for a board.
    #[must_use]
    pub fn arranged_total(&self, board: &Board) -> Nm {
        let mut total = 0i64;
        for row in self.arranged(board) {
            total += row.row.thickness_nm.max(0);
        }
        Nm::new(total)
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

    fn four_layer_board() -> Board {
        let mut board = Board::new();
        for (name, side) in [
            ("top", LayerSide::Top),
            ("int1", LayerSide::Inner),
            ("int2", LayerSide::Inner),
            ("bot", LayerSide::Bottom),
        ] {
            board.push(Layer::new(name, LayerKind::Copper, side));
        }
        board
    }

    fn kinds(rows: &[StackupRow]) -> Vec<StackupKind> {
        rows.iter().map(|row| row.row.kind).collect()
    }

    #[test]
    fn arranged_follows_the_board_and_numbers_dielectrics_by_position() {
        let board = four_layer_board();
        let mut stackup = Stackup::default();
        stackup
            .layers
            .push(StackupLayer::dielectric("Core", 100_000, "FR-4"));
        stackup
            .layers
            .push(StackupLayer::dielectric("Core", 150_000, "FR-4"));

        let rows = stackup.arranged(&board);
        assert_eq!(
            kinds(&rows),
            vec![
                StackupKind::Copper,
                StackupKind::Dielectric,
                StackupKind::Copper,
                StackupKind::Dielectric,
                StackupKind::Copper,
                StackupKind::Dielectric,
                StackupKind::Copper,
            ]
        );
        let names: Vec<_> = rows
            .iter()
            .filter(|row| row.row.kind == StackupKind::Dielectric)
            .map(|row| row.row.name.as_str())
            .collect();
        assert_eq!(names, ["Prepreg 1", "Prepreg 2", "Prepreg 3"]);
        assert_eq!(
            rows.iter()
                .filter(|row| row.row.kind == StackupKind::Copper)
                .map(|row| row.row.layer_index)
                .collect::<Vec<_>>(),
            [Some(0), Some(1), Some(2), Some(3)]
        );
    }

    #[test]
    fn a_missing_copper_row_is_added_with_the_last_used_values() {
        let board = four_layer_board();
        let mut stackup = Stackup::default();
        stackup.layers.push(StackupLayer {
            thickness_nm: 70_000,
            material: "2 oz".to_owned(),
            ..StackupLayer::copper("int1", 1, 70_000)
        });

        let rows = stackup.arranged(&board);
        let top = &rows[0];
        assert!(top.added);
        assert_eq!(top.row.thickness_nm, 70_000);
        assert_eq!(top.row.material, "2 oz");
        assert!(!rows[2].added, "int1 keeps its stored row");
    }

    #[test]
    fn an_asymmetric_board_keeps_its_one_cover_dielectric() {
        let mut board = Board::new();
        board.push(Layer::new("top", LayerKind::Copper, LayerSide::Top));
        let mut stackup = Stackup::default();
        stackup
            .layers
            .push(StackupLayer::dielectric("Core", 100_000, "FR-4"));
        stackup.layers.push(StackupLayer::copper("top", 0, 35_000));

        let rows = stackup.arranged(&board);
        assert_eq!(
            kinds(&rows),
            vec![StackupKind::Dielectric, StackupKind::Copper]
        );
        assert_eq!(rows[0].row.name, "Prepreg 1");
    }

    #[test]
    fn arranged_total_is_the_sum_of_its_rows() {
        let board = four_layer_board();
        let mut stackup = Stackup::default();
        stackup
            .layers
            .push(StackupLayer::dielectric("Core", 100_000, "FR-4"));
        let rows = stackup.arranged(&board);
        let sum: i64 = rows.iter().map(|row| row.row.thickness_nm).sum();
        assert_eq!(stackup.arranged_total(&board).get(), sum);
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
