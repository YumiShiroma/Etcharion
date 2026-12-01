//! Zoom and pan for the 2.5D stackup pane.
//!
//! The cutaway is built in board millimetres and screen points, not in window
//! pixels: the slabs, the inlays and the hole rings are the same data at every
//! scale. So the zoom is a transform applied while painting — a scale about the
//! pane's centre and a pan — and a wheel notch rebuilds no plate. That is why
//! the cache key in [`super::StackupView`] carries the stackup and not this.
//!
//! Two bounds keep the projection reachable. The zoom stays between
//! [`MIN_ZOOM`] and [`MAX_ZOOM`], and the pan is clamped so
//! that at least a quarter of the body stays in the pane — a quarter of the
//! body, or a quarter of the pane once the zoomed body is larger than it. A
//! pinch, a wheel and a drag resolve to one effect per frame, the rule
//! [`crate::input::resolve`] already applies to the board: a pinch reports a
//! small drag beside it, and applying both moves the diagram twice.
//!
//! The 2D section is a different view with its own drag — the section line —
//! so [`resolve`] refuses every gesture in [`StackView::Section`]: a wheel or a
//! drag there changes no zoom.

use super::super::stackup_preview::StackView;
use crate::*;

/// The smallest zoom the pane offers: the fitted projection itself.
const MIN_ZOOM: f32 = 1.0;

/// The largest zoom the pane offers.
const MAX_ZOOM: f32 = 8.0;

/// The share of the body — or of the pane, whichever is smaller — that no pan
/// may push out of view.
const KEPT: f32 = 0.25;

/// The smallest drag that moves the pane, in points.
const DRAG_EPSILON: f32 = 0.01;

/// The fitted projection and the pane it was measured in.
///
/// The body is the rectangle the fit left [`super::render::MARGIN`] around, in
/// fitted screen points: the sheared plan plus the stack's own height. The
/// clamps measure against these two, so no zoom or pan can lose the drawing.
#[derive(Copy, Clone, Debug, PartialEq)]
pub(super) struct Fitted {
    /// The pane, in screen points.
    pub(super) pane: egui::Rect,
    /// The body at `1×`, in screen points.
    pub(super) body: egui::Rect,
}

/// The scale and the offset the 2.5D pane paints through.
#[derive(Copy, Clone, Debug, PartialEq)]
pub(super) struct ViewTransform {
    /// Scale about the pane's centre; `1.0` is the fitted view.
    zoom: f32,
    /// Screen-point offset from the fitted position.
    pan: [f32; 2],
}

impl Default for ViewTransform {
    fn default() -> Self {
        Self {
            zoom: MIN_ZOOM,
            pan: [0.0; 2],
        }
    }
}

impl ViewTransform {
    /// The current scale, `1.0` at fit.
    pub(super) fn factor(&self) -> f32 {
        self.zoom
    }

    /// Whether the pane is exactly at its fitted view.
    pub(super) fn is_fit(&self) -> bool {
        self.zoom == MIN_ZOOM && self.pan == [0.0; 2]
    }

    /// Returns to `1×` and the centre; what `Fit` and a double click do.
    pub(super) fn reset(&mut self) {
        *self = Self::default();
    }

    /// Maps one fitted screen point through the transform.
    pub(super) fn map(&self, centre: egui::Pos2, point: egui::Pos2) -> egui::Pos2 {
        centre + (point - centre) * self.zoom + egui::vec2(self.pan[0], self.pan[1])
    }

    /// The body's screen rectangle under the current transform.
    #[cfg(test)]
    pub(super) fn rect(&self, fitted: Fitted) -> egui::Rect {
        let centre = fitted.pane.center();
        egui::Rect::from_min_max(
            self.map(centre, fitted.body.min),
            self.map(centre, fitted.body.max),
        )
    }

    /// Scales by `factor` about `anchor`, so the point under it stays there.
    ///
    /// The zoom is clamped first, so the anchor is exact only while the range
    /// holds: a notch at `8×` changes nothing rather than sliding the drawing
    /// towards a centre it never asked for.
    pub(super) fn zoom_about(&mut self, fitted: Fitted, anchor: egui::Pos2, factor: f32) {
        let zoom = (self.zoom * factor).clamp(MIN_ZOOM, MAX_ZOOM);
        let relative = anchor - fitted.pane.center();
        let ratio = zoom / self.zoom;
        self.pan = [
            relative.x - (relative.x - self.pan[0]) * ratio,
            relative.y - (relative.y - self.pan[1]) * ratio,
        ];
        self.zoom = zoom;
        self.clamp(fitted);
    }

    /// Moves the drawing by `delta` and keeps the body in reach.
    pub(super) fn pan_by(&mut self, fitted: Fitted, delta: egui::Vec2) {
        self.pan[0] += delta.x;
        self.pan[1] += delta.y;
        self.clamp(fitted);
    }

    /// Applies the one gesture a frame resolved to.
    pub(super) fn apply(&mut self, fitted: Fitted, effect: Effect) {
        match effect {
            Effect::Zoom { anchor, factor } => self.zoom_about(fitted, anchor, factor),
            Effect::Pan(delta) => self.pan_by(fitted, delta),
            Effect::Fit => self.reset(),
        }
    }

    /// Keeps a quarter of the body — or of the pane — inside the pane.
    ///
    /// Each axis is clamped on its own: the body may slide until the part still
    /// on screen is a quarter of the smaller of the two extents. A quarter of
    /// the body is unreachable at `8×`, where the body is many times the pane;
    /// the floor becomes a quarter of the pane there, so the pane always shows
    /// some of the drawing and never a corner of empty paper.
    fn clamp(&mut self, fitted: Fitted) {
        let centre = fitted.pane.center();
        let body = egui::Rect::from_min_max(
            centre + (fitted.body.min - centre) * self.zoom,
            centre + (fitted.body.max - centre) * self.zoom,
        );
        let need = [
            body.width().min(fitted.pane.width()) * KEPT,
            body.height().min(fitted.pane.height()) * KEPT,
        ];
        let low = [
            fitted.pane.left() + need[0] - body.right(),
            fitted.pane.top() + need[1] - body.bottom(),
        ];
        let high = [
            fitted.pane.right() - need[0] - body.left(),
            fitted.pane.bottom() - need[1] - body.top(),
        ];
        for (axis, (low, high)) in low.into_iter().zip(high).enumerate() {
            // `need` is at most a quarter of an extent, so `high` is always
            // above `low`: the clamp never sees an empty range.
            self.pan[axis] = self.pan[axis].clamp(low, high);
        }
    }
}

/// The one thing the pane does with a frame.
#[derive(Copy, Clone, Debug, PartialEq)]
pub(super) enum Effect {
    /// Scale by `factor`, keeping `anchor` where it is.
    Zoom { anchor: egui::Pos2, factor: f32 },
    /// Move the drawing by this many points.
    Pan(egui::Vec2),
    /// Return to `1×` and the centre.
    Fit,
}

/// What the pointer did over the pane this frame.
#[derive(Copy, Clone, Debug, PartialEq)]
pub(super) struct Pointer {
    /// The pointer is over the pane.
    pub(super) over: bool,
    /// Its position, in screen points.
    pub(super) at: egui::Pos2,
    /// A touchpad pinch factor, `1.0` when there is none.
    pub(super) pinch: f32,
    /// Wheel or two-finger scroll for this frame, in points.
    pub(super) wheel: f32,
    /// A held primary or middle button's movement, `None` when none is held.
    pub(super) drag: Option<egui::Vec2>,
    /// The pane received a double click.
    pub(super) double: bool,
}

/// The single effect of one frame, or `None` when the view must ignore it.
///
/// The order is the rule and mirrors [`crate::input::resolve`]: a pinch wins
/// over the wheel, the wheel over a drag, and a double click asks for the fit.
/// The 2D section is excluded before any of that: its drag is the section line,
/// not the projection, so the transform never moves there.
pub(super) fn resolve(mode: StackView, pointer: Pointer) -> Option<Effect> {
    if mode == StackView::Section {
        return None;
    }
    if pointer.double {
        return Some(Effect::Fit);
    }
    if pointer.over && input::is_pinch(pointer.pinch) {
        return Some(Effect::Zoom {
            anchor: pointer.at,
            factor: pointer.pinch,
        });
    }
    if pointer.over && pointer.wheel != 0.0 {
        return Some(Effect::Zoom {
            anchor: pointer.at,
            factor: input::WHEEL_STEP.powf(pointer.wheel),
        });
    }
    match pointer.drag {
        Some(delta) if delta.length() > DRAG_EPSILON => Some(Effect::Pan(delta)),
        _ => None,
    }
}

#[cfg(test)]
#[path = "stackup_zoom_tests.rs"]
mod tests;
