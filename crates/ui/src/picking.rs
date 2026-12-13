//! Picking objects and confirming a command that waits for them.
//!
//! Commands follow one order: the command first, the objects second, the right
//! button last. While a tool waits, every click and every rubber band adds to
//! the same set, the picks may sit anywhere on the board, a click on a member
//! takes it back out, and the confirmation is read from the button press so a
//! touchpad tap survives the cursor drift a click would not.

use crate::canvas::{PickCycle, next_pick_index};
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

/// One object a rubber band found, with the kind its layer gives it.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub(crate) struct BoxHit {
    /// Layer and object index.
    pub(crate) hit: Hit,
    /// The kind the command table reads.
    pub(crate) kind: ObjectKind,
    /// The layer's kind and side, for a command that reads both.
    pub(crate) layer: commands::LayerClass,
}

/// Applies a completed rubber band to the shell's two selection slots.
///
/// With a command waiting, the band is another way to pick: only the kinds the
/// command accepts join the set the clicks are filling, and a band that catches
/// nothing leaves that set alone. Ctrl+drag outside a command adds the same
/// way. Without either, the band replaces the selection with what it found, as
/// it always has. Returns how many objects the box put in the slots.
pub(crate) fn apply_boxed(
    primary: &mut Option<Hit>,
    multi: &mut Vec<Hit>,
    found: impl IntoIterator<Item = BoxHit>,
    command: Option<Pending>,
    additive: bool,
) -> usize {
    if command.is_none() && !additive {
        let hits: Vec<Hit> = found.into_iter().map(|found| found.hit).collect();
        *primary = hits.first().copied();
        *multi = hits;
        return multi.len();
    }
    let mut added = 0;
    for BoxHit { hit, kind, layer } in found {
        // A command only takes what it can apply to; the rest of the box is
        // passed over rather than refusing the whole gesture.
        if command.is_some_and(|command| !commands::accepts(command, kind, layer)) {
            continue;
        }
        if *primary == Some(hit) || multi.contains(&hit) {
            continue;
        }
        if let Some(previous) = primary.replace(hit) {
            multi.push(previous);
        }
        added += 1;
    }
    added
}

/// Whether the click that just happened asked to extend the selection.
///
/// The modifiers are read from the press event itself: a synthetic pointer or
/// a fast release can clear the live keyboard state before the click is
/// processed, while the event still says Ctrl was down.
pub(crate) fn additive(ctx: &egui::Context) -> bool {
    ctx.input(|input| {
        input
            .events
            .iter()
            .rev()
            .find_map(|event| match event {
                egui::Event::PointerButton {
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers,
                    ..
                } => Some(modifiers.command || modifiers.shift),
                _ => None,
            })
            .unwrap_or(input.modifiers.command || input.modifiers.shift)
    })
}

impl Shell {
    /// Sets the space origin when the Coords panel asked for one.
    fn place_origin(&mut self, world: [f32; 2]) -> bool {
        let Some(kind) = self.origins_ui.pending.take() else {
            return false;
        };
        let point = Point::new(
            Nm::new((world[0] * 1_000_000.0) as i64),
            Nm::new((world[1] * 1_000_000.0) as i64),
        );
        crate::documents::write_datum(&mut self.board, self.ui.documents.active, kind, Some(point));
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
        let viewport = self.frame.viewport;
        // Confirmation on the press, before any pointer position is needed:
        // the gesture that confirms a command is a button, not a click. A
        // touchpad tap moves the cursor a few points, which turns the release
        // into a drag and leaves no click at all.
        //
        // A draw tool comes first: its gesture owns both buttons, and a command
        // that was waiting when the tool armed must not take its right button.
        if confirm && self.draw_armed() {
            self.confirm_draw();
            self.cursor.confirm_release = !released;
            return;
        }
        // A panel tool waits for the right button the same way a board command
        // does, but confirmation never touches the source board selection.
        if confirm && self.ui.tab.armed_tool().is_some() {
            self.confirm_panel_tool();
            self.cursor.confirm_release = !released;
            return;
        }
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
            let world = self.click_world(raw);
            if self.place_origin(world) {
                return;
            }
            if self.tool_owns_click(secondary, raw, world) {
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
                    // A placed tab is not in the board's pick index: it is a
                    // panel-space rectangle, so it is tested here first.
                    if !self.select_tab_at(raw) {
                        self.pick_at(raw, additive(&response.ctx));
                    }
                }
                ToolMode::Pan => {}
            }
        }
    }
}

impl Shell {
    /// The click an armed tool owns before picking looks at it; true when the
    /// click was handled here.
    ///
    /// The trace, the Trim line, the polygon and text tools and the flash
    /// placement all take the buttons before an object is picked; the order is
    /// the order the arms are checked in and must not change.
    fn tool_owns_click(&mut self, secondary: bool, raw: [f32; 2], world: [f32; 2]) -> bool {
        // Every panel tool owns both buttons: left picks or stages, the right
        // one confirms the set and leaves the tool.
        if let Some(tool) = self.ui.tab.armed_tool() {
            if secondary {
                self.confirm_panel_tool();
            } else {
                match tool {
                    crate::panels::PanelTool::Place => self.place_tab_at(world),
                    // The Bridge tool's press and release are a drag, not a
                    // click: the canvas gesture owns both and a click that
                    // never moved keeps nothing.
                    crate::panels::PanelTool::Bridge => {}
                    _ => {
                        self.pick_panel_tab_at(raw);
                    }
                }
            }
            return true;
        }
        // Left adds a vertex; the right button confirmed the trace on its
        // press, before this click was looked at.
        if self.trace_armed() {
            if !secondary {
                self.trace_click(world);
            }
            return true;
        }
        // A region slit started by the trim owns both buttons while it waits
        // for its two ends: the left click marks one, the right one leaves.
        if self.ui.trim_object.armed {
            if secondary {
                self.ui.trim_object.armed = false;
                self.refresh_overlay();
            } else {
                self.cut_at_click(raw);
            }
            return true;
        }
        // One trim tool. A left click on a trace, arc or region removes the
        // clicked piece; a left click on empty space starts a cut line, and
        // the second click ends it. The right button applies a finished line,
        // says a partial one needs two ends, and leaves when no line started.
        if self.pending == Some(Pending::Trim(TrimMode::Line)) {
            if !secondary {
                let target = self.ui.trim.start.is_none()
                    && self.pick_hits(raw).iter().any(|hit| {
                        self.board
                            .layers
                            .get(hit.layer)
                            .and_then(|layer| layer.objects.get(hit.object))
                            .is_some_and(|object| {
                                matches!(
                                    object.kind,
                                    ObjectKind::Trace | ObjectKind::Arc | ObjectKind::Region
                                )
                            })
                    });
                if target {
                    // The object is picked at the raw pointer: object snap may
                    // land on a nearby edge, and a trim aimed at one line must
                    // not jump to the border that happens to be nearest.
                    self.trim_span_at(raw);
                } else {
                    self.trim_click(world);
                }
                return true;
            }
            if !self.trim_ready() && self.ui.trim.start.is_none() {
                self.pending = None;
                self.leave_trim();
                self.refresh_overlay();
                return true;
            }
        }
        // An armed circle, ellipse or arc owns both buttons: left adds one
        // point of the gesture, right confirmed a complete one on its press.
        if self.round_armed() {
            if !secondary {
                self.round_click(world);
            }
            return true;
        }
        // An armed polygon owns both buttons: left adds a vertex or closes the
        // ring, right confirmed it on its press.
        if self.polygon_armed() {
            if !secondary {
                // A click closes the ring when it lands on its first point.
                let tolerance = 8.0 / self.camera.scale.max(1e-4);
                self.polygon_click(world, tolerance);
            }
            return true;
        }
        if self.text_armed() {
            // Waiting for a box: a click is not a pick and not a box.
            return true;
        }
        if self.ui.library_place.armed() {
            // Left drops another copy and keeps the tool; the right button is
            // the confirmation, so it places at the pointer and leaves.
            self.place_library_at(world, secondary);
            return true;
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
            return true;
        }
        false
    }

    pub(crate) fn pick_at(&mut self, world: [f32; 2], additive: bool) {
        let hits = self.pick_hits(world);
        let same = self.pick_cycle.is_same(world, *self.camera);
        let index = next_pick_index(same, self.pick_cycle.index, hits.len());
        self.pick_cycle.at = Some(world);
        self.pick_cycle.camera = Some(*self.camera);
        self.pick_cycle.index = index;
        self.pick_cycle.len = hits.len();
        let picked = hits.get(index).copied();
        if self.pending == Some(Pending::DeletePart) {
            // A part has no board object of its own: a click on one of its pads
            // names the component by the pin that pad sits on.
            if let Some(hit) = picked {
                if let Some(part) = self.part_at_hit(hit) {
                    self.toggle_part_pick(part);
                } else {
                    self.saved = Some(self.localizer.tr("part-delete-needs-part"));
                }
            }
            self.refresh_overlay();
            return;
        }
        if self.pending.is_some() {
            // A waiting command collects objects instead of replacing them:
            // the picks may sit in different corners of the board, and a second
            // click on one takes it back out. Alignment is the exception: its
            // two picks are ordered, one per layer.
            if let Some(hit) = picked {
                // A command that asks for one kind of object refuses the
                // others as they are clicked, so the set never holds something
                // the command cannot apply to.
                if let Some(command) = self.pending
                    && let Some(layer) = self.board.layers.get(hit.layer)
                    && let Some(object) = layer.objects.get(hit.object)
                    && !commands::accepts(
                        command,
                        object.kind,
                        commands::LayerClass {
                            kind: layer.kind(),
                            side: layer.side,
                        },
                    )
                {
                    self.saved = Some(self.localizer.tr(commands::refusal_key(command)));
                    return;
                }
                if self.pending == Some(Pending::Align) {
                    self.align_pick(hit);
                } else {
                    toggle_hit(&mut self.selection, &mut self.multi_selection, hit);
                }
            }
        } else if additive {
            // Ctrl+click adds or removes one object and leaves everything else
            // selected. A miss on bare board changes nothing, so the set is not
            // lost when the pointer is a few pixels off.
            if let Some(hit) = picked {
                toggle_hit(&mut self.selection, &mut self.multi_selection, hit);
            }
        } else {
            self.selection = picked;
            self.multi_selection.clear();
            // A click on bare board clears the part highlight with the rest.
            if picked.is_none() {
                self.editors.component_selection = None;
            }
        }
        self.refresh_overlay();
    }

    /// Selects every object whose aperture is enabled in the selection filter.
    ///
    /// Regions and zero-code objects are left out: the Apertures tab lists
    /// D-codes, and "checked" only means a code that appears there.
    pub(crate) fn select_checked_apertures(&mut self) {
        let visible = self.visible_flags();
        let mut hits = Vec::new();
        for (index, layer) in self.board.layers.iter().enumerate() {
            if !visible.get(index).copied().unwrap_or(true)
                || !self.filter.allows_layer(index, layer.kind())
            {
                continue;
            }
            for (object_index, object) in layer.objects.iter().enumerate() {
                if object.aperture != 0
                    && self.filter.allows_aperture(object.aperture)
                    && self
                        .filter
                        .allows_net(self.net_cache.net_of(index, object_index))
                {
                    hits.push(Hit {
                        layer: index,
                        object: object_index,
                    });
                }
            }
        }
        hits.sort_by_key(|hit| self.index.rank(&self.board, *hit));
        self.pick_cycle = PickCycle::default();
        self.selection = hits.first().copied();
        self.multi_selection = hits;
        self.refresh_overlay();
    }

    /// Selects every visible object whose bounds intersect the rubber band.
    ///
    /// A band drawn while a command waits collects for that command: the hit
    /// becomes part of the set the clicks are building, and the status line
    /// counts it there. The pick index is dropped with the picks, so a click
    /// after a box starts at the best object again.
    pub(crate) fn select_area(
        &mut self,
        from: egui::Pos2,
        to: egui::Pos2,
        rect: egui::Rect,
        ppp: f32,
        additive: bool,
    ) {
        let viewport = [rect.width() * ppp, rect.height() * ppp];
        let corner = |point: egui::Pos2| {
            self.camera.screen_to_world(
                [(point.x - rect.min.x) * ppp, (point.y - rect.min.y) * ppp],
                viewport,
            )
        };
        let a = corner(from);
        let b = corner(to);
        // A panel tool takes the band before the board does: Place stages one
        // tab per cut line inside it, the others add every tab the band
        // catches to the set the right button will confirm.
        if let Some(tool) = self.ui.tab.armed_tool() {
            match tool {
                crate::panels::PanelTool::Place => {
                    self.stage_tab_box(a, b);
                }
                // A bridge is drawn by its drag, not by a rubber band.
                crate::panels::PanelTool::Bridge => {}
                _ => {
                    self.pick_panel_tab_box(a, b);
                }
            }
            return;
        }
        let min_x = (a[0].min(b[0]) * 1_000_000.0) as i64;
        let max_x = (a[0].max(b[0]) * 1_000_000.0) as i64;
        let min_y = (a[1].min(b[1]) * 1_000_000.0) as i64;
        let max_y = (a[1].max(b[1]) * 1_000_000.0) as i64;

        let visible = self.visible_flags();
        let mut hits = Vec::new();
        for (index, layer) in self.board.layers.iter().enumerate() {
            if !visible.get(index).copied().unwrap_or(true)
                || !self.filter.allows_layer(index, layer.kind())
            {
                continue;
            }
            for (object_index, object) in layer.objects.iter().enumerate() {
                let Some(bounds) = layer.object_bounds_geometry(object) else {
                    continue;
                };
                // The box is a cheap prefilter; the geometry below is the
                // answer, because a diagonal trace can pass beside a band its
                // box crosses.
                if bounds.max().x.get() < min_x
                    || bounds.min().x.get() > max_x
                    || bounds.max().y.get() < min_y
                    || bounds.min().y.get() > max_y
                {
                    continue;
                }
                if object_meets_band(layer, object, (min_x, min_y, max_x, max_y))
                    && self.filter.allows_aperture(object.aperture)
                    && self
                        .filter
                        .allows_net(self.net_cache.net_of(index, object_index))
                {
                    hits.push(Hit {
                        layer: index,
                        object: object_index,
                    });
                }
            }
        }
        // Best first: a copper pad owns the inspector, not an alphabetical
        // mask layer that happens to come first in the board.
        hits.sort_by_key(|hit| self.index.rank(&self.board, *hit));
        self.pick_cycle = PickCycle::default();
        // The command decides which kinds may join, so the band carries the
        // kind of every object it caught.
        let found: Vec<BoxHit> = hits
            .into_iter()
            .filter_map(|hit| {
                let layer = self.board.layers.get(hit.layer)?;
                let object = layer.objects.get(hit.object)?;
                Some(BoxHit {
                    hit,
                    kind: object.kind,
                    layer: commands::LayerClass {
                        kind: layer.kind(),
                        side: layer.side,
                    },
                })
            })
            .collect();
        apply_boxed(
            &mut self.selection,
            &mut self.multi_selection,
            found,
            self.pending,
            additive,
        );
        self.refresh_overlay();
    }
}

/// Whether an object's own geometry meets the band, not just its bounding box.
///
/// The band used to test bounding boxes, so a trace running across the corner of
/// a dense area was caught by a band it never entered: its box overlapped even
/// when its line did not. A flash keeps the box test (the aperture's box is its
/// shape), every other object is tested along its centreline, grown by half its
/// stroke, and a filled region also passes when it encloses the band.
fn object_meets_band(
    layer: &etcharion_model::Layer,
    object: &etcharion_model::GraphicObject,
    band: (i64, i64, i64, i64),
) -> bool {
    let (min_x, min_y, max_x, max_y) = band;
    let boxed = |bounds: etcharion_model::BBox| {
        bounds.max().x.get() >= min_x
            && bounds.min().x.get() <= max_x
            && bounds.max().y.get() >= min_y
            && bounds.min().y.get() <= max_y
    };
    if object.kind == etcharion_model::ObjectKind::Flash {
        return layer.object_bounds_geometry(object).is_some_and(boxed);
    }
    let half = object.width.get() / 2;
    let (left, right) = (min_x - half, max_x + half);
    let (bottom, top) = (min_y - half, max_y + half);
    let points = layer.object_points(object);
    let Some(&first) = points.first() else {
        return false;
    };
    if points.len() == 1 {
        return first.x.get() >= left
            && first.x.get() <= right
            && first.y.get() >= bottom
            && first.y.get() <= top;
    }
    let mut previous = first;
    for &point in &points[1..] {
        if segment_meets_band(previous, point, left, bottom, right, top) {
            return true;
        }
        previous = point;
    }
    // A filled region that surrounds the band touches none of its edges from
    // outside; the corners are enough to tell.
    object.kind == etcharion_model::ObjectKind::Region
        && [(left, bottom), (right, bottom), (right, top), (left, top)]
            .into_iter()
            .any(|(x, y)| point_in_ring(points, x, y))
}

/// Whether the segment `a`–`b` meets the axis-aligned box, Liang–Barsky.
fn segment_meets_band(
    a: etcharion_model::Point,
    b: etcharion_model::Point,
    left: i64,
    bottom: i64,
    right: i64,
    top: i64,
) -> bool {
    let (x0, y0) = (a.x.get() as f64, a.y.get() as f64);
    let (x1, y1) = (b.x.get() as f64, b.y.get() as f64);
    let (dx, dy) = (x1 - x0, y1 - y0);
    let (mut enter, mut exit) = (0.0_f64, 1.0_f64);
    for (p, q) in [
        (-dx, x0 - left as f64),
        (dx, right as f64 - x0),
        (-dy, y0 - bottom as f64),
        (dy, top as f64 - y0),
    ] {
        if p == 0.0 {
            if q < 0.0 {
                return false;
            }
            continue;
        }
        let at = q / p;
        if p < 0.0 {
            if at > exit {
                return false;
            }
            enter = enter.max(at);
        } else {
            if at < enter {
                return false;
            }
            exit = exit.min(at);
        }
    }
    true
}

/// Even-odd point-in-ring, for a region that may enclose the band.
fn point_in_ring(points: &[etcharion_model::Point], x: i64, y: i64) -> bool {
    let (x, y) = (x as f64, y as f64);
    let mut inside = false;
    let mut j = points.len() - 1;
    for i in 0..points.len() {
        let (xi, yi) = (points[i].x.get() as f64, points[i].y.get() as f64);
        let (xj, yj) = (points[j].x.get() as f64, points[j].y.get() as f64);
        if (yi > y) != (yj > y) && x < (xj - xi) * (y - yi) / (yj - yi) + xi {
            inside = !inside;
        }
        j = i;
    }
    inside
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::Picks;
    use etcharion_model::LayerSide;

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

    /// A layer with one object, for the band tests.
    fn one(kind: ObjectKind, points: &[(f64, f64)]) -> etcharion_model::Layer {
        let mut layer = etcharion_model::Layer::new(
            "F.Cu",
            etcharion_model::LayerKind::Copper,
            etcharion_model::LayerSide::Top,
        );
        let points: Vec<etcharion_model::Point> = points
            .iter()
            .map(|(x, y)| {
                etcharion_model::Point::new(
                    etcharion_model::Nm::new((x * 1e6) as i64),
                    etcharion_model::Nm::new((y * 1e6) as i64),
                )
            })
            .collect();
        layer.add_object(kind, 0, etcharion_model::Nm::new(100_000), &points, &[]);
        layer
    }

    /// A band in millimetres as the nanometre tuple the selection uses.
    fn band(x0: f64, y0: f64, x1: f64, y1: f64) -> (i64, i64, i64, i64) {
        (
            (x0 * 1e6) as i64,
            (y0 * 1e6) as i64,
            (x1 * 1e6) as i64,
            (y1 * 1e6) as i64,
        )
    }

    #[test]
    fn a_band_ignores_a_trace_it_does_not_touch() {
        // The box of this diagonal covers the band, the line does not: the old
        // bounding-box test caught it.
        let layer = one(ObjectKind::Trace, &[(0.0, 0.0), (10.0, 10.0)]);
        let object = &layer.objects[0];
        assert!(
            !object_meets_band(&layer, object, band(4.0, 0.0, 6.0, 1.0)),
            "a trace beside the band stays out"
        );
        assert!(
            object_meets_band(&layer, object, band(4.0, 4.0, 6.0, 6.0)),
            "a band the line crosses takes it"
        );
    }

    #[test]
    fn a_band_takes_a_trace_that_crosses_it() {
        let layer = one(ObjectKind::Trace, &[(4.0, -1.0), (4.0, 2.0)]);
        assert!(object_meets_band(
            &layer,
            &layer.objects[0],
            band(4.0, 0.0, 6.0, 1.0)
        ));
    }

    #[test]
    fn a_region_that_surrounds_the_band_is_taken() {
        let layer = one(
            ObjectKind::Region,
            &[(0.0, 0.0), (10.0, 0.0), (10.0, 10.0), (0.0, 10.0)],
        );
        assert!(object_meets_band(
            &layer,
            &layer.objects[0],
            band(4.0, 4.0, 6.0, 6.0)
        ));
        assert!(!object_meets_band(
            &layer,
            &layer.objects[0],
            band(20.0, 20.0, 22.0, 22.0)
        ));
    }

    #[test]
    fn a_band_ignores_an_object_outside_it() {
        let layer = one(ObjectKind::Trace, &[(20.0, 20.0), (22.0, 22.0)]);
        assert!(!object_meets_band(
            &layer,
            &layer.objects[0],
            band(4.0, 0.0, 6.0, 1.0)
        ));
    }

    #[test]
    fn a_switched_off_aperture_is_out_of_reach() {
        let mut filter = crate::SelectionFilter::default();
        assert!(filter.allows_aperture(167));
        filter.apertures_off.insert(167);
        assert!(!filter.allows_aperture(167));
        assert!(filter.allows_aperture(168));
        assert!(filter.allows_aperture(0), "regions stay reachable");
    }

    fn boxed(layer: usize, object: usize, kind: ObjectKind) -> BoxHit {
        BoxHit {
            hit: Hit { layer, object },
            kind,
            layer: commands::LayerClass {
                kind: LayerKind::Copper,
                side: LayerSide::Top,
            },
        }
    }

    fn boxed_on(
        layer: usize,
        object: usize,
        kind: ObjectKind,
        kind_of_layer: LayerKind,
        side: LayerSide,
    ) -> BoxHit {
        BoxHit {
            hit: Hit { layer, object },
            kind,
            layer: commands::LayerClass {
                kind: kind_of_layer,
                side,
            },
        }
    }

    fn count(primary: Option<Hit>, multi: Vec<Hit>) -> usize {
        Picks::from_selection(primary, multi).count()
    }

    #[test]
    fn a_box_with_delete_armed_collects_every_kind_it_caught() {
        let found = vec![
            boxed(0, 0, ObjectKind::Trace),
            boxed(0, 1, ObjectKind::Trace),
            boxed(1, 0, ObjectKind::Polygon),
        ];
        let (mut primary, mut multi) = (None, Vec::new());
        let added = apply_boxed(
            &mut primary,
            &mut multi,
            found,
            Some(Pending::Delete),
            false,
        );
        assert_eq!(added, 3, "the box put all three in the command's set");
        let picks = Picks::from_selection(primary, multi);
        assert_eq!(picks.count(), 3);
        assert!(
            picks.targets().contains(&(1, 0)),
            "the polygon on the other layer is a mark too"
        );
    }

    #[test]
    fn a_box_with_the_object_trim_armed_takes_only_what_it_can_cut() {
        let found = vec![
            boxed(0, 0, ObjectKind::Flash),
            boxed(0, 1, ObjectKind::Trace),
            boxed(1, 0, ObjectKind::Polygon),
        ];
        let (mut primary, mut multi) = (None, Vec::new());
        let added = apply_boxed(
            &mut primary,
            &mut multi,
            found,
            Some(Pending::Trim(TrimMode::Object)),
            false,
        );
        assert_eq!(added, 1);
        assert_eq!(
            primary,
            Some(Hit {
                layer: 0,
                object: 1
            })
        );
        assert!(multi.is_empty(), "the pad and the polygon were passed over");
    }

    #[test]
    fn a_box_armed_for_the_stencil_aperture_takes_only_outer_copper_flashes() {
        let found = vec![
            boxed_on(0, 0, ObjectKind::Flash, LayerKind::Copper, LayerSide::Top),
            boxed_on(
                1,
                0,
                ObjectKind::Flash,
                LayerKind::Copper,
                LayerSide::Bottom,
            ),
            boxed_on(2, 0, ObjectKind::Flash, LayerKind::Copper, LayerSide::Inner),
            boxed_on(3, 0, ObjectKind::Flash, LayerKind::Paste, LayerSide::Top),
            boxed_on(4, 0, ObjectKind::Trace, LayerKind::Copper, LayerSide::Top),
        ];
        let (mut primary, mut multi) = (None, Vec::new());
        let added = apply_boxed(
            &mut primary,
            &mut multi,
            found,
            Some(Pending::StencilAperture),
            false,
        );
        assert_eq!(added, 2, "only the two outer pads joined the set");
        let picks = Picks::from_selection(primary, multi);
        assert_eq!(picks.count(), 2);
        assert!(picks.targets().contains(&(0, 0)));
        assert!(picks.targets().contains(&(1, 0)));
    }

    #[test]
    fn a_box_that_catches_nothing_keeps_the_command_set() {
        let marked = Hit {
            layer: 2,
            object: 5,
        };
        let (mut primary, mut multi) = (Some(marked), Vec::new());
        let added = apply_boxed(
            &mut primary,
            &mut multi,
            Vec::<BoxHit>::new(),
            Some(Pending::Delete),
            false,
        );
        assert_eq!(added, 0);
        assert_eq!(primary, Some(marked));
        assert!(multi.is_empty());
    }

    #[test]
    fn a_second_box_joins_the_command_set_without_doubling() {
        let first = boxed(0, 0, ObjectKind::Trace);
        let (mut primary, mut multi) = (None, Vec::new());
        apply_boxed(
            &mut primary,
            &mut multi,
            vec![first],
            Some(Pending::Delete),
            false,
        );
        let added = apply_boxed(
            &mut primary,
            &mut multi,
            vec![first, boxed(0, 1, ObjectKind::Trace)],
            Some(Pending::Delete),
            false,
        );
        assert_eq!(added, 1, "the object already in the set is not added twice");
        assert_eq!(count(primary, multi), 2);
    }

    #[test]
    fn a_box_without_a_command_still_replaces_the_selection() {
        let found = vec![
            boxed(0, 0, ObjectKind::Trace),
            boxed(0, 1, ObjectKind::Trace),
            boxed(1, 0, ObjectKind::Polygon),
        ];
        let (mut primary, mut multi) = (None, Vec::new());
        let added = apply_boxed(&mut primary, &mut multi, found, None, false);
        assert_eq!(added, 3);
        assert_eq!(
            primary,
            Some(Hit {
                layer: 0,
                object: 0
            })
        );
        assert_eq!(multi.len(), 3, "a plain box keeps the whole area");
    }
}
