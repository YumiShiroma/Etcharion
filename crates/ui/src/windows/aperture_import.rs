//! Apertures out of a Gerber file.
//!
//! A job carries pads this program has no shape for — an `AM` macro with a
//! cross, a rounded pad from another tool — and they are already parsed when a
//! Gerber is read. The window lists the file's D-codes with their own outlines
//! and copies one into the board: exactly as a new D-code, or as an editable
//! outline when the geometry is a single ring.

use super::aperture_preview::paint_shape;
use crate::*;
use etcharion_model::{Aperture, ApertureShape, Point};

/// One D-code of the opened file.
pub(crate) struct ImportedAperture {
    pub(crate) code: u32,
    pub(crate) shape: ApertureShape,
    rings: Vec<Vec<Point>>,
}

impl From<etcharion_project::FileAperture> for ImportedAperture {
    fn from(aperture: etcharion_project::FileAperture) -> Self {
        Self {
            code: aperture.code,
            shape: aperture.shape,
            rings: aperture.rings,
        }
    }
}

impl ImportedAperture {
    /// The ring, when the shape is one closed outline the editor can hold.
    fn single_ring(&self) -> Option<Vec<Point>> {
        match self.rings.as_slice() {
            [ring] if ring.len() >= 3 => Some(ring.clone()),
            _ => None,
        }
    }
}

/// State of the import window.
#[derive(Default)]
pub(crate) struct ApertureImportUi {
    pub(crate) path: String,
    pub(crate) note: Option<String>,
    pub(crate) entries: Vec<ImportedAperture>,
    pub(crate) selection: Option<usize>,
    /// The file picker, shown instead of the list while it is open.
    pub(crate) browser: crate::browser::Browser,
    pub(crate) browsing: bool,
}

impl Shell {
    /// Draws the window while it is open.
    pub(crate) fn aperture_import_window(&mut self, ctx: &egui::Context) {
        let mut open = self.editors.aperture_state.import_open;
        let area = crate::window_area(&self.layout, ctx);
        let height = crate::window_height(area.height(), 360.0, 600.0);
        window_above_chrome(self.localizer.tr("aperture-import-title"))
            .open(&mut open)
            .anchor(egui::Align2::CENTER_CENTER, crate::window_center_offset(&self.layout, ctx))
            // A picker that a click on the editor would bury: it stays above
            // the windows that opened it.
            .order(egui::Order::Foreground)
            .fixed_size(egui::vec2(720.0, height))
            .collapsible(false)
            .resizable(false)
            .show(ctx, |ui| {
                let content = (height - 40.0).max(300.0);
                let body = (content - 78.0).max(130.0);
                ui.set_min_size(egui::vec2(700.0, content));
                self.import_head(ui);
                ui.add_space(4.0);
                if self.editors.aperture_state.import.browsing {
                    self.import_browse(ui);
                } else {
                    ui.scope(|ui| {
                        ui.set_min_height(body);
                        self.import_rows(ui, body);
                    });
                }
                ui.add_space(4.0);
                self.import_actions(ui);
            });
        // A button may already have closed the window this frame; the close
        // button can only close it, never reopen it.
        self.editors.aperture_state.import_open &= open;
    }

    fn import_head(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut self.editors.aperture_state.import.path)
                    .hint_text(self.localizer.tr("aperture-import-path"))
                    .desired_width(ui.available_width() - 160.0),
            );
            if ui
                .button(self.localizer.tr("aperture-import-read"))
                .clicked()
            {
                self.read_gerber_apertures();
            }
            if ui.button(self.localizer.tr("export-browse")).clicked() {
                let browsing = !self.editors.aperture_state.import.browsing;
                self.editors.aperture_state.import.browsing = browsing;
                if browsing {
                    self.editors
                        .aperture_state
                        .import
                        .browser
                        .point_at(&self.editors.aperture_state.import.path);
                }
            }
        });
    }

    /// The shared file picker, drawn in place of the list.
    fn import_browse(&mut self, ui: &mut egui::Ui) {
        let mut chosen = None;
        let theme = self.theme;
        let selected_before = self.editors.aperture_state.import.browser.selection.clone();
        egui::Frame::NONE
            .fill(theme.field())
            .stroke(egui::Stroke::new(1.0, theme.panel_stroke()))
            .corner_radius(egui::CornerRadius::same(6))
            .inner_margin(egui::Margin::same(6))
            .show(ui, |ui| {
                ui.set_height(260.0);
                ui.set_min_width(650.0);
                chosen = self.editors.aperture_state.import.browser.show(
                    ui,
                    theme,
                    crate::browser::Look {
                        localizer: &self.localizer,
                        icons: &self.icons,
                        privacy: &self.privacy,
                    },
                    false,
                    &[],
                    false,
                );
            });
        if let Some(path) = chosen {
            self.editors.aperture_state.import.path = path.to_string_lossy().to_string();
            self.editors.aperture_state.import.browsing = false;
            self.read_gerber_apertures();
        } else if self.editors.aperture_state.import.browser.selection != selected_before
            && let Some(path) = self
                .editors
                .aperture_state
                .import
                .browser
                .selection
                .first()
                .filter(|path| path.is_file())
        {
            self.editors.aperture_state.import.path = path.to_string_lossy().to_string();
        }
    }

    /// Reads the file on its own thread and keeps its apertures.
    fn read_gerber_apertures(&mut self) {
        let path = self.editors.aperture_state.import.path.clone();
        self.editors.aperture_state.import.note =
            Some(self.localizer.tr("aperture-import-reading"));
        let probe = std::path::PathBuf::from(&path);
        match self.files.io.start(move || {
            let result = etcharion_project::read_gerber_apertures(&probe);
            IoResult::Apertures {
                path: probe,
                result,
            }
        }) {
            IoStart::Started => {}
            IoStart::Busy => {
                self.editors.aperture_state.import.note = Some(self.localizer.tr("status-busy"));
            }
            IoStart::Failed(error) => {
                self.editors.aperture_state.import.note = Some(format!("read: {error}"));
            }
        }
    }

    /// Puts a finished read where the window shows it, unless it is stale.
    pub(crate) fn apply_imported(
        &mut self,
        path: &std::path::Path,
        result: Result<Vec<etcharion_project::FileAperture>, String>,
    ) {
        // The field may name another file by now; that answer is for a read
        // nobody is looking at.
        if std::path::Path::new(&self.editors.aperture_state.import.path) != path {
            return;
        }
        match result {
            Ok(apertures) => {
                let entries = apertures
                    .into_iter()
                    .map(ImportedAperture::from)
                    .collect::<Vec<_>>();
                self.editors.aperture_state.import.note = Some(if entries.is_empty() {
                    self.localizer.tr("aperture-import-empty")
                } else {
                    format!("{} {}", entries.len(), self.localizer.tr("aperture-found"))
                });
                self.editors.aperture_state.import.entries = entries;
                self.editors.aperture_state.import.selection = None;
            }
            Err(error) => {
                self.editors.aperture_state.import.note = Some(self.privacy.redact(&error))
            }
        }
    }

    /// The D-codes of the file, in a scrolling column.
    fn import_rows(&mut self, ui: &mut egui::Ui, height: f32) {
        if self.editors.aperture_state.import.entries.is_empty() {
            ui.add_space(12.0);
            ui.label(
                egui::RichText::new(self.localizer.tr("aperture-import-hint"))
                    .size(11.0)
                    .color(self.theme.text_tertiary()),
            );
            return;
        }
        let mut chosen = None;
        egui::ScrollArea::vertical()
            .id_salt("aperture-import-rows")
            .max_height(height)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                for (index, entry) in self
                    .editors
                    .aperture_state
                    .import
                    .entries
                    .iter()
                    .enumerate()
                {
                    let selected = self.editors.aperture_state.import.selection == Some(index);
                    let (rect, response) = ui.allocate_exact_size(
                        egui::vec2(ui.available_width(), 40.0),
                        egui::Sense::click(),
                    );
                    if response.clicked() {
                        chosen = Some(index);
                    }
                    self.paint_import_row(ui, rect, entry, selected);
                }
            });
        if let Some(index) = chosen {
            self.editors.aperture_state.import.selection = Some(index);
        }
    }

    fn paint_import_row(
        &self,
        ui: &egui::Ui,
        rect: egui::Rect,
        entry: &ImportedAperture,
        selected: bool,
    ) {
        let painter = ui.painter().with_clip_rect(rect);
        if selected {
            painter.rect_filled(rect, egui::CornerRadius::same(4), self.theme.row_alt());
        }
        let preview = egui::Rect::from_min_size(
            egui::pos2(rect.left() + 6.0, rect.top() + 4.0),
            egui::vec2(32.0, 32.0),
        );
        painter.rect_filled(preview, egui::CornerRadius::same(3), self.theme.field());
        paint_shape(
            &painter,
            preview.shrink(4.0),
            &entry.rings,
            if selected {
                self.theme.accent()
            } else {
                self.theme.text_secondary()
            },
        );
        painter.text(
            egui::pos2(rect.left() + 46.0, rect.center().y),
            egui::Align2::LEFT_CENTER,
            format!("D{}", entry.code),
            egui::FontId::monospace(11.0),
            if selected {
                self.theme.accent_strong()
            } else {
                self.theme.text_secondary()
            },
        );
        painter.text(
            egui::pos2(rect.left() + 100.0, rect.center().y),
            egui::Align2::LEFT_CENTER,
            super::aperture_library::shape_summary(&self.localizer, &entry.shape),
            egui::FontId::proportional(10.5),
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

    fn import_actions(&mut self, ui: &mut egui::Ui) {
        if let Some(note) = &self.editors.aperture_state.import.note {
            ui.add(
                egui::Label::new(
                    egui::RichText::new(note)
                        .size(10.5)
                        .color(self.theme.text_secondary()),
                )
                .truncate(),
            );
        }
        ui.horizontal(|ui| {
            let entry = self
                .editors
                .aperture_state
                .import
                .selection
                .and_then(|index| self.editors.aperture_state.import.entries.get(index));
            let editable = entry.and_then(ImportedAperture::single_ring);
            let shape = entry.map(|entry| entry.shape.clone());
            if ui
                .add_enabled(
                    shape.is_some(),
                    egui::Button::new(self.localizer.tr("aperture-import-add")),
                )
                .clicked()
                && let Some(shape) = shape.clone()
            {
                self.add_imported_aperture(shape);
            }
            // A macro that is really a standard pad: offer it as that shape,
            // which is the only way the editor can change it later.
            let standard = shape.as_ref().and_then(|shape| {
                etcharion_ops::recognise(shape, etcharion_ops::TOLERANCE_NM)
                    .map(|found| found.shape)
                    .filter(|standard| standard != shape)
            });
            if let Some(standard) = &standard
                && ui
                    .add(egui::Button::new(format!(
                        "{} {}",
                        self.localizer.tr("aperture-import-as"),
                        self.localizer.tr(crate::object_info::shape_key(
                            standard,
                            crate::object_info::ShapeKeys::Named,
                        ))
                    )))
                    .on_hover_text(self.localizer.tr("aperture-import-as-hint"))
                    .clicked()
            {
                self.add_imported_aperture(standard.clone());
            }
            let edit = ui
                .add_enabled(
                    editable.is_some(),
                    egui::Button::new(self.localizer.tr("aperture-import-edit")),
                )
                .on_disabled_hover_text(self.localizer.tr("aperture-import-edit-hint"));
            if edit.clicked()
                && let Some(ring) = editable
            {
                self.edit_imported_aperture(ring);
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.button(self.localizer.tr("aperture-close")).clicked() {
                    self.editors.aperture_state.import_open = false;
                }
            });
        });
    }

    /// Defines a D-code with the shape exactly as the file had it.
    fn add_imported_aperture(&mut self, shape: ApertureShape) {
        if self.panel_read_only() {
            return;
        }
        let Some(layer) = self.aperture_layer() else {
            return;
        };
        match etcharion_ops::add_aperture_definition(
            &mut self.board,
            &mut self.history,
            layer,
            shape,
        ) {
            Ok(code) => {
                self.rebuild();
                self.editors.aperture_state.import.note = Some(format!(
                    "{} D{code}",
                    self.localizer.tr("aperture-import-added")
                ));
            }
            Err(error) => self.editors.aperture_state.import.note = Some(error.to_string()),
        }
    }

    /// Adds the shape as an editable outline and opens the editor on it.
    fn edit_imported_aperture(&mut self, ring: Vec<Point>) {
        if self.panel_read_only() {
            return;
        }
        let Some(layer) = self.aperture_layer() else {
            return;
        };
        let shape = ApertureShape::Outline { points: ring };
        match etcharion_ops::add_aperture_definition(
            &mut self.board,
            &mut self.history,
            layer,
            shape.clone(),
        ) {
            Ok(code) => {
                self.rebuild();
                self.load_aperture(&Aperture { code, shape });
                // The fields were just loaded on purpose; a fresh seed would
                // replace them with the selection's aperture.
                self.editors.aperture_state.seeded = true;
                self.editors.aperture_state.import_open = false;
                self.editors.aperture_state.editor_open = true;
            }
            Err(error) => self.editors.aperture_state.import.note = Some(error.to_string()),
        }
    }
}
