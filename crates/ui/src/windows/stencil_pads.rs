//! The pad set the stencil editor works on.
//!
//! The selection decides which pads a pair or a quad means. The footprint
//! around the primary pad only fills the gaps when fewer pads are selected
//! than the show mode needs, so a manual two-pad selection is never widened
//! back to the whole part.

use super::stencil_aperture::similar_aperture_codes;
use super::stencil_paste::{PasteScope, PasteSelect, ShowPads};
use crate::*;
use etcharion_model::{Nm, ObjectKind, Point};

impl Shell {
    /// The primary pad's position.
    pub(super) fn paste_seed(&self) -> Option<Point> {
        let (layer_index, object_index) = self.source_flash()?;
        let layer = self.board.layers.get(layer_index)?;
        layer
            .objects
            .get(object_index)
            .and_then(|object| layer.object_points(object).first().copied())
    }

    /// The collected copper pads on the source layer, primary first.
    fn collected_pads(&self) -> Vec<Point> {
        let Some((layer_index, _)) = self.source_flash() else {
            return Vec::new();
        };
        let layer = &self.board.layers[layer_index];
        let mut pads = self.paste_seed().into_iter().collect::<Vec<_>>();
        for (index, object_index) in &self.ui.stencil_paste.pads {
            if *index != layer_index {
                continue;
            }
            let Some(object) = layer.objects.get(*object_index) else {
                continue;
            };
            if object.kind != ObjectKind::Flash {
                continue;
            }
            if let Some(point) = layer.object_points(object).first().copied()
                && !pads.contains(&point)
            {
                pads.push(point);
            }
        }
        pads
    }

    /// Every pad of the part the primary pad belongs to, with its origin.
    fn footprint_candidates(&self) -> (Vec<Point>, Point) {
        let origin = Point::new(Nm::ZERO, Nm::ZERO);
        let Some((layer_index, _)) = self.paste_source() else {
            return (Vec::new(), origin);
        };
        let layer = &self.board.layers[layer_index];
        let Some(seed) = self.paste_seed() else {
            return (Vec::new(), origin);
        };
        let side = layer.side;
        let Some(component) = self
            .board
            .components
            .iter()
            .filter(|component| component.side == side)
            .min_by_key(|component| {
                (component.position.x.get() - seed.x.get()).abs()
                    + (component.position.y.get() - seed.y.get()).abs()
            })
        else {
            return (vec![seed], seed);
        };
        let (mut min_x, mut max_x) = (i64::MAX, i64::MIN);
        let (mut min_y, mut max_y) = (i64::MAX, i64::MIN);
        for pin in &component.pins {
            min_x = min_x.min(pin.position.x.get());
            max_x = max_x.max(pin.position.x.get());
            min_y = min_y.min(pin.position.y.get());
            max_y = max_y.max(pin.position.y.get());
        }
        if min_x > max_x {
            // A part without pins is a small box around its origin.
            let r = 4_000_000;
            min_x = component.position.x.get() - r;
            max_x = component.position.x.get() + r;
            min_y = component.position.y.get() - r;
            max_y = component.position.y.get() + r;
        }
        let margin = 1_000_000;
        let mut pads = Vec::new();
        for object in &layer.objects {
            if object.kind != ObjectKind::Flash {
                continue;
            }
            let Some(point) = layer.object_points(object).first().copied() else {
                continue;
            };
            if point.x.get() >= min_x - margin
                && point.x.get() <= max_x + margin
                && point.y.get() >= min_y - margin
                && point.y.get() <= max_y + margin
            {
                pads.push(point);
            }
        }
        if pads.is_empty() {
            pads.push(seed);
        }
        (pads, component.position)
    }

    /// The pads a Show Pads mode keeps.
    fn filter_show_pads(&self, pads: Vec<Point>, seed: Point, centre: Point) -> Vec<Point> {
        choose_show_pads(pads, seed, centre, self.ui.stencil_paste.show)
    }

    /// The pads the show mode asks for.
    ///
    /// The current selection wins; the footprint around the primary pad only
    /// fills the gaps when fewer pads are selected than the mode needs.
    fn pads_for_show(&self) -> Vec<Point> {
        let Some(seed) = self.paste_seed() else {
            return Vec::new();
        };
        let wanted = match self.ui.stencil_paste.show {
            ShowPads::Single => 1,
            ShowPads::PairX | ShowPads::PairY => 2,
            ShowPads::Quad => 4,
        };
        let mut candidates = self.collected_pads();
        let mut centre = seed;
        if candidates.len() < wanted {
            let (pads, part) = self.footprint_candidates();
            centre = part;
            for point in pads {
                if !candidates.contains(&point) {
                    candidates.push(point);
                }
            }
        }
        self.filter_show_pads(candidates, seed, centre)
    }

    /// The pads the preview draws.
    pub(super) fn preview_positions(&self) -> Vec<Point> {
        let Some(seed) = self.paste_seed() else {
            return Vec::new();
        };
        if self.ui.stencil_paste.select == PasteSelect::Library {
            vec![seed]
        } else {
            self.pads_for_show()
        }
    }

    /// The positions the opening is written at.
    pub(super) fn paste_positions(&mut self) -> Vec<Point> {
        let Some(seed) = self.paste_seed() else {
            return Vec::new();
        };
        match self.ui.stencil_paste.select {
            PasteSelect::Footprint => self.pads_for_show(),
            PasteSelect::Library => vec![seed],
            PasteSelect::Graphic => {
                if self.ui.stencil_paste.scope == PasteScope::Single {
                    return self.pads_for_show();
                }
                let Some((layer_index, object_index)) = self.source_flash() else {
                    return Vec::new();
                };
                let layer = &self.board.layers[layer_index];
                let code = layer.objects[object_index].aperture;
                let codes = similar_aperture_codes(layer, code);
                layer
                    .objects
                    .iter()
                    .filter(|object| {
                        object.kind == ObjectKind::Flash && codes.contains(&object.aperture)
                    })
                    .filter_map(|object| layer.object_points(object).first().copied())
                    .collect()
            }
        }
    }
}

/// The pads a show mode keeps, sorted by the axis it names.
///
/// Pair X keeps the two pads closest to the same row, Pair Y the two closest
/// to the same column, and Quad the four nearest the part centre.
pub(super) fn choose_show_pads(
    mut pads: Vec<Point>,
    seed: Point,
    centre: Point,
    show: ShowPads,
) -> Vec<Point> {
    match show {
        ShowPads::Single => vec![seed],
        ShowPads::PairX => {
            pads.sort_by_key(|point| ((point.y.get() - seed.y.get()).abs(), point.x.get()));
            pads.truncate(2);
            pads
        }
        ShowPads::PairY => {
            pads.sort_by_key(|point| ((point.x.get() - seed.x.get()).abs(), point.y.get()));
            pads.truncate(2);
            pads
        }
        ShowPads::Quad => {
            pads.sort_by_key(|point| {
                (point.x.get() - centre.x.get()).abs() + (point.y.get() - centre.y.get()).abs()
            });
            pads.truncate(4);
            pads
        }
    }
}

#[cfg(test)]
mod tests {
    use super::choose_show_pads;
    use crate::windows::stencil_paste::ShowPads;
    use etcharion_model::{Nm, Point};

    fn point(x: i64, y: i64) -> Point {
        Point::new(Nm::new(x), Nm::new(y))
    }

    #[test]
    fn a_vertical_pair_keeps_both_selected_pads() {
        let seed = point(0, 0);
        let below = point(0, 2_540_000);
        let pads = choose_show_pads(vec![seed, below], seed, seed, ShowPads::PairY);
        assert_eq!(pads.len(), 2);
        assert!(pads.contains(&below), "the second selected pad is dropped");
    }

    #[test]
    fn a_horizontal_pair_keeps_both_selected_pads() {
        let seed = point(0, 0);
        let right = point(2_540_000, 0);
        let pads = choose_show_pads(vec![seed, right], seed, seed, ShowPads::PairX);
        assert_eq!(pads.len(), 2);
        assert!(pads.contains(&right), "the second selected pad is dropped");
    }

    #[test]
    fn pair_y_prefers_the_same_column_and_pair_x_the_same_row() {
        let seed = point(0, 0);
        let column = point(0, 2_000_000);
        let row = point(2_000_000, 100_000);
        let pads = vec![seed, column, row];
        let vertical = choose_show_pads(pads.clone(), seed, seed, ShowPads::PairY);
        assert!(vertical.contains(&column) && !vertical.contains(&row));
        let horizontal = choose_show_pads(pads, seed, seed, ShowPads::PairX);
        assert!(horizontal.contains(&row) && !horizontal.contains(&column));
    }

    #[test]
    fn single_keeps_only_the_primary() {
        let seed = point(0, 0);
        let pads = choose_show_pads(
            vec![seed, point(0, 2_000_000)],
            seed,
            seed,
            ShowPads::Single,
        );
        assert_eq!(pads, vec![seed]);
    }
}
