//! The Help window: walkthrough topics followed by a full reference.
//!
//! The centre is a list of topics on the left and the chosen page on the
//! right, with a search field that filters by the words a user would type. The
//! first sixteen topics walk through the work; the Reference group finishes
//! the guide with menus, commands, screens, windows, settings and every key.
//! Each
//! topic carries a small diagram drawn with the same painter as the board, so
//! the picture cannot go stale the way a screenshot does.

use crate::windows::help_blocks::{Block, page, term_in_build};
use crate::windows::help_clips::draw_help_clip;
use crate::windows::help_topics;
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
///
/// The discriminant is the topic's row in `help_topics::TOPICS`, so the table
/// is looked up without a second `match`.
#[repr(usize)]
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
    /// Reference page: ref-menu-file.
    RefMenuFile,
    /// Reference page: ref-menu-tools.
    RefMenuTools,
    /// Reference page: ref-menu-view.
    RefMenuView,
    /// Reference page: ref-menu-help.
    RefMenuHelp,
    /// Reference page: ref-ribbon-file.
    RefRibbonFile,
    /// Reference page: ref-ribbon-draw.
    RefRibbonDraw,
    /// Reference page: ref-ribbon-dfm.
    RefRibbonDfm,
    /// Reference page: ref-ribbon-modes.
    RefRibbonModes,
    /// Reference page: ref-screen-shell.
    RefScreenShell,
    /// Reference page: ref-screen-cam.
    RefScreenCam,
    /// Reference page: ref-screen-dfm.
    RefScreenDfm,
    /// Reference page: ref-screen-panel.
    RefScreenPanel,
    /// Reference page: ref-screen-stencil.
    RefScreenStencil,
    /// Reference page: ref-screen-dock.
    RefScreenDock,
    /// Reference page: ref-screen-dock-other.
    RefScreenDockOther,
    /// Reference page: ref-screen-cards.
    RefScreenCards,
    /// Reference page: ref-win-open-save.
    RefWinOpenSave,
    /// Reference page: ref-win-import.
    RefWinImport,
    /// Reference page: ref-win-export.
    RefWinExport,
    /// Reference page: ref-win-print.
    RefWinPrint,
    /// Reference page: ref-win-reports.
    RefWinReports,
    /// Reference page: ref-win-problem.
    RefWinProblem,
    /// Reference page: ref-win-dfm.
    RefWinDfm,
    /// Reference page: ref-win-film.
    RefWinFilm,
    /// Reference page: ref-win-app.
    RefWinApp,
    /// Reference page: ref-win-select.
    RefWinSelect,
    /// Reference page: ref-win-repair.
    RefWinRepair,
    /// Reference page: ref-win-apertures.
    RefWinApertures,
    /// Reference page: ref-win-stencil.
    RefWinStencil,
    /// Reference page: ref-win-datum.
    RefWinDatum,
    /// Reference page: ref-settings-cards.
    RefSettingsCards,
    /// Reference page: ref-settings-editing.
    RefSettingsEditing,
    /// Reference page: ref-settings-files.
    RefSettingsFiles,
    /// Reference page: ref-settings-performance.
    RefSettingsPerformance,
    /// Reference page: ref-keys-file-view.
    RefKeysFileView,
    /// Reference page: ref-keys-tools-edit.
    RefKeysToolsEdit,
    /// Reference page: ref-keys-windows.
    RefKeysWindows,
}
impl HelpTopic {
    /// Every topic, in reading order.
    pub(crate) const ALL: [Self; 53] = [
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
        Self::RefMenuFile,
        Self::RefMenuTools,
        Self::RefMenuView,
        Self::RefMenuHelp,
        Self::RefRibbonFile,
        Self::RefRibbonDraw,
        Self::RefRibbonDfm,
        Self::RefRibbonModes,
        Self::RefScreenShell,
        Self::RefScreenCam,
        Self::RefScreenDfm,
        Self::RefScreenPanel,
        Self::RefScreenStencil,
        Self::RefScreenDock,
        Self::RefScreenDockOther,
        Self::RefScreenCards,
        Self::RefWinOpenSave,
        Self::RefWinImport,
        Self::RefWinExport,
        Self::RefWinPrint,
        Self::RefWinReports,
        Self::RefWinProblem,
        Self::RefWinDfm,
        Self::RefWinFilm,
        Self::RefWinApp,
        Self::RefWinSelect,
        Self::RefWinRepair,
        Self::RefWinApertures,
        Self::RefWinStencil,
        Self::RefWinDatum,
        Self::RefSettingsCards,
        Self::RefSettingsEditing,
        Self::RefSettingsFiles,
        Self::RefSettingsPerformance,
        Self::RefKeysFileView,
        Self::RefKeysToolsEdit,
        Self::RefKeysWindows,
    ];

    /// The group heading above the topic in the list.
    fn group(self) -> &'static str {
        help_topics::facts(self).group
    }

    /// Title key.
    fn title(self) -> &'static str {
        help_topics::facts(self).title
    }

    /// One line saying what the page is for.
    fn intro(self) -> &'static str {
        help_topics::facts(self).intro
    }

    /// The words a search should match beyond the title.
    fn keywords(self) -> &'static str {
        help_topics::facts(self).keywords
    }

    /// The windows this page talks about, as (name key, purpose key).
    fn windows(self) -> &'static [(&'static str, &'static str)] {
        help_topics::facts(self).windows
    }
}

/// The animation state of the clips on the page.
#[derive(Default)]
pub(crate) struct HelpClips {
    /// Stops every clip and the still diagram in the window.
    pub(crate) paused: bool,
    /// Elapsed clip time: advanced only while the clips run.
    pub(crate) time: f32,
    /// The wall clock of the last frame, so a resume does not skip the pause.
    pub(crate) last_now: f32,
}

/// Help window state: the search, the open topic, the rect force and the reading
/// language.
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
    /// The language chosen with the chips; `None` follows the interface.
    pub(crate) language: Option<String>,
    /// The localiser for `language`, built once when the choice changes.
    pub(crate) reading: Option<Localizer>,
}

impl HelpUi {
    /// Shows a topic and clears the search, as a fresh opening does.
    ///
    /// The reading language is not part of the page, so a topic change and a
    /// reopen keep it for the session.
    pub(crate) fn open_topic(&mut self, topic: HelpTopic) {
        self.topic = topic;
        self.query.clear();
    }

    /// Reads in `code`, or follows the interface again when it is `None`.
    pub(crate) fn read_in(&mut self, code: Option<&str>, interface: &Localizer) {
        let current = interface.language().to_string();
        let chosen = code.filter(|code| current != *code);
        let reading = chosen.and_then(|code| Localizer::new(code).ok());
        self.language = reading.as_ref().and_then(|_| chosen.map(str::to_owned));
        self.reading = reading;
    }

    /// The language the page is drawn in, as a code.
    pub(crate) fn reading_language(&self, interface: &Localizer) -> String {
        self.reading.as_ref().map_or_else(
            || interface.language().to_string(),
            |reading| reading.language().to_string(),
        )
    }

    /// The localiser the page is drawn with.
    pub(crate) fn localizer<'a>(&'a self, interface: &'a Localizer) -> &'a Localizer {
        self.reading.as_ref().unwrap_or(interface)
    }
}

impl Shell {
    /// Opens Help on a topic, from a panel link or a menu.
    pub(crate) fn open_help(&mut self, topic: HelpTopic) {
        self.ui.help.open_topic(topic);
        self.menus.show_help = true;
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
        let mut to_shortcuts = false;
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
        let hint = self.ui.help.localizer(&self.localizer).tr("help-search");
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
                // The chips choose the guide's reading language, not the
                // program's: a page read in the other language is one click
                // away and the interface, the ribbon and the title stay put.
                let current = self.ui.help.reading_language(&self.localizer);
                if let Some(chosen) = language::language_chips(ui, &current) {
                    self.ui.help.read_in(Some(chosen), &self.localizer);
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let shortcuts = self.ui.help.localizer(&self.localizer).tr("help-shortcuts");
                    if ui.button(format!("{shortcuts}  Shift+F1")).clicked() {
                        to_shortcuts = true;
                    }
                });
            });
            ui.add_space(6.0);
            let matches = self.help_matches();
            if matches.is_empty() {
                let guide = self.ui.help.localizer(&self.localizer);
                let title = guide.tr("help-no-match");
                let body = guide.tr("help-no-match-body");
                let action = guide.tr("help-clear-search");
                let height = ui.available_height().max(140.0);
                let cleared = crate::ui_kit::empty_state(
                    ui,
                    self.theme,
                    &title,
                    &body,
                    height,
                    Some(&action),
                );
                if cleared {
                    self.ui.help.query.clear();
                }
                return;
            }
            // The topic on screen has to be one of the matches, or the
            // right column would show a page the list no longer offers.
            if !matches.contains(&self.ui.help.topic) {
                self.ui.help.topic = matches[0];
            }
            ui.horizontal_top(|ui| {
                topic_list_column(ui, "help-topics", pane_h, |ui| {
                    let reading = self.ui.help.reading.as_ref().unwrap_or(&self.localizer);
                    topic_list(ui, &mut self.ui.help.topic, &matches, reading);
                });
                ui.separator();
                ui.vertical(|ui| self.help_body(ui, pane_h));
            });
        });
        if to_shortcuts {
            open = false;
            self.menus.show_shortcuts = true;
        }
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

    /// The topics the search leaves in the list, in the reading language.
    fn help_matches(&self) -> Vec<HelpTopic> {
        matching_topics(self.ui.help.localizer(&self.localizer), &self.ui.help.query)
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
        {
            let clips = &mut self.ui.help.clips;
            let (time, last_now) = crate::windows::help_clips::advance_clip(
                clips.paused,
                clips.time,
                clips.last_now,
                now,
            );
            clips.time = time;
            clips.last_now = last_now;
        }
        let clip_time = self.ui.help.clips.time;
        let on_screen = self.menus.show_help && topic == self.ui.help.topic;
        egui::ScrollArea::vertical()
            .id_salt("help-body")
            .max_height(height)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.set_max_width(ui.available_width());
                let help = self.ui.help.reading.as_ref().unwrap_or(&self.localizer);
                let guide = Guide {
                    help,
                    interface: &self.localizer,
                };
                help_page(
                    ui,
                    topic,
                    guide,
                    self.theme,
                    &mut self.ui.help.clips,
                    on_screen,
                    clip_time,
                );
                if topic == HelpTopic::Keys {
                    ui.add_space(BLOCK_GAP);
                    let hint = self.ui.help.localizer(&self.localizer).tr("help-keys-hint");
                    ui.weak(hint);
                }
            });
    }
}

/// One page of the guide: the heading, the blocks, the check line and the terms.
///
/// A free function so the layout is testable at a chosen width without a shell
/// or a GPU. A clip is drawn under the block it explains, so the picture and the
/// words that describe it are never separated. Every block takes its role from
/// [`help_type`], so two pages with different amounts of text still share one
/// column, one line height and one rhythm.
pub(crate) fn help_page(
    ui: &mut egui::Ui,
    topic: HelpTopic,
    guide: Guide<'_>,
    theme: Theme,
    clips: &mut HelpClips,
    on_screen: bool,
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
    let page = page(topic);
    for block in page.blocks {
        help_block(ui, guide, theme, block, clips, on_screen, now);
    }
    if let Some(check) = page.check {
        ui.add_space(SECTION_GAP);
        let label = guide.help.tr("help-check-label");
        guide.block(ui, &label, CHECK_LABEL, theme.ok(), theme.accent());
        let text = guide.help.tr(check);
        guide.block(ui, &text, CHECK, theme.text_secondary(), theme.accent());
    }
    help_glossary(ui, guide, theme, page.glossary);
    help_windows(ui, topic, guide, theme);
}

/// One block: its heading, the lead paragraph, the numbered steps and the
/// clips of the gestures those steps describe, each under the list.
fn help_block(
    ui: &mut egui::Ui,
    guide: Guide<'_>,
    theme: Theme,
    block: &Block,
    clips: &mut HelpClips,
    on_screen: bool,
    now: f32,
) {
    ui.add_space(SECTION_GAP);
    let title = guide.help.tr(block.title);
    guide.block(ui, &title, HEADING, theme.accent(), theme.accent());
    let lead = guide.help.tr(block.lead);
    guide.block(ui, &lead, BODY, theme.text_secondary(), theme.accent());
    for (index, key) in block.steps.iter().enumerate() {
        ui.horizontal_top(|ui| {
            guide.step_number(ui, index, theme.accent());
            let text = guide.help.tr(key);
            guide.paint(ui, &text, STEP, theme.text(), theme.accent());
        });
        ui.add_space(BLOCK_GAP);
    }
    for (clip, step) in block.clips {
        ui.add_space(BLOCK_GAP);
        draw_help_clip(
            ui,
            *clip,
            *step,
            block.steps.len(),
            now,
            &mut clips.paused,
            on_screen,
            clips.time,
            theme,
            guide.help,
        );
    }
}

/// The terms a page carries, as a compact two-column list at its foot.
///
/// A concept that is one line in the program is one row here, not a heading
/// with a paragraph under it.
fn help_glossary(
    ui: &mut egui::Ui,
    guide: Guide<'_>,
    theme: Theme,
    glossary: &[(&'static str, &'static str)],
) {
    if glossary.is_empty() {
        return;
    }
    ui.add_space(SECTION_GAP);
    ui.separator();
    ui.add_space(BLOCK_GAP);
    let heading = guide.help.tr("help-terms").to_uppercase();
    guide.block(
        ui,
        &heading,
        CHECK_LABEL,
        theme.text_tertiary(),
        theme.accent(),
    );
    egui::Grid::new("help-glossary")
        .num_columns(2)
        .min_col_width(132.0)
        .spacing([10.0, 4.0])
        .show(ui, |ui| {
            for (word, meaning) in glossary {
                if !term_in_build(word) {
                    continue;
                }
                let word = guide.help.tr(word);
                guide.paint(ui, &word, TERM, theme.text(), theme.accent());
                let meaning = guide.help.tr(meaning);
                guide.paint(
                    ui,
                    &meaning,
                    MEANING,
                    theme.text_secondary(),
                    theme.accent(),
                );
                ui.end_row();
            }
        });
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
/// section's body still finds its topic, in the guide's reading language. A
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
    let page = page(topic);
    for block in page.blocks {
        let keys = std::iter::once(block.title)
            .chain(std::iter::once(block.lead))
            .chain(block.steps.iter().copied());
        for key in keys {
            text.push_str(&localizer.tr(key));
            text.push(' ');
        }
    }
    for (word, meaning) in page.glossary {
        if !term_in_build(word) {
            continue;
        }
        for key in [*word, *meaning] {
            text.push_str(&localizer.tr(key));
            text.push(' ');
        }
    }
    if let Some(check) = page.check {
        text.push_str(&localizer.tr(check));
        text.push(' ');
    }
    text.to_lowercase()
}

#[cfg(test)]
#[path = "help_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "help_reference_tests.rs"]
mod reference_tests;
