//! Mockup-exact widgets for the stencil paste editor.
//!
//! The C mockup is a 980×650 dialog drawn at CSS pixel sizes: 9 px uppercase
//! section labels, 28 px field rows with a boxed monospace value, 25 px chips
//! and 12 px card padding. egui's stock widgets put different padding, colours
//! and spacing around the same content, so these helpers paint the mockup's
//! measurements and use egui only for hit testing.

use crate::*;

/// Height of the dialog header.
pub(super) const HEADER_H: f32 = 44.0;
/// Height of the dialog footer.
pub(super) const FOOTER_H: f32 = 58.0;
/// Height of one label/value row.
pub(super) const FIELD_H: f32 = 28.0;
/// Height of one chip.
pub(super) const CHIP_H: f32 = 25.0;
/// Section label size.
pub(super) const LABEL_SIZE: f32 = 9.0;
/// Field label size.
pub(super) const BODY_SIZE: f32 = 11.5;
/// Boxed value size.
pub(super) const MONO_SIZE: f32 = 12.0;
/// Chip text size.
pub(super) const CHIP_SIZE: f32 = 10.5;

/// The darker card surface inside the dialog.
#[must_use]
pub(super) fn card_fill(theme: Theme) -> egui::Color32 {
    match theme {
        Theme::Light => egui::Color32::from_rgb(0xf2, 0xf5, 0xf5),
        Theme::Dark | Theme::Midnight => egui::Color32::from_rgb(0x0d, 0x13, 0x1a),
    }
}

/// The preview well inside the centre card.
#[must_use]
pub(super) fn preview_fill(theme: Theme) -> egui::Color32 {
    match theme {
        Theme::Light => egui::Color32::from_rgb(0xea, 0xee, 0xed),
        Theme::Dark | Theme::Midnight => egui::Color32::from_rgb(0x08, 0x0d, 0x13),
    }
}

/// A muted rule under a field row.
fn rule_color(theme: Theme) -> egui::Color32 {
    let color = theme.panel_stroke();
    egui::Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 140)
}

/// Paints the dialog surface: shadow, rounded panel and its brighter outline.
pub(super) fn dialog_surface(ui: &egui::Ui, theme: Theme, rect: egui::Rect) {
    let shadow = egui::epaint::Shadow {
        offset: [0, 24],
        blur: 70,
        spread: 4,
        color: egui::Color32::from_black_alpha(150),
    };
    ui.painter().add(shadow.as_shape(rect, 10.0));
    ui.painter().rect(
        rect,
        10.0,
        theme.panel(),
        egui::Stroke::NONE,
        egui::StrokeKind::Inside,
    );
    let outline = match theme {
        Theme::Light => theme.panel_stroke(),
        Theme::Dark | Theme::Midnight => egui::Color32::from_rgb(0x3b, 0x45, 0x52),
    };
    ui.painter().rect_stroke(
        rect,
        10.0,
        egui::Stroke::new(1.0, outline),
        egui::StrokeKind::Inside,
    );
}

/// An uppercase section label with the mockup's 0.1 em letter spacing.
pub(super) fn section(ui: &mut egui::Ui, theme: Theme, text: &str) {
    let text = text.to_uppercase();
    let font = egui::FontId::proportional(LABEL_SIZE);
    let color = theme.text_tertiary();
    let spacing = LABEL_SIZE * 0.1;
    let sample = ui
        .painter()
        .layout_no_wrap("Д".to_owned(), font.clone(), color);
    let height = sample.size().y;
    let mut glyphs = Vec::new();
    let mut width = 0.0;
    for ch in text.chars() {
        let galley = ui
            .painter()
            .layout_no_wrap(ch.to_string(), font.clone(), color);
        let advance = galley.size().x;
        glyphs.push((galley, width));
        width += advance + spacing;
    }
    let width = (width - spacing).max(0.0);
    let (rect, _) = ui.allocate_exact_size(egui::vec2(width, height), egui::Sense::hover());
    let painter = ui.painter();
    for (galley, offset) in glyphs {
        painter.galley(egui::pos2(rect.left() + offset, rect.top()), galley, color);
    }
}

/// A small caption, not uppercased.
pub(super) fn caption(ui: &mut egui::Ui, theme: Theme, text: &str, size: f32) {
    ui.label(
        egui::RichText::new(text)
            .size(size)
            .color(theme.text_tertiary()),
    );
}

/// A card with the mockup's 12 px padding and 7 px corners.
pub(super) fn card(ui: &mut egui::Ui, theme: Theme, title: &str, add: impl FnOnce(&mut egui::Ui)) {
    egui::Frame::NONE
        .fill(card_fill(theme))
        .stroke(egui::Stroke::new(1.0, theme.panel_stroke()))
        .corner_radius(7.0)
        .inner_margin(egui::Margin::same(12))
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            section(ui, theme, title);
            ui.add_space(2.0);
            add(ui);
        });
}

/// A card with no heading, used by the selected-pad block.
pub(super) fn plain_card(ui: &mut egui::Ui, theme: Theme, add: impl FnOnce(&mut egui::Ui)) {
    egui::Frame::NONE
        .fill(card_fill(theme))
        .stroke(egui::Stroke::new(1.0, theme.panel_stroke()))
        .corner_radius(7.0)
        .inner_margin(egui::Margin::same(12))
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            add(ui);
        });
}

/// A card that fills a fixed height, used by the centre column.
pub(super) fn tall_card(
    ui: &mut egui::Ui,
    theme: Theme,
    title: &str,
    height: f32,
    add: impl FnOnce(&mut egui::Ui),
) {
    egui::Frame::NONE
        .fill(card_fill(theme))
        .stroke(egui::Stroke::new(1.0, theme.panel_stroke()))
        .corner_radius(7.0)
        .inner_margin(egui::Margin::same(12))
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            ui.set_min_height((height - 26.0).max(60.0));
            section(ui, theme, title);
            add(ui);
        });
}

/// A field row: label left, boxed monospace value right, muted rule below.
pub(super) fn field(ui: &mut egui::Ui, theme: Theme, label: &str, value: &str) {
    let width = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(egui::vec2(width, FIELD_H), egui::Sense::hover());
    let painter = ui.painter();
    painter.text(
        egui::pos2(rect.left(), rect.center().y),
        egui::Align2::LEFT_CENTER,
        label,
        egui::FontId::proportional(BODY_SIZE),
        theme.text_secondary(),
    );
    let galley = painter.layout_no_wrap(
        value.to_owned(),
        egui::FontId::monospace(MONO_SIZE),
        theme.text(),
    );
    let size = egui::vec2(galley.size().x + 16.0, 24.0);
    let box_rect = egui::Rect::from_min_size(
        egui::pos2(rect.right() - size.x, rect.center().y - size.y * 0.5),
        size,
    );
    paint_value_box(painter, theme, box_rect, false);
    painter.galley(
        egui::pos2(
            box_rect.left() + 8.0,
            box_rect.center().y - galley.size().y * 0.5,
        ),
        galley,
        theme.text(),
    );
    hairline(ui, theme, rect);
}

/// A field row whose value is a menu box, such as `Change shape ▼`.
pub(super) fn menu_field(
    ui: &mut egui::Ui,
    theme: Theme,
    label: &str,
    value: &str,
    arrow: bool,
) -> egui::Response {
    let width = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(egui::vec2(width, FIELD_H), egui::Sense::hover());
    let painter = ui.painter();
    painter.text(
        egui::pos2(rect.left(), rect.center().y),
        egui::Align2::LEFT_CENTER,
        label,
        egui::FontId::proportional(BODY_SIZE),
        theme.text_secondary(),
    );
    let galley = painter.layout_no_wrap(
        value.to_owned(),
        egui::FontId::monospace(MONO_SIZE),
        theme.text(),
    );
    let arrow_w = if arrow { 12.0 } else { 0.0 };
    let size = egui::vec2(galley.size().x + 16.0 + arrow_w, 24.0);
    let box_rect = egui::Rect::from_min_size(
        egui::pos2(rect.right() - size.x, rect.center().y - size.y * 0.5),
        size,
    );
    let response = ui.interact(
        box_rect,
        ui.id().with(("stencil-menu", label, value)),
        egui::Sense::click(),
    );
    paint_value_box(painter, theme, box_rect, response.hovered());
    painter.galley(
        egui::pos2(
            box_rect.left() + 8.0,
            box_rect.center().y - galley.size().y * 0.5,
        ),
        galley,
        theme.text(),
    );
    if arrow {
        let centre = egui::pos2(box_rect.right() - 9.0, box_rect.center().y);
        painter.add(egui::Shape::convex_polygon(
            vec![
                egui::pos2(centre.x - 3.5, centre.y - 1.8),
                egui::pos2(centre.x + 3.5, centre.y - 1.8),
                egui::pos2(centre.x, centre.y + 2.2),
            ],
            theme.text_secondary(),
            egui::Stroke::NONE,
        ));
    }
    hairline(ui, theme, rect);
    response
}

/// A field row with one editable millimetre value in a box.
pub(super) fn drag_field(
    ui: &mut egui::Ui,
    theme: Theme,
    label: &str,
    value: &mut f32,
    suffix: &str,
) {
    drag_field_in(ui, theme, label, value, suffix, 0.0..=20.0);
}

/// A field row with one editable value in a box and an explicit range.
pub(super) fn drag_field_in(
    ui: &mut egui::Ui,
    theme: Theme,
    label: &str,
    value: &mut f32,
    suffix: &str,
    range: std::ops::RangeInclusive<f32>,
) {
    let response = ui
        .allocate_ui_with_layout(
            egui::vec2(ui.available_width(), FIELD_H),
            egui::Layout::left_to_right(egui::Align::Center),
            |ui| {
                ui.label(
                    egui::RichText::new(label)
                        .size(BODY_SIZE)
                        .color(theme.text_secondary()),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    value_box(ui, theme, |ui| {
                        drag_value(ui, theme, value, suffix, range.clone());
                    });
                });
            },
        )
        .response;
    hairline(ui, theme, response.rect);
}

/// A field row with two editable values in one box, separated by a slash.
pub(super) fn drag_pair(
    ui: &mut egui::Ui,
    theme: Theme,
    label: &str,
    first: &mut f32,
    second: &mut f32,
) {
    drag_pair_in(ui, theme, label, first, second, 0.0..=20.0);
}

/// A two-value field row with an explicit range.
pub(super) fn drag_pair_in(
    ui: &mut egui::Ui,
    theme: Theme,
    label: &str,
    first: &mut f32,
    second: &mut f32,
    range: std::ops::RangeInclusive<f32>,
) {
    let response = ui
        .allocate_ui_with_layout(
            egui::vec2(ui.available_width(), FIELD_H),
            egui::Layout::left_to_right(egui::Align::Center),
            |ui| {
                ui.label(
                    egui::RichText::new(label)
                        .size(BODY_SIZE)
                        .color(theme.text_secondary()),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    value_box(ui, theme, |ui| {
                        drag_value(ui, theme, first, "", range.clone());
                        ui.label(
                            egui::RichText::new("/")
                                .size(MONO_SIZE)
                                .color(theme.text_tertiary()),
                        );
                        drag_value(ui, theme, second, "", range.clone());
                    });
                });
            },
        )
        .response;
    hairline(ui, theme, response.rect);
}

/// A field row whose value is a chip row, such as `Mode  Symm. Asymm.`.
pub(super) fn chip_field(
    ui: &mut egui::Ui,
    theme: Theme,
    label: &str,
    options: &[(String, bool)],
) -> Option<usize> {
    let total = options
        .iter()
        .map(|(text, _)| {
            ui.painter()
                .layout_no_wrap(
                    text.clone(),
                    egui::FontId::proportional(CHIP_SIZE),
                    theme.text_secondary(),
                )
                .size()
                .x
                + 20.0
        })
        .sum::<f32>()
        + 4.0 * options.len().saturating_sub(1) as f32;
    let mut chosen = None;
    let response = ui
        .allocate_ui_with_layout(
            egui::vec2(ui.available_width(), FIELD_H),
            egui::Layout::left_to_right(egui::Align::Center),
            |ui| {
                ui.label(
                    egui::RichText::new(label)
                        .size(BODY_SIZE)
                        .color(theme.text_secondary()),
                );
                ui.add_space((ui.available_width() - total).max(4.0));
                chosen = chips(ui, theme, options);
            },
        )
        .response;
    hairline(ui, theme, response.rect);
    chosen
}

/// The chip row: 10.5 px labels, 4 px gaps, amber fill for the chosen one.
///
/// Returns the index the user clicked.
pub(super) fn chips(ui: &mut egui::Ui, theme: Theme, options: &[(String, bool)]) -> Option<usize> {
    let mut chosen = None;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing = egui::vec2(4.0, 0.0);
        for (index, (text, selected)) in options.iter().enumerate() {
            let color = if *selected {
                theme.accent_strong()
            } else {
                theme.text_secondary()
            };
            let galley = ui.painter().layout_no_wrap(
                text.clone(),
                egui::FontId::proportional(CHIP_SIZE),
                color,
            );
            let size = egui::vec2(galley.size().x + 20.0, CHIP_H);
            let (rect, response) = ui.allocate_exact_size(size, egui::Sense::click());
            let fill = if *selected {
                theme.accent_soft()
            } else if response.hovered() {
                theme.hover()
            } else {
                egui::Color32::TRANSPARENT
            };
            let stroke = if *selected {
                egui::Stroke::new(1.0, theme.accent_line())
            } else {
                egui::Stroke::NONE
            };
            let painter = ui.painter();
            painter.rect(rect, 4.0, fill, stroke, egui::StrokeKind::Inside);
            painter.galley(rect.center() - galley.size() * 0.5, galley, color);
            if response.clicked() {
                chosen = Some(index);
            }
        }
    });
    chosen
}

/// A one-line clickable caption, used by the selected-pad target line.
pub(super) fn line_button(ui: &mut egui::Ui, theme: Theme, text: &str) -> egui::Response {
    let galley = ui.painter().layout_no_wrap(
        text.to_owned(),
        egui::FontId::proportional(9.5),
        theme.text_tertiary(),
    );
    let (rect, response) = ui.allocate_exact_size(
        egui::vec2(ui.available_width(), galley.size().y + 2.0),
        egui::Sense::click(),
    );
    let color = if response.hovered() {
        theme.text_secondary()
    } else {
        theme.text_tertiary()
    };
    ui.painter().galley(
        egui::pos2(rect.left(), rect.center().y - galley.size().y * 0.5),
        galley,
        color,
    );
    response
}

/// A footer button: 6 px by 14 px padding, amber for the primary action.
pub(super) fn button(ui: &mut egui::Ui, theme: Theme, label: &str, primary: bool) -> bool {
    let color = if primary {
        theme.accent_strong()
    } else {
        theme.text_secondary()
    };
    let galley = ui.painter().layout_no_wrap(
        label.to_owned(),
        egui::FontId::proportional(BODY_SIZE),
        color,
    );
    let size = egui::vec2(galley.size().x + 28.0, 30.0);
    let (rect, response) = ui.allocate_exact_size(size, egui::Sense::click());
    let (fill, stroke) = if primary {
        (
            egui::Color32::from_rgba_unmultiplied(0xfb, 0xbf, 0x24, 41),
            egui::Stroke::new(
                1.0,
                egui::Color32::from_rgba_unmultiplied(0xfb, 0xbf, 0x24, 128),
            ),
        )
    } else {
        (
            if response.hovered() {
                theme.hover()
            } else {
                egui::Color32::TRANSPARENT
            },
            egui::Stroke::new(1.0, theme.panel_stroke()),
        )
    };
    let painter = ui.painter();
    painter.rect(rect, 4.0, fill, stroke, egui::StrokeKind::Inside);
    painter.galley(rect.center() - galley.size() * 0.5, galley, color);
    response.clicked()
}

/// The close mark in the header: a 22 px bordered box.
pub(super) fn close_mark(ui: &mut egui::Ui, theme: Theme, rect: egui::Rect) -> bool {
    let response = ui.interact(rect, ui.id().with("stencil-close"), egui::Sense::click());
    let fill = if response.hovered() {
        theme.hover()
    } else {
        egui::Color32::TRANSPARENT
    };
    let painter = ui.painter();
    painter.rect(
        rect,
        4.0,
        fill,
        egui::Stroke::new(1.0, theme.panel_stroke()),
        egui::StrokeKind::Inside,
    );
    painter.text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        "×",
        egui::FontId::proportional(14.0),
        theme.text_tertiary(),
    );
    response.clicked()
}

/// A filled box around an editable control.
fn value_box(ui: &mut egui::Ui, theme: Theme, add: impl FnOnce(&mut egui::Ui)) {
    egui::Frame::NONE
        .fill(theme.field())
        .stroke(egui::Stroke::new(1.0, theme.panel_stroke()))
        .corner_radius(4.0)
        .inner_margin(egui::Margin::symmetric(8, 4))
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                add(ui);
            });
        });
}

/// Paints an empty or hovered value box.
fn paint_value_box(painter: &egui::Painter, theme: Theme, rect: egui::Rect, hovered: bool) {
    let fill = if hovered {
        theme.hover()
    } else {
        theme.field()
    };
    painter.rect(
        rect,
        4.0,
        fill,
        egui::Stroke::new(1.0, theme.panel_stroke()),
        egui::StrokeKind::Inside,
    );
}

/// One unboxed drag value inside a shared box.
fn drag_value(
    ui: &mut egui::Ui,
    theme: Theme,
    value: &mut f32,
    suffix: &str,
    range: std::ops::RangeInclusive<f32>,
) {
    ui.style_mut()
        .text_styles
        .insert(egui::TextStyle::Button, egui::FontId::monospace(MONO_SIZE));
    ui.style_mut().visuals.widgets.inactive.fg_stroke = egui::Stroke::new(1.0, theme.text());
    ui.style_mut().visuals.widgets.hovered.fg_stroke = egui::Stroke::new(1.0, theme.text());
    ui.style_mut().visuals.widgets.active.fg_stroke = egui::Stroke::new(1.0, theme.accent_strong());
    ui.style_mut().visuals.widgets.inactive.weak_bg_fill = egui::Color32::TRANSPARENT;
    ui.style_mut().visuals.widgets.hovered.weak_bg_fill = egui::Color32::TRANSPARENT;
    ui.style_mut().visuals.widgets.active.weak_bg_fill = egui::Color32::TRANSPARENT;
    ui.style_mut().visuals.widgets.hovered.bg_stroke = egui::Stroke::NONE;
    ui.style_mut().visuals.widgets.active.bg_stroke = egui::Stroke::NONE;
    ui.add(
        egui::DragValue::new(value)
            .speed(0.01)
            .range(range)
            .fixed_decimals(2)
            .suffix(suffix),
    );
}

/// The muted rule under a field row.
pub(super) fn hairline(ui: &egui::Ui, theme: Theme, rect: egui::Rect) {
    ui.painter().hline(
        rect.x_range(),
        rect.bottom() - 0.5,
        egui::Stroke::new(1.0, rule_color(theme)),
    );
}
