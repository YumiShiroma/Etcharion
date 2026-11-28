//! The file browser shared by the open and import dialogs.
//!
//! A native picker would mean another dependency and a different look per
//! platform. The list follows the layer table's language: a header of quiet
//! labels, striped rows and a filled accent row for the selection. The open and
//! import dialogs filter by name; the save card keeps folders and existing
//! `.etchio` files, and chooses a folder with one click.

use super::*;

use crate::icons::{Icon, IconPack};
use crate::places::Volume;

/// One directory entry as the list shows it.
#[derive(Clone, Debug)]
struct Entry {
    name: String,
    path: std::path::PathBuf,
    folder: bool,
    size: u64,
    modified: Option<std::time::SystemTime>,
}

/// What a click in the save browser asked for.
#[derive(Clone, Debug)]
pub(crate) enum SaveChoice {
    /// A folder was chosen as the destination.
    Folder(std::path::PathBuf),
    /// An existing `.etchio` file was clicked.
    Project(std::path::PathBuf),
    /// A folder was opened, so the destination follows it.
    Navigate(std::path::PathBuf),
}

/// How many folders a browser keeps as jump targets.
const HISTORY_LIMIT: usize = 6;

/// The copy and drawings a browser needs besides the theme.
#[derive(Clone, Copy)]
pub(crate) struct Look<'a> {
    /// Localised labels.
    pub(crate) localizer: &'a etcharion_i18n::Localizer,
    /// The icon pack in force.
    pub(crate) icons: &'a IconPack,
    /// The folders this session may not remember.
    pub(crate) privacy: &'a crate::privacy::Privacy,
}

/// Browsing state for one dialog.
#[derive(Debug, Default)]
pub(crate) struct Browser {
    /// Directory on screen.
    pub(crate) dir: Option<std::path::PathBuf>,
    /// Folders shown before this one, newest first.
    pub(crate) history: Vec<std::path::PathBuf>,
    /// Files selected in multi-select mode.
    pub(crate) selection: Vec<std::path::PathBuf>,
    /// Name filter.
    query: String,
    /// The last folder read, and everything it held.
    loaded: Option<(std::path::PathBuf, Vec<Entry>)>,
    /// A folder being read on its own thread.
    loading: Option<(std::path::PathBuf, crossbeam_channel::Receiver<Vec<Entry>>)>,
    /// The places list on screen: the root and the mounted volumes, or `None`
    /// when a folder is.
    places: Option<Vec<Volume>>,
    /// When set, only files with one of these lowercase extensions are shown.
    suffixes: Option<Vec<String>>,
}

/// Where the up button goes from `dir`.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Up {
    /// The folder above.
    Folder(std::path::PathBuf),
    /// A volume root: there is no useful parent, so offer the places instead.
    Places,
}

/// The drive roots for the letters the probe found, in letter order.
///
/// The probe is separate so the state machine is a pure function: a test
/// supplies the letters instead of depending on which drives exist.
#[cfg_attr(not(windows), allow(dead_code))]
fn drive_roots(probed: impl IntoIterator<Item = char>) -> Vec<std::path::PathBuf> {
    probed
        .into_iter()
        .filter(|letter| letter.is_ascii_alphabetic())
        .map(|letter| std::path::PathBuf::from(format!("{}:\\", letter.to_ascii_uppercase())))
        .collect()
}

/// What the up button does at `dir`.
fn up_target(dir: &std::path::Path) -> Up {
    if dir.parent().is_none() {
        return Up::Places;
    }
    dir.parent()
        .map_or(Up::Places, |parent| Up::Folder(parent.to_path_buf()))
}

/// Probes `A:` through `Z:`; a letter is a drive when its root is a folder.
#[cfg(windows)]
fn probed_drives() -> Vec<std::path::PathBuf> {
    drive_roots(('A'..='Z').filter(|letter| std::path::Path::new(&format!("{letter}:\\")).is_dir()))
}

/// Every entry point this system offers, in one model.
fn all_volumes() -> Vec<Volume> {
    #[cfg(windows)]
    {
        crate::places::drive_volumes(probed_drives())
    }
    #[cfg(not(windows))]
    {
        crate::places::system_volumes()
    }
}

impl Browser {
    /// Empties the name filter.
    pub(crate) fn clear_search(&mut self) {
        self.query.clear();
    }

    /// Restricts the list to files with these extensions, or shows every file
    /// when `None`. The picker for a netlist uses it; the open and import
    /// dialogs leave it unset.
    pub(crate) fn set_suffixes(&mut self, suffixes: Option<&[&str]>) {
        self.suffixes = suffixes.map(|list| {
            list.iter()
                .map(|suffix| suffix.trim_start_matches('.').to_ascii_lowercase())
                .collect()
        });
    }

    /// Drops files whose extension is not one the caller asked for.
    fn keep_suffixes(&self, entries: Vec<Entry>) -> Vec<Entry> {
        let Some(suffixes) = &self.suffixes else {
            return entries;
        };
        entries
            .into_iter()
            .filter(|entry| {
                entry.folder
                    || entry
                        .path
                        .extension()
                        .and_then(|extension| extension.to_str())
                        .is_some_and(|extension| {
                            suffixes
                                .iter()
                                .any(|suffix| suffix.eq_ignore_ascii_case(extension))
                        })
            })
            .collect()
    }

    /// Points at the home directory.
    pub(crate) fn home(&mut self) {
        self.dir = std::env::var_os("HOME")
            .or_else(|| std::env::var_os("USERPROFILE"))
            .map(std::path::PathBuf::from);
        self.places = None;
    }

    /// Points at the folder of `path`, or at home when it is empty.
    pub(crate) fn point_at(&mut self, path: &str) {
        let path = std::path::PathBuf::from(path);
        self.dir = Some(path.clone())
            .filter(|path| path.is_dir())
            .or_else(|| path.parent().map(std::path::Path::to_path_buf))
            .filter(|path| path.is_dir())
            .or_else(crate::layout::home_folder);
        self.places = None;
        self.selection.clear();
    }

    /// Shows `dir` and leaves the places list, if it was open.
    fn go_to(&mut self, dir: std::path::PathBuf) {
        self.dir = Some(dir);
        self.places = None;
    }

    /// Draws the places list and returns the path that was clicked.
    fn place_rows(
        &mut self,
        ui: &mut egui::Ui,
        theme: Theme,
        look: Look<'_>,
    ) -> Option<std::path::PathBuf> {
        let volumes = self.places.clone()?;
        let mut picked = None;
        egui::ScrollArea::vertical()
            .id_salt("browser-places")
            .max_height((ui.available_height() - 4.0).clamp(80.0, 260.0))
            .auto_shrink([false, false])
            .show(ui, |ui| {
                if let Some(home) = crate::layout::home_folder() {
                    let label = look.localizer.tr("browser-home");
                    let detail = home.display().to_string();
                    if self
                        .place_row(ui, theme, look.icons, &label, &detail)
                        .clicked()
                    {
                        picked = Some(home);
                    }
                }
                for volume in volumes {
                    if self
                        .place_row(ui, theme, look.icons, &volume.label, &volume.detail)
                        .clicked()
                    {
                        picked = Some(volume.path);
                    }
                }
            });
        picked
    }

    /// One place row: the drive glyph, a clipped label and the device on hover.
    fn place_row(
        &self,
        ui: &mut egui::Ui,
        theme: Theme,
        icons: &IconPack,
        label: &str,
        detail: &str,
    ) -> egui::Response {
        let width = (ui.available_width() - 2.0).max(200.0);
        let (rect, response) =
            ui.allocate_exact_size(egui::vec2(width, 20.0), egui::Sense::click());
        let painter = ui.painter_at(rect);
        if response.hovered() {
            painter.rect_filled(rect, egui::CornerRadius::same(3), theme.hover());
        }
        let icon = egui::Rect::from_min_size(
            rect.left_top() + egui::vec2(8.0, 5.0),
            egui::vec2(10.0, 10.0),
        );
        icons
            .image(ui.ctx(), Icon::Drive)
            .fit_to_exact_size(egui::vec2(11.0, 11.0))
            .tint(theme.text_secondary())
            .paint_at(ui, icon);
        // A long label is clipped instead of widening the dialog.
        let name_rect = egui::Rect::from_min_max(
            egui::pos2(rect.left() + 24.0, rect.top()),
            egui::pos2(rect.right() - 6.0, rect.bottom()),
        );
        painter.with_clip_rect(name_rect).text(
            egui::pos2(rect.left() + 24.0, rect.center().y),
            egui::Align2::LEFT_CENTER,
            label,
            egui::FontId::proportional(11.0),
            theme.text(),
        );
        if detail.is_empty() {
            response
        } else {
            response.on_hover_text(detail)
        }
    }

    /// Records the folder `dir` as shown, keeping the newest first.
    fn visit(&mut self, dir: &std::path::Path, privacy: &crate::privacy::Privacy) {
        if privacy.covers(dir) || self.history.first().is_some_and(|seen| seen == dir) {
            return;
        }
        self.history.retain(|seen| seen != dir);
        self.history.insert(0, dir.to_path_buf());
        self.history.truncate(HISTORY_LIMIT);
    }

    /// Folders worth offering as a jump: the ones shown before this one,
    /// newest first, skipping any that has since been removed.
    pub(crate) fn recent_folders(
        &self,
        limit: usize,
        privacy: &crate::privacy::Privacy,
    ) -> Vec<std::path::PathBuf> {
        self.history
            .iter()
            .filter(|dir| Some(*dir) != self.dir.as_ref() && dir.is_dir() && !privacy.covers(dir))
            .take(limit)
            .cloned()
            .collect()
    }

    /// Shows the browser. A click on a file is returned in single mode.
    pub(crate) fn show(
        &mut self,
        ui: &mut egui::Ui,
        theme: Theme,
        look: Look<'_>,
        multi: bool,
        recent: &[String],
        allow_folder: bool,
    ) -> Option<std::path::PathBuf> {
        let dir = self.dir.clone()?;
        self.visit(&dir, look.privacy);
        let folder_label = allow_folder.then(|| look.localizer.tr("import-use-folder"));
        if self.breadcrumb(ui, theme, look.localizer, &dir, folder_label.as_deref()) {
            self.selection = vec![dir.clone()];
        }
        if self.places.is_some() {
            if let Some(path) = self.place_rows(ui, theme, look) {
                self.go_to(path);
            }
            return None;
        }
        self.search_row(ui, look.localizer);
        self.recent_row(ui, theme, look.localizer, recent, look.privacy);
        let entries = self.entries(&dir);
        let entries = self.keep_suffixes(entries);
        if self.is_loading() {
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_millis(100));
        }
        let folders = entries.iter().filter(|entry| entry.folder).count();
        let files = entries.len() - folders;
        ui.label(
            egui::RichText::new(format!(
                "{}: {folders} · {}: {files}",
                look.localizer.tr("browser-folders"),
                look.localizer.tr("browser-files")
            ))
            .size(9.5)
            .color(theme.text_tertiary()),
        );
        let mut picked = None;
        let toggle = ui.input(|input| input.modifiers.command);
        egui::ScrollArea::vertical()
            .id_salt("browser-list")
            .max_height((ui.available_height() - 4.0).clamp(80.0, 260.0))
            .auto_shrink([false, false])
            .show(ui, |ui| {
                self.header(ui, theme, look.localizer);
                for entry in entries {
                    let selected = !entry.folder && self.selection.contains(&entry.path);
                    if self
                        .row(ui, theme, look.localizer, &entry, selected)
                        .clicked()
                    {
                        if entry.folder {
                            self.go_to(entry.path.clone());
                        } else if multi {
                            if let Some(position) =
                                self.selection.iter().position(|path| path == &entry.path)
                            {
                                if toggle {
                                    self.selection.remove(position);
                                } else {
                                    self.selection = vec![entry.path.clone()];
                                }
                            } else if toggle {
                                self.selection.push(entry.path.clone());
                            } else {
                                self.selection = vec![entry.path.clone()];
                            }
                        } else {
                            picked = Some(entry.path.clone());
                        }
                    }
                }
            });
        picked
    }

    /// Draws the save list: folders and existing projects only.
    ///
    /// A single click chooses a folder as the destination; a double click opens
    /// it. A project row fills the name instead of starting a write.
    pub(crate) fn show_save(
        &mut self,
        ui: &mut egui::Ui,
        theme: Theme,
        look: Look<'_>,
        selected: &std::path::Path,
        target: &std::path::Path,
    ) -> Option<SaveChoice> {
        let dir = self.dir.clone()?;
        if self.places.is_some() {
            if let Some(path) = self.place_rows(ui, theme, look) {
                self.go_to(path.clone());
                return Some(SaveChoice::Navigate(path));
            }
            return None;
        }
        self.search_row(ui, look.localizer);
        let entries = self
            .entries(&dir)
            .into_iter()
            .filter(|entry| entry.folder || crate::files::is_project_file(&entry.path))
            .collect::<Vec<_>>();
        if self.is_loading() {
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_millis(100));
        }
        let folders = entries.iter().filter(|entry| entry.folder).count();
        let files = entries.len() - folders;
        ui.label(
            egui::RichText::new(format!(
                "{}: {folders} · {}: {files}",
                look.localizer.tr("browser-folders"),
                look.localizer.tr("browser-files")
            ))
            .size(9.5)
            .color(theme.text_tertiary()),
        );
        let mut choice = None;
        egui::ScrollArea::vertical()
            .id_salt("save-browser-list")
            .max_height((ui.available_height() - 4.0).clamp(80.0, 220.0))
            .auto_shrink([false, false])
            .show(ui, |ui| {
                self.header(ui, theme, look.localizer);
                for entry in entries {
                    let highlighted = if entry.folder {
                        entry.path == selected
                    } else {
                        entry.path == target
                    };
                    let response = self.row(ui, theme, look.localizer, &entry, highlighted);
                    if entry.folder {
                        if response.double_clicked() {
                            self.go_to(entry.path.clone());
                            choice = Some(SaveChoice::Navigate(entry.path.clone()));
                        } else if response.clicked() {
                            choice = Some(SaveChoice::Folder(entry.path.clone()));
                        }
                    } else if response.clicked() {
                        choice = Some(SaveChoice::Project(entry.path.clone()));
                    }
                }
            });
        choice
    }

    /// Up button, clickable path segments and one trailing action.
    ///
    /// Returns whether the trailing button was clicked.
    pub(crate) fn breadcrumb(
        &mut self,
        ui: &mut egui::Ui,
        theme: Theme,
        localizer: &etcharion_i18n::Localizer,
        dir: &std::path::Path,
        trailing: Option<&str>,
    ) -> bool {
        let mut trailing_clicked = false;
        let mut up_clicked = false;
        ui.horizontal(|ui| {
            let arrow = crate::fonts::arrow_up();
            let up = if arrow.is_empty() {
                localizer.tr("browser-up")
            } else {
                format!("{arrow} {}", localizer.tr("browser-up"))
            };
            up_clicked = ui
                .button(up)
                .on_hover_text(localizer.tr("browser-parent"))
                .clicked();
            if let Some(label) = trailing {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    trailing_clicked = ui.button(label).clicked();
                });
            }
        });
        if up_clicked {
            let volumes = all_volumes();
            let at_volume = volumes.iter().any(|volume| volume.path == dir);
            match up_target(dir) {
                Up::Places => self.places = Some(volumes),
                Up::Folder(_) if at_volume => self.places = Some(volumes),
                Up::Folder(parent) => self.go_to(parent),
            }
        }
        // The path gets a row of its own: a long one used to run under the
        // folder button.
        let mut jump = None;
        ui.horizontal_wrapped(|ui| {
            let ancestors = dir.ancestors().collect::<Vec<_>>();
            for ancestor in ancestors.into_iter().rev() {
                let name = ancestor.file_name().map_or_else(
                    || {
                        if cfg!(windows) && ancestor.parent().is_none() {
                            ancestor.display().to_string()
                        } else {
                            "/".to_owned()
                        }
                    },
                    |name| name.to_string_lossy().to_string(),
                );
                if ui
                    .selectable_label(
                        ancestor == dir,
                        egui::RichText::new(name)
                            .size(10.0)
                            .color(if ancestor == dir {
                                theme.text()
                            } else {
                                theme.text_tertiary()
                            }),
                    )
                    .clicked()
                {
                    jump = Some(ancestor.to_path_buf());
                }
                if ancestor != dir && ancestor.parent().is_some() {
                    ui.label(
                        egui::RichText::new("/")
                            .size(10.0)
                            .color(theme.text_tertiary()),
                    );
                }
            }
        });
        if let Some(path) = jump {
            self.go_to(path);
        }
        trailing_clicked
    }

    /// The name filter.
    fn search_row(&mut self, ui: &mut egui::Ui, localizer: &etcharion_i18n::Localizer) {
        ui.horizontal(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut self.query)
                    .hint_text(localizer.tr("browser-filter"))
                    .desired_width((ui.available_width() - 8.0).max(120.0)),
            );
        });
    }

    /// The recent paths, one click away.
    fn recent_row(
        &mut self,
        ui: &mut egui::Ui,
        theme: Theme,
        localizer: &etcharion_i18n::Localizer,
        recent: &[String],
        privacy: &crate::privacy::Privacy,
    ) {
        if recent.is_empty() {
            return;
        }
        ui.horizontal_wrapped(|ui| {
            ui.label(
                egui::RichText::new(localizer.tr("browser-recent"))
                    .size(9.0)
                    .color(theme.text_tertiary()),
            );
            for path in recent.iter().take(5) {
                let path = std::path::Path::new(path);
                if privacy.covers(path) {
                    continue;
                }
                let name = path.file_name().map_or_else(
                    || path.display().to_string(),
                    |name| name.to_string_lossy().to_string(),
                );
                if ui
                    .selectable_label(false, egui::RichText::new(name).size(10.0))
                    .on_hover_text(path.display().to_string())
                    .clicked()
                {
                    if path.is_dir() {
                        self.go_to(path.to_path_buf());
                    } else {
                        self.dir = path.parent().map(std::path::Path::to_path_buf);
                        self.places = None;
                        self.selection = vec![path.to_path_buf()];
                    }
                }
            }
        });
    }

    /// Column titles.
    fn header(&self, ui: &mut egui::Ui, theme: Theme, localizer: &etcharion_i18n::Localizer) {
        let width = (ui.available_width() - 2.0).max(200.0);
        let (rect, _) = ui.allocate_exact_size(egui::vec2(width, 14.0), egui::Sense::hover());
        let painter = ui.painter();
        let cells = [
            ("browser-column-name", rect.left() + 8.0),
            ("browser-column-type", rect.left() + width * 0.50),
            ("browser-column-size", rect.left() + width * 0.66),
            ("browser-column-modified", rect.left() + width * 0.76),
        ];
        for (key, x) in cells {
            painter.text(
                egui::pos2(x, rect.center().y),
                egui::Align2::LEFT_CENTER,
                localizer.tr(key).to_uppercase(),
                egui::FontId::proportional(8.5),
                theme.text_tertiary(),
            );
        }
        painter.line_segment(
            [rect.left_bottom(), rect.right_bottom()],
            egui::Stroke::new(1.0, theme.panel_stroke()),
        );
    }

    /// One row; true when the user clicked it.
    fn row(
        &mut self,
        ui: &mut egui::Ui,
        theme: Theme,
        localizer: &etcharion_i18n::Localizer,
        entry: &Entry,
        selected: bool,
    ) -> egui::Response {
        let width = (ui.available_width() - 2.0).max(200.0);
        let (rect, response) =
            ui.allocate_exact_size(egui::vec2(width, 20.0), egui::Sense::click());
        let painter = ui.painter_at(rect);
        if selected {
            painter.rect_filled(rect, egui::CornerRadius::same(3), theme.accent_soft());
            painter.rect_stroke(
                rect,
                egui::CornerRadius::same(3),
                egui::Stroke::new(1.0, theme.accent_line()),
                egui::StrokeKind::Inside,
            );
        } else if response.hovered() {
            painter.rect_filled(rect, egui::CornerRadius::same(3), theme.hover());
        }
        let icon = egui::Rect::from_min_size(
            rect.left_top() + egui::vec2(6.0, 5.0),
            egui::vec2(10.0, 10.0),
        );
        painter.rect_filled(
            icon,
            egui::CornerRadius::same(2),
            if entry.folder {
                theme.accent()
            } else {
                theme.text_secondary()
            },
        );
        // A long name must not run into the type column.
        let name_rect = egui::Rect::from_min_max(
            egui::pos2(rect.left() + 22.0, rect.top()),
            egui::pos2(rect.left() + width * 0.49, rect.bottom()),
        );
        painter.with_clip_rect(name_rect).text(
            egui::pos2(rect.left() + 22.0, rect.center().y),
            egui::Align2::LEFT_CENTER,
            &entry.name,
            egui::FontId::proportional(11.0),
            theme.text(),
        );
        let kind = if entry.folder {
            localizer.tr("browser-folder")
        } else {
            entry.name.rsplit_once('.').map_or_else(
                || localizer.tr("browser-file"),
                |(_, extension)| extension.to_uppercase(),
            )
        };
        painter.text(
            egui::pos2(rect.left() + width * 0.50, rect.center().y),
            egui::Align2::LEFT_CENTER,
            kind,
            egui::FontId::proportional(9.5),
            theme.text_tertiary(),
        );
        let size = if entry.folder {
            "—".to_owned()
        } else {
            size_text(entry.size)
        };
        painter.text(
            egui::pos2(rect.left() + width * 0.66, rect.center().y),
            egui::Align2::LEFT_CENTER,
            size,
            egui::FontId::monospace(9.5),
            theme.text_tertiary(),
        );
        if let Some(modified) = entry.modified {
            painter.text(
                egui::pos2(rect.left() + width * 0.76, rect.center().y),
                egui::Align2::LEFT_CENTER,
                stamp(modified),
                egui::FontId::monospace(9.5),
                theme.text_tertiary(),
            );
        }
        response
    }

    /// The entries of a folder, folders first, filtered and sorted.
    ///
    /// The folder is read on its own thread: a network or removable one can
    /// take seconds, and the interface must not wait. Until the answer arrives
    /// the list is empty; the caller keeps repainting through `is_loading`.
    fn entries(&mut self, dir: &std::path::Path) -> Vec<Entry> {
        self.poll_listing();
        if self.loaded.as_ref().is_none_or(|(path, _)| path != dir) {
            self.request_listing(dir);
            return Vec::new();
        }
        let query = self.query.trim().to_lowercase();
        let entries = self
            .loaded
            .as_ref()
            .map_or(&[][..], |(_, entries)| entries.as_slice());
        filter_entries(entries, &query)
    }

    /// Asks the worker for a folder unless that folder is already on its way.
    fn request_listing(&mut self, dir: &std::path::Path) {
        if self.loading.as_ref().is_some_and(|(path, _)| path == dir) {
            return;
        }
        let (tx, rx) = crossbeam_channel::bounded(1);
        let path = dir.to_path_buf();
        let scan = path.clone();
        let spawned = std::thread::Builder::new()
            .name("listing".to_owned())
            .spawn(move || {
                let _ = tx.send(read_entries(&scan));
            });
        if spawned.is_ok() {
            self.loading = Some((path, rx));
        }
    }

    /// Takes a finished listing, with the folder it belongs to.
    fn poll_listing(&mut self) {
        let Some((dir, receiver)) = &self.loading else {
            return;
        };
        match receiver.try_recv() {
            Ok(entries) => {
                self.loaded = Some((dir.clone(), entries));
                self.loading = None;
            }
            Err(crossbeam_channel::TryRecvError::Empty) => {}
            Err(crossbeam_channel::TryRecvError::Disconnected) => self.loading = None,
        }
    }

    /// Whether a folder is being read, so the caller can keep repainting.
    pub(crate) fn is_loading(&self) -> bool {
        self.loading.is_some()
    }
}

/// Reads a folder on a worker thread: hidden files out, at most 2 000 rows.
fn read_entries(dir: &std::path::Path) -> Vec<Entry> {
    let mut entries = Vec::new();
    if let Ok(read) = std::fs::read_dir(dir) {
        for entry in read.flatten().take(2_000) {
            let name = entry.file_name().to_string_lossy().to_string();
            if name.starts_with('.') {
                continue;
            }
            let path = entry.path();
            let folder = entry.file_type().is_ok_and(|kind| kind.is_dir());
            let metadata = entry.metadata().ok();
            entries.push(Entry {
                name,
                path,
                folder,
                size: metadata.as_ref().map_or(0, std::fs::Metadata::len),
                modified: metadata
                    .as_ref()
                    .and_then(|metadata| metadata.modified().ok()),
            });
        }
    }
    entries
}

/// Folders first, then files, each by name, keeping what matches `query`.
fn filter_entries(entries: &[Entry], query: &str) -> Vec<Entry> {
    let mut folders = Vec::new();
    let mut files = Vec::new();
    for entry in entries {
        if !query.is_empty() && !entry.name.to_lowercase().contains(query) {
            continue;
        }
        if entry.folder {
            folders.push(entry.clone());
        } else {
            files.push(entry.clone());
        }
    }
    folders.sort_by(|left, right| left.name.cmp(&right.name));
    files.sort_by(|left, right| left.name.cmp(&right.name));
    folders.extend(files);
    folders
}

/// A short file size: bytes, kilobytes or megabytes.
fn size_text(bytes: u64) -> String {
    if bytes >= 1024 * 1024 {
        format!("{:.1} MB", bytes as f64 / (1024.0 * 1024.0))
    } else if bytes >= 1024 {
        format!("{:.0} KB", bytes as f64 / 1024.0)
    } else {
        format!("{bytes} B")
    }
}

/// A file time as `YYYY-MM-DD HH:MM` in UTC.
///
/// The interface has no date crate; the civil-date arithmetic is the standard
/// days-to-date one and is tested on a known instant.
fn stamp(time: std::time::SystemTime) -> String {
    let seconds = time
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |duration| duration.as_secs());
    let days = (seconds / 86_400) as i64;
    let remainder = seconds % 86_400;
    let (year, month, day) = civil_from_days(days);
    format!(
        "{year:04}-{month:02}-{day:02} {:02}:{:02}",
        remainder / 3_600,
        (remainder % 3_600) / 60
    )
}

/// Days since 1970-01-01 to a civil date.
fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if m <= 2 { y + 1 } else { y }, m, d)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes_read_in_the_familiar_units() {
        assert_eq!(size_text(512), "512 B");
        assert_eq!(size_text(184 * 1024), "184 KB");
        assert_eq!(size_text(3 * 1024 * 1024 / 2), "1.5 MB");
    }

    #[test]
    fn the_folder_history_keeps_the_newest_six_without_repeats() {
        let root = std::env::temp_dir().join("etcharion-browser-history");
        let _ = std::fs::remove_dir_all(&root);
        let folders = (0..8)
            .map(|step| {
                let dir = root.join(step.to_string());
                std::fs::create_dir_all(&dir).expect("the test owns this folder");
                dir
            })
            .collect::<Vec<_>>();
        let mut browser = Browser::default();
        let privacy = crate::privacy::Privacy::default();
        for dir in &folders {
            browser.visit(dir, &privacy);
        }
        assert_eq!(browser.history.len(), HISTORY_LIMIT);
        assert_eq!(browser.history[0], folders[7]);
        // Going back to a seen folder moves it up instead of adding a copy.
        browser.visit(&folders[4], &privacy);
        assert_eq!(browser.history[0], folders[4]);
        assert_eq!(browser.history.len(), HISTORY_LIMIT);
        // The folder on screen is not a jump, a removed one is dropped, and the
        // list honours its limit.
        browser.dir = Some(folders[4].clone());
        std::fs::remove_dir_all(&folders[7]).expect("the test owns this folder");
        let recent = browser.recent_folders(10, &privacy);
        assert!(recent.contains(&folders[6]));
        assert!(!recent.contains(&folders[4]));
        assert!(!recent.contains(&folders[7]));
        assert_eq!(browser.recent_folders(2, &privacy).len(), 2);
        std::fs::remove_dir_all(&root).expect("the test owns this folder");
    }

    #[test]
    fn folders_come_first_and_the_query_filters() {
        let entry = |name: &str, folder: bool| Entry {
            name: name.to_owned(),
            path: std::path::PathBuf::from(name),
            folder,
            size: 0,
            modified: None,
        };
        let entries = vec![
            entry("b.gbr", false),
            entry("drafts", true),
            entry("a.gbr", false),
            entry("archive", true),
        ];
        let all = filter_entries(&entries, "");
        let names = all
            .iter()
            .map(|entry| entry.name.as_str())
            .collect::<Vec<_>>();
        assert_eq!(names, ["archive", "drafts", "a.gbr", "b.gbr"]);

        let some = filter_entries(&entries, "ar");
        let names = some
            .iter()
            .map(|entry| entry.name.as_str())
            .collect::<Vec<_>>();
        assert_eq!(names, ["archive"]);
    }

    #[test]
    fn the_suffix_filter_keeps_folders_and_matching_files() {
        let entry = |name: &str, folder: bool| Entry {
            name: name.to_owned(),
            path: std::path::PathBuf::from(name),
            folder,
            size: 0,
            modified: None,
        };
        let mut browser = Browser::default();
        browser.set_suffixes(Some(&["ipc", ".D356", "net", "txt"]));
        let kept = browser.keep_suffixes(vec![
            entry("board.ipc", false),
            entry("board.gbr", false),
            entry("board.D356", false),
            entry("drafts", true),
        ]);
        let names = kept
            .iter()
            .map(|entry| entry.name.as_str())
            .collect::<Vec<_>>();
        assert_eq!(names, ["board.ipc", "board.D356", "drafts"]);
    }

    #[test]
    fn a_folder_is_read_without_hidden_files() {
        let dir = std::env::temp_dir().join(format!("etcharion-browser-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("pad.gbr"), "x").unwrap();
        std::fs::write(dir.join(".hidden"), "x").unwrap();
        std::fs::create_dir(dir.join("nested")).unwrap();

        let entries = read_entries(&dir);
        let names = entries
            .iter()
            .map(|entry| entry.name.as_str())
            .collect::<Vec<_>>();
        assert!(names.contains(&"pad.gbr"));
        assert!(names.contains(&"nested"));
        assert!(!names.contains(&".hidden"));
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn the_drive_list_comes_from_the_probed_letters() {
        let probes = ['A', 'c', 'Z'];
        assert_eq!(
            drive_roots(probes),
            [
                std::path::PathBuf::from("A:\\"),
                std::path::PathBuf::from("C:\\"),
                std::path::PathBuf::from("Z:\\"),
            ]
        );
        assert!(drive_roots(['1', '-']).is_empty());
        // At a volume root the up button offers places instead of a parent.
        assert_eq!(up_target(std::path::Path::new("/")), Up::Places);
        assert_eq!(
            up_target(std::path::Path::new("/tmp")),
            Up::Folder(std::path::PathBuf::from("/"))
        );
    }

    #[test]
    fn a_timestamp_is_a_utc_date() {
        let time = std::time::UNIX_EPOCH + std::time::Duration::from_secs(1_700_000_000);
        assert_eq!(stamp(time), "2023-11-14 22:13");
    }
}
