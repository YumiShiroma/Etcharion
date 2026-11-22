//! Painting for the tool clips: panel, DFM, move, quick part, aperture and export.

use super::ClipFrame;
use super::draw::{
    at, board, copper, cursor, dashed_rect, hint, keycap, mono, pad, right, ring, strip, text,
};
use crate::*;

/// Panel: a 2 by 2 array gains rails, a three-hole bridge and a fiducial.
pub(super) fn panel(
    painter: &egui::Painter,
    rect: egui::Rect,
    frame: &ClipFrame,
    theme: Theme,
    localizer: &Localizer,
) {
    text(
        painter,
        rect.left_top() + egui::vec2(6.0, 6.0),
        format!(
            "2×2 · {} 3 · {} 5",
            localizer.tr("panel-gap"),
            localizer.tr("panel-rail")
        ),
        8.5,
        theme.text_tertiary(),
    );
    let panel_rect = egui::Rect::from_min_max(
        egui::pos2(rect.left() + 8.0, rect.top() + 22.0),
        egui::pos2(rect.left() + rect.width() * 0.62, rect.bottom() - 26.0),
    );
    board(painter, panel_rect, theme);
    let rail = if frame.flags & 0x01 != 0 { 10.0 } else { 0.0 };
    if rail > 0.0 {
        painter.rect_stroke(
            panel_rect.shrink(rail * 0.5),
            1.0,
            egui::Stroke::new(6.0, theme.row_alt()),
            egui::StrokeKind::Inside,
        );
    }
    let field = panel_rect.shrink(rail);
    let gap = 6.0;
    let cell = egui::vec2((field.width() - gap) * 0.5, (field.height() - gap) * 0.5);
    for index in 0..frame.count as usize {
        let column = index % 2;
        let row = index / 2;
        let cell_rect = egui::Rect::from_min_size(
            egui::pos2(
                field.left() + column as f32 * (cell.x + gap),
                field.top() + row as f32 * (cell.y + gap),
            ),
            cell,
        );
        painter.rect_filled(cell_rect, 1.0, theme.panel());
        painter.rect_stroke(
            cell_rect,
            egui::CornerRadius::same(1),
            egui::Stroke::new(1.0, theme.text_tertiary()),
            egui::StrokeKind::Inside,
        );
    }
    if frame.flags & 0x02 != 0 {
        let bridge = egui::Rect::from_center_size(
            egui::pos2(field.center().x, field.top() + cell.y * 0.5),
            egui::vec2(24.0, 15.0),
        );
        painter.rect_filled(bridge, 1.0, theme.press());
        painter.rect_stroke(
            bridge,
            egui::CornerRadius::same(1),
            egui::Stroke::new(1.0, theme.accent()),
            egui::StrokeKind::Inside,
        );
        for index in 0..frame.extra {
            let x = bridge.left() + 5.0 + index as f32 * 7.0;
            painter.circle_filled(egui::pos2(x, bridge.center().y), 2.0, theme.background());
            painter.circle_stroke(
                egui::pos2(x, bridge.center().y),
                2.0,
                egui::Stroke::new(0.8, theme.accent()),
            );
        }
    }
    if frame.aux > 0 {
        let fiducial = egui::pos2(
            panel_rect.left() + rail * 0.5,
            panel_rect.top() + rail * 0.5,
        );
        painter.circle_filled(fiducial, 3.4, theme.danger());
        painter.circle_stroke(fiducial, 5.4, egui::Stroke::new(1.0, theme.accent()));
    }
    let card = egui::Rect::from_min_max(
        egui::pos2(rect.left() + rect.width() * 0.68, rect.top() + 22.0),
        egui::pos2(rect.right() - 6.0, rect.bottom() - 26.0),
    );
    painter.rect_filled(card, 4.0, theme.panel());
    painter.rect_stroke(
        card,
        egui::CornerRadius::same(4),
        egui::Stroke::new(1.0, theme.panel_stroke()),
        egui::StrokeKind::Inside,
    );
    for (index, key) in frame.labels.iter().enumerate() {
        text(
            painter,
            egui::pos2(card.left() + 6.0, card.top() + 8.0 + index as f32 * 34.0),
            localizer.tr(key),
            8.0,
            if index == 0 {
                theme.text()
            } else {
                theme.text_tertiary()
            },
        );
    }
    text(
        painter,
        egui::pos2(card.left() + 6.0, card.top() + 22.0),
        format!("{} × {}", frame.values[0], frame.values[1]),
        9.0,
        theme.accent_strong(),
    );
    let bar = strip(painter, rect, theme);
    hint(painter, bar, frame, theme, localizer);
}

/// DFM: a profile, a run and finding rows that arrive one at a time.
pub(super) fn dfm(
    painter: &egui::Painter,
    rect: egui::Rect,
    frame: &ClipFrame,
    theme: Theme,
    localizer: &Localizer,
) {
    dfm_profile(painter, rect, frame, theme, localizer);
    dfm_board(painter, rect, frame, theme);
    dfm_rows(painter, rect, frame, theme, localizer);
}

/// The profile card and the run button on the left.
fn dfm_profile(
    painter: &egui::Painter,
    rect: egui::Rect,
    frame: &ClipFrame,
    theme: Theme,
    localizer: &Localizer,
) {
    let card = egui::Rect::from_min_max(
        rect.left_top() + egui::vec2(4.0, 4.0),
        egui::pos2(
            rect.left() + rect.width() * 0.34,
            rect.top() + rect.height() * 0.54,
        ),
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
        card.left_top() + egui::vec2(6.0, 5.0),
        localizer.tr(frame.labels[0]),
        8.0,
        theme.text_tertiary(),
    );
    let selected = egui::Rect::from_min_size(
        card.left_top() + egui::vec2(5.0, 18.0),
        egui::vec2(card.width() - 10.0, 17.0),
    );
    painter.rect_filled(selected, 3.0, theme.accent_soft());
    painter.rect_stroke(
        selected,
        egui::CornerRadius::same(3),
        egui::Stroke::new(1.0, theme.accent_line()),
        egui::StrokeKind::Inside,
    );
    text(
        painter,
        selected.left_top() + egui::vec2(4.0, 3.0),
        "JLCPCB",
        8.0,
        theme.accent_strong(),
    );
    text(
        painter,
        card.left_top() + egui::vec2(9.0, 39.0),
        "Rezonit",
        8.0,
        theme.text_tertiary(),
    );
    let run = egui::Rect::from_min_size(
        card.left_top() + egui::vec2(5.0, 54.0),
        egui::vec2(card.width() - 10.0, 17.0),
    );
    painter.rect_filled(run, 3.0, theme.press());
    painter.text(
        run.center(),
        egui::Align2::CENTER_CENTER,
        localizer.tr(frame.labels[2]),
        egui::FontId::proportional(8.0),
        theme.text_secondary(),
    );
}

/// The board and its finding marker.
fn dfm_board(painter: &egui::Painter, rect: egui::Rect, frame: &ClipFrame, theme: Theme) {
    let board_rect = egui::Rect::from_min_max(
        egui::pos2(rect.left() + rect.width() * 0.38, rect.top() + 4.0),
        egui::pos2(rect.right() - 4.0, rect.top() + rect.height() * 0.54),
    );
    board(painter, board_rect, theme);
    let turn = |x: f32, y: f32| {
        egui::pos2(
            board_rect.left() + board_rect.width() * x,
            board_rect.top() + board_rect.height() * y,
        )
    };
    copper(painter, turn(0.10, 0.80), turn(0.40, 0.80), 1.8, theme);
    copper(painter, turn(0.40, 0.80), turn(0.40, 0.40), 1.8, theme);
    copper(painter, turn(0.40, 0.40), turn(0.78, 0.40), 1.8, theme);
    if frame.flags & 0x01 != 0 {
        let mark = turn(0.56, 0.40);
        painter.circle_stroke(mark, 6.0, egui::Stroke::new(1.3, theme.danger()));
        painter.line_segment(
            [
                egui::pos2(mark.x, mark.y - 6.0),
                egui::pos2(mark.x, mark.y + 1.0),
            ],
            egui::Stroke::new(1.3, theme.danger()),
        );
    }
}

/// The finding rows that fill one by one.
fn dfm_rows(
    painter: &egui::Painter,
    rect: egui::Rect,
    frame: &ClipFrame,
    theme: Theme,
    localizer: &Localizer,
) {
    text(
        painter,
        egui::pos2(rect.left() + 6.0, rect.top() + rect.height() * 0.58),
        localizer.tr(frame.labels[1]).to_uppercase(),
        8.0,
        theme.text_tertiary(),
    );
    right(
        painter,
        egui::pos2(rect.right() - 6.0, rect.top() + rect.height() * 0.58),
        format!("{} / {}", frame.count, frame.extra),
        8.0,
        theme.text_secondary(),
    );
    let rules = ["dfm-spacing", "dfm-trace-width", "dfm-annular"];
    let colours = [theme.danger(), theme.warn(), theme.text_tertiary()];
    for index in 0..frame.count as usize {
        let y = rect.top() + rect.height() * 0.65 + index as f32 * 20.0;
        let row = egui::Rect::from_min_size(
            egui::pos2(rect.left() + 4.0, y),
            egui::vec2(rect.width() - 8.0, 17.0),
        );
        painter.rect_filled(row, 3.0, theme.panel());
        painter.circle_filled(
            egui::pos2(row.left() + 8.0, row.center().y),
            2.4,
            colours[index],
        );
        text(
            painter,
            egui::pos2(row.left() + 16.0, row.top() + 3.0),
            localizer.tr(rules[index]),
            8.0,
            theme.text(),
        );
        right(
            painter,
            egui::pos2(row.right() - 5.0, row.top() + 3.0),
            "0.150 / 0.200",
            8.0,
            theme.text_secondary(),
        );
    }
}

/// Move: arm, pick, right-click, drag and `Ctrl+Z`.
pub(super) fn movement(
    painter: &egui::Painter,
    rect: egui::Rect,
    frame: &ClipFrame,
    theme: Theme,
    localizer: &Localizer,
) {
    let chip = egui::Rect::from_min_size(
        rect.left_top() + egui::vec2(6.0, 4.0),
        egui::vec2(92.0, 18.0),
    );
    painter.rect_filled(chip, 3.0, theme.press());
    text(
        painter,
        chip.left_top() + egui::vec2(5.0, 4.0),
        localizer.tr("action-move"),
        8.5,
        theme.accent_strong(),
    );
    let board_rect = egui::Rect::from_min_max(
        egui::pos2(rect.left() + 4.0, rect.top() + 28.0),
        egui::pos2(rect.right() - 4.0, rect.bottom() - 26.0),
    );
    board(painter, board_rect, theme);
    let y = board_rect.top() + board_rect.height() * 0.62;
    let offset = board_rect.width() * 0.10 * frame.values[0];
    let from = board_rect.left() + board_rect.width() * 0.20;
    let length = board_rect.width() * 0.30;
    if frame.flags & 0x08 != 0 {
        copper(
            painter,
            egui::pos2(from, y),
            egui::pos2(from + length, y),
            5.0,
            theme,
        );
    }
    if frame.flags & 0x04 != 0 {
        dashed_rect(
            painter,
            egui::Rect::from_min_size(
                egui::pos2(from + offset - 6.0, y - 10.0),
                egui::vec2(length + 12.0, 20.0),
            ),
            theme.warn(),
        );
    }
    copper(
        painter,
        egui::pos2(from + offset, y),
        egui::pos2(from + offset + length, y),
        5.0,
        theme,
    );
    pad(painter, egui::pos2(from + offset, y), 3.4, theme);
    pad(painter, egui::pos2(from + offset + length, y), 3.4, theme);
    if frame.flags & 0x01 != 0 {
        dashed_rect(
            painter,
            egui::Rect::from_min_size(
                egui::pos2(from + offset - 7.0, y - 11.0),
                egui::vec2(length + 14.0, 22.0),
            ),
            theme.accent(),
        );
    }
    if frame.flags & 0x02 != 0 && frame.flags & 0x04 == 0 {
        keycap(
            painter,
            at(rect, 0.72, 0.28),
            &localizer.tr("help-clip-rmb"),
            theme,
        );
    }
    if frame.flags & 0x08 != 0 {
        keycap(painter, at(rect, 0.82, 0.36), "Ctrl+Z", theme);
    }
    cursor(painter, at(rect, frame.cursor.x, frame.cursor.y), theme);
    let bar = strip(painter, rect, theme);
    hint(painter, bar, frame, theme, localizer);
}

/// Quick part: two pads, a right click, `R12`, `Apply`.
pub(super) fn quick_part(
    painter: &egui::Painter,
    rect: egui::Rect,
    frame: &ClipFrame,
    theme: Theme,
    localizer: &Localizer,
) {
    let board_rect = egui::Rect::from_min_max(
        rect.left_top() + egui::vec2(4.0, 4.0),
        egui::pos2(rect.left() + rect.width() * 0.46, rect.bottom() - 26.0),
    );
    board(painter, board_rect, theme);
    let left = egui::pos2(
        board_rect.left() + board_rect.width() * 0.28,
        board_rect.top() + board_rect.height() * 0.44,
    );
    let right_pad = egui::pos2(
        board_rect.left() + board_rect.width() * 0.70,
        board_rect.top() + board_rect.height() * 0.44,
    );
    copper(painter, left, right_pad, 1.4, theme);
    pad(painter, left, 3.6, theme);
    pad(painter, right_pad, 3.6, theme);
    if frame.flags & 0x01 != 0 {
        ring(painter, left, 6.5, theme);
    }
    if frame.flags & 0x02 != 0 {
        ring(painter, right_pad, 6.5, theme);
    }
    if frame.flags & 0x08 != 0 {
        quick_outline(painter, left, right_pad, theme);
    }
    if frame.flags & 0x04 != 0 {
        quick_dialog(painter, rect, frame, theme, localizer);
    }
    cursor(painter, at(rect, frame.cursor.x, frame.cursor.y), theme);
    let bar = strip(painter, rect, theme);
    text(
        painter,
        bar.left_top() + egui::vec2(7.0, 4.0),
        format!("R12 · {}", frame.count),
        8.5,
        theme.text_secondary(),
    );
    right(
        painter,
        bar.right_top() + egui::vec2(-7.0, 4.0),
        localizer.tr("help-clip-quick-part-pick"),
        8.0,
        theme.text_tertiary(),
    );
}

/// The dashed footprint and its crosshair once the part exists.
fn quick_outline(painter: &egui::Painter, left: egui::Pos2, right: egui::Pos2, theme: Theme) {
    let part = egui::Rect::from_min_max(
        egui::pos2(left.x - 14.0, left.y - 14.0),
        egui::pos2(right.x + 14.0, right.y + 14.0),
    );
    dashed_rect(painter, part, theme.accent());
    painter.line_segment(
        [
            egui::pos2(part.center().x, part.center().y - 6.0),
            egui::pos2(part.center().x, part.center().y + 6.0),
        ],
        egui::Stroke::new(1.0, theme.accent()),
    );
    painter.line_segment(
        [
            egui::pos2(part.center().x - 6.0, part.center().y),
            egui::pos2(part.center().x + 6.0, part.center().y),
        ],
        egui::Stroke::new(1.0, theme.accent()),
    );
    text(
        painter,
        egui::pos2(part.left(), part.top() - 12.0),
        "R12",
        8.5,
        theme.accent_strong(),
    );
}

/// The quick-part window: designator, side, pads and Apply.
fn quick_dialog(
    painter: &egui::Painter,
    rect: egui::Rect,
    frame: &ClipFrame,
    theme: Theme,
    localizer: &Localizer,
) {
    let dialog = egui::Rect::from_min_max(
        egui::pos2(rect.left() + rect.width() * 0.48, rect.top() + 6.0),
        egui::pos2(rect.right() - 4.0, rect.bottom() - 26.0),
    );
    painter.rect_filled(dialog, 5.0, theme.panel());
    painter.rect_stroke(
        dialog,
        egui::CornerRadius::same(5),
        egui::Stroke::new(1.0, theme.panel_stroke()),
        egui::StrokeKind::Inside,
    );
    text(
        painter,
        dialog.left_top() + egui::vec2(6.0, 5.0),
        localizer.tr("action-quick-part"),
        8.0,
        theme.text_tertiary(),
    );
    let field = egui::Rect::from_min_size(
        dialog.left_top() + egui::vec2(6.0, 22.0),
        egui::vec2(dialog.width() - 12.0, 17.0),
    );
    painter.rect_filled(field, 3.0, theme.field());
    text(
        painter,
        field.left_top() + egui::vec2(5.0, 3.0),
        "R12",
        8.5,
        theme.text(),
    );
    for (index, key) in frame.labels.iter().enumerate() {
        let y = dialog.top() + 46.0 + index as f32 * 16.0;
        text(
            painter,
            egui::pos2(dialog.left() + 6.0, y),
            localizer.tr(key),
            8.0,
            theme.text_secondary(),
        );
    }
    right(
        painter,
        egui::pos2(dialog.right() - 8.0, dialog.top() + 62.0),
        format!("{:.0}", frame.values[0]),
        8.5,
        theme.accent_strong(),
    );
    let apply = egui::Rect::from_min_size(
        egui::pos2(dialog.right() - 64.0, dialog.bottom() - 20.0),
        egui::vec2(58.0, 15.0),
    );
    painter.rect_filled(apply, 3.0, theme.press());
    painter.text(
        apply.center(),
        egui::Align2::CENTER_CENTER,
        localizer.tr("action-apply"),
        egui::FontId::proportional(8.0),
        theme.text_secondary(),
    );
}

/// Aperture: a home plate whose cut and corner change with the fields.
pub(super) fn aperture(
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
    let card = egui::Rect::from_min_max(
        egui::pos2(rect.left() + 8.0, rect.top() + 12.0),
        egui::pos2(rect.left() + rect.width() * 0.58, rect.bottom() - 34.0),
    );
    painter.rect_filled(card, 4.0, theme.background());
    painter.rect_stroke(
        card,
        egui::CornerRadius::same(4),
        egui::Stroke::new(1.0, theme.panel_stroke()),
        egui::StrokeKind::Inside,
    );
    aperture_plate(painter, card, frame.values[0], frame.values[1], theme);
    aperture_fields(painter, rect, frame, theme, localizer);
    let bar = strip(painter, rect, theme);
    let status = if frame.flags & 0x02 != 0 {
        format!(
            "{} D{} · {} {}",
            localizer.tr("aperture-applied"),
            frame.extra,
            frame.count,
            localizer.tr("aperture-objects")
        )
    } else {
        format!(
            "{} D{} · {} {}",
            localizer.tr("action-apply"),
            frame.extra,
            frame.count,
            localizer.tr("aperture-objects")
        )
    };
    text(
        painter,
        bar.left_top() + egui::vec2(7.0, 4.0),
        status,
        8.5,
        if frame.flags & 0x02 != 0 {
            theme.ok()
        } else {
            theme.text_secondary()
        },
    );
}

/// The home-plate plate: a rounded body with a notch whose depth is the cut.
fn aperture_plate(painter: &egui::Painter, card: egui::Rect, cut: f32, corner: f32, theme: Theme) {
    let centre = card.center();
    let half = egui::vec2(card.width() * 0.30, card.height() * 0.30);
    let r = (5.0 + corner * 30.0).min(half.y);
    let notch = (8.0 + cut * 12.0).min(half.y * 0.8);
    let points = vec![
        egui::pos2(centre.x - half.x + r, centre.y - half.y),
        egui::pos2(centre.x + half.x, centre.y - half.y),
        egui::pos2(centre.x + half.x, centre.y - notch * 0.5),
        egui::pos2(centre.x + half.x - notch, centre.y),
        egui::pos2(centre.x + half.x, centre.y + notch * 0.5),
        egui::pos2(centre.x + half.x, centre.y + half.y),
        egui::pos2(centre.x - half.x + r, centre.y + half.y),
        egui::pos2(centre.x - half.x, centre.y + half.y - r),
        egui::pos2(centre.x - half.x, centre.y - half.y + r),
    ];
    let shape_rect = egui::Rect::from_center_size(centre, half * 2.0);
    painter.rect_filled(shape_rect, r, theme.accent_soft());
    painter.rect_filled(
        egui::Rect::from_min_max(
            egui::pos2(centre.x + half.x - notch, centre.y - notch * 0.5),
            egui::pos2(centre.x + half.x, centre.y + notch * 0.5),
        ),
        0.0,
        theme.background(),
    );
    painter.add(egui::Shape::closed_line(
        points,
        egui::Stroke::new(1.4, theme.accent()),
    ));
    painter.line_segment(
        [
            egui::pos2(centre.x + half.x - notch - 4.0, centre.y),
            egui::pos2(centre.x + half.x + 4.0, centre.y),
        ],
        egui::Stroke::new(1.0, theme.accent_line()),
    );
}

/// The cut and corner fields on the right of the plate.
fn aperture_fields(
    painter: &egui::Painter,
    rect: egui::Rect,
    frame: &ClipFrame,
    theme: Theme,
    localizer: &Localizer,
) {
    for (index, key) in frame.labels.iter().enumerate() {
        let y = rect.top() + rect.height() * 0.14 + index as f32 * 34.0;
        text(
            painter,
            egui::pos2(rect.left() + rect.width() * 0.64, y),
            localizer.tr(key),
            8.0,
            theme.text_tertiary(),
        );
    }
    mono(
        painter,
        egui::pos2(
            rect.left() + rect.width() * 0.64,
            rect.top() + rect.height() * 0.14 + 13.0,
        ),
        format!("{:.2}", frame.values[0]),
        10.0,
        theme.accent_strong(),
    );
    mono(
        painter,
        egui::pos2(
            rect.left() + rect.width() * 0.64,
            rect.top() + rect.height() * 0.14 + 47.0,
        ),
        format!("{:.2}", frame.values[1]),
        10.0,
        theme.accent_strong(),
    );
}

/// The export dialog: format, destination, file count and the run button.
fn export_dialog(
    painter: &egui::Painter,
    rect: egui::Rect,
    frame: &ClipFrame,
    theme: Theme,
    localizer: &Localizer,
) {
    let dialog = egui::Rect::from_min_max(
        egui::pos2(rect.left() + 6.0, rect.top() + 6.0),
        egui::pos2(rect.right() - 6.0, rect.bottom() - 32.0),
    );
    painter.rect_filled(dialog, 5.0, theme.panel());
    painter.rect_stroke(
        dialog,
        egui::CornerRadius::same(5),
        egui::Stroke::new(1.0, theme.panel_stroke()),
        egui::StrokeKind::Inside,
    );
    text(
        painter,
        dialog.left_top() + egui::vec2(7.0, 5.0),
        localizer.tr("export-title").to_uppercase(),
        8.0,
        theme.text_tertiary(),
    );
    text(
        painter,
        egui::pos2(dialog.left() + 7.0, dialog.top() + 26.0),
        localizer.tr("export-format"),
        8.0,
        theme.text_tertiary(),
    );
    let formats = ["Gerber X2", "ODB++", "IPC-2581", "NC Drill", "DXF"];
    for (index, name) in formats.iter().enumerate() {
        let y = dialog.top() + 40.0 + index as f32 * 16.0;
        if index == 0 {
            let row = egui::Rect::from_min_size(
                egui::pos2(dialog.left() + 6.0, y - 2.0),
                egui::vec2(dialog.width() * 0.36, 14.0),
            );
            painter.rect_filled(row, 2.0, theme.accent_soft());
            text(
                painter,
                egui::pos2(row.left() + 4.0, row.top() + 2.0),
                name,
                8.0,
                theme.accent_strong(),
            );
        } else {
            text(
                painter,
                egui::pos2(dialog.left() + 10.0, y),
                name,
                8.0,
                theme.text_tertiary(),
            );
        }
    }
    let path_label = egui::pos2(dialog.left() + dialog.width() * 0.44, dialog.top() + 26.0);
    text(
        painter,
        path_label,
        localizer.tr("export-path"),
        8.0,
        theme.text_tertiary(),
    );
    let path = egui::Rect::from_min_size(
        path_label + egui::vec2(0.0, 13.0),
        egui::vec2(dialog.width() * 0.50, 16.0),
    );
    painter.rect_filled(path, 3.0, theme.field());
    let typed = (frame.values[1] * 9.0).floor() as usize;
    text(
        painter,
        path.left_top() + egui::vec2(5.0, 3.0),
        &"~/pcb/out"[..typed.min(9)],
        8.0,
        theme.text(),
    );
    text(
        painter,
        egui::pos2(path.left(), path.bottom() + 8.0),
        localizer.tr("export-files"),
        8.0,
        theme.text_tertiary(),
    );
    mono(
        painter,
        egui::pos2(path.left() + 70.0, path.bottom() + 8.0),
        frame.count.to_string(),
        9.0,
        theme.accent_strong(),
    );
    let run = egui::Rect::from_min_size(
        egui::pos2(dialog.right() - 74.0, dialog.bottom() - 22.0),
        egui::vec2(66.0, 16.0),
    );
    painter.rect_filled(run, 3.0, theme.press());
    painter.text(
        run.center(),
        egui::Align2::CENTER_CENTER,
        localizer.tr("export-run"),
        egui::FontId::proportional(8.0),
        theme.text_secondary(),
    );
}

/// Export: a folder, a run, and the count with the path.
pub(super) fn export(
    painter: &egui::Painter,
    rect: egui::Rect,
    frame: &ClipFrame,
    theme: Theme,
    localizer: &Localizer,
) {
    let board_rect = egui::Rect::from_min_max(
        rect.left_top() + egui::vec2(10.0, 10.0),
        egui::pos2(rect.right() - 10.0, rect.bottom() - 30.0),
    );
    board(painter, board_rect, theme);
    export_dialog(painter, rect, frame, theme, localizer);
    let bar = strip(painter, rect, theme);
    if frame.flags & 0x02 != 0 {
        painter.circle_filled(
            egui::pos2(bar.left() + 9.0, bar.center().y),
            2.6,
            theme.ok(),
        );
        text(
            painter,
            egui::pos2(bar.left() + 17.0, bar.top() + 4.0),
            format!(
                "{}: {} · ~/pcb/out",
                localizer.tr("status-exported"),
                frame.count
            ),
            8.5,
            theme.ok(),
        );
    } else {
        hint(painter, bar, frame, theme, localizer);
    }
}
