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
        OriginKind::Stencil => "origin-stencil",
    }
}

/// The origin the datum command moves in a mode.
///
/// Stencil has a datum of its own; every other mode keeps the project origin.
pub(crate) fn datum_kind(mode: Mode) -> OriginKind {
    if mode == Mode::Stencil {
        OriginKind::Stencil
    } else {
        OriginKind::Space
    }
}

/// The origin coordinates and the stencil export read from in a mode.
///
/// In Stencil that is the stencil datum when it is set, else the grid (which
/// follows `space` until it is set); the stencil datum never follows `space`
/// itself, so this is a fallback for display, not a second copy of it.
pub(crate) fn datum(mode: Mode, origins: Origins) -> Point {
    match datum_kind(mode) {
        OriginKind::Stencil => origins.stencil_or_grid(),
        _ => origins.space(),
    }
}

/// The key naming the datum the coordinates are read from.
///
/// The point an edit turns around: rotate, mirror and the zoom anchor.
///
/// It is the datum the mode displays, so a Stencil job turns around its own
/// origin — the point the operator aligned the paste to — and every other mode
/// keeps turning around `Space`.
pub(crate) fn transform_pivot(mode: Mode, origins: Origins) -> Point {
    datum(mode, origins)
}

/// In Stencil that is the stencil origin only when one is set; otherwise the
/// grid carries it, and with no grid either the project origin does — the key
/// names whichever one the numbers actually come from.
pub(crate) fn datum_key(mode: Mode, origins: Origins) -> &'static str {
    match (mode, origins.stencil()) {
        (Mode::Stencil, Some(_)) => "origin-stencil",
        (Mode::Stencil, None) if origins.is_set(OriginKind::Grid) => "origin-grid",
        _ => "origin-space",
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

    fn point(x: i64, y: i64) -> Point {
        Point::new(Nm::new(x), Nm::new(y))
    }

    #[test]
    fn an_armed_origin_is_named_and_its_gesture_given() {
        let en = crate::test_support::english();
        assert_eq!(
            origin_armed_text(&en, OriginKind::Grid),
            "Grid origin: click a point on the board · Esc cancels"
        );
    }

    #[test]
    fn a_stencil_job_without_its_own_origin_reads_from_the_grid() {
        let mut origins = Origins::default();
        origins.set(OriginKind::Grid, Some(point(1, 2)));
        assert_eq!(datum_key(Mode::Stencil, origins), "origin-grid");
        assert_eq!(datum(Mode::Stencil, origins), point(1, 2));
        // Every other mode still reads the project datum.
        assert_eq!(datum_key(Mode::Cam, origins), "origin-space");
        assert_eq!(datum(Mode::Cam, origins), Point::ORIGIN);
        // A grid that follows space reports space.
        origins.set(OriginKind::Grid, None);
        assert_eq!(datum_key(Mode::Stencil, origins), "origin-space");
    }

    #[test]
    fn the_datum_command_targets_stencil_only_in_stencil_mode() {
        assert_eq!(datum_kind(Mode::Stencil), OriginKind::Stencil);
        for mode in [Mode::Cam, Mode::Dfm, Mode::Panelize] {
            assert_eq!(datum_kind(mode), OriginKind::Space, "{mode:?}");
        }
    }

    #[test]
    fn stencil_coords_follow_the_stencil_datum_and_cam_coords_do_not() {
        let mut origins = Origins::default();
        origins.set(OriginKind::Space, Some(point(10, 20)));
        origins.set(OriginKind::Stencil, Some(point(1, 2)));
        assert_eq!(datum(Mode::Stencil, origins), point(1, 2));
        assert_eq!(datum(Mode::Cam, origins), point(10, 20));
        assert_eq!(datum(Mode::Dfm, origins), point(10, 20));
        assert_eq!(datum(Mode::Panelize, origins), point(10, 20));
        assert_eq!(datum_key(Mode::Stencil, origins), "origin-stencil");
        assert_eq!(datum_key(Mode::Cam, origins), "origin-space");
    }

    #[test]
    fn clearing_the_stencil_datum_returns_the_readout_to_space() {
        let mut origins = Origins::default();
        origins.set(OriginKind::Space, Some(point(10, 20)));
        origins.set(OriginKind::Stencil, Some(point(1, 2)));
        origins.set(OriginKind::Stencil, None);
        assert_eq!(datum(Mode::Stencil, origins), point(10, 20));
        assert_eq!(datum_key(Mode::Stencil, origins), "origin-space");
        assert_eq!(origins.space(), point(10, 20), "space is not erased");
    }

    #[test]
    fn the_new_origin_keys_exist_in_both_locales() {
        for locale in ["en", "ru"] {
            let localizer = Localizer::new(locale).expect("the test locale loads");
            for key in [
                "origin-stencil",
                "datum-target",
                "datum-stencil-follows",
                "datum-clear",
                "datum-clear-hint",
                "export-datum",
            ] {
                assert!(localizer.has(key), "{locale} is missing {key}");
            }
        }
    }

    #[test]
    fn an_edit_turns_around_the_datum_the_mode_shows() {
        let mut origins = Origins::default();
        origins.set(OriginKind::Space, Some(point(10, 20)));
        origins.set(OriginKind::Stencil, Some(point(1, 2)));
        assert_eq!(transform_pivot(Mode::Cam, origins), point(10, 20));
        assert_eq!(transform_pivot(Mode::Stencil, origins), point(1, 2));
        origins.set(OriginKind::Stencil, None);
        assert_eq!(
            transform_pivot(Mode::Stencil, origins),
            point(10, 20),
            "without its own datum Stencil falls back to Space"
        );
    }
}
