//! Drawing a trim line and showing what it will cut.
//!
//! The tool is like every other command: choose it, then click. The first click
//! fixes one end, the second the other, and the right button applies; nothing
//! changes before that. While the pointer moves, the line is dashed and every
//! crossing it would cut is marked, so the operator sees the result before it
//! happens.

use etcharion_model::{Nm, ObjectKind, Point};

use crate::*;

/// The gap removed at every crossing, matching the Cut dialog's default.
const TRIM_GAP_MM: f64 = 0.2;

/// The two ends the trim tool has clicked.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct TrimUi {
    /// The first click, in world millimetres.
    pub(crate) start: Option<[f32; 2]>,
    /// The second click, in world millimetres.
    pub(crate) end: Option<[f32; 2]>,
}

impl TrimUi {
    /// One left click: the start, then the end, then a fresh line.
    pub(crate) fn click(&mut self, world: [f32; 2]) {
        if self.start.is_none() {
            self.start = Some(world);
        } else if self.end.is_none() {
            self.end = Some(world);
        } else {
            self.start = Some(world);
            self.end = None;
        }
    }

    /// The line, once both ends are clicked.
    pub(crate) fn line(&self) -> Option<([f32; 2], [f32; 2])> {
        Some((self.start?, self.end?))
    }

    /// Drops both ends.
    pub(crate) fn clear(&mut self) {
        *self = Self::default();
    }
}

impl Shell {
    /// Whether the trim line has both ends.
    pub(crate) fn trim_ready(&self) -> bool {
        self.ui.trim.line().is_some()
    }

    /// A left click while the trim tool is armed.
    pub(crate) fn trim_click(&mut self, world: [f32; 2]) {
        self.ui.trim.click(world);
        self.refresh_overlay();
    }

    /// Leaves the line; the next arm starts fresh.
    pub(crate) fn leave_trim(&mut self) {
        self.ui.trim.clear();
        self.refresh_overlay();
    }

    /// What the status line asks for at this stage of the gesture.
    pub(crate) fn trim_prompt(&self) -> String {
        let key = if self.ui.trim.start.is_none() {
            "trim-click-start"
        } else if self.ui.trim.end.is_none() {
            "trim-click-end"
        } else {
            "trim-ready"
        };
        self.localizer.tr(key)
    }

    /// Applies the line to every visible layer as one undo step.
    pub(crate) fn apply_trim_line(&mut self) {
        if self.panel_read_only() {
            return;
        }
        let Some((from, to)) = self.ui.trim.line() else {
            self.saved = Some(self.localizer.tr("trim-needs-two"));
            return;
        };
        let length = ((to[0] - from[0]).powi(2) + (to[1] - from[1]).powi(2)).sqrt();
        if length < 1e-4 {
            self.saved = Some(self.localizer.tr("trim-nothing"));
            self.leave_trim();
            return;
        }
        let visible = self.visible_flags();
        let layers: Vec<usize> = visible
            .iter()
            .enumerate()
            .filter(|(_, shown)| **shown)
            .map(|(index, _)| index)
            .collect();
        let report = etcharion_ops::trim_line_on(
            &mut self.board,
            &mut self.history,
            world_point(from),
            world_point(to),
            Nm::from_mm(TRIM_GAP_MM),
            &layers,
        );
        match report {
            Ok(report) if report.changed() => {
                self.selection = None;
                self.multi_selection.clear();
                self.rebuild();
                let mut text = format!("{} {}", report.pieces, self.localizer.tr("trim-pieces"));
                if report.skipped > 0 {
                    text.push_str(&format!(
                        " · {} {}",
                        report.skipped,
                        self.localizer.tr("trim-skipped")
                    ));
                }
                self.saved = Some(text);
            }
            Ok(report) => {
                self.saved = Some(if report.skipped > 0 {
                    format!("{} {}", report.skipped, self.localizer.tr("trim-skipped"))
                } else {
                    self.localizer.tr("trim-nothing")
                });
            }
            Err(error) => self.saved = Some(error.to_string()),
        }
        self.leave_trim();
    }

    /// The line and its crossings, drawn while the tool waits.
    pub(crate) fn paint_trim_preview(
        &self,
        painter: &egui::Painter,
        rect: egui::Rect,
        pixels_per_point: f32,
    ) {
        if self.pending != Some(Pending::TrimLine) {
            return;
        }
        let Some(start) = self.ui.trim.start else {
            return;
        };
        let end = self.ui.trim.end.or(self.cursor.world).unwrap_or(start);
        let view = crate::view::View::new(*self.camera, rect, pixels_per_point);
        let to_point = |world: [f32; 2]| {
            let [x, y] = view.pixels(world);
            egui::pos2(
                rect.min.x + x / pixels_per_point,
                rect.min.y + y / pixels_per_point,
            )
        };
        let colour = self.theme.accent();
        if self.ui.trim.end.is_some() {
            painter.line_segment(
                [to_point(start), to_point(end)],
                egui::Stroke::new(2.0, colour),
            );
        } else {
            crate::draw_trace::dashed_line(painter, to_point(start), to_point(end), colour);
        }
        for crossing in self.trim_crossings(start, end) {
            let at = to_point(crossing);
            painter.circle_filled(at, 3.0, colour);
            painter.circle_stroke(at, 5.0, egui::Stroke::new(1.4, colour));
        }
    }

    /// Every place the line crosses a trace, arc, polygon or region in view.
    fn trim_crossings(&self, from: [f32; 2], to: [f32; 2]) -> Vec<[f32; 2]> {
        let visible = self.visible_flags();
        let mut crossings: Vec<[f32; 2]> = Vec::new();
        for (layer_index, layer) in self.board.layers.iter().enumerate() {
            if !visible.get(layer_index).copied().unwrap_or(true) {
                continue;
            }
            for object in &layer.objects {
                if !matches!(
                    object.kind,
                    ObjectKind::Trace | ObjectKind::Arc | ObjectKind::Polygon | ObjectKind::Region
                ) {
                    continue;
                }
                let points = layer.object_points(object);
                for pair in points.windows(2) {
                    let a = world_mm(pair[0]);
                    let b = world_mm(pair[1]);
                    let Some(crossing) = segment_crossing(a, b, from, to) else {
                        continue;
                    };
                    if !crossings.iter().any(|known| {
                        (known[0] - crossing[0]).abs() < 1e-6
                            && (known[1] - crossing[1]).abs() < 1e-6
                    }) {
                        crossings.push(crossing);
                    }
                }
            }
        }
        crossings
    }
}

/// A model point as world millimetres.
fn world_mm(point: Point) -> [f32; 2] {
    [point.x.get() as f32 / 1e6, point.y.get() as f32 / 1e6]
}

/// One point as world millimetres.
fn world_point(world: [f32; 2]) -> Point {
    Point::new(
        Nm::new((f64::from(world[0]) * 1e6) as i64),
        Nm::new((f64::from(world[1]) * 1e6) as i64),
    )
}

/// Where segment `a`–`b` crosses the line `from`–`to`, if it does.
fn segment_crossing(a: [f32; 2], b: [f32; 2], from: [f32; 2], to: [f32; 2]) -> Option<[f32; 2]> {
    let (rx, ry) = (to[0] - from[0], to[1] - from[1]);
    let (sx, sy) = (b[0] - a[0], b[1] - a[1]);
    let denom = rx * sy - ry * sx;
    if denom.abs() < 1e-9 {
        return None;
    }
    let (ax, ay) = (a[0] - from[0], a[1] - from[1]);
    let along = (ax * sy - ay * sx) / denom;
    let across = (ax * ry - ay * rx) / denom;
    if !(-1e-6..=1.0 + 1e-6).contains(&along) || !(1e-6..1.0 - 1e-6).contains(&across) {
        return None;
    }
    Some([from[0] + rx * along, from[1] + ry * along])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn two_clicks_fix_the_line_and_a_third_starts_a_new_one() {
        let mut trim = TrimUi::default();
        trim.click([1.0, 2.0]);
        assert_eq!(trim.start, Some([1.0, 2.0]));
        assert!(trim.line().is_none());
        trim.click([3.0, 4.0]);
        assert_eq!(trim.line(), Some(([1.0, 2.0], [3.0, 4.0])));
        trim.click([5.0, 6.0]);
        assert_eq!(trim.start, Some([5.0, 6.0]));
        assert!(trim.end.is_none(), "the third click begins again");
    }

    #[test]
    fn a_crossing_needs_both_segments_to_meet() {
        assert!(segment_crossing([0.0, 0.0], [10.0, 0.0], [5.0, -1.0], [5.0, 1.0]).is_some());
        assert!(
            segment_crossing([0.0, 0.0], [4.0, 0.0], [5.0, -1.0], [5.0, 1.0]).is_none(),
            "a segment that stops short is not crossed"
        );
        assert!(
            segment_crossing([0.0, 0.0], [10.0, 0.0], [5.0, 1.0], [5.0, 2.0]).is_none(),
            "the line must reach the segment"
        );
    }
}
