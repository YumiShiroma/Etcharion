//! The Trim tool: one collected object, or a line across everything it crosses.
//!
//! The tool has two modes and one home. `Line` is the drawn line: the first
//! click fixes one end, the second the other, and the right button applies;
//! nothing changes before that. While the pointer moves, the line is dashed and
//! every crossing it would cut is marked. `Object` is the typed cut: one clicked
//! trace or region opens the form in `windows/cut.rs` on the right button and
//! applies through the same `ops` command. The mode lives here, in session
//! state: it is a gesture, not a stored preference.

use etcharion_model::{Nm, ObjectKind, Point};

use crate::*;

/// The gap removed at every crossing, matching the cut form's default.
const TRIM_GAP_MM: f64 = 0.2;

/// Which gesture the Trim tool runs.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum TrimMode {
    /// Collect one trace or region and cut it at a typed point or line.
    Object,
    /// Draw a line and cut every object it crosses.
    #[default]
    Line,
}

impl TrimMode {
    /// Every mode, in the order the strip's chips are drawn.
    pub(crate) const ALL: [Self; 2] = [Self::Object, Self::Line];

    /// The mode a fresh session starts in for `mode`.
    ///
    /// DFM works on one finding's trace, so it opens in Object; the three
    /// manufacturing modes open in Line, which needs no collection.
    pub(crate) const fn default_for(mode: Mode) -> Self {
        if matches!(mode, Mode::Dfm) {
            Self::Object
        } else {
            Self::Line
        }
    }

    /// The localisation key of the mode's chip.
    pub(crate) const fn label_key(self) -> &'static str {
        match self {
            Self::Object => "trim-mode-object",
            Self::Line => "trim-mode-line",
        }
    }
}

/// The trim tool's state: its mode and the two ends it has clicked.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct TrimUi {
    /// Which gesture the armed tool runs.
    pub(crate) mode: TrimMode,
    /// The first click of the line, in world millimetres.
    pub(crate) start: Option<[f32; 2]>,
    /// The second click of the line, in world millimetres.
    pub(crate) end: Option<[f32; 2]>,
}

impl Default for TrimUi {
    fn default() -> Self {
        Self {
            mode: TrimMode::Line,
            start: None,
            end: None,
        }
    }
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

    /// Drops both ends, keeping the chosen mode.
    pub(crate) fn clear(&mut self) {
        self.start = None;
        self.end = None;
    }

    /// Switches to `mode` and drops the clicks a line had collected.
    pub(crate) fn switch(&mut self, mode: TrimMode) {
        self.mode = mode;
        self.clear();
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

    /// Drops any object-mode click or region arm the tool was waiting on.
    pub(crate) fn leave_trim_object(&mut self) {
        self.ui.trim_object.armed = false;
        self.ui.trim_object.pending = None;
        self.ui.trim_object.region_ready = false;
    }

    /// The armed Trim tool's mode, for the parameter strip.
    ///
    /// The object branch also covers the region cut, which stays armed after
    /// the dialog closes so its second click can still land.
    pub(crate) fn trim_mode(&self) -> Option<TrimMode> {
        match self.pending {
            Some(Pending::Trim(mode)) => Some(mode),
            _ if self.ui.trim_object.armed || self.ui.trim_object.open => Some(TrimMode::Object),
            _ => None,
        }
    }

    /// Switches the Trim tool's mode, dropping the clicks and picks in progress.
    ///
    /// The tool stays armed, so the next click belongs to the new gesture; a
    /// stale object or line end from the old one would make it ambiguous.
    pub(crate) fn switch_trim_mode(&mut self, mode: TrimMode) {
        if self.ui.trim.mode == mode {
            return;
        }
        let form_open = self.ui.trim_object.open;
        self.ui.trim.switch(mode);
        self.leave_trim_object();
        self.ui.trim_object.open = false;
        self.ui.trim_object.region = false;
        // Switching away from an open form cancels that cut and arms the new
        // gesture, so the strip does not vanish under the pointer; an already
        // armed tool keeps its arm and changes only the mode.
        if form_open || matches!(self.pending, Some(Pending::Trim(_))) {
            self.pending = Some(Pending::Trim(mode));
        }
        self.clear_selection();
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
            Err(error) => self.saved = Some(self.edit_error_text(&error)),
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
        if self.pending != Some(Pending::Trim(TrimMode::Line)) {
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
        crossings(&self.board, &self.index, &self.visible_flags(), from, to)
    }
}

/// Every place the line crosses a trace, arc, polygon or region.
///
/// The scan used to walk every object of every visible layer and every segment
/// of each, once per frame while the second trim point followed the pointer:
/// 11–38 ms on a 32 000-object board. The pick index answers the same question
/// from the line's own box, and an object that cannot reach the line is rejected
/// by its own box before a segment is tested. The crossings are the ones the
/// old scan found, at the same points, in the same order: hits come back sorted
/// by layer and object, so a shared code still lands where it used to.
pub(crate) fn crossings(
    board: &etcharion_model::Board,
    index: &etcharion_render::PickIndex,
    visible: &[bool],
    from: [f32; 2],
    to: [f32; 2],
) -> Vec<[f32; 2]> {
    let (low, high) = line_box(from, to);
    let mut hits = index.query(board, low, high, visible, None, usize::MAX);
    hits.sort_by_key(|hit| (hit.layer, hit.object));
    let mut crossings: Vec<[f32; 2]> = Vec::new();
    for hit in hits {
        let Some(layer) = board.layers.get(hit.layer) else {
            continue;
        };
        let Some(object) = layer.objects.get(hit.object) else {
            continue;
        };
        if !matches!(
            object.kind,
            ObjectKind::Trace | ObjectKind::Arc | ObjectKind::Polygon | ObjectKind::Region
        ) {
            continue;
        }
        for pair in layer.object_points(object).windows(2) {
            let a = world_mm(pair[0]);
            let b = world_mm(pair[1]);
            // The object's box reached the line; this segment's may not. One
            // comparison per segment is cheaper than the intersection test.
            if !segment_box_hits(a, b, low, high) {
                continue;
            }
            let Some(crossing) = segment_crossing(a, b, from, to) else {
                continue;
            };
            if !crossings.iter().any(|known| {
                (known[0] - crossing[0]).abs() < 1e-6 && (known[1] - crossing[1]).abs() < 1e-6
            }) {
                crossings.push(crossing);
            }
        }
    }
    crossings
}

/// The world box a trim line covers, in model points, grown by a nanometre.
///
/// A segment that crosses the line has a box that meets this one, so the index
/// can answer with the candidates and nothing is missed at the ends. The growth
/// keeps an exactly touching box inside the query, which is the one case an
/// exclusive comparison could drop.
fn line_box(from: [f32; 2], to: [f32; 2]) -> (Point, Point) {
    let grow = 1.0e-6_f32;
    let min_x = from[0].min(to[0]) - grow;
    let max_x = from[0].max(to[0]) + grow;
    let min_y = from[1].min(to[1]) - grow;
    let max_y = from[1].max(to[1]) + grow;
    (world_point([min_x, min_y]), world_point([max_x, max_y]))
}

/// Whether a segment's own box can meet the line's box at all.
fn segment_box_hits(a: [f32; 2], b: [f32; 2], low: Point, high: Point) -> bool {
    let (low, high) = (world_mm(low), world_mm(high));
    a[0].max(b[0]) >= low[0]
        && a[1].max(b[1]) >= low[1]
        && a[0].min(b[0]) <= high[0]
        && a[1].min(b[1]) <= high[1]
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
    fn a_mode_switch_drops_the_clicks_in_progress() {
        let mut trim = TrimUi::default();
        trim.click([1.0, 2.0]);
        trim.click([3.0, 4.0]);
        assert!(trim.line().is_some());
        trim.switch(TrimMode::Object);
        assert_eq!(trim.mode, TrimMode::Object);
        assert_eq!(trim.start, None);
        assert_eq!(trim.end, None);
        trim.switch(TrimMode::Line);
        assert_eq!(trim.mode, TrimMode::Line);
    }

    #[test]
    fn each_editor_mode_opens_in_its_own_gesture() {
        assert_eq!(TrimMode::default_for(Mode::Dfm), TrimMode::Object);
        for mode in [Mode::Cam, Mode::Panelize, Mode::Stencil] {
            assert_eq!(
                TrimMode::default_for(mode),
                TrimMode::Line,
                "{mode:?} draws a line across the board"
            );
        }
        assert_eq!(TrimUi::default().mode, TrimMode::Line);
    }

    /// A deterministic board of mixed objects, for comparing two scans.
    fn fixture(layers: usize, per_layer: usize) -> Board {
        let mut board = Board::new();
        let mut seed = 0x2545_f491_4f6c_dd1d_u64;
        let mut next = |limit: i64| {
            seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
            (seed >> 33) as i64 % limit
        };
        for layer_index in 0..layers {
            let mut layer = etcharion_model::Layer::new(
                format!("L{layer_index}"),
                if layer_index % 3 == 0 {
                    LayerKind::Copper
                } else {
                    LayerKind::Silkscreen
                },
                etcharion_model::LayerSide::Top,
            );
            layer.apertures.insert(
                10,
                etcharion_model::Aperture {
                    code: 10,
                    shape: etcharion_model::ApertureShape::Circle {
                        diameter: Nm::new(300_000),
                    },
                },
            );
            for object in 0..per_layer {
                // A dense board: small objects on a 300 mm field, so a trim
                // line across it meets a small share of them instead of the
                // bounding box of every one.
                let x = Nm::new(next(300) * 1_000_000);
                let y = Nm::new(next(300) * 1_000_000);
                let kind = match object % 5 {
                    0 => ObjectKind::Trace,
                    1 => ObjectKind::Arc,
                    2 => ObjectKind::Polygon,
                    3 => ObjectKind::Region,
                    _ => ObjectKind::Flash,
                };
                let dx = Nm::new(next(20) * 100_000 - 1_000_000);
                let dy = Nm::new(next(20) * 100_000 - 1_000_000);
                let points = if kind == ObjectKind::Flash {
                    vec![Point::new(x, y)]
                } else {
                    vec![
                        Point::new(x, y),
                        Point::new(x + dx, y + dy),
                        Point::new(x + dx - dy, y + dy + dx),
                    ]
                };
                layer.add_object(kind, 10, Nm::new(200_000), &points, &[]);
            }
            board.push(layer);
        }
        board
    }

    /// The scan this replaced: every object of every visible layer, every
    /// segment, no box reject.
    fn slow_crossings(
        board: &Board,
        visible: &[bool],
        from: [f32; 2],
        to: [f32; 2],
    ) -> Vec<[f32; 2]> {
        let mut crossings: Vec<[f32; 2]> = Vec::new();
        for (layer_index, layer) in board.layers.iter().enumerate() {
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
                for pair in layer.object_points(object).windows(2) {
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

    fn sorted(mut crossings: Vec<[f32; 2]>) -> Vec<[f32; 2]> {
        crossings.sort_by(|left, right| {
            left[0]
                .total_cmp(&right[0])
                .then(left[1].total_cmp(&right[1]))
        });
        crossings
    }

    #[test]
    fn the_indexed_scan_finds_the_same_crossings_as_the_full_walk() {
        let board = fixture(6, 120);
        let index = PickIndex::build(&board);
        // One layer hidden, so visibility is part of the answer too.
        let mut visible = vec![true; board.layers.len()];
        visible[2] = false;
        for line in [
            ([10.0, 10.0], [250.0, 240.0]),
            ([0.0, 150.0], [300.0, 150.0]),
            ([150.0, 5.0], [150.0, 295.0]),
            ([5.0, 5.0], [15.0, 9.0]),
        ] {
            let before = slow_crossings(&board, &visible, line.0, line.1);
            let after = crossings(&board, &index, &visible, line.0, line.1);
            assert_eq!(
                sorted(before),
                sorted(after),
                "the indexed scan must find the same crossings for {line:?}"
            );
        }
    }

    #[test]
    fn a_line_that_crosses_nothing_finds_nothing() {
        let board = fixture(2, 20);
        let index = PickIndex::build(&board);
        let visible = vec![true; board.layers.len()];
        assert!(
            crossings(&board, &index, &visible, [-5.0, -5.0], [-4.0, -4.0]).is_empty(),
            "no object lies outside the fixture's own box"
        );
    }

    /// The measurement behind `docs/metrics-log.md` 0.0.833.
    ///
    /// The full walk against the indexed scan, on a fixture of the audit's size,
    /// for the same line. Debug figures are the ones the audit quotes.
    #[test]
    #[ignore]
    fn a_trim_line_measures_the_full_walk_against_the_index() {
        let board = fixture(8, 4_000);
        let objects = board.object_count();
        let index = PickIndex::build(&board);
        let visible = vec![true; board.layers.len()];
        let line = ([0.0, 150.0], [300.0, 150.0]);
        let mut before = Vec::new();
        let mut after = Vec::new();
        for _ in 0..10 {
            let start = std::time::Instant::now();
            let found = slow_crossings(&board, &visible, line.0, line.1);
            before.push(start.elapsed().as_secs_f64() * 1e3);
            let start = std::time::Instant::now();
            let indexed = crossings(&board, &index, &visible, line.0, line.1);
            after.push(start.elapsed().as_secs_f64() * 1e3);
            assert_eq!(sorted(found), sorted(indexed));
        }
        before.sort_by(f64::total_cmp);
        after.sort_by(f64::total_cmp);
        println!(
            "{objects} objects, one trim line: {:.3} ms -> {:.4} ms",
            before[5], after[5]
        );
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
