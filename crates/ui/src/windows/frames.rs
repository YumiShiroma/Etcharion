//! The stencil frame on the panel, on the canvas, in the library and in the
//! export.
//!
//! A frame is tooling: it belongs to the stencil job, is drawn over the board in
//! Stencil mode only, and is written into the stencil export beside the paste.
//! Its origin is always its centre and it is placed on the stencil datum — the
//! same point the paste is exported from — so there is no command that moves or
//! turns it.
//!
//! The frame card and the library are the mockup's variant B. The library lists
//! every entry, says why a referenced file cannot be read, and imports through
//! [`etcharion_project::read_frame`] without copying the file.

use crate::frame_book::FrameEntry;
use crate::panels::layers::colour32;
use crate::view::View;
use crate::*;

/// The frame's entry in the tab and the library, kept out of the shell's field
/// list because it is one surface.
pub(crate) struct FrameUi {
    /// Whether the library window is open.
    pub(crate) open: bool,
    /// Whether the import picker is open.
    pub(crate) import_open: bool,
    /// The last import's result or refusal.
    pub(crate) note: Option<String>,
    /// Why a referenced file cannot be read, by entry id.
    pub(crate) broken: std::collections::BTreeMap<String, String>,
    /// Whether `broken` needs rebuilding before the next list.
    pub(crate) status_dirty: bool,
    /// Whether the rectangle form is unfolded.
    pub(crate) rectangle_form: bool,
    /// The rectangle form's width, height, corner and line, in millimetres.
    pub(crate) rectangular: [f64; 4],
    /// The picker the import window shows.
    pub(crate) picker: crate::browser::Browser,
    /// The entry whose drawing was read last, and the drawing or the refusal.
    ///
    /// A frame is read in place, so the cache is keyed by entry: choosing
    /// another entry reads its file, and choosing it again does not reopen the
    /// same file every frame. A rectangle is rebuilt, never read.
    loaded: Option<(String, Result<etcharion_project::FrameArtwork, String>)>,
}

impl Default for FrameUi {
    fn default() -> Self {
        Self {
            open: false,
            import_open: false,
            note: None,
            broken: std::collections::BTreeMap::new(),
            status_dirty: false,
            rectangle_form: false,
            // The owner's sheet: 737 mm square, 4 mm corner and line.
            rectangular: [737.0, 737.0, 4.0, 4.0],
            picker: crate::browser::Browser::default(),
            loaded: None,
        }
    }
}

impl FrameUi {
    /// The drawing of `entry`, reading its file only when the entry changes.
    ///
    /// # Errors
    ///
    /// Returns the reader's sentence for a referenced file that is missing,
    /// empty or not Gerber.
    pub(crate) fn artwork(
        &mut self,
        entry: &FrameEntry,
    ) -> Result<&etcharion_project::FrameArtwork, String> {
        if self.loaded.as_ref().is_none_or(|(id, _)| id != &entry.id) {
            self.loaded = Some((entry.id.clone(), entry.artwork()));
        }
        match self.loaded.as_ref().map(|(_, loaded)| loaded) {
            Some(Ok(artwork)) => Ok(artwork),
            Some(Err(error)) => Err(error.clone()),
            // Unreachable: the entry was stored just above.
            None => Err("cannot read: the frame is missing".to_owned()),
        }
    }
}

/// What a library row asked for, applied after the list stops borrowing it.
enum FrameAction {
    /// Make this frame the job's frame.
    Use(String),
    /// Remove it from the book.
    Remove(String),
    /// Open the folder of its referenced file.
    Reveal(std::path::PathBuf),
}

impl Shell {
    /// The frame the job uses: the saved choice, or the first entry.
    pub(crate) fn current_frame(&self) -> Option<FrameEntry> {
        let book = &self.ui.frame_book;
        self.layout
            .stencil_frame
            .as_deref()
            .and_then(|id| book.get(id))
            .or_else(|| book.frames.first())
            .cloned()
    }

    /// The frame's drawing with its centre on the stencil datum.
    ///
    /// This is the one placement the frame has: the datum, or Space when the
    /// stencil job has none.
    pub(crate) fn stencil_frame_layer(&mut self) -> Option<etcharion_model::Layer> {
        let entry = self.current_frame()?;
        let datum = crate::origins_ui::datum(Mode::Stencil, self.board.origins);
        let artwork = self.ui.frames.artwork(&entry).ok()?;
        Some(artwork.layer_at(datum))
    }

    /// The variant-B card above the Stencil layer list.
    pub(crate) fn stencil_frame_card(&mut self, ui: &mut egui::Ui) {
        ui.add_space(4.0);
        ui.label(
            egui::RichText::new(self.localizer.tr("panel-frame").to_uppercase())
                .size(9.5)
                .color(self.theme.text_tertiary()),
        );
        match self.current_frame() {
            Some(entry) => self.stencil_frame_chosen(ui, &entry),
            None => self.stencil_frame_empty(ui),
        }
    }

    /// The card before a frame exists: the invitation, inside the same field.
    ///
    /// The line is short and the hint wraps under it: the long sentence this
    /// replaced pushed the two actions out of the card at the panel's width,
    /// and clipped them to `Librar y…`.
    fn stencil_frame_empty(&mut self, ui: &mut egui::Ui) {
        let mut import = false;
        let mut library = false;
        egui::Frame::NONE
            .fill(self.theme.field())
            .stroke(egui::Stroke::new(1.0, self.theme.panel_stroke()))
            .corner_radius(6.0)
            .inner_margin(6)
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    let (rect, _) =
                        ui.allocate_exact_size(egui::vec2(64.0, 64.0), egui::Sense::hover());
                    self.paint_empty_frame_thumbnail(ui.painter(), rect);
                    ui.allocate_ui_with_layout(
                        egui::vec2(ui.available_width() - 104.0, 64.0),
                        egui::Layout::top_down(egui::Align::Min),
                        |ui| {
                            ui.add(
                                egui::Label::new(
                                    egui::RichText::new(self.localizer.tr("frame-no-frame"))
                                        .size(11.0)
                                        .color(self.theme.text_secondary()),
                                )
                                .truncate(),
                            );
                            ui.add(
                                egui::Label::new(
                                    egui::RichText::new(self.localizer.tr("frame-empty-hint"))
                                        .size(10.0)
                                        .color(self.theme.text_tertiary()),
                                )
                                .wrap(),
                            );
                        },
                    );
                    ui.vertical(|ui| {
                        let library_label = self.localizer.tr("frame-library-button");
                        if ui
                            .add_sized(egui::vec2(96.0, 20.0), egui::Button::new(library_label))
                            .clicked()
                        {
                            library = true;
                        }
                        let import_label = self.localizer.tr("frame-import");
                        if ui
                            .add_sized(egui::vec2(96.0, 20.0), egui::Button::new(import_label))
                            .clicked()
                        {
                            import = true;
                        }
                    });
                });
            });
        if library {
            self.open_frame_library();
        }
        if import {
            self.open_frame_import();
        }
    }

    /// The card holding the chosen frame.
    fn stencil_frame_chosen(&mut self, ui: &mut egui::Ui, entry: &FrameEntry) {
        let mut library = false;
        let mut import = false;
        let size = match entry.corner_mm() {
            Some(corner) => self.localizer.tr_args(
                "frame-card-corner",
                &[
                    ("width", format!("{:.2}", entry.width_mm())),
                    ("height", format!("{:.2}", entry.height_mm())),
                    ("corner", format!("{corner:.2}")),
                ],
            ),
            None => self.localizer.tr_args(
                "frame-card-size",
                &[
                    ("width", format!("{:.2}", entry.width_mm())),
                    ("height", format!("{:.2}", entry.height_mm())),
                ],
            ),
        };
        let state = if self.layout.show_stencil_frame {
            self.localizer.tr("frame-export-on")
        } else {
            self.localizer.tr("frame-export-off")
        };
        let origin = self.localizer.tr_args(
            "frame-origin",
            &[
                ("origin", self.localizer.tr("frame-origin-centre")),
                ("state", state),
            ],
        );
        egui::Frame::NONE
            .fill(self.theme.field())
            .stroke(egui::Stroke::new(1.0, self.theme.panel_stroke()))
            .corner_radius(6.0)
            .inner_margin(6)
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    let (rect, _) =
                        ui.allocate_exact_size(egui::vec2(64.0, 64.0), egui::Sense::hover());
                    self.paint_frame_thumbnail(ui.painter(), rect, entry);
                    ui.vertical(|ui| {
                        ui.label(egui::RichText::new(&entry.name).size(11.5));
                        ui.label(
                            egui::RichText::new(size)
                                .size(10.0)
                                .monospace()
                                .color(self.theme.text_secondary()),
                        );
                        ui.label(
                            egui::RichText::new(origin)
                                .size(10.0)
                                .color(self.theme.text_tertiary()),
                        );
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.vertical(|ui| {
                            if ui
                                .button(self.localizer.tr("frame-library-button"))
                                .clicked()
                            {
                                library = true;
                            }
                            if ui.button(self.localizer.tr("frame-import")).clicked() {
                                import = true;
                            }
                        });
                    });
                });
            });
        if library {
            self.open_frame_library();
        }
        if import {
            self.open_frame_import();
        }
    }

    /// The frame's thumbnail: its own contour, scaled, with the centre cross.
    /// The placeholder contour: a dashed edge, corner ticks and the centre
    /// cross, so the empty card already shows the shape a frame will take.
    fn paint_empty_frame_thumbnail(&mut self, painter: &egui::Painter, rect: egui::Rect) {
        painter.rect_filled(rect, 5.0, self.theme.background());
        painter.rect_stroke(
            rect,
            5.0,
            egui::Stroke::new(1.0, self.theme.panel_stroke()),
            egui::StrokeKind::Inside,
        );
        let inner = rect.shrink(10.0);
        let faint = self.theme.text_tertiary();
        let dash = 3.0;
        let mut x = inner.left();
        while x < inner.right() {
            let end = (x + dash).min(inner.right());
            painter.line_segment(
                [egui::pos2(x, inner.top()), egui::pos2(end, inner.top())],
                egui::Stroke::new(1.0, faint),
            );
            painter.line_segment(
                [
                    egui::pos2(x, inner.bottom()),
                    egui::pos2(end, inner.bottom()),
                ],
                egui::Stroke::new(1.0, faint),
            );
            x += dash * 2.0;
        }
        let mut y = inner.top();
        while y < inner.bottom() {
            let end = (y + dash).min(inner.bottom());
            painter.line_segment(
                [egui::pos2(inner.left(), y), egui::pos2(inner.left(), end)],
                egui::Stroke::new(1.0, faint),
            );
            painter.line_segment(
                [egui::pos2(inner.right(), y), egui::pos2(inner.right(), end)],
                egui::Stroke::new(1.0, faint),
            );
            y += dash * 2.0;
        }
        let centre = inner.center();
        painter.line_segment(
            [
                egui::pos2(centre.x - 6.0, centre.y),
                egui::pos2(centre.x + 6.0, centre.y),
            ],
            egui::Stroke::new(1.0, faint),
        );
        painter.line_segment(
            [
                egui::pos2(centre.x, centre.y - 6.0),
                egui::pos2(centre.x, centre.y + 6.0),
            ],
            egui::Stroke::new(1.0, faint),
        );
    }

    fn paint_frame_thumbnail(
        &mut self,
        painter: &egui::Painter,
        rect: egui::Rect,
        entry: &FrameEntry,
    ) {
        painter.rect_filled(rect, 5.0, self.theme.background());
        painter.rect_stroke(
            rect,
            5.0,
            egui::Stroke::new(1.0, self.theme.panel_stroke()),
            egui::StrokeKind::Inside,
        );
        let inner = rect.shrink(6.0);
        let colour = colour32(self.layout.stencil_frame_colours.draw);
        if let Ok(artwork) = self.ui.frames.artwork(entry) {
            paint_scaled(painter, inner, &artwork.layer, colour);
        }
        let accent = colour32(self.layout.stencil_frame_colours.flash);
        let centre = inner.center();
        painter.line_segment(
            [
                centre + egui::vec2(-6.0, 0.0),
                centre + egui::vec2(6.0, 0.0),
            ],
            egui::Stroke::new(1.0, self.theme.text_secondary()),
        );
        painter.line_segment(
            [
                centre + egui::vec2(0.0, -6.0),
                centre + egui::vec2(0.0, 6.0),
            ],
            egui::Stroke::new(1.0, self.theme.text_secondary()),
        );
        painter.circle_filled(centre, 1.6, accent);
    }

    /// Draws the frame over the canvas, in Stencil mode only.
    pub(crate) fn paint_stencil_frame(&mut self, painter: &egui::Painter, rect: egui::Rect) {
        if self.mode != Mode::Stencil || !self.layout.show_stencil_frame {
            return;
        }
        let Some(entry) = self.current_frame() else {
            return;
        };
        let datum = crate::origins_ui::datum(Mode::Stencil, self.board.origins);
        let colour = colour32(self.layout.stencil_frame_colours.draw);
        let view = View::new(*self.camera, rect, self.editors.ppp);
        if let Ok(artwork) = self.ui.frames.artwork(&entry) {
            paint_placed(painter, view, &artwork.layer, datum, colour);
        }
        // The origin marker says which point the frame is centred on.
        let centre = view.screen([datum.x.get() as f32 / 1e6, datum.y.get() as f32 / 1e6]);
        painter.line_segment(
            [
                centre + egui::vec2(-5.0, 0.0),
                centre + egui::vec2(5.0, 0.0),
            ],
            egui::Stroke::new(1.0, self.theme.accent()),
        );
        painter.line_segment(
            [
                centre + egui::vec2(0.0, -5.0),
                centre + egui::vec2(0.0, 5.0),
            ],
            egui::Stroke::new(1.0, self.theme.accent()),
        );
    }

    /// Opens the library and checks its referenced files.
    pub(crate) fn open_frame_library(&mut self) {
        self.ui.frames.open = true;
        self.ui.frames.status_dirty = true;
        // Opening the library reads the referenced files again, so an edited
        // frame is the one the next cut uses.
        self.ui.frames.loaded = None;
    }

    /// Opens the Gerber picker for an import.
    pub(crate) fn open_frame_import(&mut self) {
        if self.ui.frames.picker.dir.is_none() {
            self.ui.frames.picker.home();
        }
        self.ui.frames.import_open = true;
    }

    /// Reads a frame through the project reader and keeps its path and numbers.
    fn import_frame(&mut self, path: &std::path::Path) {
        match self.ui.frame_book.import(path) {
            Ok(imported) => {
                let note = self.localizer.tr_args(
                    "frame-imported",
                    &[
                        ("name", imported.entry.name.clone()),
                        ("width", format!("{:.2}", imported.width_mm)),
                        ("height", format!("{:.2}", imported.height_mm)),
                    ],
                );
                self.layout.stencil_frame = Some(imported.entry.id.clone());
                self.layout.show_stencil_frame = true;
                self.ui.frames.note = Some(note.clone());
                self.ui.frames.status_dirty = true;
                self.ui.frames.loaded = None;
                self.saved = Some(note);
                self.save_layout_now();
            }
            Err(error) => {
                self.ui.frames.note = Some(error.clone());
                self.saved = Some(error);
            }
        }
    }

    /// Rebuilds the reasons a referenced file cannot be read.
    fn refresh_frame_statuses(&mut self) {
        self.ui.frames.broken.clear();
        for entry in self.ui.frame_book.frames.clone() {
            if let Err(error) = entry.artwork() {
                self.ui.frames.broken.insert(entry.id, error);
            }
        }
        self.ui.frames.status_dirty = false;
    }

    /// The `Stencil frames` window: every entry, its actions and the import.
    pub(crate) fn frame_library_window(&mut self, ctx: &egui::Context) {
        if !self.ui.frames.open {
            return;
        }
        if self.ui.frames.status_dirty {
            self.refresh_frame_statuses();
        }
        let mut open = true;
        let mut action = None;
        let mut add_rectangle = false;
        let mut import = false;
        let mut close = false;
        window_above_chrome(self.localizer.tr("frame-library"))
            .open(&mut open)
            .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
            .order(egui::Order::Foreground)
            .fixed_size(egui::vec2(660.0, 430.0))
            .collapsible(false)
            .resizable(false)
            .show(ctx, |ui| {
                ui.label(
                    egui::RichText::new(self.localizer.tr("frame-library-hint"))
                        .size(9.5)
                        .monospace()
                        .color(self.theme.text_tertiary()),
                );
                ui.separator();
                let entries = self.ui.frame_book.frames.clone();
                if entries.is_empty() {
                    ui.label(
                        egui::RichText::new(self.localizer.tr("frame-library-empty"))
                            .size(11.0)
                            .color(self.theme.text_tertiary()),
                    );
                }
                egui::ScrollArea::vertical()
                    .id_salt("frame-library-rows")
                    .max_height(270.0)
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        for entry in &entries {
                            if let Some(chosen) = self.frame_library_row(ui, entry) {
                                action = Some(chosen);
                            }
                            ui.separator();
                        }
                    });
                if self.ui.frames.rectangle_form {
                    ui.horizontal(|ui| {
                        for (index, key) in [
                            (0, "frame-width"),
                            (1, "frame-height"),
                            (2, "frame-corner"),
                            (3, "frame-line"),
                        ] {
                            ui.label(egui::RichText::new(self.localizer.tr(key)).size(9.5));
                            ui.add(
                                egui::DragValue::new(&mut self.ui.frames.rectangular[index])
                                    .speed(0.5)
                                    .range(0.0..=5_000.0)
                                    .max_decimals(2)
                                    .suffix(" mm"),
                            );
                        }
                        if ui.button(self.localizer.tr("frame-add")).clicked() {
                            add_rectangle = true;
                        }
                    });
                }
                ui.separator();
                ui.horizontal(|ui| {
                    let status = self.ui.frames.note.clone().unwrap_or_else(|| {
                        self.localizer.tr_args(
                            "frame-library-count",
                            &[("count", self.ui.frame_book.frames.len().to_string())],
                        )
                    });
                    ui.label(
                        egui::RichText::new(status)
                            .size(10.0)
                            .color(self.theme.text_secondary()),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.button(self.localizer.tr("frame-close")).clicked() {
                            close = true;
                        }
                        if ui.button(self.localizer.tr("frame-import")).clicked() {
                            import = true;
                        }
                        if ui
                            .button(self.localizer.tr("frame-new-rectangle"))
                            .clicked()
                        {
                            self.ui.frames.rectangle_form = !self.ui.frames.rectangle_form;
                        }
                    });
                });
            });
        self.ui.frames.open &= open && !close;
        if let Some(action) = action {
            self.apply_frame_action(action);
        }
        if add_rectangle {
            self.add_rectangle_frame();
        }
        if import {
            self.open_frame_import();
        }
    }

    /// One library entry: icon, name, description, and its own actions.
    fn frame_library_row(&mut self, ui: &mut egui::Ui, entry: &FrameEntry) -> Option<FrameAction> {
        let broken = self.ui.frames.broken.get(&entry.id).cloned();
        let mut action = None;
        ui.horizontal(|ui| {
            let icon = match &entry.kind {
                crate::frame_book::FrameKind::Rectangle { .. } => "▭",
                crate::frame_book::FrameKind::Gerber { .. } if broken.is_some() => "!",
                crate::frame_book::FrameKind::Gerber { .. } => "⌗",
            };
            ui.label(egui::RichText::new(icon).size(12.0).monospace());
            ui.vertical(|ui| {
                let title = match &entry.kind {
                    crate::frame_book::FrameKind::Rectangle { .. } => entry.name.clone(),
                    crate::frame_book::FrameKind::Gerber { .. } => format!(
                        "{} · {:.2} × {:.2}",
                        entry.name,
                        entry.width_mm(),
                        entry.height_mm()
                    ),
                };
                let ink = if broken.is_some() {
                    self.theme.danger()
                } else {
                    self.theme.text()
                };
                ui.label(egui::RichText::new(title).size(11.0).color(ink));
                let detail = match &broken {
                    Some(error) => error.clone(),
                    None => frame_detail(&self.localizer, entry),
                };
                ui.label(
                    egui::RichText::new(detail)
                        .size(9.5)
                        .monospace()
                        .color(self.theme.text_tertiary()),
                );
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.button(self.localizer.tr("frame-remove")).clicked() {
                    action = Some(FrameAction::Remove(entry.id.clone()));
                }
                if broken.is_none()
                    && entry.path().is_some()
                    && ui.button(self.localizer.tr("frame-reveal")).clicked()
                    && let Some(path) = entry.path()
                {
                    action = Some(FrameAction::Reveal(path.to_path_buf()));
                }
                if broken.is_none() && ui.button(self.localizer.tr("frame-use")).clicked() {
                    action = Some(FrameAction::Use(entry.id.clone()));
                }
            });
        });
        action
    }

    /// Applies a library row's action once the list has stopped borrowing.
    fn apply_frame_action(&mut self, action: FrameAction) {
        match action {
            FrameAction::Use(id) => {
                self.layout.stencil_frame = Some(id);
                self.layout.show_stencil_frame = true;
                self.ui.frames.loaded = None;
                self.save_layout_now();
            }
            FrameAction::Remove(id) => match self.ui.frame_book.remove(&id) {
                Ok(()) => {
                    if self.layout.stencil_frame.as_deref() == Some(id.as_str()) {
                        self.layout.stencil_frame = None;
                    }
                    self.ui.frames.loaded = None;
                    self.ui.frames.status_dirty = true;
                    self.save_layout_now();
                }
                Err(error) => self.saved = Some(error),
            },
            FrameAction::Reveal(path) => {
                if let Err(error) = reveal(&path) {
                    self.saved = Some(
                        self.localizer
                            .tr_args("frame-reveal-failed", &[("error", error)]),
                    );
                }
            }
        }
    }

    /// Adds the rectangle the form describes; no file is involved.
    fn add_rectangle_frame(&mut self) {
        let [width, height, corner, line] = self.ui.frames.rectangular;
        let name = if (width - height).abs() < 0.005 {
            self.localizer
                .tr_args("frame-square-name", &[("side", format!("{width:.0}"))])
        } else {
            format!("{width:.0} × {height:.0}")
        };
        match self
            .ui
            .frame_book
            .add_rectangle(&name, width, height, corner, line)
        {
            Ok(entry) => {
                self.layout.stencil_frame = Some(entry.id.clone());
                self.layout.show_stencil_frame = true;
                self.ui.frames.loaded = None;
                self.save_layout_now();
            }
            Err(error) => self.saved = Some(error),
        }
    }

    /// The Gerber picker a frame import starts from.
    pub(crate) fn frame_import_window(&mut self, ctx: &egui::Context) {
        if !self.ui.frames.import_open {
            return;
        }
        let mut open = true;
        let mut chosen = None;
        window_above_chrome(self.localizer.tr("frame-import-title"))
            .open(&mut open)
            .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
            .order(egui::Order::Foreground)
            .default_width(540.0)
            .show(ctx, |ui| {
                ui.label(self.localizer.tr("frame-import-hint"));
                ui.separator();
                chosen = self.ui.frames.picker.show(
                    ui,
                    self.theme,
                    crate::browser::Look {
                        localizer: &self.localizer,
                        icons: &self.icons,
                        privacy: &self.privacy,
                    },
                    false,
                    &self.layout.recent,
                    false,
                );
            });
        match chosen {
            Some(path) => {
                self.import_frame(&path);
                self.ui.frames.import_open = false;
            }
            None if !open => self.ui.frames.import_open = false,
            None => {}
        }
    }
}

/// The line under a library entry's name.
fn frame_detail(localizer: &Localizer, entry: &FrameEntry) -> String {
    match &entry.kind {
        crate::frame_book::FrameKind::Rectangle {
            width_mm,
            height_mm,
            corner_mm,
            ..
        } => localizer.tr_args(
            "frame-rectangle-entry",
            &[
                ("width", format!("{width_mm:.2}")),
                ("height", format!("{height_mm:.2}")),
                ("corner", format!("{corner_mm:.2}")),
            ],
        ),
        crate::frame_book::FrameKind::Gerber { segments, arcs, .. } => localizer.tr_args(
            "frame-gerber-entry",
            &[
                ("segments", segments.to_string()),
                ("arcs", arcs.to_string()),
            ],
        ),
    }
}

/// Draws a layer's centrelines scaled into `rect`, centred on the layer origin.
fn paint_scaled(
    painter: &egui::Painter,
    rect: egui::Rect,
    layer: &etcharion_model::Layer,
    ink: egui::Color32,
) {
    let Some(bounds) = layer.bounds() else {
        return;
    };
    let width = bounds.width().get().max(1) as f32;
    let height = bounds.height().get().max(1) as f32;
    let scale = (rect.width() / width).min(rect.height() / height);
    let to_screen = |point: etcharion_model::Point| {
        egui::pos2(
            rect.center().x + point.x.get() as f32 * scale,
            rect.center().y - point.y.get() as f32 * scale,
        )
    };
    let stroke = egui::Stroke::new(1.2, ink);
    for object in &layer.objects {
        for pair in layer.object_points(object).windows(2) {
            painter.line_segment([to_screen(pair[0]), to_screen(pair[1])], stroke);
        }
    }
}

/// Draws a frame layer centred on `datum`, in millimetres of world space.
fn paint_placed(
    painter: &egui::Painter,
    view: View,
    layer: &etcharion_model::Layer,
    datum: Point,
    ink: egui::Color32,
) {
    let offset = [
        datum.x.get() as f64 / 1_000_000.0,
        datum.y.get() as f64 / 1_000_000.0,
    ];
    let world = |point: etcharion_model::Point| {
        [
            offset[0] + point.x.get() as f64 / 1_000_000.0,
            offset[1] + point.y.get() as f64 / 1_000_000.0,
        ]
    };
    let stroke = egui::Stroke::new(1.2, ink);
    for object in &layer.objects {
        for pair in layer.object_points(object).windows(2) {
            let from = world(pair[0]);
            let to = world(pair[1]);
            painter.line_segment(
                [
                    view.screen([from[0] as f32, from[1] as f32]),
                    view.screen([to[0] as f32, to[1] as f32]),
                ],
                stroke,
            );
        }
    }
}

/// Opens the folder that holds a referenced frame file.
fn reveal(path: &std::path::Path) -> Result<(), String> {
    let folder = path.parent().unwrap_or(path);
    #[cfg(target_os = "windows")]
    let mut command = std::process::Command::new("explorer");
    #[cfg(target_os = "macos")]
    let mut command = std::process::Command::new("open");
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    let mut command = std::process::Command::new("xdg-open");
    command
        .arg(folder)
        .spawn()
        .map(|_| ())
        .map_err(|error| format!("{}: {error}", folder.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn point(x: i64, y: i64) -> Point {
        Point::new(Nm::new(x), Nm::new(y))
    }

    #[test]
    fn the_frame_stands_on_the_stencil_datum() {
        let mut origins = Origins::default();
        let placed = point(10_000_000, -4_000_000);
        origins.set(OriginKind::Stencil, Some(placed));
        assert_eq!(
            crate::origins_ui::datum(Mode::Stencil, origins),
            origins.stencil_or_space()
        );
        assert_eq!(crate::origins_ui::datum(Mode::Stencil, origins), placed);
        let mut cleared = origins;
        cleared.set(OriginKind::Stencil, None);
        assert_eq!(
            crate::origins_ui::datum(Mode::Stencil, cleared),
            cleared.space()
        );
    }

    #[test]
    fn nothing_moves_or_turns_the_frame() {
        // The frame has no translation and no rotation command: its drawing is
        // produced by `FrameArtwork::layer_at`, which takes the datum, and this
        // module never calls an edit verb on it.
        let source = include_str!("frames.rs");
        let production = source.split("#[cfg(test)]").next().unwrap_or(source);
        assert!(!production.contains("translate"));
        assert!(!production.contains("rotate"));
        assert!(!production.contains("rotation"));
    }
}
