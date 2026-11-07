//! The pictures beside the help walkthroughs.
//!
//! Drawn with the board's own painter rather than shipped as screenshots, so a
//! picture cannot disagree with the interface it explains. Each picture is a
//! short loop: the phase runs 0..1 over two and a half seconds and the geometry
//! follows it, which is the demonstration a screenshot cannot give.

use super::help::Diagram;
use crate::*;

/// A triangle wave over the phase, for pulses.
fn pulse(phase: f32) -> f32 {
    (phase * std::f32::consts::TAU).sin() * 0.5 + 0.5
}

impl Shell {
    /// Draws the topic's picture: board furniture, not a screenshot.
    pub(crate) fn help_diagram(
        &self,
        ui: &egui::Ui,
        rect: egui::Rect,
        diagram: Diagram,
        phase: f32,
    ) {
        let painter = ui.painter_at(rect);
        let field = rect.shrink(6.0);
        painter.rect_filled(field, 4.0, self.theme.field());
        painter.rect_stroke(
            field,
            egui::CornerRadius::same(4),
            egui::Stroke::new(1.0, self.theme.panel_stroke()),
            egui::StrokeKind::Inside,
        );
        match diagram {
            Diagram::Board => self.diagram_board(&painter, field, phase),
            Diagram::Layers => self.diagram_layers(&painter, field, phase),
            Diagram::Array => self.diagram_array(&painter, field, phase),
            Diagram::Paste => self.diagram_paste(&painter, field, phase),
            Diagram::Finding => self.diagram_finding(&painter, field, phase),
            Diagram::Shapes => self.diagram_shapes(&painter, field, phase),
            Diagram::Files => self.diagram_files(&painter, field, phase),
            Diagram::Keys => self.diagram_keys(&painter, field, phase),
            Diagram::Panels => self.diagram_panels(&painter, field, phase),
            Diagram::Tools => self.diagram_tools(&painter, field, phase),
            Diagram::Table => self.diagram_table(&painter, field, phase),
            Diagram::Crosshair => self.diagram_crosshair(&painter, field, phase),
            Diagram::Toggles => self.diagram_toggles(&painter, field, phase),
            Diagram::Note => self.diagram_note(&painter, field, phase),
        }
    }

    /// A board under a cursor that walks a diagonal, with the fit frame pulsing.
    fn diagram_board(&self, painter: &egui::Painter, field: egui::Rect, phase: f32) {
        let copper = self.theme.danger();
        let ink = self.theme.text();
        let outline = egui::Rect::from_center_size(field.center(), field.size() * 0.62);
        painter.rect_filled(outline, 2.0, copper.gamma_multiply(0.25));
        let glow = 0.35 + pulse(phase) * 0.5;
        painter.rect_stroke(
            outline,
            2.0,
            egui::Stroke::new(1.5, self.theme.warn().gamma_multiply(glow + 0.4)),
            egui::StrokeKind::Inside,
        );
        for step in 1..=3 {
            let inner = outline.shrink(step as f32 * 14.0);
            painter.rect_stroke(
                inner,
                1.0,
                egui::Stroke::new(0.75, ink.gamma_multiply(0.35)),
                egui::StrokeKind::Inside,
            );
        }
        let cursor = egui::pos2(
            outline.left() + 18.0 + (outline.width() - 36.0) * phase,
            outline.center().y + (phase * std::f32::consts::TAU).sin() * 22.0,
        );
        painter.circle_filled(cursor, 3.5, self.theme.accent());
        painter.circle_stroke(
            cursor,
            8.0 + pulse(phase) * 4.0,
            egui::Stroke::new(1.0, self.theme.accent().gamma_multiply(0.5)),
        );
    }

    /// A layer stack whose highlight walks down the rows.
    fn diagram_layers(&self, painter: &egui::Painter, field: egui::Rect, phase: f32) {
        let board = self.theme.text_secondary();
        let active = (phase * 5.0) as usize % 5;
        for row in 0..5 {
            let y = field.top() + 12.0 + row as f32 * 22.0;
            let row_rect = egui::Rect::from_min_size(
                egui::pos2(field.left() + 14.0, y),
                egui::vec2(field.width() - 28.0, 16.0),
            );
            let picked = row == active;
            let colour = if picked { self.theme.danger() } else { board };
            painter.rect_filled(row_rect, 2.0, colour.gamma_multiply(0.35));
            if picked {
                painter.rect_stroke(
                    row_rect,
                    2.0,
                    egui::Stroke::new(1.0, self.theme.accent()),
                    egui::StrokeKind::Inside,
                );
                painter.circle_filled(
                    egui::pos2(row_rect.right() - 10.0, row_rect.center().y),
                    3.0,
                    self.theme.accent(),
                );
            }
        }
    }

    /// A 2 by 2 array: cells land first, then the seams are scored.
    fn diagram_array(&self, painter: &egui::Painter, field: egui::Rect, phase: f32) {
        let cell = egui::vec2(field.width() * 0.36, field.height() * 0.36);
        let mut cells = Vec::new();
        for column in 0..2 {
            for row in 0..2 {
                let origin = egui::pos2(
                    field.left() + field.width() * 0.08 + column as f32 * (cell.x + 12.0),
                    field.top() + field.height() * 0.08 + row as f32 * (cell.y + 12.0),
                );
                cells.push(egui::Rect::from_min_size(origin, cell));
            }
        }
        for (index, cell_rect) in cells.iter().enumerate() {
            let appear = ((phase * 6.0) - index as f32).clamp(0.0, 1.0);
            if appear <= 0.0 {
                continue;
            }
            painter.rect_filled(
                cell_rect.shrink((1.0 - appear) * 6.0),
                2.0,
                self.theme.danger().gamma_multiply(0.25),
            );
            painter.rect_stroke(
                *cell_rect,
                2.0,
                egui::Stroke::new(1.0, self.theme.text_secondary()),
                egui::StrokeKind::Inside,
            );
        }
        // The seams draw themselves after the boards have landed.
        let draw = ((phase - 0.55) * 3.0).clamp(0.0, 1.0);
        if draw > 0.0 {
            let seam = egui::Stroke::new(1.0, self.theme.warn());
            let top = egui::pos2(field.center().x, field.top() + 10.0);
            let mid = egui::pos2(field.center().x, field.center().y);
            painter.line_segment(
                [top, egui::pos2(mid.x, top.y + (mid.y - top.y) * draw)],
                seam,
            );
            let left = egui::pos2(field.left() + 10.0, field.center().y);
            painter.line_segment(
                [left, egui::pos2(left.x + (mid.x - left.x) * draw, mid.y)],
                seam,
            );
        }
    }

    /// Pads with paste openings that grow out of them, then settle back.
    fn diagram_paste(&self, painter: &egui::Painter, field: egui::Rect, phase: f32) {
        let copper = self.theme.danger();
        let accent = self.theme.accent();
        let base = egui::Rect::from_center_size(field.center(), field.size() * 0.62);
        painter.rect_stroke(
            base,
            2.0,
            egui::Stroke::new(1.0, copper),
            egui::StrokeKind::Inside,
        );
        let grow = (phase * 2.0).min(1.0);
        for row in 0..2 {
            for column in 0..3 {
                let pad = egui::Rect::from_center_size(
                    egui::pos2(
                        base.left() + base.width() * (0.22 + 0.28 * column as f32),
                        base.top() + base.height() * (0.35 + 0.3 * row as f32),
                    ),
                    egui::vec2(26.0, 16.0),
                );
                painter.rect_filled(pad, 1.0, copper.gamma_multiply(0.5));
                let spread = 2.0 + grow * 4.0;
                painter.rect_stroke(
                    pad.expand(spread),
                    1.0,
                    egui::Stroke::new(1.5, accent.gamma_multiply(0.6 + grow * 0.4)),
                    egui::StrokeKind::Outside,
                );
            }
        }
    }

    /// A finding that pulses, and a repair that slides over the trace.
    fn diagram_finding(&self, painter: &egui::Painter, field: egui::Rect, phase: f32) {
        let outline = egui::Rect::from_center_size(field.center(), field.size() * 0.66);
        painter.rect_stroke(
            outline,
            2.0,
            egui::Stroke::new(1.0, self.theme.text_secondary()),
            egui::StrokeKind::Inside,
        );
        let trace =
            egui::Rect::from_center_size(outline.center(), egui::vec2(outline.width() * 0.7, 6.0));
        painter.rect_filled(trace, 2.0, self.theme.danger().gamma_multiply(0.6));
        // The repair sweeps across the trace once per loop.
        let sweep = (phase * 1.4).fract();
        painter.rect_filled(
            egui::Rect::from_center_size(
                egui::pos2(trace.left() + trace.width() * sweep, trace.center().y),
                egui::vec2(10.0, 10.0),
            ),
            2.0,
            self.theme.ok().gamma_multiply(0.8),
        );
        let mark = egui::pos2(outline.center().x + 20.0, outline.center().y - 22.0);
        painter.circle_stroke(
            mark,
            9.0 + pulse(phase) * 3.0,
            egui::Stroke::new(1.5, self.theme.warn()),
        );
        painter.text(
            mark,
            egui::Align2::CENTER_CENTER,
            "!",
            egui::FontId::monospace(12.0),
            self.theme.warn(),
        );
    }

    /// An imported outline being fitted to a standard shape.
    ///
    /// The loop walks three pads: the rough outline arrives first, then the
    /// standard shape fades in over it with a tick, which is what the scan in
    /// the recognition window does.
    fn diagram_shapes(&self, painter: &egui::Painter, field: egui::Rect, phase: f32) {
        let stations = 3;
        let station = ((phase * stations as f32) as usize) % stations;
        let local = (phase * stations as f32).fract();
        let centre = field.center();
        let size = (field.height() * 0.28).min(28.0);
        // The fitted shape fades in after the outline has been read.
        let fit = ((local - 0.35) / 0.35).clamp(0.0, 1.0);
        let read = (local / 0.35).clamp(0.0, 1.0);
        let outline = rough_outline(station, centre, size);
        painter.add(egui::Shape::closed_line(
            outline.clone(),
            egui::Stroke::new(
                1.5,
                self.theme.text_secondary().gamma_multiply(1.0 - fit * 0.8),
            ),
        ));
        // A scan line sweeps across while the outline is being read.
        if read < 1.0 {
            let x = field.left() + field.width() * read;
            painter.line_segment(
                [
                    egui::pos2(x, field.top() + 10.0),
                    egui::pos2(x, field.bottom() - 10.0),
                ],
                egui::Stroke::new(1.0, self.theme.accent().gamma_multiply(0.7)),
            );
        }
        if fit > 0.0 {
            let fill = self.theme.danger().gamma_multiply(0.25 * fit);
            let line = egui::Stroke::new(2.0, self.theme.accent().gamma_multiply(fit));
            match station {
                0 => {
                    painter.circle_filled(centre, size * fit, fill);
                    painter.circle_stroke(centre, size * fit, line);
                }
                1 => {
                    let rect = egui::Rect::from_center_size(
                        centre,
                        egui::vec2(size * 2.0, size * 1.2) * fit,
                    );
                    painter.rect_filled(rect, 2.0, fill);
                    painter.rect_stroke(rect, 2.0, line, egui::StrokeKind::Inside);
                }
                _ => {
                    let points = (0..6)
                        .map(|index| {
                            let angle = std::f32::consts::TAU * index as f32 / 6.0;
                            egui::pos2(
                                centre.x + size * fit * angle.cos(),
                                centre.y + size * fit * angle.sin(),
                            )
                        })
                        .collect::<Vec<_>>();
                    painter.add(egui::Shape::convex_polygon(points, fill, line));
                }
            }
            // The tick says the fit is accepted, and only near the end of the
            // station, so it reads as a result rather than decoration.
            let tick = ((local - 0.7) / 0.2).clamp(0.0, 1.0);
            if tick > 0.0 {
                let at = egui::pos2(centre.x + size + 12.0, centre.y - size - 4.0);
                let stroke = egui::Stroke::new(2.0, self.theme.ok().gamma_multiply(tick));
                painter.line_segment([at, at + egui::vec2(4.0, 5.0 * tick)], stroke);
                painter.line_segment(
                    [
                        at + egui::vec2(4.0, 5.0 * tick),
                        at + egui::vec2(12.0, -6.0 * tick),
                    ],
                    stroke,
                );
            }
        }
    }

    /// A sheet that drops into the folder, then the next one follows.
    fn diagram_files(&self, painter: &egui::Painter, field: egui::Rect, phase: f32) {
        let board = self.theme.text_secondary();
        let ink = self.theme.text();
        let folder = egui::Rect::from_min_size(
            egui::pos2(field.left() + 20.0, field.top() + 18.0),
            egui::vec2(46.0, 30.0),
        );
        painter.rect_filled(folder, 2.0, self.theme.warn().gamma_multiply(0.4));
        for row in 0..3 {
            let sheet = egui::Rect::from_min_size(
                egui::pos2(field.left() + 86.0, field.top() + 20.0 + row as f32 * 34.0),
                egui::vec2(64.0, 26.0),
            );
            painter.rect_filled(sheet, 2.0, board.gamma_multiply(0.25));
            painter.rect_stroke(
                sheet,
                2.0,
                egui::Stroke::new(1.0, board),
                egui::StrokeKind::Inside,
            );
            painter.line_segment(
                [
                    egui::pos2(sheet.left() + 8.0, sheet.center().y),
                    egui::pos2(sheet.right() - 8.0, sheet.center().y),
                ],
                egui::Stroke::new(1.0, ink.gamma_multiply(0.5)),
            );
        }
        // One sheet travels towards the folder and fades as it lands.
        let travel = phase;
        let flying = egui::Rect::from_min_size(
            egui::pos2(
                field.left() + 86.0 - 60.0 * travel,
                field.top() + 54.0 - 10.0 * travel,
            ),
            egui::vec2(50.0, 22.0),
        );
        painter.rect_filled(
            flying,
            2.0,
            self.theme.accent_soft().gamma_multiply(1.0 - travel * 0.8),
        );
        painter.rect_stroke(
            flying,
            2.0,
            egui::Stroke::new(1.0, self.theme.accent().gamma_multiply(1.0 - travel * 0.8)),
            egui::StrokeKind::Inside,
        );
    }

    /// A key that is pressed once per loop.
    fn diagram_keys(&self, painter: &egui::Painter, field: egui::Rect, phase: f32) {
        let key = egui::Rect::from_center_size(field.center(), egui::vec2(96.0, 44.0));
        let pressed = (1.0 - (phase * 2.0).fract()).clamp(0.0, 1.0);
        painter.rect_filled(
            key,
            5.0,
            self.theme
                .text_secondary()
                .gamma_multiply(0.3 + pressed * 0.3),
        );
        painter.rect_stroke(
            key.translate(egui::vec2(0.0, pressed * 2.0)),
            5.0,
            egui::Stroke::new(1.0, self.theme.text_secondary()),
            egui::StrokeKind::Inside,
        );
        painter.text(
            key.center(),
            egui::Align2::CENTER_CENTER,
            "Ctrl+Z",
            egui::FontId::monospace(13.0),
            self.theme.text(),
        );
    }

    /// The shell, with the mode chips lighting up one after another.
    fn diagram_panels(&self, painter: &egui::Painter, field: egui::Rect, phase: f32) {
        let board = self.theme.text_secondary();
        let bar = egui::Rect::from_min_size(
            field.min + egui::vec2(10.0, 8.0),
            egui::vec2(field.width() - 20.0, 14.0),
        );
        painter.rect_filled(bar, 2.0, board.gamma_multiply(0.25));
        let chips = 4;
        let active = (phase * chips as f32) as usize % chips;
        for chip in 0..chips {
            let width = 26.0;
            let x = bar.right() - 12.0 - (chips - chip) as f32 * (width + 4.0);
            let rect =
                egui::Rect::from_min_size(egui::pos2(x, bar.top() + 3.0), egui::vec2(width, 8.0));
            painter.rect_filled(
                rect,
                2.0,
                if chip == active {
                    self.theme.accent()
                } else {
                    board.gamma_multiply(0.4)
                },
            );
        }
        let side = |left: bool| {
            let width = field.width() * 0.19;
            let x = if left {
                field.left() + 10.0
            } else {
                field.right() - 10.0 - width
            };
            egui::Rect::from_min_size(
                egui::pos2(x, bar.bottom() + 8.0),
                egui::vec2(width, field.height() - 46.0),
            )
        };
        for panel in [side(true), side(false)] {
            painter.rect_filled(panel, 2.0, self.theme.field());
            painter.rect_stroke(
                panel,
                2.0,
                egui::Stroke::new(1.0, board),
                egui::StrokeKind::Inside,
            );
        }
        let stage = egui::Rect::from_min_max(
            egui::pos2(side(true).right() + 8.0, side(true).top()),
            egui::pos2(side(false).left() - 8.0, side(false).bottom()),
        );
        painter.rect_filled(
            stage,
            2.0,
            self.theme
                .danger()
                .gamma_multiply(0.14 + pulse(phase) * 0.1),
        );
    }

    /// A row of tool buttons with the armed one walking across.
    fn diagram_tools(&self, painter: &egui::Painter, field: egui::Rect, phase: f32) {
        let count = 5;
        let size = 26.0;
        let gap = 8.0;
        let total = count as f32 * size + (count - 1) as f32 * gap;
        let left = field.center().x - total / 2.0;
        let active = (phase * count as f32) as usize % count;
        for index in 0..count {
            let rect = egui::Rect::from_min_size(
                egui::pos2(
                    left + index as f32 * (size + gap),
                    field.center().y - size / 2.0,
                ),
                egui::vec2(size, size),
            );
            let picked = index == active;
            painter.rect_filled(
                rect,
                4.0,
                if picked {
                    self.theme.accent_soft()
                } else {
                    self.theme.text_secondary().gamma_multiply(0.2)
                },
            );
            painter.rect_stroke(
                rect,
                4.0,
                egui::Stroke::new(
                    1.0,
                    if picked {
                        self.theme.accent()
                    } else {
                        self.theme.text_secondary()
                    },
                ),
                egui::StrokeKind::Inside,
            );
        }
    }

    /// A table being filled row by row, then cleared.
    fn diagram_table(&self, painter: &egui::Painter, field: egui::Rect, phase: f32) {
        let board = self.theme.text_secondary();
        let inner = field.shrink2(egui::vec2(18.0, 12.0));
        let row = 16.0;
        let columns = 3;
        let filled_rows = 1 + (phase * 5.0) as usize;
        for line in 0..6 {
            let y = inner.top() + line as f32 * row;
            if y + row > inner.bottom() {
                break;
            }
            if line > filled_rows {
                break;
            }
            let rect = egui::Rect::from_min_size(
                egui::pos2(inner.left(), y),
                egui::vec2(inner.width(), row - 2.0),
            );
            painter.rect_filled(
                rect,
                1.0,
                if line == 0 {
                    self.theme.accent_soft()
                } else {
                    board.gamma_multiply(0.18)
                },
            );
            for column in 1..columns {
                let x = inner.left() + inner.width() * column as f32 / columns as f32;
                painter.line_segment(
                    [egui::pos2(x, y), egui::pos2(x, y + row - 2.0)],
                    egui::Stroke::new(0.75, self.theme.panel_stroke()),
                );
            }
        }
    }

    /// A crosshair that snaps from one grid point to the next.
    fn diagram_crosshair(&self, painter: &egui::Painter, field: egui::Rect, phase: f32) {
        let board = self.theme.text_secondary();
        let step = 26.0;
        let mut x = field.left() + step;
        while x < field.right() {
            painter.line_segment(
                [egui::pos2(x, field.top()), egui::pos2(x, field.bottom())],
                egui::Stroke::new(0.5, board.gamma_multiply(0.25)),
            );
            x += step;
        }
        let mut y = field.top() + step;
        while y < field.bottom() {
            painter.line_segment(
                [egui::pos2(field.left(), y), egui::pos2(field.right(), y)],
                egui::Stroke::new(0.5, board.gamma_multiply(0.25)),
            );
            y += step;
        }
        let targets = [
            egui::pos2(field.left() + step * 2.0, field.top() + step * 3.0),
            egui::pos2(field.left() + step * 5.0, field.top() + step * 2.0),
        ];
        let t = (phase * 2.0).fract();
        let from = targets[0];
        let to = targets[1];
        let centre = from + (to - from) * (t * t * (3.0 - 2.0 * t));
        painter.line_segment(
            [
                egui::pos2(field.left() + 16.0, centre.y),
                egui::pos2(field.right() - 16.0, centre.y),
            ],
            egui::Stroke::new(1.5, self.theme.warn()),
        );
        painter.line_segment(
            [
                egui::pos2(centre.x, field.top() + 12.0),
                egui::pos2(centre.x, field.bottom() - 12.0),
            ],
            egui::Stroke::new(1.5, self.theme.warn()),
        );
        painter.circle_filled(centre, 3.0, self.theme.accent());
    }

    /// Three switches; the middle one flips every loop.
    fn diagram_toggles(&self, painter: &egui::Painter, field: egui::Rect, phase: f32) {
        for row in 0..3 {
            let y = field.center().y - 30.0 + row as f32 * 30.0;
            let track = egui::Rect::from_min_size(
                egui::pos2(field.left() + 26.0, y),
                egui::vec2(34.0, 16.0),
            );
            let on = if row == 1 { phase < 0.5 } else { row == 0 };
            painter.rect_filled(
                track,
                8.0,
                if on {
                    self.theme.accent()
                } else {
                    self.theme.text_secondary().gamma_multiply(0.3)
                },
            );
            let knob = egui::pos2(
                if on {
                    track.right() - 8.0
                } else {
                    track.left() + 8.0
                },
                track.center().y,
            );
            painter.circle_filled(knob, 6.0, self.theme.field());
            let label = egui::Rect::from_min_size(
                egui::pos2(track.right() + 12.0, y + 3.0),
                egui::vec2(field.width() * 0.3, 10.0),
            );
            painter.rect_filled(label, 2.0, self.theme.text_secondary().gamma_multiply(0.22));
        }
    }

    /// A page with a warning that breathes.
    fn diagram_note(&self, painter: &egui::Painter, field: egui::Rect, phase: f32) {
        let sheet = egui::Rect::from_center_size(field.center(), field.size() * 0.6);
        painter.rect_filled(sheet, 3.0, self.theme.text_secondary().gamma_multiply(0.15));
        painter.rect_stroke(
            sheet,
            3.0,
            egui::Stroke::new(1.0, self.theme.text_secondary()),
            egui::StrokeKind::Inside,
        );
        for line in 0..4 {
            let y = sheet.top() + 16.0 + line as f32 * 14.0;
            let width = if line == 0 {
                sheet.width() * 0.5
            } else {
                sheet.width() * 0.7
            };
            painter.line_segment(
                [
                    egui::pos2(sheet.left() + 12.0, y),
                    egui::pos2(sheet.left() + 12.0 + width, y),
                ],
                egui::Stroke::new(1.5, self.theme.text_secondary().gamma_multiply(0.6)),
            );
        }
        let mark = egui::pos2(sheet.right() - 22.0, sheet.top() + 22.0);
        painter.circle_stroke(
            mark,
            8.0 + pulse(phase) * 3.0,
            egui::Stroke::new(1.5, self.theme.warn()),
        );
        painter.text(
            mark,
            egui::Align2::CENTER_CENTER,
            "!",
            egui::FontId::monospace(11.0),
            self.theme.warn(),
        );
    }
}

/// A hand-drawn approximation of the shape at `station`.
///
/// The wobble is what makes the picture read as "an outline that is not yet a
/// standard shape": the fit is the event the loop demonstrates.
fn rough_outline(station: usize, centre: egui::Pos2, size: f32) -> Vec<egui::Pos2> {
    let corners = match station {
        0 => 24,
        1 => 8,
        _ => 6,
    };
    (0..corners)
        .map(|index| {
            let angle = std::f32::consts::TAU * index as f32 / corners as f32;
            let wobble = 1.0 + 0.08 * (index as f32 * 2.3).sin();
            let (rx, ry) = match station {
                1 => (size * 1.1 * wobble, size * 0.68 * wobble),
                _ => (size * wobble, size * wobble),
            };
            egui::pos2(centre.x + rx * angle.cos(), centre.y + ry * angle.sin())
        })
        .collect()
}
