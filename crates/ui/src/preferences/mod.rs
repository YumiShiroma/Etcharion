//! The Preferences window: six topics, one page at a time.
//!
//! The window is laid out like Help: a topic list on the left and the chosen
//! page on the right, through `windows::topic_window`, so the two windows share
//! the list width, the selected-row treatment and the pane padding.
//!
//! A topic is a theme a person would look for, not a module name. Every setting
//! belongs to exactly one page: [`PrefTopic::keys`] is both the search index
//! and the ownership record, and a test holds it against the keys the old
//! one-column window drew, so a rework cannot quietly drop one.
//!
//! Everything here writes straight into `Layout` or the shell fields; the
//! layout is saved at the end of the frame when it differs from the last saved
//! copy, so a preference needs no Apply button.

mod appearance;
mod editing;
mod files;
mod interface;
mod performance;
mod tools;

#[cfg(test)]
#[path = "tests.rs"]
mod tests;

use super::*;
use crate::windows::topic_window::{
    topic_button, topic_group_label, topic_list_column, topic_pane,
};

/// The topic page a setting belongs to, in the order of the list.
///
/// The order is a contract: `layout.preferences_topic` stores an index, so a
/// topic may be added at the end but never reordered.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum PrefTopic {
    /// Language, theme, scale, layer colours and icon pack.
    #[default]
    Appearance,
    /// Toolbar placement and density, the HUD and the stage labels.
    Interface,
    /// Pointer profile, zoom anchor, selection frame and shortcuts.
    Editing,
    /// The CAM ribbon's contents and order.
    Tools,
    /// Recent paths and the default project folder.
    Files,
    /// V-Sync and the panel cache.
    Performance,
}

impl PrefTopic {
    /// Every topic, in the order of the list.
    pub(crate) const ALL: [Self; 6] = [
        Self::Appearance,
        Self::Interface,
        Self::Editing,
        Self::Tools,
        Self::Files,
        Self::Performance,
    ];

    /// The locale key naming the topic in the list.
    pub(crate) fn title_key(self) -> &'static str {
        match self {
            Self::Appearance => "prefs-appearance",
            Self::Interface => "prefs-topic-interface",
            Self::Editing => "prefs-topic-editing",
            Self::Tools => "prefs-topic-tools",
            Self::Files => "prefs-topic-files",
            Self::Performance => "prefs-performance",
        }
    }

    /// Every label this page holds, in reading order.
    ///
    /// The list is the search's index and the ownership record: a key appears
    /// in one topic only, so "where is this setting" has one answer.
    pub(crate) fn keys(self) -> &'static [&'static str] {
        match self {
            Self::Appearance => &[
                "prefs-appearance",
                "prefs-language",
                "prefs-theme",
                "theme-dark",
                "theme-midnight",
                "theme-light",
                "prefs-typography",
                "prefs-ui-scale",
                "prefs-ui-scale-down",
                "prefs-ui-scale-up",
                "prefs-ui-scale-reset",
                "prefs-ui-scale-hint",
                "prefs-layer-colours",
                "prefs-layer-colours-hint",
                "prefs-layer-colours-list",
                "prefs-layer-colours-reset",
                "prefs-layer-colours-reset-hint",
                "prefs-layer-colours-reset-one",
                "prefs-layer-colours-apply",
                "prefs-layer-colours-apply-hint",
                "layer-flash-colour",
                "layer-draw-colour",
                "colour-slot-top-copper",
                "colour-slot-bottom-copper",
                "colour-slot-inner-copper",
                "colour-slot-solder-mask",
                "colour-slot-silkscreen",
                "colour-slot-paste",
                "colour-slot-drill",
                "colour-slot-outline",
                "colour-slot-mechanical",
                "colour-slot-other",
                "prefs-icons",
                "prefs-icons-hint",
                "prefs-icons-no-folder",
                "prefs-icons-none",
                "prefs-icons-active",
                "prefs-icons-import",
                "prefs-icons-remove",
                "prefs-icons-path-hint",
                "prefs-icons-replaced",
            ],
            Self::Interface => &[
                "prefs-view",
                "camera-hud",
                "action-labels",
                "prefs-toolbar",
                "toolbar-full",
                "toolbar-left",
                "toolbar-centred",
                "prefs-density",
                "density-labels",
                "density-icons",
                "density-compact",
            ],
            Self::Editing => &[
                "prefs-input",
                "input-mouse",
                "input-touchpad",
                "zoom-anchor",
                "zoom-anchor-cursor",
                "zoom-anchor-centre",
                "zoom-anchor-origin",
                "prefs-selection-width",
                "prefs-selection-width-hint",
                "prefs-shortcuts",
                "prefs-shortcuts-conflict",
                "prefs-shortcuts-reset",
                "help-shortcuts",
                "prefs-shortcuts-hint",
                "prefs-shortcuts-list",
                "prefs-shortcuts-press",
                "prefs-shortcuts-invalid",
                "prefs-shortcuts-default",
                "prefs-shortcuts-reset-one",
            ],
            Self::Tools => &["prefs-ribbon", "prefs-ribbon-hint", "prefs-ribbon-reset"],
            Self::Files => &[
                "prefs-common",
                "prefs-recent-count",
                "prefs-recent-count-hint",
                "prefs-project-folder",
                "prefs-project-folder-default",
                "prefs-project-folder-hint",
            ],
            Self::Performance => &[
                "prefs-performance",
                "view-vsync",
                "view-vsync-hint",
                "prefs-panel-cache",
                "prefs-panel-cache-hint",
            ],
        }
    }
}

/// The topics whose name or labels contain `query`, in list order.
///
/// An empty query keeps every topic. A free function so the filter is testable
/// without a window or a GPU.
pub(crate) fn matching_topics(localizer: &Localizer, query: &str) -> Vec<PrefTopic> {
    let query = query.trim().to_lowercase();
    if query.is_empty() {
        return PrefTopic::ALL.to_vec();
    }
    PrefTopic::ALL
        .into_iter()
        .filter(|topic| {
            localizer
                .tr(topic.title_key())
                .to_lowercase()
                .contains(&query)
                || topic
                    .keys()
                    .iter()
                    .any(|key| localizer.tr(key).to_lowercase().contains(&query))
        })
        .collect()
}

/// Height of one label-and-control row, the same as the rest of the app.
pub(super) const ROW_H: f32 = 24.0;
/// Width of the fixed label column.
pub(super) const LABEL_W: f32 = 148.0;
/// Default outer size of the window, before it is moved or resized.
pub(crate) const PREFERENCES_SIZE: [f32; 2] = [620.0, 520.0];
/// Smallest outer size the window may be dragged to.
pub(crate) const PREFERENCES_MIN: [f32; 2] = [520.0, 360.0];
/// Largest outer size a remembered rectangle may restore.
pub(crate) const PREFERENCES_MAX: [f32; 2] = [900.0, 720.0];
/// Height the window spends outside the two scrolling columns.
///
/// The title bar, frame, search row and footer are fixed parts of the window;
/// reserving a little more than they need means the content never asks the
/// window to grow, so a topic switch or a search cannot resize it.
const PANE_RESERVE: f32 = 140.0;

/// The rectangle the Preferences window opens in.
///
/// A remembered rectangle is kept when both sides are already inside
/// [`PREFERENCES_MIN`]..[`PREFERENCES_MAX`] and the screen. If either side has
/// to be clamped — an old save from the content-sized window, for instance —
/// the size is clamped and the window is centred, because the saved top-left
/// belonged to a frame of a different size. With nothing remembered the
/// default size is centred. Nothing about the selected topic or the search is
/// an input here.
pub(crate) fn preferences_window_rect(
    remembered: Option<[f32; 4]>,
    screen: egui::Rect,
) -> egui::Rect {
    let (width, height) = remembered.map_or((PREFERENCES_SIZE[0], PREFERENCES_SIZE[1]), |rect| {
        (rect[2], rect[3])
    });
    let size = egui::vec2(
        clamp_side(
            width,
            PREFERENCES_MIN[0],
            PREFERENCES_MAX[0],
            screen.width(),
        ),
        clamp_side(
            height,
            PREFERENCES_MIN[1],
            PREFERENCES_MAX[1],
            screen.height(),
        ),
    );
    let centred = egui::Rect::from_center_size(screen.center(), size);
    match remembered {
        Some([x, y, saved_w, saved_h]) if saved_w == size.x && saved_h == size.y => {
            egui::Rect::from_min_size(egui::pos2(x, y), size)
        }
        _ => centred,
    }
}

/// One side of the remembered size, kept between the minimum, the maximum and
/// the screen. A screen smaller than the minimum still wins.
fn clamp_side(value: f32, min: f32, max: f32, screen: f32) -> f32 {
    value.max(min).min(max).min(screen)
}

/// The fixed viewport both columns scroll in.
pub(crate) fn preferences_pane_height(size: egui::Vec2) -> f32 {
    (size.y - PANE_RESERVE).max(120.0)
}

/// The state the size is read from: only the saved window rectangle.
pub(crate) fn size_input(layout: &Layout) -> Option<[f32; 4]> {
    layout.windows.get("preferences").copied()
}

/// The Preferences window: whether it is open, and which binding is recording.
#[derive(Debug, Default)]
pub(crate) struct PreferencesUi {
    /// The path typed into the icon pack Import row.
    pub(crate) icons_import: String,
    /// Why the last icons action failed, in words.
    pub(crate) icons_error: Option<String>,
    /// Whether the window is drawn.
    pub(crate) open: bool,
    /// Index into `shortcuts::BINDINGS` waiting for a key press.
    pub(crate) capture: Option<usize>,
    /// What the topic list and the row highlights are filtered by.
    pub(crate) query: String,
}

impl Shell {
    /// Draws the window while `show_preferences` is set.
    pub(crate) fn preferences_window(&mut self, ctx: &egui::Context) {
        if !self.preferences.open {
            self.preferences.capture = None;
            return;
        }
        let mut open = self.preferences.open;
        let rect = preferences_window_rect(size_input(&self.layout), ctx.content_rect());
        let pane_h = preferences_pane_height(rect.size());
        let shown = window_above_chrome(self.localizer.tr("prefs-title"))
            .id(egui::Id::new(("floating-window", "preferences")))
            .resizable(true)
            .default_rect(rect)
            .min_size(PREFERENCES_MIN)
            .open(&mut open)
            .show(ctx, |ui| self.preferences_contents(ui, pane_h));
        if let Some(rect) = window_rect(&shown)
            && self.layout.windows.get("preferences") != Some(&rect)
        {
            self.layout.windows.insert("preferences".to_owned(), rect);
        }
        self.preferences.open = open;
    }

    /// The search row, Help's two columns and the footer.
    fn preferences_contents(&mut self, ui: &mut egui::Ui, pane_h: f32) {
        ui.horizontal(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut self.preferences.query)
                    .hint_text(self.localizer.tr("prefs-search"))
                    .desired_width(220.0),
            );
        });
        ui.add_space(6.0);
        let matches = matching_topics(&self.localizer, &self.preferences.query);
        if matches.is_empty() {
            ui.weak(self.localizer.tr("prefs-no-match"));
            self.preferences_footer(ui);
            return;
        }
        // The page on screen has to be one of the matches; a filtered page
        // shows the first match but does not overwrite the chosen one.
        let chosen = self.chosen_topic();
        let shown = if matches.contains(&chosen) {
            chosen
        } else {
            matches[0]
        };
        ui.horizontal_top(|ui| {
            topic_list_column(ui, "preferences-topics", Some(pane_h), |ui| {
                self.preferences_topics(ui, &matches, shown);
            });
            ui.separator();
            topic_pane(ui, "preferences-body", Some(pane_h), |ui| {
                self.preferences_body(ui, shown);
            });
        });
        self.preferences_footer(ui);
    }

    /// The chosen page, from the index the layout keeps.
    fn chosen_topic(&self) -> PrefTopic {
        let index = self.layout.preferences_topic.min(PrefTopic::ALL.len() - 1);
        PrefTopic::ALL[index]
    }

    /// Help's topic buttons, one per matching page.
    fn preferences_topics(&mut self, ui: &mut egui::Ui, matches: &[PrefTopic], shown: PrefTopic) {
        for topic in matches {
            let chosen = *topic == shown;
            let label = self.localizer.tr(topic.title_key());
            if topic_button(ui, chosen, &label) {
                let index = PrefTopic::ALL
                    .iter()
                    .position(|candidate| candidate == topic)
                    .unwrap_or(0);
                self.layout.preferences_topic = index;
                self.preferences.capture = None;
            }
        }
    }

    /// Draws the chosen page under its title.
    fn preferences_body(&mut self, ui: &mut egui::Ui, topic: PrefTopic) {
        ui.heading(self.localizer.tr(topic.title_key()));
        ui.add_space(6.0);
        match topic {
            PrefTopic::Appearance => self.preferences_appearance(ui),
            PrefTopic::Interface => self.preferences_interface(ui),
            PrefTopic::Editing => self.preferences_editing(ui),
            PrefTopic::Tools => self.preferences_ribbon(ui),
            PrefTopic::Files => self.preferences_common(ui),
            PrefTopic::Performance => self.preferences_performance(ui),
        }
        ui.add_space(4.0);
    }

    fn preferences_footer(&mut self, ui: &mut egui::Ui) {
        ui.add_space(8.0);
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
        let text = self.localizer.tr(key);
        let colour = self
            .pref_marker(&text)
            .unwrap_or_else(|| self.theme.text_tertiary());
        hint(ui, &text, colour);
    }

    /// The accent colour when `text` matches the search, otherwise nothing.
    fn pref_marker(&self, text: &str) -> Option<egui::Color32> {
        let query = self.preferences.query.trim().to_lowercase();
        if query.is_empty() || !text.to_lowercase().contains(&query) {
            return None;
        }
        Some(self.theme.accent())
    }

    /// A localised label and whether it matches the search.
    fn pref_label(&self, key: &str) -> (String, Option<egui::Color32>) {
        let text = self.localizer.tr(key);
        let marker = self.pref_marker(&text);
        (text, marker)
    }
}

/// One setting row: a fixed label column and a control column, 24 points high.
pub(super) fn row(
    ui: &mut egui::Ui,
    label: &str,
    marker: Option<egui::Color32>,
    add: impl FnOnce(&mut egui::Ui),
) {
    row_widget(ui, egui::RichText::new(label).size(11.0), marker, add);
}

/// A row whose label carries its own styling, such as a changed binding.
pub(super) fn row_widget(
    ui: &mut egui::Ui,
    mut label: egui::RichText,
    marker: Option<egui::Color32>,
    add: impl FnOnce(&mut egui::Ui),
) {
    if let Some(colour) = marker {
        label = label.color(colour).strong();
    }
    let width = ui.available_width();
    ui.allocate_ui_with_layout(
        egui::vec2(width, ROW_H),
        egui::Layout::left_to_right(egui::Align::Center),
        |ui| {
            ui.add_sized(
                [LABEL_W, ROW_H],
                egui::Label::new(label).truncate().selectable(false),
            );
            add(ui);
        },
    );
}

/// A switch whose name sits in the label column.
pub(super) fn check_row(
    ui: &mut egui::Ui,
    label: &str,
    marker: Option<egui::Color32>,
    value: &mut bool,
) -> egui::Response {
    let mut text = egui::RichText::new(label).size(11.0);
    if let Some(colour) = marker {
        text = text.color(colour).strong();
    }
    let width = ui.available_width();
    ui.allocate_ui_with_layout(
        egui::vec2(width, ROW_H),
        egui::Layout::left_to_right(egui::Align::Center),
        |ui| {
            ui.add_sized(
                [LABEL_W, ROW_H],
                egui::Label::new(text).truncate().selectable(false),
            );
            ui.add(egui::Checkbox::without_text(value))
        },
    )
    .inner
}

/// A muted line under a row, aligned with the control column.
pub(super) fn hint(ui: &mut egui::Ui, text: &str, colour: egui::Color32) {
    ui.horizontal(|ui| {
        ui.add_space(LABEL_W);
        ui.label(egui::RichText::new(text).size(9.0).color(colour));
    });
}

/// A small sub-heading inside a page, in Help's muted group style.
pub(super) fn subheading(ui: &mut egui::Ui, title: &str) {
    ui.add_space(10.0);
    topic_group_label(ui, title);
    ui.add_space(2.0);
}
