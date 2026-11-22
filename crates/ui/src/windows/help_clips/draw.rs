//! Painting for the twelve Help clips. Every label is looked up, every number is
//! formatted here; the frames themselves come from `HelpClip::state`.

use super::{ClipFrame, HelpClip};
use crate::*;

/// Draws one frame; the caller has already painted the frame and the grid.
pub(super) fn draw(
    clip: HelpClip,
    painter: &egui::Painter,
    rect: egui::Rect,
    frame: &ClipFrame,
    theme: Theme,
    localizer: &Localizer,
) {
    match clip {
        HelpClip::Zoom => zoom(painter, rect, frame, theme, localizer),
        HelpClip::Layers => layers(painter, rect, frame, theme, localizer),
        HelpClip::Select => select(painter, rect, frame, theme, localizer),
        HelpClip::Measure => measure(painter, rect, frame, theme, localizer),
        HelpClip::Trace => super::draw_wires::trace(painter, rect, frame, theme, localizer),
        HelpClip::Trim => super::draw_wires::trim(painter, rect, frame, theme, localizer),
        HelpClip::Panel => super::draw_tools::panel(painter, rect, frame, theme, localizer),
        HelpClip::Dfm => super::draw_tools::dfm(painter, rect, frame, theme, localizer),
        HelpClip::Move => super::draw_tools::movement(painter, rect, frame, theme, localizer),
        HelpClip::QuickPart => {
            super::draw_tools::quick_part(painter, rect, frame, theme, localizer)
        }
        HelpClip::Aperture => super::draw_tools::aperture(painter, rect, frame, theme, localizer),
        HelpClip::Export => super::draw_tools::export(painter, rect, frame, theme, localizer),
    }
}

/// The faint graph paper behind every clip.
pub(super) fn grid(painter: &egui::Painter, rect: egui::Rect, theme: Theme) {
    let stroke = egui::Stroke::new(0.5, theme.panel_stroke().gamma_multiply(0.45));
    let step = 16.0;
    let mut x = rect.left();
    while x < rect.right() {
        painter.line_segment(
            [egui::pos2(x, rect.top()), egui::pos2(x, rect.bottom())],
            stroke,
        );
        x += step;
    }
    let mut y = rect.top();
    while y < rect.bottom() {
        painter.line_segment(
            [egui::pos2(rect.left(), y), egui::pos2(rect.right(), y)],
            stroke,
        );
        y += step;
    }
}

/// A point in unit coordinates inside `rect`.
pub(super) fn at(rect: egui::Rect, x: f32, y: f32) -> egui::Pos2 {
    egui::pos2(
        rect.left() + rect.width() * x,
        rect.top() + rect.height() * y,
    )
}

/// A size in unit coordinates.
pub(super) fn unit(rect: egui::Rect, w: f32, h: f32) -> egui::Vec2 {
    egui::vec2(rect.width() * w, rect.height() * h)
}

/// A left aligned label.
pub(super) fn text(
    painter: &egui::Painter,
    pos: egui::Pos2,
    value: impl ToString,
    size: f32,
    colour: egui::Color32,
) {
    painter.text(
        pos,
        egui::Align2::LEFT_TOP,
        value.to_string(),
        egui::FontId::proportional(size),
        colour,
    );
}

/// A right aligned label.
pub(super) fn right(
    painter: &egui::Painter,
    pos: egui::Pos2,
    value: impl ToString,
    size: f32,
    colour: egui::Color32,
) {
    painter.text(
        pos,
        egui::Align2::RIGHT_TOP,
        value.to_string(),
        egui::FontId::proportional(size),
        colour,
    );
}

/// A monospace number, so columns line up.
pub(super) fn mono(
    painter: &egui::Painter,
    pos: egui::Pos2,
    value: impl ToString,
    size: f32,
    colour: egui::Color32,
) {
    painter.text(
        pos,
        egui::Align2::LEFT_TOP,
        value.to_string(),
        egui::FontId::monospace(size),
        colour,
    );
}

/// A dashed segment.
pub(super) fn dashed(
    painter: &egui::Painter,
    from: egui::Pos2,
    to: egui::Pos2,
    colour: egui::Color32,
) {
    crate::draw_trace::dashed_line(painter, from, to, colour);
}

/// A dashed rectangle, used for a preview or a fit frame.
pub(super) fn dashed_rect(painter: &egui::Painter, rect: egui::Rect, colour: egui::Color32) {
    let corners = [
        rect.left_top(),
        rect.right_top(),
        rect.right_bottom(),
        rect.left_bottom(),
    ];
    for index in 0..4 {
        dashed(painter, corners[index], corners[(index + 1) % 4], colour);
    }
}

/// A board field with its outline.
pub(super) fn board(painter: &egui::Painter, rect: egui::Rect, theme: Theme) {
    painter.rect_filled(rect, 2.0, theme.background());
    painter.rect_stroke(
        rect,
        egui::CornerRadius::same(2),
        egui::Stroke::new(1.0, theme.text_tertiary().gamma_multiply(0.7)),
        egui::StrokeKind::Inside,
    );
}

/// A status strip along the bottom of a clip.
pub(super) fn strip(painter: &egui::Painter, rect: egui::Rect, theme: Theme) -> egui::Rect {
    let bar = egui::Rect::from_min_size(
        egui::pos2(rect.left(), rect.bottom() - 20.0),
        egui::vec2(rect.width(), 20.0),
    );
    painter.rect_filled(bar, 3.0, theme.panel());
    painter.rect_stroke(
        bar,
        egui::CornerRadius::same(3),
        egui::Stroke::new(1.0, theme.panel_stroke()),
        egui::StrokeKind::Inside,
    );
    bar
}

/// The hint line a frame carries, inside the bottom strip.
pub(super) fn hint(
    painter: &egui::Painter,
    bar: egui::Rect,
    frame: &ClipFrame,
    theme: Theme,
    localizer: &Localizer,
) {
    if let Some(key) = frame.status {
        text(
            painter,
            bar.left_top() + egui::vec2(7.0, 4.0),
            localizer.tr(key),
            8.5,
            theme.text_secondary(),
        );
    }
}

/// A copper trace.
pub(super) fn copper(
    painter: &egui::Painter,
    from: egui::Pos2,
    to: egui::Pos2,
    width: f32,
    theme: Theme,
) {
    painter.line_segment([from, to], egui::Stroke::new(width, theme.danger()));
}

/// A pad with its copper ring.
pub(super) fn pad(painter: &egui::Painter, centre: egui::Pos2, radius: f32, theme: Theme) {
    painter.circle_filled(centre, radius, theme.danger());
    painter.circle_stroke(
        centre,
        radius + 1.0,
        egui::Stroke::new(0.7, theme.text_tertiary()),
    );
}

/// A selected object's ring.
pub(super) fn ring(painter: &egui::Painter, centre: egui::Pos2, radius: f32, theme: Theme) {
    painter.circle_stroke(centre, radius, egui::Stroke::new(1.3, theme.accent()));
}

/// The pointer, with the halo the canvas draws.
pub(super) fn cursor(painter: &egui::Painter, pos: egui::Pos2, theme: Theme) {
    painter.circle_filled(pos, 8.0, theme.accent_soft());
    painter.circle_filled(pos, 2.8, theme.accent());
    painter.circle_stroke(
        pos,
        7.0,
        egui::Stroke::new(0.8, theme.accent().gamma_multiply(0.7)),
    );
}

/// Zoom: wheel pan, `Ctrl` wheel zoom, `F` fit.
fn zoom(
    painter: &egui::Painter,
    rect: egui::Rect,
    frame: &ClipFrame,
    theme: Theme,
    localizer: &Localizer,
) {
    let base = unit(rect, 0.56, 0.56);
    let scale = (frame.values[0] / 100.0).clamp(0.70, 1.80);
    let pan = frame.values[1] * (1.0 - frame.values[2]);
    let offset = egui::vec2(-rect.width() * 0.10 * pan, -rect.height() * 0.08 * pan);
    let fit = egui::Rect::from_center_size(rect.center(), base);
    let anchor = at(rect, 0.62, 0.46);
    let resting = rect.center() + offset;
    let centre = anchor + (resting - anchor) * scale;
    let board_rect = egui::Rect::from_center_size(centre, base * scale);
    dashed_rect(painter, fit, theme.accent_line());
    board(painter, board_rect, theme);
    let turn = |x: f32, y: f32| {
        egui::pos2(
            board_rect.left() + board_rect.width() * x,
            board_rect.top() + board_rect.height() * y,
        )
    };
    copper(painter, turn(0.10, 0.70), turn(0.34, 0.70), 2.0, theme);
    copper(painter, turn(0.34, 0.70), turn(0.34, 0.34), 2.0, theme);
    copper(painter, turn(0.34, 0.34), turn(0.72, 0.34), 2.0, theme);
    painter.line_segment(
        [turn(0.10, 0.24), turn(0.50, 0.24)],
        egui::Stroke::new(1.0, theme.text_secondary()),
    );
    for (x, y) in [(0.10, 0.70), (0.34, 0.34), (0.72, 0.34), (0.50, 0.24)] {
        pad(painter, turn(x, y), 3.2, theme);
    }
    cursor(painter, at(rect, frame.cursor.x, frame.cursor.y), theme);
    mono(
        painter,
        rect.left_top() + egui::vec2(8.0, 6.0),
        format!("{:.0}%", frame.values[0]),
        11.0,
        theme.accent_strong(),
    );
    if frame.flags == 2 {
        keycap(painter, at(rect, 0.76, 0.82), "Ctrl", theme);
    } else if frame.flags == 4 {
        keycap(painter, at(rect, 0.82, 0.82), "F", theme);
    }
    let bar = strip(painter, rect, theme);
    hint(painter, bar, frame, theme, localizer);
}

/// One key cap, the way the help page shows a shortcut.
pub(super) fn keycap(painter: &egui::Painter, centre: egui::Pos2, value: &str, theme: Theme) {
    let width = 22.0 + value.chars().count() as f32 * 5.0;
    let cap = egui::Rect::from_center_size(centre, egui::vec2(width, 20.0));
    painter.rect_filled(cap, 4.0, theme.press());
    painter.rect_stroke(
        cap,
        egui::CornerRadius::same(4),
        egui::Stroke::new(1.0, theme.accent_line()),
        egui::StrokeKind::Inside,
    );
    painter.text(
        cap.center(),
        egui::Align2::CENTER_CENTER,
        value,
        egui::FontId::proportional(9.0),
        theme.accent_strong(),
    );
}

/// Layers: the dot hides silk, the grip lifts the drill row, the rows paint the board.
fn layers(
    painter: &egui::Painter,
    rect: egui::Rect,
    frame: &ClipFrame,
    theme: Theme,
    localizer: &Localizer,
) {
    let list = egui::Rect::from_min_max(
        rect.left_top(),
        egui::pos2(rect.left() + rect.width() * 0.56, rect.bottom() - 24.0),
    );
    text(
        painter,
        list.left_top() + egui::vec2(2.0, 2.0),
        localizer.tr("panel-layers").to_uppercase(),
        8.0,
        theme.text_tertiary(),
    );
    let colours = [theme.danger(), theme.text_secondary(), theme.ok()];
    let slot_y = |slot: f32| list.top() + 24.0 + slot * 30.0;
    for (row, colour) in colours.iter().enumerate() {
        let y = if row == 2 {
            slot_y(frame.values[0])
        } else {
            slot_y(row as f32)
        };
        let row_rect = egui::Rect::from_min_size(
            egui::pos2(list.left() + 2.0, y),
            egui::vec2(list.width() - 4.0, 23.0),
        );
        let active = row == 0 && frame.flags & 0x10 != 0;
        painter.rect_filled(
            row_rect,
            4.0,
            if active {
                theme.accent_soft()
            } else {
                theme.row_alt()
            },
        );
        if active {
            painter.rect_stroke(
                row_rect,
                egui::CornerRadius::same(4),
                egui::Stroke::new(1.0, theme.accent_line()),
                egui::StrokeKind::Inside,
            );
        }
        let visible = frame.flags & (1 << row) != 0;
        let dot = egui::pos2(row_rect.left() + 10.0, row_rect.center().y);
        if visible {
            painter.circle_filled(dot, 3.2, *colour);
        } else {
            painter.circle_stroke(dot, 3.0, egui::Stroke::new(1.0, *colour));
        }
        for column in 0..2 {
            for line in 0..3 {
                painter.circle_filled(
                    egui::pos2(
                        row_rect.left() + 22.0 + column as f32 * 4.0,
                        row_rect.center().y - 4.0 + line as f32 * 4.0,
                    ),
                    0.9,
                    theme.text_tertiary(),
                );
            }
        }
        text(
            painter,
            egui::pos2(row_rect.left() + 35.0, row_rect.top() + 4.0),
            localizer.tr(frame.labels[row]),
            9.0,
            if visible {
                theme.text()
            } else {
                theme.text_tertiary()
            },
        );
    }
    let board_rect = egui::Rect::from_min_max(
        egui::pos2(rect.left() + rect.width() * 0.62, rect.top() + 8.0),
        egui::pos2(rect.right() - 4.0, rect.bottom() - 28.0),
    );
    board(painter, board_rect, theme);
    let turn = |x: f32, y: f32| {
        egui::pos2(
            board_rect.left() + board_rect.width() * x,
            board_rect.top() + board_rect.height() * y,
        )
    };
    copper(painter, turn(0.10, 0.78), turn(0.36, 0.78), 2.2, theme);
    copper(painter, turn(0.36, 0.78), turn(0.36, 0.46), 2.2, theme);
    copper(painter, turn(0.36, 0.46), turn(0.72, 0.46), 2.2, theme);
    if frame.flags & 0x02 != 0 {
        painter.line_segment(
            [turn(0.12, 0.22), turn(0.52, 0.22)],
            egui::Stroke::new(1.2, theme.text()),
        );
        painter.line_segment(
            [turn(0.12, 0.32), turn(0.38, 0.32)],
            egui::Stroke::new(1.2, theme.text()),
        );
    }
    for (x, y) in [(0.10, 0.78), (0.36, 0.46), (0.72, 0.46)] {
        pad(painter, turn(x, y), 3.2, theme);
    }
    for x in [0.24, 0.50, 0.76] {
        painter.circle_filled(turn(x, 0.62), 2.2, theme.background());
        painter.circle_stroke(turn(x, 0.62), 2.2, egui::Stroke::new(1.0, theme.ok()));
    }
    cursor(painter, at(rect, frame.cursor.x, frame.cursor.y), theme);
    let bar = strip(painter, rect, theme);
    hint(painter, bar, frame, theme, localizer);
}

/// Select: a click rings one pad, the rubber band rings three more.
fn select(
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
    let turn = |x: f32, y: f32| {
        egui::pos2(
            board_rect.left() + board_rect.width() * x,
            board_rect.top() + board_rect.height() * y,
        )
    };
    copper(painter, turn(0.18, 0.40), turn(0.40, 0.40), 2.0, theme);
    copper(painter, turn(0.40, 0.40), turn(0.40, 0.66), 2.0, theme);
    copper(painter, turn(0.56, 0.30), turn(0.86, 0.30), 1.4, theme);
    let pads = [(0.18, 0.40), (0.60, 0.34), (0.72, 0.64), (0.86, 0.46)];
    for (index, (x, y)) in pads.iter().enumerate() {
        let centre = turn(*x, *y);
        pad(painter, centre, 3.0, theme);
        if (index as u32) < frame.count {
            ring(painter, centre, 7.0, theme);
        }
    }
    if frame.flags & 0x02 != 0 {
        let band = frame.values[0];
        let start = turn(0.48, 0.20);
        let end = egui::pos2(
            start.x + (board_rect.width() * 0.46) * band,
            start.y + (board_rect.height() * 0.56) * band,
        );
        let band_rect = egui::Rect::from_two_pos(start, end);
        painter.rect_filled(band_rect, 1.0, theme.accent_soft());
        dashed_rect(painter, band_rect, theme.accent());
    }
    cursor(painter, at(rect, frame.cursor.x, frame.cursor.y), theme);
    let bar = strip(painter, rect, theme);
    text(
        painter,
        bar.left_top() + egui::vec2(7.0, 4.0),
        format!("{}: {}", localizer.tr("panel-selected"), frame.count),
        8.5,
        theme.text_secondary(),
    );
    if frame.count > 0 {
        right(
            painter,
            bar.right_top() + egui::vec2(-7.0, 4.0),
            localizer.tr("status-confirm-right"),
            8.0,
            theme.text_tertiary(),
        );
    }
}

/// Measure: two clicks and the readout with `Δ X` and `Δ Y`.
fn measure(
    painter: &egui::Painter,
    rect: egui::Rect,
    frame: &ClipFrame,
    theme: Theme,
    localizer: &Localizer,
) {
    let board_rect = egui::Rect::from_min_max(
        rect.left_top() + egui::vec2(4.0, 4.0),
        egui::pos2(rect.left() + rect.width() * 0.60, rect.bottom() - 26.0),
    );
    board(painter, board_rect, theme);
    let start = egui::pos2(
        board_rect.left() + board_rect.width() * 0.26,
        board_rect.top() + board_rect.height() * 0.74,
    );
    let end = egui::pos2(
        board_rect.left() + board_rect.width() * 0.60,
        board_rect.top() + board_rect.height() * 0.30,
    );
    copper(painter, start, end, 1.8, theme);
    pad(painter, start, 3.4, theme);
    pad(painter, end, 3.4, theme);
    if frame.flags & 0x01 != 0 {
        let live = at(rect, frame.cursor.x, frame.cursor.y);
        if frame.flags & 0x02 != 0 {
            painter.line_segment([start, end], egui::Stroke::new(1.2, theme.accent()));
        } else {
            dashed(painter, start, live, theme.accent());
        }
        ring(painter, start, 6.0, theme);
    }
    if frame.flags & 0x02 != 0 {
        ring(painter, end, 6.0, theme);
        let card = egui::Rect::from_min_max(
            egui::pos2(rect.left() + rect.width() * 0.64, rect.top() + 4.0),
            egui::pos2(rect.right() - 4.0, rect.bottom() - 26.0),
        );
        painter.rect_filled(card, 4.0, theme.panel());
        painter.rect_stroke(
            card,
            egui::CornerRadius::same(4),
            egui::Stroke::new(1.0, theme.panel_stroke()),
            egui::StrokeKind::Inside,
        );
        text(
            painter,
            card.left_top() + egui::vec2(6.0, 6.0),
            localizer.tr("measure-title").to_uppercase(),
            8.0,
            theme.text_tertiary(),
        );
        for (index, key) in ["measure-distance", "measure-dx", "measure-dy"]
            .iter()
            .enumerate()
        {
            let y = card.top() + 24.0 + index as f32 * 20.0;
            text(
                painter,
                egui::pos2(card.left() + 6.0, y),
                localizer.tr(key),
                8.0,
                theme.text_secondary(),
            );
            let value = if index == 0 {
                format!("{:.2} mm", frame.values[0])
            } else {
                format!("{:.2}", frame.values[index])
            };
            right(
                painter,
                egui::pos2(card.right() - 6.0, y),
                value,
                9.0,
                if index == 0 {
                    theme.accent_strong()
                } else {
                    theme.text()
                },
            );
        }
    }
    cursor(painter, at(rect, frame.cursor.x, frame.cursor.y), theme);
    let bar = strip(painter, rect, theme);
    hint(painter, bar, frame, theme, localizer);
    if frame.flags & 0x02 != 0 {
        right(
            painter,
            bar.right_top() + egui::vec2(-7.0, 4.0),
            format!("{:.2} mm", frame.values[0]),
            8.5,
            theme.accent_strong(),
        );
    }
}
