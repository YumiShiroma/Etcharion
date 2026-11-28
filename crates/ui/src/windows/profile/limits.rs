//! The editable limits, grouped by where each value came from.
//!
//! A profile is a set of numbers from three places: the fabricator's template,
//! the IPC class, and the user's hand. The page shows one section per place and
//! one for the parameters no rule can read, so an empty field is visible as
//! «не проверяется» rather than looking like a passing check.

use crate::*;
use etcharion_dfm::{ConductorCondition, NotChecked, Profile, Template, ValueSource};

/// What kind of control a row needs.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    /// One length in nanometres.
    Length,
    /// A width and height pair.
    Pair,
    /// A parameter the model cannot measure.
    Text,
}

/// One row of the page.
struct Field {
    /// Name in the profile's source map.
    key: &'static str,
    /// Fluent key of the label.
    label: &'static str,
    /// Kind of control.
    kind: Kind,
    /// Lower end of the drag range, in millimetres.
    min: f64,
    /// Upper end of the drag range, in millimetres.
    max: f64,
}

const FIELDS: &[Field] = &[
    Field {
        key: "trace_width_nm",
        label: "dfm-trace-width",
        kind: Kind::Length,
        min: 0.0,
        max: 2.0,
    },
    Field {
        key: "spacing_nm",
        label: "dfm-spacing",
        kind: Kind::Length,
        min: 0.0,
        max: 2.0,
    },
    Field {
        key: "copper_to_edge_nm",
        label: "dfm-copper-edge",
        kind: Kind::Length,
        min: 0.0,
        max: 5.0,
    },
    Field {
        key: "scored_edge_clearance_nm",
        label: "dfm-scored-edge",
        kind: Kind::Length,
        min: 0.0,
        max: 5.0,
    },
    Field {
        key: "drill_min_nm",
        label: "dfm-drill-min",
        kind: Kind::Length,
        min: 0.0,
        max: 6.0,
    },
    Field {
        key: "drill_max_nm",
        label: "dfm-drill-max",
        kind: Kind::Length,
        min: 0.0,
        max: 10.0,
    },
    Field {
        key: "dielectric_min_nm",
        label: "dfm-dielectric-min",
        kind: Kind::Length,
        min: 0.0,
        max: 1.0,
    },
    Field {
        key: "microvia_capture_min_nm",
        label: "dfm-microvia-capture",
        kind: Kind::Length,
        min: 0.0,
        max: 1.0,
    },
    Field {
        key: "microvia_target_min_nm",
        label: "dfm-microvia-target",
        kind: Kind::Length,
        min: 0.0,
        max: 1.0,
    },
    Field {
        key: "microvia_diameter_min_nm",
        label: "dfm-microvia-diameter-min",
        kind: Kind::Length,
        min: 0.0,
        max: 1.0,
    },
    Field {
        key: "microvia_diameter_max_nm",
        label: "dfm-microvia-diameter-max",
        kind: Kind::Length,
        min: 0.0,
        max: 1.0,
    },
    Field {
        key: "via_min_nm",
        label: "dfm-via-min",
        kind: Kind::Length,
        min: 0.0,
        max: 2.0,
    },
    Field {
        key: "via_max_nm",
        label: "dfm-via-max",
        kind: Kind::Length,
        min: 0.0,
        max: 2.0,
    },
    Field {
        key: "annular_nm",
        label: "dfm-annular",
        kind: Kind::Length,
        min: 0.0,
        max: 2.0,
    },
    Field {
        key: "pth_clearance_inner_nm",
        label: "dfm-pth-inner",
        kind: Kind::Length,
        min: 0.0,
        max: 2.0,
    },
    Field {
        key: "npth_clearance_nm",
        label: "dfm-npth",
        kind: Kind::Length,
        min: 0.0,
        max: 2.0,
    },
    Field {
        key: "mask_expansion_min_nm",
        label: "dfm-mask-expansion",
        kind: Kind::Length,
        min: -0.5,
        max: 2.0,
    },
    Field {
        key: "mask_web_nm",
        label: "dfm-mask-web",
        kind: Kind::Length,
        min: 0.0,
        max: 2.0,
    },
    Field {
        key: "mask_trace_clearance_nm",
        label: "dfm-mask-trace",
        kind: Kind::Length,
        min: 0.0,
        max: 2.0,
    },
    Field {
        key: "silkscreen_width_nm",
        label: "dfm-silk-width",
        kind: Kind::Length,
        min: 0.0,
        max: 2.0,
    },
    Field {
        key: "silkscreen_clearance_nm",
        label: "dfm-silk-clearance",
        kind: Kind::Length,
        min: 0.0,
        max: 2.0,
    },
    Field {
        key: "paste_wall_nm",
        label: "dfm-paste-wall",
        kind: Kind::Length,
        min: 0.0,
        max: 2.0,
    },
    Field {
        key: "hole_spacing_nm",
        label: "dfm-hole-spacing",
        kind: Kind::Length,
        min: 0.0,
        max: 2.0,
    },
    Field {
        key: "board_min_nm",
        label: "dfm-board-min",
        kind: Kind::Pair,
        min: 0.0,
        max: 1000.0,
    },
    Field {
        key: "board_max_nm",
        label: "dfm-board-max",
        kind: Kind::Pair,
        min: 0.0,
        max: 2000.0,
    },
    Field {
        key: "silk_text_height_nm",
        label: "dfm-text-height",
        kind: Kind::Text,
        min: 0.0,
        max: 0.0,
    },
    Field {
        key: "silk_text_stroke_nm",
        label: "dfm-text-stroke",
        kind: Kind::Text,
        min: 0.0,
        max: 0.0,
    },
    Field {
        key: "mask_text_laminate_nm",
        label: "dfm-mask-text-laminate",
        kind: Kind::Text,
        min: 0.0,
        max: 0.0,
    },
    Field {
        key: "mask_text_copper_nm",
        label: "dfm-mask-text-copper",
        kind: Kind::Text,
        min: 0.0,
        max: 0.0,
    },
];

/// Where a row belongs.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Group {
    /// Copied from the template.
    Template,
    /// Filled from an IPC standard.
    Ipc,
    /// Copied from one fabricator's design guideline.
    Guideline,
    /// Typed by the user.
    Manual,
    /// No rule can use it, for this reason.
    Unset(NotChecked),
}

/// The limits the editor exposes, all in millimetres.
pub(super) fn limits(
    ui: &mut egui::Ui,
    localizer: &etcharion_i18n::Localizer,
    draft: &mut Profile,
) {
    ui.label(
        egui::RichText::new(localizer.tr("dfm-profile-limits"))
            .size(10.0)
            .color(ui.visuals().weak_text_color()),
    );
    egui::Grid::new("dfm-profile-limits")
        .num_columns(2)
        .spacing([10.0, 4.0])
        .show(ui, |ui| {
            voltage_section(ui, localizer, draft);
            section(ui, localizer, draft, Group::Template);
            section(ui, localizer, draft, Group::Ipc);
            section(ui, localizer, draft, Group::Guideline);
            section(ui, localizer, draft, Group::Manual);
            section(ui, localizer, draft, Group::Unset(NotChecked::Unset));
            section(ui, localizer, draft, Group::Unset(NotChecked::RatioNotWall));
            section(ui, localizer, draft, Group::Unset(NotChecked::Fabricator));
            section(
                ui,
                localizer,
                draft,
                Group::Unset(NotChecked::NoTextMetrics),
            );
        });
}

/// The two board-wide rows IPC-2221B Table 6-1 needs.
///
/// One voltage stands for the whole board because the model has no voltage on a
/// net; the condition is the declared external coating. The spacing rule still
/// moves an outer gap exposed by a mask opening to `B2`, whatever is chosen.
fn voltage_section(ui: &mut egui::Ui, localizer: &etcharion_i18n::Localizer, draft: &mut Profile) {
    ui.label(
        egui::RichText::new(localizer.tr("dfm-profile-voltage-group"))
            .size(10.0)
            .strong()
            .color(ui.visuals().weak_text_color()),
    );
    ui.end_row();

    ui.label(localizer.tr("dfm-voltage"));
    let mut voltage = draft.voltage_v;
    if ui
        .add(
            egui::DragValue::new(&mut voltage)
                .range(0.0..=100_000.0)
                .speed(5.0)
                .suffix(" V"),
        )
        .changed()
    {
        draft.voltage_v = voltage.max(0.0);
        draft
            .sources
            .insert("voltage_v".to_owned(), ValueSource::Manual);
    }
    ui.label(
        egui::RichText::new(localizer.tr("dfm-voltage-hint"))
            .size(9.0)
            .color(ui.visuals().weak_text_color()),
    );
    ui.end_row();

    ui.label(localizer.tr("dfm-condition"));
    let mut condition = draft.conductor_condition;
    egui::ComboBox::from_id_salt("dfm-conductor-condition")
        .selected_text(condition_label(localizer, condition))
        .show_ui(ui, |ui| {
            for value in [
                ConductorCondition::B1,
                ConductorCondition::B2,
                ConductorCondition::B4,
            ] {
                ui.selectable_value(&mut condition, value, condition_label(localizer, value));
            }
        });
    draft.conductor_condition = condition;
    ui.label(
        egui::RichText::new(localizer.tr("dfm-condition-hint"))
            .size(9.0)
            .color(ui.visuals().weak_text_color()),
    );
    ui.end_row();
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

/// One source section: its heading and every row that belongs to it.
fn section(
    ui: &mut egui::Ui,
    localizer: &etcharion_i18n::Localizer,
    draft: &mut Profile,
    group: Group,
) {
    let heading = heading(localizer, draft, group);
    ui.label(
        egui::RichText::new(heading)
            .size(10.0)
            .strong()
            .color(ui.visuals().weak_text_color()),
    );
    ui.end_row();
    let mut any = false;
    for field in FIELDS {
        if group_of(draft, field.key) != group {
            continue;
        }
        any = true;
        row(ui, localizer, draft, field);
    }
    if !any {
        ui.label(
            egui::RichText::new(localizer.tr("dfm-profile-none-here"))
                .size(9.0)
                .color(ui.visuals().weak_text_color()),
        );
        ui.end_row();
    }
}

/// The heading of one section, named with the template or IPC value it holds.
fn heading(localizer: &etcharion_i18n::Localizer, profile: &Profile, group: Group) -> String {
    match group {
        Group::Template => {
            let (template, level, foil) = profile
                .template_origin()
                .unwrap_or_else(|| (String::new(), String::new(), None));
            let name = Template::all()
                .into_iter()
                .find(|item| item.id == template)
                .map_or(template, |item| item.name);
            let foil = foil.map_or_else(
                || localizer.tr("dfm-profile-foil-any"),
                |foil| format!("{foil} µm"),
            );
            localizer.tr_args(
                "dfm-profile-group-template",
                &[
                    ("template", name),
                    ("level", super::level_label(localizer, &level)),
                    ("foil", foil),
                ],
            )
        }
        Group::Ipc => {
            let mut class = profile.ipc_class;
            let mut standards = std::collections::BTreeSet::new();
            for source in profile.sources.values() {
                if let ValueSource::Ipc {
                    standard,
                    class: filled,
                    ..
                } = source
                {
                    class = *filled;
                    standards.insert(standard.as_str());
                }
            }
            localizer.tr_args(
                "dfm-profile-group-ipc",
                &[
                    (
                        "standard",
                        standards.into_iter().collect::<Vec<_>>().join(", "),
                    ),
                    ("class", class.to_string()),
                ],
            )
        }
        Group::Guideline => {
            let mut class = profile.ipc_class;
            let mut source = String::new();
            for value in profile.sources.values() {
                if let ValueSource::Guideline {
                    source: name,
                    class: filled,
                } = value
                {
                    source.clone_from(name);
                    class = *filled;
                }
            }
            localizer.tr_args(
                "dfm-profile-group-guideline",
                &[("source", source), ("class", class.to_string())],
            )
        }
        Group::Manual => localizer.tr("dfm-profile-group-manual"),
        Group::Unset(_) => localizer.tr("dfm-profile-group-unset"),
    }
}

/// Which section a row belongs to.
fn group_of(profile: &Profile, key: &str) -> Group {
    if let Some(reason) = profile.not_checked_reason(key) {
        return Group::Unset(reason);
    }
    let source = profile
        .sources
        .get(key)
        .or_else(|| profile.sources.get(&format!("{key}[0]")));
    match source {
        Some(ValueSource::Template { .. }) => Group::Template,
        Some(ValueSource::Ipc { .. }) => Group::Ipc,
        Some(ValueSource::Guideline { .. }) => Group::Guideline,
        Some(ValueSource::Manual) | None => Group::Manual,
    }
}

/// One row: the label, its control and the note when it is not checked.
fn row(
    ui: &mut egui::Ui,
    localizer: &etcharion_i18n::Localizer,
    draft: &mut Profile,
    field: &Field,
) {
    ui.label(localizer.tr(field.label));
    match field.kind {
        Kind::Length => {
            if let Some(value) = length_mut(draft, field.key)
                && drag_mm(ui, value, field.min..=field.max)
            {
                draft
                    .sources
                    .insert(field.key.to_owned(), ValueSource::Manual);
            }
        }
        Kind::Pair => {
            if let Some(pair) = pair_mut(draft, field.key) {
                let mut changed = false;
                ui.horizontal(|ui| {
                    for (index, value) in pair.iter_mut().enumerate() {
                        changed |= drag_mm(ui, value, field.min..=field.max);
                        if index == 0 {
                            ui.label("×");
                        }
                    }
                });
                if changed {
                    draft
                        .sources
                        .insert(field.key.to_owned(), ValueSource::Manual);
                    draft
                        .sources
                        .insert(format!("{}[0]", field.key), ValueSource::Manual);
                }
            }
        }
        Kind::Text => {
            ui.label(
                egui::RichText::new(localizer.tr("dfm-profile-unset"))
                    .size(9.0)
                    .color(ui.visuals().weak_text_color()),
            );
        }
    }
    if field.key == "dielectric_min_nm" {
        ui.label(
            egui::RichText::new(localizer.tr("dfm-profile-dielectric-note"))
                .size(9.0)
                .color(ui.visuals().weak_text_color()),
        );
    } else if let Some(reason) = draft.not_checked_reason(field.key) {
        ui.label(
            egui::RichText::new(note(localizer, reason))
                .size(9.0)
                .color(ui.visuals().weak_text_color()),
        );
    }
    ui.end_row();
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

/// Why an unset or unmeasurable row is not checked.
fn note(localizer: &etcharion_i18n::Localizer, reason: NotChecked) -> String {
    match reason {
        NotChecked::Unset => localizer.tr("dfm-profile-unset"),
        NotChecked::NoTextMetrics => localizer.tr("dfm-profile-unset-text"),
        NotChecked::RatioNotWall => localizer.tr("dfm-profile-wall-ratio"),
        NotChecked::Fabricator => localizer.tr("dfm-profile-unset-fabricator"),
    }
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
mod tests {
    use super::*;

    fn profile() -> Profile {
        etcharion_dfm::Template::rezonit().create_profile(
            "mine",
            "Mine",
            etcharion_dfm::Level::Basic,
            35,
            2,
        )
    }

    #[test]
    fn a_template_value_sits_in_the_template_section() {
        let profile = profile();
        assert!(matches!(group_of(&profile, "via_min_nm"), Group::Template));
    }

    #[test]
    fn the_template_heading_names_the_level_and_the_foil() {
        let profile = profile();
        let en = etcharion_i18n::Localizer::new("en").expect("the test locale loads");
        let text = heading(&en, &profile, Group::Template);
        assert!(text.contains("Резонит"), "{text}");
        assert!(text.contains("Basic"), "{text}");
        assert!(text.contains("35 µm"), "{text}");
    }

    #[test]
    fn the_ipc_heading_names_the_edition_and_the_class() {
        let profile = profile();
        let en = etcharion_i18n::Localizer::new("en").expect("the test locale loads");
        let text = heading(&en, &profile, Group::Ipc);
        assert!(text.contains("IPC-7525B"), "{text}");
        assert!(text.contains("class 2"), "{text}");
        assert!(text.contains("secondary"), "{text}");
    }

    #[test]
    fn an_ipc_value_sits_in_its_own_section() {
        let profile = profile();
        assert!(matches!(
            group_of(&profile, "paste_area_ratio_min"),
            Group::Ipc
        ));
    }

    #[test]
    fn a_manual_edit_moves_the_row_out_of_the_template_section() {
        let mut profile = profile();
        profile
            .sources
            .insert("via_min_nm".to_owned(), ValueSource::Manual);
        assert!(matches!(group_of(&profile, "via_min_nm"), Group::Manual));
    }

    #[test]
    fn an_unset_row_is_grouped_by_its_reason() {
        let mut profile = profile();
        profile.sources.remove("paste_area_ratio_min");
        profile.paste_area_ratio_min = 0.0;
        assert!(matches!(
            group_of(&profile, "paste_area_ratio_min"),
            Group::Unset(NotChecked::Unset)
        ));
        assert!(matches!(
            group_of(&profile, "paste_wall_nm"),
            Group::Unset(NotChecked::RatioNotWall)
        ));
        assert!(matches!(
            group_of(&profile, "board_min_nm"),
            Group::Unset(NotChecked::Fabricator)
        ));
        assert!(matches!(
            group_of(&profile, "silk_text_height_nm"),
            Group::Unset(NotChecked::NoTextMetrics)
        ));
    }
}
