//! Through vias: a drill hit and a pad on every copper layer.

use super::*;
use etcharion_model::{Aperture, ApertureShape, DrillKind, DrillTool, HoleKind, Plating};

/// Places a through via at `at` as one undo step.
///
/// The via is a circle pad on every copper layer and a flash on the first drill
/// layer, with a `Via` tool entry. The apertures an undo leaves behind are
/// unused and harmless; the same rule already applies to Draw to flash.
///
/// # Errors
///
/// Returns [`EditError::InvalidVia`] when the board has no copper or drill
/// layer, or a diameter is not positive.
pub fn place_via(
    board: &mut Board,
    history: &mut History,
    at: Point,
    pad: Nm,
    drill: Nm,
    layers: &[usize],
) -> Result<usize, EditError> {
    if pad.get() <= 0 || drill.get() <= 0 || pad.get() <= drill.get() {
        return Err(EditError::InvalidVia);
    }
    let mut copper = layers.to_vec();
    copper.sort_unstable();
    copper.dedup();
    if copper.is_empty()
        || copper.iter().any(|index| {
            board
                .layers
                .get(*index)
                .is_none_or(|layer| layer.kind() != LayerKind::Copper)
        })
    {
        return Err(EditError::InvalidVia);
    }
    let Some(drill_layer) = board
        .layers
        .iter()
        .position(|layer| layer.kind() == LayerKind::Drill)
    else {
        return Err(EditError::InvalidVia);
    };
    let mut base_len = Vec::new();
    let mut added = Vec::new();
    for layer_index in copper {
        let code = ensure_circle(&mut board.layers[layer_index], pad);
        let base = board.layers[layer_index].objects.len();
        let object =
            board.layers[layer_index].add_object(ObjectKind::Flash, code, Nm::ZERO, &[at], &[]);
        base_len.push((layer_index, base));
        added.push(Added {
            layer: layer_index,
            object,
            points: vec![at],
            holes: Vec::new(),
        });
    }
    let code = ensure_circle(&mut board.layers[drill_layer], drill);
    board.layers[drill_layer].drill_tools.insert(
        code,
        DrillTool {
            plating: Plating::Plated,
            kind: DrillKind::Drill,
            hole: HoleKind::Via,
        },
    );
    let base = board.layers[drill_layer].objects.len();
    let object =
        board.layers[drill_layer].add_object(ObjectKind::Flash, code, Nm::ZERO, &[at], &[]);
    base_len.push((drill_layer, base));
    added.push(Added {
        layer: drill_layer,
        object,
        points: vec![at],
        holes: Vec::new(),
    });

    history.push(Commit {
        label: "add via".to_owned(),
        base_len,
        added,
        ..Commit::default()
    });
    Ok(1)
}

/// Reuses a circle of the same diameter or adds the next free D-code.
fn ensure_circle(layer: &mut Layer, diameter: Nm) -> u32 {
    if let Some(aperture) = layer.apertures.values().find(|aperture| {
        matches!(
            aperture.shape,
            ApertureShape::Circle { diameter: value } if value == diameter
        )
    }) {
        return aperture.code;
    }
    let code = layer
        .apertures
        .keys()
        .next_back()
        .copied()
        .unwrap_or(0)
        .saturating_add(1);
    layer.apertures.insert(
        code,
        Aperture {
            code,
            shape: ApertureShape::Circle { diameter },
        },
    );
    code
}

#[cfg(test)]
mod tests {
    use super::*;
    use etcharion_model::LayerSide;

    fn board() -> Board {
        let mut board = Board::new();
        for (name, kind, side) in [
            ("F.Cu", LayerKind::Copper, LayerSide::Top),
            ("B.Cu", LayerKind::Copper, LayerSide::Bottom),
            ("drill", LayerKind::Drill, LayerSide::None),
        ] {
            board.push(Layer::new(name, kind, side));
        }
        board
    }

    #[test]
    fn a_via_adds_pads_and_a_drill_and_undoes() {
        let mut board = board();
        let mut history = History::new(4);
        let at = Point::new(Nm::new(1_000_000), Nm::new(2_000_000));

        place_via(
            &mut board,
            &mut history,
            at,
            Nm::new(600_000),
            Nm::new(300_000),
            &[0, 1],
        )
        .expect("via");

        assert_eq!(board.layers[0].objects.len(), 1);
        assert_eq!(board.layers[1].objects.len(), 1);
        assert_eq!(board.layers[2].objects.len(), 1);
        let tool = board.layers[2]
            .drill_tools
            .values()
            .next()
            .copied()
            .expect("drill tool");
        assert_eq!(tool.plating, Plating::Plated);
        assert_eq!(tool.hole, HoleKind::Via);

        history.undo(&mut board).expect("undo");
        assert!(board.layers.iter().all(|layer| layer.objects.is_empty()));
        history.redo(&mut board).expect("redo");
        assert_eq!(board.layers[0].objects.len(), 1);
        assert_eq!(board.layers[2].objects.len(), 1);
    }

    #[test]
    fn a_via_can_span_a_subset_of_copper_layers() {
        let mut board = board();
        let mut history = History::new(2);
        place_via(
            &mut board,
            &mut history,
            Point::new(Nm::ZERO, Nm::ZERO),
            Nm::new(600_000),
            Nm::new(300_000),
            &[0],
        )
        .expect("via");
        assert_eq!(board.layers[0].objects.len(), 1);
        assert!(board.layers[1].objects.is_empty());
        assert_eq!(board.layers[2].objects.len(), 1);
    }

    #[test]
    fn a_via_needs_a_drill_layer_and_positive_sizes() {
        let mut board = board();
        board
            .layers
            .retain(|layer| layer.kind() != LayerKind::Drill);
        let mut history = History::new(2);
        assert!(matches!(
            place_via(
                &mut board,
                &mut history,
                Point::new(Nm::ZERO, Nm::ZERO),
                Nm::new(600_000),
                Nm::new(300_000),
                &[0, 1]
            ),
            Err(EditError::InvalidVia)
        ));
    }
}
