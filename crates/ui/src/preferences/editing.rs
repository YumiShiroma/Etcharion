//! Editing: the pointer, the zoom anchor, the selection frame and the keys.
//!
//! These settings bind how an edit is driven: which device the pointer is, what
//! a zoom keeps still, how thick the selection frame is, and which key runs
//! which command. The shortcut table shares the page with the pointer profile
//! because both answer "how do I do this on screen".

use super::{row, row_widget, subheading};
use crate::layout::ZoomAnchor;
use crate::*;

impl Shell {
    /// Pointer profile, zoom anchor and the selection frame.
    pub(super) fn preferences_editing(&mut self, ui: &mut egui::Ui) {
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
        row(ui, &helper, marker, |ui| {
            ui.checkbox(
                &mut self.layout.pointer_helper,
                self.localizer.tr("prefs-pointer-helper-enable"),
            )
            .on_hover_text(self.localizer.tr("prefs-pointer-helper-hint"));
        });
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
        self.preferences_shortcuts(ui);
    }

    /// The shortcut overrides, their conflicts and their reset.
    fn preferences_shortcuts(&mut self, ui: &mut egui::Ui) {
        let (title, _) = self.pref_label("prefs-shortcuts");
        subheading(ui, &title, self.theme.text_tertiary());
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
                .size(9.0)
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
        egui::CollapsingHeader::new(format!(
            "{} ({count})",
            self.localizer.tr("prefs-shortcuts-list")
        ))
        .id_salt("prefs-shortcuts-list")
        .default_open(false)
        .show(ui, |ui| self.shortcut_rows(ui, &mut capture, &mut start));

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
        let query = self.preferences.query.trim().to_lowercase();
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
                        .size(9.0)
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
                if ui
                    .add_sized([170.0, 18.0], egui::Button::new(label))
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
                            .size(9.0)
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
