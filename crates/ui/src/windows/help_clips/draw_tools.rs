//! Painting for the tool clips: panel, DFM, move, quick part, aperture and export.

use super::ClipFrame;
use super::draw::{
    STRIP, TEXT, VALUE, at, board, button, card, copper, dashed_rect, field, hint, inside, mono,
    note, pad, right, ring, strip, text,
};
use crate::*;

/// Panel: a 2 by 2 array gains rails, a bridge between two cells and a fiducial.
pub(super) fn panel(
    painter: &egui::Painter,
    rect: egui::Rect,
    frame: &ClipFrame,
    theme: Theme,
    localizer: &Localizer,
) {
    let usable = rect.height() - STRIP - 2.0;
    panel_array(painter, rect, frame, theme);
    let card_rect = egui::Rect::from_min_max(
        egui::pos2(rect.left() + rect.width() * 0.61, rect.top() + 2.0),
        egui::pos2(rect.right() - 2.0, rect.top() + usable),
    );
    card(painter, card_rect, theme);
    let content = inside(card_rect);
    let rows = [
        (
            frame.labels[0],
            format!("{:.0} × {:.0}", frame.values[0], frame.values[1]),
        ),
        ("panel-gap", "3.0".to_string()),
        (frame.labels[1], format!("{:.1}", frame.values[2])),
        (frame.labels[2], format!("{}", frame.aux)),
    ];
    for (index, (key, value)) in rows.iter().enumerate() {
        let y = content.top() + index as f32 * 24.0;
        text(
            painter,
            egui::pos2(content.left(), y),
            localizer.tr(key),
            TEXT,
            if index == 0 {
                theme.text()
            } else {
                theme.text_secondary()
            },
        );
        right(
            painter,
            egui::pos2(content.right(), y),
            value,
            VALUE,
            if index == 0 {
                theme.accent_strong()
            } else {
                theme.text()
            },
        );
    }
    let bar = strip(painter, rect, theme);
    hint(painter, bar, frame, theme, localizer);
    note(painter, bar, format!("{} / 4", frame.count), theme, true);
}

/// The 2 by 2 array, its rails, the seam bridge and the far-side fiducial.
fn panel_array(painter: &egui::Painter, rect: egui::Rect, frame: &ClipFrame, theme: Theme) {
    let usable = rect.height() - STRIP - 2.0;
    let panel_rect = egui::Rect::from_min_max(
        egui::pos2(rect.left() + 2.0, rect.top() + 2.0),
        egui::pos2(rect.left() + rect.width() * 0.57, rect.top() + usable),
    );
    board(painter, panel_rect, theme);
    let scale = panel_rect.width() / 73.0;
    let rail = if frame.flags & 0x01 != 0 {
        5.0 * scale
    } else {
        0.0
    };
    let gap = 3.0 * scale;
    let field_rect = panel_rect.shrink2(egui::vec2(rail, rail));
    let cell = egui::vec2(
        (field_rect.width() - gap) * 0.5,
        (field_rect.height() - gap) * 0.5,
    );
    let cell_at = |column: usize, row: usize| {
        egui::Rect::from_min_size(
            egui::pos2(
                field_rect.left() + column as f32 * (cell.x + gap),
                field_rect.top() + row as f32 * (cell.y + gap),
            ),
            cell,
        )
    };
    for index in 0..4 {
        let cell_rect = cell_at(index % 2, index / 2);
        if index < frame.count as usize {
            painter.rect_filled(cell_rect, 1.0, theme.panel());
            painter.rect_stroke(
                cell_rect,
                egui::CornerRadius::same(1),
                egui::Stroke::new(1.0, theme.text_tertiary()),
                egui::StrokeKind::Inside,
            );
        } else {
            dashed_rect(painter, cell_rect, theme.panel_stroke());
        }
    }
    if frame.flags & 0x02 != 0 {
        let bridge = egui::Rect::from_center_size(
            egui::pos2(field_rect.center().x, field_rect.top() + cell.y * 0.5),
            egui::vec2(gap + 6.0, (cell.y * 0.30).min(20.0)),
        );
        painter.rect_filled(bridge, 1.0, theme.press());
        painter.rect_stroke(
            bridge,
            egui::CornerRadius::same(1),
            egui::Stroke::new(1.0, theme.accent()),
            egui::StrokeKind::Inside,
        );
        let pitch = (0.75 * scale).max(3.0);
        let hole = (0.25 * scale).max(1.0);
        for index in 0..frame.extra {
            let offset = (index as f32 - 1.0) * pitch;
            let centre = egui::pos2(bridge.center().x, bridge.center().y + offset);
            painter.circle_filled(centre, hole, theme.background());
            painter.circle_stroke(centre, hole, egui::Stroke::new(0.7, theme.accent()));
        }
    }
    if frame.aux > 0 {
        let fiducial = egui::pos2(
            panel_rect.right() - rail * 0.5,
            panel_rect.bottom() - rail * 0.5,
        );
        painter.circle_filled(fiducial, 3.2, theme.danger());
        painter.circle_stroke(fiducial, 5.4, egui::Stroke::new(1.0, theme.accent()));
        painter.line_segment(
            [
                fiducial - egui::vec2(7.0, 0.0),
                fiducial + egui::vec2(7.0, 0.0),
            ],
            egui::Stroke::new(0.7, theme.accent_line()),
        );
        painter.line_segment(
            [
                fiducial - egui::vec2(0.0, 7.0),
                fiducial + egui::vec2(0.0, 7.0),
            ],
            egui::Stroke::new(0.7, theme.accent_line()),
        );
    }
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
    let bar = strip(painter, rect, theme);
    hint(painter, bar, frame, theme, localizer);
}

/// The profile card and the run button on the left.
fn dfm_profile(
    painter: &egui::Painter,
    rect: egui::Rect,
    frame: &ClipFrame,
    theme: Theme,
    localizer: &Localizer,
) {
    let top = frame_top(rect);
    let card_rect = egui::Rect::from_min_max(
        rect.left_top() + egui::vec2(2.0, 2.0),
        egui::pos2(rect.left() + rect.width() * 0.40, top),
    );
    card(painter, card_rect, theme);
    let content = inside(card_rect);
    let heading = content.height() > 66.0;
    if heading {
        text(
            painter,
            content.left_top(),
            localizer.tr(frame.labels[0]),
            TEXT,
            theme.text_tertiary(),
        );
    }
    let selected = egui::Rect::from_min_size(
        content.left_top() + egui::vec2(0.0, if heading { 14.0 } else { 0.0 }),
        egui::vec2(content.width(), 24.0),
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
        selected.left_top() + egui::vec2(8.0, (24.0 - TEXT) * 0.5),
        "JLCPCB",
        TEXT,
        theme.accent_strong(),
    );
    let run = egui::Rect::from_min_size(
        egui::pos2(content.left(), content.bottom() - 26.0),
        egui::vec2(content.width(), 26.0),
    );
    button(painter, run, &localizer.tr(frame.labels[2]), theme);
}

/// The board and its finding marker.
fn dfm_board(painter: &egui::Painter, rect: egui::Rect, frame: &ClipFrame, theme: Theme) {
    let top = frame_top(rect);
    let board_rect = egui::Rect::from_min_max(
        egui::pos2(rect.left() + rect.width() * 0.44, rect.top() + 2.0),
        egui::pos2(rect.right() - 2.0, top),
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
        painter.circle_stroke(mark, 7.0, egui::Stroke::new(1.2, theme.danger()));
        painter.line_segment(
            [
                egui::pos2(mark.x, mark.y - 7.0),
                egui::pos2(mark.x, mark.y + 1.0),
            ],
            egui::Stroke::new(1.2, theme.danger()),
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
    let top = frame_top(rect) + 6.0;
    text(
        painter,
        egui::pos2(rect.left() + 4.0, top),
        localizer.tr(frame.labels[1]).to_uppercase(),
        TEXT,
        theme.text_tertiary(),
    );
    right(
        painter,
        egui::pos2(rect.right() - 4.0, top),
        format!("{} / {}", frame.count, frame.extra),
        TEXT,
        theme.text_secondary(),
    );
    let rules = ["dfm-spacing", "dfm-trace-width", "dfm-annular"];
    let colours = [theme.danger(), theme.warn(), theme.text_tertiary()];
    for index in 0..frame.count as usize {
        let y = top + 15.0 + index as f32 * 19.0;
        let row = egui::Rect::from_min_size(
            egui::pos2(rect.left() + 2.0, y),
            egui::vec2(rect.width() - 4.0, 18.0),
        );
        painter.rect_filled(row, 3.0, theme.panel());
        painter.circle_filled(
            egui::pos2(row.left() + 10.0, row.center().y),
            2.4,
            colours[index],
        );
        text(
            painter,
            egui::pos2(row.left() + 20.0, row.center().y - TEXT * 0.5),
            localizer.tr(rules[index]),
            TEXT,
            theme.text(),
        );
        right(
            painter,
            egui::pos2(row.right() - 8.0, row.center().y - TEXT * 0.5),
            "0.150 / 0.200",
            TEXT,
            theme.text_secondary(),
        );
    }
}

/// The top section of the DFM frame: profile and board.
fn frame_top(rect: egui::Rect) -> f32 {
    rect.top() + (rect.height() - STRIP) * 0.47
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
        rect.left_top() + egui::vec2(2.0, 2.0),
        egui::vec2((rect.width() * 0.30).max(86.0), 28.0),
    );
    card(painter, chip, theme);
    text(
        painter,
        inside(chip).left_top(),
        localizer.tr("action-move"),
        TEXT,
        theme.accent_strong(),
    );
    let board_rect = egui::Rect::from_min_max(
        egui::pos2(rect.left() + 2.0, chip.bottom() + 4.0),
        egui::pos2(rect.right() - 2.0, rect.bottom() - STRIP - 2.0),
    );
    board(painter, board_rect, theme);
    let y = board_rect.top() + board_rect.height() * 0.58;
    let offset = board_rect.width() * 0.08 * frame.values[0];
    let from = board_rect.left() + board_rect.width() * 0.22;
    let length = board_rect.width() * 0.34;
    if frame.flags & 0x08 != 0 {
        copper(
            painter,
            egui::pos2(from + offset, y),
            egui::pos2(from + offset + length, y),
            5.0,
            theme,
        );
    }
    if frame.flags & 0x04 != 0 {
        dashed_rect(
            painter,
            egui::Rect::from_min_size(
                egui::pos2(from - 7.0, y - 11.0),
                egui::vec2(length + 14.0, 22.0),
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
    let bar = strip(painter, rect, theme);
    hint(painter, bar, frame, theme, localizer);
    if frame.flags & 0x06 != 0 {
        note(painter, bar, "Ctrl+Z", theme, true);
    }
}

/// Quick part: two pads, a right click, `R12`, `Apply`.
pub(super) fn quick_part(
    painter: &egui::Painter,
    rect: egui::Rect,
    frame: &ClipFrame,
    theme: Theme,
    localizer: &Localizer,
) {
    let usable = rect.height() - STRIP - 2.0;
    let board_rect = egui::Rect::from_min_max(
        egui::pos2(rect.left() + 2.0, rect.top() + 2.0),
        egui::pos2(rect.left() + rect.width() * 0.38, rect.top() + usable),
    );
    board(painter, board_rect, theme);
    let left = at(rect, 0.12, 0.46);
    let right_pad = at(rect, 0.27, 0.46);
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
    let bar = strip(painter, rect, theme);
    text(
        painter,
        bar.left_top() + egui::vec2(8.0, (STRIP - TEXT) * 0.5),
        format!("R12 · {}", frame.count),
        TEXT,
        theme.text_secondary(),
    );
    note(
        painter,
        bar,
        localizer.tr("help-clip-quick-part-pick"),
        theme,
        false,
    );
}

/// The dashed footprint and its crosshair once the part exists.
fn quick_outline(painter: &egui::Painter, left: egui::Pos2, right_pad: egui::Pos2, theme: Theme) {
    let part = egui::Rect::from_min_max(
        egui::pos2(left.x - 14.0, left.y - 14.0),
        egui::pos2(right_pad.x + 14.0, right_pad.y + 14.0),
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
        TEXT,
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
    let usable = rect.height() - STRIP - 2.0;
    let dialog = egui::Rect::from_min_max(
        egui::pos2(rect.left() + rect.width() * 0.42, rect.top() + 2.0),
        egui::pos2(rect.right() - 2.0, rect.top() + usable),
    );
    card(painter, dialog, theme);
    let content = inside(dialog);
    text(
        painter,
        content.left_top(),
        localizer.tr("action-quick-part"),
        TEXT,
        theme.text_tertiary(),
    );
    text(
        painter,
        content.left_top() + egui::vec2(0.0, 14.0),
        localizer.tr("quick-reference"),
        TEXT,
        theme.text_secondary(),
    );
    let reference = egui::Rect::from_min_size(
        content.left_top() + egui::vec2(0.0, 27.0),
        egui::vec2(content.width(), 24.0),
    );
    field(painter, reference, theme);
    text(
        painter,
        reference.left_top() + egui::vec2(8.0, (24.0 - VALUE) * 0.5),
        "R12",
        VALUE,
        theme.text(),
    );
    let rows = [
        (frame.labels[1], localizer.tr("panel-fiducial-top")),
        (frame.labels[2], format!("{:.0}", frame.values[1])),
    ];
    for (index, (key, value)) in rows.iter().enumerate() {
        let y = reference.bottom() + 10.0 + index as f32 * 22.0;
        text(
            painter,
            egui::pos2(content.left(), y),
            localizer.tr(key),
            TEXT,
            theme.text_secondary(),
        );
        right(
            painter,
            egui::pos2(content.right(), y),
            value,
            VALUE,
            theme.text(),
        );
    }
    let apply = egui::Rect::from_min_size(
        egui::pos2(content.right() - 72.0, content.bottom() - 26.0),
        egui::vec2(72.0, 26.0),
    );
    button(painter, apply, &localizer.tr("action-apply"), theme);
}

/// Aperture: a home plate whose cut and corner change with the fields.
pub(super) fn aperture(
    painter: &egui::Painter,
    rect: egui::Rect,
    frame: &ClipFrame,
    theme: Theme,
    localizer: &Localizer,
) {
    let usable = rect.height() - STRIP - 2.0;
    let card_rect = egui::Rect::from_min_max(
        egui::pos2(rect.left() + 2.0, rect.top() + 2.0),
        egui::pos2(rect.left() + rect.width() * 0.50, rect.top() + usable),
    );
    card(painter, card_rect, theme);
    aperture_plate(
        painter,
        inside(card_rect),
        frame.values[0],
        frame.values[1],
        theme,
    );
    let fields = egui::Rect::from_min_max(
        egui::pos2(rect.left() + rect.width() * 0.54, rect.top() + 2.0),
        egui::pos2(rect.right() - 2.0, rect.top() + usable),
    );
    card(painter, fields, theme);
    let content = inside(fields);
    text(
        painter,
        content.left_top(),
        localizer.tr(frame.labels[2]),
        TEXT,
        theme.text_tertiary(),
    );
    for (index, key) in [frame.labels[0], frame.labels[1]].iter().enumerate() {
        let y = content.top() + 18.0 + index as f32 * 36.0;
        text(
            painter,
            egui::pos2(content.left(), y),
            localizer.tr(key),
            TEXT,
            theme.text_secondary(),
        );
        mono(
            painter,
            egui::pos2(content.left(), y + 12.0),
            format!("{:.2}", frame.values[index]),
            VALUE,
            theme.accent_strong(),
        );
    }
    let apply = egui::Rect::from_min_size(
        egui::pos2(content.right() - 82.0, content.bottom() - 26.0),
        egui::vec2(82.0, 26.0),
    );
    button(painter, apply, &localizer.tr("action-apply"), theme);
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
        bar.left_top() + egui::vec2(8.0, (STRIP - TEXT) * 0.5),
        status,
        TEXT,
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
    let half = egui::vec2(card.width() * 0.36, card.height() * 0.34);
    let r = (5.0 + corner * 26.0).min(half.y);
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

/// Export: a format, a destination, a run and a count.
pub(super) fn export(
    painter: &egui::Painter,
    rect: egui::Rect,
    frame: &ClipFrame,
    theme: Theme,
    localizer: &Localizer,
) {
    let usable = rect.height() - STRIP - 2.0;
    let dialog = egui::Rect::from_min_max(
        egui::pos2(rect.left() + 2.0, rect.top() + 2.0),
        egui::pos2(rect.right() - 2.0, rect.top() + usable),
    );
    card(painter, dialog, theme);
    let content = inside(dialog);
    text(
        painter,
        content.left_top(),
        localizer.tr("export-title").to_uppercase(),
        TEXT,
        theme.text_tertiary(),
    );
    let column = content.width() * 0.42;
    text(
        painter,
        content.left_top() + egui::vec2(0.0, 18.0),
        localizer.tr("export-format"),
        TEXT,
        theme.text_tertiary(),
    );
    let formats = ["Gerber X2", "ODB++", "IPC-2581", "NC Drill", "DXF"];
    for (index, name) in formats.iter().enumerate() {
        let y = content.top() + 32.0 + index as f32 * 15.0;
        if index == 0 {
            let row = egui::Rect::from_min_size(
                egui::pos2(content.left(), y - 2.0),
                egui::vec2(column, 14.0),
            );
            painter.rect_filled(row, 2.0, theme.accent_soft());
            text(
                painter,
                egui::pos2(row.left() + 4.0, row.top() + 2.0),
                name,
                TEXT,
                theme.accent_strong(),
            );
        } else {
            text(
                painter,
                egui::pos2(content.left() + 4.0, y),
                name,
                TEXT,
                theme.text_tertiary(),
            );
        }
    }
    let right_x = content.left() + content.width() * 0.48;
    text(
        painter,
        egui::pos2(right_x, content.top() + 18.0),
        localizer.tr("export-path"),
        TEXT,
        theme.text_tertiary(),
    );
    let path = egui::Rect::from_min_size(
        egui::pos2(right_x, content.top() + 31.0),
        egui::vec2(content.right() - right_x, 24.0),
    );
    field(painter, path, theme);
    let typed = (frame.values[1] * 9.0).floor() as usize;
    text(
        painter,
        path.left_top() + egui::vec2(8.0, (24.0 - TEXT) * 0.5),
        &"~/pcb/out"[..typed.min(9)],
        TEXT,
        theme.text(),
    );
    let files_y = path.bottom() + 8.0;
    text(
        painter,
        egui::pos2(right_x, files_y),
        localizer.tr("export-files"),
        TEXT,
        theme.text_tertiary(),
    );
    mono(
        painter,
        egui::pos2(right_x + 74.0, files_y),
        frame.count.to_string(),
        VALUE,
        theme.accent_strong(),
    );
    let run = egui::Rect::from_min_size(
        egui::pos2(content.right() - 74.0, content.bottom() - 26.0),
        egui::vec2(74.0, 26.0),
    );
    button(painter, run, &localizer.tr("export-run"), theme);
    let bar = strip(painter, rect, theme);
    if frame.flags & 0x02 != 0 {
        painter.circle_filled(
            egui::pos2(bar.left() + 12.0, bar.center().y),
            2.6,
            theme.ok(),
        );
        text(
            painter,
            bar.left_top() + egui::vec2(20.0, (STRIP - TEXT) * 0.5),
            format!(
                "{}: {} · ~/pcb/out",
                localizer.tr("status-exported"),
                frame.count
            ),
            TEXT,
            theme.ok(),
        );
    } else {
        hint(painter, bar, frame, theme, localizer);
    }
}
