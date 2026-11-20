//! The Preferences window: appearance, view, input and performance.
//!
//! Everything here writes straight into `Layout` or the shell fields; the
//! layout is saved at the end of the frame when it differs from the last saved
//! copy, so a preference needs no Apply button.

use std::path::Path;

use super::*;
use crate::layout::ZoomAnchor;
use crate::panels::layers::{colour32, rgba};

/// The locale key naming a colour set.
fn colour_slot_key(slot: etcharion_model::ColourSlot) -> &'static str {
    match slot {
        etcharion_model::ColourSlot::TopCopper => "colour-slot-top-copper",
        etcharion_model::ColourSlot::BottomCopper => "colour-slot-bottom-copper",
        etcharion_model::ColourSlot::InnerCopper => "colour-slot-inner-copper",
        etcharion_model::ColourSlot::SolderMask => "colour-slot-solder-mask",
        etcharion_model::ColourSlot::Silkscreen => "colour-slot-silkscreen",
        etcharion_model::ColourSlot::Paste => "colour-slot-paste",
        etcharion_model::ColourSlot::Drill => "colour-slot-drill",
        etcharion_model::ColourSlot::Outline => "colour-slot-outline",
        etcharion_model::ColourSlot::Mechanical => "colour-slot-mechanical",
        etcharion_model::ColourSlot::Other => "colour-slot-other",
    }
}

/// The Preferences window: whether it is open, and which binding is recording.
#[derive(Debug, Default)]
pub(crate) struct PreferencesUi {
    /// An icon whose Reset is waiting for the second click.
    pub(crate) icons_reset: Option<icons::Icon>,
    /// Why the last icons action failed, in words.
    pub(crate) icons_error: Option<String>,
    /// Whether the window is drawn.
    pub(crate) open: bool,
    /// Index into `shortcuts::BINDINGS` waiting for a key press.
    pub(crate) capture: Option<usize>,
}

/// Opens a folder in whatever file manager the session has.
///
/// `xdg-open` is the usual one; `gio` is on every GTK machine even where
/// `xdg-utils` is missing. Spawning without waiting leaves no zombie and no
/// inherited handles, and a failure is returned rather than swallowed: a button
/// that does nothing is worse than one that says why.
fn open_in_file_manager(path: &Path) -> Result<(), String> {
    use std::process::{Command, Stdio};
    let mut last = None;
    for program in ["xdg-open", "gio"] {
        let mut command = Command::new(program);
        if program == "gio" {
            command.arg("open");
        }
        match command
            .arg(path)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
        {
            Ok(_) => return Ok(()),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                last = Some(error.to_string());
            }
            Err(error) => return Err(format!("{program}: {error}")),
        }
    }
    Err(last.unwrap_or_else(|| "no file manager found".to_owned()))
}

impl Shell {
    /// Draws the window while `show_preferences` is set.
    pub(crate) fn preferences_window(&mut self, ctx: &egui::Context) {
        if !self.preferences.open {
            self.preferences.capture = None;
            return;
        }
        let mut open = self.preferences.open;
        let window = floating_window(
            self.layout.windows.get("preferences").copied(),
            "preferences",
            self.localizer.tr("prefs-title"),
            [470.0, 620.0],
        );
        let shown = window.open(&mut open).min_width(390.0).show(ctx, |ui| {
            egui::ScrollArea::vertical()
                .max_height(620.0)
                .show(ui, |ui| self.preferences_body(ui));
        });
        if let Some(rect) = window_rect(&shown)
            && self.layout.windows.get("preferences") != Some(&rect)
        {
            self.layout.windows.insert("preferences".to_owned(), rect);
        }
        self.preferences.open = open;
    }

    fn preferences_body(&mut self, ui: &mut egui::Ui) {
        self.preferences_appearance(ui);
        self.preferences_ribbon(ui);
        self.preferences_icons(ui);
        self.preferences_common(ui);
        self.preferences_typography(ui);
        self.preferences_layer_colours(ui);
        self.preferences_shortcuts(ui);
        self.preferences_view(ui);
        self.preferences_input(ui);
        self.preferences_performance(ui);
        self.preferences_footer(ui);
    }

    fn preferences_appearance(&mut self, ui: &mut egui::Ui) {
        ui.strong(self.localizer.tr("prefs-appearance"));
        ui.separator();
        ui.horizontal(|ui| {
            ui.label(self.localizer.tr("prefs-language"));
            for (code, label) in [("en", "English"), ("ru", "Русский")] {
                let chosen = self.layout.language == code;
                if ui.selectable_label(chosen, label).clicked() && !chosen {
                    self.set_language(code);
                }
            }
        });
        ui.horizontal(|ui| {
            ui.label(self.localizer.tr("prefs-theme"));
            for (theme, key) in [
                (Theme::Dark, "theme-dark"),
                (Theme::Midnight, "theme-midnight"),
                (Theme::Light, "theme-light"),
            ] {
                if ui
                    .selectable_label(self.theme == theme, self.localizer.tr(key))
                    .clicked()
                {
                    self.theme = theme;
                }
            }
        });
        ui.horizontal(|ui| {
            ui.label(self.localizer.tr("prefs-density"));
            for (density, key) in [
                (Density::Labels, "density-labels"),
                (Density::Icons, "density-icons"),
                (Density::Compact, "density-compact"),
            ] {
                if ui
                    .selectable_label(self.layout.density == density, self.localizer.tr(key))
                    .clicked()
                {
                    self.layout.density = density;
                }
            }
        });
        ui.horizontal(|ui| {
            ui.label(self.localizer.tr("prefs-toolbar"));
            for (width, key) in [
                (ToolbarWidth::Full, "toolbar-full"),
                (ToolbarWidth::Left, "toolbar-left"),
                (ToolbarWidth::Centered, "toolbar-centred"),
            ] {
                if ui
                    .selectable_label(self.layout.toolbar_width == width, self.localizer.tr(key))
                    .clicked()
                {
                    self.layout.toolbar_width = width;
                }
            }
        });
    }

    /// The CAM ribbon: which entries it holds and in what order.
    fn preferences_ribbon(&mut self, ui: &mut egui::Ui) {
        use crate::ribbon;
        ui.add_space(10.0);
        ui.strong(self.localizer.tr("prefs-ribbon"));
        ui.separator();
        self.prefs_hint(ui, "prefs-ribbon-hint");
        let rows = ribbon::order(&self.layout);
        let mut moved = None;
        for (index, action) in rows.iter().enumerate() {
            ui.horizontal(|ui| {
                let mut on = !self
                    .layout
                    .ribbon_hidden
                    .iter()
                    .any(|key| key == action.key());
                if ui
                    .checkbox(&mut on, self.localizer.tr(action.label_key()))
                    .changed()
                {
                    if on {
                        self.layout.ribbon_hidden.retain(|key| key != action.key());
                    } else if !self
                        .layout
                        .ribbon_hidden
                        .iter()
                        .any(|key| key == action.key())
                    {
                        self.layout.ribbon_hidden.push(action.key().to_owned());
                    }
                    self.layout.save();
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if index + 1 < rows.len()
                        && ui
                            .add(egui::Button::new(crate::fonts::arrow_down()))
                            .clicked()
                    {
                        moved = Some((index, 1));
                    }
                    if index > 0
                        && ui
                            .add(egui::Button::new(crate::fonts::arrow_up()))
                            .clicked()
                    {
                        moved = Some((index, -1));
                    }
                });
            });
        }
        // Applied after the loop: the list is borrowed while it is drawn.
        if let Some((index, delta)) = moved {
            let mut order = rows;
            let other = (index as isize + delta) as usize;
            order.swap(index, other);
            self.layout.ribbon_order = order.iter().map(|action| action.key().to_owned()).collect();
            self.layout.save();
        }
        let customised =
            !self.layout.ribbon_hidden.is_empty() || !self.layout.ribbon_order.is_empty();
        if customised && ui.button(self.localizer.tr("prefs-ribbon-reset")).clicked() {
            self.layout.ribbon_order.clear();
            self.layout.ribbon_hidden.clear();
            self.layout.save();
        }
    }

    fn preferences_common(&mut self, ui: &mut egui::Ui) {
        ui.add_space(10.0);
        ui.strong(self.localizer.tr("prefs-common"));
        ui.separator();
        ui.horizontal(|ui| {
            ui.label(self.localizer.tr("prefs-recent-count"));
            ui.add(egui::DragValue::new(&mut self.layout.recent_count).range(3..=20));
        });
        self.prefs_hint(ui, "prefs-recent-count-hint");
        ui.horizontal(|ui| {
            ui.label(self.localizer.tr("prefs-project-folder"));
            ui.add(
                egui::TextEdit::singleline(&mut self.layout.project_folder)
                    .desired_width(250.0)
                    .hint_text(self.localizer.tr("prefs-project-folder-default")),
            );
            if ui
                .button(self.localizer.tr("prefs-project-folder-default"))
                .clicked()
            {
                self.layout.project_folder.clear();
            }
        });
        self.prefs_hint(ui, "prefs-project-folder-hint");
    }

    fn preferences_typography(&mut self, ui: &mut egui::Ui) {
        ui.add_space(10.0);
        ui.strong(self.localizer.tr("prefs-typography"));
        ui.separator();
        ui.horizontal(|ui| {
            ui.label(self.localizer.tr("prefs-ui-scale"));
            if ui
                .button(self.localizer.tr("prefs-ui-scale-down"))
                .clicked()
            {
                self.layout.ui_scale = (self.layout.ui_scale - 0.05).max(0.8);
            }
            ui.label(format!("{:.0}%", self.layout.ui_scale * 100.0));
            if ui.button(self.localizer.tr("prefs-ui-scale-up")).clicked() {
                self.layout.ui_scale = (self.layout.ui_scale + 0.05).min(1.4);
            }
            if ui
                .button(self.localizer.tr("prefs-ui-scale-reset"))
                .clicked()
            {
                self.layout.ui_scale = 1.0;
            }
        });
        ui.horizontal(|ui| {
            for percent in [85, 100, 115, 130] {
                let value = percent as f32 / 100.0;
                let selected = (self.layout.ui_scale - value).abs() < 0.001;
                if ui
                    .selectable_label(selected, format!("{percent}%"))
                    .clicked()
                {
                    self.layout.ui_scale = value;
                }
            }
        });
        self.prefs_hint(ui, "prefs-ui-scale-hint");
    }

    fn preferences_layer_colours(&mut self, ui: &mut egui::Ui) {
        ui.add_space(10.0);
        ui.strong(self.localizer.tr("prefs-layer-colours"));
        ui.separator();
        ui.horizontal(|ui| {
            if ui
                .button(self.localizer.tr("prefs-layer-colours-reset"))
                .on_hover_text(self.localizer.tr("prefs-layer-colours-reset-hint"))
                .clicked()
            {
                self.reset_layer_defaults();
            }
            if ui
                .button(self.localizer.tr("prefs-layer-colours-apply"))
                .on_hover_text(self.localizer.tr("prefs-layer-colours-apply-hint"))
                .clicked()
            {
                self.apply_layer_defaults();
            }
        });
        self.prefs_hint(ui, "prefs-layer-colours-hint");
        // Sixty rows of swatches would bury the sections below, so the sets
        // live behind a disclosure like the bindings do.
        let count = etcharion_model::ColourSlot::ALL.len();
        egui::CollapsingHeader::new(format!(
            "{} ({count})",
            self.localizer.tr("prefs-layer-colours-list")
        ))
        .id_salt("prefs-layer-colours-list")
        .default_open(false)
        .show(ui, |ui| self.layer_colour_rows(ui));
    }

    fn layer_colour_rows(&mut self, ui: &mut egui::Ui) {
        let localizer = &self.localizer;
        let stored_map = &mut self.layout.layer_defaults;
        let mut edited = None;
        for slot in etcharion_model::ColourSlot::ALL {
            let before = stored_map
                .get(slot.name())
                .copied()
                .unwrap_or_else(|| slot.colours());
            let mut flash = colour32(before.flash);
            let mut draw = colour32(before.draw);
            let mut reset = false;
            let mut touched = false;
            ui.horizontal(|ui| {
                ui.add_sized(
                    [150.0, 16.0],
                    egui::Label::new(localizer.tr(colour_slot_key(slot))).truncate(),
                );
                touched |= ui
                    .color_edit_button_srgba(&mut flash)
                    .on_hover_text(localizer.tr("layer-flash-colour"))
                    .changed();
                touched |= ui
                    .color_edit_button_srgba(&mut draw)
                    .on_hover_text(localizer.tr("layer-draw-colour"))
                    .changed();
                if stored_map.contains_key(slot.name())
                    && ui
                        .small_button("↺")
                        .on_hover_text(localizer.tr("prefs-layer-colours-reset-one"))
                        .clicked()
                {
                    reset = true;
                }
            });
            if reset {
                stored_map.remove(slot.name());
                edited = Some((slot, before, slot.colours()));
            } else if touched {
                let after = etcharion_model::LayerColors {
                    flash: rgba(flash),
                    draw: rgba(draw),
                };
                stored_map.insert(slot.name().to_owned(), after);
                edited = Some((slot, before, after));
            }
        }
        if let Some((slot, before, after)) = edited {
            let coalesce = self.colour_coalesce(ui);
            self.recolour_slot(slot, before, after, coalesce);
        }
    }

    /// Repaints the layers that still draw with the old colour.
    ///
    /// A layer the user coloured by hand keeps that colour; only the ones that
    /// still match the previous default follow the new one. Every layer that
    /// follows is one step of the history and one repaint of the cached scene.
    fn recolour_slot(
        &mut self,
        slot: etcharion_model::ColourSlot,
        before: etcharion_model::LayerColors,
        after: etcharion_model::LayerColors,
        coalesce: bool,
    ) {
        let edits = self
            .board
            .layers
            .iter()
            .enumerate()
            .filter(|(_, layer)| {
                etcharion_model::ColourSlot::of(layer.ty) == slot && layer.colors == before
            })
            .map(|(index, _)| (index, after))
            .collect::<Vec<_>>();
        self.apply_layer_colours(&edits, coalesce);
    }

    /// Forgets every stored set and paints the board back with the built-ins.
    ///
    /// As with a single row, a layer coloured by hand keeps its colour: only
    /// the layers still showing the abandoned set follow it back.
    fn reset_layer_defaults(&mut self) {
        let stored = std::mem::take(&mut self.layout.layer_defaults);
        let mut edits = Vec::new();
        for (index, layer) in self.board.layers.iter().enumerate() {
            let slot = etcharion_model::ColourSlot::of(layer.ty);
            let Some(custom) = stored.get(slot.name()) else {
                continue;
            };
            if layer.colors == *custom {
                edits.push((index, slot.colours()));
            }
        }
        self.apply_layer_colours(&edits, false);
    }

    /// Forces every stored set onto the layers of that set.
    fn apply_layer_defaults(&mut self) {
        let mut edits = Vec::new();
        for (index, layer) in self.board.layers.iter().enumerate() {
            let slot = etcharion_model::ColourSlot::of(layer.ty);
            if let Some(colours) = self.layout.layer_defaults.get(slot.name()).copied()
                && layer.colors != colours
            {
                edits.push((index, colours));
            }
        }
        self.apply_layer_colours(&edits, false);
    }

    fn preferences_shortcuts(&mut self, ui: &mut egui::Ui) {
        ui.add_space(10.0);
        ui.strong(self.localizer.tr("prefs-shortcuts"));
        ui.separator();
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
            ui.horizontal(|ui| {
                let changed = text != default;
                let name = egui::RichText::new(localizer.tr(binding.help)).size(10.5);
                let name = if changed {
                    name.color(theme.accent())
                } else {
                    name
                };
                ui.add_sized([150.0, 16.0], egui::Label::new(name).truncate());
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

    fn preferences_view(&mut self, ui: &mut egui::Ui) {
        ui.add_space(10.0);
        ui.strong(self.localizer.tr("prefs-view"));
        ui.separator();
        ui.checkbox(&mut self.layout.show_hud, self.localizer.tr("camera-hud"));
        ui.checkbox(
            &mut self.layout.show_labels,
            self.localizer.tr("action-labels"),
        );
        ui.horizontal(|ui| {
            ui.label(self.localizer.tr("zoom-anchor"));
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
        ui.horizontal(|ui| {
            ui.label(self.localizer.tr("prefs-selection-width"));
            ui.add(
                egui::Slider::new(&mut self.layout.selection_px, 0.5..=4.0)
                    .step_by(0.25)
                    .suffix(" px"),
            )
            .on_hover_text(self.localizer.tr("prefs-selection-width-hint"));
        });
    }

    fn preferences_input(&mut self, ui: &mut egui::Ui) {
        ui.add_space(10.0);
        ui.strong(self.localizer.tr("prefs-input"));
        ui.separator();
        ui.horizontal(|ui| {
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
    }

    fn preferences_performance(&mut self, ui: &mut egui::Ui) {
        ui.add_space(10.0);
        ui.strong(self.localizer.tr("prefs-performance"));
        ui.separator();
        ui.checkbox(&mut self.layout.vsync, self.localizer.tr("view-vsync"))
            .on_hover_text(self.localizer.tr("view-vsync-hint"));
        self.prefs_hint(ui, "view-vsync-hint");
        ui.horizontal(|ui| {
            ui.label(self.localizer.tr("prefs-panel-cache"));
            ui.add(
                egui::DragValue::new(&mut self.layout.panel_scene_limit)
                    .range(10_000..=5_000_000)
                    .speed(10_000),
            );
        });
        self.prefs_hint(ui, "prefs-panel-cache-hint");
    }

    /// The icon pack: where the drawings live and which ones are the user's.
    fn preferences_icons(&mut self, ui: &mut egui::Ui) {
        ui.strong(self.localizer.tr("prefs-icons"));
        ui.separator();
        self.prefs_hint(ui, "prefs-icons-hint");
        let folder = self.icons.folder().map(Path::to_path_buf);
        ui.horizontal(|ui| {
            match folder.as_deref() {
                Some(path) => {
                    ui.add(
                        egui::Label::new(
                            egui::RichText::new(path.display().to_string())
                                .size(9.0)
                                .color(self.theme.text_tertiary()),
                        )
                        .truncate(),
                    );
                }
                None => {
                    ui.label(self.localizer.tr("prefs-icons-no-folder"));
                }
            }
            if ui
                .add_enabled(
                    folder.is_some(),
                    egui::Button::new(self.localizer.tr("prefs-icons-open")),
                )
                .clicked()
                && let Some(path) = folder.as_deref()
            {
                let _ = std::fs::create_dir_all(path);
                self.preferences.icons_error = open_in_file_manager(path).err();
            }
            if ui.button(self.localizer.tr("prefs-icons-reload")).clicked() {
                self.icons.reload(ui.ctx());
            }
        });
        if let Some(error) = self.preferences.icons_error.clone() {
            ui.label(
                egui::RichText::new(error)
                    .size(9.0)
                    .color(self.theme.danger()),
            );
        }
        ui.add_space(4.0);
        ui.label(
            egui::RichText::new(self.localizer.tr_args(
                "prefs-icons-replaced",
                &[
                    ("count", self.icons.custom_count().to_string()),
                    ("total", icons::Icon::ALL.len().to_string()),
                ],
            ))
            .size(10.0),
        );
        ui.add_space(2.0);
        egui::Grid::new("icons-grid")
            .num_columns(3)
            .spacing([8.0, 4.0])
            .show(ui, |ui| {
                for icon in icons::Icon::ALL.iter().copied() {
                    let custom = self.icons.source(icon) == icons::Source::Custom;
                    let broken = self.icons.broken(icon);
                    ui.add(
                        self.icons
                            .image(icon)
                            .fit_to_exact_size(egui::vec2(18.0, 18.0))
                            .tint(if custom {
                                self.theme.accent_strong()
                            } else if broken.is_some() {
                                self.theme.text_tertiary()
                            } else {
                                self.theme.text_secondary()
                            }),
                    );
                    ui.vertical(|ui| {
                        ui.label(egui::RichText::new(icon.name()).size(10.0));
                        if let Some(reason) = broken {
                            self.prefs_hint(ui, reason);
                        }
                    });
                    self.icon_action(ui, icon, custom || broken.is_some());
                    ui.end_row();
                }
            });
    }

    /// The button beside an icon: edit a copy, or take the user's file away in
    /// two steps.
    fn icon_action(&mut self, ui: &mut egui::Ui, icon: icons::Icon, owned: bool) {
        if !owned {
            if ui.button(self.localizer.tr("prefs-icons-edit")).clicked() {
                match self.icons.save_copy(icon) {
                    Ok(_) => {
                        self.preferences.icons_error = None;
                        self.icons.reload(ui.ctx());
                    }
                    Err(error) => self.preferences.icons_error = Some(error.to_string()),
                }
            }
            return;
        }
        if self.preferences.icons_reset != Some(icon) {
            if ui.button(self.localizer.tr("prefs-icons-reset")).clicked() {
                self.preferences.icons_reset = Some(icon);
            }
            return;
        }
        // A file the user owns goes away only on the second click: it is their
        // drawing, and this program has no other copy.
        ui.horizontal(|ui| {
            if ui.button(self.localizer.tr("prefs-icons-really")).clicked() {
                match self.icons.reset(icon, ui.ctx()) {
                    Ok(_) => self.preferences.icons_error = None,
                    Err(error) => self.preferences.icons_error = Some(error.to_string()),
                }
                self.preferences.icons_reset = None;
            }
            if ui.button(self.localizer.tr("cancel")).clicked() {
                self.preferences.icons_reset = None;
            }
        });
    }

    fn preferences_footer(&mut self, ui: &mut egui::Ui) {
        ui.add_space(12.0);
        ui.separator();
        if ui
            .button(self.localizer.tr("action-reset-layout"))
            .clicked()
        {
            let theme = self.theme;
            self.layout = Layout::default();
            self.theme = theme;
        }
    }

    fn prefs_hint(&self, ui: &mut egui::Ui, key: &str) {
        ui.label(
            egui::RichText::new(self.localizer.tr(key))
                .size(9.0)
                .color(self.theme.text_tertiary()),
        );
    }
}
