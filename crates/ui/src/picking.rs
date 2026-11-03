//! Picking objects and confirming a command that waits for them.
//!
//! Commands follow one order: the command first, the objects second, the right
//! button last. While a tool waits, every click and every rubber band adds to
//! the same set, the picks may sit anywhere on the board, a click on a member
//! takes it back out, and the confirmation is read from the button press so a
//! touchpad tap survives the cursor drift a click would not.

use crate::*;

/// Adds a hit to a picking set or drops it, keeping one primary.
///
/// A command waiting for objects collects them click by click: the new hit
/// becomes the primary, the previous one joins the rest, and a second click on
/// any member takes it back out.
pub(crate) fn toggle_hit(primary: &mut Option<Hit>, multi: &mut Vec<Hit>, hit: Hit) {
    if *primary == Some(hit) {
        *primary = multi.pop();
        return;
    }
    if let Some(position) = multi.iter().position(|other| *other == hit) {
        multi.remove(position);
        return;
    }
    if let Some(previous) = primary.replace(hit) {
        multi.push(previous);
    }
}

impl Shell {
    /// Sets the space origin when the Coords panel asked for one.
    fn place_origin(&mut self, world: [f32; 2]) -> bool {
        let Some(kind) = self.origins_ui.pending.take() else {
            return false;
        };
        self.board.origins.set(
            kind,
            Some(Point::new(
                Nm::new((world[0] * 1_000_000.0) as i64),
                Nm::new((world[1] * 1_000_000.0) as i64),
            )),
        );
        self.refresh_overlay();
        true
    }

    /// Handles a click on the scene: origins, measurement and picking.
    ///
    /// With a command waiting for objects, the right button confirms the picks
    /// and the left button adds to them. With nothing waiting, either button is
    /// a single pick and a left drag is the rubber band.
    pub(crate) fn scene_click(
        &mut self,
        response: &egui::Response,
        rect: egui::Rect,
        pixels_per_point: f32,
        confirm: bool,
        released: bool,
    ) {
        let viewport = self.viewport;
        // Confirmation on the press, before any pointer position is needed:
        // the gesture that confirms a command is a button, not a click. A
        // touchpad tap moves the cursor a few points, which turns the release
        // into a drag and leaves no click at all.
        if confirm
            && self.origins_ui.pending.is_none()
            && self.pending.is_some()
            && self.tool_mode == ToolMode::Select
        {
            self.apply_pending();
            // A tap can deliver press and release in one frame; the flag only
            // matters when the release is still to come.
            self.cursor.confirm_release = !released;
            return;
        }
        // The right button finishes a trace on the press, like every other
        // command: a touchpad tap must survive the drift of its release.
        if confirm && self.trace_armed() {
            self.finish_trace();
            self.cursor.confirm_release = !released;
            return;
        }
        // The release of the confirming press is not a pick.
        if released && self.cursor.confirm_release {
            self.cursor.confirm_release = false;
            return;
        }
        let secondary = response.secondary_clicked();
        let clicked = secondary || response.clicked();
        if clicked && let Some(pointer) = response.interact_pointer_pos() {
            let anchor = [
                (pointer.x - rect.min.x) * pixels_per_point,
                (pointer.y - rect.min.y) * pixels_per_point,
            ];
            let raw = self.camera.screen_to_world(anchor, viewport);
            let (_, world) = self.snap_point(raw);
            if self.place_origin(world) {
                return;
            }
            // Left adds a vertex, right confirms the trace.
            if self.trace_armed() {
                self.trace_gesture(secondary, world);
                return;
            }
            // An armed Cut owns both buttons: the left click marks the cut
            // point, the right one leaves the tool without cutting.
            if self.ui.cut.armed {
                if secondary {
                    self.ui.cut.armed = false;
                    self.refresh_overlay();
                } else {
                    self.cut_at_click(raw);
                }
                return;
            }
            // An armed Add flash owns the left button: the click places a pad
            // instead of picking one.
            if self.polygon_armed() {
                if secondary {
                    self.finish_polygon();
                } else {
                    // A click closes the ring when it lands on its first point.
                    let tolerance = 8.0 / self.camera.scale.max(1e-4);
                    self.polygon_click(world, tolerance);
                }
                return;
            }
            if self.text_armed() {
                // Waiting for a box: a click is not a pick and not a box.
                return;
            }
            if !secondary && self.ui.flash.armed() {
                if self.ui.flash.code.is_some() {
                    self.place_flash(Point::new(
                        Nm::new((world[0] * 1_000_000.0) as i64),
                        Nm::new((world[1] * 1_000_000.0) as i64),
                    ));
                } else {
                    self.saved = Some(self.localizer.tr("flash-choose-code"));
                }
                return;
            }
            if secondary && self.pending.is_some() && self.tool_mode == ToolMode::Select {
                // The right button is the confirmation the armed command
                // waits for; it runs on everything picked so far.
                self.apply_pending();
                return;
            }
            match self.tool_mode {
                ToolMode::Measure => {
                    if self.measure.len() >= 2 {
                        self.measure.clear();
                        self.ui.measure_ui.popup = false;
                    }
                    self.measure.push(world);
                    // Panel mode has no inspector half to write into, so the
                    // finished measurement arrives as a popup there.
                    if self.measure.len() == 2 && self.mode == Mode::Panelize {
                        self.ui.measure_ui.popup = true;
                    }
                }
                // Picking uses the raw pointer: rounding the click to
                // the snap grid would move it off a small pad.
                ToolMode::Select => {
                    self.pick_at(raw);
                }
                ToolMode::Pan => {}
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pick_set_grows_across_the_board_and_drops_on_a_second_click() {
        let first = Hit {
            layer: 0,
            object: 1,
        };
        let second = Hit {
            layer: 3,
            object: 7,
        };
        let mut primary = None;
        let mut multi = Vec::new();

        toggle_hit(&mut primary, &mut multi, first);
        assert_eq!(primary, Some(first), "the first pick becomes the primary");
        assert!(multi.is_empty());

        toggle_hit(&mut primary, &mut multi, second);
        assert_eq!(primary, Some(second));
        assert_eq!(multi, vec![first], "a pick in another place joins the set");

        toggle_hit(&mut primary, &mut multi, second);
        assert_eq!(primary, Some(first), "a second click takes it back out");
        assert!(multi.is_empty());

        toggle_hit(&mut primary, &mut multi, first);
        assert_eq!(primary, None);
        assert!(multi.is_empty(), "an empty set has no primary");
    }
}
