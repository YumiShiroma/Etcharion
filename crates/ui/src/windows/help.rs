//! The Help window: walkthrough topics followed by a full reference.
//!
//! The centre is a list of topics on the left and the chosen page on the
//! right, with a search field that filters by the words a user would type. The
//! first sixteen topics walk through the work; the Reference group finishes
//! the guide with menus, commands, screens, windows, settings and every key.
//! Each
//! topic carries a small diagram drawn with the same painter as the board, so
//! the picture cannot go stale the way a screenshot does.

use crate::windows::help_blocks::{page, term_in_build};
use crate::windows::help_clips::HelpClip;
use crate::windows::help_topics;
use crate::windows::help_type::Guide;
use crate::windows::help_view::{
    HELP_OUTLINE_WIDTH, HELP_SIDEBAR_WIDTH, HELP_WINDOW, HELP_WINDOW_MAX, HELP_WINDOW_MIN,
    help_bar, help_line, help_outline, help_page_tracked, help_remembered, help_work_area,
    toolbar_search, topic_list_themed,
};
#[cfg(test)]
pub(crate) use crate::windows::help_view::{help_page, topic_list};
use crate::windows::topic_window::{RectForce, keep_window_rect, topic_content_height};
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
    pub(crate) fn group(self) -> &'static str {
        help_topics::facts(self).group
    }

    /// Title key.
    pub(crate) fn title(self) -> &'static str {
        help_topics::facts(self).title
    }

    /// One line saying what the page is for.
    pub(crate) fn intro(self) -> &'static str {
        help_topics::facts(self).intro
    }

    /// The words a search should match beyond the title.
    pub(crate) fn keywords(self) -> &'static str {
        help_topics::facts(self).keywords
    }

    /// The windows this page talks about, as (name key, purpose key).
    pub(crate) fn windows(self) -> &'static [(&'static str, &'static str)] {
        help_topics::facts(self).windows
    }
}

/// One clip's own playback clock.
#[derive(Clone, Copy)]
pub(crate) struct ClipClock {
    /// Elapsed clip time: advanced only while this clip plays.
    pub(crate) time: f32,
    /// The wall clock of the last frame, so a resume does not skip the pause.
    pub(crate) last_now: f32,
    /// Whether this clip alone is paused.
    pub(crate) paused: bool,
}

impl Default for ClipClock {
    /// Clips start stopped: the reader starts a recording deliberately, so a
    /// page full of clips does not decode every frame at once.
    fn default() -> Self {
        Self {
            time: 0.0,
            last_now: 0.0,
            paused: true,
        }
    }
}

/// The playback state of every clip in the window.
#[derive(Default)]
pub(crate) struct HelpClips {
    /// One independent clock per clip, keyed by its discriminant.
    pub(crate) clocks: std::collections::BTreeMap<usize, ClipClock>,
    /// Last decoded texture per recorded clip on the visible page.
    pub(crate) video_textures:
        std::collections::BTreeMap<usize, ((usize, usize), egui::TextureHandle)>,
    /// Sequential WebP animation decoders, kept per clip while its page is open.
    pub(crate) video_players:
        std::collections::BTreeMap<usize, crate::windows::help_clips::VideoPlayer>,
    /// The clip opened in the enlarged modal, with its step and step count.
    pub(crate) open_video: Option<(HelpClip, usize, usize)>,
}

impl HelpClips {
    /// Advances one clip to `wall_now`, never counting time spent paused.
    pub(crate) fn advance(&mut self, clip: HelpClip, wall_now: f32) {
        let clock = self.clocks.entry(clip as usize).or_default();
        let (time, last_now) = crate::windows::help_clips::advance_clip(
            clock.paused,
            clock.time,
            clock.last_now,
            wall_now,
        );
        clock.time = time;
        clock.last_now = last_now;
    }

    /// Where one clip is in its loop, from 0 to 1.
    pub(crate) fn phase(&self, clip: HelpClip, duration: f32) -> f32 {
        let clock = self
            .clocks
            .get(&(clip as usize))
            .copied()
            .unwrap_or_default();
        crate::windows::help_clips::clip_phase(clock.paused, clock.time, clock.time, duration)
    }

    pub(crate) fn is_paused(&self, clip: HelpClip) -> bool {
        self.clocks
            .get(&(clip as usize))
            .is_none_or(|clock| clock.paused)
    }

    pub(crate) fn set_paused(&mut self, clip: HelpClip, paused: bool) {
        self.clocks.entry(clip as usize).or_default().paused = paused;
    }

    pub(crate) fn toggle_paused(&mut self, clip: HelpClip) {
        let clock = self.clocks.entry(clip as usize).or_default();
        clock.paused = !clock.paused;
    }

    /// Drops decoded textures and animation decoders when the page changes.
    pub(crate) fn reset_video_cache(&mut self) {
        self.video_textures.clear();
        self.video_players.clear();
    }

    /// Closes the enlarged video and stops the clip it was playing.
    ///
    /// Collapsing from the full view returns to the card paused, so the small
    /// card does not keep moving on its own while the reader scrolls on.
    pub(crate) fn close_video(&mut self) {
        if let Some((clip, _, _)) = self.open_video.take() {
            self.set_paused(clip, true);
        }
    }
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
    /// Block to scroll to on the next page frame, set by the outline.
    pub(crate) scroll_to: Option<usize>,
    /// Block highlighted in the right-hand outline.
    pub(crate) active_block: usize,
}

impl HelpUi {
    /// Shows a topic and clears the search, as a fresh opening does.
    ///
    /// The reading language is not part of the page, so a topic change and a
    /// reopen keep it for the session.
    pub(crate) fn open_topic(&mut self, topic: HelpTopic) {
        self.topic = topic;
        self.query.clear();
        self.scroll_to = None;
        self.active_block = 0;
        self.clips.close_video();
        self.clips.reset_video_cache();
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

    /// The help window: topics on the left, the reading column and its outline.
    pub(crate) fn help_window(&mut self, ctx: &egui::Context) {
        let mut open = self.menus.show_help;
        let mut to_shortcuts = false;
        // A save still holding an old Help default follows the new wider
        // window; any rectangle the owner chose is kept.
        let remembered = self
            .layout
            .windows
            .get("help")
            .copied()
            .and_then(help_remembered);
        let screen = ctx.content_rect();
        let ribbon_bottom = self.layout.visible_rect(screen).min.y;
        let work = help_work_area(screen, ribbon_bottom);
        let rect = HELP_WINDOW.open_rect(remembered, work);
        let forcing = self.ui.help.rect_force.step(open, rect);
        let content_h = topic_content_height(rect.size());
        let mut window = window_above_chrome(self.localizer.tr("action-help"))
            .id(egui::Id::new(("floating-window", "help")))
            .resizable(true)
            .default_rect(rect)
            .min_size(HELP_WINDOW_MIN)
            .max_size(HELP_WINDOW_MAX)
            .open(&mut open);
        if forcing {
            window = window.fixed_pos(rect.min).fixed_size(rect.size());
        }
        let shown = window.show(ctx, |ui| {
            ui.set_min_height(content_h);
            ui.set_max_height(content_h);
            let (bar_rect, _) = ui
                .allocate_exact_size(egui::vec2(ui.available_width(), 46.0), egui::Sense::hover());
            to_shortcuts = self.help_toolbar(ui, bar_rect);
            let matches = self.help_matches();
            if matches.is_empty() {
                self.help_empty_state(ui);
                return;
            }
            if !matches.contains(&self.ui.help.topic) {
                self.ui.help.topic = matches[0];
                self.ui.help.active_block = 0;
                self.ui.help.scroll_to = None;
                self.ui.help.clips.close_video();
                self.ui.help.clips.reset_video_cache();
            }
            let body_h = ui.available_height().max(120.0);
            let (body_rect, _) = ui.allocate_exact_size(
                egui::vec2(ui.available_width(), body_h),
                egui::Sense::hover(),
            );
            self.help_columns(ui, body_rect, &matches);
        });
        if to_shortcuts {
            open = false;
            self.menus.show_shortcuts = true;
        }
        if open {
            let HelpUi { clips, reading, .. } = &mut self.ui.help;
            let localizer = reading.as_ref().unwrap_or(&self.localizer);
            crate::windows::help_view::help_video_overlay(ctx, clips, self.theme, localizer);
        } else {
            self.ui.help.clips.close_video();
        }
        let keep = keep_window_rect(
            &mut self.ui.help.rect_force,
            HELP_WINDOW,
            window_rect(&shown),
            rect,
            forcing,
            work,
        );
        if self.layout.windows.get("help") != Some(&keep) {
            self.layout.windows.insert("help".to_owned(), keep);
        }
        self.menus.show_help = open;
    }

    /// The fixed top bar: search, reading language and the shortcuts button.
    fn help_toolbar(&mut self, ui: &mut egui::Ui, bar_rect: egui::Rect) -> bool {
        ui.painter()
            .rect_filled(bar_rect, 0.0, help_bar(self.theme));
        ui.painter().hline(
            bar_rect.x_range(),
            bar_rect.bottom(),
            egui::Stroke::new(1.0, help_line(self.theme)),
        );
        let mut row = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(bar_rect.shrink2(egui::vec2(14.0, 0.0)))
                .layout(egui::Layout::left_to_right(egui::Align::Center)),
        );
        row.spacing_mut().item_spacing.x = 9.0;
        let hint = self.ui.help.localizer(&self.localizer).tr("help-search");
        toolbar_search(&mut row, &mut self.ui.help.query, &hint, self.theme);
        let current = self.ui.help.reading_language(&self.localizer);
        let chosen_language = egui::Frame::NONE
            .fill(self.theme.field())
            .stroke(egui::Stroke::new(1.0, self.theme.panel_stroke()))
            .corner_radius(7)
            .inner_margin(egui::Margin::symmetric(3, 2))
            .show(&mut row, |ui| {
                ui.spacing_mut().item_spacing.x = 1.0;
                ui.spacing_mut().interact_size.y = 22.0;
                language::language_chips(ui, &current)
            })
            .inner;
        if let Some(chosen) = chosen_language {
            self.ui.help.read_in(Some(chosen), &self.localizer);
        }
        let shortcuts = self.ui.help.localizer(&self.localizer).tr("help-shortcuts");
        let keys_label = format!("{shortcuts}    Shift+F1");
        let mut clicked_keys = false;
        row.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let button = egui::Button::new(
                egui::RichText::new(keys_label)
                    .size(10.5)
                    .color(self.theme.text_secondary()),
            )
            .fill(self.theme.row_alt())
            .stroke(egui::Stroke::new(1.0, help_line(self.theme)))
            .corner_radius(7)
            .min_size(egui::vec2(0.0, 29.0));
            if ui.add(button).clicked() {
                clicked_keys = true;
            }
        });
        clicked_keys
    }

    /// The empty state after a search with no matching topic.
    fn help_empty_state(&mut self, ui: &mut egui::Ui) {
        let guide = self.ui.help.localizer(&self.localizer);
        let title = guide.tr("help-no-match");
        let body = guide.tr("help-no-match-body");
        let action = guide.tr("help-clear-search");
        let height = ui.available_height().max(140.0);
        let cleared =
            crate::ui_kit::empty_state(ui, self.theme, &title, &body, height, Some(&action));
        if cleared {
            self.ui.help.query.clear();
        }
    }

    /// The three columns inside the body: topic rail, page and outline.
    fn help_columns(&mut self, ui: &mut egui::Ui, body_rect: egui::Rect, matches: &[HelpTopic]) {
        let body_h = body_rect.height();
        let left_rect =
            egui::Rect::from_min_size(body_rect.min, egui::vec2(HELP_SIDEBAR_WIDTH, body_h));
        let right_rect = egui::Rect::from_min_size(
            egui::pos2(body_rect.right() - HELP_OUTLINE_WIDTH, body_rect.top()),
            egui::vec2(HELP_OUTLINE_WIDTH, body_h),
        );
        let center_rect = egui::Rect::from_min_max(
            egui::pos2(left_rect.right() + 1.0, body_rect.top()),
            egui::pos2(right_rect.left() - 1.0, body_rect.bottom()),
        );
        let line = help_line(self.theme);
        ui.painter().rect_filled(left_rect, 0.0, self.theme.field());
        self.help_topic_rail(ui, left_rect, body_h, matches);
        self.help_center_rail(ui, center_rect, body_h);
        self.help_outline_rail(ui, right_rect);
        ui.painter().vline(
            left_rect.right(),
            body_rect.y_range(),
            egui::Stroke::new(1.0, line),
        );
        ui.painter().vline(
            right_rect.left(),
            body_rect.y_range(),
            egui::Stroke::new(1.0, line),
        );
    }

    /// The scrollable topic list on the left.
    fn help_topic_rail(
        &mut self,
        ui: &mut egui::Ui,
        left_rect: egui::Rect,
        body_h: f32,
        matches: &[HelpTopic],
    ) {
        let before_topic = self.ui.help.topic;
        let mut side = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(left_rect)
                .layout(egui::Layout::top_down(egui::Align::Min)),
        );
        side.set_clip_rect(left_rect);
        side.set_width(left_rect.width());
        let reading = self.ui.help.reading.as_ref().unwrap_or(&self.localizer);
        egui::ScrollArea::vertical()
            .id_salt("help-topics")
            .max_height(body_h)
            .auto_shrink([false, false])
            .show(&mut side, |ui| {
                ui.set_width(left_rect.width());
                topic_list_themed(ui, &mut self.ui.help.topic, matches, reading, self.theme);
            });
        if self.ui.help.topic != before_topic {
            self.ui.help.active_block = 0;
            self.ui.help.scroll_to = None;
            self.ui.help.clips.close_video();
            self.ui.help.clips.reset_video_cache();
        }
    }

    /// The reading column in the centre.
    fn help_center_rail(&mut self, ui: &mut egui::Ui, center_rect: egui::Rect, body_h: f32) {
        let mut center = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(center_rect)
                .layout(egui::Layout::top_down(egui::Align::Min)),
        );
        center.set_clip_rect(center_rect);
        self.help_body(&mut center, body_h);
    }

    /// The right-hand outline rail; a click scrolls the page to its block.
    fn help_outline_rail(&mut self, ui: &mut egui::Ui, right_rect: egui::Rect) {
        let mut right = ui.new_child(egui::UiBuilder::new().max_rect(right_rect));
        right.set_clip_rect(right_rect);
        let active = self.ui.help.active_block;
        let reading = self.ui.help.reading.as_ref().unwrap_or(&self.localizer);
        let clicked = help_outline(&mut right, self.ui.help.topic, active, reading, self.theme);
        if let Some(block) = clicked {
            self.ui.help.active_block = block;
            self.ui.help.scroll_to = Some(block);
        }
    }

    /// The topics the search leaves in the list, in the reading language.
    fn help_matches(&self) -> Vec<HelpTopic> {
        matching_topics(self.ui.help.localizer(&self.localizer), &self.ui.help.query)
    }

    /// The selected page, scrolling inside a fixed viewport.
    fn help_body(&mut self, ui: &mut egui::Ui, height: f32) {
        let topic = self.ui.help.topic;
        let now = ui.input(|input| input.time) as f32;
        let on_screen = self.menus.show_help && topic == self.ui.help.topic;
        egui::ScrollArea::vertical()
            .id_salt(("help-body", topic as usize))
            .max_height(height)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                let available = ui.available_width();
                let content_w = (available - 48.0).clamp(120.0, crate::windows::help_type::MEASURE);
                let pad = ((available - content_w) / 2.0).max(0.0);
                ui.add_space(21.0);
                ui.horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing.x = 0.0;
                    ui.add_space(pad);
                    ui.vertical(|ui| {
                        ui.set_width(content_w);
                        let help = self.ui.help.reading.as_ref().unwrap_or(&self.localizer);
                        let guide = Guide {
                            help,
                            interface: &self.localizer,
                        };
                        help_page_tracked(
                            ui,
                            topic,
                            guide,
                            self.theme,
                            &mut self.ui.help.clips,
                            on_screen,
                            now,
                            &mut self.ui.help.scroll_to,
                        );
                        if topic == HelpTopic::Keys {
                            ui.add_space(8.0);
                            let hint = self.ui.help.localizer(&self.localizer).tr("help-keys-hint");
                            ui.weak(hint);
                        }
                    });
                });
                ui.add_space(28.0);
            });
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
#[path = "help_style_tests.rs"]
mod style_tests;

#[cfg(test)]
#[path = "help_reference_tests.rs"]
mod reference_tests;
