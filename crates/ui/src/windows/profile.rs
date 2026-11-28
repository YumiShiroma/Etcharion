//! New and edit DFM profiles: a name, a template and the limits a job uses.

use crate::windows::stable_window::RectForce;
use crate::*;
use etcharion_dfm::{Level, Profile};

mod editor;
mod fields;
mod summary;

#[cfg(test)]
pub(crate) use editor::PROFILE_WINDOW;

/// The profile window, the creation form and the saved profile book.
#[derive(Debug)]
pub(crate) struct ProfileUi {
    /// Custom profiles, loaded once at start.
    pub(crate) book: crate::profile_book::ProfileBook,
    /// Templates the user installed, loaded at start and after an import.
    pub(crate) templates: crate::template_library::TemplateLibrary,
    /// Path typed in the import row.
    pub(crate) template_path: String,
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
}

impl Default for ProfileUi {
    fn default() -> Self {
        Self {
            book: crate::profile_book::ProfileBook::load(),
            templates: crate::template_library::TemplateLibrary::load(),
            template_path: String::new(),
            template_note: None,
            open: false,
            draft: None,
            creating: false,
            template: String::new(),
            level: Level::Basic,
            foil_um: 35,
            baseline: None,
            rect_force: RectForce::default(),
        }
    }
}

impl Shell {
    /// The selected profile, from the user's store only.
    #[must_use]
    pub(crate) fn current_profile(&self) -> Option<Profile> {
        self.ui.profiles.book.get(&self.editors.profile)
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
        let Some(draft) = self.ui.profiles.book.get(&self.editors.profile) else {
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
        if self.ui.profiles.book.get(&self.editors.profile).is_none() {
            return;
        }
        self.ui.profiles.book.remove(&self.editors.profile);
        self.editors.profile.clear();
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
        let mut import_path = self.ui.profiles.template_path.clone();
        let mut noted = self.ui.profiles.template_note.clone();
        let baseline = self.ui.profiles.baseline.clone();
        let remembered = self.layout.windows.get("dfm-profile").copied();
        let (rect, event) = {
            let mut form = editor::Form {
                draft: &mut draft,
                creating,
                templates: &templates,
                template_id: &mut template_id,
                level: &mut level,
                foil_um: &mut foil_um,
                import_path: &mut import_path,
                note: noted.as_deref(),
                baseline: baseline.as_deref(),
            };
            editor::show(
                ctx,
                &self.localizer,
                self.theme,
                &mut form,
                editor::PROFILE_WINDOW,
                &mut self.ui.profiles.rect_force,
                remembered,
            )
        };
        self.ui.profiles.template_path = import_path.clone();
        if event.import {
            match self
                .ui
                .profiles
                .templates
                .import(std::path::Path::new(&import_path))
            {
                Ok(id) => {
                    template_id = id;
                    self.ui.profiles.template_path.clear();
                    noted = Some(self.localizer.tr("dfm-template-imported"));
                }
                Err(error) => noted = Some(error),
            }
        }
        if let Some(id) = event.delete {
            self.ui.profiles.templates.remove(&id);
            if template_id == id {
                template_id.clear();
            }
            noted = Some(self.localizer.tr("dfm-template-deleted"));
        }
        self.ui.profiles.template_note = noted;
        self.ui.profiles.template = template_id.clone();
        self.ui.profiles.level = level;
        self.ui.profiles.foil_um = foil_um;
        if event.save {
            let saved = editor::commit(
                &mut self.ui.profiles.book,
                &draft,
                creating,
                &template_id,
                level,
                foil_um,
                &templates,
            );
            self.editors.profile = saved.id;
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
