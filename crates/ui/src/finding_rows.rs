//! Checklist rows: a rule header with its waive menu, and its findings.
//!
//! The widgets here return what the user asked for; the shell owns the waiver
//! list and the report. A rule header keeps its width: the `×N` count is the
//! menu, so the waive-by-rule actions do not add a column.

use crate::widgets::severity_colour;
use crate::*;

/// What a rule header asked for.
pub(crate) enum GroupAction {
    /// Fold or unfold the rule.
    Toggle,
    /// Waive the rule on one layer.
    WaiveLayer(String),
    /// Waive the rule on every layer.
    WaiveAll,
}

/// Draws a rule group header; returns what the user asked for.
///
/// The count `×N` is the menu: clicking it offers the rule-wide waivers, so the
/// row keeps its width and its appearance. A fully waived group is dimmed, not
/// hidden, so the rule that stopped firing is still on the list.
pub(crate) fn finding_group_row(
    ui: &mut egui::Ui,
    group: &crate::widgets::FindingGroup,
    open: bool,
    localizer: &Localizer,
    theme: &Theme,
) -> Option<GroupAction> {
    let dimmed = group.count > 0 && group.waived >= group.count;
    let colour = if dimmed {
        theme.text_tertiary()
    } else {
        severity_colour(theme, group.severity)
    };
    let mut action = None;
    ui.horizontal(|ui| {
        let (rect, _) = ui.allocate_exact_size(egui::vec2(7.0, 7.0), egui::Sense::hover());
        ui.painter().circle_filled(rect.center(), 3.0, colour);
        let caret = if open {
            crate::fonts::ICON_CHEVRON_DOWN
        } else {
            crate::fonts::ICON_CHEVRON_RIGHT
        };
        let text = egui::RichText::new(format!("{caret}  {}", group.rule))
            .size(11.0)
            .color(colour);
        if ui.add(egui::Button::new(text).frame(false)).clicked() {
            action = Some(GroupAction::Toggle);
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.label(
                egui::RichText::new(format!("{:.3}", Nm::new(group.limit_nm).to_mm()))
                    .size(10.5)
                    .monospace()
                    .color(theme.text_tertiary()),
            );
            ui.label(
                egui::RichText::new(format!("{:.3}", Nm::new(group.measured_nm).to_mm()))
                    .size(10.5)
                    .monospace()
                    .color(colour),
            );
            let count = ui
                .add(
                    egui::Label::new(
                        egui::RichText::new(format!("×{}", group.count))
                            .size(10.5)
                            .color(theme.text_tertiary()),
                    )
                    .sense(egui::Sense::click()),
                )
                .on_hover_text(localizer.tr("dfm-waive-rule"));
            egui::Popup::menu(&count).show(|ui| {
                for layer in &group.layers {
                    let label =
                        localizer.tr_args("dfm-waive-rule-layer", &[("layer", layer.clone())]);
                    if ui.button(label).clicked() {
                        action = Some(GroupAction::WaiveLayer(layer.clone()));
                        ui.close();
                    }
                }
                if ui.button(localizer.tr("dfm-waive-rule-all")).clicked() {
                    action = Some(GroupAction::WaiveAll);
                    ui.close();
                }
            });
        });
    });
    action
}

/// The checklist header: errors, warnings, info when there is any, and the
/// number of findings a waiver accepted. Both the remaining and the waived
/// numbers are shown, so a silenced rule never disappears from the total.
pub(crate) fn finding_summary(
    errors: usize,
    warnings: usize,
    info: usize,
    waived: usize,
    localizer: &Localizer,
) -> String {
    let mut parts = vec![
        format!("{errors} {}", localizer.tr("dfm-errors")),
        format!("{warnings} {}", localizer.tr("dfm-warnings")),
    ];
    if info > 0 {
        parts.push(format!("{info} {}", localizer.tr("dfm-info")));
    }
    if waived > 0 {
        parts.push(format!("{waived} {}", localizer.tr("dfm-waived")));
    }
    parts.join(" · ")
}

/// Draws one finding inside an open group; returns whether it was clicked.
pub(crate) fn finding_instance_row(
    ui: &mut egui::Ui,
    finding: &etcharion_dfm::Finding,
    selected: bool,
    waived: bool,
    theme: &Theme,
) -> bool {
    let colour = severity_colour(theme, finding.severity);
    let mut clicked = false;
    ui.horizontal(|ui| {
        ui.add_space(14.0);
        let label = if finding.layer.is_empty() {
            format!(
                "{:.3}, {:.3}",
                Nm::new(finding.position_nm[0]).to_mm(),
                Nm::new(finding.position_nm[1]).to_mm()
            )
        } else {
            finding.layer.clone()
        };
        clicked = ui
            .selectable_label(selected, egui::RichText::new(label).size(10.5))
            .clicked();
        if waived {
            ui.label(egui::RichText::new("✓").size(10.5).color(theme.ok()));
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.label(
                egui::RichText::new(format!("{:.3}", Nm::new(finding.limit_nm).to_mm()))
                    .size(10.5)
                    .monospace()
                    .color(theme.text_tertiary()),
            );
            ui.label(
                egui::RichText::new(format!("{:.3}", Nm::new(finding.measured_nm).to_mm()))
                    .size(10.5)
                    .monospace()
                    .color(colour),
            );
        });
    });
    clicked
}
