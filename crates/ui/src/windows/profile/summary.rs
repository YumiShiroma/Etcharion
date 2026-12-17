//! What a profile will check, grouped by where every value came from.
//!
//! The right column of the profile window is a summary: a template, level,
//! foil or class chosen in the left column changes these numbers on the same
//! frame, and the profile on disk is not touched. In the editing window a row
//! keeps its drag field, and an edit moves it to «Set manually» as before.
//!
//! Every row of the summary is one limit the editor can set, so the group
//! counts add up to the row count the footer prints. Three profile values with
//! no editor row (`aspect_max`, `paste_area_ratio_min`, `microvia_aspect_max`)
//! are checked by rules but are not counted here; the mockup's open question
//! records that gap.

use crate::*;
use etcharion_dfm::{ConductorCondition, Level, NotChecked, Profile, Template, ValueSource};

use super::fields::{FIELDS, Field, Kind};

/// Where a row belongs.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Group {
    /// Copied from the template, including its guideline rows.
    Template,
    /// Filled from an IPC standard.
    Ipc,
    /// Typed by the user.
    Manual,
    /// No rule can use it.
    Unset,
}

/// The groups in the order the column prints them.
const GROUPS: [Group; 4] = [Group::Template, Group::Ipc, Group::Manual, Group::Unset];

/// Where one row's value came from, as the dock's source column names it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum LimitSource {
    /// Copied from the template, including its guideline rows.
    Template,
    /// Filled from an IPC standard.
    Ipc,
    /// Typed by the user.
    Manual,
    /// No rule can use it.
    Unchecked,
}

/// One row of the dock's limits table: its name, its value and its source.
pub(crate) struct LimitRow {
    /// The row's name in the interface language.
    pub(crate) label: String,
    /// The value in millimetres, or the localised "not checked".
    pub(crate) value: String,
    /// Where the value came from.
    pub(crate) source: LimitSource,
    /// The standard's own name for an IPC row, such as `IPC-6012F`.
    pub(crate) detail: Option<String>,
    /// Why an unchecked row is not checked, for its tooltip.
    pub(crate) note: Option<String>,
}

/// Rows per group.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Counts {
    /// Copied from the template.
    pub(crate) template: usize,
    /// Filled from an IPC standard.
    pub(crate) ipc: usize,
    /// Typed by the user.
    pub(crate) manual: usize,
    /// Not checked.
    pub(crate) unset: usize,
}

impl Counts {
    /// Rows a rule will read.
    pub(crate) fn checked(self) -> usize {
        self.template + self.ipc + self.manual
    }

    /// Every row in the column.
    pub(crate) fn total(self) -> usize {
        self.checked() + self.unset
    }
}

/// Every row of the editor's table with its value and its source.
///
/// The dock's limits table and the profile window's summary read the same
/// [`FIELDS`] and the same [`group_of`], so the dock cannot count a row the
/// profile window does not show or name a source the window disagrees with.
pub(crate) fn rows(profile: &Profile, localizer: &etcharion_i18n::Localizer) -> Vec<LimitRow> {
    FIELDS
        .iter()
        .map(|field| {
            let source = match group_of(profile, field.key) {
                Group::Template => LimitSource::Template,
                Group::Ipc => LimitSource::Ipc,
                Group::Manual => LimitSource::Manual,
                Group::Unset => LimitSource::Unchecked,
            };
            let detail = match profile
                .sources
                .get(field.key)
                .or_else(|| profile.sources.get(format!("{}[0]", field.key).as_str()))
            {
                Some(ValueSource::Ipc { standard, .. }) => Some((*standard).to_owned()),
                _ => None,
            };
            LimitRow {
                label: localizer.tr(field.label),
                value: value_text(profile, field, localizer),
                source,
                detail,
                note: profile
                    .not_checked_reason(field.key)
                    .map(|reason| note_text(localizer, reason)),
            }
        })
        .collect()
}

/// Counts every row of [`FIELDS`] by the source its value carries.
pub(crate) fn counts(profile: &Profile) -> Counts {
    let mut counts = Counts::default();
    for field in FIELDS {
        match group_of(profile, field.key) {
            Group::Template => counts.template += 1,
            Group::Ipc => counts.ipc += 1,
            Group::Manual => counts.manual += 1,
            Group::Unset => counts.unset += 1,
        }
    }
    counts
}

/// The profile the right column describes: a derived one while creating, the
/// draft itself while editing.
pub(super) fn preview(
    draft: &Profile,
    templates: &[Template],
    template_id: &str,
    level: Level,
    foil_um: u16,
) -> Profile {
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
}

/// The capability table as the fabricator printed it: one column per level,
/// with a header that takes that column into the draft.
///
/// The editor used to show only the chosen level, so the operator could not
/// see that the sheet publishes three, or what the neighbouring column would
/// give.
pub(super) fn columns_table(
    ui: &mut egui::Ui,
    localizer: &etcharion_i18n::Localizer,
    theme: Theme,
    template: &Template,
    foil_um: u16,
    level: &mut Level,
) {
    let levels = Template::levels(template);
    if levels.len() < 2 {
        return;
    }
    ui.label(
        egui::RichText::new(localizer.tr("dfm-table-heading"))
            .size(12.0)
            .strong()
            .color(theme.text()),
    );
    ui.add_space(2.0);
    // The third column used to run past the window: the cells are sized to
    // the width the column actually has, and the label takes what is left.
    let available = ui.available_width();
    let column = ((available - 72.0) / 3.0).clamp(34.0, 58.0);
    let label = (available - column * 3.0 - 18.0).max(60.0);
    egui::Grid::new("dfm-table-columns")
        .num_columns(1 + levels.len())
        .spacing([6.0, 2.0])
        .striped(false)
        .show(ui, |ui| {
            ui.label(
                egui::RichText::new(localizer.tr("dfm-table-parameter"))
                    .size(10.5)
                    .color(theme.text_tertiary()),
            );
            for option in &levels {
                // The down arrow keeps the header distinct from the level
                // chip in the identity column, and says it takes the column.
                let label = format!("{} \u{25BE}", super::level_label(localizer, option.id()));
                let response = ui.add(
                    egui::Button::new(egui::RichText::new(label).size(10.5).color(
                        if *option == *level {
                            theme.text()
                        } else {
                            theme.text_secondary()
                        },
                    ))
                    .small()
                    .fill(if *option == *level {
                        theme.accent_soft()
                    } else {
                        theme.field()
                    }),
                );
                if response
                    .on_hover_text(localizer.tr("dfm-table-take"))
                    .clicked()
                {
                    *level = *option;
                }
            }
            ui.end_row();

            for row in &template.rows {
                let values = levels
                    .iter()
                    .map(|option| template.value(&row.parameter, *option, foil_um))
                    .collect::<Vec<_>>();
                if values.iter().all(Option::is_none) {
                    continue;
                }
                // The sheet's own wording is long; the cell keeps one line
                // and the tooltip carries the rest, so three columns fit.
                let name = parameter_label(localizer, &row.parameter, &row.label);
                ui.add_sized(
                    [label, 12.0],
                    egui::Label::new(
                        egui::RichText::new(&name)
                            .size(10.5)
                            .color(theme.text_secondary()),
                    )
                    .truncate(),
                )
                .on_hover_text(&name);
                for (option, value) in levels.iter().zip(&values) {
                    let text =
                        value.map_or_else(|| "—".to_owned(), |value| table_value(value, &row.unit));
                    ui.label(
                        egui::RichText::new(text)
                            .size(10.5)
                            .color(if *option == *level {
                                theme.text()
                            } else {
                                theme.text_tertiary()
                            }),
                    );
                }
                ui.end_row();
            }
        });
    ui.add_space(4.0);
}

/// The interface's own name for a template row, with the sheet's wording as
/// the fallback for a parameter this build has no field for.
fn parameter_label(localizer: &etcharion_i18n::Localizer, parameter: &str, sheet: &str) -> String {
    let key = match parameter {
        "trace_width" => "dfm-trace-width",
        "spacing" => "dfm-spacing",
        "pth_min" | "half_hole_min" => "dfm-drill-min",
        "half_hole_max" | "drill_max" => "dfm-drill-max",
        "annular_pad" => "dfm-annular",
        "annular_via" => "dfm-annular-via",
        "routed_clearance" => "dfm-copper-edge",
        "hole_spacing" => "dfm-hole-spacing",
        "mask_expansion" => "dfm-mask-expansion",
        "mask_web" => "dfm-mask-web",
        "mask_trace_clearance" => "dfm-mask-trace",
        "mark_line" => "dfm-silk-width",
        "silkscreen_clearance" => "dfm-silk-clearance",
        "via_diameter_min" => "dfm-via-min",
        "via_diameter_max" => "dfm-via-max",
        "pth_inner_clearance" => "dfm-pth-inner",
        "npth_clearance" => "dfm-npth",
        "text_mask_fr4" => "dfm-mask-text-laminate",
        "text_mask_metal" => "dfm-mask-text-copper",
        _ => return sheet.to_owned(),
    };
    localizer.tr(key)
}

/// A table cell in the row's own unit.
fn table_value(value: f64, unit: &str) -> String {
    match unit {
        "µm" => format!("{value:.0}"),
        "ratio" => format!("{value:.2}"),
        _ => format!("{value:.3}"),
    }
}

/// Draws the summary column over `profile`; `editable` gives every row its
/// drag field, as the editing window wants.
pub(super) fn effect(
    ui: &mut egui::Ui,
    localizer: &etcharion_i18n::Localizer,
    theme: Theme,
    profile: &mut Profile,
    editable: bool,
    templates: &[Template],
) {
    let counts = counts(profile);
    let width = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(egui::vec2(width, 20.0), egui::Sense::hover());
    let mut head = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(rect)
            .layout(egui::Layout::left_to_right(egui::Align::Center)),
    );
    head.label(
        egui::RichText::new(localizer.tr("dfm-profile-checks"))
            .size(12.0)
            .strong()
            .color(theme.text()),
    );
    head.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
        let pill = localizer.tr_args(
            "dfm-profile-set-count",
            &[
                ("set", counts.checked().to_string()),
                ("total", counts.total().to_string()),
            ],
        );
        ui.label(
            egui::RichText::new(pill)
                .size(10.5)
                .color(theme.text_tertiary()),
        );
    });
    ui.add(
        egui::Label::new(
            egui::RichText::new(localizer.tr("dfm-profile-checks-note"))
                .size(10.5)
                .color(theme.text_tertiary()),
        )
        .truncate(),
    )
    .on_hover_text(localizer.tr("dfm-profile-checks-note"));
    ui.add_space(4.0);
    voltage_bar(ui, localizer, theme, profile, editable);
    for group in GROUPS {
        section(ui, localizer, theme, profile, editable, templates, group);
    }
}

/// The two board-wide rows IPC-2221B Table 6-1 needs, above the counts.
fn voltage_bar(
    ui: &mut egui::Ui,
    localizer: &etcharion_i18n::Localizer,
    theme: Theme,
    profile: &mut Profile,
    editable: bool,
) {
    egui::Frame::NONE
        .fill(theme.field())
        .stroke(egui::Stroke::new(1.0, theme.panel_stroke()))
        .corner_radius(4)
        .inner_margin(egui::Margin::symmetric(6, 3))
        .show(ui, |ui| {
            ui.add(
                egui::Label::new(
                    egui::RichText::new(localizer.tr("dfm-profile-voltage-group"))
                        .size(10.5)
                        .color(theme.text_tertiary()),
                )
                .truncate(),
            )
            .on_hover_text(localizer.tr("dfm-voltage-hint"));
            ui.horizontal_wrapped(|ui| {
                if editable {
                    voltage_editors(ui, localizer, profile);
                } else {
                    let voltage = if profile.voltage_v > 0.0 {
                        format!("{} V", profile.voltage_v)
                    } else {
                        localizer.tr("dfm-voltage-off")
                    };
                    ui.label(
                        egui::RichText::new(voltage)
                            .size(10.5)
                            .color(theme.text_secondary()),
                    )
                    .on_hover_text(localizer.tr("dfm-voltage"));
                    ui.label(
                        egui::RichText::new(condition_label(
                            localizer,
                            profile.conductor_condition,
                        ))
                        .size(10.5)
                        .color(theme.text_secondary()),
                    )
                    .on_hover_text(format!(
                        "{}: {}",
                        localizer.tr("dfm-condition"),
                        localizer.tr("dfm-condition-hint")
                    ));
                }
            });
        });
}

/// The voltage and coating condition of an edited profile.
fn voltage_editors(
    ui: &mut egui::Ui,
    localizer: &etcharion_i18n::Localizer,
    profile: &mut Profile,
) {
    let mut voltage = profile.voltage_v;
    ui.label(
        egui::RichText::new(localizer.tr("dfm-voltage"))
            .size(10.5)
            .color(ui.visuals().weak_text_color()),
    );
    if ui
        .add(
            egui::DragValue::new(&mut voltage)
                .range(0.0..=100_000.0)
                .speed(5.0)
                .suffix(" V"),
        )
        .changed()
    {
        profile.voltage_v = voltage.max(0.0);
        profile
            .sources
            .insert("voltage_v".to_owned(), ValueSource::Manual);
    }
    let mut condition = profile.conductor_condition;
    // The closed combo names the class alone; the three-word label would set
    // the width and push the row past a narrow column. The full wording is a
    // tooltip and the items themselves.
    let short = match condition {
        ConductorCondition::B1 => "B1",
        ConductorCondition::B2 => "B2",
        ConductorCondition::B4 => "B4",
    };
    egui::ComboBox::from_id_salt("dfm-conductor-condition")
        .selected_text(short)
        .width(64.0)
        .show_ui(ui, |ui| {
            for value in [
                ConductorCondition::B1,
                ConductorCondition::B2,
                ConductorCondition::B4,
            ] {
                ui.selectable_value(&mut condition, value, condition_label(localizer, value));
            }
        })
        .response
        .on_hover_text(format!(
            "{}: {}",
            localizer.tr("dfm-condition"),
            localizer.tr("dfm-condition-hint")
        ));
    if condition != profile.conductor_condition {
        profile.conductor_condition = condition;
        profile
            .sources
            .insert("conductor_condition".to_owned(), ValueSource::Manual);
    }
}

/// The label of one coating column.
fn condition_label(localizer: &etcharion_i18n::Localizer, condition: ConductorCondition) -> String {
    let key = match condition {
        ConductorCondition::B1 => "dfm-condition-b1",
        ConductorCondition::B2 => "dfm-condition-b2",
        ConductorCondition::B4 => "dfm-condition-b4",
    };
    localizer.tr(key)
}

/// One source section: its heading, its rows and its note.
fn section(
    ui: &mut egui::Ui,
    localizer: &etcharion_i18n::Localizer,
    theme: Theme,
    profile: &mut Profile,
    editable: bool,
    templates: &[Template],
    group: Group,
) {
    let members: Vec<&'static Field> = FIELDS
        .iter()
        .filter(|field| group_of(profile, field.key) == group)
        .collect();
    group_header(
        ui,
        localizer,
        theme,
        profile,
        templates,
        group,
        members.len(),
    );
    for field in &members {
        row(ui, localizer, theme, profile, field, editable);
    }
    match group {
        Group::Manual if members.is_empty() => {
            group_note(ui, theme, localizer.tr("dfm-profile-manual-empty"));
        }
        Group::Unset if !members.is_empty() => {
            group_note(ui, theme, localizer.tr("dfm-profile-unset-note"));
        }
        _ => {}
    }
}

/// One group's heading, its source detail and its count.
fn group_header(
    ui: &mut egui::Ui,
    localizer: &etcharion_i18n::Localizer,
    theme: Theme,
    profile: &Profile,
    templates: &[Template],
    group: Group,
    count: usize,
) {
    let width = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(egui::vec2(width, 24.0), egui::Sense::hover());
    let dot = egui::pos2(rect.left() + 4.0, rect.center().y);
    ui.painter()
        .circle_filled(dot, 3.0, dot_colour(theme, group));
    let count_width = 28.0;
    let text = egui::Rect::from_min_max(
        egui::pos2(rect.left() + 12.0, rect.top()),
        egui::pos2(rect.right() - count_width, rect.bottom()),
    );
    let mut name = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(text)
            .layout(egui::Layout::left_to_right(egui::Align::Center)),
    );
    let heading = name.add(
        egui::Label::new(
            egui::RichText::new(group_heading(localizer, profile, group).to_uppercase())
                .size(10.5)
                .strong()
                .color(theme.text_secondary()),
        )
        .truncate(),
    );
    if let Some(tooltip) = group_tooltip(localizer, profile, templates, group) {
        heading.on_hover_text(tooltip);
    }
    let sub = group_detail(localizer, profile, templates, group);
    if !sub.is_empty() {
        name.add_space(6.0);
        name.add(
            egui::Label::new(
                egui::RichText::new(sub)
                    .size(10.5)
                    .color(theme.text_tertiary()),
            )
            .truncate(),
        );
    }
    let tail =
        egui::Rect::from_min_max(egui::pos2(rect.right() - count_width, rect.top()), rect.max);
    let mut count_ui = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(tail)
            .layout(egui::Layout::right_to_left(egui::Align::Center)),
    );
    count_ui.label(
        egui::RichText::new(count.to_string())
            .size(10.5)
            .color(theme.text_tertiary()),
    );
    ui.painter().hline(
        rect.x_range(),
        rect.bottom() - 0.5,
        egui::Stroke::new(1.0, theme.panel_stroke()),
    );
}

/// A group's heading, named with the class it applies to.
fn group_heading(localizer: &etcharion_i18n::Localizer, profile: &Profile, group: Group) -> String {
    match group {
        Group::Template => localizer.tr("dfm-profile-source-template"),
        Group::Ipc => format!(
            "{} {}",
            localizer.tr("dfm-profile-ipc-class"),
            profile.ipc_class
        ),
        Group::Manual => localizer.tr("dfm-profile-group-manual"),
        Group::Unset => localizer.tr("dfm-profile-group-unset"),
    }
}

/// The line after a group's heading: its origin, its standards or its reason.
fn group_detail(
    localizer: &etcharion_i18n::Localizer,
    profile: &Profile,
    templates: &[Template],
    group: Group,
) -> String {
    match group {
        Group::Template => origin_text(localizer, profile, templates),
        Group::Ipc => ipc_text(localizer, profile),
        Group::Unset => localizer.tr("dfm-profile-unset-quiet"),
        Group::Manual => String::new(),
    }
}

/// The template, level and foil a derived profile records.
fn origin_text(
    localizer: &etcharion_i18n::Localizer,
    profile: &Profile,
    templates: &[Template],
) -> String {
    match origin_parts(localizer, profile, templates) {
        Some((name, level, foil)) => format!("{name} · {level} · {foil}"),
        None => String::new(),
    }
}

/// The name, level and foil a derived profile records.
fn origin_parts(
    localizer: &etcharion_i18n::Localizer,
    profile: &Profile,
    templates: &[Template],
) -> Option<(String, String, String)> {
    let (template, level, foil) = profile.template_origin()?;
    let name = templates
        .iter()
        .find(|item| item.id == template)
        .map_or_else(
            || format!("{template} ({})", localizer.tr("dfm-template-missing")),
            |item| item.name.clone(),
        );
    let level = super::level_label(localizer, &level);
    let foil = foil.map_or_else(
        || localizer.tr("dfm-profile-foil-any"),
        |foil| format!("{foil} µm"),
    );
    Some((name, level, foil))
}

/// The tooltip that spells a group out in one sentence.
fn group_tooltip(
    localizer: &etcharion_i18n::Localizer,
    profile: &Profile,
    templates: &[Template],
    group: Group,
) -> Option<String> {
    match group {
        Group::Template => {
            let (template, level, foil) = origin_parts(localizer, profile, templates)?;
            Some(localizer.tr_args(
                "dfm-profile-group-template",
                &[("template", template), ("level", level), ("foil", foil)],
            ))
        }
        Group::Ipc => {
            let standards = ipc_standards(profile);
            if standards.is_empty() {
                return None;
            }
            Some(localizer.tr_args(
                "dfm-profile-group-ipc",
                &[
                    ("standard", standards.join(", ")),
                    ("class", profile.ipc_class.to_string()),
                ],
            ))
        }
        Group::Manual | Group::Unset => None,
    }
}

/// The IPC editions the values were read from.
fn ipc_standards(profile: &Profile) -> Vec<&str> {
    let mut standards = std::collections::BTreeSet::new();
    for source in profile.sources.values() {
        if let ValueSource::Ipc { standard, .. } = source {
            standards.insert(standard.as_str());
        }
    }
    standards.into_iter().collect()
}

/// The IPC editions the values were read from, with their source note.
fn ipc_text(localizer: &etcharion_i18n::Localizer, profile: &Profile) -> String {
    let standards = ipc_standards(profile);
    if standards.is_empty() {
        return String::new();
    }
    format!(
        "{} · {}",
        standards.join(", "),
        localizer.tr("dfm-profile-secondary")
    )
}

/// The dot that tells the four groups apart.
fn dot_colour(theme: Theme, group: Group) -> egui::Color32 {
    match group {
        Group::Template => theme.accent(),
        Group::Ipc => theme.text_secondary(),
        Group::Manual => theme.ok(),
        Group::Unset => theme.text_tertiary(),
    }
}

/// One row: its name, its value and, when edited, the drag field.
fn row(
    ui: &mut egui::Ui,
    localizer: &etcharion_i18n::Localizer,
    theme: Theme,
    profile: &mut Profile,
    field: &Field,
    editable: bool,
) {
    let width = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(egui::vec2(width, 21.0), egui::Sense::hover());
    let value_width = match (field.kind, editable) {
        (Kind::Pair, true) => 150.0,
        (Kind::Pair, false) => 118.0,
        (_, true) => 94.0,
        (_, false) => 86.0,
    };
    let dim = profile.not_checked_reason(field.key).is_some();
    let label_rect = egui::Rect::from_min_max(
        rect.min,
        egui::pos2(rect.right() - value_width - 8.0, rect.bottom()),
    );
    let mut name = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(label_rect)
            .layout(egui::Layout::left_to_right(egui::Align::Center)),
    );
    let colour = if dim {
        theme.text_tertiary()
    } else {
        theme.text_secondary()
    };
    name.add(
        egui::Label::new(
            egui::RichText::new(localizer.tr(field.label))
                .size(10.5)
                .color(colour),
        )
        .truncate(),
    );
    let value_rect =
        egui::Rect::from_min_max(egui::pos2(rect.right() - value_width, rect.top()), rect.max);
    let response = value(ui, localizer, theme, profile, field, editable, value_rect);
    if dim && let Some(reason) = profile.not_checked_reason(field.key) {
        response.on_hover_text(note_text(localizer, reason));
    } else if field.key == "dielectric_min_nm" {
        response.on_hover_text(localizer.tr("dfm-profile-dielectric-note"));
    }
    ui.painter().hline(
        rect.x_range(),
        rect.bottom() - 0.5,
        egui::Stroke::new(1.0, theme.panel_stroke()),
    );
}

/// One row's value: a drag field when editing, text otherwise.
fn value(
    ui: &mut egui::Ui,
    localizer: &etcharion_i18n::Localizer,
    theme: Theme,
    profile: &mut Profile,
    field: &Field,
    editable: bool,
    rect: egui::Rect,
) -> egui::Response {
    let layout = if field.kind == Kind::Pair {
        egui::Layout::left_to_right(egui::Align::Center)
    } else {
        egui::Layout::right_to_left(egui::Align::Center)
    };
    let mut cell = ui.new_child(egui::UiBuilder::new().max_rect(rect).layout(layout));
    if editable && field.kind != Kind::Text {
        return edit_field(&mut cell, profile, field);
    }
    let text = value_text(profile, field, localizer);
    let dim = profile.not_checked_reason(field.key).is_some();
    let colour = if dim {
        theme.text_tertiary()
    } else {
        theme.text()
    };
    cell.label(egui::RichText::new(text).size(10.5).color(colour))
}

/// The drag field of one editable row.
fn edit_field(ui: &mut egui::Ui, profile: &mut Profile, field: &Field) -> egui::Response {
    match field.kind {
        Kind::Length => {
            let range = field.min..=field.max;
            let changed = match length_mut(profile, field.key) {
                Some(value) => drag_mm(ui, value, range),
                None => false,
            };
            if changed {
                profile
                    .sources
                    .insert(field.key.to_owned(), ValueSource::Manual);
            }
            ui.response()
        }
        Kind::Pair => {
            let Some(pair) = pair_mut(profile, field.key) else {
                return ui.response();
            };
            let range = field.min..=field.max;
            let mut changed = false;
            for (index, value) in pair.iter_mut().enumerate() {
                changed |= drag_mm(ui, value, range.clone());
                if index == 0 {
                    ui.label("×");
                }
            }
            if changed {
                profile
                    .sources
                    .insert(field.key.to_owned(), ValueSource::Manual);
                profile
                    .sources
                    .insert(format!("{}[0]", field.key), ValueSource::Manual);
            }
            ui.response()
        }
        Kind::Text => ui.response(),
    }
}

/// One row's value as text, or «not checked».
fn value_text(profile: &Profile, field: &Field, localizer: &etcharion_i18n::Localizer) -> String {
    if profile.not_checked_reason(field.key).is_some() {
        return localizer.tr("dfm-profile-unchecked");
    }
    match field.kind {
        Kind::Length => length_text(profile, field.key),
        Kind::Pair => pair_text(profile, field.key),
        Kind::Text => localizer.tr("dfm-profile-unchecked"),
    }
}

/// A length row in millimetres.
fn length_text(profile: &Profile, key: &str) -> String {
    let value = match key {
        "trace_width_nm" => profile.trace_width_nm,
        "spacing_nm" => profile.spacing_nm,
        "copper_to_edge_nm" => profile.copper_to_edge_nm,
        "scored_edge_clearance_nm" => profile.scored_edge_clearance_nm,
        "drill_min_nm" => profile.drill_min_nm,
        "drill_max_nm" => profile.drill_max_nm,
        "dielectric_min_nm" => profile.dielectric_min_nm,
        "microvia_capture_min_nm" => profile.microvia_capture_min_nm,
        "microvia_target_min_nm" => profile.microvia_target_min_nm,
        "microvia_diameter_min_nm" => profile.microvia_diameter_min_nm,
        "microvia_diameter_max_nm" => profile.microvia_diameter_max_nm,
        "via_min_nm" => profile.via_min_nm,
        "via_max_nm" => profile.via_max_nm,
        "annular_nm" => profile.annular_nm,
        "annular_via_nm" => profile.annular_via_nm,
        "pth_clearance_inner_nm" => profile.pth_clearance_inner_nm,
        "npth_clearance_nm" => profile.npth_clearance_nm,
        "mask_expansion_min_nm" => profile.mask_expansion_min_nm,
        "mask_web_nm" => profile.mask_web_nm,
        "mask_trace_clearance_nm" => profile.mask_trace_clearance_nm,
        "silkscreen_width_nm" => profile.silkscreen_width_nm,
        "silkscreen_clearance_nm" => profile.silkscreen_clearance_nm,
        "paste_wall_nm" => profile.paste_wall_nm,
        "hole_spacing_nm" => profile.hole_spacing_nm,
        _ => 0,
    };
    format!("{:.3} mm", Nm::new(value).to_mm())
}

/// A width and height row in millimetres.
fn pair_text(profile: &Profile, key: &str) -> String {
    let pair = match key {
        "board_min_nm" => profile.board_min_nm,
        "board_max_nm" => profile.board_max_nm,
        _ => [0, 0],
    };
    format!(
        "{:.3} × {:.3} mm",
        Nm::new(pair[0]).to_mm(),
        Nm::new(pair[1]).to_mm()
    )
}

/// Which section a row belongs to.
fn group_of(profile: &Profile, key: &str) -> Group {
    if profile.not_checked_reason(key).is_some() {
        return Group::Unset;
    }
    let source = profile
        .sources
        .get(key)
        .or_else(|| profile.sources.get(format!("{key}[0]").as_str()));
    match source {
        Some(ValueSource::Template { .. } | ValueSource::Guideline { .. }) => Group::Template,
        Some(ValueSource::Ipc { .. }) => Group::Ipc,
        Some(ValueSource::Manual) | None => Group::Manual,
    }
}

/// Why an unset or unmeasurable row is not checked.
fn note_text(localizer: &etcharion_i18n::Localizer, reason: NotChecked) -> String {
    match reason {
        NotChecked::Unset => localizer.tr("dfm-profile-unset"),
        NotChecked::NoTextMetrics => localizer.tr("dfm-profile-unset-text"),
        NotChecked::RatioNotWall => localizer.tr("dfm-profile-wall-ratio"),
        NotChecked::Fabricator => localizer.tr("dfm-profile-unset-fabricator"),
    }
}

/// One group's note under its rows.
fn group_note(ui: &mut egui::Ui, theme: Theme, text: String) {
    ui.add(
        egui::Label::new(
            egui::RichText::new(text)
                .size(10.5)
                .color(theme.text_tertiary()),
        )
        .truncate(),
    );
}

/// One millimetre drag field backed by nanometres.
fn drag_mm(ui: &mut egui::Ui, value: &mut i64, range: std::ops::RangeInclusive<f64>) -> bool {
    let mut millimetres = Nm::new(*value).to_mm();
    if crate::widgets::mm_drag(ui, &mut millimetres, range, 0.01).changed() {
        *value = Nm::from_mm(millimetres).get();
        return true;
    }
    false
}

/// A single length field by name.
fn length_mut<'a>(profile: &'a mut Profile, key: &str) -> Option<&'a mut i64> {
    let field = match key {
        "trace_width_nm" => &mut profile.trace_width_nm,
        "spacing_nm" => &mut profile.spacing_nm,
        "copper_to_edge_nm" => &mut profile.copper_to_edge_nm,
        "scored_edge_clearance_nm" => &mut profile.scored_edge_clearance_nm,
        "drill_min_nm" => &mut profile.drill_min_nm,
        "drill_max_nm" => &mut profile.drill_max_nm,
        "dielectric_min_nm" => &mut profile.dielectric_min_nm,
        "microvia_capture_min_nm" => &mut profile.microvia_capture_min_nm,
        "microvia_target_min_nm" => &mut profile.microvia_target_min_nm,
        "microvia_diameter_min_nm" => &mut profile.microvia_diameter_min_nm,
        "microvia_diameter_max_nm" => &mut profile.microvia_diameter_max_nm,
        "via_min_nm" => &mut profile.via_min_nm,
        "via_max_nm" => &mut profile.via_max_nm,
        "annular_nm" => &mut profile.annular_nm,
        "annular_via_nm" => &mut profile.annular_via_nm,
        "pth_clearance_inner_nm" => &mut profile.pth_clearance_inner_nm,
        "npth_clearance_nm" => &mut profile.npth_clearance_nm,
        "mask_expansion_min_nm" => &mut profile.mask_expansion_min_nm,
        "mask_web_nm" => &mut profile.mask_web_nm,
        "mask_trace_clearance_nm" => &mut profile.mask_trace_clearance_nm,
        "silkscreen_width_nm" => &mut profile.silkscreen_width_nm,
        "silkscreen_clearance_nm" => &mut profile.silkscreen_clearance_nm,
        "paste_wall_nm" => &mut profile.paste_wall_nm,
        "hole_spacing_nm" => &mut profile.hole_spacing_nm,
        _ => return None,
    };
    Some(field)
}

/// A width/height pair by name.
fn pair_mut<'a>(profile: &'a mut Profile, key: &str) -> Option<&'a mut [i64; 2]> {
    match key {
        "board_min_nm" => Some(&mut profile.board_min_nm),
        "board_max_nm" => Some(&mut profile.board_max_nm),
        _ => None,
    }
}

#[cfg(test)]
mod tests;
