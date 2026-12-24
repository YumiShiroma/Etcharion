//! The problem-report window: description, opt-in name, preview and three ways
//! to hand the text over.
//!
//! The repository is public, so the binary embeds no token and posts nothing.
//! The report is composed locally and leaves only through the clipboard, a text
//! file the user chooses, or the browser's prefilled issue form.

use super::stable_window::{RectForce, WindowSize, bound_content, keep_window_rect, sized_window};
use crate::report::{LOG_LINES, MAX_URL_BYTES, ReportFacts, issue_url, report_text};
use crate::*;

/// The stable size of the report window: the description, the preview and the
/// footer open at 720 by 620; a drag may reach 980 by 900 and never below 520
/// by 420, where the controls still read as one column.
pub(crate) const REPORT_WINDOW: WindowSize =
    WindowSize::new([720.0, 620.0], [520.0, 420.0], [980.0, 900.0]);

/// The window's state: whether it is open, the two answers and the rect force.
#[derive(Default)]
pub(crate) struct ReportUi {
    /// Whether the window is open.
    pub(crate) open: bool,
    /// The user's free text.
    description: String,
    /// Whether the open document's name is part of the report.
    include_name: bool,
    /// Forces the computed rect while egui's remembered one differs.
    rect_force: RectForce,
    /// The last finished actions, newest last, for the report text.
    pub(crate) actions: Vec<String>,
}

impl Shell {
    /// Opens the report window from the Help menu.
    pub(crate) fn open_report(&mut self) {
        self.ui.report.open = true;
    }

    /// The facts the builder turns into the preview, copied from the shell.
    fn report_facts(&self) -> ReportFacts {
        let profile = if cfg!(debug_assertions) {
            "debug"
        } else {
            "release"
        };
        let percent = if self.frame.fit_scale > 0.0 {
            self.camera.scale / self.frame.fit_scale * 100.0
        } else {
            100.0
        };
        ReportFacts {
            version: self.build_version.to_owned(),
            commit: self.build_commit.to_owned(),
            date: self.build_date.to_owned(),
            profile: profile.to_owned(),
            os: format!("{} ({})", std::env::consts::OS, std::env::consts::ARCH),
            gpu: self.frame.adapter.clone(),
            mode: self.localizer.tr(self.mode.short_key()),
            document: match self.ui.documents.active {
                crate::documents::DocumentId::Panel => "panel".to_owned(),
                crate::documents::DocumentId::Stencil => "stencil".to_owned(),
                crate::documents::DocumentId::Source => "source".to_owned(),
            },
            document_name: self.document_name(),
            show_document_name: false,
            zoom_percent: percent.round().max(0.0) as u32,
            units: if self.units_mil { "mil" } else { "mm" }.to_owned(),
            layers: self.board.layers.len(),
            nets: self.nets.unwrap_or(0),
            parts: self.board.components.len(),
            objects: self.board.object_count(),
            findings: self.dfm.as_ref().map_or(0, |report| report.findings.len()),
            waived: self
                .dfm
                .as_ref()
                .map_or(0, etcharion_dfm::Report::waived_instances),
            labels_on: self.layout.show_labels,
            net_names_on: self.layout.show_net_names,
            hud_on: self.layout.show_hud,
            panel_strip_on: self.strip_visible(),
            actions: self.ui.report.actions.clone(),
            log: startup::last_lines(LOG_LINES).unwrap_or_default(),
            description: self.ui.report.description.clone(),
            privacy: self.privacy.clone(),
        }
    }

    /// The report window: the description, the opt-in name, the preview and the
    /// Copy, Save, Open GitHub issue and Close buttons.
    pub(crate) fn report_window(&mut self, ctx: &egui::Context) {
        let mut open = self.ui.report.open;
        let screen = crate::window_area(&self.layout, ctx);
        let target = REPORT_WINDOW.open_rect(self.layout.windows.get("report").copied(), screen);
        let forcing = self.ui.report.rect_force.step(open, target);
        let mut facts = self.report_facts();
        let mut description = std::mem::take(&mut self.ui.report.description);
        let mut include_name = self.ui.report.include_name;
        let mut payload = String::new();
        let mut copy = false;
        let mut save = false;
        let mut issue = false;
        let mut close = false;
        let quiet = self.theme.text_tertiary();
        let window = sized_window(
            self.localizer.tr("report-title"),
            "report",
            REPORT_WINDOW,
            target,
            forcing,
        )
        .open(&mut open);
        let shown = window.show(ctx, |ui| {
            bound_content(ui, target);
            ui.label(
                egui::RichText::new(self.localizer.tr("report-public"))
                    .size(10.5)
                    .color(quiet),
            );
            ui.add_space(6.0);
            ui.label(
                egui::RichText::new(self.localizer.tr("report-description"))
                    .size(11.0)
                    .color(quiet),
            );
            ui.add(
                egui::TextEdit::multiline(&mut description)
                    .desired_rows(3)
                    .desired_width(f32::INFINITY)
                    .hint_text(self.localizer.tr("report-description-hint")),
            );
            ui.checkbox(&mut include_name, self.localizer.tr("report-include-name"));
            ui.add_space(4.0);
            facts.description = description.clone();
            facts.show_document_name = include_name;
            payload = report_text(&facts);
            // The actions are a bottom panel, so the preview gets the room
            // that is left instead of a fixed slice and a band of empty window
            // under the buttons.
            egui::Panel::bottom("report-actions")
                .frame(egui::Frame::NONE)
                .show(ui, |ui| {
                    ui.separator();
                    ui.horizontal(|ui| {
                        if ui.button(self.localizer.tr("action-copy")).clicked() {
                            copy = true;
                        }
                        if ui.button(self.localizer.tr("report-save")).clicked() {
                            save = true;
                        }
                        if ui.button(self.localizer.tr("report-open-issue")).clicked() {
                            issue = true;
                        }
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.button(self.localizer.tr("report-close")).clicked() {
                                close = true;
                            }
                        });
                    });
                });
            ui.label(
                egui::RichText::new(self.localizer.tr("report-preview"))
                    .size(11.0)
                    .color(quiet),
            );
            let mut preview = payload.clone();
            egui::ScrollArea::vertical()
                .id_salt("report-preview")
                .max_height(ui.available_height())
                .auto_shrink([false, false])
                .stick_to_bottom(true)
                .show(ui, |ui| {
                    ui.add(
                        egui::TextEdit::multiline(&mut preview)
                            .font(egui::TextStyle::Monospace)
                            .desired_width(f32::INFINITY)
                            .interactive(false),
                    );
                });
        });
        self.ui.report.description = description;
        self.ui.report.include_name = include_name;
        let keep = keep_window_rect(
            &mut self.ui.report.rect_force,
            REPORT_WINDOW,
            window_rect(&shown),
            target,
            forcing,
            screen,
        );
        if self.layout.windows.get("report") != Some(&keep) {
            self.layout.windows.insert("report".to_owned(), keep);
        }
        if copy {
            ctx.copy_text(payload.clone());
            self.saved = Some(self.localizer.tr("report-copied"));
        }
        if save {
            self.start_report_save();
        }
        if issue {
            let title = self.localizer.tr("report-issue-title");
            let url = issue_url(&title, &payload, MAX_URL_BYTES);
            ctx.open_url(egui::OpenUrl::new_tab(url));
        }
        if close {
            open = false;
        }
        self.ui.report.open = open;
    }

    /// Opens the save card on the report's own text file.
    fn start_report_save(&mut self) {
        let path = self.problem_save_path();
        self.files.set_save_origin(&path);
        self.files.dialog = FileDialog::SaveProblem;
    }

    /// Writes the report text the current window shows to `path`.
    pub(crate) fn save_problem_report(&mut self, path: std::path::PathBuf) {
        let facts = self.report_facts();
        let mut facts = facts;
        facts.description = self.ui.report.description.clone();
        facts.show_document_name = self.ui.report.include_name;
        let text = report_text(&facts);
        match std::fs::write(&path, text) {
            Ok(()) => self.saved = Some(self.localizer.tr("report-saved")),
            Err(error) => self.saved = Some(format!("report: {error}")),
        }
    }
}
