//! One world-to-screen transform for everything the canvas draws.
//!
//! The grid, the origin markers, the cursor and the wgpu board all have to agree
//! on where a world point lands. When each recomputed its own `centre + delta *
//! scale`, a sign or a offset could live in one place and not the other; the
//! board then slid against the markers. This type is the only place the
//! transform exists.

use eframe::egui;
use etcharion_render::Camera;

/// A camera fitted to a rectangle, in points.
#[derive(Clone, Copy, Debug)]
pub(crate) struct View {
    /// Where the camera looks, in millimetres.
    pub(crate) camera: Camera,
    /// Canvas rectangle, in points.
    pub(crate) rect: egui::Rect,
    /// Display scale.
    pub(crate) ppp: f32,
}

impl View {
    /// Builds the view for one frame.
    pub(crate) fn new(camera: Camera, rect: egui::Rect, ppp: f32) -> Self {
        Self {
            camera,
            rect,
            ppp: ppp.max(0.01),
        }
    }

    /// Points per millimetre.
    pub(crate) fn points_per_mm(&self) -> f32 {
        self.camera.scale / self.ppp
    }

    /// World millimetres to canvas points.
    #[cfg(test)]
    pub(crate) fn screen(&self, world: [f32; 2]) -> egui::Pos2 {
        let scale = self.points_per_mm();
        egui::pos2(
            self.rect.center().x + (world[0] - self.camera.centre[0]) * scale,
            self.rect.center().y - (world[1] - self.camera.centre[1]) * scale,
        )
    }

    /// Canvas points to world millimetres.
    pub(crate) fn world(&self, screen: egui::Pos2) -> [f32; 2] {
        let scale = self.points_per_mm();
        [
            self.camera.centre[0] + (screen.x - self.rect.center().x) / scale,
            self.camera.centre[1] - (screen.y - self.rect.center().y) / scale,
        ]
    }

    /// World millimetres to physical pixels inside the canvas.
    pub(crate) fn pixels(&self, world: [f32; 2]) -> [f32; 2] {
        [
            self.rect.width() * self.ppp * 0.5
                + (world[0] - self.camera.centre[0]) * self.camera.scale,
            self.rect.height() * self.ppp * 0.5
                - (world[1] - self.camera.centre[1]) * self.camera.scale,
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn view() -> View {
        View::new(
            Camera {
                centre: [10.0, 20.0],
                scale: 8.0,
            },
            egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(800.0, 600.0)),
            2.0,
        )
    }

    #[test]
    fn screen_and_world_are_inverses() {
        let view = view();
        let world = [30.0, -5.0];
        let back = view.world(view.screen(world));
        assert!((back[0] - world[0]).abs() < 0.001);
        assert!((back[1] - world[1]).abs() < 0.001);
    }

    #[test]
    fn a_vertical_pan_moves_world_and_camera_together() {
        let mut view = view();
        let world = [30.0, -5.0];
        let before = view.screen(world).y;
        // Pan the camera up by 100 points: 8 px/mm and ppp 2 give 4 points/mm,
        // so the camera centre moves 25 mm and the content moves down 100.
        view.camera.centre[1] += 100.0 * view.ppp / view.camera.scale;
        let after = view.screen(world).y;
        assert!((after - before - 100.0).abs() < 0.001);
        // The point under the canvas centre is the camera centre, always.
        let centre = view.world(view.rect.center());
        assert!((centre[0] - view.camera.centre[0]).abs() < 0.001);
        assert!((centre[1] - view.camera.centre[1]).abs() < 0.001);
    }

    #[test]
    fn pixels_match_points_times_scale() {
        let view = view();
        let world = [15.0, 25.0];
        let points = view.screen(world);
        let pixels = view.pixels(world);
        assert!((pixels[0] - points.x * view.ppp).abs() < 0.001);
        assert!((pixels[1] - points.y * view.ppp).abs() < 0.001);
    }
}
