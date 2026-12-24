//! New and edit DFM profiles: a name, a template and the limits a job uses.

use crate::windows::stable_window::RectForce;
use crate::*;
use etcharion_dfm::{Level, Profile};

mod editor;
mod fields;
mod summary;

#[cfg(test)]
pub(crate) use editor::PROFILE_WINDOW;
pub(crate) use summary::{
    Counts as LimitCounts, LimitRow, LimitSource, counts as limit_counts, rows as limit_rows,
};

/// The profile window, the creation form and the saved profile book.
#[derive(Debug)]
pub(crate) struct ProfileUi {
    /// Custom profiles, loaded once at start.
    pub(crate) book: crate::profile_book::ProfileBook,
    /// Templates the user installed, loaded at start and after an import.
    pub(crate) templates: crate::template_library::TemplateLibrary,
    /// Path chosen in the import row, or typed behind «or paste a path».
    pub(crate) template_path: String,
    /// Whether the paste-a-path field is open instead of only the picker.
    pub(crate) template_paste: bool,
    /// The file browser the template picker opens.
    pub(crate) picker: crate::browser::Browser,
    /// Result of the last import or delete, shown under the list.
    pub(crate) template_note: Option<String>,
    /// Whether the editor is open.
    pub(crate) open: bool,
    /// The profile being edited, if any.
    pub(crate) draft: Option<Profile>,
    /// Whether the window is creating a profile rather than editing one.
    pub(crate) creating: bool,
    /// Template chosen in the creation form; empty means an empty profile.
    pub(crate) template: String,
    /// Service level chosen in the creation form.
    pub(crate) level: Level,
    /// Copper foil chosen in the creation form.
    pub(crate) foil_um: u16,
    /// The state the window opened with, for the footer's dirty note.
    pub(crate) baseline: Option<String>,
    /// Forces the target rect while egui's own memory differs.
    pub(crate) rect_force: RectForce,
    /// Whether the profile window's delete confirmation is open.
    pub(crate) confirm_delete: bool,
}

impl Default for ProfileUi {
    fn default() -> Self {
        Self {
            book: crate::profile_book::ProfileBook::load(),
            templates: crate::template_library::TemplateLibrary::load(),
            template_path: String::new(),
            template_paste: false,
            picker: crate::browser::Browser::default(),
            template_note: None,
            open: false,
            draft: None,
            creating: false,
            template: String::new(),
            level: Level::Basic,
            foil_um: 35,
            baseline: None,
            rect_force: RectForce::default(),
            confirm_delete: false,
        }
    }
}

impl Shell {
    /// The selected profile, from the user's store only.
    #[must_use]
    pub(crate) fn current_profile(&self) -> Option<Profile> {
        self.ui.profiles.book.get(&self.layout.dfm_profile)
    }

    /// Opens the creation wizard. No profile ships, so this is how the first
    /// profile is made; the selected one, if any, is not copied.
    pub(crate) fn new_profile(&mut self) {
        let id = self.ui.profiles.book.next_id();
        let number = id.trim_start_matches("custom-").to_owned();
        let mut draft = Profile::empty(
            id,
            format!("{} {number}", self.localizer.tr("dfm-profile-custom")),
        );
        self.ui.profiles.template.clear();
        self.ui.profiles.level = Level::Basic;
        self.ui.profiles.foil_um = 35;
        draft.ipc_class = self.ui.profiles.level.default_ipc_class();
        self.ui.profiles.draft = Some(draft);
        self.ui.profiles.creating = true;
        self.ui.profiles.open = true;
        self.ui.profiles.baseline =
            self.ui.profiles.draft.as_ref().map(|draft| {
                editor::fingerprint(draft, "", Level::Basic, self.ui.profiles.foil_um)
            });
    }

    /// Opens the selected profile for editing.
    pub(crate) fn edit_profile(&mut self) {
        let Some(draft) = self.ui.profiles.book.get(&self.layout.dfm_profile) else {
            return;
        };
        let origin = draft.template_origin();
        let template = origin
            .as_ref()
            .map_or_else(String::new, |origin| origin.0.clone());
        let level = origin
            .as_ref()
            .map_or(Level::Basic, |origin| level_from_id(&origin.1));
        let foil = origin.as_ref().and_then(|origin| origin.2).unwrap_or(35);
        self.ui.profiles.baseline = Some(editor::fingerprint(&draft, &template, level, foil));
        self.ui.profiles.template = template;
        self.ui.profiles.level = level;
        self.ui.profiles.foil_um = foil;
        self.ui.profiles.draft = Some(draft);
        self.ui.profiles.creating = false;
        self.ui.profiles.open = true;
    }

    /// Deletes the selected profile. No profile is left selected.
    pub(crate) fn delete_profile(&mut self) {
        if self
            .ui
            .profiles
            .book
            .get(&self.layout.dfm_profile)
            .is_none()
        {
            return;
        }
        let write = self.ui.profiles.book.remove(&self.layout.dfm_profile);
        self.layout.dfm_profile.clear();
        self.report_write(write);
    }

    /// The last import or delete note, or the store's own read error.
    fn template_window_note(&self) -> Option<String> {
        if let Some(note) = &self.ui.profiles.template_note {
            return Some(note.clone());
        }
        self.ui.profiles.templates.error.as_ref().map(|error| {
            self.localizer
                .tr_args("dfm-template-store-error", &[("reason", error.clone())])
        })
    }

    /// The profile editor and creation wizard.
    pub(crate) fn profile_window(&mut self, ctx: &egui::Context) {
        if !self.ui.profiles.open {
            return;
        }
        let Some(mut draft) = self.ui.profiles.draft.clone() else {
            self.ui.profiles.open = false;
            return;
        };
        let creating = self.ui.profiles.creating;
        let mut template_id = self.ui.profiles.template.clone();
        let mut level = self.ui.profiles.level;
        let mut foil_um = self.ui.profiles.foil_um;
        let templates = self.ui.profiles.templates.templates.clone();
        let entries = self.ui.profiles.templates.entries.clone();
        let mut import_path = self.ui.profiles.template_path.clone();
        let mut paste = self.ui.profiles.template_paste;
        let mut noted = self.template_window_note();
        let mut baseline = self.ui.profiles.baseline.clone();
        let remembered = self.layout.windows.get("dfm-profile").copied();
        let mut form = editor::Form {
            draft: &mut draft,
            creating,
            templates: &templates,
            entries: &entries,
            template_id: &mut template_id,
            level: &mut level,
            foil_um: &mut foil_um,
            import_path: &mut import_path,
            paste: &mut paste,
            privacy: &self.privacy,
            note: noted.as_deref(),
            baseline: baseline.as_deref(),
            confirm_delete: &mut self.ui.profiles.confirm_delete,
        };
        let area = crate::window_area(&self.layout, ctx);
        let (rect, event) = editor::show(
            ctx,
            &self.localizer,
            self.theme,
            &mut form,
            editor::PROFILE_WINDOW,
            &mut self.ui.profiles.rect_force,
            (area, remembered),
        );
        self.remember_template_inputs(&import_path, paste);
        if event.choose {
            self.start_dialog(FileDialog::Template);
        }
        noted = self.examples_note(event.examples).or(noted);
        if event.import && !import_path.trim().is_empty() {
            noted = Some(self.import_chosen_template(
                &mut import_path,
                &mut template_id,
                level,
                foil_um,
            ));
        }
        if let Some(path) = event.delete {
            noted = Some(self.delete_template_file(&path, &mut template_id));
        }
        if event.fill
            && !creating
            && let Some(template) = templates
                .iter()
                .find(|template| template.id == template_id)
                .cloned()
        {
            let report = template.fill_profile(&mut draft, level, foil_um);
            let total = limit_counts(&draft).total();
            noted = Some(self.localizer.tr_args(
                "dfm-profile-filled",
                &[
                    ("filled", report.filled.to_string()),
                    ("total", total.to_string()),
                    ("manual", report.manual_kept.to_string()),
                ],
            ));
            baseline = Some(editor::fingerprint(&draft, &template_id, level, foil_um));
            self.ui.profiles.baseline = baseline.clone();
            if let Err(error) = self.ui.profiles.book.put(draft.clone()) {
                noted = Some(self.settings_write_failed(&error));
            }
        }
        self.ui.profiles.template_note = noted.clone();
        self.saved = noted;
        self.ui.profiles.template = template_id.clone();
        self.ui.profiles.level = level;
        self.ui.profiles.foil_um = foil_um;
        if event.save {
            let (saved, write) = editor::commit(
                &mut self.ui.profiles.book,
                &draft,
                creating,
                &template_id,
                level,
                foil_um,
                &templates,
            );
            self.layout.dfm_profile = saved.id;
            self.ui.profiles.open = false;
            self.ui.profiles.creating = false;
            self.ui.profiles.baseline = None;
            self.report_write(write);
        } else if event.remove_profile {
            self.delete_profile();
            self.ui.profiles.open = false;
            self.ui.profiles.creating = false;
            self.ui.profiles.baseline = None;
        } else if event.close {
            self.ui.profiles.open = false;
            self.ui.profiles.baseline = None;
        } else {
            self.ui.profiles.draft = Some(draft);
            self.ui.profiles.creating = creating;
        }
        if self.layout.windows.get("dfm-profile") != Some(&rect) {
            self.layout.windows.insert("dfm-profile".to_owned(), rect);
        }
    }

    /// Imports the chosen file and reports what it did, in the window's words.
    fn import_chosen_template(
        &mut self,
        import_path: &mut String,
        template_id: &mut String,
        level: Level,
        foil_um: u16,
    ) -> String {
        let source = std::path::Path::new(import_path.trim()).to_path_buf();
        match self.ui.profiles.templates.import(&source) {
            Ok(id) => {
                let name = source
                    .file_stem()
                    .map_or_else(|| id.clone(), |stem| stem.to_string_lossy().into_owned());
                let rows = self
                    .ui
                    .profiles
                    .templates
                    .templates
                    .iter()
                    .find(|template| template.id == id)
                    .map_or(0, |template| {
                        editor::editable_rows(template, level, foil_um)
                    });
                *template_id = id;
                import_path.clear();
                self.localizer.tr_args(
                    "dfm-template-imported",
                    &[("name", name), ("count", rows.to_string())],
                )
            }
            Err(error) => self
                .localizer
                .tr_args("dfm-template-import-refused", &[("reason", error)]),
        }
    }

    /// Keeps the picker's path and the paste switch across frames.
    fn remember_template_inputs(&mut self, import_path: &str, paste: bool) {
        self.ui.profiles.template_path = import_path.to_owned();
        self.ui.profiles.template_paste = paste;
    }

    /// The note an `Examples…` click produces, or nothing when it was not one.
    fn examples_note(&mut self, asked: bool) -> Option<String> {
        asked.then(|| self.install_example_templates())
    }

    /// Copies the examples the build carries into the template store.
    fn install_example_templates(&mut self) -> String {
        match self.ui.profiles.templates.install_examples() {
            Ok(0) => self.localizer.tr("dfm-template-examples-present"),
            Ok(count) => self.localizer.tr_args(
                "dfm-template-examples-added",
                &[("count", count.to_string())],
            ),
            Err(reason) => self
                .localizer
                .tr_args("dfm-template-examples-refused", &[("reason", reason)]),
        }
    }

    /// Deletes one file, valid or broken, and clears it if it was chosen.
    fn delete_template_file(&mut self, path: &std::path::Path, template_id: &mut String) -> String {
        let deleted = self
            .ui
            .profiles
            .templates
            .entries
            .iter()
            .find(|entry| entry.path == path)
            .map(|entry| entry.id.clone())
            .unwrap_or_default();
        self.ui.profiles.templates.remove_path(path);
        if !deleted.is_empty() && *template_id == deleted {
            template_id.clear();
        }
        self.localizer.tr("dfm-template-deleted")
    }

    /// The template picker: the open browser, filtered to `.json`.
    ///
    /// Choosing a file only records its path; the profile window shows the
    /// file name and Import stays a second, deliberate click.
    pub(crate) fn template_window(&mut self, ctx: &egui::Context) {
        let mut open = true;
        let mut chosen = None;
        window_above_chrome(self.localizer.tr("dfm-template-choose"))
            .open(&mut open)
            .anchor(
                egui::Align2::CENTER_CENTER,
                crate::window_center_offset(&self.layout, ctx),
            )
            .default_width(520.0)
            .show(ctx, |ui| {
                ui.label(self.localizer.tr("dfm-template-choose-hint"));
                ui.separator();
                chosen = self.ui.profiles.picker.show(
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
                self.ui.profiles.template_path = path.display().to_string();
                self.ui.profiles.template_note = None;
                self.files.dialog = FileDialog::None;
            }
            None if !open => self.files.dialog = FileDialog::None,
            None => {}
        }
    }
}

/// The level a stored source identifier names.
fn level_from_id(id: &str) -> Level {
    match id {
        "advanced" => Level::Advanced,
        "extreme" => Level::Extreme,
        _ => Level::Basic,
    }
}

/// A level identifier as the window spells it.
pub(crate) fn level_label(localizer: &etcharion_i18n::Localizer, level: &str) -> String {
    match level {
        "basic" => localizer.tr("dfm-level-basic"),
        "advanced" => localizer.tr("dfm-level-advanced"),
        _ => localizer.tr("dfm-level-extreme"),
    }
}
