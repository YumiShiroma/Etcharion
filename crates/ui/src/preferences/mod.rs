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
mod ribbon_editor;
mod tools;

#[cfg(test)]
#[path = "tests.rs"]
mod tests;

use super::*;
use crate::windows::topic_window::{
    RectForce, TOPIC_WINDOW_MIN, TopicRow, topic_content_height, topic_list_column,
    topic_page_heading, topic_pane, topic_pane_height, topic_rows, topic_search, topic_subheading,
    topic_window_rect,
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

    /// The locale key of the caption this topic sits under.
    pub(crate) fn group_key(self) -> &'static str {
        match self {
            Self::Appearance => "prefs-group-look",
            Self::Interface | Self::Editing => "prefs-group-behaviour",
            Self::Tools | Self::Files | Self::Performance => "prefs-group-system",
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

/// The state the size is read from: only the saved window rectangle.
pub(crate) fn size_input(layout: &Layout) -> Option<[f32; 4]> {
    layout.windows.get("preferences").copied()
}

/// The rectangle Preferences opens in.
///
/// The shared topic-window rule already clamps to [`TOPIC_WINDOW_MIN`],
/// [`TOPIC_WINDOW_MAX`] and the screen and snaps a near-default size to the
/// default; this named entry point is what the forced first frame uses so a
/// rect restored by egui's own memory cannot come back.
pub(crate) fn preferences_open_rect(
    remembered: Option<[f32; 4]>,
    screen: egui::Rect,
) -> egui::Rect {
    topic_window_rect(remembered, screen)
}

/// The rectangle Layout keeps for a topic window.
///
/// This is the target the window was meant to have, not the rect egui reported:
/// the reported one carries frame and title chrome, so writing it back made the
/// saved size drift away from the clamped target.
pub(crate) fn saved_rect(target: egui::Rect) -> [f32; 4] {
    [target.min.x, target.min.y, target.width(), target.height()]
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
    /// Ribbon mode the editor is showing.
    pub(crate) ribbon_mode: Mode,
    /// What the ribbon catalogue is filtered by.
    pub(crate) ribbon_query: String,
    /// The ribbon row being dragged, if any.
    pub(crate) ribbon_drag: Option<ribbon::RibbonAction>,
    /// Where a dragged ribbon row would land.
    pub(crate) ribbon_drop: Option<usize>,
    /// Whether the open topic card is folded away.
    pub(crate) cards_closed: bool,
    /// Forces the computed rect on the frame the window opens.
    pub(crate) rect_force: RectForce,
}

impl Shell {
    /// Draws the window while `show_preferences` is set.
    pub(crate) fn preferences_window(&mut self, ctx: &egui::Context) {
        if !self.preferences.open {
            self.preferences.capture = None;
            self.preferences.rect_force.step(false);
            return;
        }
        let mut open = self.preferences.open;
        let forcing = self.preferences.rect_force.step(open);
        if forcing {
            self.preferences.ribbon_mode = self.mode;
            self.preferences.cards_closed = false;
        }
        let target = preferences_open_rect(size_input(&self.layout), ctx.content_rect());
        let pane_h = topic_pane_height(target.size());
        let content_h = topic_content_height(target.size());
        let mut window = window_above_chrome(self.localizer.tr("prefs-title"))
            .id(egui::Id::new(("floating-window", "preferences")))
            .resizable(true)
            .default_rect(target)
            .min_size(TOPIC_WINDOW_MIN)
            .open(&mut open);
        if forcing {
            window = window.fixed_pos(target.min).fixed_size(target.size());
        }
        let shown = window.show(ctx, |ui| {
            self.preferences_contents(ui, pane_h, content_h);
        });
        let mut keep = saved_rect(target);
        if let Some([x, y, width, height]) = window_rect(&shown) {
            let area = egui::Rect::from_min_size(egui::pos2(x, y), egui::vec2(width, height));
            self.preferences.rect_force.observe(area, target, forcing);
            // Once the target has settled, a larger or smaller reported rect is
            // the user dragging the window; canonicalise that as the new target
            // so a resize is remembered without ever saving egui's chrome.
            let outer = self.preferences.rect_force.outer_rect(area);
            if !forcing
                && self.preferences.rect_force.settled()
                && ((outer.width() - target.width()).abs() > 2.0
                    || (outer.height() - target.height()).abs() > 2.0)
            {
                let resized = preferences_open_rect(
                    Some([outer.min.x, outer.min.y, outer.width(), outer.height()]),
                    ctx.content_rect(),
                );
                keep = saved_rect(resized);
            }
        }
        if self.layout.windows.get("preferences") != Some(&keep) {
            self.layout.windows.insert("preferences".to_owned(), keep);
        }
        self.preferences.open = open;
    }

    /// The search row, Help's two columns and the footer.
    fn preferences_contents(&mut self, ui: &mut egui::Ui, pane_h: f32, content_h: f32) {
        ui.set_min_height(content_h);
        ui.set_max_height(content_h);
        let hint = self.localizer.tr("help-search");
        ui.horizontal(|ui| topic_search(ui, &mut self.preferences.query, &hint));
        ui.add_space(6.0);
        let matches = matching_topics(&self.localizer, &self.preferences.query);
        if matches.is_empty() {
            ui.weak(self.localizer.tr("help-no-match"));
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
            topic_list_column(ui, "preferences-topics", pane_h, |ui| {
                self.preferences_topics(ui, &matches, shown);
            });
            ui.separator();
            topic_pane(ui, "preferences-body", pane_h, |ui| {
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

    /// Help's topic buttons, under Help's group captions.
    fn preferences_topics(&mut self, ui: &mut egui::Ui, matches: &[PrefTopic], shown: PrefTopic) {
        let rows = matches
            .iter()
            .map(|topic| TopicRow {
                group: self.localizer.tr(topic.group_key()),
                title: self.localizer.tr(topic.title_key()),
                selected: *topic == shown,
            })
            .collect::<Vec<_>>();
        if let Some(index) = topic_rows(ui, &rows) {
            let topic = matches[index];
            let position = PrefTopic::ALL
                .iter()
                .position(|candidate| *candidate == topic)
                .unwrap_or(0);
            self.layout.preferences_topic = position;
            self.preferences.capture = None;
        }
    }

    /// Draws the chosen page under its title and divider.
    fn preferences_body(&mut self, ui: &mut egui::Ui, topic: PrefTopic) {
        topic_page_heading(ui, self.localizer.tr(topic.title_key()));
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

/// A small sub-heading inside a page, in Help's muted type.
pub(super) fn subheading(ui: &mut egui::Ui, title: &str, colour: egui::Color32) {
    ui.add_space(8.0);
    topic_subheading(ui, title, colour);
    ui.add_space(2.0);
}
