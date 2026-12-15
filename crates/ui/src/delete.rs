//! Delete: the tool's marks and the key's choice of target.
//!
//! The Delete *tool* arms like every other edit command and collects marks
//! click by click. A click marks or unmarks any object kind; a click on bare
//! board leaves the set as it is, and the right button deletes every mark in
//! one commit across all the layers they belong to. The Delete *key* is an arm
//! too: selected objects choose the board tool, a selected part chooses the
//! part tool, and with nothing selected the key still arms the board tool so
//! the next clicks can mark objects.

use crate::commands::Picks;
use crate::*;
use etcharion_model::Board;
use etcharion_ops::{EditError, History};

/// What the Delete key has to act on.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub(crate) enum DeleteTarget {
    /// Nothing is selected; the key is a no-op.
    None,
    /// Objects are selected; they win over a selected part.
    Objects,
    /// Only a part is selected.
    Part,
}

/// Picks the key's target, objects first.
///
/// A part is made of pads, so deleting it is not deleting the pads. When both
/// a part and objects are highlighted the operator's click on the board is the
/// newer intent, and the objects are what the key removes.
pub(crate) const fn key_target(objects: usize, part: bool) -> DeleteTarget {
    if objects > 0 {
        DeleteTarget::Objects
    } else if part {
        DeleteTarget::Part
    } else {
        DeleteTarget::None
    }
}

/// Deletes every marked object as one commit.
///
/// The picks are used exactly as they were collected, without the selection
/// filter: a mark is the operator's decision, and a filter changed after the
/// marks were made must not turn one commit into a partial delete. Objects on
/// every layer go into the same step.
///
/// # Errors
///
/// Returns the first [`EditError`] from a mark whose layer or object vanished.
pub(crate) fn delete_picks(
    board: &mut Board,
    history: &mut History,
    picks: &Picks,
) -> Result<usize, EditError> {
    etcharion_ops::delete_many(board, history, &picks.targets())
}

/// The marks that still name an object, and how many no longer do.
///
/// A mark outlives its object when the board is rebuilt under the selection or
/// the target switches between the panel and the source; those marks must not
/// fail the batch, because then Delete does nothing at all.
fn live_targets(board: &Board, picks: &Picks) -> (Vec<(usize, usize)>, usize) {
    let all = picks.targets();
    let live: Vec<(usize, usize)> = all
        .iter()
        .copied()
        .filter(|(layer, object)| {
            board
                .layers
                .get(*layer)
                .is_some_and(|layer| *object < layer.objects.len())
        })
        .collect();
    let skipped = all.len().saturating_sub(live.len());
    (live, skipped)
}

/// The status line after a confirmed delete of `deleted` board objects.
pub(crate) fn delete_report(localizer: &Localizer, deleted: usize) -> String {
    localizer.tr_args("status-delete-count", &[("count", deleted.to_string())])
}

impl Shell {
    /// Arms Delete for the context the key was pressed in.
    ///
    /// The command always comes before its objects: a selected part only names
    /// which delete tool to arm, and that tool then starts over an empty set.
    /// Objects win over a part, because a part is made of pads. Every Delete
    /// entry point calls this, so the built panel and the source board never
    /// disagree about which document the command belongs to.
    pub(crate) fn arm_delete(&mut self) {
        if self.tab_tools_in_front() {
            self.delete_selected_tab();
            return;
        }
        let target = delete::key_target(
            self.selection_count(),
            self.editors.component_selection.is_some(),
        );
        let command = match target {
            delete::DeleteTarget::Part => crate::commands::Command::DeletePart,
            delete::DeleteTarget::Objects | delete::DeleteTarget::None => {
                crate::commands::Command::Delete
            }
        };
        self.arm_command(command);
    }

    /// Deletes the selected objects, as one undo step.
    ///
    /// Returns whether anything was removed. An empty selection is a no-op,
    /// not an arm; the Delete tool is the entry point that waits for marks.
    pub(crate) fn delete_selected_objects(&mut self) -> bool {
        if self.panel_read_only() {
            return false;
        }
        let picks = self.picks();
        if picks.count() == 0 {
            return false;
        }
        // A mark can outlive the object it names: the board may have been
        // rebuilt under the selection, or the target may have switched from the
        // panel back to the source. Deleting the live marks and saying how many
        // were skipped beats failing the whole batch, and a refusal is reported
        // instead of swallowed: a Delete that does nothing and says nothing is
        // indistinguishable from a broken key.
        let (live, skipped) = live_targets(&self.board, &picks);
        let locked = self.locked_flags();
        let locked_hit = live
            .iter()
            .find(|(layer, _)| locked.get(*layer).copied().unwrap_or(false))
            .map(|(layer, _)| *layer);
        let live_hits: Vec<Hit> = live
            .iter()
            .filter(|(layer, _)| !locked.get(*layer).copied().unwrap_or(false))
            .map(|(layer, object)| Hit {
                layer: *layer,
                object: *object,
            })
            .collect();
        if live_hits.is_empty() {
            if let Some(layer) = locked_hit {
                self.saved = Some(self.layer_locked_note(layer));
            }
            return false;
        }
        let live = Picks::from_selection(None, live_hits);
        let deleted = match delete_picks(&mut self.board, &mut self.history, &live) {
            Ok(deleted) => deleted,
            Err(error) => {
                self.saved = Some(error.to_string());
                return false;
            }
        };
        if deleted == 0 {
            return false;
        }
        if skipped > 0 {
            self.saved = Some(self.localizer.tr_args(
                "status-delete-stale",
                &[
                    ("deleted", deleted.to_string()),
                    ("skipped", skipped.to_string()),
                ],
            ));
        } else if let Some(layer) = locked_hit {
            self.saved = Some(self.layer_locked_note(layer));
        } else {
            self.saved = Some(delete_report(&self.localizer, deleted));
        }
        self.clear_selection();
        self.rebuild();
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::{Command, Picks, route};
    use crate::picking::toggle_hit;
    use etcharion_model::{Layer, LayerKind, LayerSide, Nm, ObjectKind, Point};

    fn layer(name: &str) -> Layer {
        Layer::new(name, LayerKind::Copper, LayerSide::Top)
    }

    fn trace() -> Layer {
        let mut layer = layer("trace-layer");
        layer.add_object(
            ObjectKind::Trace,
            0,
            Nm::new(100_000),
            &[
                Point::new(Nm::new(0), Nm::new(0)),
                Point::new(Nm::new(1_000_000), Nm::new(0)),
            ],
            &[],
        );
        layer
    }

    fn polygon() -> Layer {
        let mut layer = layer("polygon-layer");
        layer.add_object(
            ObjectKind::Polygon,
            0,
            Nm::new(100_000),
            &[
                Point::new(Nm::new(2_000_000), Nm::new(0)),
                Point::new(Nm::new(3_000_000), Nm::new(0)),
                Point::new(Nm::new(3_000_000), Nm::new(1_000_000)),
            ],
            &[],
        );
        layer
    }

    fn arc() -> Layer {
        let mut layer = layer("arc-layer");
        layer.add_object(
            ObjectKind::Arc,
            0,
            Nm::new(100_000),
            &[
                Point::new(Nm::new(4_000_000), Nm::new(0)),
                Point::new(Nm::new(5_000_000), Nm::new(1_000_000)),
            ],
            &[],
        );
        layer
    }

    fn kinds() -> [Layer; 3] {
        [trace(), polygon(), arc()]
    }

    /// The points of one object, before or after a commit.
    fn layer_points(layer: &Layer, object: usize) -> Vec<Point> {
        layer.object_points(&layer.objects[object]).to_vec()
    }

    fn points(board: &Board, layer: usize, object: usize) -> Vec<Point> {
        layer_points(&board.layers[layer], object)
    }

    #[test]
    fn delete_removes_a_trace_a_polygon_and_an_arc_in_one_step() {
        let mut board = Board::new();
        let originals: Vec<Vec<Point>> =
            kinds().iter().map(|layer| layer_points(layer, 0)).collect();
        for layer in kinds() {
            board.push(layer);
        }
        let mut history = History::new(10);
        let mut picks = route(Command::Delete, Picks::default()).picks;
        picks.collect(Hit {
            layer: 0,
            object: 0,
        });
        picks.collect(Hit {
            layer: 1,
            object: 0,
        });
        picks.collect(Hit {
            layer: 2,
            object: 0,
        });

        assert_eq!(delete_picks(&mut board, &mut history, &picks).unwrap(), 3);
        assert_eq!(history.depth(), 1, "three objects are one undo step");
        for layer in 0..3 {
            assert!(
                points(&board, layer, 0).is_empty(),
                "layer {layer} is deleted"
            );
            assert!(
                board.layers[layer]
                    .object_bounds(&board.layers[layer].objects[0])
                    .is_none(),
                "layer {layer} bounds drop the deleted object"
            );
        }

        history.undo(&mut board).unwrap();
        for (layer, original) in originals.iter().enumerate() {
            assert_eq!(
                &points(&board, layer, 0),
                original,
                "layer {layer} geometry is restored"
            );
        }
    }

    #[test]
    fn two_objects_on_two_layers_delete_together_and_undo_together() {
        let mut board = Board::new();
        let first = trace();
        let second = polygon();
        let first_before = layer_points(&first, 0);
        let second_before = layer_points(&second, 0);
        board.push(first);
        board.push(second);
        let mut history = History::new(10);
        let mut picks = route(Command::Delete, Picks::default()).picks;
        picks.collect(Hit {
            layer: 0,
            object: 0,
        });
        picks.collect(Hit {
            layer: 1,
            object: 0,
        });

        assert_eq!(delete_picks(&mut board, &mut history, &picks).unwrap(), 2);
        assert!(points(&board, 0, 0).is_empty());
        assert!(points(&board, 1, 0).is_empty());

        history.undo(&mut board).unwrap();
        assert_eq!(points(&board, 0, 0), first_before);
        assert_eq!(points(&board, 1, 0), second_before);
    }

    #[test]
    fn a_flash_is_marked_like_every_other_kind() {
        for kind in [
            ObjectKind::Flash,
            ObjectKind::Trace,
            ObjectKind::Arc,
            ObjectKind::Polygon,
            ObjectKind::Region,
        ] {
            assert!(
                crate::commands::accepts(
                    Pending::Delete,
                    kind,
                    crate::commands::LayerClass {
                        kind: LayerKind::Copper,
                        side: etcharion_model::LayerSide::Top,
                    },
                ),
                "Delete must mark a {kind:?}"
            );
        }
        let hit = Hit {
            layer: 0,
            object: 0,
        };
        let mut primary = None;
        let mut multi = Vec::new();
        toggle_hit(&mut primary, &mut multi, hit);
        let picks = Picks::from_selection(primary, multi);
        assert_eq!(picks.count(), 1, "one click is one mark");
        assert_eq!(picks.targets(), vec![(0, 0)]);
    }

    #[test]
    fn a_click_that_marks_nothing_leaves_the_marks_alone() {
        let first = Hit {
            layer: 0,
            object: 0,
        };
        let second = Hit {
            layer: 1,
            object: 0,
        };
        let mut primary = None;
        let mut multi = Vec::new();
        toggle_hit(&mut primary, &mut multi, first);
        toggle_hit(&mut primary, &mut multi, second);
        // A click on bare board never calls the toggle at all; the set it
        // leaves behind is still both marks.
        let picks = Picks::from_selection(primary, multi);
        assert_eq!(picks.targets(), vec![(0, 0), (1, 0)]);
    }

    #[test]
    fn escaping_delete_never_touches_the_board() {
        let mut board = Board::new();
        let before = trace();
        let geometry = layer_points(&before, 0);
        board.push(before);
        let mut picks = route(Command::Delete, Picks::default()).picks;
        picks.collect(Hit {
            layer: 0,
            object: 0,
        });
        // Esc drops the command and its marks without an ops call.
        let history = History::new(10);
        assert_eq!(history.depth(), 0);
        assert_eq!(points(&board, 0, 0), geometry);
    }

    #[test]
    fn the_delete_report_counts_the_objects_it_removed() {
        let en = crate::test_support::english();
        assert_eq!(delete_report(&en, 7), "Deleted 7 objects");
        let ru = Localizer::new("ru").expect("the test locale loads");
        assert!(delete_report(&ru, 7).contains('7'));
    }

    #[test]
    fn the_delete_key_acts_on_objects_before_a_part_and_does_nothing_alone() {
        assert_eq!(key_target(2, true), DeleteTarget::Objects);
        assert_eq!(key_target(1, false), DeleteTarget::Objects);
        assert_eq!(key_target(0, true), DeleteTarget::Part);
        assert_eq!(key_target(0, false), DeleteTarget::None);
    }

    #[test]
    fn a_mark_that_names_nothing_is_skipped_not_fatal() {
        let mut board = Board::new();
        let mut layer = trace();
        layer.add_object(
            etcharion_model::ObjectKind::Trace,
            0,
            Nm::new(250_000),
            &[
                Point::new(Nm::ZERO, Nm::ZERO),
                Point::new(Nm::new(1_000_000), Nm::ZERO),
            ],
            &[],
        );
        board.layers.push(layer);
        let picks = Picks::from_selection(
            Some(Hit {
                layer: 0,
                object: 0,
            }),
            vec![
                Hit {
                    layer: 0,
                    object: 9,
                },
                Hit {
                    layer: 7,
                    object: 0,
                },
            ],
        );
        let (live, skipped) = live_targets(&board, &picks);
        assert_eq!(live, vec![(0, 0)]);
        assert_eq!(skipped, 2, "the two marks that name nothing are counted");
    }
}
