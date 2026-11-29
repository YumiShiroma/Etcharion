//! Painting for the wire clips: a trace drawn vertex by vertex and a trim line.

use super::ClipFrame;
use super::draw::{
    STRIP, TEXT, VALUE, at, board, card, copper, dashed, hint, inside, mono, note, right, ring,
    strip, text,
};
use crate::*;

pub(super) fn trace(
    painter: &egui::Painter,
    rect: egui::Rect,
    frame: &ClipFrame,
    theme: Theme,
    localizer: &Localizer,
) {
    let bar_rect = egui::Rect::from_min_size(rect.left_top(), egui::vec2(rect.width(), 30.0));
    card(painter, bar_rect, theme);
    let content = inside(bar_rect);
    text(
        painter,
        content.left_top(),
        "D12 · 0.50",
        TEXT,
        theme.text(),
    );
    let width_value = format!("{:.2} mm", frame.values[0]);
    mono(
        painter,
        egui::pos2(rect.left() + rect.width() * 0.40, content.top()),
        width_value,
        VALUE,
        theme.accent_strong(),
    );
    right(
        painter,
        egui::pos2(content.right(), content.top()),
        localizer.tr("dfm-trace-width"),
        TEXT,
        theme.text_tertiary(),
    );
    let board_rect = egui::Rect::from_min_max(
        egui::pos2(rect.left() + 2.0, bar_rect.bottom() + 4.0),
        egui::pos2(rect.right() - 2.0, rect.bottom() - STRIP - 2.0),
    );
    board(painter, board_rect, theme);
    let points = [
        egui::pos2(0.16, 0.74),
        egui::pos2(0.40, 0.46),
        egui::pos2(0.62, 0.46),
        egui::pos2(0.80, 0.66),
    ];
    for index in 1..frame.count as usize {
        copper(
            painter,
            at(rect, points[index - 1].x, points[index - 1].y),
            at(rect, points[index].x, points[index].y),
            3.2,
            theme,
        );
    }
    if frame.count > 0 {
        let last = points[frame.count as usize - 1];
        if frame.flags & 0x01 == 0 {
            dashed(
                painter,
                at(rect, last.x, last.y),
                at(rect, frame.cursor.x, frame.cursor.y),
                theme.accent(),
            );
        }
        for point in points.iter().take(frame.count as usize) {
            ring(painter, at(rect, point.x, point.y), 4.0, theme);
        }
    }
    let bar = strip(painter, rect, theme);
    text(
        painter,
        bar.left_top() + egui::vec2(8.0, (STRIP - TEXT) * 0.5),
        format!(
            "{} · {} {}",
            localizer.tr(frame.labels[0]),
            frame.count,
            localizer.tr(frame.labels[1])
        ),
        TEXT,
        theme.text_secondary(),
    );
    if frame.flags & 0x01 == 0 && frame.count > 0 {
        note(
            painter,
            bar,
            localizer.tr("help-clip-trace-place"),
            theme,
            false,
        );
    } else if frame.flags & 0x01 != 0 {
        note(painter, bar, localizer.tr("trace-added"), theme, true);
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
        rect.left_top() + egui::vec2(2.0, 2.0),
        egui::pos2(rect.right() - 2.0, rect.bottom() - STRIP - 2.0),
    );
    board(painter, board_rect, theme);
    let mid = at(rect, 0.5, 0.52).y;
    let gap = (rect.height() * 0.035).max(5.0);
    let cut = frame.flags & 0x04 != 0;
    let ended = frame.flags & 0x02 != 0;
    for x in [0.34, 0.68] {
        let x = rect.left() + rect.width() * x;
        let top = rect.top() + rect.height() * 0.14;
        let bottom = rect.top() + rect.height() * 0.86;
        if cut {
            copper(
                painter,
                egui::pos2(x, top),
                egui::pos2(x, mid - gap),
                4.0,
                theme,
            );
            copper(
                painter,
                egui::pos2(x, mid + gap),
                egui::pos2(x, bottom),
                4.0,
                theme,
            );
        } else {
            copper(
                painter,
                egui::pos2(x, top),
                egui::pos2(x, bottom),
                4.0,
                theme,
            );
        }
    }
    if frame.flags & 0x01 != 0 {
        let start = egui::pos2(rect.left() + rect.width() * 0.16, mid);
        let end = egui::pos2(rect.left() + rect.width() * 0.84, mid);
        if ended {
            copper(painter, start, end, 1.6, theme);
        } else {
            dashed(painter, start, end, theme.accent());
        }
    }
    // The crossings are the live preview: they go when the cut is applied.
    if ended && !cut {
        for x in [0.34, 0.68] {
            let x = rect.left() + rect.width() * x;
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
    let bar = strip(painter, rect, theme);
    if cut {
        text(
            painter,
            bar.left_top() + egui::vec2(8.0, (STRIP - TEXT) * 0.5),
            format!("{} {}", frame.count, localizer.tr("trim-pieces")),
            TEXT,
            theme.ok(),
        );
    } else {
        hint(painter, bar, frame, theme, localizer);
    }
    if ended && !cut {
        note(
            painter,
            bar,
            localizer.tr("help-clip-trim-apply"),
            theme,
            false,
        );
    }
}
