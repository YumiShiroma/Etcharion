//! The file browser shared by the open and import dialogs.
//!
//! A native picker would mean another dependency and a different look per
//! platform. The list follows the layer table's language: a header of quiet
//! labels, striped rows, a filled accent row for the selection, format chips
//! that cut the folder down to what the dialog can import, and the recent paths
//! one click away.

use super::*;

/// Which files the list keeps.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum FileFilter {
    /// Everything.
    #[default]
    All,
    /// Gerber artwork.
    Gerber,
    /// Excellon drill and mill.
    Drill,
    /// DXF drawings.
    Dxf,
    /// A saved project.
    Project,
}

impl FileFilter {
    /// Every chip, in the dialog's order.
    const ALL: [Self; 5] = [
        Self::All,
        Self::Gerber,
        Self::Drill,
        Self::Dxf,
        Self::Project,
    ];

    /// Translation key for the chip.
    fn key(self) -> &'static str {
        match self {
            Self::All => "filter-all",
            Self::Gerber => "filter-gerber",
            Self::Drill => "filter-drill",
            Self::Dxf => "filter-dxf",
            Self::Project => "filter-project",
        }
    }

    /// Whether a file belongs to the filter.
    ///
    /// The interface keeps its own extension lists: it may not depend on the
    /// parser crates, and a browser filter is presentation, not parsing.
    fn accepts(self, path: &std::path::Path) -> bool {
        let name = path
            .file_name()
            .map_or_else(String::new, |name| name.to_string_lossy().to_lowercase());
        let extension = name.rsplit_once('.').map_or("", |(_, extension)| extension);
        match self {
            Self::All => true,
            Self::Gerber => matches!(
                extension,
                "gbr"
                    | "ger"
                    | "gtl"
                    | "gbl"
                    | "gts"
                    | "gbs"
                    | "gto"
                    | "gbo"
                    | "gtp"
                    | "gbp"
                    | "gm1"
                    | "gm2"
                    | "gko"
                    | "pho"
                    | "art"
            ),
            Self::Drill => matches!(
                extension,
                "drl" | "xln" | "nc" | "ncd" | "tap" | "drd" | "mill" | "rout"
            ),
            Self::Dxf => extension == "dxf",
            Self::Project => extension == "etchio",
        }
    }
}

/// One directory entry as the list shows it.
#[derive(Clone)]
struct Entry {
    name: String,
    path: std::path::PathBuf,
    folder: bool,
    size: u64,
    modified: Option<std::time::SystemTime>,
}

/// Browsing state for one dialog.
#[derive(Debug, Default)]
pub(crate) struct Browser {
    /// Directory on screen.
    pub(crate) dir: Option<std::path::PathBuf>,
    /// Files selected in multi-select mode.
    pub(crate) selection: Vec<std::path::PathBuf>,
    /// Name filter.
    query: String,
    /// Format filter.
    filter: FileFilter,
}

impl Browser {
    /// Points at the home directory.
    pub(crate) fn home(&mut self) {
        self.dir = std::env::var_os("HOME")
            .or_else(|| std::env::var_os("USERPROFILE"))
            .map(std::path::PathBuf::from);
    }

    /// Points at the folder of `path`, or at home when it is empty.
    pub(crate) fn point_at(&mut self, path: &str) {
        let path = std::path::PathBuf::from(path);
        self.dir = Some(path.clone())
            .filter(|path| path.is_dir())
            .or_else(|| path.parent().map(std::path::Path::to_path_buf))
            .filter(|path| path.is_dir())
            .or_else(|| std::env::var_os("HOME").map(std::path::PathBuf::from));
        self.selection.clear();
    }

    /// Shows the browser. A click on a file is returned in single mode.
    pub(crate) fn show(
        &mut self,
        ui: &mut egui::Ui,
        theme: Theme,
        localizer: &etcharion_i18n::Localizer,
        multi: bool,
        recent: &[String],
        allow_folder: bool,
    ) -> Option<std::path::PathBuf> {
        let dir = self.dir.clone()?;
        self.breadcrumb(ui, theme, localizer, &dir, allow_folder);
        self.filter_row(ui, localizer);
        self.recent_row(ui, theme, localizer, recent);
        let entries = self.entries(&dir);
        let folders = entries.iter().filter(|entry| entry.folder).count();
        let files = entries.len() - folders;
        ui.label(
            egui::RichText::new(format!(
                "{}: {folders} · {}: {files}",
                localizer.tr("browser-folders"),
                localizer.tr("browser-files")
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
                self.header(ui, theme, localizer);
                for entry in entries {
                    if self.row(ui, theme, localizer, &entry) {
                        if entry.folder {
                            self.dir = Some(entry.path.clone());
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

    /// Up button and clickable path segments.
    fn breadcrumb(
        &mut self,
        ui: &mut egui::Ui,
        theme: Theme,
        localizer: &etcharion_i18n::Localizer,
        dir: &std::path::Path,
        allow_folder: bool,
    ) {
        ui.horizontal(|ui| {
            let arrow = crate::fonts::arrow_up();
            let up = if arrow.is_empty() {
                localizer.tr("browser-up")
            } else {
                format!("{arrow} {}", localizer.tr("browser-up"))
            };
            if ui
                .button(up)
                .on_hover_text(localizer.tr("browser-parent"))
                .clicked()
                && let Some(parent) = dir.parent()
            {
                self.dir = Some(parent.to_path_buf());
            }
            let mut jump = None;
            ui.horizontal_wrapped(|ui| {
                let ancestors = dir.ancestors().collect::<Vec<_>>();
                for ancestor in ancestors.into_iter().rev() {
                    let name = ancestor
                        .file_name()
                        .map_or_else(|| "/".to_owned(), |name| name.to_string_lossy().to_string());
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
                    ui.label(
                        egui::RichText::new("/")
                            .size(10.0)
                            .color(theme.text_tertiary()),
                    );
                }
            });
            if allow_folder
                && ui
                    .with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.button(localizer.tr("import-use-folder")).clicked()
                    })
                    .inner
            {
                self.selection = vec![dir.to_path_buf()];
            }
            if let Some(path) = jump {
                self.dir = Some(path);
            }
        });
    }

    /// Search field and format chips.
    fn filter_row(&mut self, ui: &mut egui::Ui, localizer: &etcharion_i18n::Localizer) {
        ui.horizontal(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut self.query)
                    .hint_text(localizer.tr("browser-filter"))
                    .desired_width((ui.available_width() - 8.0).max(120.0)),
            );
        });
        ui.horizontal_wrapped(|ui| {
            for filter in FileFilter::ALL {
                let selected = self.filter == filter;
                if ui
                    .selectable_label(selected, localizer.tr(filter.key()))
                    .clicked()
                {
                    self.filter = filter;
                }
            }
        });
    }

    /// The recent paths, one click away.
    fn recent_row(
        &mut self,
        ui: &mut egui::Ui,
        theme: Theme,
        localizer: &etcharion_i18n::Localizer,
        recent: &[String],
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
                        self.dir = Some(path.to_path_buf());
                    } else {
                        self.dir = path.parent().map(std::path::Path::to_path_buf);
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
    ) -> bool {
        let width = (ui.available_width() - 2.0).max(200.0);
        let (rect, response) =
            ui.allocate_exact_size(egui::vec2(width, 20.0), egui::Sense::click());
        let selected = !entry.folder && self.selection.contains(&entry.path);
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
        response.clicked()
    }

    /// The entries of a folder, folders first, filtered and sorted.
    fn entries(&self, dir: &std::path::Path) -> Vec<Entry> {
        let query = self.query.trim().to_lowercase();
        let mut folders = Vec::new();
        let mut files = Vec::new();
        if let Ok(entries) = std::fs::read_dir(dir) {
            for entry in entries.flatten().take(2_000) {
                let name = entry.file_name().to_string_lossy().to_string();
                if name.starts_with('.') {
                    continue;
                }
                if !query.is_empty() && !name.to_lowercase().contains(&query) {
                    continue;
                }
                let path = entry.path();
                let folder = entry.file_type().is_ok_and(|kind| kind.is_dir());
                if !folder && !self.filter.accepts(&path) {
                    continue;
                }
                let metadata = entry.metadata().ok();
                let item = Entry {
                    name,
                    path,
                    folder,
                    size: metadata.as_ref().map_or(0, std::fs::Metadata::len),
                    modified: metadata
                        .as_ref()
                        .and_then(|metadata| metadata.modified().ok()),
                };
                if folder {
                    folders.push(item);
                } else {
                    files.push(item);
                }
            }
        }
        folders.sort_by(|left, right| left.name.cmp(&right.name));
        files.sort_by(|left, right| left.name.cmp(&right.name));
        folders.extend(files);
        folders
    }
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
    fn a_timestamp_is_a_utc_date() {
        let time = std::time::UNIX_EPOCH + std::time::Duration::from_secs(1_700_000_000);
        assert_eq!(stamp(time), "2023-11-14 22:13");
    }

    #[test]
    fn the_format_filter_knows_the_extensions() {
        use std::path::Path;
        assert!(FileFilter::Gerber.accepts(Path::new("a.gtl")));
        assert!(FileFilter::Drill.accepts(Path::new("a.drl")));
        assert!(FileFilter::Drill.accepts(Path::new("a.mill")));
        assert!(FileFilter::Dxf.accepts(Path::new("a.DXF")));
        assert!(FileFilter::Project.accepts(Path::new("a.etchio")));
        assert!(!FileFilter::Gerber.accepts(Path::new("a.dxf")));
    }
}
