//! The Preferences card grid: six topics, and the chosen page under them.
//!
//! The window opens on a grid of cards rather than Help's list. A card carries
//! the topic's name, its one-line summary and how many settings it holds; the
//! page for the open topic draws as a full-width card in the same grid, with
//! its own heading and a Close button.
//!
//! The grid and the search are pure functions ([`cards`], [`visible`] and
//! [`opened_topic`]), so the topic a filter opens can be tested without a
//! window, and the page is the same code the old list drew.

use super::{PrefTopic, ROW_H, footer, matching_topics, set_row_filter};
use crate::*;

/// The grid's backdrop: the app's panel fill, the one every dock uses.
pub(crate) fn grid_fill(theme: Theme) -> egui::Color32 {
    theme.panel()
}

/// A resting card: the control surface every card and field uses.
pub(crate) fn card_fill(theme: Theme) -> egui::Color32 {
    theme.field()
}

/// A card under the pointer.
pub(crate) fn card_hover(theme: Theme) -> egui::Color32 {
    theme.hover()
}

/// The open card, in the app's selected fill.
pub(crate) fn card_open(theme: Theme) -> egui::Color32 {
    theme.accent_soft()
}

/// A card's border.
pub(crate) fn card_line(theme: Theme) -> egui::Color32 {
    theme.panel_stroke()
}

/// Height of a resting card; two cards in a row are always this tall.
const CARD_H: f32 = 58.0;

/// Inner width at which the grid may put two cards in a row.
///
/// Below this a card's own labels need more room than two columns leave, so the
/// grid drops to one card a row instead of widening the window.
pub(super) const TWO_COLUMN_MIN: f32 = 620.0;

/// The number of cards in a row for an inner width.
///
/// A pure function so the breakpoint is pinned without a window: two columns at
/// [`TWO_COLUMN_MIN`] and above, one below.
pub(super) fn grid_columns(inner: f32) -> usize {
    if inner >= TWO_COLUMN_MIN { 2 } else { 1 }
}

/// One topic card's content.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Card {
    /// The page the card opens.
    pub(crate) topic: PrefTopic,
    /// The locale key of its name.
    pub(crate) title_key: &'static str,
    /// The locale key of its one-line summary.
    pub(crate) summary_key: &'static str,
    /// The picture on the card.
    pub(crate) icon: icons::Icon,
}

/// Every card, in the grid's order.
pub(crate) const CARDS: [Card; 6] = [
    Card {
        topic: PrefTopic::Appearance,
        title_key: "prefs-appearance",
        summary_key: "prefs-summary-look",
        icon: icons::Icon::Preferences,
    },
    Card {
        topic: PrefTopic::Interface,
        title_key: "prefs-topic-interface",
        summary_key: "prefs-summary-interface",
        icon: icons::Icon::Layers,
    },
    Card {
        topic: PrefTopic::Editing,
        title_key: "prefs-topic-editing",
        summary_key: "prefs-summary-editing",
        icon: icons::Icon::Move,
    },
    Card {
        topic: PrefTopic::Tools,
        title_key: "prefs-topic-tools",
        summary_key: "prefs-summary-tools",
        icon: icons::Icon::Labels,
    },
    Card {
        topic: PrefTopic::Files,
        title_key: "prefs-topic-files",
        summary_key: "prefs-summary-files",
        icon: icons::Icon::Open,
    },
    Card {
        topic: PrefTopic::Performance,
        title_key: "prefs-performance",
        summary_key: "prefs-summary-performance",
        icon: icons::Icon::Fit,
    },
];

/// The cards a search leaves, in grid order.
pub(crate) fn visible(localizer: &Localizer, query: &str) -> Vec<Card> {
    let matches = matching_topics(localizer, query);
    CARDS
        .into_iter()
        .filter(|card| matches.contains(&card.topic))
        .collect()
}

/// The page the grid should show below the cards.
///
/// A search opens the first card it left, or the chosen one when that survived;
/// the chosen page does not change under a filter. No match opens nothing.
pub(crate) fn opened_topic(
    localizer: &Localizer,
    query: &str,
    chosen: PrefTopic,
) -> Option<PrefTopic> {
    let matches = matching_topics(localizer, query);
    if matches.is_empty() {
        return None;
    }
    if matches.contains(&chosen) {
        Some(chosen)
    } else {
        Some(matches[0])
    }
}

/// The settings rows of `topic` whose label contains `query`.
pub(crate) fn matching_rows(
    localizer: &Localizer,
    topic: PrefTopic,
    query: &str,
) -> Vec<&'static str> {
    let query = query.trim().to_lowercase();
    topic
        .keys()
        .iter()
        .copied()
        .filter(|key| query.is_empty() || localizer.tr(key).to_lowercase().contains(&query))
        .collect()
}

/// One card's row: an icon, a fixed text column and the count on the right.
///
/// The row is measured from the width the card already has, never from its
/// labels. The title ellipsises through the layer stack's truncating cell and
/// the summary wraps inside the same column, so a long name or a translated
/// sentence cannot widen the card, and the counter keeps its right edge.
pub(super) fn card_row(
    ui: &mut egui::Ui,
    theme: Theme,
    title: &str,
    summary: &str,
    count: usize,
    icon: impl FnOnce(&mut egui::Ui),
) {
    let width = ui.available_width();
    ui.allocate_ui_with_layout(
        egui::vec2(width, 0.0),
        egui::Layout::left_to_right(egui::Align::Min),
        |ui| {
            icon(ui);
            let count_w = 26.0;
            let text_w = (ui.available_width() - count_w - ui.spacing().item_spacing.x).max(60.0);
            ui.allocate_ui_with_layout(
                egui::vec2(text_w, 0.0),
                egui::Layout::top_down(egui::Align::Min),
                |ui| {
                    ui.set_max_width(text_w);
                    crate::panels::layers::layer_name_cell(
                        ui,
                        title,
                        egui::RichText::new(title)
                            .size(12.0)
                            .strong()
                            .color(theme.text()),
                        text_w,
                    );
                    ui.add(
                        egui::Label::new(
                            egui::RichText::new(summary)
                                .size(10.5)
                                .color(theme.text_secondary()),
                        )
                        .wrap(),
                    );
                },
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Min), |ui| {
                ui.label(
                    egui::RichText::new(count.to_string())
                        .size(10.5)
                        .monospace()
                        .color(theme.accent()),
                );
            });
        },
    );
}

impl Shell {
    /// The search row, the card grid and the open page.
    pub(super) fn preferences_cards(&mut self, ui: &mut egui::Ui) {
        let theme = self.theme;
        let hint = self.localizer.tr("prefs-search-hint");
        ui.horizontal(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut self.preferences.query)
                    .hint_text(hint)
                    .desired_width(280.0),
            );
            let query = self.preferences.query.trim().to_lowercase();
            let shown = visible(&self.localizer, &query).len();
            ui.label(
                egui::RichText::new(self.localizer.tr_args(
                    "prefs-card-count",
                    &[
                        ("shown", shown.to_string()),
                        ("topics", CARDS.len().to_string()),
                    ],
                ))
                .size(10.5)
                .color(theme.text_tertiary()),
            );
        });
        ui.add_space(6.0);
        let query = self.preferences.query.trim().to_lowercase();
        set_row_filter(ui, &query);
        let shown = visible(&self.localizer, &query);
        if shown.is_empty() {
            let title = self.localizer.tr("help-no-match");
            let body = self.localizer.tr("prefs-empty-body");
            crate::ui_kit::empty_state(
                ui,
                self.theme,
                &title,
                &body,
                (ui.available_height() - footer::FOOTER_RESERVE).max(140.0),
                None,
            );
            return;
        }
        let chosen = self.chosen_topic();
        let opened = opened_topic(&self.localizer, &query, chosen)
            .filter(|_| !self.preferences.cards_closed || !query.is_empty());
        // The footer is drawn after this scroll area in the same bounded
        // content, so its row is subtracted here: without the reserve the
        // scroll area filled the whole content and the footer was clipped by
        // the window's bottom edge.
        let height = (ui.available_height() - footer::FOOTER_RESERVE).max(120.0);
        let columns = grid_columns(ui.available_width());
        egui::Frame::NONE
            .fill(grid_fill(theme))
            .inner_margin(egui::Margin::same(0))
            .show(ui, |ui| {
                egui::ScrollArea::vertical()
                    .id_salt("preferences-cards")
                    .max_height(height)
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        for pair in shown.chunks(columns) {
                            ui.columns(columns, |columns| {
                                for (column, card) in columns.iter_mut().zip(pair) {
                                    self.preferences_card(column, card, opened == Some(card.topic));
                                }
                            });
                            for card in pair {
                                if opened == Some(card.topic) {
                                    self.preferences_detail(ui, card.topic);
                                }
                            }
                            ui.add_space(8.0);
                        }
                    });
            });
    }

    /// One topic card: the icon, the name, the summary and its setting count.
    fn preferences_card(&mut self, ui: &mut egui::Ui, card: &Card, open: bool) {
        let title = self.localizer.tr(card.title_key);
        let summary = self.localizer.tr(card.summary_key);
        let count = card.topic.keys().len();
        let theme = self.theme;
        let accent = theme.accent();
        let width = ui.available_width();
        let expected = egui::Rect::from_min_size(ui.cursor().min, egui::vec2(width, CARD_H));
        let fill = if open {
            card_open(theme)
        } else if ui.rect_contains_pointer(expected) {
            card_hover(theme)
        } else {
            card_fill(theme)
        };
        let frame = egui::Frame::NONE
            .fill(fill)
            .stroke(egui::Stroke::new(
                1.0,
                if open { accent } else { card_line(theme) },
            ))
            .corner_radius(8.0)
            .inner_margin(egui::Margin::symmetric(10, 8));
        let response = frame
            .show(ui, |ui| {
                ui.set_min_height(CARD_H - 16.0);
                card_row(ui, theme, &title, &summary, count, |ui| {
                    let icon_frame = egui::Frame::NONE
                        .fill(accent.gamma_multiply(0.14))
                        .corner_radius(6.0)
                        .inner_margin(egui::Margin::same(5));
                    icon_frame.show(ui, |ui| {
                        ui.add(
                            self.icons
                                .image(ui.ctx(), card.icon)
                                .fit_to_exact_size(egui::vec2(15.0, 15.0))
                                .tint(accent),
                        );
                    });
                });
            })
            .response;
        if response.interact(egui::Sense::click()).clicked() {
            let position = PrefTopic::ALL
                .iter()
                .position(|topic| *topic == card.topic)
                .unwrap_or(0);
            let already =
                self.layout.preferences_topic == position && !self.preferences.cards_closed;
            self.layout.preferences_topic = position;
            self.preferences.cards_closed = already;
            self.preferences.capture = None;
        }
        response.on_hover_text(self.localizer.tr(card.topic.group_key()));
    }

    /// The open topic's page, on a full-width card under its row.
    fn preferences_detail(&mut self, ui: &mut egui::Ui, topic: PrefTopic) {
        let theme = self.theme;
        let title = self.localizer.tr(topic.title_key());
        let summary = self.localizer.tr(topic.summary_key());
        let rows = matching_rows(&self.localizer, topic, &self.preferences.query);
        let count = self.localizer.tr_args(
            "prefs-row-count",
            &[
                ("shown", rows.len().to_string()),
                ("total", topic.keys().len().to_string()),
            ],
        );
        let frame = egui::Frame::NONE
            .fill(card_fill(theme))
            .stroke(egui::Stroke::new(1.0, theme.accent_line()))
            .corner_radius(8.0)
            .inner_margin(egui::Margin::symmetric(14, 10));
        frame.show(ui, |ui| {
            let width = ui.available_width();
            ui.allocate_ui_with_layout(
                egui::vec2(width, ROW_H),
                egui::Layout::left_to_right(egui::Align::Center),
                |ui| {
                    let trailing = 150.0;
                    let text_w = (width - trailing - ui.spacing().item_spacing.x).max(80.0);
                    ui.allocate_ui_with_layout(
                        egui::vec2(text_w, ROW_H),
                        egui::Layout::left_to_right(egui::Align::Center),
                        |ui| {
                            ui.set_max_width(text_w);
                            ui.add(
                                egui::Label::new(
                                    egui::RichText::new(&title)
                                        .size(13.0)
                                        .strong()
                                        .color(theme.text()),
                                )
                                .truncate()
                                .selectable(false),
                            )
                            .on_hover_text(&title);
                            ui.add(
                                egui::Label::new(
                                    egui::RichText::new(&summary)
                                        .size(10.5)
                                        .color(theme.text_secondary()),
                                )
                                .truncate()
                                .selectable(false),
                            )
                            .on_hover_text(&summary);
                        },
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.button(self.localizer.tr("prefs-close-page")).clicked() {
                            self.preferences.cards_closed = true;
                        }
                        ui.label(
                            egui::RichText::new(count)
                                .size(10.5)
                                .monospace()
                                .color(theme.text_tertiary()),
                        );
                    });
                },
            );
            ui.separator();
            ui.add_space(4.0);
            // The page's selected chips must read exactly like the open card
            // above them, whatever style the window inherited. Set the one
            // selection pair here rather than trusting a context default.
            let visuals = ui.visuals_mut();
            visuals.selection.bg_fill = theme.accent_soft();
            visuals.selection.stroke = egui::Stroke::new(1.0, theme.accent());
            self.preferences_page(ui, topic);
        });
    }
}
