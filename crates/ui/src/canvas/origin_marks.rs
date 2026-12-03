//! Markers for every origin that has a place of its own on the board.
//!
//! The board pass carries the grid, not the origins: a flash or a pour drawn
//! over the datum used to hide its marker. These marks are egui shapes painted
//! over the board, so the datum the mode measures from is never lost under
//! copper.
//!
//! The active datum is the solid marker. The other origins are dimmer and each
//! has its own shape, so the operator can tell where `grid`, `film_box`,
//! `panel_array` and `stencil` sit without reading a label. The project origin
//! is drawn only when it is the datum: once Stencil works from the stencil
//! origin, a dim ring at `space` is the outline of a point the job no longer
//! measures from. An origin that follows `space` because it was never set is
//! not a separate point, and it gets no marker of its own.

use crate::Mode;
use crate::view::View;
use eframe::egui;
use etcharion_model::{OriginKind, Origins, Point};

/// The outline one origin is marked with.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub(crate) enum OriginShape {
    /// The active datum: the cross and ring the board pass used to draw.
    CrossRing,
    /// The project origin when it is not the active datum.
    Ring,
    /// A grid origin set on its own.
    Square,
    /// A film box origin set on its own.
    Diamond,
    /// A panel array origin set on its own.
    Triangle,
    /// A stencil origin set on its own.
    Hexagon,
}

/// One marker to draw, in world millimetres and points.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub(crate) struct OriginMark {
    /// Which origin this point is.
    pub(crate) kind: OriginKind,
    /// Where it sits, in absolute nanometres.
    pub(crate) point: Point,
    /// How to tell it from the others.
    pub(crate) shape: OriginShape,
    /// The active datum is solid; every other origin is dim.
    pub(crate) solid: bool,
}

/// The origin the mode measures from, also the solid marker.
///
/// In Stencil the datum is the stencil origin once it is set, else `space`; the
/// same fallback the coordinates and the export read.
fn active_kind(mode: Mode, origins: Origins) -> OriginKind {
    match (mode, origins.stencil()) {
        (Mode::Stencil, Some(_)) => OriginKind::Stencil,
        _ => OriginKind::Space,
    }
}

/// Where one origin sits, or `None` when it is absent.
fn point_of(kind: OriginKind, origins: Origins) -> Option<Point> {
    match kind {
        OriginKind::Space => Some(origins.space()),
        OriginKind::Grid => Some(origins.grid()),
        OriginKind::FilmBox => Some(origins.film_box()),
        OriginKind::PanelArray => Some(origins.panel_array()),
        OriginKind::Stencil => origins.stencil(),
    }
}

/// The outline that tells one dim origin from the others.
fn shape_of(kind: OriginKind) -> OriginShape {
    match kind {
        OriginKind::Space => OriginShape::Ring,
        OriginKind::Grid => OriginShape::Square,
        OriginKind::FilmBox => OriginShape::Diamond,
        OriginKind::PanelArray => OriginShape::Triangle,
        OriginKind::Stencil => OriginShape::Hexagon,
    }
}

/// Every marker the canvas draws for a mode.
///
/// The active datum comes first and is solid. The rest keep the order of
/// [`OriginKind`], appear only when they were set on their own, and the stencil
/// origin is drawn in Stencil mode alone: in the other modes it is not the
/// point the job works from.
pub(crate) fn marks(mode: Mode, origins: Origins) -> Vec<OriginMark> {
    let active = active_kind(mode, origins);
    let mut out = Vec::with_capacity(5);
    if let Some(point) = point_of(active, origins) {
        out.push(OriginMark {
            kind: active,
            point,
            shape: OriginShape::CrossRing,
            solid: true,
        });
    }
    for kind in [
        OriginKind::Space,
        OriginKind::Grid,
        OriginKind::FilmBox,
        OriginKind::PanelArray,
        OriginKind::Stencil,
    ] {
        if kind == active || !origins.is_set(kind) {
            continue;
        }
        if kind == OriginKind::Stencil && mode != Mode::Stencil {
            continue;
        }
        // The project origin is the datum unless Stencil has its own; a dim
        // ring left at `space` then marks a point the job does not work from.
        if kind == OriginKind::Space {
            continue;
        }
        if let Some(point) = point_of(kind, origins) {
            out.push(OriginMark {
                kind,
                point,
                shape: shape_of(kind),
                solid: false,
            });
        }
    }
    out
}

/// One marker's place and size on screen, in points.
#[derive(Copy, Clone, Debug, PartialEq)]
pub(crate) struct Glyph {
    /// Canvas position of the datum.
    pub(crate) centre: egui::Pos2,
    /// Half the cross, and the ring's radius.
    pub(crate) arm: f32,
    /// Half the outline of the dim shapes.
    pub(crate) body: f32,
}

/// Points the cross reaches from its centre, at every zoom.
const ARM_POINTS: f32 = 8.0;
/// Points the outline of a dim shape reaches from its centre.
const BODY_POINTS: f32 = 7.0;
/// Width of the dark halo under the marker.
const HALO_POINTS: f32 = 2.5;
/// Width of the marker itself.
const CORE_POINTS: f32 = 1.0;

/// Converts one world datum to its marker on screen.
///
/// The size is in points and comes from the constants above, not from the
/// camera: the conversion moves the centre and leaves the outline alone, so the
/// marker reads the same on a fitted board and on a pad filling the screen.
pub(crate) fn glyph(view: View, point: Point) -> Glyph {
    Glyph {
        centre: view.screen([point.x.get() as f32 / 1e6, point.y.get() as f32 / 1e6]),
        arm: ARM_POINTS,
        body: BODY_POINTS,
    }
}

/// The halo and the core colours of a marker.
fn colours(solid: bool) -> (egui::Color32, egui::Color32) {
    if solid {
        (
            egui::Color32::from_rgba_unmultiplied(5, 8, 13, 184),
            egui::Color32::from_rgba_unmultiplied(250, 191, 36, 255),
        )
    } else {
        (
            egui::Color32::from_rgba_unmultiplied(5, 8, 13, 104),
            egui::Color32::from_rgba_unmultiplied(250, 191, 36, 148),
        )
    }
}

/// Paints every marker over the board.
///
/// The dim origins are drawn first so the solid active datum stays on top when
/// two origins share a point.
pub(crate) fn paint(painter: &egui::Painter, view: View, marks: &[OriginMark]) {
    for solid in [false, true] {
        for mark in marks.iter().filter(|mark| mark.solid == solid) {
            let glyph = glyph(view, mark.point);
            let (halo, core) = colours(mark.solid);
            outline(
                painter,
                glyph,
                mark.shape,
                egui::Stroke::new(HALO_POINTS, halo),
            );
            outline(
                painter,
                glyph,
                mark.shape,
                egui::Stroke::new(CORE_POINTS, core),
            );
        }
    }
}

/// Draws one copy of a marker's outline.
fn outline(painter: &egui::Painter, glyph: Glyph, shape: OriginShape, stroke: egui::Stroke) {
    match shape {
        OriginShape::CrossRing => {
            cross(painter, glyph, stroke);
            painter.circle_stroke(glyph.centre, glyph.arm, stroke);
        }
        OriginShape::Ring => {
            painter.circle_stroke(glyph.centre, glyph.arm, stroke);
        }
        OriginShape::Square => {
            let body = glyph.body;
            let corners = [
                glyph.centre + egui::vec2(-body, -body),
                glyph.centre + egui::vec2(body, -body),
                glyph.centre + egui::vec2(body, body),
                glyph.centre + egui::vec2(-body, body),
            ];
            painter.add(egui::Shape::closed_line(corners.to_vec(), stroke));
        }
        OriginShape::Diamond => {
            let body = glyph.body;
            let corners = [
                glyph.centre + egui::vec2(0.0, -body),
                glyph.centre + egui::vec2(body, 0.0),
                glyph.centre + egui::vec2(0.0, body),
                glyph.centre + egui::vec2(-body, 0.0),
            ];
            painter.add(egui::Shape::closed_line(corners.to_vec(), stroke));
        }
        OriginShape::Triangle => {
            let corners = regular(glyph, 3, -std::f32::consts::FRAC_PI_2);
            painter.add(egui::Shape::closed_line(corners, stroke));
        }
        OriginShape::Hexagon => {
            let corners = regular(glyph, 6, 0.0);
            painter.add(egui::Shape::closed_line(corners, stroke));
        }
    }
}

/// The cross arms of the active marker.
fn cross(painter: &egui::Painter, glyph: Glyph, stroke: egui::Stroke) {
    let arm = glyph.arm;
    let centre = glyph.centre;
    painter.line_segment(
        [centre - egui::vec2(arm, 0.0), centre + egui::vec2(arm, 0.0)],
        stroke,
    );
    painter.line_segment(
        [centre - egui::vec2(0.0, arm), centre + egui::vec2(0.0, arm)],
        stroke,
    );
}

/// Corners of a regular polygon inside `glyph.body`.
fn regular(glyph: Glyph, sides: usize, rotation: f32) -> Vec<egui::Pos2> {
    (0..sides)
        .map(|index| {
            let angle = std::f32::consts::TAU * index as f32 / sides as f32 + rotation;
            glyph.centre + glyph.body * egui::vec2(angle.cos(), angle.sin())
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::origins_ui;
    use etcharion_model::Nm;

    fn point(x: i64, y: i64) -> Point {
        Point::new(Nm::new(x), Nm::new(y))
    }

    fn space_and_stencil() -> Origins {
        let mut origins = Origins::default();
        origins.set(OriginKind::Space, Some(point(10, 20)));
        origins.set(OriginKind::Stencil, Some(point(1, 2)));
        origins
    }

    #[test]
    fn space_alone_draws_one_solid_marker() {
        let mut origins = Origins::default();
        origins.set(OriginKind::Space, Some(point(10, 20)));
        for mode in Mode::ALL {
            let marks = marks(mode, origins);
            assert_eq!(marks.len(), 1, "{mode:?}");
            assert_eq!(marks[0].kind, OriginKind::Space);
            assert_eq!(marks[0].shape, OriginShape::CrossRing);
            assert!(marks[0].solid);
        }
    }

    #[test]
    fn the_stencil_datum_does_not_leave_a_space_outline() {
        let origins = space_and_stencil();
        let cam = marks(Mode::Cam, origins);
        assert_eq!(cam.len(), 1);
        assert_eq!(cam[0].kind, OriginKind::Space);
        assert!(cam[0].solid);

        // Stencil measures from its own origin, so the project point is not
        // drawn at all: a dim ring there read as a leftover.
        let stencil = marks(Mode::Stencil, origins);
        assert_eq!(stencil.len(), 1);
        assert_eq!(stencil[0].kind, OriginKind::Stencil);
        assert_eq!(stencil[0].shape, OriginShape::CrossRing);
        assert!(stencil[0].solid);
        assert!(!stencil.iter().any(|mark| mark.kind == OriginKind::Space));
    }

    #[test]
    fn set_grid_film_box_and_panel_array_add_dim_markers() {
        let mut origins = space_and_stencil();
        origins.set(OriginKind::Grid, Some(point(3, 4)));
        origins.set(OriginKind::FilmBox, Some(point(5, 6)));
        origins.set(OriginKind::PanelArray, Some(point(7, 8)));
        let drawn = marks(Mode::Stencil, origins);
        assert_eq!(drawn.len(), 4);
        let dim = &drawn[1..];
        assert_eq!(
            dim.iter().map(|mark| mark.shape).collect::<Vec<_>>(),
            [
                OriginShape::Square,
                OriginShape::Diamond,
                OriginShape::Triangle,
            ]
        );
        assert!(dim.iter().all(|mark| !mark.solid));

        // The stencil hexagon has no marker outside Stencil mode.
        let cam = marks(Mode::Cam, origins);
        assert_eq!(cam.len(), 4);
        assert!(!cam.iter().any(|mark| mark.kind == OriginKind::Stencil));
    }

    #[test]
    fn an_unset_stencil_adds_no_marker() {
        let mut origins = Origins::default();
        origins.set(OriginKind::Space, Some(point(10, 20)));
        for mode in Mode::ALL {
            let drawn = marks(mode, origins);
            assert_eq!(drawn.len(), 1, "{mode:?}");
            assert!(!drawn.iter().any(|mark| mark.kind == OriginKind::Stencil));
        }
    }

    #[test]
    fn the_solid_marker_is_the_modes_datum() {
        let mut origins = space_and_stencil();
        origins.set(OriginKind::Grid, Some(point(3, 4)));
        for mode in Mode::ALL {
            let marks = marks(mode, origins);
            assert_eq!(marks[0].point, origins_ui::datum(mode, origins), "{mode:?}");
        }
    }

    #[test]
    fn the_marker_size_stays_in_points_at_every_zoom() {
        let datum = point(10_000_000, -5_000_000);
        let canvas = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(800.0, 600.0));
        let mut sizes = Vec::new();
        for scale in [0.5, 10.0, 500.0] {
            let view = View::new(
                etcharion_render::Camera {
                    centre: [10.0, -5.0],
                    scale,
                },
                canvas,
                1.0,
            );
            let glyph = glyph(view, datum);
            sizes.push((glyph.arm, glyph.body));
            assert_eq!(
                glyph.centre,
                view.screen([10.0, -5.0]),
                "the datum lands at the canvas centre at {scale} px/mm"
            );
        }
        assert_eq!(sizes, [(8.0, 7.0), (8.0, 7.0), (8.0, 7.0)]);
    }
}
