//! The dock before a run: the hero, the wide action and its one note.
//!
//! The mockup puts the profile, its origin and the counts in one sentence
//! under a title, then one full-width amber action with a sub-line, then one
//! note. The grammar lives here, not in the drawing: [`hero_meta_text`] and
//! [`run_note_text`] are pure and tested without a frame.

use super::view::secondary_action;
use super::*;

/// The hero before a run: the kicker, the title and the meta of what is known.
fn hero(
    ui: &mut egui::Ui,
    theme: Theme,
    localizer: &Localizer,
    view: &PanelView<'_>,
    actions: &mut Vec<PanelAction>,
) {
    ui.add_space(6.0);
    ui.label(
        egui::RichText::new(localizer.tr("dfm-panel-kicker").to_uppercase())
            .size(8.5)
            .strong()
            .color(theme.text_tertiary()),
    );
    ui.add_space(4.0);
    let title = if view.profile_name.is_some() {
        "dfm-panel-hero-ready"
    } else {
        "dfm-panel-hero-no-profile"
    };
    ui.label(
        egui::RichText::new(localizer.tr(title))
            .size(16.0)
            .strong()
            .color(theme.text()),
    );
    if view.profile_name.is_none() {
        ui.add_space(6.0);
        secondary_action(
            ui,
            theme,
            localizer,
            "dfm-profile-new",
            true,
            PanelAction::NewProfile,
            actions,
        );
    }
    let meta = hero_meta_text(view, localizer);
    if !meta.is_empty() {
        ui.add_space(5.0);
        ui.label(
            egui::RichText::new(meta)
                .size(9.5)
                .color(theme.text_secondary()),
        );
    }
}

/// The meta line under the title: profile, origin, limit sources and nets.
///
/// Every part is present only when it is known, and the parts are separated by
/// `·`; an unknown profile or net count leaves no empty hole in the sentence.
/// The template and the level it was taken at are one phrase, `Rezonit
/// Advanced`, because the level means nothing without the template it refines.
pub(super) fn hero_meta_text(view: &PanelView<'_>, localizer: &Localizer) -> String {
    let mut parts = Vec::new();
    if let Some(name) = view.profile_name {
        parts.push(name.to_owned());
    }
    let mut chips = view
        .profile_chips
        .iter()
        .filter(|chip| Some(chip.as_str()) != view.profile_name);
    if view
        .profile
        .and_then(|profile| profile.template_origin())
        .is_some()
        && let Some(template) = chips.next()
    {
        match chips.next() {
            Some(level) => parts.push(format!("{template} {level}")),
            None => parts.push(template.clone()),
        }
    }
    for chip in chips {
        parts.push(chip.clone());
    }
    if let Some(counts) = view.profile.map(crate::windows::limit_counts) {
        for (count, key) in [
            (counts.template, "dfm-panel-source-template"),
            (counts.unset, "dfm-panel-source-unchecked"),
        ] {
            if count > 0 {
                parts.push(format!("{count} {}", localizer.tr(key)));
            }
        }
    }
    if let Some(count) = view.nets {
        parts.push(net_count_text(view, count, localizer));
    }
    parts.join(" · ")
}

/// `634 nets imported` or `634 nets extracted`, by where the names came from.
fn net_count_text(view: &PanelView<'_>, count: usize, localizer: &Localizer) -> String {
    localizer.tr_args(
        if view.attachment.is_some() {
            "dfm-panel-hero-nets-imported"
        } else {
            "dfm-panel-hero-nets-extracted"
        },
        &[("count", count.to_string())],
    )
}

/// `18 checked limits · 38063 objects · 11 layers`, under the run label.
fn run_meta_text(view: &PanelView<'_>, localizer: &Localizer) -> String {
    let limits = view
        .profile
        .map_or(0, |profile| crate::windows::limit_counts(profile).checked());
    localizer.tr_args(
        "dfm-panel-run-meta",
        &[
            ("limits", limits.to_string()),
            ("objects", view.objects.to_string()),
            ("layers", view.layers.to_string()),
        ],
    )
}

/// One note under the action: the netlist it holds, or the profile it needs.
fn run_note_text(view: &PanelView<'_>, localizer: &Localizer) -> String {
    if view.profile.is_none() {
        return localizer.tr("dfm-panel-run-note-no-profile").to_owned();
    }
    if let Some(name) = view.attachment {
        return localizer.tr_args("dfm-panel-run-note-attached", &[("name", name.to_owned())]);
    }
    localizer.tr("dfm-panel-run-note-extracted").to_owned()
}

/// The wide amber action: the label over its sub-line, full width of the dock.
fn wide_run_action(
    ui: &mut egui::Ui,
    theme: Theme,
    localizer: &Localizer,
    view: &PanelView<'_>,
    actions: &mut Vec<PanelAction>,
) {
    let ink = theme.panel();
    let mut job = egui::text::LayoutJob::default();
    job.wrap.max_width = (ui.available_width() - 26.0).max(40.0);
    job.append(
        &localizer.tr("action-run-dfm"),
        0.0,
        egui::TextFormat {
            font_id: egui::FontId::proportional(12.0),
            color: ink,
            ..Default::default()
        },
    );
    job.append(
        &format!("\n{}", run_meta_text(view, localizer)),
        0.0,
        egui::TextFormat {
            font_id: egui::FontId::monospace(8.0),
            color: ink.gamma_multiply(0.72),
            ..Default::default()
        },
    );
    let button = egui::Button::new(job)
        .fill(theme.accent())
        .min_size(egui::vec2(ui.available_width(), 44.0));
    if crate::widgets::bordered_button(ui, button, egui::Stroke::new(1.0, theme.accent_strong()), 5)
        .clicked()
    {
        actions.push(PanelAction::Run);
    }
    if view.dfm_running {
        ui.add_space(3.0);
        ui.horizontal(|ui| {
            ui.spinner();
            ui.label(localizer.tr("job-running-dfm"));
        });
    }
}

/// Before a run: the hero, one wide action with its note and the closed Setup.
pub(super) fn before_state(
    ui: &mut egui::Ui,
    theme: Theme,
    localizer: &Localizer,
    view: &PanelView<'_>,
    actions: &mut Vec<PanelAction>,
) {
    hero(ui, theme, localizer, view, actions);
    ui.add_space(14.0);
    wide_run_action(ui, theme, localizer, view, actions);
    ui.add_space(6.0);
    ui.label(
        egui::RichText::new(run_note_text(view, localizer))
            .size(9.0)
            .color(theme.text_tertiary()),
    );
}
