//! The Parts table: components, their cells and the one-component edits.
//!
//! The table is virtualized and its cells are editable, so the row band, the
//! fixed cell boxes and the edit buffer are one subject; the dock that hosts it
//! lives in [`super::tables`].
//!
//! An edit of a designator, a name or an angle touches `board.components` and
//! nothing else. Those writes go through [`SharedBoard::edit_component`], so the
//! board revision — the key of every per-layer cache — does not move and the
//! frame after a commit extracts no connectivity.

use crate::shared::SharedBoard;
use crate::*;

use super::table_rows::{
    band, banded_edit, cell, header_height, row, row_band, row_height, text_edit, tighten,
};

/// The Parts table's columns: caption key and the width the column keeps.
const PART_COLUMNS: [(&str, f32); 6] = [
    ("panel-reference", 64.0),
    ("panel-coord-x", 62.0),
    ("panel-coord-y", 62.0),
    ("panel-angle", 44.0),
    ("panel-side", 44.0),
    ("panel-name", 100.0),
];

/// The Parts search, remembered per board and needle.
///
/// `part_matches` used to format `"{reference} {value} {footprint}"`, lowercase
/// it and test `contains` for every component on every frame the search box was
/// not empty: 4.503 ms on a synthetic 10 000-part board in debug. The lowercased
/// spelling is a property of the board and the list of matching rows is a
/// property of the board and the needle, so both are kept. The key carries the
/// board identity, revision and component epoch — the same key the part overlay
/// uses, so a component-only edit and an undo that moves the revision both
/// rebuild it — and the lowercased needle. A frame with the same board and the
/// same search reuses the rows; the spellings are still built when the board
/// moves even if the needle is empty.
/// The column and direction the table is ordered by; `None` is board order.
pub(crate) type PartOrder = Option<(usize, bool)>;

/// The search, the order and the rows the last [`PartSearch::rows`] produced.
type PartRows = (String, PartOrder, Arc<Vec<usize>>);

#[derive(Default)]
pub(crate) struct PartSearch {
    /// Board identity, revision and component epoch the spellings describe.
    board_key: Option<(usize, u64, u64)>,
    /// One lowercased `reference value footprint` per component, in board order.
    spellings: Vec<String>,
    /// The needle, the chosen order and the rows they produced.
    matched: Option<PartRows>,
    /// The column the operator chose and whether it runs down.
    ///
    /// `None` is the order the board arrived in; a double click on a caption
    /// walks default, up, down and back.
    pub(crate) sort: PartOrder,
    /// Components the last [`rows`](Self::rows) formatted.
    pub(crate) built: usize,
}

impl PartSearch {
    /// The rows under `needle`, rebuilt only when the board or the search moves.
    ///
    /// An empty needle matches every row, as it always did.
    pub(crate) fn rows(&mut self, board: &SharedBoard, needle: &str) -> Arc<Vec<usize>> {
        self.built = 0;
        let key = (board.identity(), board.revision(), board.components_epoch());
        if self.board_key != Some(key) {
            self.spellings.clear();
            self.spellings.extend(board.components.iter().map(spelling));
            self.built = self.spellings.len();
            self.board_key = Some(key);
            self.matched = None;
        }
        if let Some((cached, sort, rows)) = &self.matched
            && cached == needle
            && *sort == self.sort
        {
            return Arc::clone(rows);
        }
        let mut rows = (0..self.spellings.len())
            .filter(|index| needle.is_empty() || self.spellings[*index].contains(needle))
            .collect::<Vec<usize>>();
        if let Some((column, descending)) = self.sort {
            rows.sort_by(|&left, &right| compare_parts(board, left, right, column, descending));
        }
        let rows = Arc::new(rows);
        self.matched = Some((needle.to_owned(), self.sort, Arc::clone(&rows)));
        rows
    }
}

/// The text one component is searched by: its three visible names, lowercased.
fn spelling(component: &etcharion_model::Component) -> String {
    format!(
        "{} {} {}",
        component.reference, component.value, component.footprint
    )
    .to_lowercase()
}

/// The next state of a caption's sort: default, up, down, default.
fn next_sort(current: PartOrder, column: usize) -> PartOrder {
    match current {
        Some((chosen, false)) if chosen == column => Some((column, true)),
        Some((chosen, true)) if chosen == column => None,
        _ => Some((column, false)),
    }
}

/// Orders two components by one of the table's columns.
///
/// The reference and the name compare naturally, so `C2` comes before `C10`
/// and `1k` before `10k`; the positions and the angle compare as numbers. A
/// tie keeps the board order, because the sort is stable and the caller only
/// asks for the primary key.
fn compare_parts(
    board: &SharedBoard,
    left: usize,
    right: usize,
    column: usize,
    descending: bool,
) -> std::cmp::Ordering {
    let (left, right) = (&board.components[left], &board.components[right]);
    let order = match column {
        0 => natural_cmp(&left.reference, &right.reference),
        1 => left.centroid().x.get().cmp(&right.centroid().x.get()),
        2 => left.centroid().y.get().cmp(&right.centroid().y.get()),
        3 => left.rotation.get().total_cmp(&right.rotation.get()),
        4 => side_rank(left.side).cmp(&side_rank(right.side)),
        5 => natural_cmp(&left.value, &right.value),
        _ => std::cmp::Ordering::Equal,
    };
    if descending { order.reverse() } else { order }
}

/// The order the side column shows: Bottom, Inner, None, Top.
fn side_rank(side: etcharion_model::LayerSide) -> u8 {
    match side {
        etcharion_model::LayerSide::Bottom => 0,
        etcharion_model::LayerSide::Inner => 1,
        etcharion_model::LayerSide::None => 2,
        etcharion_model::LayerSide::Top => 3,
    }
}

/// Compares two strings with their digit runs as numbers.
fn natural_cmp(left: &str, right: &str) -> std::cmp::Ordering {
    use std::cmp::Ordering;
    use std::iter::Peekable;
    use std::str::Chars;

    fn number(chars: &mut Peekable<Chars<'_>>) -> u128 {
        let mut value = 0_u128;
        while let Some(character) = chars.peek().copied() {
            if !character.is_ascii_digit() {
                break;
            }
            value = value
                .saturating_mul(10)
                .saturating_add(u128::from(character as u8 - b'0'));
            chars.next();
        }
        value
    }

    let mut left = left.chars().peekable();
    let mut right = right.chars().peekable();
    loop {
        match (left.peek().copied(), right.peek().copied()) {
            (None, None) => return Ordering::Equal,
            (None, Some(_)) => return Ordering::Less,
            (Some(_), None) => return Ordering::Greater,
            (Some(a), Some(b)) if a.is_ascii_digit() && b.is_ascii_digit() => {
                match number(&mut left).cmp(&number(&mut right)) {
                    Ordering::Equal => {}
                    other => return other,
                }
            }
            (Some(_), Some(_)) => {
                let a = left.next().unwrap_or_default().to_ascii_lowercase();
                let b = right.next().unwrap_or_default().to_ascii_lowercase();
                match a.cmp(&b) {
                    Ordering::Equal => {}
                    other => return other,
                }
            }
        }
    }
}

impl Shell {
    /// Components: reference, position, angle and an editable name.
    ///
    /// A cell being edited keeps its buffer in egui's temporary data: egui's
    /// TextEdit stores only the cursor, so a per-frame copy would swallow every
    /// keystroke. The buffer is seeded when the cell gains focus and committed
    /// when it loses it.
    pub(crate) fn table_parts(&mut self, ui: &mut egui::Ui, needle: &str) {
        if self.board.components.is_empty() {
            ui.weak(self.localizer.tr("panel-no-components"));
            return;
        }
        let rows = self.part_search.rows(&self.board, needle);
        if rows.is_empty() {
            ui.weak(self.localizer.tr("panel-no-match"));
            return;
        }
        tighten(ui);
        self.parts_header(ui);
        let (range, leading, trailing) = band(ui, rows.len());
        ui.add_space(leading);
        for &index in &rows[range] {
            // One id per record: the rows above may be skipped, and a cell that
            // is being typed in must keep its editor when the band moves.
            ui.push_id(("part", index), |ui| self.part_row(ui, index));
        }
        ui.add_space(trailing);
    }

    /// The Parts table's caption row.
    fn parts_header(&mut self, ui: &mut egui::Ui) {
        let tertiary = self.theme.text_tertiary();
        let header = header_height(ui);
        row(ui, header, |ui| {
            let sort = self.part_search.sort;
            for (column, (key, width)) in PART_COLUMNS.into_iter().enumerate() {
                let marker = match sort {
                    Some((chosen, false)) if chosen == column => " ↑",
                    Some((chosen, true)) if chosen == column => " ↓",
                    _ => "",
                };
                let mut cell = cell(ui, width, header);
                let response = cell.add(
                    egui::Label::new(
                        egui::RichText::new(format!(
                            "{}{marker}",
                            self.localizer.tr(key).to_uppercase()
                        ))
                        .size(10.5)
                        .color(tertiary),
                    )
                    .sense(egui::Sense::click())
                    .truncate(),
                );
                if response.double_clicked() {
                    self.part_search.sort = next_sort(sort, column);
                }
            }
        });
    }

    /// One row: the designator, the position, the angle, the side and the name.
    fn part_row(&mut self, ui: &mut egui::Ui, index: usize) {
        let component = &self.board.components[index];
        let reference = component.reference.clone();
        let value = component.value.clone();
        let scale = crate::unit_scale(self.units_mil);
        let origin = crate::origins_ui::datum(self.mode, self.board.origins);
        let origin = [origin.x.to_mm() as f32, origin.y.to_mm() as f32];
        // The table, the centroid report and the CSV save one coordinate: the
        // middle of the pads, measured from the space origin.
        let centroid = component.centroid();
        let [x, y] = crate::oriented::relative(
            [centroid.x.to_mm() as f32, centroid.y.to_mm() as f32],
            origin,
        );
        let x = f64::from(x) * scale;
        let y = f64::from(y) * scale;
        let angle = component.rotation.get();
        // The side is what tells a bottom part from a top one in a table sorted
        // by designator, and the ODB++ reader used to lose it.
        let side = crate::object_info::side_name(&self.localizer, component.side);
        let hint = self.localizer.tr("panel-name");
        let height = row_height(ui);

        // The row is a click target before its cells are built, so a right-click
        // anywhere on it opens the menu while the cells added after it keep
        // their own clicks.
        let (rect, response) = ui.allocate_exact_size(
            egui::vec2(ui.available_width(), height),
            egui::Sense::click(),
        );
        // A selected row is marked across its whole box: the row is what the
        // click picked, and the same selection comes from the board, so the band
        // is where the table shows which row that is.
        let selected = self.editors.component_selection == Some(index)
            || self.editors.part_picks.contains(&index);
        if selected {
            row_band(ui, rect, self.theme);
        }
        if response.clicked() {
            if self.pending == Some(Pending::DeletePart) {
                // The command collects parts; the click neither focuses the
                // part nor moves the camera, and a second one takes it back.
                self.toggle_part_pick(index);
            } else {
                self.editors.component_selection = Some(index);
                self.focus_part(index);
                self.refresh_overlay();
            }
        }
        ui.scope_builder(
            egui::UiBuilder::new()
                .max_rect(rect)
                .layout(egui::Layout::left_to_right(egui::Align::Center)),
            |ui| {
                self.part_cell_reference(ui, index, &reference);
                for value in [x, y] {
                    let mut cell = cell(ui, 62.0, height);
                    cell.add(
                        egui::Label::new(
                            egui::RichText::new(format!("{value:.3}"))
                                .size(10.5)
                                .monospace(),
                        )
                        .truncate(),
                    );
                }
                self.part_cell_angle(ui, index, angle);
                let mut cell = cell(ui, 44.0, height);
                cell.add(egui::Label::new(egui::RichText::new(side).size(10.5)).truncate());
                self.part_cell_name(ui, index, &value, &hint);
            },
        );
        response.context_menu(|ui| {
            if ui.button(self.localizer.tr("part-delete")).clicked() {
                // The menu chooses the command, not the target: it arms the
                // part tool over an empty set, and the parts to remove are the
                // ones clicked after it.
                self.editors.component_selection = Some(index);
                self.arm_command(Command::DeletePart);
                ui.close();
            }
        });
    }

    /// The editable designator; focusing it selects the part.
    fn part_cell_reference(&mut self, ui: &mut egui::Ui, index: usize, current: &str) {
        let mut cell = cell(ui, 64.0, row_height(ui));
        let mut edit = Self::part_edit(&cell);
        let active = edit
            .as_ref()
            .is_some_and(|edit| edit.index == index && edit.field == PartField::Reference);
        let mut text = if active {
            edit.as_ref()
                .map_or_else(String::new, |edit| edit.text.clone())
        } else {
            current.to_owned()
        };
        let field = if self.editors.component_selection == Some(index) {
            banded_edit(&cell, 64.0, &mut text)
        } else {
            text_edit(&cell, 64.0, &mut text)
        }
        .font(egui::TextStyle::Monospace);
        let response = cell.add(field);
        if response.gained_focus() && !active {
            edit = Some(PartEdit::new(
                index,
                PartField::Reference,
                current,
                0.0,
                &self.board.components,
            ));
            self.editors.component_selection = Some(index);
            self.focus_part(index);
            self.refresh_overlay();
        }
        if active {
            if let Some(edit) = edit.as_mut() {
                edit.text = text;
            }
            if response.lost_focus()
                && let Some(edit) = edit.take()
            {
                self.commit_part_reference(edit);
            }
        }
        Self::store_part_edit(&mut cell, &edit);
    }

    /// The editable angle in degrees.
    fn part_cell_angle(&mut self, ui: &mut egui::Ui, index: usize, current: f64) {
        let mut cell = cell(ui, 44.0, row_height(ui));
        let mut edit = Self::part_edit(&cell);
        let active = edit
            .as_ref()
            .is_some_and(|edit| edit.index == index && edit.field == PartField::Angle);
        let mut degrees = if active {
            edit.as_ref().map_or(current, |edit| edit.angle)
        } else {
            current
        };
        let response = cell.add(
            egui::DragValue::new(&mut degrees)
                .speed(1.0)
                .range(-360.0..=360.0)
                .max_decimals(1)
                .suffix("°"),
        );
        if response.gained_focus() && !active {
            edit = Some(PartEdit::new(
                index,
                PartField::Angle,
                "",
                current,
                &self.board.components,
            ));
        }
        if active {
            if let Some(edit) = edit.as_mut() {
                edit.angle = degrees;
            }
            if (response.drag_stopped() || response.lost_focus())
                && let Some(edit) = edit.take()
            {
                self.commit_part_angle(edit);
            }
        }
        Self::store_part_edit(&mut cell, &edit);
    }

    /// The editable name; empty after a quick part.
    fn part_cell_name(&mut self, ui: &mut egui::Ui, index: usize, current: &str, hint: &str) {
        let mut cell = cell(ui, 100.0, row_height(ui));
        let mut edit = Self::part_edit(&cell);
        let active = edit
            .as_ref()
            .is_some_and(|edit| edit.index == index && edit.field == PartField::Name);
        let mut text = if active {
            edit.as_ref()
                .map_or_else(String::new, |edit| edit.text.clone())
        } else {
            current.to_owned()
        };
        let field = if self.editors.component_selection == Some(index) {
            banded_edit(&cell, 100.0, &mut text)
        } else {
            text_edit(&cell, 100.0, &mut text)
        }
        .hint_text(hint);
        let response = cell.add(field);
        if response.gained_focus() && !active {
            edit = Some(PartEdit::new(
                index,
                PartField::Name,
                current,
                0.0,
                &self.board.components,
            ));
        }
        if active {
            if let Some(edit) = edit.as_mut() {
                edit.text = text;
            }
            if response.lost_focus()
                && let Some(edit) = edit.take()
            {
                self.commit_part_name(edit);
            }
        }
        Self::store_part_edit(&mut cell, &edit);
    }

    /// Writes a designator, refusing an empty or taken one.
    ///
    /// The write goes through [`SharedBoard::edit_component`], so no layer
    /// object moves and the revision — the key of the scene, the pick index,
    /// the aperture rows and the net answers — stays where it was. Writing
    /// through `DerefMut` used to bump it, and the frame after the commit
    /// re-extracted the connectivity: seconds on a real job, for a designator.
    fn commit_part_reference(&mut self, edit: PartEdit) {
        let text = edit.text.trim().to_owned();
        if !windows::reference_available(&self.board.components, edit.index, &text) {
            self.saved = Some(self.localizer.tr(if text.is_empty() {
                "part-reference-empty"
            } else {
                "part-reference-taken"
            }));
            return;
        }
        self.board
            .edit_component(edit.index, |component| component.reference = text);
        self.commit_part_edit("part designator", &edit);
    }

    /// Writes the name when it differs from the component's.
    fn commit_part_name(&mut self, edit: PartEdit) {
        if edit.text == self.board.components[edit.index].value {
            return;
        }
        let value = edit.text.clone();
        self.board
            .edit_component(edit.index, |component| component.value.clone_from(&value));
        self.commit_part_edit("part name", &edit);
    }

    /// Writes the angle when it moved.
    fn commit_part_angle(&mut self, edit: PartEdit) {
        let current = self.board.components[edit.index].rotation.get();
        if (edit.angle - current).abs() < 1e-6 {
            return;
        }
        let degrees = edit.angle;
        self.board.edit_component(edit.index, |component| {
            component.rotation = etcharion_model::Deg::new(degrees);
        });
        self.commit_part_edit("part angle", &edit);
        self.refresh_overlay();
    }

    /// Records the one component an editor rewrote, not the whole list.
    fn commit_part_edit(&mut self, label: &str, edit: &PartEdit) {
        let Some(after) = self.board.components.get(edit.index).cloned() else {
            return;
        };
        self.history.push(etcharion_ops::Commit::component_changed(
            label,
            edit.index,
            edit.before.clone(),
            after,
        ));
    }

    /// The cell being edited, if any.
    fn part_edit(ui: &egui::Ui) -> Option<PartEdit> {
        ui.data(|data| data.get_temp(egui::Id::new(PART_EDIT)))
    }

    /// Keeps the cell buffer between frames.
    fn store_part_edit(ui: &mut egui::Ui, edit: &Option<PartEdit>) {
        let id = egui::Id::new(PART_EDIT);
        ui.data_mut(|data| {
            if let Some(edit) = edit {
                data.insert_temp(id, edit.clone());
            } else {
                data.remove_temp::<PartEdit>(id);
            }
        });
    }
}

/// The id the parts table keeps its edit buffer under.
const PART_EDIT: &str = "part-edit";

/// Which cell of the parts table is being edited.
#[derive(Clone, Copy, PartialEq, Eq)]
enum PartField {
    Reference,
    Name,
    Angle,
}

/// One cell's edit buffer, kept outside the frame so typing survives.
#[derive(Clone)]
struct PartEdit {
    index: usize,
    field: PartField,
    text: String,
    angle: f64,
    /// The component when the edit began, for one undo step.
    before: etcharion_model::Component,
}

impl Default for PartEdit {
    fn default() -> Self {
        Self {
            index: 0,
            field: PartField::Reference,
            text: String::new(),
            angle: 0.0,
            before: etcharion_model::Component::default(),
        }
    }
}

impl PartEdit {
    fn new(
        index: usize,
        field: PartField,
        text: &str,
        angle: f64,
        components: &[etcharion_model::Component],
    ) -> Self {
        Self {
            index,
            field,
            text: text.to_owned(),
            angle,
            before: components.get(index).cloned().unwrap_or_default(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use etcharion_model::{Component, Deg, LayerSide, Point};

    fn parts(count: usize) -> SharedBoard {
        let mut board = Board::new();
        for index in 0..count {
            board.components.push(Component::new(
                format!("R{index}"),
                "10k 1% resistor",
                "0603_R",
                LayerSide::Top,
                Point::ORIGIN,
                Deg::ZERO,
            ));
        }
        SharedBoard::new(board)
    }

    #[test]
    fn a_search_finds_the_old_three_names_and_reuses_its_rows() {
        let board = parts(3);
        let mut search = PartSearch::default();
        assert_eq!(*search.rows(&board, "r1"), vec![1]);
        assert_eq!(search.built, 3, "a cold search formats every component");
        assert_eq!(*search.rows(&board, "10k"), vec![0, 1, 2]);
        assert_eq!(*search.rows(&board, "0603_r"), vec![0, 1, 2]);
        let none = search.rows(&board, "r9");
        assert!(none.is_empty(), "an absent part matches nothing");
        assert_eq!(search.built, 0, "an unchanged board formats nothing");
        let again = search.rows(&board, "r9");
        assert!(Arc::ptr_eq(&none, &again), "a redraw reuses the rows");
        assert_eq!(*search.rows(&board, ""), vec![0, 1, 2], "empty shows all");
    }

    #[test]
    fn a_caption_walks_default_up_down_and_back() {
        assert_eq!(next_sort(None, 0), Some((0, false)));
        assert_eq!(next_sort(Some((0, false)), 0), Some((0, true)));
        assert_eq!(next_sort(Some((0, true)), 0), None);
        assert_eq!(next_sort(Some((0, true)), 2), Some((2, false)));
        assert_eq!(next_sort(Some((2, false)), 2), Some((2, true)));
    }

    #[test]
    fn natural_order_reads_digit_runs_as_numbers() {
        use std::cmp::Ordering;
        assert_eq!(natural_cmp("C2", "C10"), Ordering::Less);
        assert_eq!(natural_cmp("C10", "C2"), Ordering::Greater);
        assert_eq!(natural_cmp("R1", "R01"), Ordering::Equal);
        assert_eq!(natural_cmp("10k", "2k"), Ordering::Greater);
    }

    #[test]
    fn a_column_orders_the_parts_and_default_restores_board_order() {
        let mut board = Board::new();
        for (reference, value) in [("C10", "b"), ("C2", "a"), ("C1", "c")] {
            board.components.push(Component::new(
                reference,
                value,
                "0603_R",
                LayerSide::Top,
                Point::ORIGIN,
                Deg::ZERO,
            ));
        }
        let board = SharedBoard::new(board);
        let mut search = PartSearch::default();
        assert_eq!(*search.rows(&board, ""), vec![0, 1, 2]);
        search.sort = Some((0, false));
        assert_eq!(*search.rows(&board, ""), vec![2, 1, 0], "C1, C2, C10");
        search.sort = Some((0, true));
        assert_eq!(*search.rows(&board, ""), vec![0, 1, 2], "C10, C2, C1");
        search.sort = None;
        assert_eq!(*search.rows(&board, ""), vec![0, 1, 2], "board order again");
    }

    #[test]
    fn a_component_edit_and_an_undo_both_rebuild_the_rows() {
        let mut board = parts(2);
        let mut search = PartSearch::default();
        assert!(search.rows(&board, "330").is_empty());
        board.edit_component(0, |component| component.value = "330".to_owned());
        assert_eq!(*search.rows(&board, "330"), vec![0]);
        assert_eq!(search.built, 2, "a component edit re-formats the rows");
        // Undo restores the components through `DerefMut`, which moves the
        // revision but not the component epoch: the revision is in the key.
        board.components[0].value = "10k 1% resistor".to_owned();
        assert!(search.rows(&board, "330").is_empty());
        assert_eq!(search.built, 2, "a revision edit re-formats the rows");
    }

    /// The measurement behind `docs/metrics-log.md` 0.0.764.
    ///
    /// A synthetic 10 000-part board searched by a lowercased needle: the old
    /// per-frame format-and-lowercase walk, the cold build once per board and
    /// needle, and the warm `Arc` lookup a redraw pays. Debug figures are an
    /// upper bound; the test is ignored because the fixture is synthetic and
    /// the timing is a benchmark, not an invariant.
    #[test]
    #[ignore]
    fn a_large_parts_table_measures_its_search() {
        let board = parts(10_000);
        let needle = "r9999";
        let mut samples = Vec::new();
        for _ in 0..10 {
            let start = std::time::Instant::now();
            let mut hits = 0;
            for component in &board.components {
                hits += usize::from(spelling(component).contains(needle));
            }
            samples.push(start.elapsed().as_secs_f64() * 1e3);
            std::hint::black_box(hits);
        }
        samples.sort_by(f64::total_cmp);
        println!("uncached search, 10k parts: median {:.3} ms", samples[5]);

        let mut search = PartSearch::default();
        let start = std::time::Instant::now();
        let cold = search.rows(&board, needle);
        println!(
            "cold search, 10k parts: {:.3} ms, {} hits, {} formatted",
            start.elapsed().as_secs_f64() * 1e3,
            cold.len(),
            search.built
        );
        let mut samples = Vec::new();
        for _ in 0..10 {
            let start = std::time::Instant::now();
            let rows = search.rows(&board, needle);
            samples.push(start.elapsed().as_secs_f64() * 1e3);
            std::hint::black_box(rows);
        }
        samples.sort_by(f64::total_cmp);
        println!(
            "warm search, 10k parts: median {:.5} ms, {} formatted",
            samples[5], search.built
        );
    }
}
