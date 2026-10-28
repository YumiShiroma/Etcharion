//! Camera input: fit, pan and zoom in one testable place.
//!
//! The event loop used to do this inline. Every zoom bug was then a bug in a
//! 500-line function with no unit tests. These helpers are pure: pixels in,
//! camera out.

use std::ops::{Deref, DerefMut};

use eframe::egui;
use etcharion_render::Camera;

/// A camera plus the operations the canvas performs on it.
#[derive(Clone, Copy, Debug)]
pub(crate) struct CameraController {
    camera: Camera,
}

impl CameraController {
    /// Wraps a camera.
    #[must_use]
    pub(crate) fn new(camera: Camera) -> Self {
        Self { camera }
    }

    /// Replaces the camera after a fit.
    pub(crate) fn set(&mut self, camera: Camera) {
        self.camera = camera;
    }

    /// Pans by a pointer delta in points, honouring the display scale.
    ///
    /// `delta` is the per-frame pointer movement, not the cumulative drag
    /// distance: using the cumulative distance makes a gesture accelerate.
    pub(crate) fn pan_points(&mut self, delta: [f32; 2], pixels_per_point: f32) {
        self.camera
            .pan([delta[0] * pixels_per_point, delta[1] * pixels_per_point]);
    }

    /// Changes the scale while keeping `world` under the same screen point.
    ///
    /// Used by the slider, which has no pointer of its own and anchors at the
    /// last cursor position.
    pub(crate) fn zoom_to_scale_about(
        &mut self,
        world: [f32; 2],
        viewport: [f32; 2],
        new_scale: f32,
    ) {
        let old_scale = self.camera.scale;
        if old_scale <= 0.0 || new_scale <= 0.0 {
            return;
        }
        let screen = [
            viewport[0] * 0.5 + (world[0] - self.camera.centre[0]) * old_scale,
            viewport[1] * 0.5 - (world[1] - self.camera.centre[1]) * old_scale,
        ];
        self.camera.scale = new_scale;
        self.camera.centre[0] = world[0] - (screen[0] - viewport[0] * 0.5) / new_scale;
        self.camera.centre[1] = world[1] + (screen[1] - viewport[1] * 0.5) / new_scale;
    }
}

impl Deref for CameraController {
    type Target = Camera;

    fn deref(&self) -> &Self::Target {
        &self.camera
    }
}

impl DerefMut for CameraController {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.camera
    }
}

/// Rounds a world point to the grid anchored at `origin`.
#[must_use]
pub(crate) fn snap_to_grid(world: [f32; 2], origin: [f32; 2], step: f32) -> [f32; 2] {
    if step <= 0.0 {
        return world;
    }
    [
        origin[0] + ((world[0] - origin[0]) / step).round() * step,
        origin[1] + ((world[1] - origin[1]) / step).round() * step,
    ]
}

/// Fits `bounds` into `target` and centres it there.
///
/// `target` and `screen` are in points; the camera scale is in physical pixels
/// per millimetre, hence `pixels_per_point`.
#[must_use]
pub(crate) fn fit_camera(
    bounds: [f32; 4],
    target: egui::Rect,
    screen: egui::Rect,
    pixels_per_point: f32,
) -> Camera {
    let viewport = [
        target.width() * pixels_per_point,
        target.height() * pixels_per_point,
    ];
    let mut camera = Camera::fit(bounds, viewport);
    let dx = (target.center().x - screen.center().x) * pixels_per_point;
    let dy = (target.center().y - screen.center().y) * pixels_per_point;
    camera.centre[0] += dx / camera.scale;
    camera.centre[1] -= dy / camera.scale;
    camera
}

#[cfg(test)]
mod tests {
    use super::*;

    fn camera() -> Camera {
        Camera {
            centre: [10.0, 20.0],
            scale: 8.0,
        }
    }

    #[test]
    fn pan_uses_per_frame_points_and_the_display_scale() {
        let mut controller = CameraController::new(camera());
        controller.pan_points([10.0, 0.0], 2.0);
        // 10 points * 2 physical pixels / 8 px per mm = 2.5 mm.
        assert!((controller.centre[0] - 7.5).abs() < 0.001);
    }

    #[test]
    fn slider_zoom_keeps_the_world_point_at_its_screen_position() {
        let mut controller = CameraController::new(camera());
        let viewport = [1600.0, 900.0];
        let world = [50.0, 30.0];
        controller.zoom_to_scale_about(world, viewport, 16.0);
        let screen = [
            viewport[0] * 0.5 + (world[0] - camera().centre[0]) * 8.0,
            viewport[1] * 0.5 - (world[1] - camera().centre[1]) * 8.0,
        ];
        let after = controller.screen_to_world(screen, viewport);
        assert!((after[0] - world[0]).abs() < 0.001);
        assert!((after[1] - world[1]).abs() < 0.001);
    }

    #[test]
    fn grid_snap_uses_the_board_origin() {
        let snapped = snap_to_grid([12.3, -7.8], [10.0, -10.0], 1.0);
        assert!((snapped[0] - 12.0).abs() < 0.001);
        assert!((snapped[1] - -8.0).abs() < 0.001);
    }

    #[test]
    fn fit_centres_the_board_in_the_visible_rect() {
        let bounds = [0.0, 0.0, 100.0, 50.0];
        let screen = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(1600.0, 900.0));
        let target = egui::Rect::from_min_size(egui::pos2(300.0, 100.0), egui::vec2(1000.0, 700.0));
        let fitted = fit_camera(bounds, target, screen, 2.0);
        let centre = fitted.screen_to_world(
            [
                (target.center().x - target.min.x) * 2.0,
                (target.center().y - target.min.y) * 2.0,
            ],
            [target.width() * 2.0, target.height() * 2.0],
        );
        assert!((centre[0] - 50.0).abs() < 0.001);
        assert!((centre[1] - 25.0).abs() < 0.001);
    }
}
