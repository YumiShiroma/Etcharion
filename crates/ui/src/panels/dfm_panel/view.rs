//! The DFM dock's drawing: one state before a run, one after it, and Setup.
//!
//! The panel is two states rather than one long form. Before a run it is the
//! mockup's hero: a kicker, a title, the meta line of what is known, one wide
//! amber action with its sub-line and one note; after a run it is the result
//! and the next two steps. Profile, limits and netlist live in a collapsed
//! Setup section in both states, so the everyday loop never competes with the
//! setup form. The functions here read [`super::PanelView`] and push the actions
//! the user asked for; no state lives in this module.

use super::before::before_state;
use super::limits::{limits_section, section_end, section_head};
use super::*;

/// Draws the whole dock and returns the actions it was asked to take.
pub(super) fn dfm_panel_view(
    ui: &mut egui::Ui,
    theme: Theme,
    localizer: &Localizer,
    view: &PanelView<'_>,
) -> Vec<PanelAction> {
    let mut actions = Vec::new();
    let narrow = !shows_source_column(ui.available_width());
    egui::Panel::top("dfm-panel-header")
        .frame(egui::Frame::NONE)
        .show(ui, |ui| header(ui, theme, localizer, view, &mut actions));
    egui::Panel::bottom("dfm-panel-footer")
        .frame(egui::Frame::NONE)
        .show(ui, |ui| footer(ui, theme, localizer, view));
    let body_height = ui.available_height();
    egui::ScrollArea::vertical()
        .id_salt("dfm-left")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            if view.report.is_some() {
                result_state(ui, theme, localizer, view, narrow, &mut actions);
            } else {
                // The mockup centres the whole before-run block in the body,
                // Setup included; a run's result stays pinned under the header.
                ui.add_space(before_lead(body_height));
                before_state(ui, theme, localizer, view, &mut actions);
            }
            setup_section(ui, theme, localizer, view, narrow, &mut actions);
        });
    actions
}

/// The empty space above the before-run block: the mockup's
/// `justify-content: center` for the one state that has spare height.
///
/// The block is about 210 points tall. The spacer keeps 45 % of the spare
/// height above it, capped so a tall body leaves the block near the middle and
/// a short one keeps Setup above the footer instead of chasing the centre.
fn before_lead(body_height: f32) -> f32 {
    ((body_height - 210.0) * 0.45).clamp(0.0, 260.0)
}

/// The dock header: the word mark, the state pill and the help button.
///
/// The profile and the counts belong to the hero, not here: a header that
/// carries them competes with the one action the dock offers.
fn header(
    ui: &mut egui::Ui,
    theme: Theme,
    localizer: &Localizer,
    view: &PanelView<'_>,
    actions: &mut Vec<PanelAction>,
) {
    ui.add_space(2.0);
    ui.horizontal(|ui| {
        ui.label(
            egui::RichText::new(localizer.tr("mode-dfm"))
                .size(10.5)
                .strong()
                .color(theme.accent_strong()),
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui
                .small_button("?")
                .on_hover_text(localizer.tr("action-help"))
                .clicked()
            {
                actions.push(PanelAction::Help);
            }
            pill(
                ui,
                theme,
                &header_state_text(view, localizer),
                state_colour(view, theme),
            );
        });
    });
    ui.add_space(4.0);
    ui.separator();
}

/// A small rounded state pill: the header's and the footer's one source of
/// truth for `current`, `stale` and `not run`.
fn pill(ui: &mut egui::Ui, theme: Theme, text: &str, colour: egui::Color32) -> egui::Response {
    egui::Frame::NONE
        .fill(theme.field())
        .stroke(egui::Stroke::new(1.0, colour.gamma_multiply(0.4)))
        .corner_radius(9)
        .inner_margin(egui::Margin::symmetric(6, 2))
        .show(ui, |ui| {
            ui.label(egui::RichText::new(text).size(8.5).color(colour));
        })
        .response
}

/// Green for a current report, amber for a stale one, quiet before a run.
fn state_colour(view: &PanelView<'_>, theme: Theme) -> egui::Color32 {
    if view.report.is_none() {
        theme.text_tertiary()
    } else if view.stale {
        theme.warn()
    } else {
        theme.ok()
    }
}

/// What the header pill says: not run, the last-run age, or the report state.
fn header_state_text(view: &PanelView<'_>, localizer: &Localizer) -> String {
    if view.report.is_some() {
        return localizer
            .tr(if view.stale {
                "dfm-panel-stale"
            } else {
                "dfm-panel-current"
            })
            .to_owned();
    }
    view.last_run_age.map_or_else(
        || localizer.tr("dfm-panel-not-run"),
        |age| age_text(Some(age), localizer),
    )
}

/// `Last run · 2 min ago`, the kicker of both states once a run exists.
fn last_run_text(age: Option<Duration>, localizer: &Localizer) -> String {
    localizer.tr_args("dfm-panel-last-run", &[("age", age_text(age, localizer))])
}

/// After a run: the age, the meta line, the three count cards, the waived
/// scope, the top rules and the two next steps.
fn result_state(
    ui: &mut egui::Ui,
    theme: Theme,
    localizer: &Localizer,
    view: &PanelView<'_>,
    narrow: bool,
    actions: &mut Vec<PanelAction>,
) {
    ui.add_space(6.0);
    ui.label(
        egui::RichText::new(last_run_text(view.report_age, localizer).to_uppercase())
            .size(8.5)
            .strong()
            .color(theme.text_tertiary()),
    );
    ui.add_space(3.0);
    ui.label(
        egui::RichText::new(result_meta_text(view, localizer))
            .size(9.5)
            .color(theme.text_secondary()),
    );
    ui.add_space(12.0);
    if let Some(counts) = view.counts {
        count_grid(ui, theme, localizer, counts, actions);
    }
    if let Some(report) = view.report {
        waived_scope(ui, theme, localizer, report);
    }
    top_rules_list(ui, theme, localizer, view, actions);
    // `add_space` is followed by the layout's own item spacing; 8 here keeps
    // the mockup's 12-point gap to the two next steps.
    ui.add_space(8.0);
    result_actions(ui, theme, localizer, view, narrow, actions);
}

/// The line under the kicker: the profile, the checked limits, the netlist and
/// the board. It wraps at the dock's width instead of widening it.
fn result_meta_text(view: &PanelView<'_>, localizer: &Localizer) -> String {
    let profile = view
        .profile_name
        .map_or_else(|| localizer.tr("dfm-panel-no-profile"), ToOwned::to_owned);
    let limits = view
        .profile
        .map_or(0, |profile| crate::windows::limit_counts(profile).checked());
    localizer.tr_args(
        "dfm-panel-result-meta",
        &[
            ("profile", profile),
            ("limits", limits.to_string()),
            ("netlist", result_net_text(view.report, localizer)),
            ("objects", view.objects.to_string()),
        ],
    )
}

/// `634 nets imported`, `368 extracted` or `no netlist`, from the report.
fn result_net_text(report: Option<&etcharion_dfm::Report>, localizer: &Localizer) -> String {
    let Some(report) = report else {
        return localizer.tr("dfm-panel-no-netlist");
    };
    match report.net_source {
        Some(etcharion_model::NetSource::Imported) => localizer.tr_args(
            "dfm-panel-hero-nets-imported",
            &[("count", report.nets.to_string())],
        ),
        Some(etcharion_model::NetSource::Extracted) => localizer.tr_args(
            "dfm-panel-netlist-extracted",
            &[("count", report.nets.to_string())],
        ),
        None => localizer.tr("dfm-panel-no-netlist"),
    }
}

/// The three headline counts as equal bordered cards, each a click away from
/// its checklist filter.
fn count_grid(
    ui: &mut egui::Ui,
    theme: Theme,
    localizer: &Localizer,
    counts: [usize; 3],
    actions: &mut Vec<PanelAction>,
) {
    let width = ui.available_width();
    let gap = 5.0;
    let (rect, _) = ui.allocate_exact_size(egui::vec2(width, 52.0), egui::Sense::hover());
    let cell_width = ((width - gap * 2.0) / 3.0).max(1.0);
    for (index, (severity, count, key)) in [
        (etcharion_dfm::Severity::Error, counts[0], "dfm-errors"),
        (etcharion_dfm::Severity::Warning, counts[1], "dfm-warnings"),
        (etcharion_dfm::Severity::Info, counts[2], "dfm-info"),
    ]
    .into_iter()
    .enumerate()
    {
        let colour = severity_count_colour(theme, severity, count);
        let cell = egui::Rect::from_min_size(
            egui::pos2(rect.left() + (cell_width + gap) * index as f32, rect.top()),
            egui::vec2(cell_width, rect.height()),
        );
        let mut child = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(cell)
                .layout(egui::Layout::top_down(egui::Align::Center)),
        );
        egui::Frame::NONE
            .fill(theme.field())
            .stroke(egui::Stroke::new(1.0, theme.panel_stroke()))
            .corner_radius(5)
            .inner_margin(egui::Margin::symmetric(6, 7))
            .show(&mut child, |ui| {
                ui.set_min_width(cell_width - 14.0);
                ui.set_min_height(38.0);
                ui.vertical_centered(|ui| {
                    ui.label(
                        egui::RichText::new(count.to_string())
                            .size(20.0)
                            .monospace()
                            .color(colour),
                    );
                    ui.label(
                        egui::RichText::new(localizer.tr(key).to_uppercase())
                            .size(7.5)
                            .color(theme.text_tertiary()),
                    );
                });
            });
        let response = ui.interact(cell, ui.id().with(("dfm-count", key)), egui::Sense::click());
        if response
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .clicked()
        {
            actions.push(PanelAction::Severity(severity));
        }
    }
}

/// Severity colour of a count; a zero error count is good news, not red.
fn severity_count_colour(
    theme: Theme,
    severity: etcharion_dfm::Severity,
    count: usize,
) -> egui::Color32 {
    if severity == etcharion_dfm::Severity::Error && count == 0 {
        return theme.ok();
    }
    crate::widgets::severity_colour(&theme, severity)
}

/// `● 12 waived` on the left, `3 rules · F.CU, In1.CU` on the right; absent
/// when nothing is waived. The scope drops under the count only when the two
/// really cannot share the row, not merely because the dock is narrow.
fn waived_scope(
    ui: &mut egui::Ui,
    theme: Theme,
    localizer: &Localizer,
    report: &etcharion_dfm::Report,
) {
    let waived = report.waived_instances();
    if waived == 0 {
        return;
    }
    let (rules, layers) = waiver_scope(report);
    let scope = if layers.is_empty() {
        localizer.tr_args("dfm-panel-waived-rules", &[("rules", rules.to_string())])
    } else {
        localizer.tr_args(
            "dfm-panel-waived-scope",
            &[("rules", rules.to_string()), ("layers", layers)],
        )
    };
    let scope_label = |ui: &mut egui::Ui| {
        ui.label(
            egui::RichText::new(&scope)
                .size(8.5)
                .monospace()
                .color(theme.text_tertiary()),
        );
    };
    let count = localizer.tr_args("dfm-panel-waived-count", &[("count", waived.to_string())]);
    let gap = ui.spacing().item_spacing.x;
    let text_width = |text: &str, font: egui::FontId| {
        ui.painter()
            .layout_no_wrap(text.to_owned(), font, egui::Color32::WHITE)
            .size()
            .x
    };
    let fits = 7.0
        + gap
        + text_width(&count, egui::FontId::proportional(9.5))
        + gap
        + text_width(&scope, egui::FontId::monospace(8.5))
        <= ui.available_width();
    ui.horizontal(|ui| {
        let (dot, _) = ui.allocate_exact_size(egui::vec2(7.0, 7.0), egui::Sense::hover());
        ui.painter().circle_filled(dot.center(), 3.0, theme.ok());
        ui.label(egui::RichText::new(&count).size(9.5).color(theme.ok()));
        if fits {
            ui.with_layout(
                egui::Layout::right_to_left(egui::Align::Center),
                scope_label,
            );
        }
    });
    if !fits {
        scope_label(ui);
    }
}

/// The three rules with the most findings: dot, id, its layers and the count;
/// each opens its checklist filter.
fn top_rules_list(
    ui: &mut egui::Ui,
    theme: Theme,
    localizer: &Localizer,
    view: &PanelView<'_>,
    actions: &mut Vec<PanelAction>,
) {
    if view.top_rules.is_empty() {
        return;
    }
    ui.add_space(2.0);
    ui.separator();
    ui.horizontal(|ui| {
        ui.label(
            egui::RichText::new(localizer.tr("dfm-panel-top-rules"))
                .size(8.5)
                .color(theme.text_tertiary()),
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.label(
                egui::RichText::new(localizer.tr("dfm-panel-by-count"))
                    .size(8.5)
                    .color(theme.text_tertiary()),
            );
        });
    });
    for rule in view.top_rules {
        let width = ui.available_width();
        let (rect, _) = ui.allocate_exact_size(egui::vec2(width, 30.0), egui::Sense::hover());
        let name_rect =
            egui::Rect::from_min_max(rect.min, egui::pos2(rect.right() - 44.0, rect.bottom()));
        let count_rect =
            egui::Rect::from_min_max(egui::pos2(rect.right() - 44.0, rect.top()), rect.max);
        let mut name = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(name_rect)
                .layout(egui::Layout::top_down(egui::Align::Min)),
        );
        name.horizontal(|ui| {
            let (dot, _) = ui.allocate_exact_size(egui::vec2(7.0, 7.0), egui::Sense::hover());
            ui.painter().circle_filled(
                dot.center(),
                3.0,
                crate::widgets::severity_colour(&theme, rule.severity),
            );
            // The id and its layers are one two-line block, so the layers sit
            // directly under the id instead of under a full text row.
            ui.vertical(|ui| {
                ui.add(
                    egui::Label::new(
                        egui::RichText::new(&rule.rule)
                            .size(9.0)
                            .monospace()
                            .color(theme.accent_strong()),
                    )
                    .truncate(),
                );
                if !rule.layers.is_empty() {
                    ui.add(
                        egui::Label::new(
                            egui::RichText::new(rule.layers.join(" · ").to_uppercase())
                                .size(7.5)
                                .monospace()
                                .color(theme.text_tertiary()),
                        )
                        .truncate(),
                    );
                }
            });
        });
        let mut tail = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(count_rect)
                .layout(egui::Layout::right_to_left(egui::Align::Center)),
        );
        tail.label(
            egui::RichText::new(rule.count.to_string())
                .size(9.5)
                .monospace()
                .color(theme.text_secondary()),
        );
        let response = ui.interact(
            rect,
            ui.id().with(("dfm-rule", rule.rule.as_str())),
            egui::Sense::click(),
        );
        if response
            .on_hover_text(rule.rule.clone())
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .clicked()
        {
            actions.push(PanelAction::Rule(rule.rule.clone()));
        }
    }
}

/// `Open checklist` is the wide primary step; the waiver and a repeat run
/// sit beside it, so checking again after an edit is one click away.
fn result_actions(
    ui: &mut egui::Ui,
    theme: Theme,
    localizer: &Localizer,
    view: &PanelView<'_>,
    narrow: bool,
    actions: &mut Vec<PanelAction>,
) {
    if narrow {
        // The stacked steps keep their labels centred; a top-down layout that
        // aligns left leaves a full-width button looking like a text link.
        ui.with_layout(egui::Layout::top_down(egui::Align::Center), |ui| {
            primary_action(
                ui,
                theme,
                localizer,
                "dfm-panel-open-checklist",
                true,
                PanelAction::Checklist,
                actions,
            );
            secondary_action(
                ui,
                theme,
                localizer,
                "dfm-panel-waive",
                true,
                PanelAction::ReviewWaivers,
                actions,
            );
            if xs_button(ui, theme, &localizer.tr("action-run-dfm")) {
                actions.push(PanelAction::Run);
            }
        });
        return;
    }
    ui.horizontal(|ui| {
        let waive = 82.0;
        let run = 74.0;
        let primary = (ui.available_width() - waive - run - 12.0).max(80.0);
        primary_action_sized(
            ui,
            theme,
            localizer,
            "dfm-panel-open-checklist",
            primary,
            PanelAction::Checklist,
            actions,
        );
        secondary_action_sized(
            ui,
            theme,
            localizer,
            "dfm-panel-waive",
            waive,
            PanelAction::ReviewWaivers,
            actions,
        );
        if xs_button(ui, theme, &localizer.tr("action-run-dfm")) {
            actions.push(PanelAction::Run);
        }
    });
    if view.dfm_running {
        ui.add_space(3.0);
        ui.horizontal(|ui| {
            ui.spinner();
            ui.label(localizer.tr("job-running-dfm"));
        });
    }
}

/// One primary action of the dock.
fn primary_action(
    ui: &mut egui::Ui,
    theme: Theme,
    localizer: &Localizer,
    key: &str,
    full_width: bool,
    action: PanelAction,
    actions: &mut Vec<PanelAction>,
) {
    let width = if full_width {
        ui.available_width()
    } else {
        0.0
    };
    primary_action_sized(ui, theme, localizer, key, width, action, actions);
}

/// [`primary_action`] with an explicit width, for a row shared with another
/// button.
fn primary_action_sized(
    ui: &mut egui::Ui,
    theme: Theme,
    localizer: &Localizer,
    key: &str,
    width: f32,
    action: PanelAction,
    actions: &mut Vec<PanelAction>,
) {
    let button = egui::Button::new(
        egui::RichText::new(localizer.tr(key))
            .size(10.5)
            .strong()
            .color(theme.panel()),
    )
    .fill(theme.accent())
    .min_size(egui::vec2(width, 29.0));
    if crate::widgets::bordered_button(ui, button, egui::Stroke::new(1.0, theme.accent_strong()), 5)
        .clicked()
    {
        actions.push(action);
    }
}

/// One secondary action of the dock.
pub(super) fn secondary_action(
    ui: &mut egui::Ui,
    theme: Theme,
    localizer: &Localizer,
    key: &str,
    full_width: bool,
    action: PanelAction,
    actions: &mut Vec<PanelAction>,
) {
    let width = if full_width {
        ui.available_width()
    } else {
        0.0
    };
    secondary_action_sized(ui, theme, localizer, key, width, action, actions);
}

/// [`secondary_action`] with an explicit width, for a row shared with the
/// primary step.
pub(super) fn secondary_action_sized(
    ui: &mut egui::Ui,
    theme: Theme,
    localizer: &Localizer,
    key: &str,
    width: f32,
    action: PanelAction,
    actions: &mut Vec<PanelAction>,
) {
    let button = egui::Button::new(
        egui::RichText::new(localizer.tr(key))
            .size(10.5)
            .color(theme.text()),
    )
    .fill(theme.field())
    .min_size(egui::vec2(width, 28.0));
    if crate::widgets::bordered_button(ui, button, egui::Stroke::new(1.0, theme.panel_stroke()), 4)
        .clicked()
    {
        actions.push(action);
    }
}

/// The collapsed Setup row and the detail it opens.
fn setup_section(
    ui: &mut egui::Ui,
    theme: Theme,
    localizer: &Localizer,
    view: &PanelView<'_>,
    narrow: bool,
    actions: &mut Vec<PanelAction>,
) {
    // The mockup draws Setup as a bordered field, not a bare row: the box is
    // the only thing that separates the everyday loop from the form.
    ui.add_space(10.0);
    let id = ui.make_persistent_id("dfm-panel-setup");
    // A new session starts closed: Setup is one click away, never in the way.
    let mut state =
        egui::collapsing_header::CollapsingState::load_with_default_open(ui.ctx(), id, false);
    let open = state.is_open();
    let meta = setup_meta_text(view, localizer);
    let box_frame = egui::Frame::NONE
        .fill(theme.field())
        .stroke(egui::Stroke::new(1.0, theme.panel_stroke()))
        .corner_radius(4)
        .inner_margin(egui::Margin::symmetric(8, 6));
    let row = box_frame
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.set_min_height(21.0);
            if narrow {
                // At 300 the summary takes its own line, indented under the
                // label instead of widening the dock.
                ui.horizontal(|ui| {
                    chevron(ui, theme, open);
                    ui.label(
                        egui::RichText::new(localizer.tr("dfm-panel-setup"))
                            .size(10.0)
                            .color(theme.text()),
                    );
                });
                ui.horizontal(|ui| {
                    ui.add_space(19.0);
                    ui.label(
                        egui::RichText::new(&meta)
                            .size(8.5)
                            .color(theme.text_tertiary()),
                    );
                });
            } else {
                ui.horizontal(|ui| {
                    chevron(ui, theme, open);
                    ui.label(
                        egui::RichText::new(localizer.tr("dfm-panel-setup"))
                            .size(10.0)
                            .color(theme.text()),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(
                            egui::RichText::new(&meta)
                                .size(8.5)
                                .color(theme.text_tertiary()),
                        );
                    });
                });
            }
        })
        .response;
    let toggle = ui
        .interact(row.rect, id.with("row"), egui::Sense::click())
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .clicked();
    if toggle {
        state.toggle(ui);
    }
    state.show_body_unindented(ui, |ui| {
        profile_section(ui, theme, localizer, view, actions);
        if view.profile.is_some() {
            limits_section(ui, theme, localizer, view, narrow, actions);
        }
        netlist_section(ui, theme, localizer, view, actions);
    });
}

/// The expanding marker of the Setup field, from the bundled icon face.
///
/// `⌄` is not in the text faces and drew as an empty box once Setup opened.
fn chevron(ui: &mut egui::Ui, theme: Theme, open: bool) {
    ui.label(
        egui::RichText::new(if open {
            crate::fonts::ICON_CHEVRON_DOWN
        } else {
            crate::fonts::ICON_CHEVRON_RIGHT
        })
        .size(11.0)
        .color(theme.text_tertiary()),
    );
}

/// The collapsed summary: `17 template · 1 IPC · 4 not checked · 634 imported`.
///
/// Only the sources that exist are named, so a profile from a template does not
/// claim `0 manual` and a board without a netlist does not claim a count.
fn setup_meta_text(view: &PanelView<'_>, localizer: &Localizer) -> String {
    let mut parts = Vec::new();
    if let Some(counts) = view.profile.map(crate::windows::limit_counts) {
        for (count, key) in [
            (counts.template, "dfm-panel-source-template"),
            (counts.ipc, "dfm-panel-source-ipc"),
            (counts.manual, "dfm-panel-source-manual"),
            (counts.unset, "dfm-panel-source-unchecked"),
        ] {
            if count > 0 {
                parts.push(format!("{count} {}", localizer.tr(key)));
            }
        }
    } else {
        parts.push(localizer.tr("dfm-panel-no-profile"));
    }
    if let Some(count) = view.nets {
        parts.push(localizer.tr_args(
            if view.attachment.is_some() {
                "dfm-panel-netlist-imported"
            } else {
                "dfm-panel-netlist-extracted"
            },
            &[("count", count.to_string())],
        ));
    }
    parts.join(" · ")
}

/// The profile the run will use: its origin chips and the source summary.
fn profile_section(
    ui: &mut egui::Ui,
    theme: Theme,
    localizer: &Localizer,
    view: &PanelView<'_>,
    actions: &mut Vec<PanelAction>,
) {
    section_head(ui, theme, localizer, "panel-profile");
    let Some(profile) = view.profile else {
        ui.label(
            egui::RichText::new(localizer.tr("dfm-profile-none"))
                .size(9.5)
                .color(theme.warn()),
        );
        if crate::widgets::bordered_button(
            ui,
            egui::Button::new(egui::RichText::new(localizer.tr("dfm-profile-new")).size(10.0))
                .fill(theme.field())
                .min_size(egui::vec2(ui.available_width(), 24.0)),
            egui::Stroke::new(1.0, theme.panel_stroke()),
            4,
        )
        .clicked()
        {
            actions.push(PanelAction::NewProfile);
        }
        section_end(ui);
        return;
    };
    ui.horizontal(|ui| {
        ui.label(
            egui::RichText::new(&profile.name)
                .size(9.5)
                .color(theme.text()),
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if xs_button(ui, theme, &localizer.tr("dfm-profile-edit")) {
                actions.push(PanelAction::OpenProfile);
            }
            if xs_button(ui, theme, &localizer.tr("dfm-profile-new")) {
                actions.push(PanelAction::NewProfile);
            }
        });
    });
    ui.add_space(5.0);
    ui.horizontal_wrapped(|ui| {
        for (index, text) in view.profile_chips.iter().enumerate() {
            chip(ui, theme, text, index == 0);
        }
    });
    let summary = limits_total(crate::windows::limit_counts(profile), localizer);
    let response = ui.add(
        egui::Label::new(
            egui::RichText::new(summary)
                .size(9.0)
                .color(theme.text_tertiary()),
        )
        .sense(egui::Sense::click()),
    );
    if response
        .on_hover_text(localizer.tr("dfm-panel-limits-open"))
        .clicked()
    {
        actions.push(PanelAction::OpenProfile);
    }
    if view.report.is_some() {
        ui.add_space(5.0);
        ui.horizontal(|ui| {
            if xs_button(ui, theme, &localizer.tr("action-run-dfm")) {
                actions.push(PanelAction::Run);
            }
        });
    }
    section_end(ui);
}

/// One small bordered button of a section header.
fn xs_button(ui: &mut egui::Ui, theme: Theme, text: &str) -> bool {
    crate::widgets::bordered_button(
        ui,
        egui::Button::new(egui::RichText::new(text).size(8.5))
            .fill(theme.field())
            .min_size(egui::vec2(0.0, 20.0)),
        egui::Stroke::new(1.0, theme.panel_stroke()),
        3,
    )
    .clicked()
}

/// One origin chip: the template in accent, the rest on the field surface.
fn chip(ui: &mut egui::Ui, theme: Theme, text: &str, accent: bool) {
    egui::Frame::NONE
        .fill(if accent {
            theme.accent_soft()
        } else {
            theme.field()
        })
        .stroke(egui::Stroke::new(
            1.0,
            if accent {
                theme.accent_line()
            } else {
                theme.panel_stroke()
            },
        ))
        .corner_radius(3)
        .inner_margin(egui::Margin::symmetric(5, 2))
        .show(ui, |ui| {
            ui.label(egui::RichText::new(text).size(8.5).color(if accent {
                theme.accent_strong()
            } else {
                theme.text_secondary()
            }));
        });
}

/// The netlist state and its one action; remove lives in a small menu.
fn netlist_section(
    ui: &mut egui::Ui,
    theme: Theme,
    localizer: &Localizer,
    view: &PanelView<'_>,
    actions: &mut Vec<PanelAction>,
) {
    section_head(ui, theme, localizer, "panel-netlist");
    let line = netlist_line(view.report, view.attachment, view.nets, localizer);
    let (count, rest) = split_leading_count(&line);
    ui.horizontal_wrapped(|ui| {
        if !count.is_empty() {
            ui.label(
                egui::RichText::new(count)
                    .size(14.0)
                    .monospace()
                    .color(theme.text()),
            );
        }
        ui.label(
            egui::RichText::new(rest)
                .size(10.0)
                .color(theme.text_secondary()),
        );
    });
    if let Some(name) = view.attachment {
        let file = view
            .report
            .and_then(|report| report.netlist.as_deref())
            .map_or_else(
                || name.to_owned(),
                |note| {
                    localizer.tr_args(
                        "dfm-panel-netlist-file",
                        &[
                            ("name", note.label.clone()),
                            ("matched", note.matched.to_string()),
                            ("named", note.propagated.to_string()),
                        ],
                    )
                },
            );
        ui.add(
            egui::Label::new(
                egui::RichText::new(&file)
                    .size(9.0)
                    .monospace()
                    .color(theme.text_tertiary()),
            )
            .truncate(),
        )
        .on_hover_text(file);
    }
    ui.horizontal(|ui| {
        let label = if view.attachment.is_some() {
            "dfm-panel-netlist-replace"
        } else {
            "dfm-panel-netlist-attach"
        };
        if crate::widgets::bordered_button(
            ui,
            egui::Button::new(egui::RichText::new(localizer.tr(label)).size(9.5))
                .fill(theme.field())
                .min_size(egui::vec2(0.0, 22.0)),
            egui::Stroke::new(1.0, theme.panel_stroke()),
            4,
        )
        .clicked()
        {
            actions.push(PanelAction::AttachNetlist);
        }
        if view.attachment.is_some() {
            let more = ui.add(
                // The horizontal-ellipsis glyph U+22EF is not in the bundled
                // face and draws as a box; U+2026 is, and is what the
                // "Replace…" button beside it already uses.
                egui::Button::new(
                    egui::RichText::new("…")
                        .size(10.5)
                        .color(theme.text_secondary()),
                )
                .frame(false),
            );
            egui::Popup::menu(&more).show(|ui| {
                if ui.button(localizer.tr("dfm-netlist-remove")).clicked() {
                    actions.push(PanelAction::RemoveNetlist);
                    ui.close();
                }
            });
        }
        if view.nets_running {
            ui.spinner();
            ui.label(localizer.tr("job-running-nets"));
        }
    });
    if let Some(error) = view.netlist_error {
        ui.label(egui::RichText::new(error).size(9.0).color(theme.danger()));
    }
    section_end(ui);
}

/// Splits "634 imported (…)" into the bold count and the quiet rest.
fn split_leading_count(line: &str) -> (&str, &str) {
    let end = line
        .find(|character: char| !character.is_ascii_digit())
        .unwrap_or(line.len());
    if end == 0 {
        return ("", line);
    }
    (&line[..end], line[end..].trim_start())
}

/// The fixed footer: the board line on the left and the same state pill as the
/// header on the right. A stale report keeps its explanation on the pill.
fn footer(ui: &mut egui::Ui, theme: Theme, localizer: &Localizer, view: &PanelView<'_>) {
    ui.separator();
    ui.horizontal(|ui| {
        ui.label(
            egui::RichText::new(footer_line(view.objects, view.layers, localizer))
                .size(9.5)
                .color(theme.text_tertiary()),
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let text = if view.report.is_none() {
                localizer.tr("dfm-panel-no-report")
            } else {
                header_state_text(view, localizer)
            };
            let pill = pill(ui, theme, &text, state_colour(view, theme));
            if let Some(note) = stale_note(view.report.is_some() && view.stale, localizer) {
                pill.on_hover_text(note);
            }
        });
    });
}

/// The stale report note, present only when the board moved after the run.
pub(super) fn stale_note(stale: bool, localizer: &Localizer) -> Option<String> {
    stale.then(|| localizer.tr("dfm-stale"))
}
