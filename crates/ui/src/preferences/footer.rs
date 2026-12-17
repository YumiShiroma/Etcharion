//! The Preferences footer: the reset action on the left, the two Apply
//! buttons on the right, and the last Apply's sentence between them.
//!
//! The footer is one row with three zones. The reset action is anchored to the
//! left edge and the buttons to the right edge, so neither moves when the
//! sentence appears or goes away. The sentence sits in the space between them,
//! next to a separator, in a slot bounded by the row: it is elided to that slot
//! instead of widening the window or pushing a button off. A row too narrow for
//! any sentence leaves it to the shell's status line, which already carries the
//! same text, and draws the buttons alone.
//!
//! A confirmation is short-lived. [`ApplyNote::visible`] expires it after
//! [`NOTE_SECONDS`]; the reset and Apply buttons keep their positions through
//! the disappearance because the row never grew or shrank to hold the note.

use crate::*;

use super::ApplyNote;

/// The footer row's height, the same 26 points as the Apply buttons.
pub(super) const FOOTER_ROW_H: f32 = 26.0;
/// Width the **Apply** button reserves.
pub(super) const APPLY_W: f32 = 92.0;
/// Width **Apply & close** reserves.
pub(super) const APPLY_CLOSE_W: f32 = 104.0;
/// Narrowest sentence slot worth drawing; below it the status line has it.
pub(super) const NOTE_MIN_W: f32 = 64.0;
/// Points the footer needs under the card grid: the gap, the separator and the
/// row. The grid subtracts this so the row cannot be clipped by the window.
pub(super) const FOOTER_RESERVE: f32 = 44.0;
/// Seconds an Apply sentence stays in the footer and on the status line.
pub(super) const NOTE_SECONDS: u64 = 6;

/// What the footer was told: the applied copy differs, the reset asked, and
/// the sentence the last Apply left.
pub(super) struct FooterState<'a> {
    /// Whether the layout differs from the applied copy.
    pub(super) dirty: bool,
    /// Whether the reset action is waiting for its answer.
    pub(super) reset_armed: bool,
    /// The last Apply's sentence, already localised.
    pub(super) note: Option<&'a ApplyNote>,
    /// The Unix second this frame draws with, so a note can expire.
    pub(super) now: u64,
}

/// What the person pressed in the footer.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct FooterActions {
    /// **Reset all settings…**: asks, or confirms when already armed.
    pub(super) reset: bool,
    /// The reset answer was declined.
    pub(super) cancel_reset: bool,
    /// **Apply** was pressed.
    pub(super) apply: bool,
    /// **Apply & close** was pressed.
    pub(super) close: bool,
}

/// What the footer drew, so a test can compare the zones instead of guessing
/// them from accessibility nodes.
#[derive(Clone, Copy, Debug)]
pub(super) struct FooterDrawn {
    /// What the person pressed.
    pub(super) actions: FooterActions,
    /// The reset action's rectangle.
    pub(super) reset: egui::Rect,
    /// The sentence's slot, when the row had room for one.
    pub(super) note: Option<egui::Rect>,
    /// **Apply & close**.
    pub(super) close: egui::Rect,
    /// **Apply**.
    pub(super) apply: egui::Rect,
}

impl FooterDrawn {
    fn empty(actions: FooterActions) -> Self {
        Self {
            actions,
            reset: egui::Rect::NOTHING,
            note: None,
            close: egui::Rect::NOTHING,
            apply: egui::Rect::NOTHING,
        }
    }
}

/// Draws the one footer row and reports what was pressed.
///
/// Nothing here writes a setting; the caller owns every action, as the reset
/// question needs the first click to be harmless.
pub(super) fn footer(
    ui: &mut egui::Ui,
    localizer: &Localizer,
    theme: Theme,
    state: FooterState<'_>,
) -> FooterDrawn {
    let mut drawn = FooterDrawn::empty(FooterActions::default());
    ui.horizontal(|ui| {
        drawn.reset = footer_reset(ui, localizer, theme, state.reset_armed, &mut drawn.actions);
        drawn.note = footer_note(ui, theme, state.note, state.now);
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let (close, apply) =
                footer_apply(ui, localizer, theme, state.dirty, &mut drawn.actions);
            drawn.close = close.rect;
            drawn.apply = apply.rect;
        });
    });
    drawn
}

/// The width the sentence may take in a row with `available` left after the
/// reset zone.
///
/// The two buttons and the separator keep their own space, so a sentence can
/// only ever use what remains. Below [`NOTE_MIN_W`] there is no honest slot and
/// the status line carries the sentence instead.
pub(super) fn note_slot(available: f32, spacing: f32) -> f32 {
    (available - (APPLY_CLOSE_W + APPLY_W + spacing) - 2.0 * spacing).max(0.0)
}

/// The left zone: the reset button, or its question and answer.
///
/// Returns the first control's rectangle, which starts the row.
fn footer_reset(
    ui: &mut egui::Ui,
    localizer: &Localizer,
    theme: Theme,
    armed: bool,
    actions: &mut FooterActions,
) -> egui::Rect {
    if armed {
        let question = ui.label(
            egui::RichText::new(localizer.tr("prefs-reset-all-confirm"))
                .size(10.5)
                .color(theme.warn()),
        );
        let rect = question.rect;
        // The sentence that used to take a second row: as hover text it cannot
        // collide with the row and the footer stays one line.
        question.on_hover_text(localizer.tr("prefs-reset-all-lost"));
        if ui.small_button(localizer.tr("action-reset")).clicked() {
            actions.reset = true;
        }
        if ui.small_button(localizer.tr("cancel")).clicked() {
            actions.cancel_reset = true;
        }
        rect
    } else {
        let response = ui.button(localizer.tr("prefs-reset-all"));
        if response.clicked() {
            actions.reset = true;
        }
        response.rect
    }
}

/// The middle zone: one separator and the sentence, elided to what is left.
fn footer_note(
    ui: &mut egui::Ui,
    theme: Theme,
    note: Option<&ApplyNote>,
    now: u64,
) -> Option<egui::Rect> {
    let note = note.filter(|note| note.visible(now))?;
    let spacing = ui.spacing().item_spacing.x;
    let width = note_slot(ui.available_width(), spacing);
    if width < NOTE_MIN_W {
        // No room between the reset action and the buttons; the shell's status
        // line already shows this sentence.
        return None;
    }
    ui.separator();
    let slot = ui.allocate_ui_with_layout(
        egui::vec2(width, FOOTER_ROW_H),
        egui::Layout::left_to_right(egui::Align::Center),
        |ui| {
            ui.set_max_width(width);
            ui.add(
                egui::Label::new(
                    egui::RichText::new(&note.text)
                        .size(10.5)
                        .color(if note.ok { theme.ok() } else { theme.danger() }),
                )
                .truncate()
                .selectable(false),
            );
        },
    );
    Some(slot.response.rect)
}

/// The right zone: **Apply & close** then **Apply**, both right-aligned.
///
/// **Apply & close** is a close action that saves when there is something to
/// save, so it is always enabled. Plain **Apply** is the write action, and it
/// is offered only while the applied copy differs.
fn footer_apply(
    ui: &mut egui::Ui,
    localizer: &Localizer,
    theme: Theme,
    dirty: bool,
    actions: &mut FooterActions,
) -> (egui::Response, egui::Response) {
    // Apply is the primary action: soft amber and the accent ink while there is
    // something to write, matching the primary button of every other dialog. A
    // disabled Apply stays on the same surface so it does not advertise a write
    // that cannot happen.
    let ink = if dirty {
        theme.accent_strong()
    } else {
        theme.text_tertiary()
    };
    let primary = egui::Button::new(
        egui::RichText::new(localizer.tr("action-apply"))
            .size(12.0)
            .color(ink),
    )
    .min_size(egui::vec2(APPLY_W, FOOTER_ROW_H))
    .fill(theme.accent_soft())
    .stroke(egui::Stroke::new(1.0, theme.accent_line()));
    let apply = ui
        .add_enabled(dirty, primary)
        .on_hover_text(localizer.tr("prefs-apply-hint"));
    if apply.clicked() {
        actions.apply = true;
    }
    let close = ui
        .add(
            egui::Button::new(egui::RichText::new(localizer.tr("prefs-apply-close")).size(11.0))
                .min_size(egui::vec2(APPLY_CLOSE_W, FOOTER_ROW_H)),
        )
        .on_hover_text(localizer.tr("prefs-apply-close-hint"));
    if close.clicked() {
        actions.close = true;
    }
    (close, apply)
}
