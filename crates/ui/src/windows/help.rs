//! The Help window: short walkthroughs, one topic at a time.
//!
//! The centre is a list of topics on the left and the chosen walkthrough on the
//! right, with a search field that filters by the words a user would type. Each
//! topic carries a small diagram drawn with the same painter as the board, so
//! the picture cannot go stale the way a screenshot does.

use crate::windows::help_clips::draw_help_clip;
use crate::windows::help_sections::{Section, sections};
use crate::windows::help_type::{
    BLOCK_GAP, BODY, CHECK, CHECK_LABEL, Guide, HEADING, MEANING, MEASURE, SECTION_GAP, STEP, TERM,
    TITLE,
};
use crate::windows::topic_window::{
    RectForce, TOPIC_WINDOW, TOPIC_WINDOW_MIN, TopicRow, keep_window_rect, topic_content_height,
    topic_list_column, topic_pane_height, topic_rows, topic_search, topic_window_rect,
};
use crate::*;

/// One help page.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum HelpTopic {
    /// Opening a board and finding your way around.
    #[default]
    Start,
    /// basics page.
    Window,
    /// basics page.
    Cam,
    /// basics page.
    Select,
    /// basics page.
    Edit,
    /// basics page.
    Apertures,
    /// modes page.
    Panel,
    /// modes page.
    Stencil,
    /// modes page.
    Dfm,
    /// modes page.
    Reports,
    /// system page.
    Files,
    /// system page.
    Origins,
    /// system page.
    Prefs,
    /// system page.
    Keys,
    /// system page.
    Limits,
    /// system page.
    Trouble,
}
impl HelpTopic {
    /// Every topic, in reading order.
    pub(crate) const ALL: [Self; 16] = [
        Self::Start,
        Self::Window,
        Self::Cam,
        Self::Select,
        Self::Edit,
        Self::Apertures,
        Self::Panel,
        Self::Stencil,
        Self::Dfm,
        Self::Reports,
        Self::Files,
        Self::Origins,
        Self::Prefs,
        Self::Keys,
        Self::Limits,
        Self::Trouble,
    ];

    /// The group heading above the topic in the list.
    fn group(self) -> &'static str {
        match self {
            Self::Start => "help-group-basics",
            Self::Window => "help-group-basics",
            Self::Cam => "help-group-basics",
            Self::Select => "help-group-basics",
            Self::Edit => "help-group-basics",
            Self::Apertures => "help-group-basics",
            Self::Panel => "help-group-modes",
            Self::Stencil => "help-group-modes",
            Self::Dfm => "help-group-modes",
            Self::Reports => "help-group-modes",
            Self::Files => "help-group-system",
            Self::Origins => "help-group-system",
            Self::Prefs => "help-group-system",
            Self::Keys => "help-group-system",
            Self::Limits => "help-group-system",
            Self::Trouble => "help-group-system",
        }
    }

    /// Title key.
    fn title(self) -> &'static str {
        match self {
            Self::Start => "help-topic-start",
            Self::Window => "help-topic-window",
            Self::Cam => "help-topic-cam",
            Self::Select => "help-topic-select",
            Self::Edit => "help-topic-edit",
            Self::Apertures => "help-topic-apertures",
            Self::Panel => "help-topic-panel",
            Self::Stencil => "help-topic-stencil",
            Self::Dfm => "help-topic-dfm",
            Self::Reports => "help-topic-reports",
            Self::Files => "help-topic-files",
            Self::Origins => "help-topic-origins",
            Self::Prefs => "help-topic-preferences",
            Self::Keys => "help-topic-keys",
            Self::Limits => "help-topic-limits",
            Self::Trouble => "help-topic-trouble",
        }
    }

    /// One line saying what the page is for.
    fn intro(self) -> &'static str {
        match self {
            Self::Start => "help-start-intro",
            Self::Window => "help-window-intro",
            Self::Cam => "help-cam-intro",
            Self::Select => "help-select-intro",
            Self::Edit => "help-edit-intro",
            Self::Apertures => "help-apertures-intro",
            Self::Panel => "help-panel-intro",
            Self::Stencil => "help-stencil-intro",
            Self::Dfm => "help-dfm-intro",
            Self::Reports => "help-reports-intro",
            Self::Files => "help-files-intro",
            Self::Origins => "help-origins-intro",
            Self::Prefs => "help-preferences-intro",
            Self::Keys => "help-keys-intro",
            Self::Limits => "help-limits-intro",
            Self::Trouble => "help-trouble-intro",
        }
    }

    /// The words a search should match beyond the title.
    fn keywords(self) -> &'static str {
        match self {
            Self::Start => "help-start-keywords",
            Self::Window => "help-window-keywords",
            Self::Cam => "help-cam-keywords",
            Self::Select => "help-select-keywords",
            Self::Edit => "help-edit-keywords",
            Self::Apertures => "help-apertures-keywords",
            Self::Panel => "help-panel-keywords",
            Self::Stencil => "help-stencil-keywords",
            Self::Dfm => "help-dfm-keywords",
            Self::Reports => "help-reports-keywords",
            Self::Files => "help-files-keywords",
            Self::Origins => "help-origins-keywords",
            Self::Prefs => "help-preferences-keywords",
            Self::Keys => "help-keys-keywords",
            Self::Limits => "help-limits-keywords",
            Self::Trouble => "help-trouble-keywords",
        }
    }

    /// The windows this page talks about, as (name key, purpose key).
    fn windows(self) -> &'static [(&'static str, &'static str)] {
        match self {
            Self::Start => &[("help-start-w1n", "help-start-w1p")],
            Self::Window => &[("help-window-w1n", "help-window-w1p")],
            Self::Cam => &[
                ("help-cam-w1n", "help-cam-w1p"),
                ("help-cam-w2n", "help-cam-w2p"),
            ],
            Self::Select => &[
                ("help-select-w1n", "help-select-w1p"),
                ("help-select-w2n", "help-select-w2p"),
            ],
            Self::Edit => &[
                ("help-edit-w1n", "help-edit-w1p"),
                ("help-edit-w2n", "help-edit-w2p"),
                ("help-edit-w3n", "help-edit-w3p"),
                ("help-edit-w4n", "help-edit-w4p"),
            ],
            Self::Apertures => &[
                ("help-apertures-w1n", "help-apertures-w1p"),
                ("help-apertures-w2n", "help-apertures-w2p"),
                ("help-apertures-w3n", "help-apertures-w3p"),
            ],
            Self::Panel => &[("help-panel-w1n", "help-panel-w1p")],
            Self::Stencil => &[
                ("help-stencil-w1n", "help-stencil-w1p"),
                ("help-stencil-w2n", "help-stencil-w2p"),
            ],
            Self::Dfm => &[
                ("help-dfm-w1n", "help-dfm-w1p"),
                ("help-dfm-w2n", "help-dfm-w2p"),
            ],
            Self::Reports => &[
                ("help-reports-w1n", "help-reports-w1p"),
                ("help-reports-w2n", "help-reports-w2p"),
            ],
            Self::Files => &[
                ("help-files-w1n", "help-files-w1p"),
                ("help-files-w2n", "help-files-w2p"),
            ],
            Self::Origins => &[("help-origins-w1n", "help-origins-w1p")],
            Self::Prefs => &[("help-preferences-w1n", "help-preferences-w1p")],
            Self::Keys => &[("help-keys-w1n", "help-keys-w1p")],
            Self::Limits => &[("help-limits-w1n", "help-limits-w1p")],
            Self::Trouble => &[("help-trouble-w1n", "help-trouble-w1p")],
        }
    }
}

/// The animation state of the clips on the page.
#[derive(Default)]
pub(crate) struct HelpClips {
    /// Stops every clip and the still diagram in the window.
    pub(crate) paused: bool,
    /// The time the last running frame saw, so a pause freezes at once.
    pub(crate) time: f32,
}

/// Help window state: the search, the open topic and the rect force.
#[derive(Default)]
pub(crate) struct HelpUi {
    /// What the search field holds.
    pub(crate) query: String,
    /// The page on screen.
    pub(crate) topic: HelpTopic,
    /// Forces the computed rect on the frame the window opens.
    pub(crate) rect_force: RectForce,
    /// Stops every clip in the window.
    pub(crate) clips: HelpClips,
}

impl Shell {
    /// Opens Help on a topic, from a panel link or a menu.
    pub(crate) fn open_help(&mut self, topic: HelpTopic) {
        self.ui.help.topic = topic;
        self.menus.show_help = true;
        self.ui.help.query.clear();
    }

    /// A "?" beside a panel header that opens the topic for that mode.
    pub(crate) fn help_link(&mut self, ui: &mut egui::Ui, topic: HelpTopic) {
        if ui
            .small_button("?")
            .on_hover_text(self.localizer.tr("action-help"))
            .clicked()
        {
            self.open_help(topic);
        }
    }

    /// The help window: topics on the left, the walkthrough on the right.
    pub(crate) fn help_window(&mut self, ctx: &egui::Context) {
        let mut open = self.menus.show_help;
        // The shared default is wider than the old Help default; a save that
        // still carries the old 720 by 560 frame moves to the new one so the
        // two topic windows open at the same size. Any other resize stands.
        let remembered = self
            .layout
            .windows
            .get("help")
            .copied()
            .filter(|rect| (rect[2] - 720.0).abs() > 1.0 || (rect[3] - 560.0).abs() > 1.0);
        let rect = topic_window_rect(remembered, ctx.content_rect());
        let forcing = self.ui.help.rect_force.step(open, rect);
        let pane_h = topic_pane_height(rect.size());
        let content_h = topic_content_height(rect.size());
        let hint = self.localizer.tr("help-search");
        let mut window = window_above_chrome(self.localizer.tr("action-help"))
            .id(egui::Id::new(("floating-window", "help")))
            .resizable(true)
            .default_rect(rect)
            .min_size(TOPIC_WINDOW_MIN)
            .open(&mut open);
        if forcing {
            window = window.fixed_pos(rect.min).fixed_size(rect.size());
        }
        let shown = window.show(ctx, |ui| {
            ui.set_min_height(content_h);
            ui.set_max_height(content_h);
            ui.horizontal(|ui| {
                topic_search(ui, &mut self.ui.help.query, &hint);
                if let Some(chosen) = language::language_chips(ui, &self.layout.language) {
                    self.set_language(chosen);
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui
                        .button(format!("{}  Shift+F1", self.localizer.tr("help-shortcuts")))
                        .clicked()
                    {
                        self.menus.show_help = false;
                        self.menus.show_shortcuts = true;
                    }
                });
            });
            ui.add_space(6.0);
            let matches = self.help_matches();
            if matches.is_empty() {
                ui.weak(self.localizer.tr("help-no-match"));
                return;
            }
            // The topic on screen has to be one of the matches, or the
            // right column would show a page the list no longer offers.
            if !matches.contains(&self.ui.help.topic) {
                self.ui.help.topic = matches[0];
            }
            ui.horizontal_top(|ui| {
                topic_list_column(ui, "help-topics", pane_h, |ui| {
                    topic_list(ui, &mut self.ui.help.topic, &matches, &self.localizer);
                });
                ui.separator();
                ui.vertical(|ui| self.help_body(ui, pane_h));
            });
        });
        let keep = keep_window_rect(
            &mut self.ui.help.rect_force,
            TOPIC_WINDOW,
            window_rect(&shown),
            rect,
            forcing,
            ctx.content_rect(),
        );
        if self.layout.windows.get("help") != Some(&keep) {
            self.layout.windows.insert("help".to_owned(), keep);
        }
        self.menus.show_help = open;
    }

    /// The topics the search leaves in the list.
    fn help_matches(&self) -> Vec<HelpTopic> {
        matching_topics(&self.localizer, &self.ui.help.query)
    }

    /// The selected page, scrolling inside a fixed viewport.
    ///
    /// The page is now a guide rather than a paragraph: it is long, so the
    /// scroll area is inside the body and bounded by the same pane height the
    /// shared topic window gives the list. Nothing in the page can grow the
    /// window.
    fn help_body(&mut self, ui: &mut egui::Ui, height: f32) {
        let topic = self.ui.help.topic;
        let now = ui.input(|input| input.time) as f32;
        if !self.ui.help.clips.paused {
            self.ui.help.clips.time = now;
        }
        egui::ScrollArea::vertical()
            .id_salt("help-body")
            .max_height(height)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.set_max_width(ui.available_width());
                let guide = Guide {
                    help: &self.localizer,
                };
                help_page(ui, topic, guide, self.theme, &mut self.ui.help.clips, now);
                if topic == HelpTopic::Keys {
                    ui.add_space(BLOCK_GAP);
                    ui.weak(self.localizer.tr("help-keys-hint"));
                }
            });
    }
}

/// One page of the guide: the heading, every section and the windows list.
///
/// A free function so the layout is testable at a chosen width without a shell
/// or a GPU. A clip is drawn where its section ends, so the picture and the
/// words that describe it are never separated. Every block takes its role from
/// [`help_type`], so two pages with different amounts of text still share one
/// column, one line height and one rhythm.
pub(crate) fn help_page(
    ui: &mut egui::Ui,
    topic: HelpTopic,
    guide: Guide<'_>,
    theme: Theme,
    clips: &mut HelpClips,
    now: f32,
) {
    let measure = ui.available_width().min(MEASURE);
    ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Wrap);
    ui.set_max_width(measure);
    let title = guide.help.tr(topic.title());
    guide.paint(ui, &title, TITLE, theme.text(), theme.accent());
    ui.add_space(BLOCK_GAP);
    ui.separator();
    ui.add_space(BLOCK_GAP);
    let intro = guide.help.tr(topic.intro());
    guide.block(ui, &intro, BODY, theme.text_secondary(), theme.accent());
    for section in sections(topic) {
        help_section(ui, guide, theme, section);
        if let Some(clip) = section.clip {
            draw_help_clip(
                ui,
                clip,
                now,
                &mut clips.paused,
                clips.time,
                theme,
                guide.help,
            );
        }
    }
    help_windows(ui, topic, guide, theme);
}

/// A section heading, its paragraphs, steps, check line and terms.
fn help_section(ui: &mut egui::Ui, guide: Guide<'_>, theme: Theme, section: &Section) {
    ui.add_space(SECTION_GAP);
    let title = guide.help.tr(section.title);
    guide.block(ui, &title, HEADING, theme.accent(), theme.accent());
    for key in section.body {
        let text = guide.help.tr(key);
        guide.block(ui, &text, BODY, theme.text_secondary(), theme.accent());
    }
    for (index, key) in section.steps.iter().enumerate() {
        ui.horizontal_top(|ui| {
            guide.step_number(ui, index, theme.accent());
            let text = guide.help.tr(key);
            guide.paint(ui, &text, STEP, theme.text(), theme.accent());
        });
        ui.add_space(BLOCK_GAP);
    }
    if let Some(check) = section.check {
        let label = guide.help.tr("help-check-label");
        guide.block(ui, &label, CHECK_LABEL, theme.ok(), theme.accent());
        let text = guide.help.tr(check);
        guide.block(ui, &text, CHECK, theme.text_secondary(), theme.accent());
    }
    for (word, meaning) in section.terms {
        let word = guide.help.tr(word);
        guide.paint(ui, &word, TERM, theme.text(), theme.accent());
        let meaning = guide.help.tr(meaning);
        guide.block(
            ui,
            &meaning,
            MEANING,
            theme.text_secondary(),
            theme.accent(),
        );
    }
}

/// The windows a page talks about, as name and purpose.
fn help_windows(ui: &mut egui::Ui, topic: HelpTopic, guide: Guide<'_>, theme: Theme) {
    let windows = topic.windows();
    if windows.is_empty() {
        return;
    }
    ui.add_space(SECTION_GAP);
    let heading = guide.help.tr("help-windows").to_uppercase();
    guide.block(
        ui,
        &heading,
        CHECK_LABEL,
        theme.text_tertiary(),
        theme.accent(),
    );
    for (name, purpose) in windows {
        let name = guide.help.tr(name);
        guide.paint(ui, &name, TERM, theme.text(), theme.accent());
        let purpose = guide.help.tr(purpose);
        guide.block(
            ui,
            &purpose,
            MEANING,
            theme.text_secondary(),
            theme.accent(),
        );
    }
}

/// The topic buttons; a free function so a kittest can click one.
fn topic_list(
    ui: &mut egui::Ui,
    topic: &mut HelpTopic,
    matches: &[HelpTopic],
    localizer: &Localizer,
) {
    let rows = matches
        .iter()
        .map(|choice| TopicRow {
            group: localizer.tr(choice.group()),
            title: localizer.tr(choice.title()),
            selected: *topic == *choice,
        })
        .collect::<Vec<_>>();
    if let Some(index) = topic_rows(ui, &rows) {
        *topic = matches[index];
    }
}

/// The topics whose title, words, sections or steps contain the query.
///
/// Every word of the page is indexed: a phrase that appears only in a later
/// section's body still finds its topic, in the interface language. A
/// free function so the filter is testable without a window or a GPU.
fn matching_topics(localizer: &Localizer, query: &str) -> Vec<HelpTopic> {
    let query = query.trim().to_lowercase();
    if query.is_empty() {
        return HelpTopic::ALL.to_vec();
    }
    HelpTopic::ALL
        .into_iter()
        .filter(|topic| topic_text(localizer, *topic).contains(&query))
        .collect()
}

/// Every string a topic page shows, lowercased for the search.
fn topic_text(localizer: &Localizer, topic: HelpTopic) -> String {
    let mut text = String::new();
    for key in [topic.title(), topic.keywords(), topic.intro()] {
        text.push_str(&localizer.tr(key));
        text.push(' ');
    }
    for (name, purpose) in topic.windows() {
        for key in [*name, *purpose] {
            text.push_str(&localizer.tr(key));
            text.push(' ');
        }
    }
    for section in sections(topic) {
        let keys = std::iter::once(section.title)
            .chain(section.body.iter().copied())
            .chain(section.steps.iter().copied())
            .chain(section.check)
            .chain(
                section
                    .terms
                    .iter()
                    .flat_map(|(word, meaning)| [*word, *meaning]),
            );
        for key in keys {
            text.push_str(&localizer.tr(key));
            text.push(' ');
        }
    }
    text.to_lowercase()
}

#[cfg(test)]
#[path = "help_tests.rs"]
mod tests;
