//! The aperture library manager.
//!
//! The project library is the store the editor writes into; this window is the
//! only place that shows it whole. A row carries the shape's own outline in
//! scale beside its D-code, name and size; shape chips narrow the list and the
//! selected item keeps a large card. Delete is one undo step and the file
//! import says how many items it added and replaced.

use self::view::{
    LibraryRow, LibraryUsage, ShapeFamily, chip, family_counts, paint_card, paint_row, visible_rows,
};
use crate::*;
use etcharion_model::{ApertureShape, LibraryKind};
use std::sync::Arc;

mod view;

/// State of the library window.
pub(crate) struct ApertureLibraryUi {
    pub(crate) path: String,
    pub(crate) note: Option<String>,
    pub(crate) selection: Option<String>,
    pub(crate) filter: String,
    /// The shape family the chips keep; `All` is every row.
    pub(crate) family: ShapeFamily,
    /// The item the Delete button asked to remove, waiting for its answer.
    pub(crate) delete_confirm: Option<String>,
    /// The rows and their usage, kept until the board moves.
    cache: LibraryRows,
}

impl Default for ApertureLibraryUi {
    fn default() -> Self {
        Self {
            path: "apertures.zip".to_owned(),
            note: None,
            selection: None,
            filter: String::new(),
            family: ShapeFamily::All,
            delete_confirm: None,
            cache: LibraryRows::default(),
        }
    }
}

/// The library's rows, rebuilt only when the board behind them changes.
///
/// Every frame the manager was open walked every object of every layer to count
/// its apertures and built a fresh row for each item. The rows are a property of
/// the board, so they are kept against its identity and revision, as the net
/// answers and the stencil aperture rows are; a frame that draws the same board
/// only clones the handle.
#[derive(Default)]
pub(crate) struct LibraryRows {
    /// Board identity and revision the rows describe.
    key: Option<(usize, u64)>,
    /// One row per aperture item, in library order.
    rows: Arc<Vec<LibraryRow>>,
    /// Rows the last [`rows`](Self::rows) built.
    built: usize,
}

impl LibraryRows {
    /// The rows for the board in front, rebuilt only when the board moves.
    fn rows(&mut self, board: &crate::shared::SharedBoard) -> Arc<Vec<LibraryRow>> {
        let key = (board.identity(), board.revision());
        if self.key == Some(key) {
            self.built = 0;
            return Arc::clone(&self.rows);
        }
        let usage = LibraryUsage::read(board);
        let rows = board
            .library
            .by_kind(LibraryKind::Aperture)
            .into_iter()
            .map(|item| {
                let shape = etcharion_ops::aperture_shape_of(item);
                LibraryRow::new(item, shape, &usage)
            })
            .collect::<Vec<_>>();
        self.built = rows.len();
        self.rows = Arc::new(rows);
        self.key = Some(key);
        Arc::clone(&self.rows)
    }
}

/// The question the library's Delete button asks before a row goes.
pub(crate) fn aperture_delete_question(localizer: &Localizer, row: &str) -> String {
    localizer.tr_args("aperture-delete-confirm", &[("name", row.to_owned())])
}

/// Whether the footer's Delete arm is live: a selection and a writable board.
fn delete_enabled(selected: Option<&str>, read_only: bool) -> bool {
    selected.is_some() && !read_only
}

impl Shell {
    /// Draws the manager while it is open.
    pub(crate) fn aperture_library_window(&mut self, ctx: &egui::Context) {
        let mut open = self.editors.aperture_state.manager_open;
        let height = (ctx.content_rect().height() - 140.0).clamp(380.0, 620.0);
        window_above_chrome(self.localizer.tr("aperture-library"))
            .open(&mut open)
            .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
            .order(egui::Order::Foreground)
            .fixed_size(egui::vec2(780.0, height))
            .collapsible(false)
            .resizable(false)
            .show(ctx, |ui| {
                // A fixed window with one scrolling list. The height is set here
                // rather than read from `available_height`, because a window that
                // sizes to its content collapses to the empty state.
                let content = (height - 40.0).max(300.0);
                let body = (content - 78.0).max(140.0);
                ui.set_min_size(egui::vec2(760.0, content));
                // One read of the library per board revision: the head, the
                // rows and the card share it, and a shape is not decoded twice
                // for one row.
                let rows = {
                    let board = &self.board;
                    self.editors.aperture_state.manager.cache.rows(board)
                };
                let total = self.board.library.by_kind(LibraryKind::Aperture).len();
                let needle = self.editors.aperture_state.manager.filter.clone();
                let family = self.editors.aperture_state.manager.family;
                let visible = visible_rows(&rows, family, &needle);
                self.library_head(ui, visible.len(), total);
                ui.add_space(4.0);
                ui.scope(|ui| {
                    ui.set_min_height(body);
                    self.library_body(ui, body, &rows, &visible);
                });
                ui.add_space(4.0);
                self.library_actions(ui);
            });
        // A button may already have closed the window this frame; the close
        // button can only close it, never reopen it.
        self.editors.aperture_state.manager_open &= open;
    }

    /// The count, the search field and the active chip's tally.
    fn library_head(&mut self, ui: &mut egui::Ui, shown: usize, total: usize) {
        ui.horizontal(|ui| {
            ui.label(
                egui::RichText::new(format!("{shown} / {total}"))
                    .size(11.0)
                    .monospace()
                    .color(self.theme.text_secondary()),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut self.editors.aperture_state.manager.filter)
                        .hint_text(self.localizer.tr("panel-search"))
                        .desired_width(220.0),
                );
            });
        });
    }

    /// The 330-point list with its chips, and the selected item's card.
    fn library_body(
        &mut self,
        ui: &mut egui::Ui,
        body: f32,
        rows: &[LibraryRow],
        visible: &[usize],
    ) {
        ui.horizontal_top(|ui| {
            ui.allocate_ui_with_layout(
                egui::vec2(330.0, body),
                egui::Layout::top_down(egui::Align::Min),
                |ui| {
                    self.library_chips(ui, rows);
                    ui.add_space(4.0);
                    self.library_list(ui, (body - 30.0).max(60.0), rows, visible);
                },
            );
            ui.add_space(6.0);
            ui.separator();
            ui.add_space(6.0);
            let width = ui.available_width().max(120.0);
            ui.allocate_ui_with_layout(
                egui::vec2(width, body),
                egui::Layout::top_down(egui::Align::Min),
                |ui| {
                    let selected = self
                        .editors
                        .aperture_state
                        .manager
                        .selection
                        .as_deref()
                        .and_then(|id| rows.iter().find(|row| row.id == id));
                    paint_card(ui, body, selected, self.theme, &self.localizer);
                },
            );
        });
    }

    /// The shape chips above the list, each with its count in the search.
    fn library_chips(&mut self, ui: &mut egui::Ui, rows: &[LibraryRow]) {
        let needle = self.editors.aperture_state.manager.filter.clone();
        let counts = family_counts(rows, &needle);
        ui.horizontal_wrapped(|ui| {
            for (slot, family) in ShapeFamily::CHIPS.into_iter().enumerate() {
                let active = self.editors.aperture_state.manager.family == family;
                let label = format!("{} {}", self.localizer.tr(family.label_key()), counts[slot]);
                if chip(ui, &label, active, self.theme).clicked() {
                    self.editors.aperture_state.manager.family = family;
                }
            }
        });
    }

    /// One row per visible item, in a scrolling column.
    fn library_list(
        &mut self,
        ui: &mut egui::Ui,
        height: f32,
        rows: &[LibraryRow],
        visible: &[usize],
    ) {
        if visible.is_empty() {
            ui.add_space(12.0);
            ui.label(
                egui::RichText::new(self.localizer.tr("aperture-library-empty"))
                    .size(11.0)
                    .color(self.theme.text_tertiary()),
            );
            return;
        }
        let mut chosen = None;
        egui::ScrollArea::vertical()
            .id_salt("aperture-library-rows")
            .max_height(height)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                for &index in visible {
                    let row = &rows[index];
                    let selected = self.editors.aperture_state.manager.selection.as_deref()
                        == Some(row.id.as_str());
                    let (rect, response) = ui.allocate_exact_size(
                        egui::vec2(ui.available_width(), 44.0),
                        egui::Sense::click(),
                    );
                    if response.clicked() {
                        chosen = Some(row.id.clone());
                    }
                    paint_row(ui, rect, row, selected, self.theme, &self.localizer);
                }
            });
        if let Some(id) = chosen {
            if self
                .editors
                .aperture_state
                .manager
                .delete_confirm
                .as_deref()
                != Some(id.as_str())
            {
                self.editors.aperture_state.manager.delete_confirm = None;
            }
            self.editors.aperture_state.manager.selection = Some(id);
        }
    }

    /// Import, export, delete and the path they work on.
    fn library_actions(&mut self, ui: &mut egui::Ui) {
        let read_only = self.ui.documents.active == crate::documents::DocumentId::Panel;
        if let Some(note) = &self.editors.aperture_state.manager.note {
            ui.add(
                egui::Label::new(
                    egui::RichText::new(note)
                        .size(9.5)
                        .color(self.theme.text_secondary()),
                )
                .truncate(),
            );
        }
        ui.horizontal(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut self.editors.aperture_state.manager.path)
                    .hint_text(self.localizer.tr("aperture-library-file"))
                    .desired_width(250.0),
            );
            if ui
                .add_enabled(
                    !read_only,
                    egui::Button::new(self.localizer.tr("aperture-import")),
                )
                .clicked()
            {
                let path = self.editors.aperture_state.manager.path.clone();
                match etcharion_ops::import_apertures_from(
                    &mut self.board,
                    &mut self.history,
                    &path,
                ) {
                    Ok(report) => {
                        self.editors.aperture_state.manager.note = Some(format!(
                            "{} {} · {} {}",
                            report.added,
                            self.localizer.tr("aperture-added"),
                            report.replaced,
                            self.localizer.tr("aperture-replaced")
                        ));
                    }
                    Err(error) => {
                        self.editors.aperture_state.manager.note = Some(format!("{path}: {error}"))
                    }
                }
            }
            if ui.button(self.localizer.tr("aperture-export")).clicked() {
                let path = self.editors.aperture_state.manager.path.clone();
                match etcharion_ops::export_apertures_to(&self.board, &path) {
                    Ok(count) => {
                        self.editors.aperture_state.manager.note = Some(format!(
                            "{count} {}",
                            self.localizer.tr("aperture-exported")
                        ));
                    }
                    Err(error) => {
                        self.editors.aperture_state.manager.note = Some(format!("{path}: {error}"))
                    }
                }
            }
            let selected = self.editors.aperture_state.manager.selection.clone();
            if ui
                .button(self.localizer.tr("action-place"))
                .on_hover_text(self.localizer.tr("aperture-apply-layer-hint"))
                .clicked()
            {
                self.arm_library_place(selected.clone(), "library-place-needs-item");
            }
            if ui
                .add_enabled(
                    delete_enabled(selected.as_deref(), read_only),
                    egui::Button::new(self.localizer.tr("aperture-delete")),
                )
                .clicked()
                && let Some(id) = selected
            {
                self.editors.aperture_state.manager.delete_confirm = Some(id);
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui
                    .add_enabled(
                        !read_only,
                        egui::Button::new(self.localizer.tr("action-collect")),
                    )
                    .clicked()
                {
                    let added = etcharion_ops::collect_apertures(&mut self.board);
                    self.editors.aperture_state.manager.note =
                        Some(format!("{added} {}", self.localizer.tr("aperture-added")));
                }
            });
        });
        self.aperture_delete_row(ui);
    }

    /// The Delete button's question: the row's name and shape.
    ///
    /// The row says which item it is; `Delete` removes it as the same one-step
    /// library edit, `Cancel` leaves the library as it was.
    fn aperture_delete_row(&mut self, ui: &mut egui::Ui) {
        let Some(id) = self.editors.aperture_state.manager.delete_confirm.clone() else {
            return;
        };
        let Some(item) = self.board.library.get(&id) else {
            self.editors.aperture_state.manager.delete_confirm = None;
            return;
        };
        let name = item.name.clone();
        let summary = etcharion_ops::aperture_shape_of(item)
            .map(|shape| shape_summary(&self.localizer, &shape))
            .unwrap_or_default();
        let row = format!("{name} {summary}");
        let question = aperture_delete_question(&self.localizer, row.trim());
        let mut confirmed = false;
        let mut cancelled = false;
        ui.horizontal(|ui| {
            ui.label(
                egui::RichText::new(question)
                    .size(10.0)
                    .color(self.theme.warn()),
            );
            if ui
                .small_button(self.localizer.tr("action-delete"))
                .clicked()
            {
                confirmed = true;
            }
            if ui.small_button(self.localizer.tr("cancel")).clicked() {
                cancelled = true;
            }
        });
        let read_only = self.ui.documents.active == crate::documents::DocumentId::Panel;
        if confirmed
            && !read_only
            && etcharion_ops::delete_library_item(&mut self.board, &mut self.history, &id)
        {
            self.editors.aperture_state.manager.selection = None;
            self.editors.aperture_state.manager.note =
                Some(self.localizer.tr("aperture-deleted").to_owned());
        }
        if confirmed || cancelled {
            self.editors.aperture_state.manager.delete_confirm = None;
        }
    }
}

/// A one-line size for a row, so two shapes with the same name differ.
pub(crate) fn shape_summary(
    localizer: &etcharion_i18n::Localizer,
    shape: &ApertureShape,
) -> String {
    let mm = |value: etcharion_model::Nm| value.to_mm();
    let word = localizer.tr(crate::object_info::shape_key(
        shape,
        crate::object_info::ShapeKeys::Library,
    ));
    match shape {
        ApertureShape::Circle { diameter } => {
            format!("{word} Ø {:.3} mm", mm(*diameter))
        }
        ApertureShape::Rectangle {
            width,
            height,
            corner,
            ..
        } => {
            let corner = match corner {
                etcharion_model::CornerStyle::Square => String::new(),
                etcharion_model::CornerStyle::Round => {
                    format!(" · {}", localizer.tr("corner-round"))
                }
                etcharion_model::CornerStyle::Chamfer => {
                    format!(" · {}", localizer.tr("corner-chamfer"))
                }
            };
            format!("{word} {:.3} × {:.3} mm{corner}", mm(*width), mm(*height))
        }
        ApertureShape::RoundedRectangle {
            width,
            height,
            radius,
            ..
        } => format!(
            "{word} {:.3} × {:.3} mm · R {:.3}",
            mm(*width),
            mm(*height),
            mm(*radius)
        ),
        ApertureShape::Obround { width, height, .. } => {
            format!("{word} {:.3} × {:.3} mm", mm(*width), mm(*height))
        }
        ApertureShape::Polygon {
            diameter, vertices, ..
        } => format!("{word} Ø {:.3} mm · {vertices}", mm(*diameter)),
        ApertureShape::Outline { points } => format!(
            "{word} {} {}",
            points.len(),
            localizer.tr("aperture-points")
        ),
        ApertureShape::Macro { shapes } => {
            format!("{word} {} {}", shapes.len(), localizer.tr("aperture-parts"))
        }
        ApertureShape::Donut {
            width,
            height,
            thickness,
            ..
        } => format!(
            "{word} {:.3} × {:.3} mm · t {:.3}",
            mm(*width),
            mm(*height),
            mm(*thickness)
        ),
        ApertureShape::Thermal { outer, spokes, .. } => {
            format!("{word} Ø {:.3} mm · {spokes}", mm(*outer))
        }
        ApertureShape::DPack {
            columns,
            rows,
            width,
            ..
        } => format!("{word} {columns}×{rows} · {:.3}", mm(*width)),
        ApertureShape::HomePlate { width, height, .. } => {
            format!("{word} {:.3} × {:.3} mm", mm(*width), mm(*height))
        }
        ApertureShape::Unsupported => word,
    }
}

#[cfg(test)]
mod tests {
    use super::view::{FirstUse, detail_content, empty_label, preview_rings};
    use super::*;
    use etcharion_model::{ApertureShape, Deg, LibraryItem, Nm, ObjectKind, Point};

    fn circle(diameter: i64) -> ApertureShape {
        ApertureShape::Circle {
            diameter: Nm::new(diameter),
        }
    }

    fn rectangle(width: i64, height: i64) -> ApertureShape {
        ApertureShape::Rectangle {
            width: Nm::new(width),
            height: Nm::new(height),
            rotation: Deg::ZERO,
            corner: etcharion_model::CornerStyle::Square,
            mirror: etcharion_model::Mirror::None,
            corner_size: Nm::ZERO,
        }
    }

    fn obround(width: i64, height: i64) -> ApertureShape {
        ApertureShape::Obround {
            width: Nm::new(width),
            height: Nm::new(height),
            rotation: Deg::ZERO,
        }
    }

    fn rounded(width: i64, height: i64, radius: i64) -> ApertureShape {
        ApertureShape::RoundedRectangle {
            width: Nm::new(width),
            height: Nm::new(height),
            radius: Nm::new(radius),
            rotation: Deg::ZERO,
        }
    }

    fn polygon(diameter: i64) -> ApertureShape {
        ApertureShape::Polygon {
            diameter: Nm::new(diameter),
            vertices: 6,
            rotation: Deg::ZERO,
        }
    }

    fn donut() -> ApertureShape {
        ApertureShape::Donut {
            width: Nm::new(1_800_000),
            height: Nm::new(1_800_000),
            thickness: Nm::new(350_000),
            rotation: Deg::ZERO,
        }
    }

    fn row(id: &str, name: &str, shape: ApertureShape, count: usize) -> LibraryRow {
        let item = LibraryItem::new(id, LibraryKind::Aperture, name, serde_json::json!({}));
        let mut row = LibraryRow::new(&item, Some(shape), &LibraryUsage::default());
        row.count = count;
        row
    }

    #[test]
    fn a_circle_a_rectangle_and_an_obround_preview_differently() {
        let circle = preview_rings(&circle(500_000)).expect("circle rings");
        let rectangle = preview_rings(&rectangle(750_000, 1_300_000)).expect("rect rings");
        let obround = preview_rings(&obround(1_900_000, 900_000)).expect("obround rings");
        assert_ne!(circle, rectangle, "a circle is not a rectangle");
        assert_ne!(rectangle, obround, "a rectangle is not an obround");
        assert_ne!(circle, obround, "a circle is not an obround");
        assert!(
            circle[0].len() > 8,
            "the circle is sampled, not four points"
        );
    }

    #[test]
    fn the_chips_count_each_shape_family() {
        let rows = vec![
            row("aperture/Mtop/10", "Mtop D10", circle(500_000), 2),
            row("aperture/Mtop/11", "Mtop D11", donut(), 1),
            row("aperture/Mtop/12", "Mtop D12", rectangle(1, 2), 1),
            row("aperture/Mtop/13", "Mtop D13", rounded(1, 2, 1), 1),
            row("aperture/Mtop/14", "Mtop D14", obround(1, 2), 1),
            row("aperture/Mtop/15", "Mtop D15", polygon(1), 1),
        ];
        assert_eq!(family_counts(&rows, ""), [6, 2, 2, 1, 1]);
        assert_eq!(
            visible_rows(&rows, ShapeFamily::Circles, "").len(),
            2,
            "the Circle chip keeps the circle and the donut"
        );
    }

    #[test]
    fn a_search_and_a_chip_narrow_each_other() {
        let rows = vec![
            row("aperture/Mtop/10", "Mtop D10", circle(500_000), 2),
            row("aperture/Mtop/11", "Mtop D11", rectangle(1, 2), 1),
            row("aperture/Mbot/12", "Mbot D12", rectangle(1, 2), 1),
            row("aperture/Mbot/13", "Mbot D13", obround(1, 2), 1),
        ];
        let both = visible_rows(&rows, ShapeFamily::Rects, "mtop");
        assert_eq!(both.len(), 1, "the search and the chip both apply");
        assert_eq!(rows[both[0]].name, "Mtop D11");
        let by_chip = visible_rows(&rows, ShapeFamily::Rects, "");
        assert_eq!(by_chip.len(), 2);
        let by_search = visible_rows(&rows, ShapeFamily::All, "mbot");
        assert_eq!(by_search.len(), 2);
        assert_eq!(
            visible_rows(&rows, ShapeFamily::Rects, "mbot").len(),
            1,
            "the other direction narrows too"
        );
    }

    #[test]
    fn the_card_shows_the_selected_size_and_count() {
        let en = Localizer::new("en").expect("the test locale loads");
        let row = row("aperture/Mtop/10", "Mtop D10", circle(250_000), 3);
        let lines = detail_content(&en, Some(&row)).expect("a selected row has a card");
        assert!(
            lines
                .iter()
                .any(|(key, value)| key == "Shape" && value.contains("Ø 0.250 mm")),
            "{lines:?}"
        );
        assert!(
            lines
                .iter()
                .any(|(key, value)| key == "Layers" && value.contains("3 objects")),
            "{lines:?}"
        );
        assert!(detail_content(&en, None).is_none(), "no selection, no card");
        assert!(!empty_label(&en).is_empty());
    }

    #[test]
    fn the_empty_state_is_localized_in_both_locales() {
        for locale in ["en", "ru"] {
            let localizer = Localizer::new(locale).expect("the locale loads");
            for key in [
                "aperture-family-all",
                "aperture-family-circles",
                "aperture-family-rects",
                "aperture-family-obround",
                "aperture-family-polygons",
                "aperture-library-layers",
                "aperture-library-first-used",
                "aperture-library-no-selection",
            ] {
                assert_ne!(localizer.tr(key), key, "{locale} misses {key}");
            }
        }
    }

    #[test]
    fn the_footer_delete_needs_a_selected_writable_row() {
        assert!(!delete_enabled(None, false));
        assert!(!delete_enabled(Some("aperture/Mtop/10"), true));
        assert!(delete_enabled(Some("aperture/Mtop/10"), false));
    }

    #[test]
    fn the_library_delete_question_names_the_row() {
        let en = Localizer::new("en").expect("the test locale loads");
        let question = aperture_delete_question(&en, "D14 0.25 mm");
        assert_eq!(question, "Delete \"D14 0.25 mm\" from the library?");
    }

    #[test]
    fn the_russian_library_delete_question_names_the_row() {
        let ru = Localizer::new("ru").expect("the test locale loads");
        let question = aperture_delete_question(&ru, "D14 0.25 mm");
        assert!(question.contains("D14 0.25 mm"), "{question}");
    }

    #[test]
    fn the_library_rows_are_rebuilt_once_per_revision() {
        let mut board = etcharion_model::Board::new();
        board.library.insert(LibraryItem::new(
            "aperture/Mtop/10",
            LibraryKind::Aperture,
            "Mtop D10",
            serde_json::json!({}),
        ));
        let mut board = crate::shared::SharedBoard::new(board);
        let mut cache = LibraryRows::default();

        let first = cache.rows(&board);
        assert_eq!(cache.built, 1, "a cold cache builds every row once");
        assert_eq!(first.len(), 1);

        let again = cache.rows(&board);
        assert_eq!(cache.built, 0, "a redraw builds nothing");
        assert!(
            Arc::ptr_eq(&first, &again),
            "the frame draws the cached rows"
        );

        board.library.insert(LibraryItem::new(
            "aperture/Mtop/11",
            LibraryKind::Aperture,
            "Mtop D11",
            serde_json::json!({}),
        ));
        let edited = cache.rows(&board);
        assert_eq!(cache.built, 2, "an edit rebuilds the rows once");
        assert_eq!(edited.len(), 2);
    }

    #[test]
    fn an_outline_preview_is_the_stored_ring() {
        let points = vec![
            Point::new(Nm::new(-1_000_000), Nm::new(-1_000_000)),
            Point::new(Nm::new(1_000_000), Nm::new(-1_000_000)),
            Point::new(Nm::new(0), Nm::new(1_000_000)),
        ];
        let shape = ApertureShape::Outline {
            points: points.clone(),
        };
        let rings = preview_rings(&shape).expect("an outline has rings");
        assert_eq!(rings.len(), 1);
        assert_eq!(rings[0], points);
        assert_eq!(ShapeFamily::of(Some(&shape)), ShapeFamily::Polygons);
    }

    #[test]
    fn the_card_carries_the_first_use_when_the_board_has_one() {
        let en = Localizer::new("en").expect("the test locale loads");
        let mut row = row("aperture/Mtop/10", "Mtop D10", circle(250_000), 4);
        row.first = Some(FirstUse {
            kind: ObjectKind::Trace,
            width: Nm::new(250_000),
        });
        let lines = detail_content(&en, Some(&row)).expect("a selected row has a card");
        assert!(
            lines.iter().any(|(key, value)| key == "First used"
                && value.contains("Mtop")
                && value.contains("Trace")
                && value.contains("0.250 mm")),
            "{lines:?}"
        );
    }
}
