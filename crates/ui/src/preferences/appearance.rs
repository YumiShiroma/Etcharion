//! Appearance: language, theme, scale, layer colours and the icon pack.
//!
//! These are the settings that change how the interface looks rather than what
//! the board does. The icon pack is here as a whole: it is artwork, imported
//! and removed as one archive, with no per-icon edit.

use std::path::PathBuf;

use super::{row, subheading};
use crate::panels::layers::{colour32, rgba};
use crate::*;

/// The locale key naming a layer colour theme.
fn layer_theme_key(theme: etcharion_model::LayerTheme) -> &'static str {
    match theme {
        etcharion_model::LayerTheme::Default => "layer-theme-default",
        etcharion_model::LayerTheme::Nord => "layer-theme-nord",
        etcharion_model::LayerTheme::Solarized => "layer-theme-solarized",
        etcharion_model::LayerTheme::Gruvbox => "layer-theme-gruvbox",
        etcharion_model::LayerTheme::Catppuccin => "layer-theme-catppuccin",
        etcharion_model::LayerTheme::OneDark => "layer-theme-onedark",
        etcharion_model::LayerTheme::Dracula => "layer-theme-dracula",
        etcharion_model::LayerTheme::Classic => "layer-theme-classic",
        etcharion_model::LayerTheme::Terracotta => "layer-theme-terracotta",
        etcharion_model::LayerTheme::Forest => "layer-theme-forest",
        etcharion_model::LayerTheme::Neon => "layer-theme-neon",
        etcharion_model::LayerTheme::KanagawaWave => "layer-theme-kanagawa-wave",
        etcharion_model::LayerTheme::KanagawaDragon => "layer-theme-kanagawa-dragon",
        etcharion_model::LayerTheme::KanagawaLotus => "layer-theme-kanagawa-lotus",
    }
}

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

/// The layer colour theme dropdown.
///
/// The Preferences window is on the foreground order, the same order a
/// `ComboBox` popup uses, so that popup opened under the window and could not
/// be seen or clicked. A menu in the tooltip order stays above every window.
pub(crate) fn theme_menu(
    ui: &mut egui::Ui,
    theme: Theme,
    current: etcharion_model::LayerTheme,
    label: impl Fn(etcharion_model::LayerTheme) -> String,
) -> Option<etcharion_model::LayerTheme> {
    let selected = label(current);
    let button = crate::widgets::bordered_button(
        ui,
        egui::Button::new(egui::RichText::new(format!("{selected}  ▾")).size(11.5))
            .min_size(egui::vec2(170.0, 22.0)),
        egui::Stroke::new(1.0, theme.panel_stroke()),
        4,
    );
    let mut chosen = None;
    egui::Popup::menu(&button)
        .kind(egui::PopupKind::Tooltip)
        .width(button.rect.width().max(170.0))
        .show(|ui| {
            egui::ScrollArea::vertical()
                .max_height(320.0)
                .show(ui, |ui| {
                    for candidate in etcharion_model::LayerTheme::ALL {
                        if ui
                            .selectable_label(candidate == current, label(candidate))
                            .clicked()
                        {
                            chosen = Some(candidate);
                        }
                    }
                });
        });
    chosen
}

impl Shell {
    /// Language, theme, interface scale, layer colours and the icon pack.
    pub(super) fn preferences_appearance(&mut self, ui: &mut egui::Ui) {
        self.appearance_look(ui);
        self.appearance_scale(ui);
        self.appearance_layer_colours(ui);
        self.preferences_icons(ui);
    }

    fn appearance_look(&mut self, ui: &mut egui::Ui) {
        let (language, marker) = self.pref_label("prefs-language");
        row(ui, &language, marker, |ui| {
            for (code, label) in [("en", "English"), ("ru", "Русский")] {
                let chosen = self.layout.language == code;
                if ui.selectable_label(chosen, label).clicked() && !chosen {
                    self.set_language(code);
                }
            }
        });
        let (theme, marker) = self.pref_label("prefs-theme");
        row(ui, &theme, marker, |ui| {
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
    }

    /// The interface scale: steps, a fine adjustment and four presets.
    fn appearance_scale(&mut self, ui: &mut egui::Ui) {
        let (title, _) = self.pref_label("prefs-typography");
        subheading(ui, &title, self.theme.text_tertiary());
        let (scale, marker) = self.pref_label("prefs-ui-scale");
        row(ui, &scale, marker, |ui| {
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
        row(ui, "", None, |ui| {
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

    /// The layer colour sets: reset, apply, and one disclosure of swatches.
    fn appearance_layer_colours(&mut self, ui: &mut egui::Ui) {
        let (title, _) = self.pref_label("prefs-layer-colours");
        subheading(ui, &title, self.theme.text_tertiary());
        let current = self.layout.layer_theme();
        let (theme_label, marker) = self.pref_label("prefs-layer-theme");
        let mut chosen = None;
        row(ui, &theme_label, marker, |ui| {
            chosen = theme_menu(ui, self.theme, current, |theme| {
                self.localizer.tr(layer_theme_key(theme))
            });
        });
        if let Some(theme) = chosen {
            self.set_layer_theme(theme);
        }
        self.prefs_hint(ui, "prefs-layer-theme-hint");
        row(ui, "", None, |ui| {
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
        // Sixty rows of swatches would bury the rest of the page, so the sets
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
        let theme = self.theme;
        let layer_theme = self.layout.layer_theme();
        let query = self.preferences.query.trim().to_lowercase();
        let stored_map = &mut self.layout.layer_defaults;
        let mut edited = None;
        for slot in etcharion_model::ColourSlot::ALL {
            let base = layer_theme.colours(slot);
            let before = stored_map.get(slot.name()).copied().unwrap_or(base);
            let mut flash = colour32(before.flash);
            let mut draw = colour32(before.draw);
            let mut reset = false;
            let mut touched = false;
            let label = localizer.tr(colour_slot_key(slot));
            let marker = (!query.is_empty() && label.to_lowercase().contains(&query))
                .then(|| theme.accent());
            row(ui, &label, marker, |ui| {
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
                edited = Some((slot, before, base));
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

    /// Switches the layer colour theme and recolours layers that still use
    /// the previous default or override; hand-coloured layers are kept.
    fn set_layer_theme(&mut self, theme: etcharion_model::LayerTheme) {
        let previous = self.layout.layer_theme();
        if previous == theme {
            return;
        }
        let old_overrides = std::mem::take(&mut self.layout.layer_defaults);
        self.layout.layer_theme = theme.id().to_owned();
        let mut edits = Vec::new();
        for (index, layer) in self.board.layers.iter().enumerate() {
            let slot = etcharion_model::ColourSlot::of(layer.ty);
            let old_default = slot.colours();
            let old = old_overrides
                .get(slot.name())
                .copied()
                .unwrap_or_else(|| previous.colours(slot));
            let still_default =
                previous != etcharion_model::LayerTheme::Default && layer.colors == old_default;
            if layer.colors == old || still_default {
                let colours = theme.colours(slot);
                if layer.colors != colours {
                    edits.push((index, colours));
                }
            }
        }
        self.apply_layer_colours(&edits, false);
    }

    /// Forgets every stored override and paints those layers back with the
    /// selected theme's colours.
    fn reset_layer_defaults(&mut self) {
        let theme = self.layout.layer_theme();
        let stored = std::mem::take(&mut self.layout.layer_defaults);
        let mut edits = Vec::new();
        for (index, layer) in self.board.layers.iter().enumerate() {
            let slot = etcharion_model::ColourSlot::of(layer.ty);
            let Some(custom) = stored.get(slot.name()) else {
                continue;
            };
            if layer.colors == *custom {
                edits.push((index, theme.colours(slot)));
            }
        }
        self.apply_layer_colours(&edits, false);
    }

    /// Forces the selected theme and its overrides onto every layer of a set.
    fn apply_layer_defaults(&mut self) {
        let mut edits = Vec::new();
        for (index, layer) in self.board.layers.iter().enumerate() {
            let slot = etcharion_model::ColourSlot::of(layer.ty);
            let colours = self.layout.slot_colours(slot);
            if layer.colors != colours {
                edits.push((index, colours));
            }
        }
        self.apply_layer_colours(&edits, false);
    }

    /// The icon pack: the archive in force, Import and Remove.
    ///
    /// The pack is replaced as a whole, so this page has no per-icon edit: the
    /// grid below only shows what the pack carries and why a key was refused.
    fn preferences_icons(&mut self, ui: &mut egui::Ui) {
        let (title, _) = self.pref_label("prefs-icons");
        subheading(ui, &title, self.theme.text_tertiary());
        self.prefs_hint(ui, "prefs-icons-hint");
        let archive = self.icons.archive().map(std::path::Path::to_path_buf);
        let Some(archive) = archive else {
            ui.label(self.localizer.tr("prefs-icons-no-folder"));
            return;
        };
        row(ui, "", None, |ui| {
            match self.icons.info() {
                Some(info) => {
                    ui.label(self.localizer.tr_args(
                        "prefs-icons-active",
                        &[
                            ("name", info.name.clone()),
                            ("version", info.version.to_string()),
                        ],
                    ));
                }
                None => {
                    ui.label(self.localizer.tr("prefs-icons-none"));
                }
            }
            if archive.exists() && ui.button(self.localizer.tr("prefs-icons-remove")).clicked() {
                match self.icons.remove() {
                    Ok(_) => self.preferences.icons_error = None,
                    Err(error) => self.preferences.icons_error = Some(error),
                }
            }
        });
        let (path, marker) = self.pref_label("prefs-icons-path-hint");
        row(ui, &path, marker, |ui| {
            ui.add(
                egui::TextEdit::singleline(&mut self.preferences.icons_import)
                    .hint_text(self.localizer.tr("prefs-icons-path-hint"))
                    .desired_width(240.0),
            );
            if ui.button(self.localizer.tr("prefs-icons-import")).clicked() {
                let source = PathBuf::from(self.preferences.icons_import.trim());
                match self.icons.import(&source) {
                    Ok(()) => {
                        self.preferences.icons_error = None;
                        self.preferences.icons_import.clear();
                    }
                    Err(error) => self.preferences.icons_error = Some(error),
                }
            }
        });
        let error = self
            .preferences
            .icons_error
            .clone()
            .or_else(|| self.icons.error().map(str::to_owned));
        if let Some(error) = error {
            ui.label(
                egui::RichText::new(error)
                    .size(10.5)
                    .color(self.theme.danger()),
            );
        }
        ui.add_space(4.0);
        self.icon_grid(ui);
    }
}
