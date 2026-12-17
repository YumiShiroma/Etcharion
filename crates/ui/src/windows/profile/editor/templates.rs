//! The installed-template list and its rows.
//!
//! A valid file is a template row; a broken file stays here with its reason and
//! its Delete action instead of vanishing from the store.

use super::{Event, Form};
use crate::template_library::TemplateEntry;
use crate::*;
use etcharion_dfm::{Level, Template};

/// What a template row asked for.
pub(super) enum Choice {
    /// This row was picked.
    Pick,
    /// This template's file should be deleted.
    Delete(std::path::PathBuf),
}

/// One template row's text and state.
pub(super) struct OptionRow<'a> {
    /// Whether the row can be picked.
    enabled: bool,
    /// Whether this row is the current choice.
    selected: bool,
    /// Template or «Empty profile» name.
    name: &'a str,
    /// One-line origin hint.
    hint: &'a str,
    /// File to delete, for an entry in the store.
    delete: Option<std::path::PathBuf>,
}

/// Empty profile plus every file in the store, each with its delete action.
///
/// A file that did not validate stays in the list with its reason: it cannot be
/// picked, but it can be deleted instead of failing silently at import time.
pub(super) fn template_rows(
    ui: &mut egui::Ui,
    localizer: &etcharion_i18n::Localizer,
    theme: Theme,
    form: &mut Form,
    event: &mut Event,
) {
    let selected = form.template_id.clone();
    let enabled = true;
    if let Some(Choice::Pick) = empty_row(ui, localizer, theme, enabled, selected.is_empty()) {
        form.template_id.clear();
        if form.creating {
            form.draft.ipc_class = form.level.default_ipc_class();
        }
    }
    for entry in form.entries {
        match entry_row(
            ui,
            localizer,
            theme,
            form,
            entry,
            enabled,
            selected.as_str(),
        ) {
            Some(Choice::Pick) => {
                let id = entry.id.clone();
                *form.template_id = id;
                if form.creating {
                    form.draft.ipc_class = form.level.default_ipc_class();
                }
            }
            Some(Choice::Delete(path)) => event.delete = Some(path),
            None => {}
        }
    }
    if form.templates.is_empty() && form.entries.is_empty() {
        ui.add(
            egui::Label::new(
                egui::RichText::new(localizer.tr("dfm-template-none"))
                    .size(10.5)
                    .color(theme.text_tertiary()),
            )
            .truncate(),
        )
        .on_hover_text(localizer.tr("dfm-template-none"));
        ui.add(
            egui::Label::new(
                egui::RichText::new(localizer.tr("dfm-template-example"))
                    .size(10.5)
                    .color(theme.text_tertiary()),
            )
            .truncate(),
        );
        if super::picker_button(ui, localizer.tr("dfm-template-examples"), theme, true) {
            event.examples = true;
        }
    }
    if let Some(note) = form.note {
        ui.add(
            egui::Label::new(
                egui::RichText::new(note)
                    .size(10.5)
                    .color(theme.text_tertiary()),
            )
            .truncate(),
        );
    }
}

/// The «Empty profile» row at the top of the list.
fn empty_row(
    ui: &mut egui::Ui,
    localizer: &etcharion_i18n::Localizer,
    theme: Theme,
    enabled: bool,
    selected: bool,
) -> Option<Choice> {
    option(
        ui,
        localizer,
        theme,
        OptionRow {
            enabled,
            selected,
            name: &localizer.tr("dfm-profile-template-empty"),
            hint: &localizer.tr("dfm-profile-template-empty-hint"),
            delete: None,
        },
    )
}

/// One file in the store: a template row, or a broken row with its reason.
fn entry_row(
    ui: &mut egui::Ui,
    localizer: &etcharion_i18n::Localizer,
    theme: Theme,
    form: &Form,
    entry: &TemplateEntry,
    enabled: bool,
    selected: &str,
) -> Option<Choice> {
    let Some(template) = &entry.template else {
        let text = localizer.tr_args(
            "dfm-template-unreadable",
            &[
                ("name", entry.name.clone()),
                ("reason", entry.error.clone().unwrap_or_default()),
            ],
        );
        let hint = localizer.tr("dfm-template-broken-hint");
        return option(
            ui,
            localizer,
            theme,
            OptionRow {
                enabled: false,
                selected: false,
                name: &text,
                hint: &hint,
                delete: Some(entry.path.clone()),
            },
        );
    };
    let hint = localizer.tr_args(
        "dfm-profile-template-hint",
        &[
            ("date", template.retrieved.clone()),
            (
                "count",
                editable_rows(template, *form.level, *form.foil_um).to_string(),
            ),
        ],
    );
    option(
        ui,
        localizer,
        theme,
        OptionRow {
            enabled,
            selected: selected == template.id,
            name: &template.name,
            hint: &hint,
            delete: Some(entry.path.clone()),
        },
    )
}

/// How many of a template's rows this editor exposes.
pub(crate) fn editable_rows(template: &Template, level: Level, foil_um: u16) -> usize {
    let profile = template.create_profile("preview", "", level, foil_um, 2);
    profile
        .sources
        .keys()
        .filter(|key| {
            super::super::fields::FIELDS
                .iter()
                .any(|field| field.key == key.as_str())
        })
        .count()
}

/// One template choice with its name, its hint and, for a template, a delete.
fn option(
    ui: &mut egui::Ui,
    localizer: &etcharion_i18n::Localizer,
    theme: Theme,
    row: OptionRow,
) -> Option<Choice> {
    let OptionRow {
        enabled,
        selected,
        name,
        hint,
        delete,
    } = row;
    let mut choice = None;
    ui.horizontal(|ui| {
        if ui
            .add_enabled(enabled, egui::RadioButton::new(selected, ""))
            .clicked()
        {
            choice = Some(Choice::Pick);
        }
        let delete_width = if delete.is_some() { 56.0 } else { 0.0 };
        let name_width = (ui.available_width() - delete_width - 6.0).max(40.0);
        ui.allocate_ui(egui::vec2(name_width, 36.0), |ui| {
            ui.vertical(|ui| {
                let picked = ui.add(
                    egui::Label::new(egui::RichText::new(name).size(10.5).color(if selected {
                        theme.accent_strong()
                    } else {
                        theme.text()
                    }))
                    .truncate()
                    .sense(egui::Sense::click()),
                );
                if enabled && picked.clicked() {
                    choice = Some(Choice::Pick);
                }
                ui.add(
                    egui::Label::new(
                        egui::RichText::new(hint)
                            .size(10.5)
                            .color(theme.text_tertiary()),
                    )
                    .truncate(),
                );
            });
        });
        if let Some(id) = delete
            && ui
                .small_button(localizer.tr("dfm-template-delete"))
                .clicked()
        {
            choice = Some(Choice::Delete(id));
        }
    });
    choice
}
