//! Editing: the pointer, the zoom anchor, the selection frame and the keys.
//!
//! These settings bind how an edit is driven: which device the pointer is, what
//! a zoom keeps still, how thick the selection frame is, and which key runs
//! which command. The shortcut table shares the page with the pointer profile
//! because both answer "how do I do this on screen".

use super::{check_row, row, row_widget, subheading};
use crate::layout::ZoomAnchor;
use crate::*;

impl Shell {
    /// Pointer profile, zoom anchor, the selection frame and the shortcuts.
    ///
    /// The page is two columns: the settings stay on the left and the shortcut
    /// table on the right, so neither has to be scrolled past the other.
    pub(super) fn preferences_editing(&mut self, ui: &mut egui::Ui) {
        let gap = 18.0;
        let available = ui.available_width();
        if available < 720.0 {
            // A narrow window stacks the two halves: a 220-point column cannot
            // hold a label and a 170-point key button, and the overflow used to
            // widen the window past its frame.
            self.editing_inputs(ui);
            self.editing_snapping(ui);
            ui.add_space(10.0);
            self.preferences_shortcuts(ui);
            return;
        }
        let column = ((available - gap) * 0.5).max(220.0);
        ui.horizontal_top(|ui| {
            ui.vertical(|ui| {
                ui.set_max_width(column);
                ui.set_width(column);
                self.editing_inputs(ui);
                self.editing_snapping(ui);
            });
            ui.add_space(gap);
            ui.vertical(|ui| {
                ui.set_max_width(ui.available_width());
                ui.set_width(ui.available_width());
                self.preferences_shortcuts(ui);
            });
        });
    }

    /// The left column: pointer, zoom anchor and selection frame.
    fn editing_inputs(&mut self, ui: &mut egui::Ui) {
        let (input, marker) = self.pref_label("prefs-input");
        row(ui, &input, marker, |ui| {
            for (profile, key) in [
                (InputProfile::Mouse, "input-mouse"),
                (InputProfile::Touchpad, "input-touchpad"),
            ] {
                if ui
                    .selectable_label(self.layout.input == profile, self.localizer.tr(key))
                    .clicked()
                {
                    self.layout.input = profile;
                }
            }
        });
        let (helper, marker) = self.pref_label("prefs-pointer-helper");
        check_row(ui, &helper, marker, &mut self.layout.pointer_helper)
            .on_hover_text(self.localizer.tr("prefs-pointer-helper-hint"));
        self.prefs_hint(ui, "prefs-pointer-helper-enable");
        self.prefs_hint(ui, "prefs-pointer-helper-hint");
        let (anchor, marker) = self.pref_label("zoom-anchor");
        row(ui, &anchor, marker, |ui| {
            for (anchor, key) in [
                (ZoomAnchor::Cursor, "zoom-anchor-cursor"),
                (ZoomAnchor::Centre, "zoom-anchor-centre"),
                (ZoomAnchor::Origin, "zoom-anchor-origin"),
            ] {
                if ui
                    .selectable_label(self.layout.zoom_anchor == anchor, self.localizer.tr(key))
                    .clicked()
                {
                    self.layout.zoom_anchor = anchor;
                }
            }
        });
        let (width, marker) = self.pref_label("prefs-selection-width");
        row(ui, &width, marker, |ui| {
            ui.add(
                egui::Slider::new(&mut self.layout.selection_px, 0.5..=4.0)
                    .step_by(0.25)
                    .suffix(" px"),
            )
            .on_hover_text(self.localizer.tr("prefs-selection-width-hint"));
        });
        self.prefs_hint(ui, "prefs-selection-width-hint");
    }

    /// Grid and object snapping, the same rule the Coords card uses.
    fn editing_snapping(&mut self, ui: &mut egui::Ui) {
        let (title, _) = self.pref_label("prefs-snapping");
        subheading(ui, &title, self.theme.text_tertiary());
        let (grid, marker) = self.pref_label("prefs-snap-grid");
        check_row(ui, &grid, marker, &mut self.layout.snap_grid)
            .on_hover_text(self.localizer.tr("panel-snap-grid"));
        let (objects, marker) = self.pref_label("prefs-snap-object");
        check_row(ui, &objects, marker, &mut self.layout.snap_object)
            .on_hover_text(self.localizer.tr("panel-snap-object"));
        let (step, marker) = self.pref_label("prefs-grid-step");
        row(ui, &step, marker, |ui| {
            ui.add(
                egui::DragValue::new(&mut self.layout.snap_step_mm)
                    .speed(0.05)
                    .range(0.001..=10.0)
                    .max_decimals(3)
                    .suffix(" mm"),
            );
        });
    }

    /// The shortcut overrides, their conflicts and their reset.
    fn preferences_shortcuts(&mut self, ui: &mut egui::Ui) {
        let (title, _) = self.pref_label("prefs-shortcuts");
        subheading(ui, &title, self.theme.text_tertiary());
        ui.add(
            egui::TextEdit::singleline(&mut self.preferences.shortcuts_query)
                .hint_text(self.localizer.tr("prefs-shortcut-search"))
                .desired_width(f32::INFINITY),
        );
        let conflicts = crate::shortcuts::conflicts(&self.layout.shortcut_overrides);
        if !conflicts.is_empty() {
            let pairs = conflicts
                .iter()
                .map(|(first, second)| {
                    format!(
                        "{} / {}",
                        self.localizer.tr(crate::shortcuts::help_key(first)),
                        self.localizer.tr(crate::shortcuts::help_key(second))
                    )
                })
                .collect::<Vec<_>>()
                .join(", ");
            ui.label(
                egui::RichText::new(format!(
                    "{}: {pairs}",
                    self.localizer.tr("prefs-shortcuts-conflict")
                ))
                .size(10.5)
                .color(self.theme.danger()),
            );
        }
        ui.horizontal(|ui| {
            if ui
                .button(self.localizer.tr("prefs-shortcuts-reset"))
                .clicked()
            {
                self.layout.shortcut_overrides.clear();
                self.preferences.capture = None;
            }
            if ui.button(self.localizer.tr("help-shortcuts")).clicked() {
                self.menus.show_shortcuts = true;
            }
        });
        self.prefs_hint(ui, "prefs-shortcuts-hint");

        // A binding is chosen by pressing the keys, not by typing them: the
        // same physical key produces a different character under a Cyrillic
        // layout, so typed text would record the wrong key.
        let mut capture = self.preferences.capture;
        if let Some(index) = capture
            && let Some(press) = ui.input(|input| crate::shortcuts::capture(&input.events))
        {
            if let Some(binding) = crate::shortcuts::BINDINGS.get(index)
                && let crate::shortcuts::Capture::Bind(text) = press
            {
                let key = binding.shortcut.key();
                if text == binding.keys.join(" / ") {
                    self.layout.shortcut_overrides.remove(key);
                } else {
                    self.layout.shortcut_overrides.insert(key.to_owned(), text);
                }
            }
            capture = None;
        }

        let mut start = None;
        let count = crate::shortcuts::BINDINGS.len();
        egui::ScrollArea::vertical()
            .id_salt("prefs-shortcut-list")
            .max_height(ui.available_height().max(160.0))
            .auto_shrink([false, false])
            .show(ui, |ui| {
                egui::CollapsingHeader::new(format!(
                    "{} ({count})",
                    self.localizer.tr("prefs-shortcuts-list")
                ))
                .id_salt("prefs-shortcuts-list")
                .default_open(true)
                .show(ui, |ui| self.shortcut_rows(ui, &mut capture, &mut start));
            });

        if let Some(index) = start {
            capture = Some(index);
        } else if capture.is_some() && ui.input(|input| input.pointer.any_pressed()) {
            // A click anywhere else puts the table back to sleep.
            capture = None;
        }
        if capture != self.preferences.capture {
            // The row only shows "press keys" on the next frame, and egui
            // otherwise waits for another event before drawing it.
            ui.ctx().request_repaint();
        }
        self.preferences.capture = capture;
    }

    fn shortcut_rows(
        &mut self,
        ui: &mut egui::Ui,
        capture: &mut Option<usize>,
        start: &mut Option<usize>,
    ) {
        let localizer = &self.localizer;
        let theme = self.theme;
        let query = self.preferences.shortcuts_query.trim().to_lowercase();
        let overrides = &mut self.layout.shortcut_overrides;
        let mut group = "";
        for (index, binding) in crate::shortcuts::BINDINGS.iter().enumerate() {
            if binding.group != group {
                if !group.is_empty() {
                    ui.add_space(6.0);
                }
                group = binding.group;
                ui.label(
                    egui::RichText::new(localizer.tr(group).to_uppercase())
                        .size(10.5)
                        .color(theme.text_tertiary()),
                );
            }
            let key = binding.shortcut.key();
            let default = binding.keys.join(" / ");
            let text = overrides
                .get(key)
                .cloned()
                .unwrap_or_else(|| default.clone());
            let changed = text != default;
            let name = localizer.tr(binding.help);
            let marker =
                (!query.is_empty() && name.to_lowercase().contains(&query)).then(|| theme.accent());
            let mut label = egui::RichText::new(name).size(10.5);
            if changed {
                label = label.color(theme.accent());
            }
            row_widget(ui, label, marker, |ui| {
                let label = if *capture == Some(index) {
                    egui::RichText::new(localizer.tr("prefs-shortcuts-press"))
                        .italics()
                        .color(theme.accent())
                } else {
                    egui::RichText::new(&text)
                };
                let key_width = ui.available_width().clamp(70.0, 170.0);
                if ui
                    .add_sized([key_width, 18.0], egui::Button::new(label))
                    .on_hover_text(format!(
                        "{}: {default}",
                        localizer.tr("prefs-shortcuts-default")
                    ))
                    .clicked()
                {
                    *start = Some(index);
                }
                if changed && !crate::shortcuts::valid_text(&text) {
                    ui.label(
                        egui::RichText::new(localizer.tr("prefs-shortcuts-invalid"))
                            .size(10.5)
                            .color(theme.danger()),
                    );
                }
                if changed
                    && ui
                        .small_button("↺")
                        .on_hover_text(localizer.tr("prefs-shortcuts-reset-one"))
                        .clicked()
                {
                    overrides.remove(key);
                }
            });
        }
    }
}
