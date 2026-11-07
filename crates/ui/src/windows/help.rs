//! The Help window: short walkthroughs, one topic at a time.
//!
//! The centre is a list of topics on the left and the chosen walkthrough on the
//! right, with a search field that filters by the words a user would type. Each
//! topic carries a small diagram drawn with the same painter as the board, so
//! the picture cannot go stale the way a screenshot does.

use crate::*;

/// One help page.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum HelpTopic {
    /// Opening a board and finding your way around.
    #[default]
    Start,
    /// Editing copper, layers and selections.
    Cam,
    /// Building an array.
    Panel,
    /// Paste and the stencil.
    Stencil,
    /// Design-rule checks and repairs.
    Dfm,
    /// Apertures: library, editor and recognition.
    Apertures,
    /// Files, export and print.
    Files,
    /// Where the keys are.
    Keys,
}

impl HelpTopic {
    /// Every topic, in reading order.
    pub(crate) const ALL: [Self; 8] = [
        Self::Start,
        Self::Cam,
        Self::Panel,
        Self::Stencil,
        Self::Dfm,
        Self::Apertures,
        Self::Files,
        Self::Keys,
    ];

    /// Title key.
    fn title(self) -> &'static str {
        match self {
            Self::Start => "help-topic-start",
            Self::Cam => "help-topic-cam",
            Self::Panel => "help-topic-panel",
            Self::Stencil => "help-topic-stencil",
            Self::Dfm => "help-topic-dfm",
            Self::Apertures => "help-topic-apertures",
            Self::Files => "help-topic-files",
            Self::Keys => "help-topic-keys",
        }
    }

    /// The words a search should match beyond the title.
    fn keywords(self) -> &'static str {
        match self {
            Self::Start => "help-words-start",
            Self::Cam => "help-words-cam",
            Self::Panel => "help-words-panel",
            Self::Stencil => "help-words-stencil",
            Self::Dfm => "help-words-dfm",
            Self::Apertures => "help-words-apertures",
            Self::Files => "help-words-files",
            Self::Keys => "help-words-keys",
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
            Self::Cam => &["help-cam-1", "help-cam-2", "help-cam-3", "help-cam-4"],
            Self::Panel => &[
                "help-panel-1",
                "help-panel-2",
                "help-panel-3",
                "help-panel-4",
            ],
            Self::Stencil => &[
                "help-stencil-1",
                "help-stencil-2",
                "help-stencil-3",
                "help-stencil-4",
            ],
            Self::Dfm => &["help-dfm-1", "help-dfm-2", "help-dfm-3", "help-dfm-4"],
            Self::Apertures => &[
                "help-apertures-1",
                "help-apertures-2",
                "help-apertures-3",
                "help-apertures-4",
            ],
            Self::Files => &[
                "help-files-1",
                "help-files-2",
                "help-files-3",
                "help-files-4",
            ],
            Self::Keys => &["help-keys-1", "help-keys-2", "help-keys-3", "help-keys-4"],
        }
    }

    /// Which diagram the page draws.
    fn diagram(self) -> Diagram {
        match self {
            Self::Start => Diagram::Board,
            Self::Cam => Diagram::Layers,
            Self::Panel => Diagram::Array,
            Self::Stencil => Diagram::Paste,
            Self::Dfm => Diagram::Finding,
            Self::Apertures => Diagram::Shapes,
            Self::Files => Diagram::Files,
            Self::Keys => Diagram::Keys,
        }
    }
}

/// The small picture beside a walkthrough.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Diagram {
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
}

/// Help window state: the search and the open topic.
#[derive(Default)]
pub(crate) struct HelpUi {
    /// What the search field holds.
    pub(crate) query: String,
    /// The page on screen.
    pub(crate) topic: HelpTopic,
}

impl Shell {
    /// Opens Help on a topic, from a panel link or a menu.
    pub(crate) fn open_help(&mut self, topic: HelpTopic) {
        self.ui.help.topic = topic;
        self.show_help = true;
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
        let mut open = self.show_help;
        egui::Window::new(self.localizer.tr("action-help"))
            .open(&mut open)
            .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
            .default_size([720.0, 560.0])
            .min_width(560.0)
            .resizable(true)
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.add(
                        egui::TextEdit::singleline(&mut self.ui.help.query)
                            .hint_text(self.localizer.tr("help-search"))
                            .desired_width(220.0),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui
                            .button(format!("{}  Shift+F1", self.localizer.tr("help-shortcuts")))
                            .clicked()
                        {
                            self.show_help = false;
                            self.show_shortcuts = true;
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
                    ui.vertical(|ui| {
                        ui.set_width(170.0);
                        egui::ScrollArea::vertical()
                            .id_salt("help-topics")
                            .auto_shrink([false, false])
                            .show(ui, |ui| {
                                topic_list(ui, &mut self.ui.help.topic, &matches, &self.localizer);
                            });
                    });
                    ui.separator();
                    ui.vertical(|ui| {
                        egui::ScrollArea::vertical()
                            .id_salt("help-body")
                            .auto_shrink([false, false])
                            .show(ui, |ui| self.help_body(ui));
                    });
                });
            });
        self.show_help = open;
    }

    /// The topics the search leaves in the list.
    fn help_matches(&self) -> Vec<HelpTopic> {
        matching_topics(&self.localizer, &self.ui.help.query)
    }

    /// The selected page: title, steps and the diagram.
    fn help_body(&mut self, ui: &mut egui::Ui) {
        let topic = self.ui.help.topic;
        ui.heading(self.localizer.tr(topic.title()));
        ui.add_space(4.0);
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
        let (rect, _) = ui.allocate_exact_size(
            egui::vec2(ui.available_width().min(420.0), 150.0),
            egui::Sense::hover(),
        );
        self.help_diagram(ui, rect, topic.diagram());
        if topic == HelpTopic::Keys {
            ui.add_space(6.0);
            ui.weak(self.localizer.tr("help-keys-hint"));
        }
    }

    /// Draws the topic's picture: board furniture, not a screenshot.
    fn help_diagram(&self, ui: &egui::Ui, rect: egui::Rect, diagram: Diagram) {
        let painter = ui.painter_at(rect);
        let field = rect.shrink(6.0);
        painter.rect_filled(field, 4.0, self.theme.field());
        painter.rect_stroke(
            field,
            egui::CornerRadius::same(4),
            egui::Stroke::new(1.0, self.theme.panel_stroke()),
            egui::StrokeKind::Inside,
        );
        match diagram {
            Diagram::Board => self.diagram_board(&painter, field),
            Diagram::Layers => self.diagram_layers(&painter, field),
            Diagram::Array => self.diagram_array(&painter, field),
            Diagram::Paste => self.diagram_paste(&painter, field),
            Diagram::Finding => self.diagram_finding(&painter, field),
            Diagram::Shapes => self.diagram_shapes(&painter, field),
            Diagram::Files => self.diagram_files(&painter, field),
            Diagram::Keys => self.diagram_keys(&painter, field),
        }
    }

    fn diagram_board(&self, painter: &egui::Painter, field: egui::Rect) {
        let copper = self.theme.danger();
        let ink = self.theme.text();
        let outline = egui::Rect::from_center_size(field.center(), field.size() * 0.62);
        painter.rect_filled(outline, 2.0, copper.gamma_multiply(0.25));
        painter.rect_stroke(
            outline,
            2.0,
            egui::Stroke::new(1.5, self.theme.warn()),
            egui::StrokeKind::Inside,
        );
        for step in 1..=3 {
            let inner = outline.shrink(step as f32 * 14.0);
            painter.rect_stroke(
                inner,
                1.0,
                egui::Stroke::new(0.75, ink.gamma_multiply(0.35)),
                egui::StrokeKind::Inside,
            );
        }
        painter.circle_filled(field.center(), 3.0, self.theme.accent());
    }

    fn diagram_layers(&self, painter: &egui::Painter, field: egui::Rect) {
        let board = self.theme.text_secondary();
        for row in 0..5 {
            let y = field.top() + 12.0 + row as f32 * 22.0;
            let row_rect = egui::Rect::from_min_size(
                egui::pos2(field.left() + 14.0, y),
                egui::vec2(field.width() - 28.0, 16.0),
            );
            let colour = if row == 1 { self.theme.danger() } else { board };
            painter.rect_filled(row_rect, 2.0, colour.gamma_multiply(0.35));
            if row == 1 {
                painter.rect_stroke(
                    row_rect,
                    2.0,
                    egui::Stroke::new(1.0, self.theme.accent()),
                    egui::StrokeKind::Inside,
                );
            }
        }
    }

    fn diagram_array(&self, painter: &egui::Painter, field: egui::Rect) {
        let cell = egui::vec2(field.width() * 0.36, field.height() * 0.36);
        for column in 0..2 {
            for row in 0..2 {
                let origin = egui::pos2(
                    field.left() + field.width() * 0.08 + column as f32 * (cell.x + 12.0),
                    field.top() + field.height() * 0.08 + row as f32 * (cell.y + 12.0),
                );
                let cell_rect = egui::Rect::from_min_size(origin, cell);
                painter.rect_filled(cell_rect, 2.0, self.theme.danger().gamma_multiply(0.25));
                painter.rect_stroke(
                    cell_rect,
                    2.0,
                    egui::Stroke::new(1.0, self.theme.text_secondary()),
                    egui::StrokeKind::Inside,
                );
            }
        }
        let seam = egui::Stroke::new(1.0, self.theme.warn());
        painter.line_segment(
            [
                egui::pos2(field.center().x, field.top() + 10.0),
                egui::pos2(field.center().x, field.top() + field.height() * 0.5),
            ],
            seam,
        );
        painter.line_segment(
            [
                egui::pos2(field.left() + 10.0, field.center().y),
                egui::pos2(field.left() + field.width() * 0.5, field.center().y),
            ],
            seam,
        );
    }

    fn diagram_paste(&self, painter: &egui::Painter, field: egui::Rect) {
        let copper = self.theme.danger();
        let accent = self.theme.accent();
        let base = egui::Rect::from_center_size(field.center(), field.size() * 0.62);
        painter.rect_stroke(
            base,
            2.0,
            egui::Stroke::new(1.0, copper),
            egui::StrokeKind::Inside,
        );
        for row in 0..2 {
            for column in 0..3 {
                let pad = egui::Rect::from_center_size(
                    egui::pos2(
                        base.left() + base.width() * (0.22 + 0.28 * column as f32),
                        base.top() + base.height() * (0.35 + 0.3 * row as f32),
                    ),
                    egui::vec2(26.0, 16.0),
                );
                painter.rect_filled(pad, 1.0, copper.gamma_multiply(0.5));
                painter.rect_stroke(
                    pad.expand(3.0),
                    1.0,
                    egui::Stroke::new(1.5, accent),
                    egui::StrokeKind::Outside,
                );
            }
        }
    }

    fn diagram_finding(&self, painter: &egui::Painter, field: egui::Rect) {
        let outline = egui::Rect::from_center_size(field.center(), field.size() * 0.66);
        painter.rect_stroke(
            outline,
            2.0,
            egui::Stroke::new(1.0, self.theme.text_secondary()),
            egui::StrokeKind::Inside,
        );
        let trace =
            egui::Rect::from_center_size(outline.center(), egui::vec2(outline.width() * 0.7, 6.0));
        painter.rect_filled(trace, 2.0, self.theme.danger().gamma_multiply(0.6));
        let mark = egui::pos2(outline.center().x + 20.0, outline.center().y - 22.0);
        painter.circle_stroke(mark, 10.0, egui::Stroke::new(1.5, self.theme.warn()));
        painter.text(
            mark,
            egui::Align2::CENTER_CENTER,
            "!",
            egui::FontId::monospace(12.0),
            self.theme.warn(),
        );
    }

    fn diagram_shapes(&self, painter: &egui::Painter, field: egui::Rect) {
        let copper = self.theme.danger();
        let y = field.center().y;
        let step = field.width() / 5.0;
        painter.circle_filled(egui::pos2(field.left() + step * 0.7, y), 14.0, copper);
        painter.rect_filled(
            egui::Rect::from_center_size(
                egui::pos2(field.left() + step * 1.8, y),
                egui::vec2(30.0, 14.0),
            ),
            2.0,
            copper,
        );
        painter.rect_filled(
            egui::Rect::from_center_size(
                egui::pos2(field.left() + step * 2.8, y),
                egui::vec2(30.0, 14.0),
            ),
            7.0,
            copper,
        );
        let points = (0..6)
            .map(|index| {
                let angle = std::f32::consts::TAU * index as f32 / 6.0;
                egui::pos2(
                    field.left() + step * 3.8 + 13.0 * angle.cos(),
                    y + 13.0 * angle.sin(),
                )
            })
            .collect::<Vec<_>>();
        painter.add(egui::Shape::closed_line(
            points,
            egui::Stroke::new(6.0, copper),
        ));
        painter.circle_stroke(
            egui::pos2(field.left() + step * 4.7, y),
            10.0,
            egui::Stroke::new(5.0, copper),
        );
    }

    fn diagram_files(&self, painter: &egui::Painter, field: egui::Rect) {
        let board = self.theme.text_secondary();
        let ink = self.theme.text();
        painter.rect_filled(
            egui::Rect::from_min_size(
                egui::pos2(field.left() + 20.0, field.top() + 18.0),
                egui::vec2(46.0, 30.0),
            ),
            2.0,
            self.theme.warn().gamma_multiply(0.4),
        );
        for row in 0..3 {
            let sheet = egui::Rect::from_min_size(
                egui::pos2(field.left() + 86.0, field.top() + 20.0 + row as f32 * 34.0),
                egui::vec2(64.0, 26.0),
            );
            painter.rect_filled(sheet, 2.0, board.gamma_multiply(0.25));
            painter.rect_stroke(
                sheet,
                2.0,
                egui::Stroke::new(1.0, board),
                egui::StrokeKind::Inside,
            );
            painter.line_segment(
                [
                    egui::pos2(sheet.left() + 8.0, sheet.center().y),
                    egui::pos2(sheet.right() - 8.0, sheet.center().y),
                ],
                egui::Stroke::new(1.0, ink.gamma_multiply(0.5)),
            );
        }
    }

    fn diagram_keys(&self, painter: &egui::Painter, field: egui::Rect) {
        let key = egui::Rect::from_center_size(field.center(), egui::vec2(96.0, 44.0));
        painter.rect_filled(key, 5.0, self.theme.text_secondary().gamma_multiply(0.3));
        painter.rect_stroke(
            key,
            5.0,
            egui::Stroke::new(1.0, self.theme.text_secondary()),
            egui::StrokeKind::Inside,
        );
        painter.text(
            key.center(),
            egui::Align2::CENTER_CENTER,
            "Ctrl+Z",
            egui::FontId::monospace(13.0),
            self.theme.text(),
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
    for &choice in matches {
        let selected = *topic == choice;
        if ui
            .add_sized(
                [160.0, 24.0],
                egui::Button::selectable(selected, localizer.tr(choice.title())),
            )
            .clicked()
        {
            *topic = choice;
        }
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
        assert_eq!(matching_topics(&en(), "paste"), vec![HelpTopic::Stencil]);
        // Undo is promised in two places, and the search says so.
        assert_eq!(
            matching_topics(&en(), "ctrl+z"),
            vec![HelpTopic::Cam, HelpTopic::Dfm]
        );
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
        assert!(harness.query_by_label("Paste and the stencil").is_some());
        assert!(harness.query_by_label("Keyboard").is_none());
    }

    #[test]
    fn nonsense_matches_nothing() {
        assert!(matching_topics(&en(), "qqqq").is_empty());
    }

    #[test]
    fn the_search_follows_the_interface_language() {
        let ru = Localizer::new("ru").unwrap();
        assert_eq!(matching_topics(&ru, "паста"), vec![HelpTopic::Stencil]);
    }
}
