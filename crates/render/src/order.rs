//! Reordering the layer stack without rebuilding geometry.
//!
//! A layer's vertex ranges already name their slices of the scene buffers, so
//! moving a layer in the stack only reorders the ranges. The triangles, pads
//! and traces stay where they were uploaded; the draw sequence, the pick index
//! layer numbers and the buffer ranges all follow the same permutation.

use crate::scene::{LayerRange, Scene};

/// Whether `order` is a permutation of `0..len`: every layer once.
pub(crate) fn valid_layer_order(order: &[usize], len: usize) -> bool {
    if order.len() != len {
        return false;
    }
    let mut seen = vec![false; len];
    for &index in order {
        if index >= len || std::mem::replace(&mut seen[index], true) {
            return false;
        }
    }
    true
}

/// Reorders layer ranges in place and remaps the drill gates inside each one.
///
/// `order[new_index] = old_index`. A gate names the drill layer that decides
/// whether a cut pad is drawn, so it follows that layer to its new index.
pub(crate) fn reorder_ranges(layers: &mut Vec<LayerRange>, order: &[usize]) -> bool {
    if !valid_layer_order(order, layers.len()) {
        return false;
    }
    let count = layers.len();
    let mut old_to_new = vec![0usize; count];
    for (new_index, &old_index) in order.iter().enumerate() {
        old_to_new[old_index] = new_index;
    }
    let old = std::mem::take(layers);
    *layers = order
        .iter()
        .map(|&index| {
            let mut range = old[index].clone();
            for gated in &mut range.gated {
                gated.gate = old_to_new[gated.gate];
            }
            for gated in &mut range.gated_shapes {
                gated.gate = old_to_new[gated.gate];
            }
            range
        })
        .collect();
    true
}

impl Scene {
    /// Puts the layer ranges in a new draw order without touching geometry.
    ///
    /// `order[new_index] = old_index`. Returns false unless it is a
    /// permutation of every layer; on success the ranges move, the buffers
    /// and every `LayerRange` slice stay exactly where they are.
    pub fn reorder_layers(&mut self, order: &[usize]) -> bool {
        reorder_ranges(&mut self.layers, order)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scene::{GatedRange, GatedShapeRange};

    fn gate(layer: usize) -> LayerRange {
        LayerRange {
            gated: vec![GatedRange {
                gate: layer,
                cut: 0..1,
                fallback: 1..2,
            }],
            gated_shapes: vec![GatedShapeRange {
                gate: layer,
                cut: 2..3,
                fallback: 3..4,
            }],
            ..LayerRange::default()
        }
    }

    #[test]
    fn moving_a_layer_remaps_its_drill_gates() {
        // Layers hold gates on layer 1; move layer 1 to the top.
        let mut layers = vec![gate(1), gate(1), gate(1)];
        assert!(reorder_ranges(&mut layers, &[1, 0, 2]));
        // Every gate now names the moved layer's new position, 0.
        assert!(layers.iter().all(|layer| layer.gated[0].gate == 0));
        assert!(layers.iter().all(|layer| layer.gated_shapes[0].gate == 0));
    }

    #[test]
    fn a_bad_order_leaves_the_layers_alone() {
        let mut layers = vec![gate(0), gate(1)];
        assert!(!reorder_ranges(&mut layers, &[0, 0]));
        assert!(!reorder_ranges(&mut layers, &[0]));
        assert_eq!(layers[0].gated[0].gate, 0);
        assert_eq!(layers[1].gated[0].gate, 1);
    }
}
