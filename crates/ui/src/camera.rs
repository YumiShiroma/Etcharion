//! Camera input: fit, pan and zoom in one testable place.
//!
//! The event loop used to do this inline. Every zoom bug was then a bug in a
//! 500-line function with no unit tests. These helpers are pure: pixels in,
//! camera out.

use std::ops::{Deref, DerefMut};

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

/// The camera a board opens with: fitted, then the requested zoom.
///
/// A board with no bounds — an empty launch, or one whose load failed before
/// anything arrived — has nothing to fit. Fitting the placeholder bounds would
/// open at millions of pixels per millimetre, so the view opens at a fixed
/// scale on the origin and waits for a board instead.
pub(crate) fn initial(bounds: [f32; 4], zoom: f32) -> Camera {
    if bounds[2] <= bounds[0] || bounds[3] <= bounds[1] {
        return Camera {
            centre: [0.0, 0.0],
            scale: 10.0,
        };
    }
    let mut camera = Camera::fit(bounds, [1600.0, 900.0]);
    if zoom > 0.0 {
        camera.scale *= zoom;
    }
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
    fn an_empty_board_opens_on_the_origin_instead_of_fitting_nothing() {
        let empty = initial([0.0, 0.0, 0.0, 0.0], 1.0);
        assert_eq!(empty.centre, [0.0, 0.0]);
        assert_eq!(empty.scale, 10.0);
    }

    #[test]
    fn a_board_with_extent_still_fits_and_takes_the_zoom() {
        let fitted = initial([0.0, 0.0, 100.0, 50.0], 2.0);
        let plain = initial([0.0, 0.0, 100.0, 50.0], 1.0);
        assert_eq!(fitted.centre, [50.0, 25.0]);
        assert!((fitted.scale - plain.scale * 2.0).abs() < 0.001);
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
}
