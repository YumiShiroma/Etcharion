//! The aperture library manager.
//!
//! The project library is the store the editor writes into; this window is the
//! only place that shows it whole: one row per aperture with the shape's own
//! outline drawn beside it, a delete that is one undo step, and a file import
//! that says how many items it added and how many it replaced.

use super::aperture_preview::paint_shape;
use crate::*;
use etcharion_model::{ApertureShape, LibraryKind};

/// State of the library window.
pub(crate) struct ApertureLibraryUi {
    pub(crate) path: String,
    pub(crate) note: Option<String>,
    pub(crate) selection: Option<String>,
    pub(crate) filter: String,
    /// The item the Delete button asked to remove, waiting for its answer.
    pub(crate) delete_confirm: Option<String>,
}

impl Default for ApertureLibraryUi {
    fn default() -> Self {
        Self {
            path: "apertures.zip".to_owned(),
            note: None,
            selection: None,
            filter: String::new(),
            delete_confirm: None,
        }
    }
}

/// The question the library's Delete button asks before a row goes.
pub(crate) fn aperture_delete_question(localizer: &Localizer, row: &str) -> String {
    localizer.tr_args("aperture-delete-confirm", &[("name", row.to_owned())])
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
                // One read of the library per frame: the head and the rows share
                // it, and a shape is not decoded twice for the same row.
                let items = self.library_items();
                let total = self.board.library.by_kind(LibraryKind::Aperture).len();
                self.library_head(ui, items.len(), total);
                ui.add_space(4.0);
                ui.scope(|ui| {
                    ui.set_min_height(body);
                    self.library_rows(ui, body, &items);
                });
                ui.add_space(4.0);
                self.library_actions(ui);
            });
        // A button may already have closed the window this frame; the close
        // button can only close it, never reopen it.
        self.editors.aperture_state.manager_open &= open;
    }

    /// The aperture items of the library, filtered by the search field.
    fn library_items(&self) -> Vec<(String, String, Option<ApertureShape>)> {
        let needle = self.editors.aperture_state.manager.filter.to_lowercase();
        self.board
            .library
            .by_kind(LibraryKind::Aperture)
            .into_iter()
            .filter(|item| {
                needle.is_empty()
                    || item.name.to_lowercase().contains(&needle)
                    || item.id.to_lowercase().contains(&needle)
            })
            .map(|item| {
                (
                    item.id.clone(),
                    item.name.clone(),
                    etcharion_ops::aperture_shape_of(item),
                )
            })
            .collect()
    }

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

    /// One row per item, in a scrolling column.
    fn library_rows(
        &mut self,
        ui: &mut egui::Ui,
        height: f32,
        items: &[(String, String, Option<ApertureShape>)],
    ) {
        if items.is_empty() {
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
                for (id, name, shape) in items {
                    let selected = self.editors.aperture_state.manager.selection.as_deref()
                        == Some(id.as_str());
                    let (rect, response) = ui.allocate_exact_size(
                        egui::vec2(ui.available_width(), 44.0),
                        egui::Sense::click(),
                    );
                    if response.clicked() {
                        chosen = Some(id.clone());
                    }
                    self.paint_library_row(ui, rect, name, shape.as_ref(), selected);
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

    /// The row's preview, name and size, drawn by hand so the picture is the
    /// shape's own outline rather than a glyph.
    fn paint_library_row(
        &self,
        ui: &egui::Ui,
        rect: egui::Rect,
        name: &str,
        shape: Option<&ApertureShape>,
        selected: bool,
    ) {
        let painter = ui.painter().with_clip_rect(rect);
        if selected {
            painter.rect_filled(rect, egui::CornerRadius::same(4), self.theme.row_alt());
        }
        let preview = egui::Rect::from_min_size(
            egui::pos2(rect.left() + 6.0, rect.top() + 6.0),
            egui::vec2(38.0, 32.0),
        );
        painter.rect_filled(preview, egui::CornerRadius::same(3), self.theme.field());
        if let Some(shape) = shape
            && let Some(rings) = shape.outline()
        {
            paint_shape(
                &painter,
                preview.shrink(4.0),
                &rings,
                if selected {
                    self.theme.accent()
                } else {
                    self.theme.text_secondary()
                },
            );
        }
        painter.text(
            egui::pos2(rect.left() + 54.0, rect.top() + 15.0),
            egui::Align2::LEFT_CENTER,
            name,
            egui::FontId::proportional(11.5),
            if selected {
                self.theme.text()
            } else {
                self.theme.text_secondary()
            },
        );
        painter.text(
            egui::pos2(rect.left() + 54.0, rect.top() + 30.0),
            egui::Align2::LEFT_CENTER,
            shape.map_or_else(
                || self.localizer.tr("aperture-unreadable"),
                |shape| shape_summary(&self.localizer, shape),
            ),
            egui::FontId::monospace(9.5),
            self.theme.text_tertiary(),
        );
        painter.line_segment(
            [
                egui::pos2(rect.left(), rect.bottom()),
                egui::pos2(rect.right(), rect.bottom()),
            ],
            egui::Stroke::new(1.0, self.theme.panel_stroke().linear_multiply(0.5)),
        );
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
                .add_enabled(
                    selected.is_some() && !read_only,
                    egui::Button::new(self.localizer.tr("action-apply")),
                )
                .on_hover_text(self.localizer.tr("aperture-apply-layer-hint"))
                .clicked()
                && selected.is_some()
            {
                self.run_tool(Tool::Apply);
            }
            if ui
                .add_enabled(
                    selected.is_some() && !read_only,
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
mod delete_tests {
    use super::*;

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
}
