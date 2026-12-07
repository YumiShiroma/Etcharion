//! The cell a panel instance occupies: its outline and what belongs inside.

use etcharion_model::{BBox, Board, Layer};

/// The box a panel cell is cut to: the board outline when it has one.
///
/// A drawing can reach past the board — a legend, a frame or a marker laid on
/// the silkscreen — and measuring the cell by `bounds` added that overhang to
/// every instance and to the panel. The outline is what the router cuts, so it
/// wins; a board with no outline keeps the drawing fallback.
pub(super) fn cell_bounds(source: &Board) -> Option<BBox> {
    source.outline_bounds().or_else(|| source.bounds())
}

/// Whether an object lies wholly inside the cell.
///
/// A trace, arc or region that leaves the board is not part of it, so it is
/// not copied: leaving it whole put a twenty-millimetre silk marker past the
/// panel edge. A flash is placed by its centre; its aperture may legitimately
/// cross the edge, as a castellated pad does, so the centre decides.
pub(super) fn inside_cell(
    layer: &Layer,
    object: &etcharion_model::GraphicObject,
    cell: &BBox,
) -> bool {
    if object.kind == etcharion_model::ObjectKind::Flash {
        return layer
            .object_points(object)
            .first()
            .is_some_and(|point| cell.contains(*point));
    }
    let Some(bounds) = BBox::of_points(layer.object_points(object)) else {
        return false;
    };
    bounds.min().x >= cell.min().x
        && bounds.max().x <= cell.max().x
        && bounds.min().y >= cell.min().y
        && bounds.max().y <= cell.max().y
}
