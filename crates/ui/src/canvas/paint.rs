//! Painting the canvas: the board pass, its labels and the overlays.

use super::*;
use crate::paint::BoardPaint;
use eframe::egui_wgpu;
use etcharion_render::{CursorKind, CursorMark, GridSpec, LabelAnchor, OverlayLine, SnapKind};

/// The colour selection boxes and measurement lines keep.
const ACCENT: [f32; 4] = [1.0, 0.82, 0.18, 1.0];

impl Shell {
    /// Paints the extruded board solid with a simple orbit camera.
    pub(crate) fn paint_3d(
        &mut self,
        ui: &mut egui::Ui,
        rect: egui::Rect,
        response: &egui::Response,
    ) {
        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, 0.0, self.theme.background());

        // One gesture, one effect, the same rule the flat canvas uses: a pinch
        // reports a small drag beside it, and turning the solid while scaling it
        // is the 3D form of the board jumping. The wheel still scales the solid
        // for whatever is under the pointer.
        let (delta, scroll, zoom) = ui.ctx().input(|input| {
            (
                input.pointer.delta(),
                input.smooth_scroll_delta.y,
                input.zoom_delta(),
            )
        });
        let over = ui.rect_contains_pointer(rect);
        if over && input::is_pinch(zoom) {
            self.orbit_zoom = (self.orbit_zoom * zoom).clamp(0.2, 8.0);
        } else if over && scroll != 0.0 {
            self.orbit_zoom = (self.orbit_zoom * 1.001_5_f32.powf(scroll)).clamp(0.2, 8.0);
        } else if response.dragged() && ui.ctx().input(|input| input.pointer.any_down()) {
            self.orbit_yaw += delta.x * 0.01;
            self.orbit_pitch = (self.orbit_pitch - delta.y * 0.01).clamp(-1.45, 1.45);
        }

        let artwork = self.board.artwork();
        let orbit = scene3d::Orbit {
            yaw: self.orbit_yaw,
            pitch: self.orbit_pitch,
            zoom: self.orbit_zoom,
        };
        let painted = scene3d::paint(
            &painter,
            rect,
            &self.board,
            &artwork,
            orbit,
            &self.theme,
            &self.localizer,
        );
        if !painted {
            painter.text(
                rect.center(),
                egui::Align2::CENTER_CENTER,
                self.localizer.tr("panel-nothing"),
                egui::FontId::proportional(13.0),
                self.theme.text_tertiary(),
            );
        }
    }

    /// Draws D-code labels for flashes in the viewport.
    ///
    /// Labels appear only when a millimetre is at least 25 points wide, which
    /// is the zoom where a pad actually has room for its D-code on screen. The
    /// index does the culling, so the cost scales with what is visible, not
    /// with the board.
    /// Collects the D-code labels in view for the paint callback.
    ///
    /// The text is drawn as stroke segments in the board pass; the anchors are
    /// rebuilt on every frame because the viewport query is cheap, and the
    /// callback skips the upload when the set did not change.
    fn label_anchors(&mut self) -> Vec<LabelAnchor> {
        // While a layer row is being dragged the labels cost a viewport query
        // per frame and mean nothing; the drop matters, the numbers do not.
        if self.cursor.drag_row.is_some() {
            return Vec::new();
        }
        let scale = self.camera.scale;
        if scale / self.editors.ppp.max(0.01) < 25.0 {
            return Vec::new();
        }

        let half = [
            self.frame.viewport[0] * 0.5 / scale,
            self.frame.viewport[1] * 0.5 / scale,
        ];
        let min = Point::new(
            Nm::new(((self.camera.centre[0] - half[0]) * 1_000_000.0) as i64),
            Nm::new(((self.camera.centre[1] - half[1]) * 1_000_000.0) as i64),
        );
        let max = Point::new(
            Nm::new(((self.camera.centre[0] + half[0]) * 1_000_000.0) as i64),
            Nm::new(((self.camera.centre[1] + half[1]) * 1_000_000.0) as i64),
        );

        let visible = self.visible_flags();
        let mut hits = self.index.query(
            &self.board,
            min,
            max,
            &visible,
            Some(ObjectKind::Flash),
            2000,
        );
        // A mask opening, a paste pad and the copper pad under them sit on the
        // same centre with three different D-codes. Copper is the pad the
        // technician reads, so it wins the position; the rest of the tie-break
        // keeps the result stable from frame to frame.
        hits.sort_by_key(|hit| {
            let layer = &self.board.layers[hit.layer];
            (
                layer.kind() != LayerKind::Copper,
                layer.ty.render_rank(),
                layer.objects[hit.object].aperture,
            )
        });
        self.frame.labels_drawn += hits.len() as u64;

        // Two labels closer than a glyph box read as one smear, so a spot takes
        // one label and the neighbours give way. The threshold is in world
        // millimetres, which is a screen distance scaled by the zoom.
        let near = (18.0 / scale, 10.0 / scale);
        let mut placed: Vec<[f32; 2]> = Vec::new();
        // One code belongs to one layer, but which layer that is depends on what
        // is visible: a code shared by the copper pad and a mask opening must
        // label the pad when the mask is hidden. The owner is decided from the
        // hits of this frame, never from a map built for another view.
        let mut owner: std::collections::BTreeMap<u32, usize> = std::collections::BTreeMap::new();
        let mut anchors = Vec::with_capacity(hits.len());
        for hit in hits {
            let Some(layer) = self.board.layers.get(hit.layer) else {
                continue;
            };
            let Some(object) = layer.objects.get(hit.object) else {
                continue;
            };
            if self.tool_hidden(&layer.name, object.aperture) {
                continue;
            }
            if owner
                .get(&object.aperture)
                .is_some_and(|layer| *layer != hit.layer)
            {
                continue;
            }
            let Some(centre) = layer.object_points(object).first() else {
                continue;
            };
            let world = [
                centre.x.get() as f32 / 1_000_000.0,
                centre.y.get() as f32 / 1_000_000.0,
            ];
            if placed.iter().any(|other| {
                (other[0] - world[0]).abs() < near.0 && (other[1] - world[1]).abs() < near.1
            }) {
                continue;
            }
            placed.push(world);
            owner.insert(object.aperture, hit.layer);
            let [r, g, b, _] = layer_colour(layer.kind(), layer.side);
            anchors.push(LabelAnchor {
                position: world,
                code: object.aperture,
                colour: [r, g, b, 1.0],
            });
        }
        anchors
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
                let Some(bounds) = layer.object_bounds_geometry(object) else {
                    continue;
                };
                let min = [
                    bounds.min().x.get() as f32 / 1_000_000.0,
                    bounds.min().y.get() as f32 / 1_000_000.0,
                ];
                let offset = if self.cursor.move_from.is_some() {
                    shift
                } else {
                    [0.0, 0.0]
                };
                let max = [
                    bounds.max().x.get() as f32 / 1_000_000.0 + offset[0],
                    bounds.max().y.get() as f32 / 1_000_000.0 + offset[1],
                ];
                let min = [min[0] + offset[0], min[1] + offset[1]];
                lines.push(([min[0], min[1]], [max[0], min[1]]));
                lines.push(([max[0], min[1]], [max[0], max[1]]));
                lines.push(([max[0], max[1]], [min[0], max[1]]));
                lines.push(([min[0], max[1]], [min[0], min[1]]));
            }
        }

        if self.measure.len() == 2 {
            lines.push((self.measure[0], self.measure[1]));
        }

        // A selected placed tab shows its rectangle and hole row; the panel
        // owns its selection, so this is not part of the board picker.
        self.tab_preview(&mut lines);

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
        painter.rect_filled(hud, 4.0, egui::Color32::from_black_alpha(200));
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

    /// Records the board callback for this canvas rectangle.
    ///
    /// The callback carries the grid and space origin too: they are drawn in
    /// the same wgpu pass as the board, so they cannot lag a frame behind it.
    pub(super) fn paint_board(&mut self, ui: &mut egui::Ui, rect: egui::Rect) {
        let grid = self.board.origins.grid();
        let space = self.board.origins.space();
        let [r, g, b, a] = self.theme.accent_line().to_array();
        let labels = if self.layout.show_labels {
            self.label_anchors()
        } else {
            Vec::new()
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
                    space: [space.x.get() as f32 / 1e6, space.y.get() as f32 / 1e6],
                    step: self.layout.snap_step_mm,
                    show: true,
                    pixels_per_point: self.editors.ppp,
                },
                cursor,
                overlay: self.overlay.clone(),
                overlay_px: self.layout.selection_px,
                labels,
                under: self.layout.compositing == crate::layout::Compositing::Under,
                pending_gpu: std::sync::Arc::clone(&self.pending_gpu),
            },
        ));
        // The selected part's fill is painted over the board with the UI
        // painter: the board pass carries lines, not translucent areas.
        self.paint_part_fill(&ui.painter_at(rect), rect, self.editors.ppp);
        self.paint_finding_marks(&ui.painter_at(rect), rect, self.editors.ppp);
        self.paint_trace_preview(&ui.painter_at(rect), rect, self.editors.ppp);
        self.paint_trim_preview(&ui.painter_at(rect), rect, self.editors.ppp);
        self.paint_view_labels(&ui.painter_at(rect), rect, self.editors.ppp);
    }
}
