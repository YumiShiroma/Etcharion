//! The DFM dock: a report header, then limits, netlist and findings.
//!
//! The panel is a report first and a form second. The run and its counts sit
//! above the scroll body so they stay put while the sections scroll; the
//! sections are separated by rules rather than boxed as cards; the footer names
//! the board and never scrolls. The widgets here take a [`PanelView`] and return
//! the [`PanelAction`]s the user asked for, so the shell owns every write and
//! the drawing has no state of its own.

use std::collections::BTreeSet;
use std::time::Duration;

use crate::windows::{DfmUi, LimitCounts, LimitRow, LimitSource};
use crate::*;

/// Width below which the dock reflows: the limits rows take a second line for
/// their source and the header splits its counts onto a second line.
const NARROW: f32 = 340.0;

/// Where a limit row's value came from, with the dock's own wording.
///
/// An IPC row names the standard it was read from (`IPC-6012F`), because the
/// generic word "IPC" would not tell the reader which edition set the number.
fn source_text(row: &LimitRow, localizer: &Localizer) -> String {
    if row.source == LimitSource::Ipc
        && let Some(detail) = &row.detail
    {
        return detail.clone();
    }
    localizer
        .tr(match row.source {
            LimitSource::Template => "dfm-panel-source-template",
            LimitSource::Ipc => "dfm-panel-source-ipc",
            LimitSource::Manual => "dfm-panel-source-manual",
            LimitSource::Unchecked => "dfm-panel-source-unchecked",
        })
        .to_owned()
}

/// The age of the report in the kicker: just now, minutes, hours or days.
fn age_text(age: Option<Duration>, localizer: &Localizer) -> String {
    let Some(age) = age else {
        return localizer.tr("dfm-panel-just-now");
    };
    let seconds = age.as_secs();
    if seconds < 60 {
        localizer.tr("dfm-panel-just-now")
    } else if seconds < 3_600 {
        localizer.tr_args(
            "dfm-panel-minutes-ago",
            &[("count", (seconds / 60).to_string())],
        )
    } else if seconds < 86_400 {
        localizer.tr_args(
            "dfm-panel-hours-ago",
            &[("count", (seconds / 3_600).to_string())],
        )
    } else {
        localizer.tr_args(
            "dfm-panel-days-ago",
            &[("count", (seconds / 86_400).to_string())],
        )
    }
}

/// The chips of the Profile section: where the profile came from and its class.
fn profile_chips(
    profile: &etcharion_dfm::Profile,
    templates: &[etcharion_dfm::Template],
    localizer: &Localizer,
) -> Vec<String> {
    let mut chips = Vec::new();
    match profile.template_origin() {
        Some((id, level, foil)) => {
            let name = templates
                .iter()
                .find(|template| template.id == id)
                .map_or(id, |template| {
                    template
                        .name
                        .split(" · ")
                        .next()
                        .unwrap_or(&template.name)
                        .to_owned()
                });
            chips.push(name);
            chips.push(crate::windows::level_label(localizer, &level));
            if let Some(foil) = foil {
                chips.push(format!("{foil} µm"));
            }
        }
        None => chips.push(profile.name.clone()),
    }
    chips.push(format!(
        "{} {}",
        localizer.tr("dfm-profile-ipc-class"),
        profile.ipc_class
    ));
    chips
}

/// Whether the dock is wide enough for the limits source column.
fn shows_source_column(width: f32) -> bool {
    width >= NARROW
}

/// The dot that tells the four sources apart, in the dock's palette.
fn source_colour(theme: Theme, source: LimitSource) -> egui::Color32 {
    match source {
        LimitSource::Template => theme.accent(),
        LimitSource::Ipc => theme.text_secondary(),
        LimitSource::Manual => theme.ok(),
        LimitSource::Unchecked => theme.text_tertiary(),
    }
}

/// The count line under the limits: template, IPC, manual and not checked.
fn limits_total(counts: LimitCounts, localizer: &Localizer) -> String {
    localizer.tr_args(
        "dfm-panel-limits-total",
        &[
            ("template", counts.template.to_string()),
            ("ipc", counts.ipc.to_string()),
            ("manual", counts.manual.to_string()),
            ("unchecked", counts.unset.to_string()),
        ],
    )
}

/// The netlist row: the count and where the names came from.
fn netlist_line(
    report: Option<&etcharion_dfm::Report>,
    attachment: Option<&str>,
    nets: Option<usize>,
    localizer: &Localizer,
) -> String {
    if let Some(report) = report {
        let propagated = report
            .netlist
            .as_ref()
            .is_some_and(|note| note.matched > 0 && note.propagated > 0);
        let count = report.nets.to_string();
        return match report.net_source {
            Some(etcharion_model::NetSource::Imported) if propagated => {
                localizer.tr_args("dfm-panel-netlist-propagated", &[("count", count)])
            }
            Some(etcharion_model::NetSource::Imported) => {
                localizer.tr_args("dfm-panel-netlist-imported", &[("count", count)])
            }
            Some(etcharion_model::NetSource::Extracted) => {
                localizer.tr_args("dfm-panel-netlist-extracted", &[("count", count)])
            }
            None => localizer.tr("dfm-nets-needed"),
        };
    }
    if let Some(name) = attachment {
        return localizer.tr_args("dfm-panel-netlist-attached", &[("name", name.to_owned())]);
    }
    nets.map_or_else(
        || localizer.tr("dfm-nets-needed"),
        |count| {
            localizer.tr_args(
                "dfm-panel-netlist-extracted",
                &[("count", count.to_string())],
            )
        },
    )
}

/// How many rules the waived instances cover and which layers they name.
fn waiver_scope(report: &etcharion_dfm::Report) -> (usize, String) {
    let rules: BTreeSet<&str> = report
        .waived
        .iter()
        .map(|waived| waived.rule.as_str())
        .collect();
    let layers: BTreeSet<&str> = report
        .waived
        .iter()
        .map(|waived| waived.layer.as_str())
        .filter(|layer| !layer.is_empty())
        .collect();
    (
        rules.len(),
        layers
            .into_iter()
            .map(str::to_uppercase)
            .collect::<Vec<_>>()
            .join(", "),
    )
}

/// The board line at the foot of the dock.
fn footer_line(objects: usize, layers: usize, localizer: &Localizer) -> String {
    format!(
        "{objects} {} · {layers} {}",
        localizer.tr("dfm-objects-short"),
        localizer.tr("dfm-layers-short")
    )
}

/// What the user asked the dock to do.
#[derive(Clone, Debug, PartialEq, Eq)]
enum PanelAction {
    /// Run the checks against the board in front.
    Run,
    /// Clear the checklist filter and put the keyboard in its search.
    Checklist,
    /// Open the selected profile, or create one when none exists.
    OpenProfile,
    /// Open the creation wizard.
    NewProfile,
    /// Open the IPC-D-356 picker.
    AttachNetlist,
    /// Drop the attachment and re-run when a report is open.
    RemoveNetlist,
    /// Open the checklist at its waiver rows.
    ReviewWaivers,
    /// Show one severity in the checklist.
    Severity(etcharion_dfm::Severity),
    /// Search the checklist for one rule.
    Rule(String),
    /// Open Help on the DFM topic.
    Help,
    /// Fold the left column away.
    HideLeft,
}

/// Everything the dock draws, borrowed from the shell for one frame.
struct PanelView<'a> {
    /// The selected profile, when there is one.
    profile: Option<&'a etcharion_dfm::Profile>,
    /// The name in the header: the selected profile, or the report's own.
    profile_name: Option<&'a str>,
    /// The report on screen, if any.
    report: Option<&'a etcharion_dfm::Report>,
    /// Errors, warnings and infos, or `None` before a run.
    counts: Option<[usize; 3]>,
    /// The three rules that fire most often, with their layers and severity.
    top_rules: &'a [crate::panels::TopRule],
    /// Origin chips of the Profile section.
    profile_chips: &'a [String],
    /// Time since the report was installed, for the kicker.
    report_age: Option<Duration>,
    /// Time since the last run of this board, shown before a new run.
    last_run_age: Option<Duration>,
    /// The attached file's label, if any.
    attachment: Option<&'a str>,
    /// Nets the last extraction found, before a report exists.
    nets: Option<usize>,
    /// Why the last attachment was refused.
    netlist_error: Option<&'a str>,
    /// Objects on the board.
    objects: usize,
    /// Layers on the board.
    layers: usize,
    /// Whether the board moved after the report was produced.
    stale: bool,
    /// Whether a DFM job is running.
    dfm_running: bool,
    /// Whether the netlist extractor is running.
    nets_running: bool,
    /// Tooltip for the header's hide-column button.
    hide_left_hint: &'a str,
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
            ui.label(egui::RichText::new(text).size(10.5).color(colour));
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

impl Shell {
    /// Left panel in DFM mode: the run, its counts and the sections below it.
    pub(crate) fn dfm_panel(&mut self, ui: &mut egui::Ui) {
        let epoch = self.ui.dfm.report_epoch;
        let profile = self.current_profile();
        let report = self.dfm.as_ref();
        let counts = report.map(|report| self.finding_counts.counts(epoch, report));
        let top = report.map(|report| self.ui.dfm.top_rules.top(epoch, report));
        let top_rules = top.as_deref().map_or(&[][..], Vec::as_slice);
        let chips = profile
            .as_ref()
            .map(|profile| {
                profile_chips(
                    profile,
                    &self.ui.profiles.templates.templates,
                    &self.localizer,
                )
            })
            .unwrap_or_default();
        let hide_left_hint = self.panel_hide_hint(true);
        let view = PanelView {
            profile: profile.as_ref(),
            profile_name: profile
                .as_ref()
                .map(|profile| profile.name.as_str())
                .or_else(|| report.map(|report| report.profile.as_str())),
            report,
            counts,
            top_rules,
            profile_chips: &chips,
            report_age: self.ui.dfm.report_at.map(|at| at.elapsed()),
            last_run_age: self
                .ui
                .dfm
                .last_run_key
                .filter(|key| *key == self.board.key())
                .and(self.ui.dfm.last_run_at)
                .map(|at| at.elapsed()),
            attachment: self
                .ui
                .netlist
                .attachment()
                .map(|attachment| attachment.label.as_str()),
            nets: self.nets,
            netlist_error: self.ui.netlist.error.as_deref(),
            objects: self.frame.objects,
            layers: self.board.layers.len(),
            stale: self.dfm_is_stale(),
            dfm_running: self.frame.job == Some(JobKind::Dfm),
            nets_running: self.frame.nets_worker.busy(),
            hide_left_hint: &hide_left_hint,
        };
        let actions = view::dfm_panel_view(ui, self.theme, &self.localizer, &view);
        for action in actions {
            self.apply_dfm_panel_action(action);
        }
    }

    /// Applies what the dock asked for.
    fn apply_dfm_panel_action(&mut self, action: PanelAction) {
        match action {
            PanelAction::Run => self.run_dfm(),
            PanelAction::Checklist => {
                open_checklist(&mut self.ui.dfm);
                self.clear_finding_selection();
            }
            PanelAction::OpenProfile => {
                if self.current_profile().is_some() {
                    self.edit_profile();
                } else {
                    self.new_profile();
                }
            }
            PanelAction::NewProfile => self.new_profile(),
            PanelAction::AttachNetlist => self.start_dialog(FileDialog::Netlist),
            PanelAction::RemoveNetlist => self.remove_netlist(),
            PanelAction::ReviewWaivers => {
                review_waivers(&mut self.ui.dfm, self.dfm.as_ref());
                self.clear_finding_selection();
            }
            PanelAction::Severity(severity) => {
                filter_by_severity(&mut self.ui.dfm, severity);
                self.clear_finding_selection();
            }
            PanelAction::Rule(rule) => {
                filter_by_rule(&mut self.ui.dfm, &rule);
                self.clear_finding_selection();
            }
            PanelAction::Help => self.open_help(windows::HelpTopic::Dfm),
            PanelAction::HideLeft => self.layout.left.collapsed = true,
        }
    }
}

/// Clears the filter and the card and puts the keyboard in the search field.
fn open_checklist(dfm: &mut DfmUi) {
    dfm.show_all();
    dfm.search.clear();
    dfm.open_rule = None;
    dfm.search_focus = true;
}

/// Opens the checklist at its waiver rows, or its first waived rule.
fn review_waivers(dfm: &mut DfmUi, report: Option<&etcharion_dfm::Report>) {
    dfm.show_all();
    dfm.search.clear();
    dfm.search_focus = true;
    dfm.open_rule = report
        .and_then(|report| report.waived.first())
        .map(|waived| waived.rule.clone());
}

/// Shows one severity across every rule, so the rule chip goes.
///
/// The search stays: it narrows whatever filter is on, and its field is right
/// where the reader can see what is hiding a row.
fn filter_by_severity(dfm: &mut DfmUi, severity: etcharion_dfm::Severity) {
    dfm.filter.by_severity(Some(severity));
    dfm.open_rule = None;
}

/// Narrows the checklist to one rule, puts the severity back to All and
/// unfolds the rule.
///
/// The search is cleared, because a rule chosen in the dock opens the
/// checklist on that rule rather than on an earlier query.
fn filter_by_rule(dfm: &mut DfmUi, rule: &str) {
    dfm.filter.by_rule(rule);
    dfm.search.clear();
    dfm.open_rule = Some(rule.to_owned());
}

mod before;
#[cfg(test)]
mod grammar;
mod limits;
#[cfg(test)]
mod tests;
mod view;
