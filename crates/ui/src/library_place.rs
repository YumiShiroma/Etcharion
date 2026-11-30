//! Placing one library row: choose it, press Place, click the board.
//!
//! The tool follows the tool-first order. Pressing Place only arms it and names
//! the row in the status line; nothing changes until a board click, and that
//! click is one undo step. `Esc` drops the tool without touching the board. The
//! button is never disabled: with no row chosen it says which choice is missing
//! instead of going grey.

use crate::*;
use etcharion_model::{Layer, LibraryItem, LibraryKind};
use etcharion_ops::{Commit, History, LayerEdit};

/// The armed placement: which library item the next board click drops and where.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct LibraryPlace {
    item: Option<String>,
    layer: Option<usize>,
}

impl LibraryPlace {
    /// Arms one row on a layer, or names the choice that is still missing.
    ///
    /// The item id is not looked up here: the board's library answers at the
    /// click, so a row deleted while the tool is armed is refused with a reason
    /// instead of placing something stale.
    pub(crate) fn new(
        item: Option<&str>,
        layer: Option<usize>,
        missing: &'static str,
    ) -> Result<Self, &'static str> {
        let item = item.ok_or(missing)?;
        let layer = layer.ok_or("flash-needs-layer")?;
        Ok(Self {
            item: Some(item.to_owned()),
            layer: Some(layer),
        })
    }

    /// Whether the tool waits for a board click.
    pub(crate) fn armed(&self) -> bool {
        self.item.is_some() && self.layer.is_some()
    }

    /// The library row the tool carries.
    pub(crate) fn item(&self) -> Option<&str> {
        self.item.as_deref()
    }

    /// The layer the click writes to, fixed when the tool was armed.
    pub(crate) fn layer(&self) -> Option<usize> {
        self.layer
    }
}

/// The armed tool's status line: the row, its size, the click and the way out.
pub(crate) fn place_line(localizer: &Localizer, name: &str, summary: &str) -> String {
    let head = format!("{} {name}", localizer.tr("library-place"));
    let click = localizer.tr("library-place-click");
    let cancel = localizer.tr("status-cancel-esc");
    if summary.is_empty() {
        format!("{head} · {click} · {cancel}")
    } else {
        format!("{head} · {summary} · {click} · {cancel}")
    }
}

/// One line describing a row: the shape's size or the footprint's pad count.
fn place_summary(localizer: &Localizer, item: &LibraryItem) -> String {
    match item.kind {
        LibraryKind::Aperture => etcharion_ops::aperture_shape_of(item)
            .map(|shape| crate::windows::shape_summary(localizer, &shape))
            .unwrap_or_default(),
        LibraryKind::Part => {
            let pads = item
                .payload
                .get("pads")
                .and_then(serde_json::Value::as_array)
                .map_or(0, Vec::len);
            localizer.tr_args("library-place-pads", &[("count", pads.to_string())])
        }
        _ => String::new(),
    }
}

/// Places the armed item at `at` as one layer commit.
///
/// `Ok(None)` means the tool was not armed: there is nothing to place, and the
/// first click after pressing Place is the one that writes. An aperture is
/// placed as a flash with a code the layer owns; a footprint is placed as the
/// pads it carries.
pub(crate) fn place_armed(
    board: &mut Board,
    history: &mut History,
    place: &LibraryPlace,
    at: Point,
) -> Result<Option<String>, &'static str> {
    let (Some(id), Some(index)) = (place.item(), place.layer()) else {
        return Ok(None);
    };
    let Some(item) = board.library.get(id).cloned() else {
        return Err("library-place-missing");
    };
    let before = board.layers.get(index).cloned();
    if before.is_none() {
        return Err("flash-needs-layer");
    }
    match item.kind {
        LibraryKind::Aperture => {
            let shape =
                etcharion_ops::aperture_shape_of(&item).ok_or("library-place-unreadable")?;
            place_aperture(&mut board.layers[index], shape, at);
        }
        LibraryKind::Part => {
            etcharion_ops::place_footprint(board, index, id, at)
                .map_err(|_| "library-place-unreadable")?;
        }
        _ => return Err("library-place-kind"),
    }
    let after = board.layers.get(index).cloned();
    history.push(Commit::layers(
        "place library item",
        vec![LayerEdit {
            index,
            before,
            after,
        }],
    ));
    Ok(Some(id.to_owned()))
}

/// Adds the aperture to the layer and places one flash of it at `at`.
fn place_aperture(layer: &mut Layer, shape: etcharion_model::ApertureShape, at: Point) {
    let code = layer.alloc_aperture(shape);
    layer.add_object(ObjectKind::Flash, code, Nm::ZERO, &[at], &[]);
}

impl Shell {
    /// The library row the ribbon's Place should carry.
    ///
    /// The aperture manager keeps its own row pick, so an armed manager row is
    /// used first; otherwise the row the Parts window or the inspector shows
    /// is the one the button names.
    pub(crate) fn library_choice(&self) -> Option<String> {
        if self.editors.aperture_state.manager_open
            && let Some(id) = &self.editors.aperture_state.manager.selection
        {
            return Some(id.clone());
        }
        self.editors.library_selection.clone()
    }

    /// Arms placing one library row; the next board click drops it.
    ///
    /// `missing` names the choice a window waits for, so a button pressed with
    /// no row says what to pick instead of refusing silently.
    pub(crate) fn arm_library_place(&mut self, choice: Option<String>, missing: &'static str) {
        if self.panel_read_only() {
            return;
        }
        let layer = self.target_layer();
        let place = match LibraryPlace::new(choice.as_deref(), layer, missing) {
            Ok(place) => place,
            Err(key) => {
                self.saved = Some(self.localizer.tr(key));
                return;
            }
        };
        if self
            .board
            .library
            .get(place.item().unwrap_or_default())
            .is_none()
        {
            self.saved = Some(self.localizer.tr("library-place-missing"));
            return;
        }
        // One tool at a time: a draw gesture or a command must not keep the
        // clicks the placement now describes.
        self.leave_trace();
        self.leave_polygon();
        self.leave_round();
        self.leave_flash_place();
        if self.text_armed() {
            self.leave_text_tool();
        }
        self.leave_trim_object();
        self.origins_ui.pending = None;
        self.pending = None;
        self.cancel_move();
        self.tool_mode = ToolMode::Select;
        self.clear_selection();
        self.ui.library_place = place;
        self.saved = Some(self.library_place_status().unwrap_or_default());
        self.refresh_overlay();
    }

    /// Leaves the tool without touching the board.
    pub(crate) fn leave_library_place(&mut self) {
        if !self.ui.library_place.armed() {
            return;
        }
        self.ui.library_place = LibraryPlace::default();
        self.refresh_overlay();
    }

    /// Places the armed row at a world point; `confirm` also drops the tool.
    pub(crate) fn place_library_at(&mut self, world: [f32; 2], confirm: bool) {
        if self.panel_read_only() {
            return;
        }
        let at = Point::new(
            Nm::new((world[0] * 1_000_000.0) as i64),
            Nm::new((world[1] * 1_000_000.0) as i64),
        );
        match place_armed(
            &mut self.board,
            &mut self.history,
            &self.ui.library_place,
            at,
        ) {
            Ok(Some(id)) => {
                let name = self
                    .board
                    .library
                    .get(&id)
                    .map_or_else(String::new, |item| item.name.clone());
                self.rebuild();
                self.saved = Some(format!(
                    "{} {name}",
                    self.localizer.tr("library-place-done")
                ));
                if confirm {
                    self.leave_library_place();
                }
            }
            Ok(None) => {}
            Err(key) => self.saved = Some(self.localizer.tr(key)),
        }
    }

    /// The armed tool's line for the status panel.
    pub(crate) fn library_place_status(&self) -> Option<String> {
        let id = self.ui.library_place.item()?;
        let item = self.board.library.get(id)?;
        Some(place_line(
            &self.localizer,
            &item.name,
            &place_summary(&self.localizer, item),
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use etcharion_model::{ApertureShape, LayerKind, LayerSide};

    fn board_with_library() -> Board {
        let mut board = Board::new();
        board.push(Layer::new("F.Cu", LayerKind::Copper, LayerSide::Top));
        board
    }

    #[test]
    fn a_button_without_a_chosen_row_names_the_missing_choice() {
        let error = LibraryPlace::new(None, Some(0), "library-place-needs-item")
            .expect_err("no row cannot arm");
        assert_eq!(error, "library-place-needs-item");
        let error = LibraryPlace::new(None, Some(0), "parts-place-needs-item")
            .expect_err("no footprint cannot arm");
        assert_eq!(error, "parts-place-needs-item");
        let error = LibraryPlace::new(Some("part/x"), None, "library-place-needs-item")
            .expect_err("no layer cannot arm");
        assert_eq!(error, "flash-needs-layer");
        let en = Localizer::new("en").expect("the test locale loads");
        assert_eq!(
            en.tr("library-place-needs-item"),
            "Choose a library row first"
        );
        assert!(en.tr("parts-place-needs-item").contains("footprint"));
    }

    #[test]
    fn the_armed_line_names_the_row_its_size_the_click_and_the_way_out() {
        let en = Localizer::new("en").expect("the test locale loads");
        assert_eq!(
            place_line(&en, "D14", "circle Ø 0.250 mm"),
            "Place D14 · circle Ø 0.250 mm · click the board · Esc cancels"
        );
        assert_eq!(
            place_line(&en, "0603", ""),
            "Place 0603 · click the board · Esc cancels"
        );
    }

    #[test]
    fn placing_needs_the_arm_and_then_a_click_as_one_undo_step() {
        let mut board = board_with_library();
        let id = etcharion_ops::add_footprint(
            &mut board.library,
            "0603",
            &[
                etcharion_ops::FootprintPad {
                    x_nm: -500_000,
                    y_nm: 0,
                    diameter_nm: 600_000,
                },
                etcharion_ops::FootprintPad {
                    x_nm: 500_000,
                    y_nm: 0,
                    diameter_nm: 600_000,
                },
            ],
        );
        let mut history = History::new(8);
        let unarmed = LibraryPlace::default();
        assert_eq!(
            place_armed(&mut board, &mut history, &unarmed, Point::ORIGIN),
            Ok(None)
        );
        assert!(board.layers[0].objects.is_empty(), "the arm writes nothing");
        assert_eq!(history.depth(), 0);

        let armed = LibraryPlace::new(Some(&id), Some(0), "parts-place-needs-item")
            .expect("a row and a layer arm");
        let at = Point::new(Nm::new(2_000_000), Nm::new(3_000_000));
        assert_eq!(
            place_armed(&mut board, &mut history, &armed, at),
            Ok(Some(id))
        );
        assert_eq!(
            board.layers[0].objects.len(),
            2,
            "the click places the pads"
        );
        assert_eq!(history.depth(), 1, "one placement is one step");
        history.undo(&mut board);
        assert!(
            board.layers[0].objects.is_empty(),
            "one undo removes the whole placement"
        );
    }

    #[test]
    fn an_aperture_is_placed_as_a_flash_of_its_own_code() {
        let mut board = board_with_library();
        let id = etcharion_ops::add_aperture(
            &mut board.library,
            "D14",
            &ApertureShape::Circle {
                diameter: Nm::new(250_000),
            },
        );
        let mut history = History::new(8);
        let armed =
            LibraryPlace::new(Some(&id), Some(0), "library-place-needs-item").expect("armed");
        assert_eq!(
            place_armed(
                &mut board,
                &mut history,
                &armed,
                Point::new(Nm::new(1_000_000), Nm::ZERO)
            ),
            Ok(Some(id))
        );
        let object = board.layers[0].objects[0];
        assert_eq!(object.kind, ObjectKind::Flash);
        assert!(board.layers[0].apertures.contains_key(&object.aperture));
        assert_eq!(history.depth(), 1);
    }

    #[test]
    fn esc_leaves_the_tool_and_places_nothing() {
        let mut board = board_with_library();
        let id = etcharion_ops::add_footprint(&mut board.library, "0603", &[]);
        let mut history = History::new(8);
        let mut armed =
            LibraryPlace::new(Some(&id), Some(0), "parts-place-needs-item").expect("armed");
        assert!(armed.armed());
        // Esc drops the arm before the next click: the click finds no tool.
        armed = LibraryPlace::default();
        assert!(!armed.armed());
        assert_eq!(
            place_armed(&mut board, &mut history, &armed, Point::ORIGIN),
            Ok(None)
        );
        assert!(board.layers[0].objects.is_empty());
        assert_eq!(history.depth(), 0);
    }
}
