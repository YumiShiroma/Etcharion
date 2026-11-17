//! New and edit DFM profiles: a name and the limits most jobs change.

use crate::*;
use etcharion_dfm::Profile;

/// The profile editor and the saved profile book.
#[derive(Debug)]
pub(crate) struct ProfileUi {
    /// Custom profiles, loaded once at start.
    pub(crate) book: crate::profile_book::ProfileBook,
    /// Whether the editor is open.
    pub(crate) open: bool,
    /// The profile being edited, if any.
    pub(crate) draft: Option<Profile>,
}

impl Default for ProfileUi {
    fn default() -> Self {
        Self {
            book: crate::profile_book::ProfileBook::load(),
            open: false,
            draft: None,
        }
    }
}

impl Shell {
    /// The selected profile, built-in or custom.
    #[must_use]
    pub(crate) fn current_profile(&self) -> Option<Profile> {
        self.ui
            .profiles
            .book
            .get(&self.editors.profile)
            .or_else(|| etcharion_dfm::Profile::built_in(&self.editors.profile).ok())
    }

    /// Opens a copy of the selected profile under the next custom identifier.
    pub(crate) fn new_profile(&mut self) {
        let Some(mut draft) = self.current_profile() else {
            self.saved = Some(self.localizer.tr("dfm-profile-missing"));
            return;
        };
        let id = self.ui.profiles.book.next_id();
        let number = id.trim_start_matches("custom-").to_owned();
        draft.name = format!("{} {number}", self.localizer.tr("dfm-profile-custom"));
        draft.id = id;
        self.ui.profiles.draft = Some(draft);
        self.ui.profiles.open = true;
    }

    /// Opens the selected custom profile for editing.
    pub(crate) fn edit_profile(&mut self) {
        let Some(draft) = self.ui.profiles.book.get(&self.editors.profile) else {
            return;
        };
        self.ui.profiles.draft = Some(draft);
        self.ui.profiles.open = true;
    }

    /// Deletes the selected custom profile and falls back to the first built-in.
    pub(crate) fn delete_profile(&mut self) {
        if self.ui.profiles.book.get(&self.editors.profile).is_none() {
            return;
        }
        self.ui.profiles.book.remove(&self.editors.profile);
        self.editors.profile = etcharion_dfm::Profile::available()
            .first()
            .map_or_else(|| "jlcpcb".to_owned(), |id| (*id).to_owned());
    }

    /// The profile editor.
    pub(crate) fn profile_window(&mut self, ctx: &egui::Context) {
        if !self.ui.profiles.open {
            return;
        }
        let Some(mut draft) = self.ui.profiles.draft.clone() else {
            self.ui.profiles.open = false;
            return;
        };
        let mut open = true;
        let mut close = false;
        let mut save = false;
        let title = self.localizer.tr("dfm-profile-editor");
        let id = self.localizer.tr("dfm-profile-id");
        let cancel = self.localizer.tr("cancel");
        let keep = self.localizer.tr("reports-save");
        egui::Window::new(title)
            .open(&mut open)
            .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
            .default_width(480.0)
            .resizable(false)
            .collapsible(false)
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label(self.localizer.tr("dfm-profile-name"));
                    ui.add(egui::TextEdit::singleline(&mut draft.name).desired_width(260.0));
                });
                ui.label(
                    egui::RichText::new(format!("{id}: {}", draft.id))
                        .size(9.5)
                        .color(self.theme.text_tertiary()),
                );
                ui.separator();
                profile_limits(ui, &self.localizer, &mut draft);
                ui.separator();
                ui.horizontal(|ui| {
                    if ui.button(cancel).clicked() {
                        close = true;
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if crate::widgets::bordered_button(
                            ui,
                            egui::Button::new(
                                egui::RichText::new(keep)
                                    .strong()
                                    .color(self.theme.accent_strong()),
                            )
                            .fill(self.theme.accent_soft()),
                            egui::Stroke::new(1.0, self.theme.accent_line()),
                            4,
                        )
                        .clicked()
                        {
                            save = true;
                        }
                    });
                });
            });
        self.ui.profiles.draft = Some(draft);
        if save {
            if let Some(draft) = self.ui.profiles.draft.take() {
                self.editors.profile = draft.id.clone();
                self.ui.profiles.book.put(draft);
            }
            self.ui.profiles.open = false;
        } else if close || !open {
            self.ui.profiles.open = false;
        }
    }
}

/// The limits the editor exposes, all in millimetres.
fn profile_limits(ui: &mut egui::Ui, localizer: &etcharion_i18n::Localizer, draft: &mut Profile) {
    ui.label(
        egui::RichText::new(localizer.tr("dfm-profile-limits"))
            .size(10.0)
            .color(ui.visuals().weak_text_color()),
    );
    egui::Grid::new("dfm-profile-limits")
        .num_columns(2)
        .spacing([10.0, 4.0])
        .show(ui, |ui| {
            mm_row(
                ui,
                &localizer.tr("dfm-trace-width"),
                &mut draft.trace_width_nm,
                0.01..=2.0,
            );
            mm_row(
                ui,
                &localizer.tr("dfm-spacing"),
                &mut draft.spacing_nm,
                0.01..=2.0,
            );
            mm_row(
                ui,
                &localizer.tr("dfm-drill-min"),
                &mut draft.drill_min_nm,
                0.05..=6.0,
            );
            mm_row(
                ui,
                &localizer.tr("dfm-drill-max"),
                &mut draft.drill_max_nm,
                0.1..=10.0,
            );
            mm_row(
                ui,
                &localizer.tr("dfm-annular"),
                &mut draft.annular_nm,
                0.0..=2.0,
            );
            mm_pair_row(
                ui,
                &localizer.tr("dfm-board-min"),
                &mut draft.board_min_nm,
                1.0..=1000.0,
            );
            mm_pair_row(
                ui,
                &localizer.tr("dfm-board-max"),
                &mut draft.board_max_nm,
                1.0..=2000.0,
            );
            mm_row(
                ui,
                &localizer.tr("dfm-mask-expansion"),
                &mut draft.mask_expansion_min_nm,
                -0.5..=2.0,
            );
            mm_row(
                ui,
                &localizer.tr("dfm-silk-width"),
                &mut draft.silkscreen_width_nm,
                0.01..=2.0,
            );
        });
}

/// One millimetre field backed by nanometres.
fn mm_row(ui: &mut egui::Ui, label: &str, value: &mut i64, range: std::ops::RangeInclusive<f64>) {
    ui.label(label);
    let mut millimetres = Nm::new(*value).to_mm();
    if ui
        .add(
            egui::DragValue::new(&mut millimetres)
                .speed(0.01)
                .range(range)
                .max_decimals(3)
                .suffix(" mm"),
        )
        .changed()
    {
        *value = Nm::from_mm(millimetres).get();
    }
    ui.end_row();
}

/// A width and height pair, both in millimetres.
fn mm_pair_row(
    ui: &mut egui::Ui,
    label: &str,
    value: &mut [i64; 2],
    range: std::ops::RangeInclusive<f64>,
) {
    ui.label(label);
    ui.horizontal(|ui| {
        for (index, value) in value.iter_mut().enumerate() {
            let mut millimetres = Nm::new(*value).to_mm();
            if ui
                .add(
                    egui::DragValue::new(&mut millimetres)
                        .speed(0.1)
                        .range(range.clone())
                        .max_decimals(2)
                        .suffix(" mm"),
                )
                .changed()
            {
                *value = Nm::from_mm(millimetres).get();
            }
            if index == 0 {
                ui.label("×");
            }
        }
    });
    ui.end_row();
}
