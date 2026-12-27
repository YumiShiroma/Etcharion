//! Cutting a trace at a point, typed or clicked.

use crate::*;
use etcharion_model::{Nm, Point};

/// The Trim tool's Object-mode form and the object it targets.
pub(crate) struct TrimObjectUi {
    /// Whether the dialog is open.
    pub(crate) open: bool,
    /// Layer and object.
    pub(crate) layer: usize,
    /// Object index.
    pub(crate) object: usize,
    /// Trace length in millimetres.
    pub(crate) length_mm: f32,
    /// Cut position from the start, in millimetres.
    pub(crate) position_mm: f32,
    /// Removed gap in millimetres.
    pub(crate) gap_mm: f32,
    /// Armed: the next left click marks the cut point on the trace under it.
    pub(crate) armed: bool,
    /// The cut divides a filled region between two points instead of a trace.
    pub(crate) region: bool,
    /// A region was picked before the tool was armed, so both clicks define
    /// the line wherever they land.
    pub(crate) region_ready: bool,
    /// First click of a region cut, waiting for the second.
    pub(crate) pending: Option<[f32; 2]>,
    /// Region cut ends, in world millimetres.
    pub(crate) start: [f32; 2],
    /// The other end.
    pub(crate) end: [f32; 2],
}

impl Default for TrimObjectUi {
    fn default() -> Self {
        Self {
            open: false,
            layer: 0,
            object: 0,
            length_mm: 0.0,
            position_mm: 0.0,
            gap_mm: 0.2,
            armed: false,
            region: false,
            region_ready: false,
            pending: None,
            start: [0.0, 0.0],
            end: [0.0, 0.0],
        }
    }
}

impl Shell {
    /// Opens the cut dialog for the one trace the operator collected.
    ///
    /// The Cut command arms first and collects its object with a click; this
    /// runs on the confirming right button and never reads what was selected
    /// before the command was chosen. A region is chosen now and takes its two
    /// ends from the clicks that follow.
    pub(crate) fn open_cut_repair(&mut self) {
        if self.panel_read_only() {
            return;
        }
        let hits = self.selected_hits();
        let [hit] = hits.as_slice() else {
            self.saved = Some(self.localizer.tr("cut-needs-trace"));
            return;
        };
        let Some(layer) = self.board.layers.get(hit.layer) else {
            return;
        };
        let Some(object) = layer.objects.get(hit.object) else {
            return;
        };
        if object.kind == ObjectKind::Region {
            // A region cut is a line: the region is chosen now, the line by the
            // two clicks that follow.
            self.ui.trim_object.layer = hit.layer;
            self.ui.trim_object.object = hit.object;
            self.ui.trim_object.region_ready = true;
            self.ui.trim_object.armed = true;
            self.ui.trim_object.pending = None;
            self.ui.trim_object.open = false;
            self.saved = Some(self.localizer.tr("cut-region-first"));
            self.refresh_overlay();
            return;
        }
        if !matches!(object.kind, ObjectKind::Trace | ObjectKind::Arc) {
            self.saved = Some(self.localizer.tr("cut-needs-trace"));
            return;
        }
        let length = Nm::new(polyline_length(layer.object_points(object))).to_mm();
        if length <= 0.0 {
            self.saved = Some(self.localizer.tr("cut-needs-trace"));
            return;
        }
        self.ui.trim_object.layer = hit.layer;
        self.ui.trim_object.object = hit.object;
        self.ui.trim_object.length_mm = length as f32;
        self.ui.trim_object.position_mm = (length / 2.0) as f32;
        self.ui.trim_object.open = true;
        self.ui.trim_object.armed = false;
        self.refresh_overlay();
    }

    /// Removes the part of the trace under `world` between its two crossings.
    ///
    /// This is the CAM trim gesture: a click on a piece bounded by other line
    /// objects deletes that piece, leaving the ends on the crossings. A region
    /// keeps its two-click slit. The tool stays armed so the next segment can
    /// be trimmed without another command.
    pub(crate) fn trim_span_at(&mut self, world: [f32; 2]) {
        let point = Point::new(
            Nm::new((world[0] * 1_000_000.0) as i64),
            Nm::new((world[1] * 1_000_000.0) as i64),
        );
        let hits = self.pick_hits(world);
        // A line wins over a region at the same point: a pour or a cutout
        // covers the cursor, but the operator aiming at a trace wants the
        // trace, not the filled shape underneath it.
        let kind = |hit: &Hit| {
            self.board
                .layers
                .get(hit.layer)
                .and_then(|layer| layer.objects.get(hit.object))
                .map(|object| object.kind)
        };
        let hit = hits
            .iter()
            .copied()
            .find(|hit| matches!(kind(hit), Some(ObjectKind::Trace | ObjectKind::Arc)))
            .or_else(|| {
                hits.iter()
                    .copied()
                    .find(|hit| matches!(kind(hit), Some(ObjectKind::Region)))
            });
        let Some(hit) = hit else {
            self.saved = Some(self.localizer.tr("cut-needs-trace"));
            return;
        };
        let Some(object) = self
            .board
            .layers
            .get(hit.layer)
            .and_then(|layer| layer.objects.get(hit.object))
        else {
            return;
        };
        if object.kind == ObjectKind::Region {
            self.cut_at_click(world);
            return;
        }
        let visible = self.visible_flags();
        let layers: Vec<usize> = visible
            .iter()
            .enumerate()
            .filter(|(index, shown)| **shown && !self.layer_locked(*index))
            .map(|(index, _)| index)
            .collect();
        match etcharion_ops::trim_span_on(
            &mut self.board,
            &mut self.history,
            hit.layer,
            hit.object,
            point,
            &layers,
        ) {
            Ok(report) if report.changed() => {
                self.selection = None;
                self.multi_selection.clear();
                self.rebuild();
                self.saved = Some(if report.pieces == 0 {
                    self.localizer.tr("trim-deleted").to_owned()
                } else {
                    format!("{} {}", report.pieces, self.localizer.tr("trim-pieces"))
                });
            }
            Ok(_) => self.saved = Some(self.localizer.tr("trim-needs-bounds")),
            Err(error) => self.saved = Some(self.edit_error_text(&error)),
        }
    }

    /// Opens the dialog on the trace under `world`, at the nearest point.
    pub(crate) fn cut_at_click(&mut self, world: [f32; 2]) {
        if self.ui.trim_object.region_ready && self.ui.trim_object.pending.is_none() {
            self.ui.trim_object.pending = Some(world);
            self.saved = Some(self.localizer.tr("cut-region-second"));
            self.refresh_overlay();
            return;
        }
        // A region cut is a line: the first click chose one end, this one the
        // other, whatever object happens to be under it.
        if let Some(from) = self.ui.trim_object.pending {
            let length = ((world[0] - from[0]).powi(2) + (world[1] - from[1]).powi(2)).sqrt();
            if length < 0.01 {
                self.ui.trim_object.pending = Some(world);
                return;
            }
            self.ui.trim_object.pending = None;
            self.ui.trim_object.region = true;
            self.ui.trim_object.start = from;
            self.ui.trim_object.end = world;
            self.ui.trim_object.length_mm = length;
            self.ui.trim_object.open = true;
            self.ui.trim_object.armed = false;
            self.refresh_overlay();
            return;
        }
        let point = Point::new(
            Nm::new((world[0] * 1_000_000.0) as i64),
            Nm::new((world[1] * 1_000_000.0) as i64),
        );
        let hits = self.pick_hits(world);
        let Some(hit) = hits.iter().copied().find(|hit| {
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
        }) else {
            // A pad or empty board is not a cut; stay armed so the next click
            // can still land on a trace.
            self.saved = Some(self.localizer.tr("cut-needs-trace"));
            return;
        };
        let Some(layer) = self.board.layers.get(hit.layer) else {
            return;
        };
        let Some(object) = layer.objects.get(hit.object) else {
            return;
        };
        if object.kind == ObjectKind::Region {
            // A region needs a direction, so it takes two clicks: this one and
            // the next. The tool stays armed between them.
            self.ui.trim_object.layer = hit.layer;
            self.ui.trim_object.object = hit.object;
            self.ui.trim_object.region_ready = true;
            self.ui.trim_object.pending = Some(world);
            self.saved = Some(self.localizer.tr("cut-region-second"));
            self.selection = Some(hit);
            self.multi_selection.clear();
            self.refresh_overlay();
            return;
        }
        let points = layer.object_points(object);
        let Some((_, position)) = nearest_position(points, point) else {
            return;
        };
        let length = Nm::new(polyline_length(points)).to_mm();
        if length <= 0.0 {
            return;
        }
        self.selection = Some(hit);
        self.multi_selection.clear();
        self.ui.trim_object.layer = hit.layer;
        self.ui.trim_object.object = hit.object;
        self.ui.trim_object.length_mm = length as f32;
        self.ui.trim_object.position_mm = position as f32;
        self.ui.trim_object.open = true;
        self.ui.trim_object.armed = false;
        self.refresh_overlay();
    }

    /// The dialog's upper half: layer, length, position and gap.
    fn cut_form(
        &mut self,
        ui: &mut egui::Ui,
        length: f32,
        layer_name: &str,
        position_label: &str,
        gap_label: &str,
        layer_label: &str,
    ) -> bool {
        let mut moved = false;
        ui.horizontal(|ui| {
            ui.label(layer_label);
            ui.label(layer_name);
        });
        ui.horizontal(|ui| {
            ui.label(self.localizer.tr("cut-length"));
            ui.label(format!("{length:.3} mm"));
        });
        egui::Grid::new("cut-position")
            .num_columns(2)
            .spacing([10.0, 4.0])
            .show(ui, |ui| {
                if !self.ui.trim_object.region {
                    ui.label(position_label);
                    moved |= crate::widgets::mm_drag(
                        ui,
                        &mut self.ui.trim_object.position_mm,
                        0.0..=length,
                        0.05,
                    )
                    .changed();
                    ui.end_row();
                }
                ui.label(gap_label)
                    .on_hover_text(self.localizer.tr("cut-gap-hint"));
                moved |=
                    crate::widgets::mm_drag(ui, &mut self.ui.trim_object.gap_mm, 0.01..=2.0, 0.01)
                        .changed();
                ui.end_row();
            });
        moved
    }

    /// Applies the region cut through the two points the tool collected.
    fn apply_region_cut(&mut self, gap: Nm) {
        if self.panel_read_only() {
            return;
        }
        if self.refuse_locked(self.ui.trim_object.layer) {
            return;
        }
        let point = |world: [f32; 2]| {
            Point::new(
                Nm::new((world[0] * 1_000_000.0) as i64),
                Nm::new((world[1] * 1_000_000.0) as i64),
            )
        };
        match etcharion_ops::cut_region(
            &mut self.board,
            &mut self.history,
            self.ui.trim_object.layer,
            self.ui.trim_object.object,
            point(self.ui.trim_object.start),
            point(self.ui.trim_object.end),
            gap,
        ) {
            Ok(parts) => {
                self.rebuild();
                self.saved = Some(format!("{parts} {}", self.localizer.tr("cut-region-parts")));
                self.ui.trim_object.open = false;
                self.ui.trim_object.armed = false;
                self.ui.trim_object.region = false;
                self.ui.trim_object.region_ready = false;
            }
            Err(error) => self.saved = Some(self.edit_error_text(&error)),
        }
    }

    /// The removed gap, drawn on the trace while the dialog is open.
    pub(crate) fn cut_preview(&self, lines: &mut Vec<([f32; 2], [f32; 2])>) {
        if self.ui.trim_object.armed
            && let Some([x, y]) = self.ui.trim_object.pending
        {
            // The first end of a region cut: a cross, so the second click has
            // something to measure against.
            lines.push(([x - 2.0, y], [x + 2.0, y]));
            lines.push(([x, y - 2.0], [x, y + 2.0]));
        }
        if !self.ui.trim_object.open {
            return;
        }
        if self.ui.trim_object.region {
            let [x0, y0] = self.ui.trim_object.start;
            let [x1, y1] = self.ui.trim_object.end;
            let dx = x1 - x0;
            let dy = y1 - y0;
            let length = dx.hypot(dy);
            if length < 1e-4 {
                return;
            }
            let half = self.ui.trim_object.gap_mm * 0.5;
            let nx = -dy / length * half;
            let ny = dx / length * half;
            let corners = [
                [x0 + nx, y0 + ny],
                [x1 + nx, y1 + ny],
                [x1 - nx, y1 - ny],
                [x0 - nx, y0 - ny],
            ];
            for index in 0..4 {
                lines.push((corners[index], corners[(index + 1) % 4]));
            }
            lines.push(([x0, y0], [x1, y1]));
            return;
        }
        let Some(layer) = self.board.layers.get(self.ui.trim_object.layer) else {
            return;
        };
        let Some(object) = layer.objects.get(self.ui.trim_object.object) else {
            return;
        };
        let points = layer.object_points(object);
        let position = self.ui.trim_object.position_mm as f64 * 1e6;
        // The preview removes the centreline span whose caps leave the entered
        // clear gap: caps add half the stroke width from each side.
        let width = object.width.get().max(0) as f64;
        let half = (self.ui.trim_object.gap_mm as f64 * 1e6 + width) * 0.5;
        let start = (position - half).max(0.0).round() as i64;
        let end = (position + half).round() as i64;
        let (Some(from), Some(to)) = (point_along(points, start), point_along(points, end)) else {
            return;
        };
        let mm = |point: Point| [point.x.get() as f32 / 1e6, point.y.get() as f32 / 1e6];
        lines.push((mm(from), mm(to)));
        // A 0.2 mm gap is a fraction of a pixel at board scale, so the cut
        // also gets a crossbar: the removed piece stays findable until the
        // user zooms in on it.
        let Some(centre) = point_along(points, ((start + end) / 2).max(0)) else {
            return;
        };
        let dx = (to.x.get() - from.x.get()) as f32;
        let dy = (to.y.get() - from.y.get()) as f32;
        let length = dx.hypot(dy);
        if length > 1e-6 {
            let arm = (half as f32 / 1e6).max(1.5);
            let nx = -dy / length * arm;
            let ny = dx / length * arm;
            let [cx, cy] = mm(centre);
            lines.push(([cx - nx, cy - ny], [cx + nx, cy + ny]));
        }
    }

    /// The cut dialog.
    pub(crate) fn cut_window(&mut self, ctx: &egui::Context) {
        if !self.ui.trim_object.open {
            return;
        }
        let mut open = true;
        let mut apply = false;
        let mut cancel = false;
        let mut moved = false;
        // Enter is the dialog's confirmation, the same as the Apply button.
        let enter = ctx.input(|input| input.key_pressed(egui::Key::Enter));
        let title = self.localizer.tr(if self.ui.trim_object.region {
            "cut-title-region"
        } else {
            "cut-title"
        });
        let position_label = self.localizer.tr("cut-position");
        let gap_label = self.localizer.tr("cut-gap");
        let layer_name = self
            .board
            .layers
            .get(self.ui.trim_object.layer)
            .map_or_else(String::new, |layer| layer.name.clone());
        let connect_label = self.localizer.tr("connect-layer");
        let length = self.ui.trim_object.length_mm;
        window_above_chrome(title)
            .open(&mut open)
            .anchor(
                egui::Align2::CENTER_CENTER,
                crate::window_center_offset(&self.layout, ctx),
            )
            .default_width(380.0)
            .resizable(false)
            .collapsible(false)
            .show(ctx, |ui| {
                moved |= self.cut_form(
                    ui,
                    length,
                    &layer_name,
                    &position_label,
                    &gap_label,
                    &connect_label,
                );
                let (applied, cancelled) =
                    crate::widgets::plain_dialog_footer(ui, &self.theme, &self.localizer);
                apply |= applied;
                cancel |= cancelled;
            });
        self.ui.trim_object.open = open && !cancel;
        if moved || !self.ui.trim_object.open {
            // The preview follows the numbers and disappears with the dialog.
            self.refresh_overlay();
        }
        if apply || enter {
            let gap = Nm::from_mm(self.ui.trim_object.gap_mm as f64);
            if self.ui.trim_object.region {
                self.apply_region_cut(gap);
                return;
            }
            let Some(layer) = self.board.layers.get(self.ui.trim_object.layer) else {
                self.ui.trim_object.open = false;
                return;
            };
            let Some(object) = layer.objects.get(self.ui.trim_object.object) else {
                self.ui.trim_object.open = false;
                return;
            };
            let Some(at) = point_along(
                layer.object_points(object),
                Nm::from_mm(self.ui.trim_object.position_mm as f64).get(),
            ) else {
                self.ui.trim_object.open = false;
                return;
            };
            match etcharion_ops::cut_trace(
                &mut self.board,
                &mut self.history,
                self.ui.trim_object.layer,
                self.ui.trim_object.object,
                at,
                gap,
            ) {
                Ok(_) => {
                    self.rebuild();
                    self.saved = Some(self.localizer.tr("cut-done"));
                    self.ui.trim_object.open = false;
                    self.ui.trim_object.armed = false;
                }
                Err(error) => self.saved = Some(self.edit_error_text(&error)),
            }
        }
    }
}

/// The point at `distance` nanometres from the start of a polyline.
fn point_along(points: &[Point], distance: i64) -> Option<Point> {
    let mut remaining = distance.max(0);
    for pair in points.windows(2) {
        let dx = pair[1].x.get() - pair[0].x.get();
        let dy = pair[1].y.get() - pair[0].y.get();
        let length = (dx as f64).hypot(dy as f64).round() as i64;
        if remaining <= length && length > 0 {
            let t = remaining as f64 / length as f64;
            return Some(Point::new(
                Nm::new(pair[0].x.get() + (dx as f64 * t).round() as i64),
                Nm::new(pair[0].y.get() + (dy as f64 * t).round() as i64),
            ));
        }
        remaining -= length;
    }
    points.last().copied()
}

fn polyline_length(points: &[Point]) -> i64 {
    points
        .windows(2)
        .map(|pair| {
            let dx = (pair[1].x.get() - pair[0].x.get()) as f64;
            let dy = (pair[1].y.get() - pair[0].y.get()) as f64;
            dx.hypot(dy).round() as i64
        })
        .sum()
}

/// The point on a polyline nearest `at`, with its distance from the start in
/// millimetres.
fn nearest_position(points: &[Point], at: Point) -> Option<(Point, f64)> {
    let mut best: Option<(Point, f64, f64)> = None;
    let mut along = 0.0_f64;
    for pair in points.windows(2) {
        let a = pair[0];
        let b = pair[1];
        let dx = (b.x.get() - a.x.get()) as f64;
        let dy = (b.y.get() - a.y.get()) as f64;
        let length = dx.hypot(dy);
        if length <= 0.0 {
            continue;
        }
        let t = (((at.x.get() - a.x.get()) as f64 * dx + (at.y.get() - a.y.get()) as f64 * dy)
            / (length * length))
            .clamp(0.0, 1.0);
        let x = a.x.get() as f64 + dx * t;
        let y = a.y.get() as f64 + dy * t;
        let distance = (at.x.get() as f64 - x).powi(2) + (at.y.get() as f64 - y).powi(2);
        if best.is_none_or(|(_, _, current)| distance < current) {
            best = Some((
                Point::new(Nm::new(x.round() as i64), Nm::new(y.round() as i64)),
                along + length * t,
                distance,
            ));
        }
        along += length;
    }
    best.map(|(point, position, _)| (point, position / 1e6))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn point(x: f32, y: f32) -> Point {
        Point::new(Nm::new((x * 1e6) as i64), Nm::new((y * 1e6) as i64))
    }

    #[test]
    fn a_click_maps_to_the_nearest_point_and_its_distance_from_the_start() {
        let points = [point(0.0, 0.0), point(10.0, 0.0)];
        let (hit, position) = nearest_position(&points, point(3.0, 1.0)).expect("a point");
        assert_eq!(hit.x.get(), 3_000_000);
        assert_eq!(hit.y.get(), 0);
        assert!((position - 3.0).abs() < 1e-6);
    }

    #[test]
    fn a_click_past_the_end_clamps_to_the_end() {
        let points = [point(0.0, 0.0), point(0.0, 5.0), point(5.0, 5.0)];
        let (hit, position) = nearest_position(&points, point(9.0, 9.0)).expect("a point");
        assert_eq!((hit.x.get(), hit.y.get()), (5_000_000, 5_000_000));
        assert!(
            (position - 10.0).abs() < 1e-6,
            "the distance runs along the polyline"
        );
    }

    #[test]
    fn a_single_point_has_no_position() {
        assert!(nearest_position(&[point(1.0, 1.0)], point(0.0, 0.0)).is_none());
    }
}
