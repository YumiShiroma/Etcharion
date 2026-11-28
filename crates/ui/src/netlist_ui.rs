//! Attaching an IPC-D-356 netlist in the DFM panel.
//!
//! The CLI can read a netlist beside a Gerber folder; the window could not, so
//! a folder opened in the interface had no way to say which file names its
//! pads. The state here is the file itself, parsed once and kept beside the
//! board: attaching does not write the names into the source document, so
//! removing the attachment returns the next run to extracted connectivity and
//! a saved project remembers only the board.
//!
//! Auto-detection copies the CLI rule: a folder with exactly one file whose
//! head names the format attaches it; more than one is not guessed and the
//! picker lists them.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use crate::privacy::Privacy;
use crate::*;

/// Extensions the picker offers.
pub(crate) const NETLIST_EXTENSIONS: [&str; 4] = ["ipc", "d356", "net", "txt"];

/// What the shell should do after an attachment changes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum RunEffect {
    /// A report is on screen, so run it again for the new source.
    Rerun,
    /// No report exists yet; Run DFM will use the attachment.
    Armed,
}

/// What auto-detection found in a freshly opened folder.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Detection {
    /// No file in the folder names the format.
    None,
    /// Exactly one file was attached; the label is what the status line shows.
    Attached(String),
    /// Several files name the format; none was attached.
    Many(usize),
    /// One file was found but refused.
    Failed(String),
}

/// One attached file and the records read from it.
#[derive(Clone, Debug)]
pub(crate) struct Attachment {
    /// File name, or the neutral phrase when the folder is private.
    pub(crate) label: String,
    /// Parsed records, shared with the worker that runs the report.
    pub(crate) netlist: Arc<etcharion_dfm::d356::Netlist>,
}

impl Attachment {
    /// Writes the file's nets into `board` and says what the import measured.
    pub(crate) fn apply(&self, board: &mut Board) -> etcharion_dfm::NetlistReport {
        etcharion_dfm::apply_netlist(board, &self.netlist, &self.label)
    }
}

/// The DFM panel's netlist prerequisite.
#[derive(Debug, Default)]
pub(crate) struct NetlistUi {
    /// The file attached this session, if any.
    attachment: Option<Attachment>,
    /// The picker, with its own history and name filter.
    pub(crate) browser: crate::browser::Browser,
    /// Path typed into the picker.
    path: String,
    /// Why the last attachment was refused.
    pub(crate) error: Option<String>,
    /// Files found by a folder auto-detection that could not choose.
    pub(crate) candidates: Vec<PathBuf>,
}

impl NetlistUi {
    /// Drops the attachment and every state that named it.
    pub(crate) fn clear(&mut self) {
        self.attachment = None;
        self.error = None;
        self.candidates.clear();
    }

    /// Reads `path` and makes it the source of the next report.
    ///
    /// The file is refused when its head does not name IPC-D-356; the error is
    /// kept for the picker and returned for the status line. `report_exists`
    /// says whether the caller should run DFM again or only arm the button.
    pub(crate) fn attach(
        &mut self,
        path: &Path,
        privacy: &Privacy,
        private_label: &str,
        report_exists: bool,
    ) -> Result<RunEffect, String> {
        let netlist = etcharion_dfm::d356::read(path).map_err(|error| {
            let message = error.to_string();
            self.error = Some(message.clone());
            message
        })?;
        let label = if privacy.covers(path) {
            private_label.to_owned()
        } else {
            path.file_name().map_or_else(
                || "netlist".to_owned(),
                |name| name.to_string_lossy().into_owned(),
            )
        };
        self.error = None;
        self.candidates.clear();
        self.attachment = Some(Attachment {
            label,
            netlist: Arc::new(netlist),
        });
        Ok(if report_exists {
            RunEffect::Rerun
        } else {
            RunEffect::Armed
        })
    }

    /// Drops the attachment; the next run falls back to extracted connectivity.
    pub(crate) fn remove(&mut self, report_exists: bool) -> RunEffect {
        self.attachment = None;
        self.error = None;
        if report_exists {
            RunEffect::Rerun
        } else {
            RunEffect::Armed
        }
    }

    /// The attached file, if any.
    pub(crate) fn attachment(&self) -> Option<&Attachment> {
        self.attachment.as_ref()
    }

    /// The name the panel shows, or the localised word for none.
    pub(crate) fn display_name(&self, localizer: &Localizer) -> String {
        self.attachment.as_ref().map_or_else(
            || localizer.tr("dfm-netlist-none"),
            |attachment| attachment.label.clone(),
        )
    }

    /// Points the picker at the work and keeps only netlist extensions.
    pub(crate) fn open_picker(&mut self, folder: Option<PathBuf>) {
        self.error = None;
        self.path.clear();
        self.browser.set_suffixes(Some(&NETLIST_EXTENSIONS));
        if self.browser.dir.is_none() {
            match folder.filter(|path| path.is_dir()) {
                Some(folder) => self.browser.dir = Some(folder),
                None => self.browser.home(),
            }
        }
    }

    /// Attaches the one IPC-D-356 file in `folder`, or reports how many there are.
    pub(crate) fn auto_detect(
        &mut self,
        folder: &Path,
        privacy: &Privacy,
        private_label: &str,
    ) -> Detection {
        if !folder.is_dir() {
            return Detection::None;
        }
        let Ok(entries) = std::fs::read_dir(folder) else {
            return Detection::None;
        };
        let mut found = entries
            .filter_map(Result::ok)
            .map(|entry| entry.path())
            .filter(|path| path.is_file() && etcharion_dfm::d356::is_netlist(path))
            .collect::<Vec<_>>();
        found.sort();
        match found.len() {
            0 => {
                self.candidates.clear();
                Detection::None
            }
            1 => {
                let Some(path) = found.first() else {
                    return Detection::None;
                };
                match self.attach(path, privacy, private_label, false) {
                    Ok(_) => Detection::Attached(self.display_name_text()),
                    Err(message) => Detection::Failed(message),
                }
            }
            many => {
                self.browser.dir = Some(folder.to_path_buf());
                self.candidates = found;
                Detection::Many(many)
            }
        }
    }

    /// The attachment's label without a localizer.
    fn display_name_text(&self) -> String {
        self.attachment
            .as_ref()
            .map_or_else(String::new, |attachment| attachment.label.clone())
    }

    /// The path field of the picker, with its confirm button.
    fn path_field(&mut self, ui: &mut egui::Ui, confirm: &str) -> Option<PathBuf> {
        let mut path = self.path.clone();
        let mut chosen = None;
        ui.horizontal(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut path).desired_width(ui.available_width() - 80.0),
            );
            if ui.button(confirm).clicked() && !path.trim().is_empty() {
                chosen = Some(PathBuf::from(path.trim()));
            }
        });
        self.path = path;
        chosen
    }
}

/// Runs the DFM report with the attached netlist, or with the connectivity the
/// board already carries. This is the only place the job and the tests build a
/// report, so "attached means imported" has one implementation.
pub(crate) fn run_report(
    board: &Board,
    profile: &etcharion_dfm::Profile,
    attachment: Option<&Attachment>,
) -> etcharion_dfm::Report {
    if let Some(attachment) = attachment {
        let mut named = board.clone();
        let note = attachment.apply(&mut named);
        let imported = etcharion_dfm::imported_nets(&named);
        let empty = etcharion_dfm::NetMap::new();
        let nets = match imported.as_ref() {
            Some(imported) => imported.nets(),
            None => etcharion_dfm::Nets::imported(&empty),
        };
        return etcharion_dfm::run_with_netlist(&named, profile, Some(nets), Some(&note));
    }
    if let Some(imported) = etcharion_dfm::imported_nets(board) {
        return etcharion_dfm::run_with_nets(board, profile, Some(imported.nets()));
    }
    let netlist = etcharion_netlist::extract(board);
    let map = netlist.net_map();
    etcharion_dfm::run_with_nets(
        board,
        profile,
        Some(etcharion_dfm::Nets {
            map: &map,
            source: netlist.source,
        }),
    )
}

/// Distinct nets and the objects they name, with or without an attachment.
pub(crate) fn net_counts(board: &Board, attachment: Option<&Attachment>) -> (usize, usize) {
    if let Some(attachment) = attachment {
        let mut named = board.clone();
        attachment.apply(&mut named);
        return etcharion_dfm::imported_nets(&named)
            .map_or((attachment.netlist.net_count(), 0), |imported| {
                (imported.len(), imported.objects())
            });
    }
    if let Some(imported) = etcharion_dfm::imported_nets(board) {
        return (imported.len(), imported.objects());
    }
    let netlist = etcharion_netlist::extract(board);
    (netlist.nets.len(), netlist.connected_objects())
}

/// The source line of the netlist row. It is also the report's own header, so
/// the panel cannot call a run extracted while an attachment is in force.
pub(crate) fn source_line(
    report: Option<&etcharion_dfm::Report>,
    attached: bool,
    nets: Option<usize>,
    localizer: &Localizer,
) -> String {
    match report {
        Some(report) if !attached || report.netlist.is_some() => report.net_summary(),
        Some(_) => localizer.tr("dfm-netlist-pending").to_owned(),
        None if attached => localizer.tr("dfm-netlist-pending").to_owned(),
        None => nets.map_or_else(
            || localizer.tr("dfm-nets-needed").to_owned(),
            |count| localizer.tr_args("dfm-netlist-extracted", &[("count", count.to_string())]),
        ),
    }
}

/// The unmatched and unnamed counts the CLI prints, joined for one label.
pub(crate) fn counts_line(
    note: &etcharion_dfm::NetlistReport,
    localizer: &Localizer,
) -> Option<String> {
    let mut parts = Vec::new();
    for (count, key) in [
        (note.matched, "dfm-netlist-matched"),
        (note.unmatched, "dfm-netlist-unmatched"),
        (note.unnamed_groups, "dfm-netlist-unnamed"),
        (note.skipped, "dfm-netlist-skipped"),
    ] {
        if count > 0 {
            parts.push(localizer.tr_args(key, &[("count", count.to_string())]));
        }
    }
    (!parts.is_empty()).then(|| parts.join(" · "))
}

impl Shell {
    /// Auto-detects a netlist in a folder the loader just opened.
    ///
    /// The status line keeps the "opened" text and appends what was attached,
    /// or how many candidates the picker will list.
    pub(crate) fn attach_detected_netlist(&mut self, folder: &Path) {
        let private = self.localizer.tr("dfm-netlist-private");
        let detection = self.ui.netlist.auto_detect(folder, &self.privacy, &private);
        let note = match detection {
            Detection::None => return,
            Detection::Attached(name) => self
                .localizer
                .tr_args("dfm-netlist-auto", &[("name", name)]),
            Detection::Many(count) => self
                .localizer
                .tr_args("dfm-netlist-many", &[("count", count.to_string())]),
            Detection::Failed(message) => self.privacy.redact(&message),
        };
        self.saved = Some(match self.saved.take() {
            Some(base) if !base.is_empty() => format!("{base} · {note}"),
            _ => note,
        });
    }

    /// The netlist picker: the open browser, filtered to netlist extensions.
    pub(crate) fn netlist_window(&mut self, ctx: &egui::Context) {
        let mut open = true;
        let mut chosen = None;
        let title = self.localizer.tr("dfm-netlist-choose");
        window_above_chrome(title)
            .open(&mut open)
            .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
            .default_width(520.0)
            .show(ctx, |ui| {
                ui.label(self.localizer.tr("dfm-netlist-choose-hint"));
                chosen = self
                    .ui
                    .netlist
                    .path_field(ui, &self.localizer.tr("action-confirm"));
                ui.separator();
                if let Some(error) = &self.ui.netlist.error {
                    ui.label(
                        egui::RichText::new(error)
                            .size(10.5)
                            .color(self.theme.danger()),
                    );
                }
                if chosen.is_none() {
                    chosen = self.ui.netlist.browser.show(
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
                }
            });
        match chosen {
            Some(path) => {
                self.attach_netlist(path);
                self.files.dialog = FileDialog::None;
            }
            None if !open => self.files.dialog = FileDialog::None,
            None => {}
        }
    }

    /// Reads `path` as the report's netlist and re-runs when a report is open.
    pub(crate) fn attach_netlist(&mut self, path: std::path::PathBuf) {
        let private = self.localizer.tr("dfm-netlist-private");
        match self
            .ui
            .netlist
            .attach(&path, &self.privacy, &private, self.dfm.is_some())
        {
            Ok(effect) => {
                let name = self.ui.netlist.display_name(&self.localizer);
                self.saved = Some(
                    self.localizer
                        .tr_args("dfm-netlist-attached", &[("name", name)]),
                );
                if effect == RunEffect::Rerun {
                    self.run_dfm();
                }
            }
            Err(message) => self.saved = Some(self.privacy.redact(&message)),
        }
    }

    /// Drops the attachment and re-runs when a report is open.
    pub(crate) fn remove_netlist(&mut self) {
        let effect = self.ui.netlist.remove(self.dfm.is_some());
        self.saved = Some(self.localizer.tr("dfm-netlist-removed"));
        if effect == RunEffect::Rerun {
            self.run_dfm();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use etcharion_model::{Aperture, ApertureShape, Layer, LayerSide};

    const HEAD: &str = "C  synthetic test netlist\r\nP  UNITS CUST 1\r\nP  VER IPC-D-356A\r\n";

    fn record(net: &str, refdes: &str, pin: &str, x_um: i64, y_um: i64) -> String {
        format!("327{net:<14}   {refdes:<6} {pin:<4}      PA01X{x_um:+07}Y{y_um:+07} S0\r\n")
    }

    fn three_nets() -> String {
        format!(
            "{HEAD}{}{}{}999\r\n",
            record("ALPHA", "R1", "-1", 2000, 2000),
            record("BETA", "R2", "-1", 6000, 2000),
            record("GAMMA", "R3", "-1", 10000, 10000),
        )
    }

    fn board() -> Board {
        let mut layer = Layer::new("F.Cu", LayerKind::Copper, LayerSide::Top);
        layer.apertures.insert(
            10,
            Aperture {
                code: 10,
                shape: ApertureShape::Circle {
                    diameter: Nm::new(1_000_000),
                },
            },
        );
        layer.apertures.insert(
            11,
            Aperture {
                code: 11,
                shape: ApertureShape::Circle {
                    diameter: Nm::new(200_000),
                },
            },
        );
        for (x, y) in [
            (2_000_000, 2_000_000),
            (6_000_000, 2_000_000),
            (10_000_000, 10_000_000),
        ] {
            layer.add_object(
                ObjectKind::Flash,
                10,
                Nm::ZERO,
                &[Point::new(Nm::new(x), Nm::new(y))],
                &[],
            );
        }
        layer.add_object(
            ObjectKind::Trace,
            11,
            Nm::ZERO,
            &[
                Point::new(Nm::new(2_000_000), Nm::new(2_000_000)),
                Point::new(Nm::new(3_000_000), Nm::new(2_000_000)),
            ],
            &[],
        );
        let mut board = Board::new();
        board.push(layer);
        board
    }

    fn profile() -> etcharion_dfm::Profile {
        etcharion_dfm::Profile::empty("test", "Test")
    }

    fn folder(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "etcharion-ui-netlist-{}-{name}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("test folder");
        dir
    }

    #[test]
    fn attaching_a_d356_file_sets_the_imported_source_and_asks_for_a_rerun() {
        let dir = folder("attach");
        let file = dir.join("synthetic.ipc");
        std::fs::write(&file, three_nets()).expect("netlist");
        let mut ui = NetlistUi::default();

        let effect = ui
            .attach(&file, &Privacy::default(), "a private netlist", true)
            .expect("attached");
        assert_eq!(effect, RunEffect::Rerun);

        let report = run_report(&board(), &profile(), ui.attachment());
        assert_eq!(
            report.net_source,
            Some(etcharion_model::NetSource::Imported)
        );
        assert_eq!(report.netlist.as_ref().map(|note| note.nets), Some(3));
        assert!(
            report
                .net_summary()
                .contains("imported (netlist, propagated)"),
            "{}",
            report.net_summary()
        );
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn attaching_without_a_report_only_arms_the_run() {
        let dir = folder("armed");
        let file = dir.join("synthetic.ipc");
        std::fs::write(&file, three_nets()).expect("netlist");
        let mut ui = NetlistUi::default();

        let effect = ui
            .attach(&file, &Privacy::default(), "a private netlist", false)
            .expect("attached");
        assert_eq!(effect, RunEffect::Armed);
        assert_eq!(
            ui.display_name(&Localizer::new("en").unwrap()),
            "synthetic.ipc"
        );
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn removing_the_attachment_returns_the_next_run_to_extracted() {
        let dir = folder("remove");
        let file = dir.join("synthetic.ipc");
        std::fs::write(&file, three_nets()).expect("netlist");
        let mut ui = NetlistUi::default();
        ui.attach(&file, &Privacy::default(), "a private netlist", false)
            .expect("attached");
        let imported = run_report(&board(), &profile(), ui.attachment());
        assert_eq!(
            imported.net_source,
            Some(etcharion_model::NetSource::Imported)
        );

        assert_eq!(ui.remove(true), RunEffect::Rerun);
        let extracted = run_report(&board(), &profile(), ui.attachment());
        assert_eq!(
            extracted.net_source,
            Some(etcharion_model::NetSource::Extracted)
        );
        assert!(extracted.net_summary().contains("extracted"));
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn auto_detection_takes_one_file_and_refuses_two() {
        let one = folder("one");
        std::fs::write(one.join("board.ipc"), three_nets()).expect("netlist");
        let mut ui = NetlistUi::default();
        assert_eq!(
            ui.auto_detect(&one, &Privacy::default(), "a private netlist"),
            Detection::Attached("board.ipc".to_owned())
        );
        assert!(ui.attachment().is_some());
        std::fs::remove_dir_all(&one).ok();

        let two = folder("two");
        std::fs::write(two.join("a.ipc"), three_nets()).expect("netlist");
        std::fs::write(two.join("b.d356"), three_nets()).expect("netlist");
        let mut ui = NetlistUi::default();
        assert_eq!(
            ui.auto_detect(&two, &Privacy::default(), "a private netlist"),
            Detection::Many(2)
        );
        assert!(ui.attachment().is_none());
        assert_eq!(ui.candidates.len(), 2);
        std::fs::remove_dir_all(&two).ok();
    }

    #[test]
    fn the_header_and_the_panel_row_use_the_same_words() {
        let dir = folder("agree");
        let file = dir.join("synthetic.ipc");
        std::fs::write(&file, three_nets()).expect("netlist");
        let mut ui = NetlistUi::default();
        ui.attach(&file, &Privacy::default(), "a private netlist", true)
            .expect("attached");
        let localizer = Localizer::new("en").unwrap();
        let report = run_report(&board(), &profile(), ui.attachment());

        assert_eq!(
            source_line(Some(&report), true, Some(2), &localizer),
            report.net_summary(),
            "the panel row repeats the report header"
        );
        assert!(!source_line(Some(&report), true, Some(2), &localizer).contains("extracted"));
        assert_eq!(
            source_line(None, true, Some(2), &localizer),
            localizer.tr("dfm-netlist-pending")
        );
        assert!(!source_line(None, true, Some(2), &localizer).contains("extracted"));
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn a_file_without_the_header_is_refused_with_a_message() {
        let dir = folder("bad");
        let file = dir.join("not-a-netlist.txt");
        std::fs::write(&file, "this is not a netlist\n").expect("file");
        let mut ui = NetlistUi::default();

        let error = ui
            .attach(&file, &Privacy::default(), "a private netlist", false)
            .expect_err("refused");
        assert!(error.contains("IPC-D-356"), "{error}");
        assert!(ui.attachment().is_none());
        assert!(ui.error.is_some());
        std::fs::remove_dir_all(&dir).ok();
    }
}
