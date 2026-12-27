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
//! Everything here writes straight into `Layout` or the shell fields, and the
//! shell still saves at the end of a frame when the layout differs from its
//! last saved copy. The footer's **Apply** is the explicit "done, keep this":
//! it writes the file at that moment, reports a failure instead of pretending
//! success, and stays enabled until the person presses it. Nothing that
//! discards settings fires on one click.

mod appearance;
mod cards;

#[cfg(test)]
pub(crate) use appearance::theme_menu;
mod editing;
mod files;
mod footer;
mod icon_grid;
mod interface;
mod performance;
mod ribbon_editor;
mod tools;

#[cfg(test)]
#[path = "tests.rs"]
mod tests;

use std::path::Path;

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
    const APPEARANCE_KEYS: &'static [&'static str] = &[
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
    ];

    const EDITING_KEYS: &'static [&'static str] = &[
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
        "prefs-snapping",
        "prefs-snap-grid",
        "prefs-snap-object",
        "prefs-grid-step",
        "prefs-shortcut-search",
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
    ];

    const FILES_KEYS: &'static [&'static str] = &[
        "prefs-recent-projects",
        "prefs-no-recent",
        "prefs-clear-recent",
        "prefs-remove-recent",
        "prefs-recent-count",
        "prefs-recent-count-hint",
        "prefs-folders",
        "prefs-project-folder",
        "prefs-project-folder-default",
        "prefs-project-folder-hint",
        "prefs-export-folder",
        "prefs-import-folder",
        "prefs-no-import-folder",
        "prefs-export-defaults",
        "prefs-export-defaults-hint",
        "prefs-autosave",
        "prefs-autosave-every",
        "prefs-autosave-keep",
        "prefs-autosave-hint",
        "prefs-autosave-latest",
        "prefs-autosave-none",
        "prefs-autosave-restore",
        "prefs-updates",
        "prefs-updates-enable",
        "prefs-updates-hint",
        "prefs-updates-available",
        "prefs-updates-current",
        "recovery-title",
        "recovery-subtitle",
        "recovery-status-set",
        "recovery-status-unset",
        "recovery-set",
        "recovery-change",
        "recovery-remove",
        "recovery-saved",
        "recovery-removed",
        "recovery-failed",
        "share-password",
        "share-confirm",
        "share-password-hint",
        "share-too-short",
        "share-mismatch",
    ];

    const PERFORMANCE_KEYS: &'static [&'static str] = &[
        "prefs-performance",
        "prefs-rendering",
        "view-vsync",
        "view-vsync-hint",
        "prefs-panel-cache",
        "prefs-panel-cache-hint",
        "prefs-render-scale",
        "prefs-render-scale-hint",
        "prefs-msaa",
        "prefs-msaa-off",
        "prefs-msaa-2x",
        "prefs-msaa-4x",
        "prefs-msaa-hint",
        "prefs-adapter",
        "prefs-adapter-hint",
        "prefs-gpu",
        "prefs-gpu-discrete",
        "prefs-gpu-integrated",
        "prefs-gpu-software",
        "prefs-gpu-restart",
        "prefs-frame",
        "prefs-frame-time",
        "prefs-frame-none",
        "prefs-fps",
        "prefs-objects",
        "prefs-drawn",
        "prefs-undo-depth",
    ];

    pub(crate) fn keys(self) -> &'static [&'static str] {
        match self {
            Self::Appearance => Self::APPEARANCE_KEYS,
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
                "prefs-icon-size",
                "icon-size-small",
                "icon-size-normal",
                "icon-size-large",
            ],
            Self::Editing => Self::EDITING_KEYS,
            Self::Tools => &["prefs-ribbon", "prefs-ribbon-hint", "prefs-ribbon-reset"],
            Self::Files => Self::FILES_KEYS,
            Self::Performance => Self::PERFORMANCE_KEYS,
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

/// A one-bit question: armed, answered or dropped.
///
/// The reset actions own one each, so asking never performs the action; only
/// [`Self::take`] at the confirming click may. A test can therefore prove the
/// first click is harmless.
#[derive(Debug, Default)]
pub(crate) struct Confirm {
    armed: bool,
}

impl Confirm {
    /// Arms the question without performing anything.
    pub(crate) fn ask(&mut self) {
        self.armed = true;
    }

    /// Whether the confirmation row is on screen.
    pub(crate) fn armed(&self) -> bool {
        self.armed
    }

    /// Drops the question.
    pub(crate) fn cancel(&mut self) {
        self.armed = false;
    }

    /// Consumes the answer: true only once, on the confirming click.
    pub(crate) fn take(&mut self) -> bool {
        std::mem::take(&mut self.armed)
    }
}

/// What the explicit Apply did.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum ApplyOutcome {
    /// Nothing differed from the applied copy, so nothing was written.
    Clean,
    /// The file was written at the given local `HH:MM`.
    Saved {
        /// The clock reading shown in the confirmation.
        at: String,
    },
    /// The write failed; the error is what the window reports.
    Failed(String),
}

impl ApplyOutcome {
    /// Whether the window should colour the note as success.
    pub(crate) fn ok(&self) -> bool {
        matches!(self, Self::Saved { .. })
    }

    /// Whether the outcome needs no further write, so closing is safe.
    pub(crate) fn closes(&self) -> bool {
        matches!(self, Self::Clean | Self::Saved { .. })
    }

    /// The sentence the window and the status line show, if any.
    pub(crate) fn text(&self, localizer: &Localizer) -> Option<String> {
        match self {
            Self::Clean => None,
            Self::Saved { at } => {
                Some(localizer.tr_args("prefs-apply-saved", &[("time", at.clone())]))
            }
            Self::Failed(error) => {
                Some(localizer.tr_args("prefs-apply-failed", &[("error", error.clone())]))
            }
        }
    }
}

/// Whether the footer's Apply is offered: a difference from the applied copy.
///
/// The applied copy is the layout at startup or at the last explicit Apply,
/// not the copy the frame's automatic save last wrote, so the button does not
/// disappear the moment an edit is auto-saved.
pub(crate) fn apply_enabled(layout: &Layout, applied: &Layout) -> bool {
    layout != applied
}

/// Writes `layout` now and moves the applied copy only when the write worked.
///
/// `now` is the Unix second the confirmation shows; it is an argument so the
/// clock text is testable. A failure leaves `applied` untouched, which keeps
/// Apply enabled and the change in memory.
pub(crate) fn apply_layout(
    layout: &Layout,
    applied: &mut Layout,
    path: &Path,
    now: u64,
) -> ApplyOutcome {
    if !apply_enabled(layout, applied) {
        return ApplyOutcome::Clean;
    }
    match layout.save_to(path) {
        Ok(()) => {
            *applied = layout.clone();
            ApplyOutcome::Saved {
                at: clock_hh_mm(now),
            }
        }
        Err(error) => ApplyOutcome::Failed(error),
    }
}

/// What **Apply & close** does: write when there is a difference, then close.
///
/// A clean layout closes without touching the file. A dirty one goes through
/// [`apply_layout`] and closes only when that write worked; a failure leaves
/// the window open with its error and the dirty marker, because nothing was
/// kept. The caller shows the outcome.
pub(crate) fn apply_and_close(
    layout: &Layout,
    applied: &mut Layout,
    path: &Path,
    now: u64,
) -> (ApplyOutcome, bool) {
    let outcome = apply_layout(layout, applied, path, now);
    let close = outcome.closes();
    (outcome, close)
}

/// The UTC `HH:MM` of a Unix second, for the save confirmation.
///
/// The layout file holds no clock of its own, and the confirmation is a short
/// "this moment" note; the status line's existing `Saved` wording carries the
/// meaning. Midnight wraps instead of showing a day.
pub(crate) fn clock_hh_mm(now: u64) -> String {
    let minutes = (now / 60) % (24 * 60);
    format!("{:02}:{:02}", minutes / 60, minutes % 60)
}

/// Replaces every setting with the defaults, in one place.
///
/// The caller is the confirmed "Reset all settings…" action; nothing else may
/// call it. The shell's mode is a workspace, not a preference, and the frame
/// writes it back on its own, so it is not part of this reset.
pub(crate) fn reset_settings(layout: &mut Layout) {
    *layout = Layout::default();
}

/// The last Apply's sentence and when it appeared.
///
/// The sentence is short-lived: [`Self::visible`] hides it after
/// [`footer::NOTE_SECONDS`], and the footer's row reserves no growing space for
/// it, so its departure never moves the reset action or the Apply buttons.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ApplyNote {
    /// The localised sentence.
    pub(crate) text: String,
    /// Whether it reports a success.
    pub(crate) ok: bool,
    /// The Unix second the sentence appeared.
    shown_at: u64,
}

impl ApplyNote {
    /// The sentence as it appeared at `now`.
    pub(crate) fn after(text: String, ok: bool, now: u64) -> Self {
        Self {
            text,
            ok,
            shown_at: now,
        }
    }

    /// Whether the sentence is still inside its few seconds.
    pub(crate) fn visible(&self, now: u64) -> bool {
        now.saturating_sub(self.shown_at) < footer::NOTE_SECONDS
    }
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
    /// What the shortcut list on the Editing page is filtered by.
    pub(crate) shortcuts_query: String,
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
    /// The last explicit Apply's sentence, success or failure.
    pub(crate) apply_note: Option<ApplyNote>,
    /// The question before "Reset all settings…".
    pub(crate) reset_all: Confirm,
    /// The question before resetting every mode's ribbon from the toolbar.
    pub(crate) reset_ribbon_all: Confirm,
    /// The per-mode ribbon reset question and its one-step undo.
    pub(crate) ribbon_reset: ribbon::RibbonReset,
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
    /// Opens Preferences and refreshes the recovery-password state it shows.
    pub(crate) fn open_preferences(&mut self) {
        self.preferences.open = true;
        self.files.recovery_password.clear();
        self.files.recovery_confirm.clear();
        self.files.recovery_set = etcharion_project::recovery_password_is_set();
    }

    /// Draws the window while `show_preferences` is set.
    pub(crate) fn preferences_window(&mut self, ctx: &egui::Context) {
        let screen = crate::window_area(&self.layout, ctx);
        let target = preferences_open_rect(size_input(&self.layout), screen);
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
            screen,
        );
        if self.layout.windows.get("preferences") != Some(&keep) {
            self.layout.windows.insert("preferences".to_owned(), keep);
        }
        // **Apply & close** clears `open` while the window is drawn; the
        // title bar's answer arrives through the local copy. Neither may undo
        // the other, so a close from either side stays closed.
        self.preferences.open = self.preferences.open && open;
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
        self.preferences_load_note(ui);
        let now = now_secs();
        self.expire_apply_note(now);
        let drawn = footer::footer(
            ui,
            &self.localizer,
            self.theme,
            footer::FooterState {
                dirty: apply_enabled(&self.layout, &self.applied),
                reset_armed: self.preferences.reset_all.armed(),
                note: self.preferences.apply_note.as_ref(),
                now,
            },
        );
        let actions = drawn.actions;
        if actions.cancel_reset {
            self.preferences.reset_all.cancel();
        }
        if actions.reset {
            self.reset_action();
        }
        if actions.close {
            // A clean layout closes without a write; a dirty one writes first
            // and only closes when that write worked.
            if self.apply_preferences() {
                self.preferences.open = false;
            }
        } else if actions.apply {
            self.apply_preferences();
        }
    }

    /// Asks the reset question, or performs it on the confirming click.
    fn reset_action(&mut self) {
        if self.preferences.reset_all.armed() {
            if self.preferences.reset_all.take() {
                self.reset_all_settings();
            }
        } else {
            self.preferences.reset_all.ask();
        }
    }

    /// Drops an Apply sentence after its few seconds, the status line included.
    ///
    /// The status line is only cleared while it still holds this sentence: a
    /// newer message written after Apply stays.
    fn expire_apply_note(&mut self, now: u64) {
        let Some(note) = &self.preferences.apply_note else {
            return;
        };
        if note.visible(now) {
            return;
        }
        let text = note.text.clone();
        self.preferences.apply_note = None;
        if self.saved.as_deref() == Some(text.as_str()) {
            self.saved = None;
        }
    }

    /// The notice that an unusable settings file was kept rather than lost.
    fn preferences_load_note(&mut self, ui: &mut egui::Ui) {
        let Some(note) = self.layout.load_note.clone() else {
            return;
        };
        ui.horizontal(|ui| {
            ui.label(
                egui::RichText::new(note.text(&self.localizer))
                    .size(10.5)
                    .color(self.theme.warn()),
            );
            if ui
                .small_button(self.localizer.tr("prefs-note-dismiss"))
                .clicked()
            {
                self.layout.load_note = None;
            }
        });
    }

    /// Writes the layout now; returns whether nothing is left unsaved.
    ///
    /// A clean layout returns true without touching the file. A write failure,
    /// or a missing configuration folder, returns false and is reported, so
    /// **Apply & close** stays open instead of closing over a lost change.
    fn apply_preferences(&mut self) -> bool {
        let Some(path) = crate::layout::config_path() else {
            let error = self.localizer.tr("prefs-apply-no-folder");
            self.report_apply(ApplyOutcome::Failed(error));
            return false;
        };
        let (outcome, closes) = apply_and_close(&self.layout, &mut self.applied, &path, now_secs());
        if outcome.ok() {
            self.layout_save.persisted = self.layout.clone();
        }
        self.report_apply(outcome);
        closes
    }

    /// Puts one Apply sentence in the window and on the status line.
    fn report_apply(&mut self, outcome: ApplyOutcome) {
        let Some(text) = outcome.text(&self.localizer) else {
            return;
        };
        self.saved = Some(text.clone());
        self.preferences.apply_note = Some(ApplyNote::after(text, outcome.ok(), now_secs()));
    }

    /// Resets every setting after the confirmation, theme included.
    fn reset_all_settings(&mut self) {
        reset_settings(&mut self.layout);
        self.theme = Theme::from_name(&self.layout.theme);
        self.preferences.apply_note = None;
        self.saved = Some(self.localizer.tr("prefs-reset-done"));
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
            egui::Label::new(egui::RichText::new(text).size(10.5).color(colour))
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
