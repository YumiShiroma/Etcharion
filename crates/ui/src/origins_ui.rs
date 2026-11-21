//! Interface state for the Origins tool.
//!
//! Kept out of `Shell` so the shell's field list and constructor do not grow for
//! five values that belong together, and so the migration from the old single
//! `layout.origin_mm` has one home.

use super::*;

/// The armed origin and the datum dialog.
pub(crate) struct OriginsUi {
    /// Origin the next canvas click sets.
    pub(crate) pending: Option<OriginKind>,
    /// Whether the datum window is open.
    pub(crate) show: bool,
    /// Forces the datum window's computed rect while egui's differs.
    pub(crate) rect_force: crate::windows::stable_window::RectForce,
    /// Point the datum coordinates describe, in millimetres.
    pub(crate) pick: Option<[f32; 2]>,
    /// Target X for that point, in millimetres.
    pub(crate) x_mm: f32,
    /// Target Y for that point, in millimetres.
    pub(crate) y_mm: f32,
}

impl Default for OriginsUi {
    fn default() -> Self {
        Self {
            pending: None,
            show: false,
            rect_force: crate::windows::stable_window::RectForce::default(),
            pick: None,
            x_mm: 0.0,
            y_mm: 0.0,
        }
    }
}

/// The key that names an origin, shared by the menu and the status line.
pub(crate) fn origin_key(kind: OriginKind) -> &'static str {
    match kind {
        OriginKind::Space => "origin-space",
        OriginKind::Grid => "origin-grid",
        OriginKind::FilmBox => "origin-film-box",
        OriginKind::PanelArray => "origin-panel-array",
    }
}

/// What an armed origin asks for: its name, the click and the way out.
pub(crate) fn origin_armed_text(localizer: &Localizer, kind: OriginKind) -> String {
    localizer.tr_args(
        "origin-armed",
        &[("origin", localizer.tr(origin_key(kind)))],
    )
}

impl OriginsUi {
    /// Adopts the grid origin saved by an older layout, when the board has no
    /// grid origin of its own yet.
    pub(crate) fn adopt_layout(board: &mut Board, layout: &Layout) {
        if layout.origin_mm == [0.0, 0.0] {
            return;
        }
        let grid = board.origins.grid();
        if grid.x.get() != 0 || grid.y.get() != 0 {
            return;
        }
        board.origins.set(
            OriginKind::Grid,
            Some(Point::new(
                Nm::new((layout.origin_mm[0] * 1_000_000.0) as i64),
                Nm::new((layout.origin_mm[1] * 1_000_000.0) as i64),
            )),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_armed_origin_is_named_and_its_gesture_given() {
        let en = Localizer::new("en").expect("the test locale loads");
        assert_eq!(
            origin_armed_text(&en, OriginKind::Grid),
            "Grid origin: click a point on the board · Esc cancels"
        );
    }
}
