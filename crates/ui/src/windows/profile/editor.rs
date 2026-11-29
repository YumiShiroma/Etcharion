//! The two-column DFM profile window: identity on the left, effect on the right.
//!
//! The size belongs to the window (see `docs/shell.md`): a default, a minimum
//! and a maximum beside the window, `max_size` every frame, and the target rect
//! forced for the first two frames. Below [`NARROW`] points the two columns are
//! rebuilt as one stack inside a single scroll area instead of asking for a
//! wider frame.
//!
//! The body is a plain function over a [`Form`], so `egui_kittest` can draw it
//! without a `Shell`, a GPU or a board. The shell only applies the returned
//! [`Event`] to the profile book and the template library.

use super::summary;
use crate::windows::stable_window::{
    RectForce, WindowSize, bound_content, keep_window_rect, sized_window,
};
use crate::*;
use etcharion_dfm::{Level, Profile, Template};

/// The stable size of the profile window: two columns open at 780 by 620, a
/// drag may reach 1040 by 900, and below 560 columns 620 is too narrow to read.
pub(crate) const PROFILE_WINDOW: WindowSize =
    WindowSize::new([780.0, 620.0], [560.0, 620.0], [1040.0, 900.0]);
/// Below this content width the two columns become one stack.
const NARROW: f32 = 720.0;
/// Height the footer needs under the body.
const FOOTER: f32 = 46.0;
/// Share of the content width the identity column takes.
const IDENTITY_SHARE: f32 = 0.46;

/// The state the body reads and writes, borrowed from [`super::ProfileUi`].
pub(super) struct Form<'a> {
    /// The profile being edited, or the empty draft a creation starts from.
    pub(super) draft: &'a mut Profile,
    /// Whether this window will create a profile rather than save one.
    pub(super) creating: bool,
    /// Templates the user installed.
    pub(super) templates: &'a [Template],
    /// Template chosen in the creation window; empty means an empty profile.
    pub(super) template_id: &'a mut String,
    /// Service level chosen in the creation window.
    pub(super) level: &'a mut Level,
    /// Copper foil chosen in the creation window.
    pub(super) foil_um: &'a mut u16,
    /// Path chosen in the import row, or typed behind «or paste a path».
    pub(super) import_path: &'a mut String,
    /// Whether the paste-a-path field is open.
    pub(super) paste: &'a mut bool,
    /// What the window may show of a chosen path.
    pub(super) privacy: &'a crate::privacy::Privacy,
    /// Result of the last import or delete.
    pub(super) note: Option<&'a str>,
    /// The state the window opened with, for the dirty note.
    pub(super) baseline: Option<&'a str>,
    /// Whether the delete confirmation is open.
    pub(super) confirm_delete: &'a mut bool,
}

/// What one frame of the window asked for.
#[derive(Clone, Debug, Default)]
pub(super) struct Event {
    /// Close without saving.
    pub(super) close: bool,
    /// Save or create.
    pub(super) save: bool,
    /// Open the template picker.
    pub(super) choose: bool,
    /// Import the chosen template path.
    pub(super) import: bool,
    /// Delete the template with this identifier.
    pub(super) delete: Option<String>,
    /// Delete the profile being edited.
    pub(super) remove_profile: bool,
}

/// Draws the window and returns the rect Layout keeps and the frame's event.
pub(super) fn show(
    ctx: &egui::Context,
    localizer: &etcharion_i18n::Localizer,
    theme: Theme,
    form: &mut Form,
    size: WindowSize,
    force: &mut RectForce,
    remembered: Option<[f32; 4]>,
) -> ([f32; 4], Event) {
    let screen = ctx.content_rect();
    let typing = ctx.egui_wants_keyboard_input();
    let focused = ctx.memory(|memory| memory.focused());
    if let Some(path) = dropped_template(ctx) {
        *form.import_path = path.display().to_string();
    }
    let target = size.open_rect(remembered, screen);
    let forcing = force.step(true, target);
    let mut open = true;
    let window = sized_window(
        localizer.tr("dfm-profile-editor"),
        "dfm-profile",
        size,
        target,
        forcing,
    )
    .open(&mut open);
    let shown = window.show(ctx, |ui| {
        let content = bound_content(ui, target);
        body(ui, localizer, theme, form, content)
    });
    let keep = keep_window_rect(force, size, window_rect(&shown), target, forcing, screen);
    let mut event = shown.and_then(|inner| inner.inner).unwrap_or_default();
    if !open || ctx.input(|input| input.key_pressed(egui::Key::Escape)) && !ctx.any_popup_open() {
        event.close = true;
    }
    if ctx.input(|input| input.key_pressed(egui::Key::Enter)) && !typing && focused.is_none() {
        event.save = true;
    }
    (keep, event)
}

/// The body: columns or a stack, then the fixed footer.
fn body(
    ui: &mut egui::Ui,
    localizer: &etcharion_i18n::Localizer,
    theme: Theme,
    form: &mut Form,
    content: f32,
) -> Event {
    let mut event = Event::default();
    let height = (content - FOOTER).max(120.0);
    if ui.available_width() < NARROW {
        narrow_body(ui, localizer, theme, form, height, &mut event);
    } else {
        wide_body(ui, localizer, theme, form, height, &mut event);
    }
    footer(ui, localizer, theme, form, &mut event);
    event
}

/// Two columns, each with its own scroll area.
fn wide_body(
    ui: &mut egui::Ui,
    localizer: &etcharion_i18n::Localizer,
    theme: Theme,
    form: &mut Form,
    height: f32,
    event: &mut Event,
) {
    let width = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(egui::vec2(width, height), egui::Sense::hover());
    let divider = 1.0;
    let left_width = ((width - divider) * IDENTITY_SHARE).floor().max(200.0);
    let left_rect = egui::Rect::from_min_size(rect.min, egui::vec2(left_width, height));
    let right_rect = egui::Rect::from_min_max(
        egui::pos2(rect.left() + left_width + divider, rect.top()),
        rect.max,
    );
    ui.painter().rect_filled(right_rect, 0, theme.row_alt());
    ui.painter().vline(
        rect.left() + left_width + 0.5,
        rect.y_range(),
        egui::Stroke::new(1.0, theme.panel_stroke()),
    );
    let mut left = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(left_rect.shrink2(egui::vec2(14.0, 10.0)))
            .layout(egui::Layout::top_down(egui::Align::Min)),
    );
    egui::ScrollArea::vertical()
        .id_salt("dfm-profile-identity")
        .max_height(height - 20.0)
        .auto_shrink([false, false])
        .show(&mut left, |ui| {
            ui.set_width(column_width(ui.available_width(), &ui.spacing().scroll));
            identity(ui, localizer, theme, form, event);
        });
    let mut right = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(right_rect.shrink2(egui::vec2(12.0, 8.0)))
            .layout(egui::Layout::top_down(egui::Align::Min)),
    );
    egui::ScrollArea::vertical()
        .id_salt("dfm-profile-checks")
        .max_height(height - 16.0)
        .auto_shrink([false, false])
        .show(&mut right, |ui| {
            ui.set_width(column_width(ui.available_width(), &ui.spacing().scroll));
            effect_column(ui, localizer, theme, form);
        });
}

/// One scroll area, identity above the effect.
fn narrow_body(
    ui: &mut egui::Ui,
    localizer: &etcharion_i18n::Localizer,
    theme: Theme,
    form: &mut Form,
    height: f32,
    event: &mut Event,
) {
    egui::ScrollArea::vertical()
        .id_salt("dfm-profile-stack")
        .max_height(height)
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.set_width(column_width(ui.available_width(), &ui.spacing().scroll));
            identity(ui, localizer, theme, form, event);
            ui.add_space(6.0);
            ui.separator();
            ui.add_space(4.0);
            effect_column(ui, localizer, theme, form);
        });
}

/// The width a column may draw in: the floating bar's width and gap stay
/// outside it, so a right-aligned value never ends under the handle.
fn column_width(available: f32, scroll: &egui::style::ScrollStyle) -> f32 {
    crate::widgets::scroll_content_width(available, scroll)
}

/// The first dropped path that names a template, when one was dropped.
fn dropped_template(ctx: &egui::Context) -> Option<std::path::PathBuf> {
    ctx.input(|input| {
        input.raw.dropped_files.iter().find_map(|file| {
            let path = file.path();
            crate::files::is_template_file(path).then(|| path.to_path_buf())
        })
    })
}

/// The effect column: a derived profile while creating, the edited one after.
fn effect_column(
    ui: &mut egui::Ui,
    localizer: &etcharion_i18n::Localizer,
    theme: Theme,
    form: &mut Form,
) {
    if form.creating {
        let mut preview = summary::preview(
            form.draft,
            form.templates,
            form.template_id,
            *form.level,
            *form.foil_um,
        );
        summary::effect(ui, localizer, theme, &mut preview, false, form.templates);
    } else {
        summary::effect(ui, localizer, theme, form.draft, true, form.templates);
    }
}

/// The left column: name, template, level, foil and class.
fn identity(
    ui: &mut egui::Ui,
    localizer: &etcharion_i18n::Localizer,
    theme: Theme,
    form: &mut Form,
    event: &mut Event,
) {
    heading(ui, localizer, theme, "dfm-profile-identity");
    name_row(ui, localizer, theme, form);
    ui.add_space(6.0);
    sub_heading(ui, localizer, theme, "dfm-profile-template");
    template_rows(ui, localizer, theme, form, event);
    import_row(ui, localizer, theme, form, event);
    sub_heading(ui, localizer, theme, "dfm-profile-level");
    level_rows(ui, localizer, theme, form);
    sub_heading(ui, localizer, theme, "dfm-profile-foil");
    foil_rows(ui, localizer, theme, form);
    sub_heading(ui, localizer, theme, "dfm-profile-ipc-class");
    ipc_rows(ui, localizer, theme, form);
}

/// A section heading with a rule after it.
fn heading(
    ui: &mut egui::Ui,
    localizer: &etcharion_i18n::Localizer,
    theme: Theme,
    key: &'static str,
) {
    let response = ui
        .add(
            egui::Label::new(
                egui::RichText::new(localizer.tr(key).to_uppercase())
                    .size(9.0)
                    .strong()
                    .color(theme.text_secondary()),
            )
            .truncate(),
        )
        .rect;
    let start = response.right() + 6.0;
    let end = ui.max_rect().right();
    if end > start {
        ui.painter().hline(
            egui::Rangef::new(start, end),
            response.center().y,
            egui::Stroke::new(1.0, theme.panel_stroke()),
        );
    }
    ui.add_space(3.0);
}

/// A group's heading inside the identity column.
fn sub_heading(
    ui: &mut egui::Ui,
    localizer: &etcharion_i18n::Localizer,
    theme: Theme,
    key: &'static str,
) {
    ui.add_space(7.0);
    ui.add(
        egui::Label::new(
            egui::RichText::new(localizer.tr(key))
                .size(9.0)
                .strong()
                .color(theme.text_tertiary()),
        )
        .truncate(),
    );
    ui.add_space(3.0);
}

/// The name field and the identifier it will be saved under.
fn name_row(
    ui: &mut egui::Ui,
    localizer: &etcharion_i18n::Localizer,
    theme: Theme,
    form: &mut Form,
) {
    ui.horizontal(|ui| {
        ui.add_sized(
            egui::vec2(64.0, 20.0),
            egui::Label::new(
                egui::RichText::new(localizer.tr("dfm-profile-name"))
                    .size(10.0)
                    .color(theme.text_secondary()),
            )
            .truncate(),
        );
        let width = ui.available_width();
        ui.add(egui::TextEdit::singleline(&mut form.draft.name).desired_width(width));
    });
    ui.add(
        egui::Label::new(
            egui::RichText::new(format!(
                "{} {}",
                localizer.tr("dfm-profile-id"),
                form.draft.id
            ))
            .size(9.0)
            .color(theme.text_tertiary()),
        )
        .truncate(),
    );
}

/// What a template row asked for.
enum Choice {
    /// This row was picked.
    Pick,
    /// This template's file should be deleted.
    Delete(String),
}

/// One template row's text and state.
struct OptionRow<'a> {
    /// Whether the row can be picked.
    enabled: bool,
    /// Whether this row is the current choice.
    selected: bool,
    /// Template or «Empty profile» name.
    name: &'a str,
    /// One-line origin hint.
    hint: &'a str,
    /// Identifier to delete, for an installed template.
    delete: Option<String>,
}

/// Empty profile plus every installed template, each with its delete action.
fn template_rows(
    ui: &mut egui::Ui,
    localizer: &etcharion_i18n::Localizer,
    theme: Theme,
    form: &mut Form,
    event: &mut Event,
) {
    let recorded = form
        .draft
        .template_origin()
        .map_or_else(String::new, |origin| origin.0);
    let selected = if form.creating {
        form.template_id.clone()
    } else {
        recorded
    };
    let enabled = form.creating;
    match option(
        ui,
        localizer,
        theme,
        OptionRow {
            enabled,
            selected: selected.is_empty(),
            name: &localizer.tr("dfm-profile-template-empty"),
            hint: &localizer.tr("dfm-profile-template-empty-hint"),
            delete: None,
        },
    ) {
        Some(Choice::Pick) => {
            form.template_id.clear();
            form.draft.ipc_class = form.level.default_ipc_class();
        }
        Some(Choice::Delete(_)) | None => {}
    }
    for template in form.templates {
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
        match option(
            ui,
            localizer,
            theme,
            OptionRow {
                enabled,
                selected: selected == template.id,
                name: &template.name,
                hint: &hint,
                delete: Some(template.id.clone()),
            },
        ) {
            Some(Choice::Pick) => {
                *form.template_id = template.id.clone();
                form.draft.ipc_class = form.level.default_ipc_class();
            }
            Some(Choice::Delete(id)) => event.delete = Some(id),
            None => {}
        }
    }
    if form.templates.is_empty() {
        ui.add(
            egui::Label::new(
                egui::RichText::new(localizer.tr("dfm-template-none"))
                    .size(9.0)
                    .color(theme.text_tertiary()),
            )
            .truncate(),
        )
        .on_hover_text(localizer.tr("dfm-template-none"));
        ui.add(
            egui::Label::new(
                egui::RichText::new(localizer.tr("dfm-template-example"))
                    .size(9.0)
                    .color(theme.text_tertiary()),
            )
            .truncate(),
        );
    }
    if let Some(note) = form.note {
        ui.add(
            egui::Label::new(
                egui::RichText::new(note)
                    .size(9.0)
                    .color(theme.text_tertiary()),
            )
            .truncate(),
        );
    }
}

/// How many of a template's rows this editor exposes.
fn editable_rows(template: &Template, level: Level, foil_um: u16) -> usize {
    let profile = template.create_profile("preview", "", level, foil_um, 2);
    profile
        .sources
        .keys()
        .filter(|key| {
            super::fields::FIELDS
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
        ui.allocate_ui(egui::vec2(name_width, 26.0), |ui| {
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
                            .size(9.0)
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

/// The template picker row: Choose…, the chosen file's name and Import.
///
/// The path itself is never printed: the row shows the file name, or the
/// neutral phrase when the folder is private. Pasting survives behind a small
/// toggle for a session with no pointer.
fn import_row(
    ui: &mut egui::Ui,
    localizer: &etcharion_i18n::Localizer,
    theme: Theme,
    form: &mut Form,
    event: &mut Event,
) {
    ui.add_space(4.0);
    ui.horizontal(|ui| {
        if picker_button(ui, localizer.tr("dfm-template-choose-button"), theme, true) {
            event.choose = true;
        }
        let import_width = 64.0;
        let label_width = (ui.available_width() - import_width - 6.0).max(40.0);
        ui.allocate_ui_with_layout(
            egui::vec2(label_width, 20.0),
            egui::Layout::left_to_right(egui::Align::Center),
            |ui| {
                ui.add(
                    egui::Label::new(
                        egui::RichText::new(chosen_label(
                            form.import_path,
                            form.privacy,
                            localizer,
                        ))
                        .size(10.0)
                        .color(theme.text_secondary()),
                    )
                    .truncate(),
                );
            },
        );
        let chosen = !form.import_path.trim().is_empty();
        if picker_button(ui, localizer.tr("dfm-profile-import"), theme, chosen) {
            event.import = true;
        }
    });
    let mut paste = *form.paste;
    if ui
        .checkbox(
            &mut paste,
            egui::RichText::new(localizer.tr("dfm-template-paste"))
                .size(9.0)
                .color(theme.text_tertiary()),
        )
        .changed()
    {
        *form.paste = paste;
    }
    if paste {
        ui.add(
            egui::TextEdit::singleline(form.import_path)
                .desired_width(ui.available_width())
                .hint_text(localizer.tr("dfm-template-path")),
        );
    }
}

/// A small bordered button in the window's palette; `enabled` greys it out.
fn picker_button(ui: &mut egui::Ui, label: String, theme: Theme, enabled: bool) -> bool {
    ui.add_enabled_ui(enabled, |ui| {
        crate::widgets::bordered_button(
            ui,
            egui::Button::new(egui::RichText::new(label).size(10.0).color(if enabled {
                theme.text()
            } else {
                theme.text_tertiary()
            })),
            egui::Stroke::new(1.0, theme.panel_stroke()),
            4,
        )
        .clicked()
    })
    .inner
}

/// What the import row says about the chosen path.
fn chosen_label(
    path: &str,
    privacy: &crate::privacy::Privacy,
    localizer: &etcharion_i18n::Localizer,
) -> String {
    let path = path.trim();
    if path.is_empty() {
        return localizer.tr("dfm-template-nothing-chosen");
    }
    let path = std::path::Path::new(path);
    if privacy.covers(path) {
        return localizer.tr("dfm-template-private");
    }
    path.file_name().map_or_else(
        || path.display().to_string(),
        |name| name.to_string_lossy().into_owned(),
    )
}

/// The levels the selected template publishes, with the chosen level's note.
///
/// A table that sells one service shows one chip: an empty column would look
/// like a missing value rather than a fabricator that does not tier.
fn level_rows(
    ui: &mut egui::Ui,
    localizer: &etcharion_i18n::Localizer,
    theme: Theme,
    form: &mut Form,
) {
    let template = form
        .templates
        .iter()
        .find(|item| item.id == *form.template_id);
    let levels = template.map_or_else(|| Level::ALL.to_vec(), Template::levels);
    if !levels.contains(form.level) {
        *form.level = levels[0];
    }
    ui.horizontal_wrapped(|ui| {
        if let Some(kind) = template.and_then(|template| template.board_type) {
            let hint = template
                .map(|template| template.name.clone())
                .unwrap_or_default();
            board_type_chip(ui, theme, kind.id(), &hint);
        }
        for option in levels {
            let label = super::level_label(localizer, option.id());
            let clicked = ui
                .add_enabled_ui(form.creating, |ui| {
                    chip(ui, theme, *form.level == option, &label)
                })
                .inner;
            if clicked {
                *form.level = option;
                form.draft.ipc_class = option.default_ipc_class();
            }
        }
    });
    if let Some(hint) = level_hint(template, *form.level) {
        ui.add(
            egui::Label::new(
                egui::RichText::new(hint.clone())
                    .size(9.0)
                    .color(theme.text_tertiary()),
            )
            .truncate(),
        )
        .on_hover_text(hint);
    }
    ui.add_space(2.0);
}

/// The board type as a passive chip, beside the level and foil.
fn board_type_chip(ui: &mut egui::Ui, theme: Theme, kind: &str, hint: &str) {
    let chip = egui::Frame::NONE
        .fill(theme.accent_soft())
        .stroke(egui::Stroke::new(1.0, theme.accent_line()))
        .corner_radius(4.0)
        .inner_margin(egui::Margin::symmetric(6, 2));
    chip.show(ui, |ui| {
        ui.label(
            egui::RichText::new(kind)
                .size(10.5)
                .color(theme.accent_strong()),
        );
    })
    .response
    .on_hover_text(hint);
}

/// The one-line note a template prints for a level.
fn level_hint(template: Option<&Template>, level: Level) -> Option<String> {
    let note = &template?.level_note;
    let part = note.split(';').nth(level.index())?.trim();
    (!part.is_empty()).then(|| part.to_owned())
}

/// Every foil the selected template publishes, with one hint line.
fn foil_rows(
    ui: &mut egui::Ui,
    localizer: &etcharion_i18n::Localizer,
    theme: Theme,
    form: &mut Form,
) {
    let template = form
        .templates
        .iter()
        .find(|item| item.id == *form.template_id);
    let foils = template.map_or_else(Vec::new, Template::foils);
    ui.horizontal_wrapped(|ui| {
        for foil in &foils {
            let label = format!("{foil} µm");
            let clicked = ui
                .add_enabled_ui(form.creating, |ui| {
                    chip(ui, theme, *form.foil_um == *foil, &label)
                })
                .inner;
            if clicked {
                *form.foil_um = *foil;
            }
        }
        if foils.is_empty() {
            ui.add(
                egui::Label::new(
                    egui::RichText::new(localizer.tr("dfm-profile-foil-any"))
                        .size(9.5)
                        .color(theme.text_tertiary()),
                )
                .truncate(),
            );
        }
    });
    if !foils.is_empty() {
        ui.add(
            egui::Label::new(
                egui::RichText::new(
                    foils
                        .iter()
                        .map(|foil| foil.to_string())
                        .collect::<Vec<_>>()
                        .join(" · ")
                        + " µm",
                )
                .size(9.0)
                .color(theme.text_tertiary()),
            )
            .truncate(),
        );
    }
}

/// The three IPC classes, each with its one-line product hint.
fn ipc_rows(
    ui: &mut egui::Ui,
    localizer: &etcharion_i18n::Localizer,
    theme: Theme,
    form: &mut Form,
) {
    for class in 1..=3 {
        let hint_key = match class {
            1 => "dfm-ipc-class-1-hint",
            2 => "dfm-ipc-class-2-hint",
            _ => "dfm-ipc-class-3-hint",
        };
        let chip_key = match class {
            1 => "dfm-ipc-class-1",
            2 => "dfm-ipc-class-2",
            _ => "dfm-ipc-class-3",
        };
        ui.horizontal(|ui| {
            if chip(
                ui,
                theme,
                form.draft.ipc_class == class,
                &localizer.tr(chip_key),
            ) {
                form.draft.ipc_class = class;
                if !form.creating {
                    form.draft.refill_ipc();
                }
            }
            ui.add(
                egui::Label::new(
                    egui::RichText::new(localizer.tr(hint_key))
                        .size(9.0)
                        .color(theme.text_tertiary()),
                )
                .truncate(),
            )
            .on_hover_text(localizer.tr(hint_key));
        });
        ui.add_space(1.0);
    }
}

/// A chip button in the window's palette.
fn chip(ui: &mut egui::Ui, theme: Theme, selected: bool, label: &str) -> bool {
    let text = egui::RichText::new(label).size(10.5).color(if selected {
        theme.accent_strong()
    } else {
        theme.text_secondary()
    });
    crate::widgets::bordered_button(
        ui,
        egui::Button::new(text)
            .fill(if selected {
                theme.accent_soft()
            } else {
                egui::Color32::TRANSPARENT
            })
            .min_size(egui::vec2(0.0, 22.0)),
        egui::Stroke::new(
            1.0,
            if selected {
                theme.accent_line()
            } else {
                theme.panel_stroke()
            },
        ),
        4,
    )
    .clicked()
}

/// The footer: the row counts, the dirty note and the two actions.
fn footer(
    ui: &mut egui::Ui,
    localizer: &etcharion_i18n::Localizer,
    theme: Theme,
    form: &mut Form,
    event: &mut Event,
) {
    let counts = if form.creating {
        summary::counts(&summary::preview(
            form.draft,
            form.templates,
            form.template_id,
            *form.level,
            *form.foil_um,
        ))
    } else {
        summary::counts(form.draft)
    };
    ui.add_space(2.0);
    ui.horizontal(|ui| {
        if !form.creating {
            if *form.confirm_delete {
                ui.label(
                    egui::RichText::new(localizer.tr("dfm-profile-delete-confirm"))
                        .size(9.0)
                        .color(theme.danger()),
                );
                if ui.button(localizer.tr("action-delete")).clicked() {
                    event.remove_profile = true;
                    *form.confirm_delete = false;
                }
                if ui.button(localizer.tr("cancel")).clicked() {
                    *form.confirm_delete = false;
                }
            } else if ui.button(localizer.tr("action-delete")).clicked() {
                *form.confirm_delete = true;
            }
        }
        let text = localizer.tr_args(
            "dfm-profile-limit-count",
            &[
                ("checked", counts.checked().to_string()),
                ("unchecked", counts.unset.to_string()),
                ("total", counts.total().to_string()),
            ],
        );
        ui.add(
            egui::Label::new(
                egui::RichText::new(text)
                    .size(9.0)
                    .color(theme.text_tertiary()),
            )
            .truncate(),
        );
        if is_dirty(form) {
            ui.add(
                egui::Label::new(
                    egui::RichText::new(localizer.tr("dfm-profile-dirty"))
                        .size(9.0)
                        .color(theme.warn()),
                )
                .truncate(),
            );
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let primary = if form.creating {
                "save-create"
            } else {
                "reports-save"
            };
            if crate::widgets::bordered_button(
                ui,
                egui::Button::new(
                    egui::RichText::new(localizer.tr(primary))
                        .strong()
                        .color(theme.accent_strong()),
                )
                .fill(theme.accent_soft()),
                egui::Stroke::new(1.0, theme.accent_line()),
                4,
            )
            .clicked()
            {
                event.save = true;
            }
            if ui.button(localizer.tr("cancel")).clicked() {
                event.close = true;
            }
        });
    });
}

/// The state a window opened with, compared every frame for the dirty note.
pub(super) fn fingerprint(
    draft: &Profile,
    template_id: &str,
    level: Level,
    foil_um: u16,
) -> String {
    let json = serde_json::to_string(draft).unwrap_or_else(|_| String::new());
    format!("{template_id}|{}|{foil_um}|{json}", level.id())
}

/// Whether anything changed since the window opened.
fn is_dirty(form: &Form) -> bool {
    form.baseline.is_some_and(|baseline| {
        baseline != fingerprint(form.draft, form.template_id, *form.level, *form.foil_um)
    })
}

/// The profile written when Save or Create is pressed, through one store write.
pub(super) fn commit(
    book: &mut crate::profile_book::ProfileBook,
    draft: &Profile,
    creating: bool,
    template_id: &str,
    level: Level,
    foil_um: u16,
    templates: &[Template],
) -> Profile {
    let saved = if creating {
        match templates.iter().find(|item| item.id == template_id) {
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
        }
    } else {
        draft.clone()
    };
    book.put(saved.clone());
    saved
}

#[cfg(test)]
mod tests;
