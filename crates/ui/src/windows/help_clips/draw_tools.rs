//! Painting for the tool clips: panel, DFM, move, quick part, aperture and export.

use super::ClipFrame;
use super::draw::{
    STRIP, TEXT, VALUE, at, board, button, card, copper, dashed_rect, field, hint, inside, mono,
    note, pad, right, ring, strip, text,
};
use crate::*;

/// Panel: the three steps on the left, the map and the built numbers.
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
    // The left dock is three steps: array, features, rotation and result.
    for (index, key) in frame.labels.iter().take(3).enumerate() {
        let reached = match index {
            0 => true,
            1 => frame.flags & 0x02 != 0,
            _ => frame.flags & 0x08 != 0,
        };
        let y = content.top() + index as f32 * 15.0;
        painter.circle_filled(
            egui::pos2(content.left() + 3.0, y + 4.0),
            2.0,
            if reached {
                theme.accent()
            } else {
                theme.panel_stroke()
            },
        );
        text(
            painter,
            egui::pos2(content.left() + 11.0, y),
            localizer.tr(key),
            TEXT,
            if reached {
                theme.text()
            } else {
                theme.text_tertiary()
            },
        );
    }
    let rows = [
        (
            "panel-columns",
            format!("{:.0} × {:.0}", frame.values[0], frame.values[1]),
        ),
        ("panel-gap", "3.0".to_string()),
        ("panel-rail", format!("{:.1}", frame.values[2])),
        (
            "panel-fiducial",
            format!(
                "{} · {} {}",
                frame.aux,
                frame.extra,
                localizer.tr("panel-fiducial-pads")
            ),
        ),
    ];
    for (index, (key, value)) in rows.iter().enumerate() {
        let y = content.top() + 50.0 + index as f32 * 18.0;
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
            TEXT,
            theme.text(),
        );
    }
    let bar = strip(painter, rect, theme);
    hint(painter, bar, frame, theme, localizer);
    note(
        painter,
        bar,
        if frame.flags & 0x02 != 0 {
            localizer.tr("panel-step-features")
        } else {
            format!("{} / 4", frame.count)
        },
        theme,
        true,
    );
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
        for index in 0..3 {
            let offset = (index as f32 - 1.0) * pitch;
            let centre = egui::pos2(bridge.center().x, bridge.center().y + offset);
            painter.circle_filled(centre, hole, theme.background());
            painter.circle_stroke(centre, hole, egui::Stroke::new(0.7, theme.accent()));
        }
    }
    if frame.aux > 0 {
        // Both sides: three marks on the rails, each with its pad on top and
        // bottom copper.
        let marks = [
            (
                panel_rect.left() + rail * 0.5,
                panel_rect.top() + rail * 0.5,
            ),
            (
                panel_rect.right() - rail * 0.5,
                panel_rect.top() + rail * 0.5,
            ),
            (
                panel_rect.right() - rail * 0.5,
                panel_rect.bottom() - rail * 0.5,
            ),
        ];
        for (x, y) in marks.iter().take(frame.aux as usize) {
            let fiducial = egui::pos2(*x, *y);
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
}

/// DFM: the hero before a run and the whole report after it.
pub(super) fn dfm(
    painter: &egui::Painter,
    rect: egui::Rect,
    frame: &ClipFrame,
    theme: Theme,
    localizer: &Localizer,
) {
    let top = rect.bottom() - STRIP - 2.0;
    let split = rect.left() + rect.width() * 0.50;
    dfm_dock(painter, rect, top, split, frame, theme, localizer);
    dfm_checklist(painter, rect, top, split, frame, theme, localizer);
    let bar = strip(painter, rect, theme);
    hint(painter, bar, frame, theme, localizer);
}

/// The left dock: a hero and one wide run, or three count cards and the scope.
fn dfm_dock(
    painter: &egui::Painter,
    rect: egui::Rect,
    top: f32,
    right: f32,
    frame: &ClipFrame,
    theme: Theme,
    localizer: &Localizer,
) {
    let dock = egui::Rect::from_min_max(
        rect.left_top() + egui::vec2(2.0, 2.0),
        egui::pos2(right - 4.0, top),
    );
    card(painter, dock, theme);
    let content = inside(dock);
    if frame.flags & 0x02 == 0 {
        text(
            painter,
            content.left_top(),
            localizer.tr("dfm-panel-kicker"),
            TEXT,
            theme.text_tertiary(),
        );
        text(
            painter,
            content.left_top() + egui::vec2(0.0, 16.0),
            localizer.tr(frame.labels[0]),
            VALUE,
            theme.accent_strong(),
        );
        text(
            painter,
            content.left_top() + egui::vec2(0.0, 34.0),
            localizer.tr("dfm-profile-none"),
            TEXT,
            theme.text_secondary(),
        );
        let run = egui::Rect::from_min_size(
            egui::pos2(content.left(), content.top() + 58.0),
            egui::vec2(content.width(), 28.0),
        );
        button(painter, run, &localizer.tr("action-run-dfm"), theme);
        let setup = egui::Rect::from_min_size(
            egui::pos2(content.left(), run.bottom() + 8.0),
            egui::vec2(content.width(), 22.0),
        );
        field(painter, setup, theme);
        text(
            painter,
            setup.left_top() + egui::vec2(8.0, 6.0),
            localizer.tr(frame.labels[2]),
            TEXT,
            theme.text_secondary(),
        );
        return;
    }
    dfm_result(painter, content, frame, theme, localizer);
}

/// The result dock: three count cards, the waived scope, top rules and Setup.
fn dfm_result(
    painter: &egui::Painter,
    content: egui::Rect,
    frame: &ClipFrame,
    theme: Theme,
    localizer: &Localizer,
) {
    // Three count cards: findings, waived and rules.
    let card_w = (content.width() - 8.0) / 3.0;
    for (index, (value, key)) in [
        (frame.count, "dfm-findings"),
        (frame.extra, "dfm-waived"),
        (frame.aux, "dfm-rules"),
    ]
    .iter()
    .enumerate()
    {
        let cell = egui::Rect::from_min_size(
            egui::pos2(
                content.left() + index as f32 * (card_w + 4.0),
                content.top(),
            ),
            egui::vec2(card_w, 34.0),
        );
        field(painter, cell, theme);
        mono(
            painter,
            cell.left_top() + egui::vec2(6.0, 4.0),
            value,
            VALUE,
            theme.accent_strong(),
        );
        text(
            painter,
            cell.left_top() + egui::vec2(6.0, 20.0),
            localizer.tr(key),
            TEXT,
            theme.text_tertiary(),
        );
    }
    // The waived scope, the top rules and the next steps.
    text(
        painter,
        egui::pos2(content.left(), content.top() + 42.0),
        format!(
            "{} · {} {}",
            frame.extra,
            localizer.tr("dfm-waived"),
            localizer.tr("dfm-scope-rules")
        ),
        TEXT,
        theme.text_secondary(),
    );
    for (index, key) in ["dfm-spacing", "dfm-trace-width", "dfm-annular"]
        .iter()
        .take(3)
        .enumerate()
    {
        let y = content.top() + 58.0 + index as f32 * 14.0;
        circle(
            painter,
            egui::pos2(content.left() + 3.0, y + 4.0),
            [theme.danger(), theme.warn(), theme.text_tertiary()][index],
        );
        text(
            painter,
            egui::pos2(content.left() + 11.0, y),
            localizer.tr(key),
            TEXT,
            theme.text(),
        );
    }
    let setup = egui::Rect::from_min_size(
        egui::pos2(content.left(), content.bottom() - 22.0),
        egui::vec2(content.width(), 22.0),
    );
    field(painter, setup, theme);
    text(
        painter,
        setup.left_top() + egui::vec2(8.0, 6.0),
        localizer.tr(frame.labels[2]),
        TEXT,
        theme.text_secondary(),
    );
}

/// The right checklist: severity row, rule groups with `×N`, finding card.
fn dfm_checklist(
    painter: &egui::Painter,
    rect: egui::Rect,
    top: f32,
    left: f32,
    frame: &ClipFrame,
    theme: Theme,
    localizer: &Localizer,
) {
    let pane = egui::Rect::from_min_max(
        egui::pos2(left + 4.0, rect.top() + 2.0),
        egui::pos2(rect.right() - 2.0, top),
    );
    card(painter, pane, theme);
    let content = inside(pane);
    let voice = if frame.flags & 0x04 != 0 {
        theme.text_tertiary()
    } else {
        theme.text()
    };
    text(
        painter,
        content.left_top(),
        localizer.tr(frame.labels[1]).to_uppercase(),
        TEXT,
        voice,
    );
    // `All 12 · Errors 0 · Warnings 9 · Info 3`, the report's own totals.
    for (index, text_value) in ["All 12", "Errors 0", "Warnings 9", "Info 3"]
        .iter()
        .enumerate()
    {
        let x = content.left() + index as f32 * (content.width() / 4.0);
        if index == 0 {
            let chip = egui::Rect::from_min_size(
                egui::pos2(x, content.top() + 15.0),
                egui::vec2(content.width() / 4.0 - 2.0, 15.0),
            );
            painter.rect_filled(chip, 3.0, theme.accent_soft());
        }
        text(
            painter,
            egui::pos2(x + 3.0, content.top() + 18.0),
            text_value,
            TEXT,
            theme.text_secondary(),
        );
    }
    // Rule groups with their counts, then the finding card.
    for (index, (rule, count)) in [
        ("copper.spacing", 5),
        ("copper.trace_width", 4),
        ("drill.annular_ring", 3),
    ]
    .iter()
    .enumerate()
    {
        let y = content.top() + 40.0 + index as f32 * 17.0;
        text(
            painter,
            egui::pos2(content.left(), y),
            localizer.tr(rule),
            TEXT,
            theme.text(),
        );
        right(
            painter,
            egui::pos2(content.right(), y),
            format!("×{count}"),
            TEXT,
            theme.text_secondary(),
        );
    }
    let card_rect = egui::Rect::from_min_max(
        egui::pos2(content.left(), content.top() + 96.0),
        egui::pos2(content.right(), content.bottom()),
    );
    field(painter, card_rect, theme);
    let card = inside(card_rect);
    text(
        painter,
        card.left_top(),
        localizer.tr("dfm-spacing"),
        TEXT,
        theme.danger(),
    );
    text(
        painter,
        card.left_top() + egui::vec2(0.0, 14.0),
        "0.150 / 0.200 mm",
        VALUE,
        theme.text(),
    );
    text(
        painter,
        card.left_top() + egui::vec2(0.0, 30.0),
        "F.Cu · (12.4, 8.0)",
        TEXT,
        theme.text_secondary(),
    );
}

/// A filled dot, so three severities share one line of code.
fn circle(painter: &egui::Painter, centre: egui::Pos2, colour: egui::Color32) {
    painter.circle_filled(centre, 2.4, colour);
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
    // The object is drawn where the drag has it; a dropped move keeps it there
    // and undo returns it to the recorded start.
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
    if frame.flags & 0x02 != 0 {
        dashed_rect(
            painter,
            egui::Rect::from_min_size(
                egui::pos2(from + offset - 7.0, y - 11.0),
                egui::vec2(length + 14.0, 22.0),
            ),
            theme.warn(),
        );
    }
    let bar = strip(painter, rect, theme);
    hint(painter, bar, frame, theme, localizer);
    if frame.flags & 0x0c != 0 {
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
    if frame.flags & 0x04 != 0 && frame.flags & 0x08 == 0 {
        quick_dialog(painter, rect, frame, theme, localizer);
    }
    let bar = strip(painter, rect, theme);
    text(
        painter,
        bar.left_top() + egui::vec2(8.0, (STRIP - TEXT) * 0.5),
        if frame.flags & 0x08 != 0 {
            format!("R12 · {}", frame.count)
        } else {
            format!("{}: {}", localizer.tr("quick-pins"), frame.count)
        },
        TEXT,
        theme.text_secondary(),
    );
    note(
        painter,
        bar,
        localizer.tr(frame.status.unwrap_or("help-clip-quick-part-pick")),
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

/// Aperture: the parameter rail on the left, the preview on the right.
pub(super) fn aperture(
    painter: &egui::Painter,
    rect: egui::Rect,
    frame: &ClipFrame,
    theme: Theme,
    localizer: &Localizer,
) {
    let usable = rect.height() - STRIP - 2.0;
    let applied = frame.flags & 0x02 != 0;
    if applied {
        // The editor closes on success: the board is left with the new shape.
        let board_rect = egui::Rect::from_min_max(
            rect.left_top() + egui::vec2(2.0, 2.0),
            egui::pos2(rect.right() - 2.0, rect.top() + usable),
        );
        board(painter, board_rect, theme);
        aperture_plate(
            painter,
            inside(board_rect),
            frame.values[0],
            frame.values[1],
            theme,
        );
        let bar = strip(painter, rect, theme);
        hint(painter, bar, frame, theme, localizer);
        return;
    }
    let rail = egui::Rect::from_min_max(
        egui::pos2(rect.left() + 2.0, rect.top() + 2.0),
        egui::pos2(rect.left() + rect.width() * 0.46, rect.top() + usable),
    );
    card(painter, rail, theme);
    let content = inside(rail);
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
    // The footer names the code and the objects it will rewrite.
    let apply = egui::Rect::from_min_size(
        egui::pos2(content.left(), content.bottom() - 28.0),
        egui::vec2(content.width(), 28.0),
    );
    button(
        painter,
        apply,
        &format!(
            "{} D{} · {} {}",
            localizer.tr("aperture-apply-to"),
            frame.extra,
            frame.count,
            localizer.tr("aperture-objects")
        ),
        theme,
    );
    let preview = egui::Rect::from_min_max(
        egui::pos2(rect.left() + rect.width() * 0.50, rect.top() + 2.0),
        egui::pos2(rect.right() - 2.0, rect.top() + usable),
    );
    card(painter, preview, theme);
    aperture_plate(
        painter,
        inside(preview),
        frame.values[0],
        frame.values[1],
        theme,
    );
    let bar = strip(painter, rect, theme);
    hint(painter, bar, frame, theme, localizer);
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

/// Export: three format cards, the known file count, and a closed dialog.
pub(super) fn export(
    painter: &egui::Painter,
    rect: egui::Rect,
    frame: &ClipFrame,
    theme: Theme,
    localizer: &Localizer,
) {
    let usable = rect.height() - STRIP - 2.0;
    if frame.flags & 0x02 != 0 {
        let board_rect = egui::Rect::from_min_max(
            rect.left_top() + egui::vec2(2.0, 2.0),
            egui::pos2(rect.right() - 2.0, rect.top() + usable),
        );
        board(painter, board_rect, theme);
        text(
            painter,
            board_rect.left_top() + egui::vec2(8.0, 8.0),
            localizer.tr("status-exported"),
            VALUE,
            theme.ok(),
        );
        let bar = strip(painter, rect, theme);
        hint(painter, bar, frame, theme, localizer);
        return;
    }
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
    // The formats are three cards across, not a column of rows.
    let cards = ["Gerber X2", "ODB++", "IPC-2581"];
    let gap = 5.0;
    let width = (content.width() - gap * 2.0) / 3.0;
    for (index, name) in cards.iter().enumerate() {
        let cell = egui::Rect::from_min_size(
            egui::pos2(
                content.left() + index as f32 * (width + gap),
                content.top() + 16.0,
            ),
            egui::vec2(width, 34.0),
        );
        field(painter, cell, theme);
        if index == 0 {
            painter.rect_stroke(
                cell,
                egui::CornerRadius::same(3),
                egui::Stroke::new(1.0, theme.accent_line()),
                egui::StrokeKind::Inside,
            );
        }
        text(
            painter,
            cell.left_top() + egui::vec2(6.0, 10.0),
            name,
            TEXT,
            if index == 0 {
                theme.accent_strong()
            } else {
                theme.text_tertiary()
            },
        );
    }
    text(
        painter,
        egui::pos2(content.left(), content.top() + 58.0),
        localizer.tr("export-path"),
        TEXT,
        theme.text_tertiary(),
    );
    let path = egui::Rect::from_min_size(
        egui::pos2(content.left(), content.top() + 71.0),
        egui::vec2(content.width(), 22.0),
    );
    field(painter, path, theme);
    let typed = (frame.values[1] * 12.0).floor() as usize;
    text(
        painter,
        path.left_top() + egui::vec2(8.0, (22.0 - TEXT) * 0.5),
        &"/srv/pcb/out"[..typed.min(12)],
        TEXT,
        theme.text(),
    );
    // The count is a property of the selection, known before the run.
    text(
        painter,
        egui::pos2(content.left(), path.bottom() + 8.0),
        format!("{}: {}", localizer.tr("export-files"), frame.count),
        TEXT,
        theme.text_secondary(),
    );
    let run = egui::Rect::from_min_size(
        egui::pos2(content.right() - 74.0, content.bottom() - 26.0),
        egui::vec2(74.0, 26.0),
    );
    button(painter, run, &localizer.tr("export-run"), theme);
    let bar = strip(painter, rect, theme);
    hint(painter, bar, frame, theme, localizer);
}
