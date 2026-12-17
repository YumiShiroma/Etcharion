//! The limits table inside the DFM dock's Setup section.
//!
//! The rows, the source column and the two-line narrow form are shared with
//! nothing else; they live here so the state views stay readable.

use super::*;

/// The limits table, its source column and the count line that opens the
/// profile window.
pub(super) fn limits_section(
    ui: &mut egui::Ui,
    theme: Theme,
    localizer: &Localizer,
    view: &PanelView<'_>,
    narrow: bool,
    actions: &mut Vec<PanelAction>,
) {
    section_head(ui, theme, localizer, "dfm-profile-limits");
    let Some(profile) = view.profile else {
        return;
    };
    if !profile.checks_anything() {
        ui.label(
            egui::RichText::new(localizer.tr("dfm-profile-unset-all"))
                .size(10.5)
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
                            .size(10.5)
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
                .size(10.5)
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
                .size(10.5)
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
                .size(10.5)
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
                    .size(10.5)
                    .color(theme.text()),
            )
            .truncate(),
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.add(
                egui::Label::new(
                    egui::RichText::new(if unchecked { "—" } else { row.value.as_str() })
                        .size(10.5)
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
            .size(10.5)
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

/// The section heading inside Setup: the mockup's sentence-case label.
pub(super) fn section_head(ui: &mut egui::Ui, theme: Theme, localizer: &Localizer, key: &str) {
    ui.add_space(8.0);
    ui.label(
        egui::RichText::new(localizer.tr(key))
            .size(10.5)
            .color(theme.text_secondary()),
    );
    ui.add_space(5.0);
}

/// The rule between two sections, with the mockup's breathing room above it.
pub(super) fn section_end(ui: &mut egui::Ui) {
    ui.add_space(7.0);
    ui.separator();
}
