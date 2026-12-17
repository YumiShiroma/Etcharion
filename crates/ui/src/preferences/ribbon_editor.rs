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
use crate::ribbon::{self, RibbonAction, RibbonEntry};

pub(super) mod drag;

use drag::{DragEnd, RowDrag, RowKind, row_ink};

/// Height of one row in either pane, the same 24 points every page uses.
const ROW: f32 = 24.0;
/// Gap between the two panes.
const GAP: f32 = 1.0;
/// Inner width below which the two panes stack instead of sharing a row.
///
/// Each half needs a readable catalogue name and its actions; under this both
/// panes take the full width, one under the other, so neither overlap.
pub(super) const STACK_WIDTH: f32 = 520.0;
/// How far an action stays inside a bar that has to float over the rows.
pub(super) const OVERLAY_CLEARANCE: f32 = 4.0;

/// Whether the two panes stack vertically at `available`.
///
/// A pure function so the breakpoint can be tested without a window.
pub(super) fn stacked(available: f32) -> bool {
    available < STACK_WIDTH
}

/// The two panes of a given width, split equally.
///
/// `ribbon-v1` draws the catalogue and the mode list as two equal columns. A
/// narrow window still gets two non-overlapping panes, so neither may claim a
/// minimum wider than its share.
pub(super) fn pane_widths(available: f32) -> (f32, f32) {
    let pane = ((available - GAP) / 2.0).max(0.0);
    (pane, pane)
}

/// What the two panes and their gap claim from `available`.
///
/// This is the page's minimum width: it never exceeds what the card offers, so
/// the two-pane row cannot ask the window to grow and re-centre when Tools
/// opens. The horizontal row draws with zero item spacing, which leaves `GAP`
/// as the only space between the panes.
#[cfg(test)]
pub(super) fn panes_width(available: f32) -> f32 {
    let (left, right) = pane_widths(available);
    left + GAP + right
}

/// Draws the two equal panes of one row, with `GAP` as the only space between.
///
/// The layout's own item spacing is zeroed because [`pane_widths`] has already
/// taken the gap out of the width: leaving it in made the row claim eight
/// points more than the card offered, which widened and re-centred the window
/// whenever Tools opened. The callback gets the pane and whether it is the
/// right-hand one, and runs once for each.
pub(super) fn pane_row(ui: &mut egui::Ui, height: f32, mut draw: impl FnMut(&mut egui::Ui, bool)) {
    let (left, right) = pane_widths(ui.available_width());
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        for (pane, right_side) in [(left, false), (right, true)] {
            ui.allocate_ui_with_layout(
                egui::vec2(pane, height),
                egui::Layout::top_down(egui::Align::Min),
                |ui| draw(ui, right_side),
            );
            if !right_side {
                ui.add_space(GAP);
            }
        }
    });
}

/// The width a pane gives its rows, and the inset its actions keep.
///
/// Both panes reserve the bar the way the aperture rail does, so a floating
/// handle never sits over a remove cross or an arrow. When the pane is too
/// narrow for even a few points of content the bar has to overlay it; the rows
/// then use the full width but their actions stop `OVERLAY_CLEARANCE` before
/// the bar starts.
pub(super) fn pane_fit(available: f32, scroll: &egui::style::ScrollStyle) -> (f32, f32) {
    let content = crate::widgets::scroll_content_width(available, scroll);
    if content >= OVERLAY_CLEARANCE {
        (content, 0.0)
    } else {
        let inset = crate::widgets::scroll_bar_width(scroll) + OVERLAY_CLEARANCE;
        (available.max(0.0), inset)
    }
}

impl Shell {
    /// The two panes, the mode tabs and the search.
    pub(super) fn ribbon_editor(&mut self, ui: &mut egui::Ui) {
        let (title, _) = self.pref_label("prefs-ribbon");
        subheading(ui, &title, self.theme.text_tertiary());
        self.prefs_hint(ui, "prefs-ribbon-hint");
        if self.preferences.reset_ribbon_all.armed() {
            let mut confirmed = false;
            let mut cancelled = false;
            ui.horizontal(|ui| {
                ui.label(
                    egui::RichText::new(self.localizer.tr("prefs-ribbon-reset-confirm-all"))
                        .size(10.5)
                        .color(self.theme.warn()),
                );
                if ui.small_button(self.localizer.tr("action-reset")).clicked() {
                    confirmed = true;
                }
                if ui.small_button(self.localizer.tr("cancel")).clicked() {
                    cancelled = true;
                }
            });
            if confirmed && self.preferences.reset_ribbon_all.take() {
                ribbon::reset_unsaved(&mut self.layout);
                self.saved = Some(self.localizer.tr("prefs-ribbon-reset-all-done"));
            }
            if cancelled {
                self.preferences.reset_ribbon_all.cancel();
            }
        }
        self.ribbon_tabs(ui);
        ui.add_space(4.0);
        let height = ui.available_height().max(220.0);
        let width = ui.available_width();
        // The page stays inside the card it was given: no row may measure a
        // natural width past this, or egui widens the window and it slides.
        ui.set_max_width(width);
        if stacked(width) {
            let pane = ((height - GAP) / 2.0).max(160.0);
            self.ribbon_catalogue(ui, pane);
            ui.add_space(GAP);
            self.ribbon_order(ui, pane);
            return;
        }
        pane_row(ui, height, |ui, right| {
            if right {
                self.ribbon_order(ui, height);
            } else {
                self.ribbon_catalogue(ui, height);
            }
        });
    }

    /// One tab per mode, with the number of commands its list carries.
    fn ribbon_tabs(&mut self, ui: &mut egui::Ui) {
        let mut picked = None;
        let current = self.layout.preferences_ribbon_mode;
        ui.horizontal(|ui| {
            for mode in Mode::ALL {
                let label = self.localizer.tr(mode.short_key());
                let count = ribbon::order(&self.layout, mode)
                    .iter()
                    .filter(|entry| entry.action().is_some())
                    .count();
                let text = format!("{label} · {count}");
                if ui.selectable_label(current == mode, text).clicked() {
                    picked = Some(mode);
                }
            }
        });
        if let Some(mode) = picked
            && select_mode(&mut self.layout.preferences_ribbon_mode, mode)
        {
            let mut drag = RowDrag::read(&self.preferences);
            drag.settle(DragEnd::Cancelled);
            drag.write(&mut self.preferences);
        }
    }

    /// The catalogue: a search, then every command grouped as the factory does.
    fn ribbon_catalogue(&mut self, ui: &mut egui::Ui, height: f32) {
        let mode = self.layout.preferences_ribbon_mode;
        let query = self.preferences.ribbon_query.trim().to_lowercase();
        let listed = ribbon::order(&self.layout, mode);
        ui.horizontal(|ui| {
            ui.add(
                egui::Label::new(
                    egui::RichText::new(self.localizer.tr("prefs-ribbon-catalogue").to_uppercase())
                        .size(10.5)
                        .strong()
                        .color(self.theme.text_tertiary()),
                )
                .truncate()
                .selectable(false),
            );
            let total = ribbon::catalogue().len();
            let shown = catalogue_matches(&self.localizer, &query).len();
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(
                    egui::RichText::new(self.localizer.tr_args(
                        "prefs-ribbon-count",
                        &[("shown", shown.to_string()), ("total", total.to_string())],
                    ))
                    .size(10.5)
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
            .fill(self.theme.row_alt())
            .stroke(egui::Stroke::new(1.0, self.theme.panel_stroke()))
            .corner_radius(5.0)
            .inner_margin(egui::Margin::symmetric(7, 4))
            .show(ui, |ui| {
                egui::ScrollArea::vertical()
                    .id_salt("ribbon-catalogue")
                    .max_height(body)
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        let (content, action_inset) =
                            pane_fit(ui.available_width(), &ui.spacing().scroll);
                        ui.set_width(content);
                        let separator = self.localizer.tr("prefs-ribbon-separator");
                        if query.is_empty() || separator.to_lowercase().contains(&query) {
                            self.catalogue_separator(ui, mode, action_inset, &separator);
                        }
                        let mut group = "";
                        for action in matches {
                            if action.group() != group {
                                group = action.group();
                                ui.label(
                                    egui::RichText::new(group.to_uppercase())
                                        .size(10.5)
                                        .strong()
                                        .color(self.theme.text_tertiary()),
                                );
                            }
                            self.catalogue_row(
                                ui,
                                mode,
                                action,
                                listed.iter().any(|entry| entry.action() == Some(action)),
                                action_inset,
                            );
                        }
                    });
            });
    }

    /// One catalogue row: icon, name, key, and whether the mode has it.
    fn catalogue_row(
        &mut self,
        ui: &mut egui::Ui,
        mode: Mode,
        action: RibbonAction,
        listed: bool,
        action_inset: f32,
    ) {
        let width = ui.available_width();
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
                // A bare Image drawn under the row's interact rect came out as
                // a placeholder square; the same image inside a frame-less
                // button is the path the ribbon and the menus already use.
                ui.add(
                    egui::Button::image(
                        self.icons
                            .image(ui.ctx(), action.icon())
                            .fit_to_exact_size(egui::vec2(12.0, 12.0))
                            .tint(if listed {
                                self.theme.accent()
                            } else {
                                self.theme.text_tertiary()
                            }),
                    )
                    .frame(false)
                    .min_size(egui::vec2(12.0, 12.0)),
                );
                let mut name = egui::RichText::new(self.localizer.tr(action.label_key()))
                    .size(11.0)
                    .color(if action.applies(mode) {
                        self.theme.text_secondary()
                    } else {
                        self.theme.text_tertiary()
                    });
                if !action.applies(mode) {
                    name = name.italics();
                }
                ui.add(egui::Label::new(name).truncate().selectable(false));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.add_space(action_inset);
                    // Both glyphs are in the bundled subset, the ones the
                    // layer dock draws: a tick (U+2713) and the arrow that was
                    // here before are not, and fall back to an empty box.
                    let arrow = if listed {
                        fonts::ICON_MINUS
                    } else {
                        fonts::ICON_PLUS
                    };
                    if ui
                        .add(
                            egui::Button::new(egui::RichText::new(arrow).size(10.5))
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
                    let hint = applicability_hint(&self.localizer, mode, action);
                    ui.label(
                        egui::RichText::new(action.key())
                            .size(10.5)
                            .monospace()
                            .color(self.theme.text_tertiary()),
                    )
                    .on_hover_text(hint);
                });
            },
        );
        if add {
            ribbon::add(&mut self.layout, mode, action);
        }
    }

    /// The catalogue's separator row: one divider the mode can take.
    ///
    /// A separator is not in the command catalogue, since there is only one of
    /// them and no name to repeat: its own row inserts it where a divider
    /// belongs, before the last command.
    fn catalogue_separator(
        &mut self,
        ui: &mut egui::Ui,
        mode: Mode,
        action_inset: f32,
        label: &str,
    ) {
        let width = ui.available_width();
        let rect = egui::Rect::from_min_size(ui.cursor().min, egui::vec2(width, ROW));
        let response = ui.interact(
            rect,
            egui::Id::new(("ribbon-catalogue", "separator", mode)),
            egui::Sense::click(),
        );
        let mut insert = response.double_clicked();
        ui.allocate_ui_with_layout(
            egui::vec2(width, ROW),
            egui::Layout::left_to_right(egui::Align::Center),
            |ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                ui.add(
                    egui::Label::new(
                        egui::RichText::new(fonts::ICON_GRIP)
                            .size(10.5)
                            .color(self.theme.text_tertiary()),
                    )
                    .selectable(false),
                );
                ui.add(
                    egui::Label::new(
                        egui::RichText::new(label)
                            .size(11.0)
                            .color(self.theme.text_secondary()),
                    )
                    .truncate()
                    .selectable(false),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.add_space(action_inset);
                    if ui
                        .add(
                            egui::Button::new(egui::RichText::new(fonts::ICON_PLUS).size(10.5))
                                .frame(false)
                                .min_size(egui::vec2(16.0, 18.0)),
                        )
                        .on_hover_text(self.localizer.tr("prefs-ribbon-add"))
                        .clicked()
                    {
                        insert = true;
                    }
                });
            },
        );
        if insert {
            ribbon::insert_separator(&mut self.layout, mode, None);
        }
    }

    /// The active mode's list, top to bottom.
    fn ribbon_order(&mut self, ui: &mut egui::Ui, height: f32) {
        let mode = self.layout.preferences_ribbon_mode;
        let entries = ribbon::order(&self.layout, mode);
        let label = self.localizer.tr(mode.short_key());
        ui.horizontal(|ui| {
            ui.label(
                egui::RichText::new(
                    self.localizer
                        .tr_args("prefs-ribbon-mode-title", &[("mode", label.clone())]),
                )
                .size(10.5)
                .strong()
                .color(self.theme.text_tertiary()),
            );
            let total = ribbon::applicable_count(mode);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui
                    .small_button(
                        self.localizer
                            .tr_args("prefs-ribbon-reset-mode", &[("mode", label.clone())]),
                    )
                    .on_hover_text(self.localizer.tr("prefs-ribbon-reset"))
                    .clicked()
                {
                    self.preferences.ribbon_reset.ask(mode);
                }
                ui.label(
                    egui::RichText::new(self.localizer.tr_args(
                        "prefs-ribbon-count",
                        &[
                            ("shown", ribbon::shown_count(&self.layout, mode).to_string()),
                            ("total", total.to_string()),
                        ],
                    ))
                    .size(10.5)
                    .monospace()
                    .color(self.theme.text_tertiary()),
                );
            });
        });
        self.ribbon_reset_row(ui, mode);
        ui.label(
            egui::RichText::new(self.localizer.tr("prefs-ribbon-order-hint"))
                .size(10.5)
                .color(self.theme.text_tertiary()),
        );
        ui.add_space(4.0);
        let body = (height - 58.0).max(80.0);
        egui::Frame::NONE
            .fill(self.theme.row_alt())
            .stroke(egui::Stroke::new(1.0, self.theme.panel_stroke()))
            .corner_radius(5.0)
            .inner_margin(egui::Margin::symmetric(7, 4))
            .show(ui, |ui| {
                if entries.is_empty() {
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
                        let (content, action_inset) =
                            pane_fit(ui.available_width(), &ui.spacing().scroll);
                        ui.set_width(content);
                        let mut rows: Vec<(RibbonEntry, egui::Rect)> = Vec::new();
                        for (index, entry) in entries.iter().copied().enumerate() {
                            let rect = match entry {
                                RibbonEntry::Action(action) => self.ribbon_order_row(
                                    ui,
                                    mode,
                                    action,
                                    index,
                                    entries.len(),
                                    action_inset,
                                ),
                                RibbonEntry::Separator => self.ribbon_separator_row(
                                    ui,
                                    mode,
                                    index,
                                    entries.len(),
                                    action_inset,
                                ),
                            };
                            rows.push((entry, rect));
                        }
                        let drag = self.ribbon_drag_drop(ui, mode, &rows);
                        if drag.armed() {
                            for (index, (_, rect)) in rows.iter().enumerate() {
                                self.ribbon_row_indicator(ui, *rect, index, drag);
                            }
                        }
                    });
            });
    }

    /// The reset question, or the undo offer, under the active mode's header.
    fn ribbon_reset_row(&mut self, ui: &mut egui::Ui, mode: Mode) {
        let label = self.localizer.tr(mode.short_key());
        if self.preferences.ribbon_reset.pending() == Some(mode) {
            let mut confirmed = false;
            let mut cancelled = false;
            ui.horizontal(|ui| {
                ui.label(
                    egui::RichText::new(
                        self.localizer
                            .tr_args("prefs-ribbon-reset-confirm", &[("mode", label.clone())]),
                    )
                    .size(10.5)
                    .color(self.theme.warn()),
                );
                if ui.small_button(self.localizer.tr("action-reset")).clicked() {
                    confirmed = true;
                }
                if ui.small_button(self.localizer.tr("cancel")).clicked() {
                    cancelled = true;
                }
            });
            if confirmed && let Some(done) = self.preferences.ribbon_reset.confirm(&mut self.layout)
            {
                self.saved = Some(self.localizer.tr_args(
                    "prefs-ribbon-reset-done",
                    &[("mode", self.localizer.tr(done.short_key()))],
                ));
            }
            if cancelled {
                self.preferences.ribbon_reset.cancel();
            }
            return;
        }
        if self.preferences.ribbon_reset.undo_available() != Some(mode) {
            return;
        }
        ui.horizontal(|ui| {
            if ui
                .small_button(self.localizer.tr("prefs-ribbon-undo"))
                .clicked()
                && let Some(done) = self.preferences.ribbon_reset.undo(&mut self.layout)
            {
                self.saved = Some(self.localizer.tr_args(
                    "prefs-ribbon-undo-done",
                    &[("mode", self.localizer.tr(done.short_key()))],
                ));
            }
        });
    }

    /// One row of the active list, with its grip, marker and buttons.
    ///
    /// The row is never disabled: its ink comes from [`row_ink`], and the only
    /// row that loses colour is the one the drag lifted.
    fn ribbon_order_row(
        &mut self,
        ui: &mut egui::Ui,
        mode: Mode,
        action: RibbonAction,
        index: usize,
        len: usize,
        action_inset: f32,
    ) -> egui::Rect {
        let entry = RibbonEntry::Action(action);
        let changed = ribbon::changed(&self.layout, mode, action);
        let kind = if action.applies(mode) {
            RowKind::Applies
        } else {
            RowKind::Skipped
        };
        let lifted = RowDrag::read(&self.preferences).lifted(entry);
        let ink = row_ink(self.theme, kind, changed, lifted);
        let width = ui.available_width();
        let rect = egui::Rect::from_min_size(ui.cursor().min, egui::vec2(width, ROW));
        let mut name = egui::RichText::new(self.localizer.tr(action.label_key()))
            .size(11.0)
            .color(ink.label);
        if ink.italic {
            name = name.italics();
        }
        ui.allocate_ui_with_layout(
            egui::vec2(width, ROW),
            egui::Layout::left_to_right(egui::Align::Center),
            |ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                if ribbon_grip(ui, ink.number) {
                    RowDrag::read(&self.preferences)
                        .lift(entry, index)
                        .write(&mut self.preferences);
                }
                ui.label(
                    egui::RichText::new(format!("{:02}", index + 1))
                        .size(10.5)
                        .monospace()
                        .color(ink.number),
                );
                ui.add(
                    self.icons
                        .image(ui.ctx(), action.icon())
                        .fit_to_exact_size(egui::vec2(12.0, 12.0))
                        .tint(ink.icon),
                );
                ui.add(egui::Label::new(name).truncate().selectable(false));
                if kind == RowKind::Skipped {
                    ui.label(
                        egui::RichText::new(self.localizer.tr("prefs-ribbon-skip-note"))
                            .size(10.5)
                            .color(ink.number),
                    )
                    .on_hover_text(applicability_hint(
                        &self.localizer,
                        mode,
                        action,
                    ));
                }
                self.ribbon_row_actions(
                    ui,
                    mode,
                    entry,
                    RowPlace {
                        index,
                        len,
                        action_inset,
                    },
                );
            },
        );
        rect
    }

    /// One stored separator: grip, marker and the same remove and move buttons.
    fn ribbon_separator_row(
        &mut self,
        ui: &mut egui::Ui,
        mode: Mode,
        index: usize,
        len: usize,
        action_inset: f32,
    ) -> egui::Rect {
        let entry = RibbonEntry::Separator;
        let lifted = RowDrag::read(&self.preferences).lifted(entry);
        let ink = row_ink(self.theme, RowKind::Separator, false, lifted);
        let width = ui.available_width();
        let rect = egui::Rect::from_min_size(ui.cursor().min, egui::vec2(width, ROW));
        ui.allocate_ui_with_layout(
            egui::vec2(width, ROW),
            egui::Layout::left_to_right(egui::Align::Center),
            |ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                if ribbon_grip(ui, ink.number) {
                    RowDrag::read(&self.preferences)
                        .lift(entry, index)
                        .write(&mut self.preferences);
                }
                ui.label(
                    egui::RichText::new(format!("{:02}", index + 1))
                        .size(10.5)
                        .monospace()
                        .color(ink.number),
                );
                ui.add(
                    egui::Label::new(
                        egui::RichText::new(self.localizer.tr("prefs-ribbon-separator"))
                            .size(11.0)
                            .color(ink.label),
                    )
                    .truncate()
                    .selectable(false),
                );
                self.ribbon_row_actions(
                    ui,
                    mode,
                    entry,
                    RowPlace {
                        index,
                        len,
                        action_inset,
                    },
                );
            },
        );
        rect
    }

    /// The right-hand buttons of a row: changed dot, remove, down and up.
    fn ribbon_row_actions(
        &mut self,
        ui: &mut egui::Ui,
        mode: Mode,
        entry: RibbonEntry,
        place: RowPlace,
    ) {
        let RowPlace {
            index,
            len,
            action_inset,
        } = place;
        let changed = entry
            .action()
            .is_some_and(|action| ribbon::changed(&self.layout, mode, action));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.add_space(action_inset);
            if changed {
                ui.label(
                    egui::RichText::new("•")
                        .size(10.5)
                        .color(self.theme.accent()),
                )
                .on_hover_text(self.localizer.tr("prefs-ribbon-changed"));
            }
            if ui
                .add(egui::Button::new(fonts::ICON_MINUS).frame(false))
                .on_hover_text(self.localizer.tr("prefs-ribbon-remove"))
                .clicked()
            {
                ribbon_remove(&mut self.layout, mode, entry, index);
            }
            if index + 1 < len
                && ui
                    .add(egui::Button::new(fonts::arrow_down()).frame(false))
                    .on_hover_text(self.localizer.tr("prefs-ribbon-move-down"))
                    .clicked()
            {
                ribbon_nudge(&mut self.layout, mode, entry, index, 1);
            }
            if index > 0
                && ui
                    .add(egui::Button::new(fonts::arrow_up()).frame(false))
                    .on_hover_text(self.localizer.tr("prefs-ribbon-move-up"))
                    .clicked()
            {
                ribbon_nudge(&mut self.layout, mode, entry, index, -1);
            }
        });
    }

    /// The drag's hover fill and drop line, over the row they belong to.
    ///
    /// Painted from the row rectangle and [`RowDrag`] alone, after the row's own
    /// widgets: no row is ever disabled, so neither mark can disappear with an
    /// enabled state, and a row's content cannot cover them.
    fn ribbon_row_indicator(&self, ui: &egui::Ui, rect: egui::Rect, index: usize, drag: RowDrag) {
        let accent = self.theme.accent();
        if ui
            .ctx()
            .pointer_latest_pos()
            .is_some_and(|pointer| rect.contains(pointer))
        {
            ui.painter().rect_filled(
                rect,
                egui::CornerRadius::same(4),
                accent.gamma_multiply(0.08),
            );
        }
        if drag.drop_at() == Some(index) {
            ui.painter()
                .hline(rect.x_range(), rect.top(), egui::Stroke::new(1.5, accent));
        }
    }

    /// Tracks the pointer over the list and ends the gesture on every exit.
    ///
    /// Returns what is still armed, so the caller paints the hover fill and the
    /// drop line from it. A release applies the move; `Esc`, a lost focus and a
    /// mode switch cancel it and put the stored order back, because the move is
    /// only ever applied on the drop.
    fn ribbon_drag_drop(
        &mut self,
        ui: &mut egui::Ui,
        mode: Mode,
        rows: &[(RibbonEntry, egui::Rect)],
    ) -> RowDrag {
        let mut drag = RowDrag::read(&self.preferences);
        if !drag.armed() {
            return drag;
        }
        let cancelled = ui
            .ctx()
            .input(|input| input.key_pressed(egui::Key::Escape) || !input.focused);
        let released = ui.ctx().input(|input| input.pointer.any_released());
        let end = if cancelled {
            DragEnd::Cancelled
        } else if released {
            DragEnd::Dropped
        } else {
            DragEnd::Held
        };
        drag.follow(rows, ui.ctx().pointer_latest_pos());
        if let Some((from, to)) = drag.settle(end) {
            ribbon::move_to(&mut self.layout, mode, from, to);
        }
        drag.write(&mut self.preferences);
        drag
    }
}

/// Where a row sits in the list and how far its buttons keep from the bar.
#[derive(Clone, Copy, Debug)]
struct RowPlace {
    /// The row's position.
    index: usize,
    /// How many rows the list holds.
    len: usize,
    /// The inset the panes reserve for the scrollbar.
    action_inset: f32,
}

/// The grip a row is dragged by; true on the frame the drag starts.
fn ribbon_grip(ui: &mut egui::Ui, colour: egui::Color32) -> bool {
    ui.add(
        egui::Label::new(
            egui::RichText::new(fonts::ICON_GRIP)
                .size(10.5)
                .color(colour),
        )
        .sense(egui::Sense::drag()),
    )
    .drag_started()
}

/// Removes a row, whichever kind it is.
fn ribbon_remove(layout: &mut Layout, mode: Mode, entry: RibbonEntry, index: usize) {
    match entry {
        RibbonEntry::Action(action) => ribbon::remove(layout, mode, action),
        RibbonEntry::Separator => ribbon::remove_at(layout, mode, index),
    };
}

/// Moves a row by `delta`, whichever kind it is.
fn ribbon_nudge(layout: &mut Layout, mode: Mode, entry: RibbonEntry, index: usize, delta: isize) {
    match entry {
        RibbonEntry::Action(action) => ribbon::move_entry(layout, mode, action, delta),
        RibbonEntry::Separator => ribbon::move_index(layout, mode, index, delta),
    };
}

/// The hover text a row prints: its key when the mode can run it, the
/// not-applicable note when it cannot.
///
/// Both the catalogue's key hint and the skipped row's note go through this one
/// function, so the note can only appear for a command the same table skips.
pub(super) fn applicability_hint(
    localizer: &Localizer,
    mode: Mode,
    action: RibbonAction,
) -> String {
    if action.applies(mode) {
        action.key().to_owned()
    } else {
        localizer.tr("prefs-ribbon-not-applicable")
    }
}

/// Switches the editor to `clicked`, reporting whether it changed.
///
/// Selecting the mode already in front is a no-op, so a click on the active
/// chip cannot discard a drag or mark the preferences dirty.
pub(super) fn select_mode(current: &mut Mode, clicked: Mode) -> bool {
    if *current == clicked {
        return false;
    }
    *current = clicked;
    true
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
