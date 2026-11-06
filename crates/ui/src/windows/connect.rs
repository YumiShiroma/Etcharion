//! Connecting two copper objects with a trace.

use crate::*;
use etcharion_model::{Nm, Point};

/// The connect dialog and its endpoints.
pub(crate) struct ConnectUi {
    /// Whether the dialog is open.
    pub(crate) open: bool,
    /// Copper layer the trace lands on.
    pub(crate) layer: usize,
    /// Trace width in millimetres.
    pub(crate) width_mm: f32,
    /// Start in nanometres.
    pub(crate) from: [i64; 2],
    /// End in nanometres.
    pub(crate) to: [i64; 2],
    /// The two objects the dialog was opened for.
    pub(crate) pair: (Option<Hit>, Option<Hit>),
    /// Objects the proposed trace would touch on its way, besides the two ends.
    pub(crate) crossings: usize,
}

impl Default for ConnectUi {
    fn default() -> Self {
        Self {
            open: false,
            layer: 0,
            width_mm: 0.25,
            from: [0, 0],
            to: [0, 0],
            pair: (None, None),
            crossings: 0,
        }
    }
}

impl Shell {
    /// Opens Connect for exactly two objects on one copper layer.
    pub(crate) fn open_connect_repair(&mut self) {
        if self.panel_read_only() {
            return;
        }
        let hits = self.selected_hits();
        if hits.len() != 2 {
            self.saved = Some(self.localizer.tr("connect-two"));
            return;
        }
        if hits[0].layer != hits[1].layer {
            self.saved = Some(self.localizer.tr("connect-same-layer"));
            return;
        }
        let Some(layer) = self.board.layers.get(hits[0].layer) else {
            return;
        };
        if layer.kind() != LayerKind::Copper {
            self.saved = Some(self.localizer.tr("connect-copper"));
            return;
        }
        let points = |hit: &Hit| {
            let object = layer.objects.get(hit.object)?;
            let points = layer.object_points(object);
            if points.len() > 512 {
                layer
                    .object_bounds_geometry(object)
                    .map(|bounds| vec![bounds.centre()])
            } else {
                Some(points.to_vec())
            }
        };
        let (Some(from), Some(to)) = (points(&hits[0]), points(&hits[1])) else {
            return;
        };
        let (from, to) = nearest_between(&from, &to).unwrap_or((from[0], to[0]));
        self.ui.connect.layer = hits[0].layer;
        self.ui.connect.from = [from.x.get(), from.y.get()];
        self.ui.connect.to = [to.x.get(), to.y.get()];
        self.ui.connect.pair = (Some(hits[0]), Some(hits[1]));
        self.ui.connect.crossings = connect_crossings(
            &self.board,
            hits[0].layer,
            self.ui.connect.from,
            self.ui.connect.to,
            self.ui.connect.width_mm,
            [hits[0].object, hits[1].object],
        );
        self.ui.connect.open = true;
    }

    /// The connect dialog.
    pub(crate) fn connect_window(&mut self, ctx: &egui::Context) {
        if !self.ui.connect.open {
            return;
        }
        let mut open = true;
        let mut apply = false;
        let mut cancel = false;
        let mut recount = false;
        let title = self.localizer.tr("connect-title");
        let width_label = self.localizer.tr("connect-width");
        let layer_label = self.localizer.tr("connect-layer");
        let hint = self.localizer.tr("connect-hint");
        let layer_name = self
            .board
            .layers
            .get(self.ui.connect.layer)
            .map_or_else(String::new, |layer| layer.name.clone());
        let cancel_label = self.localizer.tr("cancel");
        let apply_label = self.localizer.tr("dfm-waive-apply");
        egui::Window::new(title)
            .open(&mut open)
            .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
            .default_width(380.0)
            .resizable(false)
            .collapsible(false)
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label(layer_label);
                    ui.label(layer_name);
                });
                ui.horizontal(|ui| {
                    ui.label(width_label);
                    if ui
                        .add(
                            egui::DragValue::new(&mut self.ui.connect.width_mm)
                                .speed(0.01)
                                .range(0.05..=5.0)
                                .max_decimals(3)
                                .suffix(" mm"),
                        )
                        .changed()
                    {
                        recount = true;
                    }
                });
                if self.ui.connect.crossings > 0 {
                    ui.label(
                        egui::RichText::new(format!(
                            "{} {}",
                            self.ui.connect.crossings,
                            self.localizer.tr("connect-crossing")
                        ))
                        .size(9.5)
                        .color(self.theme.warn()),
                    );
                }
                ui.label(
                    egui::RichText::new(hint)
                        .size(9.5)
                        .color(self.theme.text_tertiary()),
                );
                ui.separator();
                ui.horizontal(|ui| {
                    if ui.button(cancel_label).clicked() {
                        cancel = true;
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.button(apply_label).clicked() {
                            apply = true;
                        }
                    });
                });
            });
        self.ui.connect.open = open && !cancel;
        if recount
            && let (Some(first), Some(second)) = (self.ui.connect.pair.0, self.ui.connect.pair.1)
        {
            self.ui.connect.crossings = connect_crossings(
                &self.board,
                self.ui.connect.layer,
                self.ui.connect.from,
                self.ui.connect.to,
                self.ui.connect.width_mm,
                [first.object, second.object],
            );
        }
        if apply {
            let width = Nm::new((self.ui.connect.width_mm as f64 * 1e6).round() as i64);
            let points = [
                Point::new(
                    Nm::new(self.ui.connect.from[0]),
                    Nm::new(self.ui.connect.from[1]),
                ),
                Point::new(
                    Nm::new(self.ui.connect.to[0]),
                    Nm::new(self.ui.connect.to[1]),
                ),
            ];
            match etcharion_ops::add_trace(
                &mut self.board,
                &mut self.history,
                self.ui.connect.layer,
                &points,
                width,
            ) {
                Ok(_) => {
                    self.rebuild();
                    self.saved = Some(self.localizer.tr("connect-done"));
                    self.ui.connect.open = false;
                }
                Err(error) => self.saved = Some(error.to_string()),
            }
        }
    }
}

/// How many other objects the proposed trace would touch.
///
/// The ends are excluded: the trace is supposed to meet them. Anything else on
/// the layer within the two strokes' half-widths is a possible short, and the
/// dialog says so before the trace is added.
fn connect_crossings(
    board: &etcharion_model::Board,
    layer_index: usize,
    from: [i64; 2],
    to: [i64; 2],
    width_mm: f32,
    skip: [usize; 2],
) -> usize {
    let Some(layer) = board.layers.get(layer_index) else {
        return 0;
    };
    let start = Point::new(Nm::new(from[0]), Nm::new(from[1]));
    let end = Point::new(Nm::new(to[0]), Nm::new(to[1]));
    let half = width_mm as f64 / 2.0 * 1e6;
    let mut count = 0usize;
    for (index, object) in layer.objects.iter().enumerate() {
        if skip.contains(&index) {
            continue;
        }
        let points = layer.object_points(object);
        let other = object.width.get() as f64 / 2.0;
        let touches = segments(points).into_iter().any(|segment| {
            let (left, right) = closest_on_segments((start, end), segment);
            let dx = (left.x.get() - right.x.get()) as f64;
            let dy = (left.y.get() - right.y.get()) as f64;
            dx.hypot(dy) <= half + other
        });
        if touches {
            count += 1;
        }
    }
    count
}

/// The closest pair of points between two polylines, interiors included.
///
/// Vertices alone were not enough: two traces that run parallel a hair apart
/// have their nearest points in the middle of a segment, and joining their end
/// vertices instead drew a diagonal across the board. Single-point objects (a
/// flash's centre) are handled as a degenerate segment.
fn nearest_between(a: &[Point], b: &[Point]) -> Option<(Point, Point)> {
    let mut best: Option<(Point, Point, f64)> = None;
    for left in segments(a) {
        for right in segments(b) {
            let (from, to) = closest_on_segments(left, right);
            let dx = (from.x.get() - to.x.get()) as f64;
            let dy = (from.y.get() - to.y.get()) as f64;
            let distance = dx * dx + dy * dy;
            if best.is_none_or(|(_, _, current)| distance < current) {
                best = Some((from, to, distance));
            }
        }
    }
    best.map(|(from, to, _)| (from, to))
}

/// Every segment of a polyline; a lone point becomes a zero-length one.
fn segments(points: &[Point]) -> Vec<(Point, Point)> {
    match points.len() {
        0 => Vec::new(),
        1 => vec![(points[0], points[0])],
        _ => points.windows(2).map(|pair| (pair[0], pair[1])).collect(),
    }
}

/// Closest points between two segments, clamped to both.
fn closest_on_segments(a: (Point, Point), b: (Point, Point)) -> (Point, Point) {
    let (a0, a1) = a;
    let (b0, b1) = b;
    let d1 = [
        (a1.x.get() - a0.x.get()) as f64,
        (a1.y.get() - a0.y.get()) as f64,
    ];
    let d2 = [
        (b1.x.get() - b0.x.get()) as f64,
        (b1.y.get() - b0.y.get()) as f64,
    ];
    let r = [
        (a0.x.get() - b0.x.get()) as f64,
        (a0.y.get() - b0.y.get()) as f64,
    ];
    let at = |base: Point, d: [f64; 2], t: f64| {
        Point::new(
            Nm::new(base.x.get() + (d[0] * t).round() as i64),
            Nm::new(base.y.get() + (d[1] * t).round() as i64),
        )
    };
    let length1 = d1[0] * d1[0] + d1[1] * d1[1];
    let length2 = d2[0] * d2[0] + d2[1] * d2[1];
    let (s, t) = if length1 <= 1.0 && length2 <= 1.0 {
        (0.0, 0.0)
    } else if length1 <= 1.0 {
        (
            0.0,
            ((d2[0] * r[0] + d2[1] * r[1]) / length2).clamp(0.0, 1.0),
        )
    } else {
        let c = d1[0] * r[0] + d1[1] * r[1];
        if length2 <= 1.0 {
            ((-c / length1).clamp(0.0, 1.0), 0.0)
        } else {
            let b = d1[0] * d2[0] + d1[1] * d2[1];
            let f = d2[0] * r[0] + d2[1] * r[1];
            let denominator = length1 * length2 - b * b;
            let s = if denominator.abs() > 1e-9 {
                ((b * f - c * length2) / denominator).clamp(0.0, 1.0)
            } else {
                0.0
            };
            let t = (b * s + f) / length2;
            if t < 0.0 {
                ((-c / length1).clamp(0.0, 1.0), 0.0)
            } else if t > 1.0 {
                (((b - c) / length1).clamp(0.0, 1.0), 1.0)
            } else {
                (s, t)
            }
        }
    };
    (at(a0, d1, s), at(b0, d2, t))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn point(x: f32, y: f32) -> Point {
        Point::new(Nm::new((x * 1e6) as i64), Nm::new((y * 1e6) as i64))
    }

    #[test]
    fn parallel_traces_join_in_the_middle_of_their_segments() {
        let left = [point(0.0, 0.0), point(10.0, 0.0)];
        let right = [point(4.0, 2.0), point(6.0, 2.0)];
        let (from, to) = nearest_between(&left, &right).expect("a pair");
        assert_eq!(from.y.get(), 0, "the join starts on the first trace");
        assert_eq!(to.y.get(), 2_000_000);
        let x = from.x.get() as f64 / 1e6;
        assert!(
            (4.0..=6.0).contains(&x),
            "the join is under the second trace"
        );
    }

    #[test]
    fn crossing_segments_meet_at_the_crossing() {
        let horizontal = [point(0.0, 0.0), point(10.0, 0.0)];
        let vertical = [point(5.0, -5.0), point(5.0, 5.0)];
        let (from, to) = nearest_between(&horizontal, &vertical).expect("a pair");
        assert_eq!((from.x.get(), from.y.get()), (5_000_000, 0));
        assert_eq!((to.x.get(), to.y.get()), (5_000_000, 0));
    }

    #[test]
    fn a_flash_centre_joins_the_nearest_point_of_a_trace() {
        let trace = [point(0.0, 0.0), point(10.0, 0.0)];
        let pad = [point(3.0, 4.0)];
        let (from, to) = nearest_between(&trace, &pad).expect("a pair");
        assert_eq!(to.x.get(), 3_000_000);
        assert_eq!(to.y.get(), 4_000_000);
        assert_eq!((from.x.get(), from.y.get()), (3_000_000, 0));
    }
}
