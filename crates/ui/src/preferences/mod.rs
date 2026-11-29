//! The Preferences window: six topic cards and the open page.
//!
//! The window opens on a grid of topic cards with a one-line summary and an
//! icon each; the chosen topic draws as a full-width card underneath its row,
//! through the same 24-point rows every page uses. The search filters the cards
//! and marks the matching rows.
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
mod cards;
mod editing;
mod files;
mod icon_grid;
mod interface;
mod performance;
mod ribbon_editor;
mod tools;

#[cfg(test)]
#[path = "tests.rs"]
mod tests;

use super::*;
use crate::windows::topic_window::{
    RectForce, TOPIC_WINDOW, TOPIC_WINDOW_MAX, TOPIC_WINDOW_MIN, keep_window_rect,
    topic_content_height, topic_pane_height, topic_subheading, topic_window_rect,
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

    /// The locale key of the one-line summary on the card.
    pub(crate) fn summary_key(self) -> &'static str {
        match self {
            Self::Appearance => "prefs-summary-look",
            Self::Interface => "prefs-summary-interface",
            Self::Editing => "prefs-summary-editing",
            Self::Tools => "prefs-summary-tools",
            Self::Files => "prefs-summary-files",
            Self::Performance => "prefs-summary-performance",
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
                "prefs-icons-filter",
                "prefs-icons-state-pack",
                "prefs-icons-state-built-in",
                "prefs-icons-state-missing",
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
                "prefs-pointer-helper",
                "prefs-pointer-helper-enable",
                "prefs-pointer-helper-hint",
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

/// The temporary-data slot the card search puts its row filter in.
const ROW_FILTER: &str = "preferences-row-filter";

/// Publishes the search so every row drawn on the open page can filter itself.
pub(super) fn set_row_filter(ui: &egui::Ui, query: &str) {
    let query = query.trim().to_lowercase();
    ui.data_mut(|data| data.insert_temp(egui::Id::new(ROW_FILTER), query));
}

/// Whether a row whose caption is `text` survives the search.
///
/// An empty caption is a control-only row, such as a preset strip, and is kept:
/// it has no words of its own to match.
pub(super) fn row_visible(ui: &egui::Ui, text: &str) -> bool {
    if text.is_empty() {
        return true;
    }
    let query = ui
        .data(|data| data.get_temp::<String>(egui::Id::new(ROW_FILTER)))
        .unwrap_or_default();
    query.is_empty() || text.to_lowercase().contains(&query)
}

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

/// The Preferences window: whether it is open, and which binding is recording.
#[derive(Debug, Default)]
pub(crate) struct PreferencesUi {
    /// The path typed into the icon pack Import row.
    pub(crate) icons_import: String,
    /// What the icon grid is filtered by, matched against the key.
    pub(crate) icons_query: String,
    /// Why the last icons action failed, in words.
    pub(crate) icons_error: Option<String>,
    /// Whether the window is drawn.
    pub(crate) open: bool,
    /// Index into `shortcuts::BINDINGS` waiting for a key press.
    pub(crate) capture: Option<usize>,
    /// What the topic list and the row highlights are filtered by.
    pub(crate) query: String,
    /// What the ribbon catalogue is filtered by.
    pub(crate) ribbon_query: String,
    /// The ribbon row being dragged, if any.
    pub(crate) ribbon_drag: Option<ribbon::RibbonEntry>,
    /// The index the dragged row started from.
    pub(crate) ribbon_from: Option<usize>,
    /// Where a dragged ribbon row would land.
    pub(crate) ribbon_drop: Option<usize>,
    /// Whether the open topic card is folded away.
    pub(crate) cards_closed: bool,
    /// Forces the computed rect on the frame the window opens.
    pub(crate) rect_force: RectForce,
}

/// The window frame Preferences draws itself in.
///
/// The frame is bounded by [`TOPIC_WINDOW_MAX`] on every frame, not only while
/// the opening force runs, so the card grid, a page's rows or the ribbon panes
/// can never ask egui to grow the window past its own maximum. The content is
/// bounded to the width the frame currently offers, which is what keeps a
/// remembered narrow size narrow.
fn preferences_frame(
    title: impl Into<egui::WidgetText>,
    target: egui::Rect,
    forcing: bool,
) -> egui::Window<'static> {
    let window = window_above_chrome(title)
        .id(egui::Id::new(("floating-window", "preferences")))
        .resizable(true)
        .default_rect(target)
        .min_size(TOPIC_WINDOW_MIN)
        .max_size(TOPIC_WINDOW_MAX);
    if forcing {
        window.fixed_pos(target.min).fixed_size(target.size())
    } else {
        window
    }
}

impl Shell {
    /// Draws the window while `show_preferences` is set.
    pub(crate) fn preferences_window(&mut self, ctx: &egui::Context) {
        let target = preferences_open_rect(size_input(&self.layout), ctx.content_rect());
        if !self.preferences.open {
            self.preferences.capture = None;
            self.preferences.rect_force.step(false, target);
            return;
        }
        let mut open = self.preferences.open;
        let forcing = self.preferences.rect_force.step(open, target);
        if forcing {
            self.preferences.cards_closed = false;
        }
        let pane_h = topic_pane_height(target.size());
        let content_h = topic_content_height(target.size());
        let window =
            preferences_frame(self.localizer.tr("prefs-title"), target, forcing).open(&mut open);
        let shown = window.show(ctx, |ui| {
            self.preferences_contents(ui, pane_h, content_h);
        });
        let keep = keep_window_rect(
            &mut self.preferences.rect_force,
            TOPIC_WINDOW,
            window_rect(&shown),
            target,
            forcing,
            ctx.content_rect(),
        );
        if self.layout.windows.get("preferences") != Some(&keep) {
            self.layout.windows.insert("preferences".to_owned(), keep);
        }
        self.preferences.open = open;
    }

    /// The search row, the card grid, the open page and the footer.
    fn preferences_contents(&mut self, ui: &mut egui::Ui, _pane_h: f32, content_h: f32) {
        // The content is laid out in the width the window gives it. Without
        // this cap a row can measure its own natural width higher than the
        // frame and egui sizes the next frame to that, which is how a narrow
        // Preferences grew to the card grid's minimum.
        let inner = ui.available_width();
        ui.set_max_width(inner);
        ui.set_min_height(content_h);
        ui.set_max_height(content_h);
        self.preferences_cards(ui);
        self.preferences_footer(ui);
    }

    /// The chosen page, from the index the layout keeps.
    fn chosen_topic(&self) -> PrefTopic {
        let index = self.layout.preferences_topic.min(PrefTopic::ALL.len() - 1);
        PrefTopic::ALL[index]
    }

    /// Draws one topic's rows, without a heading.
    fn preferences_page(&mut self, ui: &mut egui::Ui, topic: PrefTopic) {
        match topic {
            PrefTopic::Appearance => self.preferences_appearance(ui),
            PrefTopic::Interface => self.preferences_interface(ui),
            PrefTopic::Editing => self.preferences_editing(ui),
            PrefTopic::Tools => self.preferences_ribbon(ui),
            PrefTopic::Files => self.preferences_common(ui),
            PrefTopic::Performance => self.preferences_performance(ui),
        }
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
    if !row_visible(ui, label) {
        return;
    }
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
    if !row_visible(ui, label) {
        return ui.allocate_response(egui::Vec2::ZERO, egui::Sense::hover());
    }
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
    ui.horizontal_top(|ui| {
        ui.add_space(LABEL_W);
        // A hint wraps inside the page instead of measuring its whole sentence
        // on one line: unbroken, the Tools hint is wider than a narrow card and
        // pushed the window wider every time that page opened.
        let width = ui.available_width();
        ui.set_max_width(width);
        ui.add(
            egui::Label::new(egui::RichText::new(text).size(9.0).color(colour))
                .wrap()
                .selectable(false),
        );
    });
}

/// A small sub-heading inside a page, in Help's muted type.
pub(super) fn subheading(ui: &mut egui::Ui, title: &str, colour: egui::Color32) {
    ui.add_space(8.0);
    topic_subheading(ui, title, colour);
    ui.add_space(2.0);
}
