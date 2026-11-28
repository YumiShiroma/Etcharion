//! New and edit DFM profiles: a name, a template and the limits a job uses.

use crate::*;
use etcharion_dfm::{Level, Profile, Template, ValueSource};

mod limits;

/// The profile editor, the creation wizard and the saved profile book.
#[derive(Debug)]
pub(crate) struct ProfileUi {
    /// Custom profiles, loaded once at start.
    pub(crate) book: crate::profile_book::ProfileBook,
    /// Whether the editor is open.
    pub(crate) open: bool,
    /// The profile being edited, if any.
    pub(crate) draft: Option<Profile>,
    /// Whether the window is creating a profile rather than editing one.
    pub(crate) creating: bool,
    /// Template chosen in the wizard; empty means an empty profile.
    pub(crate) template: String,
    /// Service level chosen in the wizard.
    pub(crate) level: Level,
    /// Copper foil chosen in the wizard.
    pub(crate) foil_um: u16,
}

impl Default for ProfileUi {
    fn default() -> Self {
        Self {
            book: crate::profile_book::ProfileBook::load(),
            open: false,
            draft: None,
            creating: false,
            template: String::new(),
            level: Level::Basic,
            foil_um: 35,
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
    }

    /// Opens the selected profile for editing.
    pub(crate) fn edit_profile(&mut self) {
        let Some(draft) = self.ui.profiles.book.get(&self.editors.profile) else {
            return;
        };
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
        let mut open = true;
        let creating = self.ui.profiles.creating;
        let mut template_id = self.ui.profiles.template.clone();
        let mut level = self.ui.profiles.level;
        let mut foil_um = self.ui.profiles.foil_um;
        // Templates are user files; the import window fills this list.
        let templates: Vec<Template> = Vec::new();
        let title = self.localizer.tr("dfm-profile-editor");
        let shown = window_above_chrome(title)
            .open(&mut open)
            .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
            .default_width(520.0)
            .resizable(false)
            .collapsible(false)
            .show(ctx, |ui| {
                egui::ScrollArea::vertical()
                    .max_height(520.0)
                    .show(ui, |ui| {
                        profile_form(
                            ui,
                            &self.localizer,
                            &self.theme,
                            &mut draft,
                            creating,
                            &templates,
                            &mut template_id,
                            &mut level,
                            &mut foil_um,
                        )
                    })
                    .inner
            });
        let (close, save) = shown
            .and_then(|response| response.inner)
            .unwrap_or((false, false));
        self.ui.profiles.template = template_id.clone();
        self.ui.profiles.level = level;
        self.ui.profiles.foil_um = foil_um;
        if save {
            if creating {
                draft = match templates.iter().find(|item| item.id == template_id) {
                    Some(template) => template.create_profile(
                        draft.id.clone(),
                        draft.name.clone(),
                        level,
                        foil_um,
                        draft.ipc_class,
                    ),
                    None => {
                        let mut empty = Profile::empty(draft.id.clone(), draft.name.clone());
                        empty.ipc_class = draft.ipc_class;
                        empty.apply_ipc();
                        empty
                    }
                };
            }
            self.editors.profile = draft.id.clone();
            self.ui.profiles.book.put(draft);
            self.ui.profiles.open = false;
            self.ui.profiles.creating = false;
        } else if close || !open {
            self.ui.profiles.open = false;
        } else {
            self.ui.profiles.draft = Some(draft);
            self.ui.profiles.creating = creating;
        }
    }
}

/// The form inside the profile window: name, origin and limits.
#[allow(clippy::too_many_arguments)]
fn profile_form(
    ui: &mut egui::Ui,
    localizer: &etcharion_i18n::Localizer,
    theme: &Theme,
    draft: &mut Profile,
    creating: bool,
    templates: &[Template],
    template_id: &mut String,
    level: &mut Level,
    foil_um: &mut u16,
) -> (bool, bool) {
    let mut close = false;
    let mut save = false;
    ui.horizontal(|ui| {
        ui.label(localizer.tr("dfm-profile-name"));
        ui.add(egui::TextEdit::singleline(&mut draft.name).desired_width(260.0));
    });
    ui.label(
        egui::RichText::new(format!("{}: {}", localizer.tr("dfm-profile-id"), draft.id))
            .size(9.5)
            .color(theme.text_tertiary()),
    );
    if creating {
        creation_choices(
            ui,
            localizer,
            templates,
            template_id,
            level,
            foil_um,
            &mut draft.ipc_class,
        );
    } else if let Some(origin) = origin_text(localizer, templates, draft) {
        ui.label(
            egui::RichText::new(origin)
                .size(9.5)
                .color(theme.text_tertiary()),
        );
    }
    let changed_class = ipc_choices(ui, localizer, &mut draft.ipc_class);
    if changed_class {
        draft.refill_ipc();
    }
    ui.separator();
    limits::limits(ui, localizer, draft);
    if !draft.checks_anything() {
        ui.label(
            egui::RichText::new(localizer.tr("dfm-profile-unset-all"))
                .size(10.0)
                .color(theme.warn()),
        );
    }
    ui.separator();
    ui.horizontal(|ui| {
        if ui.button(localizer.tr("cancel")).clicked() {
            close = true;
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let text = localizer.tr("reports-save");
            if crate::widgets::bordered_button(
                ui,
                egui::Button::new(
                    egui::RichText::new(text)
                        .strong()
                        .color(theme.accent_strong()),
                )
                .fill(theme.accent_soft()),
                egui::Stroke::new(1.0, theme.accent_line()),
                4,
            )
            .clicked()
            {
                save = true;
            }
        });
    });
    (close, save)
}

/// The template, level and foil choices of the creation wizard.
fn creation_choices(
    ui: &mut egui::Ui,
    localizer: &etcharion_i18n::Localizer,
    templates: &[Template],
    template_id: &mut String,
    level: &mut Level,
    foil_um: &mut u16,
    ipc_class: &mut u8,
) {
    ui.separator();
    ui.label(
        egui::RichText::new(localizer.tr("dfm-profile-template"))
            .size(10.0)
            .color(ui.visuals().weak_text_color()),
    );
    ui.horizontal_wrapped(|ui| {
        for template in templates {
            if ui
                .selectable_label(*template_id == template.id, template.name.as_str())
                .clicked()
            {
                *template_id = template.id.clone();
                *ipc_class = level.default_ipc_class();
            }
        }
        if ui
            .selectable_label(
                template_id.is_empty(),
                localizer.tr("dfm-profile-template-empty"),
            )
            .clicked()
        {
            template_id.clear();
        }
    });
    ui.horizontal(|ui| {
        ui.label(localizer.tr("dfm-profile-level"));
        for option in Level::ALL {
            let label = match option {
                Level::Basic => localizer.tr("dfm-level-basic"),
                Level::Advanced => localizer.tr("dfm-level-advanced"),
                Level::Extreme => localizer.tr("dfm-level-extreme"),
            };
            if ui.selectable_label(*level == option, label).clicked() {
                *level = option;
                *ipc_class = option.default_ipc_class();
            }
        }
    });
    if let Some(template) = templates.iter().find(|item| item.id == *template_id)
        && template.varies_by_foil()
    {
        ui.horizontal(|ui| {
            ui.label(localizer.tr("dfm-profile-foil"));
            for foil in template.foils() {
                let label = format!("{foil} µm");
                if ui.selectable_label(*foil_um == foil, label).clicked() {
                    *foil_um = foil;
                }
            }
        });
    }
    if let Some(template) = templates.iter().find(|item| item.id == *template_id) {
        ui.label(
            egui::RichText::new(&template.level_note)
                .size(9.5)
                .color(ui.visuals().weak_text_color()),
        );
    }
}

/// Three IPC classes, each with the product it is meant for.
///
/// Returns whether the class moved, so the caller re-fills only the values whose
/// source says IPC.
fn ipc_choices(ui: &mut egui::Ui, localizer: &etcharion_i18n::Localizer, class: &mut u8) -> bool {
    let before = *class;
    ui.horizontal_wrapped(|ui| {
        ui.label(localizer.tr("dfm-profile-ipc-class"));
        for option in 1..=3 {
            let label = match option {
                1 => localizer.tr("dfm-ipc-class-1"),
                2 => localizer.tr("dfm-ipc-class-2"),
                _ => localizer.tr("dfm-ipc-class-3"),
            };
            ui.selectable_value(class, option, label);
        }
    });
    let hint = match *class {
        1 => localizer.tr("dfm-ipc-class-1-hint"),
        2 => localizer.tr("dfm-ipc-class-2-hint"),
        _ => localizer.tr("dfm-ipc-class-3-hint"),
    };
    ui.label(
        egui::RichText::new(hint)
            .size(9.5)
            .color(ui.visuals().weak_text_color()),
    );
    before != *class
}

/// The template, level and foil a profile was created from.
fn origin_text(
    localizer: &etcharion_i18n::Localizer,
    templates: &[Template],
    profile: &Profile,
) -> Option<String> {
    for source in profile.sources.values() {
        if let ValueSource::Template {
            template,
            level,
            foil_um,
        } = source
        {
            let name = templates
                .iter()
                .find(|item| &item.id == template)
                .map_or_else(|| template.clone(), |item| item.name.clone());
            let level = level_label(localizer, level);
            let foil = foil_um.map_or_else(
                || localizer.tr("dfm-profile-foil-any"),
                |foil| format!("{foil} µm"),
            );
            return Some(format!(
                "{}: {name} · {level} · {foil}",
                localizer.tr("dfm-profile-source-template")
            ));
        }
    }
    profile
        .sources
        .values()
        .any(|source| *source == ValueSource::Manual)
        .then(|| localizer.tr("dfm-profile-source-manual"))
}

/// A level identifier as the window spells it.
pub(crate) fn level_label(localizer: &etcharion_i18n::Localizer, level: &str) -> String {
    match level {
        "basic" => localizer.tr("dfm-level-basic"),
        "advanced" => localizer.tr("dfm-level-advanced"),
        _ => localizer.tr("dfm-level-extreme"),
    }
}
