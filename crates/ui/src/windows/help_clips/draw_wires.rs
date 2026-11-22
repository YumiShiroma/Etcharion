//! Painting for the wire clips: a trace drawn vertex by vertex and a trim line.

use super::ClipFrame;
use super::draw::{at, board, copper, cursor, dashed, mono, right, ring, strip, text};
use crate::*;

pub(super) fn trace(
    painter: &egui::Painter,
    rect: egui::Rect,
    frame: &ClipFrame,
    theme: Theme,
    localizer: &Localizer,
) {
    let strip_rect = egui::Rect::from_min_size(rect.left_top(), egui::vec2(rect.width(), 28.0));
    painter.rect_filled(strip_rect, 3.0, theme.panel());
    let aperture = egui::Rect::from_min_size(
        strip_rect.left_top() + egui::vec2(5.0, 4.0),
        egui::vec2(86.0, 19.0),
    );
    painter.rect_filled(aperture, 3.0, theme.field());
    painter.circle_stroke(
        egui::pos2(aperture.left() + 10.0, aperture.center().y),
        4.0,
        egui::Stroke::new(1.0, theme.danger()),
    );
    text(
        painter,
        egui::pos2(aperture.left() + 20.0, aperture.top() + 4.0),
        "D12 · 0.50",
        8.5,
        theme.text(),
    );
    let width = egui::Rect::from_min_size(
        strip_rect.left_top() + egui::vec2(96.0, 4.0),
        egui::vec2(74.0, 19.0),
    );
    painter.rect_filled(width, 3.0, theme.field());
    mono(
        painter,
        width.left_top() + egui::vec2(6.0, 4.0),
        format!("{:.2} mm", frame.values[0]),
        8.5,
        theme.accent_strong(),
    );
    text(
        painter,
        egui::pos2(width.right() + 6.0, width.top() + 4.0),
        localizer.tr("dfm-trace-width"),
        8.0,
        theme.text_tertiary(),
    );
    let board_rect = egui::Rect::from_min_max(
        egui::pos2(rect.left() + 4.0, strip_rect.bottom() + 4.0),
        egui::pos2(rect.right() - 4.0, rect.bottom() - 26.0),
    );
    board(painter, board_rect, theme);
    let points = [(0.18, 0.82), (0.38, 0.52), (0.60, 0.52), (0.78, 0.76)];
    let turn = |(x, y): (f32, f32)| {
        egui::pos2(
            board_rect.left() + board_rect.width() * x,
            board_rect.top() + board_rect.height() * y,
        )
    };
    for index in 1..frame.count as usize {
        copper(
            painter,
            turn(points[index - 1]),
            turn(points[index]),
            3.2,
            theme,
        );
    }
    if frame.count > 0 {
        let last = turn(points[frame.count as usize - 1]);
        if frame.flags & 0x01 == 0 {
            dashed(
                painter,
                last,
                at(rect, frame.cursor.x, frame.cursor.y),
                theme.accent(),
            );
        }
        for point in points.iter().take(frame.count as usize) {
            ring(painter, turn(*point), 4.0, theme);
        }
    }
    cursor(painter, at(rect, frame.cursor.x, frame.cursor.y), theme);
    let bar = strip(painter, rect, theme);
    text(
        painter,
        bar.left_top() + egui::vec2(7.0, 4.0),
        format!(
            "{} · {} {}",
            localizer.tr(frame.labels[0]),
            frame.count,
            localizer.tr(frame.labels[1])
        ),
        8.5,
        theme.text_secondary(),
    );
    if frame.flags & 0x01 == 0 && frame.count > 0 {
        right(
            painter,
            bar.right_top() + egui::vec2(-7.0, 4.0),
            localizer.tr("help-clip-trace-click"),
            8.0,
            theme.text_tertiary(),
        );
    }
}

/// Trim: the dashed line crosses two traces, four pieces remain.
pub(super) fn trim(
    painter: &egui::Painter,
    rect: egui::Rect,
    frame: &ClipFrame,
    theme: Theme,
    localizer: &Localizer,
) {
    let board_rect = egui::Rect::from_min_max(
        rect.left_top() + egui::vec2(4.0, 4.0),
        egui::pos2(rect.right() - 4.0, rect.bottom() - 26.0),
    );
    board(painter, board_rect, theme);
    let mid = board_rect.center().y;
    let gap = board_rect.height() * 0.05;
    for x in [0.34, 0.68] {
        let x = board_rect.left() + board_rect.width() * x;
        if frame.flags & 0x02 != 0 {
            copper(
                painter,
                egui::pos2(x, board_rect.top() + board_rect.height() * 0.14),
                egui::pos2(x, mid - gap),
                4.0,
                theme,
            );
            copper(
                painter,
                egui::pos2(x, mid + gap),
                egui::pos2(x, board_rect.bottom() - board_rect.height() * 0.14),
                4.0,
                theme,
            );
        } else {
            copper(
                painter,
                egui::pos2(x, board_rect.top() + board_rect.height() * 0.14),
                egui::pos2(x, board_rect.bottom() - board_rect.height() * 0.14),
                4.0,
                theme,
            );
        }
    }
    if frame.flags & 0x01 != 0 {
        dashed(
            painter,
            egui::pos2(board_rect.left() + board_rect.width() * 0.12, mid),
            egui::pos2(board_rect.left() + board_rect.width() * 0.88, mid),
            theme.accent(),
        );
        if frame.flags & 0x02 == 0 {
            for x in [0.34, 0.68] {
                let x = board_rect.left() + board_rect.width() * x;
                painter.line_segment(
                    [
                        egui::pos2(x - 5.0, mid - 5.0),
                        egui::pos2(x + 5.0, mid + 5.0),
                    ],
                    egui::Stroke::new(1.4, theme.accent()),
                );
                painter.line_segment(
                    [
                        egui::pos2(x - 5.0, mid + 5.0),
                        egui::pos2(x + 5.0, mid - 5.0),
                    ],
                    egui::Stroke::new(1.4, theme.accent()),
                );
            }
        }
    }
    cursor(painter, at(rect, frame.cursor.x, frame.cursor.y), theme);
    let bar = strip(painter, rect, theme);
    text(
        painter,
        bar.left_top() + egui::vec2(7.0, 4.0),
        format!("{} {}", frame.count, localizer.tr("trim-pieces")),
        8.5,
        if frame.flags & 0x02 != 0 {
            theme.ok()
        } else {
            theme.text_secondary()
        },
    );
    right(
        painter,
        bar.right_top() + egui::vec2(-7.0, 4.0),
        localizer.tr("help-clip-trim-apply"),
        8.0,
        theme.text_tertiary(),
    );
}
