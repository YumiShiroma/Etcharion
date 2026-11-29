//! The ribbon row drag and the ink a row draws with.
//!
//! Both are pure: the editor reads the gesture, asks [`row_ink`] for a row's
//! colours and paints them, so a test can play a whole gesture — arm, move over
//! other rows, drop, `Esc` — without a window.

use super::super::PreferencesUi;
use crate::Theme;
use crate::ribbon::RibbonEntry;
use eframe::egui;

/// One frame of a ribbon row drag: the lifted entry, where it started and where
/// it would land.
///
/// A pure value, so a test can play the whole gesture — arm, move over other
/// rows, drop, `Esc` — without a window. [`Self::settle`] clears every field on
/// whatever ended it, so no drag outlives its pointer and no row can keep the
/// lifted ink after the gesture.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct RowDrag {
    entry: Option<RibbonEntry>,
    from: Option<usize>,
    to: Option<usize>,
}

/// How a gesture ended on this frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum DragEnd {
    /// The button is still down.
    Held,
    /// The button came up: apply the move where it landed.
    Dropped,
    /// `Esc`, a lost focus or a mode switch: leave the stored order alone.
    Cancelled,
}

impl RowDrag {
    /// The gesture the editor currently holds.
    pub(crate) fn read(prefs: &PreferencesUi) -> Self {
        Self {
            entry: prefs.ribbon_drag,
            from: prefs.ribbon_from,
            to: prefs.ribbon_drop,
        }
    }

    /// Stores this gesture back into the editor's state.
    pub(crate) fn write(self, prefs: &mut PreferencesUi) {
        prefs.ribbon_drag = self.entry;
        prefs.ribbon_from = self.from;
        prefs.ribbon_drop = self.to;
    }

    /// Whether a row is being dragged.
    pub(crate) fn armed(self) -> bool {
        self.from.is_some() && self.entry.is_some()
    }

    /// Whether `entry` is the row this drag lifted: the one row that may dim.
    pub(crate) fn lifted(self, entry: RibbonEntry) -> bool {
        self.entry == Some(entry)
    }

    /// Where a dropped row would land, for the drop line.
    pub(crate) fn drop_at(self) -> Option<usize> {
        self.to
    }

    /// Arms the drag on `entry`, which starts at `index`.
    pub(crate) fn lift(mut self, entry: RibbonEntry, index: usize) -> Self {
        self.entry = Some(entry);
        self.from = Some(index);
        self.to = Some(index);
        self
    }

    /// Follows the pointer over the drawn rows: the drop lands before the first
    /// row whose middle the pointer is above, or after the last one.
    pub(crate) fn follow(
        &mut self,
        rows: &[(RibbonEntry, egui::Rect)],
        pointer: Option<egui::Pos2>,
    ) {
        if !self.armed() {
            return;
        }
        if let Some(pointer) = pointer {
            self.to = rows
                .iter()
                .position(|(_, rect)| pointer.y < rect.center().y)
                .or(Some(rows.len()));
        }
    }

    /// Ends the gesture and returns the move a drop applies.
    ///
    /// Called for every exit — drop, drop outside, `Esc`, lost focus, a mode
    /// switch — so the state is empty afterwards whichever one it was.
    pub(crate) fn settle(&mut self, end: DragEnd) -> Option<(usize, usize)> {
        if end == DragEnd::Held {
            return None;
        }
        let moved = match (end, self.from, self.to) {
            (DragEnd::Dropped, Some(from), Some(to)) => Some((from, to)),
            _ => None,
        };
        *self = Self::default();
        moved
    }
}

/// What a ribbon row carries, which is what decides its ink.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum RowKind {
    /// A command the active mode runs.
    Applies,
    /// A command the active mode skips: tertiary and italic, never disabled.
    Skipped,
    /// A stored divider.
    Separator,
}

/// The colours one ribbon row draws with.
///
/// The single dimming flag is [`Self::lifted`]: only the row a drag started from
/// keeps less of its colour, and every other row paints exactly as it did
/// before the gesture, in the same mode, after any move.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct RowInk {
    /// The row's name.
    pub(crate) label: egui::Color32,
    /// The command's icon.
    pub(crate) icon: egui::Color32,
    /// The grip and the row number.
    pub(crate) number: egui::Color32,
    /// Whether the name is italic, which only a skipped command's is.
    pub(crate) italic: bool,
    /// The flag the painter dims by: true for the lifted row and no other.
    pub(crate) lifted: bool,
}

/// How much of its colour the lifted row keeps.
pub(crate) const LIFTED_INK: f32 = 0.45;

/// The ink one row draws with.
pub(crate) fn row_ink(theme: Theme, kind: RowKind, changed: bool, lifted: bool) -> RowInk {
    let (label, italic) = match kind {
        RowKind::Applies => (theme.text(), false),
        RowKind::Skipped => (theme.text_tertiary(), true),
        RowKind::Separator => (theme.text_tertiary(), false),
    };
    let icon = if changed {
        theme.accent()
    } else {
        theme.text_secondary()
    };
    let fade = |colour: egui::Color32| {
        if lifted {
            colour.gamma_multiply(LIFTED_INK)
        } else {
            colour
        }
    };
    RowInk {
        label: fade(label),
        icon: fade(icon),
        number: fade(theme.text_tertiary()),
        italic,
        lifted,
    }
}
