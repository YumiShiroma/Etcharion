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

use super::frames_art;
use super::frames_view::{self, FrameRow, RECTANGLE_DEFAULTS};
use super::stable_window::{RectForce, WindowSize, bound_content, keep_window_rect, sized_window};
use crate::frame_book::FrameEntry;
use crate::*;

/// The stable size of the Stencil frames window: the entry list, the rectangle
/// form and the footer open at 660 by 480, may be dragged down to 560 by 380 and
/// never past 980 by 700.
pub(crate) const FRAME_LIBRARY_WINDOW: WindowSize =
    WindowSize::new([660.0, 480.0], [560.0, 380.0], [980.0, 700.0]);

/// The frame's entry in the tab and the library, kept out of the shell's field
/// list because it is one surface.
pub(crate) struct FrameUi {
    /// Forces the computed rect while egui's remembered one differs.
    pub(crate) rect_force: RectForce,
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
    /// Every entry's drawing, by id, so a row and the card do not reopen a
    /// referenced file every frame.
    ///
    /// Opening the library empties it: an edited file is read again for the next
    /// cut. A rectangle is rebuilt, never read.
    loaded: std::collections::BTreeMap<String, Result<etcharion_project::FrameArtwork, String>>,
}

impl Default for FrameUi {
    fn default() -> Self {
        Self {
            rect_force: RectForce::default(),
            open: false,
            import_open: false,
            note: None,
            broken: std::collections::BTreeMap::new(),
            status_dirty: false,
            rectangle_form: false,
            rectangular: RECTANGLE_DEFAULTS,
            picker: crate::browser::Browser::default(),
            loaded: std::collections::BTreeMap::new(),
        }
    }
}

impl FrameUi {
    /// The drawing of `entry`, reading its file only the first time it is shown.
    ///
    /// # Errors
    ///
    /// Returns the reader's sentence for a referenced file that is missing,
    /// empty or not Gerber.
    pub(crate) fn artwork(
        &mut self,
        entry: &FrameEntry,
    ) -> Result<&etcharion_project::FrameArtwork, String> {
        if !self.loaded.contains_key(&entry.id) {
            self.loaded.insert(entry.id.clone(), entry.artwork());
        }
        match self.loaded.get(&entry.id) {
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

/// The decisions one frame of the library window hands back to the caller.
/// What the card's action column reported this frame.
#[derive(Default)]
struct FrameChoice {
    library: bool,
    import: bool,
    put_aside: bool,
}

struct FrameWindow<'a> {
    action: &'a mut Option<FrameAction>,
    add_rectangle: &'a mut bool,
    import: &'a mut bool,
    close: &'a mut bool,
    put_aside: &'a mut bool,
}

impl Shell {
    /// The frame the job uses: the chosen entry, or none.
    ///
    /// A frame is used only while the layout names it. Putting it aside leaves
    /// the entry in the library and clears the name, so the canvas and the
    /// export stop drawing it without the book changing.
    pub(crate) fn current_frame(&self) -> Option<FrameEntry> {
        let book = &self.ui.frame_book;
        self.layout
            .stencil_frame
            .as_deref()
            .and_then(|id| book.get(id))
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
                .size(10.5)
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
                                        .size(10.5)
                                        .color(self.theme.text_tertiary()),
                                )
                                .wrap(),
                            );
                        },
                    );
                    let actions = 96.0;
                    ui.add_space((ui.available_width() - actions).max(0.0));
                    let stroke = egui::Stroke::new(1.0, self.theme.panel_stroke());
                    ui.allocate_ui_with_layout(
                        egui::vec2(actions, 64.0),
                        egui::Layout::top_down(egui::Align::Max),
                        |ui| {
                            let library_label = self.localizer.tr("frame-library-button");
                            if crate::widgets::bordered_button_sized(
                                ui,
                                egui::vec2(actions, 22.0),
                                egui::Button::new(egui::RichText::new(library_label).size(10.5)),
                                stroke,
                                4,
                            )
                            .clicked()
                            {
                                library = true;
                            }
                            let import_label = self.localizer.tr("frame-import");
                            if crate::widgets::bordered_button_sized(
                                ui,
                                egui::vec2(actions, 22.0),
                                egui::Button::new(egui::RichText::new(import_label).size(10.5)),
                                stroke,
                                4,
                            )
                            .clicked()
                            {
                                import = true;
                            }
                        },
                    );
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
        let mut choice = FrameChoice::default();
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
                    self.frame_card_text(ui, entry, &size, &origin);
                    choice = self.frame_card_actions(ui);
                });
            });
        if choice.library {
            self.open_frame_library();
        }
        if choice.import {
            self.open_frame_import();
        }
        if choice.put_aside {
            self.put_frame_aside(&entry.name);
        }
    }

    /// The chosen frame's lines: name, size, origin and the eye note.
    ///
    /// The column takes what the thumbnail and the actions leave, and every
    /// line elides: a line that grew with its sentence pushed the buttons out
    /// of the card.
    fn frame_card_text(&mut self, ui: &mut egui::Ui, entry: &FrameEntry, size: &str, origin: &str) {
        let text_width = (ui.available_width() - 104.0).max(80.0);
        ui.allocate_ui_with_layout(
            egui::vec2(text_width, 76.0),
            egui::Layout::top_down(egui::Align::Min),
            |ui| {
                ui.add(egui::Label::new(egui::RichText::new(&entry.name).size(11.5)).truncate());
                ui.add(
                    egui::Label::new(
                        egui::RichText::new(size)
                            .size(10.5)
                            .monospace()
                            .color(self.theme.text_secondary()),
                    )
                    .truncate(),
                );
                ui.add(
                    egui::Label::new(
                        egui::RichText::new(origin)
                            .size(10.5)
                            .color(self.theme.text_tertiary()),
                    )
                    .truncate(),
                );
                ui.add(
                    egui::Label::new(
                        egui::RichText::new(self.localizer.tr("frame-eye-hint"))
                            .size(10.5)
                            .color(self.theme.text_tertiary()),
                    )
                    .truncate(),
                );
            },
        );
    }

    /// The card's action column, on the card's right edge.
    fn frame_card_actions(&mut self, ui: &mut egui::Ui) -> FrameChoice {
        let actions = 96.0;
        let mut choice = FrameChoice::default();
        ui.add_space((ui.available_width() - actions).max(0.0));
        let stroke = egui::Stroke::new(1.0, self.theme.panel_stroke());
        ui.allocate_ui_with_layout(
            egui::vec2(actions, 76.0),
            egui::Layout::top_down(egui::Align::Max),
            |ui| {
                let aside_label = self.localizer.tr("frame-put-aside-short");
                if crate::widgets::bordered_button_sized(
                    ui,
                    egui::vec2(actions, 22.0),
                    egui::Button::new(egui::RichText::new(aside_label).size(10.5)),
                    stroke,
                    4,
                )
                .on_hover_text(self.localizer.tr("frame-put-aside-hint"))
                .clicked()
                {
                    choice.put_aside = true;
                }
                let library_label = self.localizer.tr("frame-library-button");
                if crate::widgets::bordered_button_sized(
                    ui,
                    egui::vec2(actions, 22.0),
                    egui::Button::new(egui::RichText::new(library_label).size(10.5)),
                    stroke,
                    4,
                )
                .clicked()
                {
                    choice.library = true;
                }
                let import_label = self.localizer.tr("frame-import");
                if crate::widgets::bordered_button_sized(
                    ui,
                    egui::vec2(actions, 22.0),
                    egui::Button::new(egui::RichText::new(import_label).size(10.5)),
                    stroke,
                    4,
                )
                .clicked()
                {
                    choice.import = true;
                }
            },
        );
        choice
    }

    /// The colours a thumbnail uses, with the accent border of a chosen entry.
    pub(crate) fn open_frame_library(&mut self) {
        self.ui.frames.open = true;
        self.ui.frames.status_dirty = true;
        // Opening the library reads the referenced files again, so an edited
        // frame is the one the next cut uses.
        self.ui.frames.loaded.clear();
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
                self.ui.frames.loaded.clear();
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
        // A row is marked from the layout's choice, so an entry whose file is
        // broken is still the chosen one.
        let chosen = self.current_frame().map(|entry| entry.id);
        let mut open = true;
        let mut action = None;
        let mut add_rectangle = false;
        let mut import = false;
        let mut close = false;
        let mut put_aside = false;
        let screen = crate::window_area(&self.layout, ctx);
        let target =
            FRAME_LIBRARY_WINDOW.open_rect(self.layout.windows.get("frames").copied(), screen);
        let forcing = self.ui.frames.rect_force.step(open, target);
        let shown = sized_window(
            self.localizer.tr("frame-library"),
            "frames",
            FRAME_LIBRARY_WINDOW,
            target,
            forcing,
        )
        .collapsible(false)
        .open(&mut open)
        .show(ctx, |ui| {
            bound_content(ui, target);
            self.frame_library_body(
                ui,
                chosen.as_deref(),
                &mut FrameWindow {
                    action: &mut action,
                    add_rectangle: &mut add_rectangle,
                    import: &mut import,
                    close: &mut close,
                    put_aside: &mut put_aside,
                },
            )
        });
        let keep = keep_window_rect(
            &mut self.ui.frames.rect_force,
            FRAME_LIBRARY_WINDOW,
            window_rect(&shown),
            target,
            forcing,
            screen,
        );
        if self.layout.windows.get("frames") != Some(&keep) {
            self.layout.windows.insert("frames".to_owned(), keep);
        }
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
        if put_aside && let Some(name) = self.current_frame().map(|entry| entry.name) {
            self.put_frame_aside(&name);
        }
    }

    /// The window's body, so the window function stays one screen long.
    fn frame_library_body(
        &mut self,
        ui: &mut egui::Ui,
        chosen: Option<&str>,
        out: &mut FrameWindow<'_>,
    ) {
        ui.label(
            egui::RichText::new(self.localizer.tr("frame-library-hint"))
                .size(10.5)
                .monospace()
                .color(self.theme.text_tertiary()),
        );
        ui.separator();
        let entries = self.ui.frame_book.frames.clone();
        let rows_height = if self.ui.frames.rectangle_form {
            160.0
        } else {
            270.0
        };
        if entries.is_empty() {
            let title = self.localizer.tr("frame-library-empty");
            let body = self.localizer.tr("frame-library-empty-body");
            let height = if self.ui.frames.rectangle_form {
                150.0
            } else {
                (ui.available_height() - 64.0).max(160.0)
            };
            crate::ui_kit::empty_state(ui, self.theme, &title, &body, height, None);
        } else {
            egui::ScrollArea::vertical()
                .id_salt("frame-library-rows")
                .max_height(rows_height)
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    for entry in &entries {
                        let row = FrameRow::of(entry, chosen, &self.ui.frames.broken);
                        if let Some(chosen) = self.frame_library_row(ui, entry, &row) {
                            *out.action = Some(chosen);
                        }
                        ui.separator();
                    }
                });
        }
        if self.ui.frames.rectangle_form {
            let (add, cancel) = self.rectangle_form_card(ui);
            *out.add_rectangle |= add;
            if cancel {
                self.ui.frames.rectangle_form = false;
            }
        }
        ui.separator();
        self.frame_library_footer(ui, out);
    }

    /// The rectangle form as a card: four labelled millimetre fields and the
    /// two buttons that close it.
    fn rectangle_form_card(&mut self, ui: &mut egui::Ui) -> (bool, bool) {
        let mut add = false;
        let mut cancel = false;
        egui::Frame::NONE
            .fill(self.theme.field())
            .stroke(egui::Stroke::new(1.0, self.theme.panel_stroke()))
            .corner_radius(6.0)
            .inner_margin(8)
            .show(ui, |ui| {
                ui.label(
                    egui::RichText::new(self.localizer.tr("frame-new-rectangle").to_uppercase())
                        .size(10.5)
                        .color(self.theme.text_tertiary()),
                );
                egui::Grid::new("frame-rectangle-fields")
                    .num_columns(2)
                    .spacing([18.0, 4.0])
                    .show(ui, |ui| {
                        for (index, key) in [
                            (0, "frame-width"),
                            (1, "frame-height"),
                            (2, "frame-corner"),
                            (3, "frame-line"),
                        ] {
                            ui.horizontal(|ui| {
                                ui.label(
                                    egui::RichText::new(self.localizer.tr(key))
                                        .size(10.5)
                                        .color(self.theme.text_secondary()),
                                );
                                ui.add(
                                    egui::DragValue::new(&mut self.ui.frames.rectangular[index])
                                        .speed(0.5)
                                        .range(0.0..=5_000.0)
                                        .max_decimals(2)
                                        .suffix(" mm"),
                                );
                            });
                            if index % 2 == 1 {
                                ui.end_row();
                            }
                        }
                    });
                ui.horizontal(|ui| {
                    if ui
                        .add_sized(
                            egui::vec2(72.0, 24.0),
                            egui::Button::new(self.localizer.tr("frame-add")),
                        )
                        .clicked()
                    {
                        add = true;
                    }
                    if ui
                        .add_sized(
                            egui::vec2(72.0, 24.0),
                            egui::Button::new(self.localizer.tr("cancel")),
                        )
                        .clicked()
                    {
                        cancel = true;
                    }
                });
            });
        (add, cancel)
    }

    /// The status sentence and the library's actions.
    fn frame_library_footer(&mut self, ui: &mut egui::Ui, out: &mut FrameWindow<'_>) {
        ui.horizontal(|ui| {
            let status = self.ui.frames.note.clone().unwrap_or_else(|| {
                self.localizer.tr_args(
                    "frame-library-count",
                    &[("count", self.ui.frame_book.frames.len().to_string())],
                )
            });
            ui.add(
                egui::Label::new(
                    egui::RichText::new(status)
                        .size(10.5)
                        .color(self.theme.text_secondary()),
                )
                .truncate(),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.button(self.localizer.tr("frame-close")).clicked() {
                    *out.close = true;
                }
                if ui.button(self.localizer.tr("frame-import")).clicked() {
                    *out.import = true;
                }
                if ui
                    .button(self.localizer.tr("frame-new-rectangle"))
                    .clicked()
                {
                    self.ui.frames.rectangle_form = true;
                    self.ui.frames.rectangular = RECTANGLE_DEFAULTS;
                }
                let chosen = self.current_frame().is_some();
                if ui
                    .add_enabled(
                        chosen,
                        egui::Button::new(self.localizer.tr("frame-put-aside")),
                    )
                    .on_hover_text(self.localizer.tr("frame-put-aside-hint"))
                    .clicked()
                {
                    *out.put_aside = true;
                }
            });
        });
    }

    /// One library entry: its own preview, name, description and actions.
    fn frame_library_row(
        &mut self,
        ui: &mut egui::Ui,
        entry: &FrameEntry,
        row: &FrameRow,
    ) -> Option<FrameAction> {
        let mut action = None;
        ui.horizontal(|ui| {
            let (rect, _) = ui.allocate_exact_size(egui::vec2(40.0, 40.0), egui::Sense::hover());
            let ink = self.frame_ink(row.chosen, row.broken.is_some());
            let artwork = self.ui.frames.artwork(entry).ok();
            match artwork {
                Some(artwork) => {
                    frames_art::paint_thumbnail(ui.painter(), rect, Some(&artwork.layer), &ink);
                }
                None => {
                    frames_art::paint_placeholder(ui.painter(), rect, &ink);
                }
            }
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
                let ink = if row.broken.is_some() {
                    self.theme.danger()
                } else {
                    self.theme.text()
                };
                ui.horizontal(|ui| {
                    if row.chosen {
                        let (dot, _) =
                            ui.allocate_exact_size(egui::vec2(6.0, 6.0), egui::Sense::hover());
                        ui.painter()
                            .circle_filled(dot.center(), 3.0, self.theme.accent());
                    }
                    ui.label(egui::RichText::new(title).size(11.0).color(ink));
                });
                let detail = match &row.broken {
                    Some(error) => error.clone(),
                    None => frame_detail(&self.localizer, entry),
                };
                ui.label(egui::RichText::new(detail).size(10.5).monospace().color(
                    if row.broken.is_some() {
                        self.theme.danger()
                    } else {
                        self.theme.text_tertiary()
                    },
                ));
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.button(self.localizer.tr("frame-remove")).clicked() {
                    action = Some(FrameAction::Remove(entry.id.clone()));
                }
                if row.can_use()
                    && entry.path().is_some()
                    && ui.button(self.localizer.tr("frame-reveal")).clicked()
                    && let Some(path) = entry.path()
                {
                    action = Some(FrameAction::Reveal(path.to_path_buf()));
                }
                if ui
                    .add_enabled(
                        row.can_use(),
                        egui::Button::new(self.localizer.tr("frame-use")),
                    )
                    .clicked()
                {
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
                if frames_view::choose(&mut self.layout.stencil_frame, &id) {
                    self.layout.show_stencil_frame = true;
                    self.ui.frames.loaded.clear();
                    self.save_layout_now();
                }
            }
            FrameAction::Remove(id) => match self.ui.frame_book.remove(&id) {
                Ok(()) => {
                    frames_view::removed(&mut self.layout.stencil_frame, &id);
                    self.ui.frames.loaded.clear();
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

    /// Puts the chosen frame aside: the canvas, the export and the layer row
    /// stop using it, while the entry stays in the library.
    fn put_frame_aside(&mut self, name: &str) {
        if frames_view::put_aside(&mut self.layout.stencil_frame).is_none() {
            return;
        }
        let note = self
            .localizer
            .tr_args("frame-put-aside-done", &[("name", name.to_owned())]);
        self.ui.frames.note = Some(note.clone());
        self.saved = Some(note);
        self.save_layout_now();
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
                self.ui.frames.rectangle_form = false;
                self.ui.frames.loaded.clear();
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
            .anchor(
                egui::Align2::CENTER_CENTER,
                crate::window_center_offset(&self.layout, ctx),
            )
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
            origins.stencil_or_grid()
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

    #[test]
    fn the_rectangle_form_starts_at_the_owners_sheet() {
        let frame_ui = FrameUi::default();
        assert_eq!(frame_ui.rectangular, RECTANGLE_DEFAULTS);
        assert_eq!(frame_ui.rectangular, [737.0, 737.0, 1.0, 1.0]);
    }

    #[test]
    fn a_rectangle_added_from_the_form_validates() {
        let form = FrameUi::default();
        let [width, height, corner, line] = form.rectangular;
        let mut book = crate::frame_book::FrameBook::default();
        let entry = book
            .add_rectangle_to("737 square", width, height, corner, line, None)
            .expect("a book with no file has no write to refuse");
        assert_eq!(book.frames.len(), 1);
        let artwork = entry.artwork().expect("the rectangle validates");
        assert!((artwork.width_mm - 737.0).abs() < 1e-9);
        assert!((artwork.height_mm - 737.0).abs() < 1e-9);
        assert_eq!(artwork.arcs, 4, "a 1 mm corner is four arcs");
    }
}
