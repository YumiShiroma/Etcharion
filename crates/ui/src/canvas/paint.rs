//! Painting the canvas: the board pass, its labels and the overlays.

use super::*;
use crate::paint::BoardPaint;
use crate::view::View;
use eframe::egui_wgpu;
use etcharion_render::{CursorKind, CursorMark, GridSpec, LabelAnchor, OverlayLine, SnapKind};

/// The colour selection boxes and measurement lines keep.
const ACCENT: [f32; 4] = [1.0, 0.82, 0.18, 1.0];

/// One dash of a measurement line, in screen points.
const DASH_POINTS: f32 = 5.0;
/// The gap that follows it, in screen points.
const DASH_GAP_POINTS: f32 = 4.0;

/// The dashes of the measurement line, in world millimetres.
///
/// The pattern is set in screen points and converted through the camera's
/// pixels-per-millimetre, so a dash reads the same at every zoom instead of
/// turning into a solid line when the board is zoomed out.
fn dashes(a: [f32; 2], b: [f32; 2], scale: f32) -> Vec<([f32; 2], [f32; 2])> {
    let length = ((b[0] - a[0]).powi(2) + (b[1] - a[1]).powi(2)).sqrt();
    if !length.is_finite() || length <= 0.0 {
        return Vec::new();
    }
    let pixels_per_mm = scale.max(0.01);
    let step = DASH_POINTS / pixels_per_mm;
    let gap = DASH_GAP_POINTS / pixels_per_mm;
    let direction = [(b[0] - a[0]) / length, (b[1] - a[1]) / length];
    let mut out = Vec::new();
    let mut at = 0.0;
    while at < length {
        let end = (at + step).min(length);
        out.push((
            [a[0] + direction[0] * at, a[1] + direction[1] * at],
            [a[0] + direction[0] * end, a[1] + direction[1] * end],
        ));
        at = end + gap;
    }
    out
}

impl Shell {
    /// Draws D-code labels for flashes in the viewport.
    ///
    /// Labels appear only when a millimetre is at least 25 points wide, which
    /// is the zoom where a pad actually has room for its D-code on screen. The
    /// index does the culling, so the cost scales with what is visible, not
    /// with the board.
    ///
    /// The anchors come from [`LabelCache`], which queries the viewport grown by
    /// a quarter and snapped to that cell: a pan inside one cell asks the index
    /// nothing and re-uploads nothing, and the labels outside the viewport are
    /// closed by the pass. The second value is the fingerprint of the set alone,
    /// which is what the label buffer keys on.
    fn label_anchors(&mut self) -> (u64, std::sync::Arc<Vec<LabelAnchor>>) {
        // While a layer row is being dragged the labels cost a viewport query
        // per frame and mean nothing; the drop matters, the numbers do not.
        let scale = self.camera.scale;
        if self.cursor.drag_row.is_some() || scale / self.editors.ppp.max(0.01) < 25.0 {
            self.label_cache.clear();
            return (0, std::sync::Arc::new(Vec::new()));
        }
        let visible = self.visible_flags();
        let hidden = crate::label_cache::drill_hidden_key(&self.ui.drill.hidden);
        let centre = self.camera.centre;
        // The closure needs the index and the board, which the cache's own
        // mutable borrow would otherwise cover: the fields are split here.
        let Shell {
            label_cache,
            index,
            board,
            ui,
            ..
        } = self;
        let (anchors, set) = label_cache.anchors(
            board,
            &visible,
            hidden,
            etcharion_render::Camera { centre, scale },
            self.frame.viewport,
            |min, max| {
                crate::label_cache::collect_anchors(
                    board,
                    index,
                    &visible,
                    &ui.drill.hidden,
                    min,
                    max,
                    crate::label_cache::LabelSize {
                        pixels_per_mm: scale,
                        pixels_per_point: self.editors.ppp,
                    },
                )
            },
        );
        self.frame.labels_drawn += anchors.len() as u64;
        (set, anchors)
    }

    pub(crate) fn refresh_overlay(&mut self) {
        let mut lines: Vec<([f32; 2], [f32; 2])> = Vec::new();
        // While the move tool drags, the frames follow the pointer before the
        // board is edited; the edit itself is one commit on release.
        let shift = if self.cursor.move_from.is_some() {
            self.cursor.move_delta
        } else {
            [0.0, 0.0]
        };

        let mut hits = self.multi_selection.clone();
        if let Some(hit) = self.selection
            && !hits.contains(&hit)
        {
            hits.push(hit);
        }
        // Thousands of individual frames are noise and a large upload; past a
        // limit one frame around the whole set tells the same story for less.
        const MAX_OUTLINES: usize = 2_000;
        if hits.len() > MAX_OUTLINES {
            let mut min = [f32::MAX; 2];
            let mut max = [f32::MIN; 2];
            for hit in &hits {
                let Some(layer) = self.board.layers.get(hit.layer) else {
                    continue;
                };
                let Some(object) = layer.objects.get(hit.object) else {
                    continue;
                };
                let Some(bounds) = layer.object_bounds_geometry(object) else {
                    continue;
                };
                let low = [
                    bounds.min().x.get() as f32 / 1_000_000.0,
                    bounds.min().y.get() as f32 / 1_000_000.0,
                ];
                let high = [
                    bounds.max().x.get() as f32 / 1_000_000.0,
                    bounds.max().y.get() as f32 / 1_000_000.0,
                ];
                min[0] = min[0].min(low[0]);
                min[1] = min[1].min(low[1]);
                max[0] = max[0].max(high[0]);
                max[1] = max[1].max(high[1]);
            }
            if min[0] <= max[0] {
                min[0] += shift[0];
                min[1] += shift[1];
                max[0] += shift[0];
                max[1] += shift[1];
                lines.push(([min[0], min[1]], [max[0], min[1]]));
                lines.push(([max[0], min[1]], [max[0], max[1]]));
                lines.push(([max[0], max[1]], [min[0], max[1]]));
                lines.push(([min[0], max[1]], [min[0], min[1]]));
            }
        } else {
            for hit in hits {
                let Some(layer) = self.board.layers.get(hit.layer) else {
                    continue;
                };
                let Some(object) = layer.objects.get(hit.object) else {
                    continue;
                };
                let offset = if self.cursor.move_from.is_some() {
                    shift
                } else {
                    [0.0, 0.0]
                };
                lines.extend(crate::object_marks::outline::segments(
                    layer, object, offset,
                ));
            }
        }

        // The measurement reads as a dashed line: from the first point to the
        // pointer while the pair is open, and between the two once it is placed.
        // The point that follows the cursor is the snapped one, so the line ends
        // where the next click would land.
        if let Some(first) = self.measure.first().copied() {
            let second = match self.measure.get(1) {
                Some(second) => Some(*second),
                None if self.armed() == Some(Armed::Measure) => self.cursor.world,
                None => None,
            };
            if let Some(second) = second {
                lines.extend(dashes(first, second, self.camera.scale));
            }
        }

        // A selected placed tab shows its rectangle and hole row; the panel
        // owns its selection, so this is not part of the board picker.
        self.tab_preview(&mut lines);
        // The Bridge tool's run in progress: the kept run with its end ticks.
        self.bridge_preview(&mut lines);

        // An armed Add flash follows the cursor as a hatched copy of the pad.
        self.flash_preview(&mut lines);
        self.polygon_preview(&mut lines);
        self.round_preview(&mut lines);
        self.cut_preview(&mut lines);
        // Parts sit on their sides as rectangles with a centre crosshair; the
        // View menu's "Part centroids" turns the whole set off. They keep their
        // own colours, so they are appended with the side's colour rather than
        // the selection accent.
        let mut overlay: Vec<OverlayLine> = lines
            .into_iter()
            .map(|(a, b)| OverlayLine {
                a,
                b,
                colour: ACCENT,
            })
            .collect();
        if self.layout.show_part_centroids {
            self.parts_preview(&mut overlay);
            self.selected_part_preview(&mut overlay);
        }

        self.overlay.lines = std::sync::Arc::new(overlay);
        self.overlay.generation = self.overlay.generation.wrapping_add(1);
    }

    /// Camera numbers, for diagnosing a view that does not line up.
    pub(super) fn paint_hud(&self, painter: &egui::Painter, stage: egui::Rect) {
        let space = self.board.origins.space();
        let grid = self.board.origins.grid();
        let hud =
            crate::layout::hud_rect(stage, crate::layout::HUD_SIZE, crate::layout::CHROME_GAP);
        painter.rect_filled(hud, 4.0, self.theme.scrim());
        painter.rect_stroke(
            hud,
            4.0,
            egui::Stroke::new(1.0, self.theme.panel_stroke()),
            egui::StrokeKind::Inside,
        );
        // The median is read while the HUD paints, once per frame; the line
        // never asks for a repaint of its own.
        let frame_line = match self.frame.frame_median() {
            Some(median) => {
                let millis = median.as_secs_f64() * 1_000.0;
                let fps = if millis > 0.0 { 1_000.0 / millis } else { 0.0 };
                format!("frame {millis:.1} ms ({fps:.0} fps)")
            }
            None => "frame —".to_owned(),
        };
        let text = format!(
            "camera {:.3}, {:.3}  scale {:.4}  ppp {:.2}
origin {:.3}, {:.3}  grid {:.3}, {:.3}
viewport {:.0} x {:.0}
{}",
            self.camera.centre[0],
            self.camera.centre[1],
            self.camera.scale,
            self.editors.ppp,
            space.x.get() as f32 / 1e6,
            space.y.get() as f32 / 1e6,
            grid.x.get() as f32 / 1e6,
            grid.y.get() as f32 / 1e6,
            self.frame.viewport[0],
            self.frame.viewport[1],
            frame_line,
        );
        painter.text(
            hud.left_top() + egui::vec2(8.0, 6.0),
            egui::Align2::LEFT_TOP,
            text,
            egui::FontId::monospace(10.0),
            self.theme.text_secondary(),
        );
    }

    /// Draws the origin markers over the board.
    ///
    /// The board pass used to carry them, so a flash or a pour drawn over the
    /// datum hid it. They are egui shapes now: always above the copper, and
    /// their size is in points, so the zoom does not change them.
    pub(super) fn paint_origins(&self, painter: &egui::Painter, rect: egui::Rect) {
        let view = View::new(*self.camera, rect, self.editors.ppp);
        let marks = super::origin_marks::marks(self.mode, self.board.origins);
        super::origin_marks::paint(painter, view, &marks, self.theme);
    }

    /// Records the board callback for this canvas rectangle.
    ///
    /// The callback carries the grid too: it is drawn in the same wgpu pass as
    /// the board, so it cannot lag a frame behind it.
    pub(super) fn paint_board(&mut self, ui: &mut egui::Ui, rect: egui::Rect) {
        // With a lost device every buffer write and draw is a no-op that wgpu
        // reports as an error. The recovery panel owns the stage until the
        // program restarts; drawing a dead pass only adds noise to the log.
        if self.recovery.device_lost().is_some() {
            return;
        }
        let grid = self.board.origins.grid();
        let [r, g, b, a] = self.theme.accent_line().to_array();
        let (labels_key, labels) = if self.layout.show_labels {
            self.label_anchors()
        } else {
            (0, std::sync::Arc::new(Vec::new()))
        };
        let cursor = self.cursor.world.map(|point| CursorMark {
            point,
            kind: match self.cursor.snap.map(|snap| snap.kind) {
                Some(SnapKind::Vertex) => CursorKind::Vertex,
                Some(SnapKind::Edge) => CursorKind::Edge,
                None if self.layout.snap_grid && self.layout.snap_step_mm > 0.0 => CursorKind::Grid,
                None => CursorKind::Free,
            },
            colour: [
                f32::from(r) / 255.0,
                f32::from(g) / 255.0,
                f32::from(b) / 255.0,
                f32::from(a) / 255.0,
            ],
            pixels_per_point: self.editors.ppp,
        });
        ui.painter().add(egui_wgpu::Callback::new_paint_callback(
            rect,
            BoardPaint {
                camera: *self.camera,
                size_points: [rect.width(), rect.height()],
                visible: self.visible_flags(),
                grid: GridSpec {
                    origin: [grid.x.get() as f32 / 1e6, grid.y.get() as f32 / 1e6],
                    step: self.layout.snap_step_mm,
                    show: true,
                },
                cursor,
                overlay: self.overlay.clone(),
                // A selection narrower than a point and a half vanishes on a
                // pour; the preference may make it wider, never thinner.
                overlay_px: self.layout.selection_px.max(1.5),
                labels,
                labels_key,
                under: self.layout.compositing == crate::layout::Compositing::Under,
                pending_gpu: std::sync::Arc::clone(&self.pending_gpu),
                target_format: self.render_state.target_format,
                render_scale: self.layout.render_scale,
                msaa_samples: self.layout.msaa_samples,
                supported_samples: self.frame.samples,
            },
        ));
        // The stencil frame is tooling, not board data: it is painted over the
        // board in Stencil mode only, centred on the stencil datum.
        self.paint_stencil_frame(&ui.painter_at(rect), rect);
        // The selected part's fill is painted over the board with the UI
        // painter: the board pass carries lines, not translucent areas.
        self.paint_part_fill(&ui.painter_at(rect), rect, self.editors.ppp);
        self.paint_selection_highlight(&ui.painter_at(rect), rect, self.editors.ppp);
        self.paint_finding_highlight(&ui.painter_at(rect), rect, self.editors.ppp);
        self.paint_finding_marks(&ui.painter_at(rect), rect, self.editors.ppp);
        self.paint_trace_preview(&ui.painter_at(rect), rect, self.editors.ppp);
        self.paint_trim_preview(&ui.painter_at(rect), rect, self.editors.ppp);
        self.paint_origins(&ui.painter_at(rect), rect);
        self.paint_view_labels(&ui.painter_at(rect), rect, self.editors.ppp);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_measurement_line_is_drawn_in_dashes_that_reach_both_ends() {
        let line = dashes([0.0, 0.0], [10.0, 0.0], 10.0);
        assert!(
            line.len() > 1,
            "a ten-millimetre line is more than one dash"
        );
        assert_eq!(line[0].0, [0.0, 0.0]);
        assert!((line.last().expect("dashes").1[0] - 10.0).abs() < 1e-4);
        for (a, b) in &line {
            assert!(b[0] >= a[0] - 1e-4, "dashes run forward");
            assert!(b[0] - a[0] <= DASH_POINTS / 10.0 + 1e-4);
        }
    }

    #[test]
    fn the_dash_length_is_set_in_screen_points() {
        let near = dashes([0.0, 0.0], [10.0, 0.0], 10.0);
        let far = dashes([0.0, 0.0], [10.0, 0.0], 20.0);
        let shortest = |line: &[([f32; 2], [f32; 2])]| {
            line.iter()
                .map(|(a, b)| b[0] - a[0])
                .fold(f32::MAX, f32::min)
        };
        let _ = shortest(&near);
        assert!(
            far.len() > near.len(),
            "zooming in keeps the screen pattern, so more dashes fit"
        );
    }

    #[test]
    fn a_point_has_no_dashes() {
        assert!(dashes([1.0, 1.0], [1.0, 1.0], 10.0).is_empty());
    }
}
