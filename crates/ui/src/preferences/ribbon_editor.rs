//! The ribbon editor: every command on the left, the active mode's list right.
//!
//! The two panes are the whole editor. The catalogue is the union of the build's
//! commands, filtered by name or stable key; the right pane is the list the
//! active mode draws, top to bottom. A double click or the arrow adds a command
//! to the end, the grip or the arrows reorder it, and the cross removes it.
//!
//! The mode tabs at the top switch which list is being edited. CAM, DFM, Panel
//! and Stencil never share one, so a change to one leaves the other three as
//! they were.

use super::*;
use crate::ribbon::{self, RibbonAction};

/// Height of one row in either pane, the same 24 points every page uses.
const ROW: f32 = 24.0;
/// Gap between the two panes.
const GAP: f32 = 1.0;
/// The pane split: the catalogue gets a little less than the ribbon.
const CATALOGUE_SHARE: f32 = 0.47;

impl Shell {
    /// The two panes, the mode tabs and the search.
    pub(super) fn ribbon_editor(&mut self, ui: &mut egui::Ui) {
        let (title, _) = self.pref_label("prefs-ribbon");
        subheading(ui, &title, self.theme.text_tertiary());
        self.prefs_hint(ui, "prefs-ribbon-hint");
        self.ribbon_tabs(ui);
        ui.add_space(4.0);
        let height = ui.available_height().max(220.0);
        let width = ui.available_width();
        let left = ((width - GAP) * CATALOGUE_SHARE).max(160.0);
        let right = (width - GAP - left).max(160.0);
        ui.horizontal_top(|ui| {
            ui.allocate_ui_with_layout(
                egui::vec2(left, height),
                egui::Layout::top_down(egui::Align::Min),
                |ui| {
                    self.ribbon_catalogue(ui, height);
                },
            );
            ui.add_space(GAP);
            ui.allocate_ui_with_layout(
                egui::vec2(right, height),
                egui::Layout::top_down(egui::Align::Min),
                |ui| {
                    self.ribbon_order(ui, height);
                },
            );
        });
    }

    /// One tab per mode, with the size of its list.
    fn ribbon_tabs(&mut self, ui: &mut egui::Ui) {
        let mut picked = None;
        ui.horizontal(|ui| {
            for mode in Mode::ALL {
                let label = self.localizer.tr(mode.short_key());
                let count = ribbon::order(&self.layout, mode).len();
                let text = format!("{label} · {count}");
                if ui
                    .selectable_label(self.preferences.ribbon_mode == mode, text)
                    .clicked()
                {
                    picked = Some(mode);
                }
            }
        });
        if let Some(mode) = picked {
            self.preferences.ribbon_mode = mode;
            self.preferences.ribbon_drag = None;
            self.preferences.ribbon_drop = None;
        }
    }

    /// The catalogue: a search, then every command grouped as the factory does.
    fn ribbon_catalogue(&mut self, ui: &mut egui::Ui, height: f32) {
        let mode = self.preferences.ribbon_mode;
        let query = self.preferences.ribbon_query.trim().to_lowercase();
        let listed = ribbon::order(&self.layout, mode);
        ui.horizontal(|ui| {
            ui.label(
                egui::RichText::new(self.localizer.tr("prefs-ribbon-catalogue").to_uppercase())
                    .size(9.0)
                    .strong()
                    .color(self.theme.text_tertiary()),
            );
            let total = ribbon::catalogue().len();
            let shown = catalogue_matches(&self.localizer, &query).len();
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(
                    egui::RichText::new(self.localizer.tr_args(
                        "prefs-ribbon-count",
                        &[("shown", shown.to_string()), ("total", total.to_string())],
                    ))
                    .size(9.5)
                    .monospace()
                    .color(self.theme.text_tertiary()),
                );
            });
        });
        ui.add(
            egui::TextEdit::singleline(&mut self.preferences.ribbon_query)
                .hint_text(self.localizer.tr("prefs-ribbon-filter"))
                .desired_width(f32::INFINITY),
        );
        ui.add_space(4.0);
        let matches = catalogue_matches(&self.localizer, &query);
        if matches.is_empty() {
            ui.label(
                egui::RichText::new(self.localizer.tr("prefs-ribbon-no-match"))
                    .size(10.5)
                    .color(self.theme.text_tertiary()),
            );
            return;
        }
        let body = (height - 62.0).max(80.0);
        egui::Frame::NONE
            .fill(egui::Color32::from_rgb(0x1b, 0x1b, 0x20))
            .stroke(egui::Stroke::new(
                1.0,
                egui::Color32::from_rgb(0x2b, 0x2b, 0x31),
            ))
            .corner_radius(5.0)
            .inner_margin(egui::Margin::symmetric(7, 4))
            .show(ui, |ui| {
                egui::ScrollArea::vertical()
                    .id_salt("ribbon-catalogue")
                    .max_height(body)
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        let mut group = "";
                        for action in matches {
                            if action.group() != group {
                                group = action.group();
                                ui.label(
                                    egui::RichText::new(group.to_uppercase())
                                        .size(8.5)
                                        .strong()
                                        .color(egui::Color32::from_rgb(0x66, 0x66, 0x6e)),
                                );
                            }
                            self.catalogue_row(ui, mode, action, listed.contains(&action));
                        }
                    });
            });
    }

    /// One catalogue row: icon, name, key, and whether the mode has it.
    fn catalogue_row(&mut self, ui: &mut egui::Ui, mode: Mode, action: RibbonAction, listed: bool) {
        let width = (ui.available_width() - 4.0).max(80.0);
        let rect = egui::Rect::from_min_size(ui.cursor().min, egui::vec2(width, ROW));
        let response = ui.interact(
            rect,
            egui::Id::new(("ribbon-catalogue", action.key(), mode)),
            egui::Sense::click(),
        );
        if listed {
            ui.painter().rect_filled(
                rect,
                egui::CornerRadius::same(4),
                self.theme.accent().gamma_multiply(0.10),
            );
        }
        let mut add = response.double_clicked();
        ui.allocate_ui_with_layout(
            egui::vec2(width, ROW),
            egui::Layout::left_to_right(egui::Align::Center),
            |ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                ui.add(
                    self.icons
                        .image(ui.ctx(), action.icon())
                        .fit_to_exact_size(egui::vec2(12.0, 12.0))
                        .tint(if listed {
                            self.theme.accent()
                        } else {
                            egui::Color32::from_rgb(0x66, 0x66, 0x6e)
                        }),
                );
                let mut name = egui::RichText::new(self.localizer.tr(action.label_key()))
                    .size(11.0)
                    .color(if action.applies(mode) {
                        egui::Color32::from_rgb(0xa8, 0xa8, 0xaf)
                    } else {
                        egui::Color32::from_rgb(0x66, 0x66, 0x6e)
                    });
                if !action.applies(mode) {
                    name = name.italics();
                }
                ui.add(egui::Label::new(name).truncate().selectable(false));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let arrow = if listed {
                        "✓"
                    } else {
                        fonts::ICON_ARROW_RIGHT
                    };
                    if ui
                        .add(
                            egui::Button::new(egui::RichText::new(arrow).size(10.0))
                                .frame(false)
                                .min_size(egui::vec2(16.0, 18.0)),
                        )
                        .on_hover_text(self.localizer.tr(if listed {
                            "prefs-ribbon-remove"
                        } else {
                            "prefs-ribbon-add"
                        }))
                        .clicked()
                    {
                        add = true;
                    }
                    let hint = if action.applies(mode) {
                        action.key().to_owned()
                    } else {
                        self.localizer.tr("prefs-ribbon-not-applicable")
                    };
                    ui.label(
                        egui::RichText::new(action.key())
                            .size(8.5)
                            .monospace()
                            .color(egui::Color32::from_rgb(0x66, 0x66, 0x6e)),
                    )
                    .on_hover_text(hint);
                });
            },
        );
        if add {
            ribbon::add(&mut self.layout, mode, action);
        }
    }

    /// The active mode's list, top to bottom.
    fn ribbon_order(&mut self, ui: &mut egui::Ui, height: f32) {
        let mode = self.preferences.ribbon_mode;
        let actions = ribbon::order(&self.layout, mode);
        let label = self.localizer.tr(mode.short_key());
        ui.horizontal(|ui| {
            ui.label(
                egui::RichText::new(
                    self.localizer
                        .tr_args("prefs-ribbon-mode-title", &[("mode", label.clone())]),
                )
                .size(10.0)
                .strong()
                .color(self.theme.text_tertiary()),
            );
            let total = ribbon::applicable_count(mode);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui
                    .small_button(
                        self.localizer
                            .tr_args("prefs-ribbon-reset-mode", &[("mode", label)]),
                    )
                    .on_hover_text(self.localizer.tr("prefs-ribbon-reset"))
                    .clicked()
                {
                    ribbon::reset_mode(&mut self.layout, mode);
                }
                ui.label(
                    egui::RichText::new(self.localizer.tr_args(
                        "prefs-ribbon-count",
                        &[
                            ("shown", ribbon::shown_count(&self.layout, mode).to_string()),
                            ("total", total.to_string()),
                        ],
                    ))
                    .size(9.5)
                    .monospace()
                    .color(self.theme.text_tertiary()),
                );
            });
        });
        ui.label(
            egui::RichText::new(self.localizer.tr("prefs-ribbon-order-hint"))
                .size(9.0)
                .color(self.theme.text_tertiary()),
        );
        ui.add_space(4.0);
        let body = (height - 58.0).max(80.0);
        let accent = self.theme.accent();
        egui::Frame::NONE
            .fill(egui::Color32::from_rgb(0x1b, 0x1b, 0x20))
            .stroke(egui::Stroke::new(
                1.0,
                egui::Color32::from_rgb(0x2b, 0x2b, 0x31),
            ))
            .corner_radius(5.0)
            .inner_margin(egui::Margin::symmetric(7, 4))
            .show(ui, |ui| {
                if actions.is_empty() {
                    ui.label(
                        egui::RichText::new(self.localizer.tr("prefs-ribbon-empty"))
                            .size(10.5)
                            .color(self.theme.text_tertiary()),
                    );
                    return;
                }
                egui::ScrollArea::vertical()
                    .id_salt("ribbon-order")
                    .max_height(body)
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        let mut rows: Vec<(RibbonAction, egui::Rect)> = Vec::new();
                        for (index, action) in actions.iter().copied().enumerate() {
                            let rect = self.ribbon_order_row(
                                ui,
                                mode,
                                action,
                                index,
                                actions.len(),
                                accent,
                            );
                            rows.push((action, rect));
                        }
                        self.ribbon_drag_drop(ui, mode, &rows);
                    });
            });
    }

    /// One row of the active list, with its grip, marker and buttons.
    fn ribbon_order_row(
        &mut self,
        ui: &mut egui::Ui,
        mode: Mode,
        action: RibbonAction,
        index: usize,
        len: usize,
        accent: egui::Color32,
    ) -> egui::Rect {
        let width = (ui.available_width() - 4.0).max(88.0);
        let rect = egui::Rect::from_min_size(ui.cursor().min, egui::vec2(width, ROW));
        let applies = action.applies(mode);
        let changed = ribbon::changed(&self.layout, mode, action);
        if self.preferences.ribbon_drop == Some(index) {
            ui.painter()
                .hline(rect.x_range(), rect.top(), egui::Stroke::new(1.5, accent));
        }
        ui.allocate_ui_with_layout(
            egui::vec2(width, ROW),
            egui::Layout::left_to_right(egui::Align::Center),
            |ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                let grip = ui.add(
                    egui::Label::new(
                        egui::RichText::new(fonts::ICON_GRIP)
                            .size(9.0)
                            .color(self.theme.text_tertiary()),
                    )
                    .sense(egui::Sense::drag()),
                );
                if grip.drag_started() {
                    self.preferences.ribbon_drag = Some(action);
                    self.preferences.ribbon_drop = Some(index);
                }
                ui.label(
                    egui::RichText::new(format!("{:02}", index + 1))
                        .size(9.5)
                        .monospace()
                        .color(self.theme.text_tertiary()),
                );
                ui.add(
                    self.icons
                        .image(ui.ctx(), action.icon())
                        .fit_to_exact_size(egui::vec2(12.0, 12.0))
                        .tint(if changed {
                            accent
                        } else {
                            self.theme.text_secondary()
                        }),
                );
                let name = self.localizer.tr(action.label_key());
                let mut text = egui::RichText::new(name).size(11.0);
                if applies {
                    text = text.color(egui::Color32::from_rgb(0xcf, 0xcf, 0xd4));
                } else {
                    text = text
                        .color(egui::Color32::from_rgb(0x66, 0x66, 0x6e))
                        .italics();
                }
                ui.add(egui::Label::new(text).truncate().selectable(false));
                if !applies {
                    ui.label(
                        egui::RichText::new(self.localizer.tr("prefs-ribbon-skip-note"))
                            .size(8.0)
                            .color(egui::Color32::from_rgb(0x66, 0x66, 0x6e)),
                    )
                    .on_hover_text(self.localizer.tr("prefs-ribbon-not-applicable"));
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if changed {
                        ui.label(egui::RichText::new("•").size(10.0).color(accent))
                            .on_hover_text(self.localizer.tr("prefs-ribbon-changed"));
                    }
                    if ui
                        .add(egui::Button::new(fonts::ICON_MINUS).frame(false))
                        .on_hover_text(self.localizer.tr("prefs-ribbon-remove"))
                        .clicked()
                    {
                        ribbon::remove(&mut self.layout, mode, action);
                    }
                    if index + 1 < len
                        && ui
                            .add(egui::Button::new(fonts::arrow_down()).frame(false))
                            .on_hover_text(self.localizer.tr("prefs-ribbon-move-down"))
                            .clicked()
                    {
                        ribbon::move_entry(&mut self.layout, mode, action, 1);
                    }
                    if index > 0
                        && ui
                            .add(egui::Button::new(fonts::arrow_up()).frame(false))
                            .on_hover_text(self.localizer.tr("prefs-ribbon-move-up"))
                            .clicked()
                    {
                        ribbon::move_entry(&mut self.layout, mode, action, -1);
                    }
                });
            },
        );
        rect
    }

    /// Tracks the pointer over the list and applies a released drag.
    fn ribbon_drag_drop(
        &mut self,
        ui: &mut egui::Ui,
        mode: Mode,
        rows: &[(RibbonAction, egui::Rect)],
    ) {
        let Some(action) = self.preferences.ribbon_drag else {
            return;
        };
        if let Some(pointer) = ui.ctx().pointer_latest_pos() {
            self.preferences.ribbon_drop = rows
                .iter()
                .position(|(_, rect)| pointer.y < rect.center().y)
                .or(Some(rows.len()));
        }
        if ui.ctx().input(|input| input.pointer.any_released()) {
            if let Some(to) = self.preferences.ribbon_drop {
                ribbon::move_to(&mut self.layout, mode, action, to);
            }
            self.preferences.ribbon_drag = None;
            self.preferences.ribbon_drop = None;
        }
    }
}

/// The commands whose name or stable key contains `query`, in factory order.
fn catalogue_matches(localizer: &Localizer, query: &str) -> Vec<RibbonAction> {
    let query = query.trim().to_lowercase();
    ribbon::catalogue()
        .into_iter()
        .filter(|action| {
            query.is_empty()
                || action.key().contains(&query)
                || localizer
                    .tr(action.label_key())
                    .to_lowercase()
                    .contains(&query)
        })
        .collect()
}
