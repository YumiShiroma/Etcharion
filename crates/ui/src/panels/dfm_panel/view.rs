//! The DFM dock's drawing: header, sections and footer.
//!
//! The functions here read [`super::PanelView`] and push the actions the user
//! asked for; no state lives in this module.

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
    header(ui, theme, localizer, view, narrow, &mut actions);
    ui.separator();
    egui::Panel::bottom("dfm-panel-footer")
        .frame(egui::Frame::NONE)
        .show(ui, |ui| footer(ui, theme, localizer, view));
    egui::ScrollArea::vertical()
        .id_salt("dfm-left")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            profile_section(ui, theme, localizer, view, &mut actions);
            netlist_section(ui, theme, localizer, view, &mut actions);
            limits_section(ui, theme, localizer, view, narrow, &mut actions);
            findings_section(ui, theme, localizer, view, &mut actions);
        });
    actions
}

/// The report header, its actions and the waived scope.
pub(super) fn header(
    ui: &mut egui::Ui,
    theme: Theme,
    localizer: &Localizer,
    view: &PanelView<'_>,
    narrow: bool,
    actions: &mut Vec<PanelAction>,
) {
    ui.label(
        egui::RichText::new(kicker_text(view, localizer))
            .size(8.5)
            .color(theme.text_tertiary()),
    );
    ui.add_space(2.0);
    let rows = header_rows(
        view.profile_name.unwrap_or("—"),
        view.counts,
        narrow,
        localizer,
    );
    for row in rows {
        let mut job = egui::text::LayoutJob::default();
        job.wrap.max_width = ui.available_width();
        for segment in row {
            let (font, colour) = match segment.style {
                Style::Brand => (egui::FontId::proportional(11.5), theme.accent_strong()),
                Style::Name => (egui::FontId::proportional(11.5), theme.text()),
                Style::Count(severity) => (
                    egui::FontId::monospace(11.0),
                    severity_count_colour(theme, severity, &segment.text),
                ),
                Style::Word => (egui::FontId::proportional(10.5), theme.text_secondary()),
                Style::Quiet => (egui::FontId::proportional(10.5), theme.text_tertiary()),
            };
            job.append(
                &segment.text,
                0.0,
                egui::TextFormat {
                    font_id: font,
                    color: colour,
                    ..Default::default()
                },
            );
        }
        ui.add(egui::Label::new(job));
    }
    ui.add_space(6.0);
    ui.horizontal_wrapped(|ui| {
        let run = crate::widgets::bordered_button(
            ui,
            egui::Button::new(
                egui::RichText::new(localizer.tr("action-run-dfm"))
                    .size(11.0)
                    .color(if view.dfm_running {
                        theme.text_tertiary()
                    } else {
                        theme.accent_strong()
                    }),
            )
            .fill(theme.accent_soft())
            .min_size(egui::vec2(112.0, 26.0)),
            egui::Stroke::new(1.0, theme.accent_line()),
            4,
        );
        if run.clicked() {
            actions.push(PanelAction::Run);
        }
        if view.dfm_running {
            ui.spinner();
        }
        if view.counts.is_some()
            && crate::widgets::bordered_button(
                ui,
                egui::Button::new(
                    egui::RichText::new(localizer.tr("dfm-panel-open-checklist")).size(10.5),
                )
                .fill(theme.field())
                .min_size(egui::vec2(92.0, 26.0)),
                egui::Stroke::new(1.0, theme.panel_stroke()),
                4,
            )
            .clicked()
        {
            actions.push(PanelAction::Checklist);
        }
    });
    if let Some(report) = view.report {
        let waived = report.waived_instances();
        if waived > 0 {
            let (rules, layers) = waiver_scope(report);
            ui.add_space(3.0);
            ui.label(
                egui::RichText::new(localizer.tr_args(
                    "dfm-panel-waived-scope",
                    &[
                        ("count", waived.to_string()),
                        ("rules", rules.to_string()),
                        ("layers", layers.to_string()),
                    ],
                ))
                .size(9.5)
                .color(theme.ok()),
            );
        }
    }
}

/// Severity colour of a count; a zero error count is good news, not red.
fn severity_count_colour(
    theme: Theme,
    severity: etcharion_dfm::Severity,
    text: &str,
) -> egui::Color32 {
    if severity == etcharion_dfm::Severity::Error && text.parse::<usize>() == Ok(0) {
        return theme.ok();
    }
    crate::widgets::severity_colour(&theme, severity)
}

/// The section heading: the mockup's sentence-case label on its own row.
fn section_head(ui: &mut egui::Ui, theme: Theme, localizer: &Localizer, key: &str) {
    ui.add_space(10.0);
    ui.label(
        egui::RichText::new(localizer.tr(key))
            .size(9.5)
            .color(theme.text_secondary()),
    );
    ui.add_space(6.0);
}

/// The rule between two sections, with the mockup's breathing room above it.
fn section_end(ui: &mut egui::Ui) {
    ui.add_space(9.0);
    ui.separator();
}

/// The profile the run will use: its origin chips and the source summary.
fn profile_section(
    ui: &mut egui::Ui,
    theme: Theme,
    localizer: &Localizer,
    view: &PanelView<'_>,
    actions: &mut Vec<PanelAction>,
) {
    ui.add_space(10.0);
    ui.horizontal(|ui| {
        ui.label(
            egui::RichText::new(localizer.tr("panel-profile"))
                .size(9.5)
                .color(theme.text_secondary()),
        );
        if view.profile.is_some() {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if xs_button(ui, theme, &localizer.tr("dfm-profile-edit")) {
                    actions.push(PanelAction::OpenProfile);
                }
                if xs_button(ui, theme, &localizer.tr("dfm-profile-new")) {
                    actions.push(PanelAction::NewProfile);
                }
            });
        }
    });
    ui.add_space(6.0);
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

/// The limits table, its source column and the count line that opens the
/// profile window.
fn limits_section(
    ui: &mut egui::Ui,
    theme: Theme,
    localizer: &Localizer,
    view: &PanelView<'_>,
    narrow: bool,
    actions: &mut Vec<PanelAction>,
) {
    section_head(ui, theme, localizer, "dfm-profile-limits");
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
    if !profile.checks_anything() {
        ui.label(
            egui::RichText::new(localizer.tr("dfm-profile-unset-all"))
                .size(9.0)
                .color(theme.warn()),
        );
    }
    let rows = crate::windows::limit_rows(profile, localizer);
    if !narrow {
        let width = ui.available_width();
        let gap = ui.spacing().item_spacing.x;
        let value_w = 96.0;
        let source_w = 96.0;
        ui.horizontal(|ui| {
            for (key, width) in [
                (
                    "dfm-panel-col-limit",
                    (width - value_w - source_w - 2.0 * gap).max(80.0),
                ),
                ("dfm-panel-col-value", value_w),
                ("dfm-panel-col-source", source_w),
            ] {
                let mut cell = crate::panels::cell(ui, width, 14.0);
                cell.add(
                    egui::Label::new(
                        egui::RichText::new(localizer.tr(key).to_uppercase())
                            .size(7.5)
                            .color(theme.text_tertiary()),
                    )
                    .truncate(),
                );
            }
        });
    }
    for row in &rows {
        if limit_row(ui, theme, localizer, row, narrow) {
            actions.push(PanelAction::OpenProfile);
        }
    }
    let total = limits_total(crate::windows::limit_counts(profile), localizer);
    let opens = crate::widgets::bordered_button_sized(
        ui,
        egui::vec2(ui.available_width(), 24.0),
        egui::Button::new(
            egui::RichText::new(format!("{total}  ›"))
                .size(9.5)
                .color(theme.accent_strong()),
        )
        .fill(theme.field()),
        egui::Stroke::new(1.0, theme.panel_stroke()),
        4,
    );
    if opens
        .on_hover_text(localizer.tr("dfm-panel-limits-open"))
        .clicked()
    {
        actions.push(PanelAction::OpenProfile);
    }
    section_end(ui);
}

/// One limit row: three columns at 430, two lines with the source under the
/// value at 300.
fn limit_row(
    ui: &mut egui::Ui,
    theme: Theme,
    localizer: &Localizer,
    row: &LimitRow,
    narrow: bool,
) -> bool {
    if narrow {
        limit_row_narrow(ui, theme, localizer, row)
    } else {
        limit_row_wide(ui, theme, localizer, row)
    }
}

/// The wide row: name, right-aligned value and the source with its dot.
fn limit_row_wide(ui: &mut egui::Ui, theme: Theme, localizer: &Localizer, row: &LimitRow) -> bool {
    let width = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(egui::vec2(width, 18.0), egui::Sense::hover());
    let source_w = 96.0;
    let value_w = 96.0;
    let label_rect = egui::Rect::from_min_max(
        rect.min,
        egui::pos2(rect.right() - value_w - source_w - 10.0, rect.bottom()),
    );
    let mut label = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(label_rect)
            .layout(egui::Layout::left_to_right(egui::Align::Center)),
    );
    label.add(
        egui::Label::new(
            egui::RichText::new(&row.label)
                .size(9.5)
                .color(theme.text()),
        )
        .truncate(),
    );
    let value_rect = egui::Rect::from_min_max(
        egui::pos2(rect.right() - value_w - source_w, rect.top()),
        egui::pos2(rect.right() - source_w - 4.0, rect.bottom()),
    );
    let mut value = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(value_rect)
            .layout(egui::Layout::right_to_left(egui::Align::Center)),
    );
    let unchecked = row.source == LimitSource::Unchecked;
    value.add(
        egui::Label::new(
            egui::RichText::new(if unchecked { "—" } else { row.value.as_str() })
                .size(9.5)
                .monospace()
                .color(if unchecked {
                    theme.text_tertiary()
                } else {
                    theme.text_secondary()
                }),
        )
        .truncate(),
    );
    let source_rect =
        egui::Rect::from_min_max(egui::pos2(rect.right() - source_w, rect.top()), rect.max);
    let mut cell = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(source_rect)
            .layout(egui::Layout::left_to_right(egui::Align::Center)),
    );
    source_cell(&mut cell, theme, localizer, row);
    clickable_row(ui, rect, row)
}

/// The narrow row: the value on the first line and the source beneath it.
fn limit_row_narrow(
    ui: &mut egui::Ui,
    theme: Theme,
    localizer: &Localizer,
    row: &LimitRow,
) -> bool {
    let left = ui.cursor().min.x;
    let width = ui.available_width();
    let top = ui.cursor().min.y;
    let unchecked = row.source == LimitSource::Unchecked;
    ui.horizontal(|ui| {
        ui.add(
            egui::Label::new(
                egui::RichText::new(&row.label)
                    .size(9.5)
                    .color(theme.text()),
            )
            .truncate(),
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.add(
                egui::Label::new(
                    egui::RichText::new(if unchecked { "—" } else { row.value.as_str() })
                        .size(9.5)
                        .monospace()
                        .color(if unchecked {
                            theme.text_tertiary()
                        } else {
                            theme.text_secondary()
                        }),
                )
                .truncate(),
            );
        });
    });
    ui.horizontal(|ui| {
        ui.add_space(8.0);
        source_cell(ui, theme, localizer, row);
    });
    ui.add_space(3.0);
    let rect = egui::Rect::from_min_max(
        egui::pos2(left, top),
        egui::pos2(left + width, ui.cursor().min.y),
    );
    clickable_row(ui, rect, row)
}

/// The source's dot and its name, shared by the column and the second line.
fn source_cell(ui: &mut egui::Ui, theme: Theme, localizer: &Localizer, row: &LimitRow) {
    let (dot, _) = ui.allocate_exact_size(egui::vec2(5.0, 5.0), egui::Sense::hover());
    ui.painter()
        .circle_filled(dot.center(), 2.5, source_colour(theme, row.source));
    ui.label(
        egui::RichText::new(source_text(row, localizer))
            .size(8.5)
            .color(if row.source == LimitSource::Unchecked {
                theme.text_tertiary()
            } else {
                theme.text_secondary()
            }),
    );
}

/// The whole row is the way into the profile window; its note is the tooltip.
fn clickable_row(ui: &mut egui::Ui, rect: egui::Rect, row: &LimitRow) -> bool {
    let response = ui.interact(
        rect,
        ui.id().with(("dfm-limit", row.label.as_str())),
        egui::Sense::click(),
    );
    if let Some(note) = &row.note {
        response.clone().on_hover_text(note);
    }
    response
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .clicked()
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
                egui::Button::new(
                    egui::RichText::new("⋯")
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

/// Errors, warnings, info, the waived scope and the top rules.
fn findings_section(
    ui: &mut egui::Ui,
    theme: Theme,
    localizer: &Localizer,
    view: &PanelView<'_>,
    actions: &mut Vec<PanelAction>,
) {
    section_head(ui, theme, localizer, "dfm-findings");
    let Some([errors, warnings, info]) = view.counts else {
        ui.label(
            egui::RichText::new(localizer.tr("panel-run-dfm"))
                .size(9.5)
                .color(theme.text_tertiary()),
        );
        section_end(ui);
        return;
    };
    severity_rows(ui, theme, localizer, [errors, warnings, info], actions);
    waived_row(ui, theme, localizer, view, actions);
    top_rules_list(ui, theme, localizer, view, actions);
    section_end(ui);
}

/// One clickable row per severity, with the count on the right.
fn severity_rows(
    ui: &mut egui::Ui,
    theme: Theme,
    localizer: &Localizer,
    counts: [usize; 3],
    actions: &mut Vec<PanelAction>,
) {
    for (severity, count, key) in [
        (etcharion_dfm::Severity::Error, counts[0], "dfm-errors"),
        (etcharion_dfm::Severity::Warning, counts[1], "dfm-warnings"),
        (etcharion_dfm::Severity::Info, counts[2], "dfm-info"),
    ] {
        let colour = if count == 0 && severity == etcharion_dfm::Severity::Error {
            theme.ok()
        } else {
            crate::widgets::severity_colour(&theme, severity)
        };
        let width = ui.available_width();
        let (rect, _) = ui.allocate_exact_size(egui::vec2(width, 20.0), egui::Sense::hover());
        let mut row = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(rect)
                .layout(egui::Layout::left_to_right(egui::Align::Center)),
        );
        let (dot, _) = row.allocate_exact_size(egui::vec2(7.0, 7.0), egui::Sense::hover());
        row.painter().circle_filled(dot.center(), 3.0, colour);
        row.label(
            egui::RichText::new(localizer.tr(key))
                .size(10.5)
                .color(theme.text_secondary()),
        );
        row.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.label(
                egui::RichText::new(count.to_string())
                    .size(10.5)
                    .monospace()
                    .color(colour),
            );
        });
        let response = ui.interact(
            rect,
            ui.id().with(("dfm-severity", key)),
            egui::Sense::click(),
        );
        if response
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .clicked()
        {
            actions.push(PanelAction::Severity(severity));
        }
    }
}

/// The waived scope and the way into the checklist's waiver rows.
fn waived_row(
    ui: &mut egui::Ui,
    theme: Theme,
    localizer: &Localizer,
    view: &PanelView<'_>,
    actions: &mut Vec<PanelAction>,
) {
    let Some(report) = view.report else {
        return;
    };
    let waived = report.waived_instances();
    if waived == 0 {
        return;
    }
    let (rules, layers) = waiver_scope(report);
    ui.label(
        egui::RichText::new(localizer.tr_args(
            "dfm-panel-waived-scope",
            &[
                ("count", waived.to_string()),
                ("rules", rules.to_string()),
                ("layers", layers.to_string()),
            ],
        ))
        .size(9.5)
        .color(theme.ok()),
    );
    if crate::widgets::bordered_button(
        ui,
        egui::Button::new(egui::RichText::new(localizer.tr("dfm-panel-review-waivers")).size(9.5))
            .fill(theme.field())
            .min_size(egui::vec2(0.0, 22.0)),
        egui::Stroke::new(1.0, theme.panel_stroke()),
        4,
    )
    .clicked()
    {
        actions.push(PanelAction::ReviewWaivers);
    }
}

/// The three rules with the most findings; each opens its filter.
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
    ui.add_space(4.0);
    ui.label(
        egui::RichText::new(localizer.tr("dfm-panel-top-rules").to_uppercase())
            .size(8.0)
            .color(theme.text_tertiary()),
    );
    for (rule, count) in view.top_rules {
        let width = ui.available_width();
        let (rect, _) = ui.allocate_exact_size(egui::vec2(width, 19.0), egui::Sense::hover());
        let name_rect =
            egui::Rect::from_min_max(rect.min, egui::pos2(rect.right() - 44.0, rect.bottom()));
        let count_rect =
            egui::Rect::from_min_max(egui::pos2(rect.right() - 44.0, rect.top()), rect.max);
        let mut name = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(name_rect)
                .layout(egui::Layout::left_to_right(egui::Align::Center)),
        );
        name.add(
            egui::Label::new(
                egui::RichText::new(rule)
                    .size(9.0)
                    .monospace()
                    .color(theme.text()),
            )
            .truncate(),
        );
        let mut tail = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(count_rect)
                .layout(egui::Layout::right_to_left(egui::Align::Center)),
        );
        tail.label(
            egui::RichText::new(count.to_string())
                .size(9.5)
                .monospace()
                .color(theme.text_secondary()),
        );
        let response = ui.interact(
            rect,
            ui.id().with(("dfm-rule", rule.as_str())),
            egui::Sense::click(),
        );
        if response
            .on_hover_text(rule.clone())
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .clicked()
        {
            actions.push(PanelAction::Rule(rule.clone()));
        }
    }
}

/// The fixed footer: the board line and, after an edit, the stale note.
fn footer(ui: &mut egui::Ui, theme: Theme, localizer: &Localizer, view: &PanelView<'_>) {
    ui.separator();
    ui.horizontal_wrapped(|ui| {
        ui.label(
            egui::RichText::new(footer_line(view.objects, view.layers, localizer))
                .size(9.5)
                .color(theme.text_tertiary()),
        );
        if let Some(note) = stale_note(view.stale, localizer) {
            ui.label(egui::RichText::new(note).size(9.5).color(theme.warn()));
        }
    });
}

/// The stale report note, present only when the board moved after the run.
pub(super) fn stale_note(stale: bool, localizer: &Localizer) -> Option<String> {
    stale.then(|| localizer.tr("dfm-stale").to_owned())
}
