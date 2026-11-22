//! The Help window: short walkthroughs, one topic at a time.
//!
//! The centre is a list of topics on the left and the chosen walkthrough on the
//! right, with a search field that filters by the words a user would type. Each
//! topic carries a small diagram drawn with the same painter as the board, so
//! the picture cannot go stale the way a screenshot does.

use crate::windows::help_clips::{HelpClip, clip_phase};
use crate::windows::topic_window::{
    RectForce, TOPIC_WINDOW, TOPIC_WINDOW_MIN, TopicRow, keep_window_rect, topic_content_height,
    topic_list_column, topic_page_heading, topic_pane, topic_pane_height, topic_rows, topic_search,
    topic_subheading, topic_window_rect,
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
}
impl HelpTopic {
    /// Every topic, in reading order.
    pub(crate) const ALL: [Self; 14] = [
        Self::Start,
        Self::Window,
        Self::Cam,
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
    ];

    /// The group heading above the topic in the list.
    fn group(self) -> &'static str {
        match self {
            Self::Start => "help-group-basics",
            Self::Window => "help-group-basics",
            Self::Cam => "help-group-basics",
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
        }
    }

    /// Title key.
    fn title(self) -> &'static str {
        match self {
            Self::Start => "help-topic-start",
            Self::Window => "help-topic-window",
            Self::Cam => "help-topic-cam",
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
        }
    }

    /// One line saying what the page is for.
    fn intro(self) -> &'static str {
        match self {
            Self::Start => "help-start-intro",
            Self::Window => "help-window-intro",
            Self::Cam => "help-cam-intro",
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
        }
    }

    /// The words a search should match beyond the title.
    fn keywords(self) -> &'static str {
        match self {
            Self::Start => "help-start-keywords",
            Self::Window => "help-window-keywords",
            Self::Cam => "help-cam-keywords",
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
        }
    }

    /// The numbered steps of the walkthrough.
    fn steps(self) -> &'static [&'static str] {
        match self {
            Self::Start => &[
                "help-start-1",
                "help-start-2",
                "help-start-3",
                "help-start-4",
            ],
            Self::Window => &[
                "help-window-1",
                "help-window-2",
                "help-window-3",
                "help-window-4",
            ],
            Self::Cam => &["help-cam-1", "help-cam-2", "help-cam-3", "help-cam-4"],
            Self::Edit => &[
                "help-edit-1",
                "help-edit-2",
                "help-edit-3",
                "help-edit-4",
                "help-edit-5",
            ],
            Self::Apertures => &[
                "help-apertures-1",
                "help-apertures-2",
                "help-apertures-3",
                "help-apertures-4",
            ],
            Self::Panel => &[
                "help-panel-1",
                "help-panel-2",
                "help-panel-3",
                "help-panel-4",
                "help-panel-5",
            ],
            Self::Stencil => &[
                "help-stencil-1",
                "help-stencil-2",
                "help-stencil-3",
                "help-stencil-4",
                "help-stencil-5",
            ],
            Self::Dfm => &["help-dfm-1", "help-dfm-2", "help-dfm-3", "help-dfm-4"],
            Self::Reports => &[
                "help-reports-1",
                "help-reports-2",
                "help-reports-3",
                "help-reports-4",
            ],
            Self::Files => &[
                "help-files-1",
                "help-files-2",
                "help-files-3",
                "help-files-4",
                "help-files-5",
            ],
            Self::Origins => &[
                "help-origins-1",
                "help-origins-2",
                "help-origins-3",
                "help-origins-4",
            ],
            Self::Prefs => &[
                "help-preferences-1",
                "help-preferences-2",
                "help-preferences-3",
                "help-preferences-4",
            ],
            Self::Keys => &["help-keys-1", "help-keys-2", "help-keys-3", "help-keys-4"],
            Self::Limits => &[
                "help-limits-1",
                "help-limits-2",
                "help-limits-3",
                "help-limits-4",
            ],
        }
    }

    /// A line under the picture saying what to watch.
    fn demo(self) -> &'static str {
        match self {
            Self::Start => "help-start-demo",
            Self::Window => "help-window-demo",
            Self::Cam => "help-cam-demo",
            Self::Edit => "help-edit-demo",
            Self::Apertures => "help-apertures-demo",
            Self::Panel => "help-panel-demo",
            Self::Stencil => "help-stencil-demo",
            Self::Dfm => "help-dfm-demo",
            Self::Reports => "help-reports-demo",
            Self::Files => "help-files-demo",
            Self::Origins => "help-origins-demo",
            Self::Prefs => "help-preferences-demo",
            Self::Keys => "help-keys-demo",
            Self::Limits => "help-limits-demo",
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
        }
    }

    /// Which diagram the page draws.
    fn diagram(self) -> Diagram {
        match self {
            Self::Start => Diagram::Board,
            Self::Window => Diagram::Panels,
            Self::Cam => Diagram::Layers,
            Self::Edit => Diagram::Tools,
            Self::Apertures => Diagram::Shapes,
            Self::Panel => Diagram::Array,
            Self::Stencil => Diagram::Paste,
            Self::Dfm => Diagram::Finding,
            Self::Reports => Diagram::Table,
            Self::Files => Diagram::Files,
            Self::Origins => Diagram::Crosshair,
            Self::Prefs => Diagram::Toggles,
            Self::Keys => Diagram::Keys,
            Self::Limits => Diagram::Note,
        }
    }

    /// The animated clips this page shows under its steps.
    ///
    /// Every clip has exactly one home; a page with no clip stays text and the
    /// still diagram, which is enough for topics that describe a table rather
    /// than a gesture.
    pub(crate) fn clips(self) -> &'static [HelpClip] {
        match self {
            Self::Window => &[HelpClip::Zoom, HelpClip::Layers],
            Self::Cam => &[HelpClip::Measure, HelpClip::Trace],
            Self::Edit => &[
                HelpClip::Select,
                HelpClip::Move,
                HelpClip::Trim,
                HelpClip::QuickPart,
            ],
            Self::Apertures => &[HelpClip::Aperture],
            Self::Panel => &[HelpClip::Panel],
            Self::Dfm => &[HelpClip::Dfm],
            Self::Files => &[HelpClip::Export],
            Self::Start
            | Self::Stencil
            | Self::Reports
            | Self::Origins
            | Self::Prefs
            | Self::Keys
            | Self::Limits => &[],
        }
    }
}

/// The small picture beside a walkthrough.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Diagram {
    /// A board under the cursor, with the fit frame.
    Board,
    /// A layer stack with one row picked.
    Layers,
    /// A 2 by 2 array with seams and tabs.
    Array,
    /// Pads with paste openings over them.
    Paste,
    /// A board with a finding marked.
    Finding,
    /// The standard shapes in a row.
    Shapes,
    /// A folder and three file types.
    Files,
    /// A key cap.
    Keys,
    /// The shell: two stacks and the board between them.
    Panels,
    /// A row of tool buttons.
    Tools,
    /// A report table.
    Table,
    /// Axes and a snapped crosshair.
    Crosshair,
    /// Three switches, one of them on.
    Toggles,
    /// A page with a warning.
    Note,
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
    /// Stops every clip and the still diagram in the window.
    pub(crate) clips_paused: bool,
    /// The time the last running frame saw, so a pause freezes at once.
    pub(crate) clip_time: f32,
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
                // The switch lives here too: a page read in the other
                // language is one click away, not a trip to Preferences.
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
                topic_pane(ui, "help-body", pane_h, |ui| self.help_body(ui));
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

    /// The selected page: title, steps and the diagram.
    fn help_body(&mut self, ui: &mut egui::Ui) {
        let topic = self.ui.help.topic;
        let now = ui.input(|input| input.time) as f32;
        if !self.ui.help.clips_paused {
            self.ui.help.clip_time = now;
        }
        topic_page_heading(ui, self.localizer.tr(topic.title()));
        ui.label(
            egui::RichText::new(self.localizer.tr(topic.intro()))
                .size(11.5)
                .color(self.theme.text_secondary()),
        );
        ui.add_space(6.0);
        for (index, key) in topic.steps().iter().enumerate() {
            ui.horizontal_top(|ui| {
                ui.add_sized(
                    [18.0, 18.0],
                    egui::Label::new(
                        egui::RichText::new(format!("{}", index + 1))
                            .size(9.5)
                            .monospace()
                            .color(self.theme.accent()),
                    ),
                );
                ui.label(
                    egui::RichText::new(self.localizer.tr(key))
                        .size(11.5)
                        .color(self.theme.text()),
                );
            });
            ui.add_space(3.0);
        }
        ui.add_space(8.0);
        for clip in topic.clips() {
            self.help_clip(ui, *clip, now);
        }
        let windows = topic.windows();
        if !windows.is_empty() {
            topic_subheading(
                ui,
                &self.localizer.tr("help-windows"),
                self.theme.text_tertiary(),
            );
            egui::Grid::new("help-window-rows")
                .num_columns(2)
                .spacing([10.0, 2.0])
                .show(ui, |ui| {
                    for (name, purpose) in windows {
                        ui.label(
                            egui::RichText::new(self.localizer.tr(name))
                                .size(10.5)
                                .strong()
                                .color(self.theme.text()),
                        );
                        ui.label(
                            egui::RichText::new(self.localizer.tr(purpose))
                                .size(10.0)
                                .color(self.theme.text_secondary()),
                        );
                        ui.end_row();
                    }
                });
            ui.add_space(8.0);
        }
        let (rect, _) = ui.allocate_exact_size(
            egui::vec2(ui.available_width().min(420.0), 170.0),
            egui::Sense::hover(),
        );
        // The picture is a loop rather than a still: one cycle every 2.4 s, and
        // the window asks for the next frame only while it is open and the
        // reader has not stopped the motion.
        let phase = clip_phase(self.ui.help.clips_paused, self.ui.help.clip_time, now, 2.4);
        if !self.ui.help.clips_paused {
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_millis(16));
        }
        self.help_diagram(ui, rect, topic.diagram(), phase);
        ui.add_space(4.0);
        ui.label(
            egui::RichText::new(self.localizer.tr(topic.demo()))
                .size(9.5)
                .color(self.theme.text_tertiary()),
        );
        if topic == HelpTopic::Keys {
            ui.add_space(6.0);
            ui.weak(self.localizer.tr("help-keys-hint"));
        }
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

/// The topics whose title, words or steps contain the query.
///
/// A free function so the filter is testable without a window or a GPU.
fn matching_topics(localizer: &Localizer, query: &str) -> Vec<HelpTopic> {
    let query = query.trim().to_lowercase();
    if query.is_empty() {
        return HelpTopic::ALL.to_vec();
    }
    HelpTopic::ALL
        .into_iter()
        .filter(|topic| {
            let title = localizer.tr(topic.title()).to_lowercase();
            let words = localizer.tr(topic.keywords()).to_lowercase();
            let steps = topic
                .steps()
                .iter()
                .map(|key| localizer.tr(key))
                .collect::<Vec<_>>()
                .join(" ")
                .to_lowercase();
            title.contains(&query) || words.contains(&query) || steps.contains(&query)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui_kittest::Harness;
    use egui_kittest::kittest::Queryable;

    fn en() -> Localizer {
        Localizer::new("en").unwrap()
    }

    #[test]
    fn clicking_a_topic_switches_the_page() {
        let localizer = en();
        let matches = HelpTopic::ALL.to_vec();
        let mut harness = Harness::new_ui_state(
            |ui, topic: &mut HelpTopic| topic_list(ui, topic, &matches, &localizer),
            HelpTopic::Start,
        );
        harness.run();
        assert_eq!(*harness.state(), HelpTopic::Start);

        harness.get_by_label("Building a panel").click();
        harness.run();
        assert_eq!(*harness.state(), HelpTopic::Panel);

        harness.get_by_label("Keyboard").click();
        harness.run();
        assert_eq!(*harness.state(), HelpTopic::Keys);
    }

    #[test]
    fn an_empty_search_keeps_every_topic() {
        assert_eq!(matching_topics(&en(), "  ").len(), HelpTopic::ALL.len());
    }

    #[test]
    fn a_word_in_a_step_finds_its_topic() {
        // The word appears in the window map, the filter list, the stencil
        // page, the export step and the known limits; every one is a fair hit.
        assert_eq!(
            matching_topics(&en(), "paste"),
            vec![
                HelpTopic::Window,
                HelpTopic::Cam,
                HelpTopic::Stencil,
                HelpTopic::Files,
                HelpTopic::Limits
            ]
        );
        assert_eq!(matching_topics(&en(), "ctrl+z"), vec![HelpTopic::Dfm]);
    }

    #[test]
    fn a_title_finds_its_topic() {
        assert_eq!(matching_topics(&en(), "keyboard"), vec![HelpTopic::Keys]);
    }

    #[test]
    fn the_search_hides_topics_that_do_not_match() {
        let localizer = en();
        let mut harness = Harness::new_ui_state(
            |ui, query: &mut String| {
                let matches = matching_topics(&localizer, query);
                let mut topic = matches.first().copied().unwrap_or(HelpTopic::Start);
                topic_list(ui, &mut topic, &matches, &localizer);
            },
            "paste".to_owned(),
        );
        harness.run();
        assert!(
            harness
                .query_by_label("Paste and the stencil window")
                .is_some()
        );
        assert!(harness.query_by_label("Keyboard").is_none());
    }

    #[test]
    fn every_help_key_exists_in_both_languages() {
        for locale in ["en", "ru"] {
            let localizer = Localizer::new(locale).unwrap();
            for topic in HelpTopic::ALL {
                for key in [
                    topic.title(),
                    topic.intro(),
                    topic.keywords(),
                    topic.group(),
                    topic.demo(),
                ] {
                    assert!(
                        !localizer.tr(key).starts_with('⟦'),
                        "{locale}: {key} is missing"
                    );
                }
                for key in topic.steps() {
                    assert!(
                        !localizer.tr(key).starts_with('⟦'),
                        "{locale}: {key} is missing"
                    );
                }
                for (name, purpose) in topic.windows() {
                    for key in [name, purpose] {
                        assert!(
                            !localizer.tr(key).starts_with('⟦'),
                            "{locale}: {key} is missing"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn nonsense_matches_nothing() {
        assert!(matching_topics(&en(), "qqqq").is_empty());
    }

    #[test]
    fn the_search_follows_the_interface_language() {
        let ru = Localizer::new("ru").unwrap();
        assert_eq!(
            matching_topics(&ru, "паста"),
            vec![
                HelpTopic::Window,
                HelpTopic::Cam,
                HelpTopic::Stencil,
                HelpTopic::Limits
            ]
        );
    }
}
