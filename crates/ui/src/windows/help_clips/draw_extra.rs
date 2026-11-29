//! Painting for the six clips the text pass added: Stencil paste, the ribbon
//! drag, the armed stencil aperture, the Preferences footer, the Stencil datum
//! and the DFM filter chip.

use super::ClipFrame;
use super::draw::{
    STRIP, TEXT, VALUE, at, board, button, card, dashed_rect, field, hint, inside, mono, note, pad,
    right, ring, strip, text,
};
use crate::*;

/// Stencil paste: copper, paste and the outline; no parts row.
pub(super) fn stencil_paste(
    painter: &egui::Painter,
    rect: egui::Rect,
    frame: &ClipFrame,
    theme: Theme,
    localizer: &Localizer,
) {
    let usable = rect.height() - STRIP - 2.0;
    let list = egui::Rect::from_min_size(rect.left_top(), egui::vec2(rect.width() * 0.48, usable));
    let board_rect = egui::Rect::from_min_max(
        egui::pos2(rect.left() + rect.width() * 0.52, rect.top() + 2.0),
        egui::pos2(rect.right() - 2.0, rect.top() + usable),
    );
    text(
        painter,
        list.left_top() + egui::vec2(2.0, 2.0),
        localizer.tr("panel-layers").to_uppercase(),
        TEXT,
        theme.text_tertiary(),
    );
    let colours = [theme.danger(), theme.warn(), theme.text_tertiary()];
    for (index, key) in frame.labels.iter().enumerate() {
        let row = egui::Rect::from_min_size(
            egui::pos2(list.left() + 2.0, list.top() + 18.0 + index as f32 * 26.0),
            egui::vec2(list.width() - 6.0, 24.0),
        );
        painter.rect_filled(row, 3.0, theme.row_alt());
        painter.circle_filled(
            egui::pos2(row.left() + 10.0, row.center().y),
            2.8,
            colours[index],
        );
        text(
            painter,
            egui::pos2(row.left() + 20.0, row.center().y - TEXT * 0.5),
            localizer.tr(key),
            TEXT,
            theme.text(),
        );
        if index == 1 && frame.flags & 0x02 != 0 {
            painter.rect_stroke(
                row,
                egui::CornerRadius::same(3),
                egui::Stroke::new(1.0, theme.accent_line()),
                egui::StrokeKind::Inside,
            );
        }
    }
    // The Parts overlay has no row in Stencil: it is struck out, not hidden.
    let parts = egui::Rect::from_min_size(
        egui::pos2(list.left() + 2.0, list.top() + 96.0),
        egui::vec2(list.width() - 6.0, 22.0),
    );
    if frame.flags & 0x08 != 0 {
        painter.rect_filled(parts, 3.0, theme.row_alt());
        painter.line_segment(
            [parts.left_center(), parts.right_center()],
            egui::Stroke::new(1.0, theme.panel_stroke()),
        );
        text(
            painter,
            egui::pos2(parts.left() + 10.0, parts.center().y - TEXT * 0.5),
            localizer.tr("layer-kind-parts"),
            TEXT,
            theme.text_tertiary(),
        );
    }
    board(painter, board_rect, theme);
    let opening = egui::Rect::from_center_size(
        board_rect.center(),
        egui::vec2(board_rect.width() * 0.22, board_rect.height() * 0.16),
    );
    if frame.flags & 0x04 != 0 {
        painter.rect_filled(opening, 2.0, theme.accent_soft());
        painter.rect_stroke(
            opening,
            egui::CornerRadius::same(2),
            egui::Stroke::new(1.0, theme.accent()),
            egui::StrokeKind::Inside,
        );
    }
    let bar = strip(painter, rect, theme);
    hint(painter, bar, frame, theme, localizer);
}

/// Ribbon: a row lifted by its grip, a drop line, then the new order.
pub(super) fn ribbon_drag(
    painter: &egui::Painter,
    rect: egui::Rect,
    frame: &ClipFrame,
    theme: Theme,
    localizer: &Localizer,
) {
    let band = egui::Rect::from_min_max(
        rect.left_top() + egui::vec2(2.0, 2.0),
        egui::pos2(rect.right() - 2.0, rect.bottom() - STRIP - 2.0),
    );
    card(painter, band, theme);
    let content = inside(band);
    text(
        painter,
        content.left_top(),
        localizer.tr("prefs-ribbon"),
        TEXT,
        theme.text_tertiary(),
    );
    let rows = [
        "action-move",
        "action-copy",
        "action-rotate",
        "action-delete",
    ];
    let drop = frame.values[1];
    for (index, key) in rows.iter().enumerate() {
        let y = content.top() + 18.0 + index as f32 * 22.0;
        let row = egui::Rect::from_min_size(
            egui::pos2(content.left(), y),
            egui::vec2(content.width(), 20.0),
        );
        let lifted = index == 0 && frame.flags & 0x01 != 0;
        painter.rect_filled(row, 2.0, theme.row_alt());
        if lifted {
            painter.rect_filled(row, 2.0, theme.press());
        }
        text(
            painter,
            egui::pos2(row.left() + 10.0, row.center().y - TEXT * 0.5),
            localizer.tr(key),
            TEXT,
            if lifted {
                theme.accent_strong()
            } else {
                theme.text()
            },
        );
    }
    if frame.flags & 0x01 != 0 {
        let line_y = content.top() + 18.0 + (2.0 + drop) * 22.0;
        painter.line_segment(
            [
                egui::pos2(content.left(), line_y),
                egui::pos2(content.right(), line_y),
            ],
            egui::Stroke::new(1.5, theme.accent()),
        );
    }
    let bar = strip(painter, rect, theme);
    text(
        painter,
        bar.left_top() + egui::vec2(8.0, (STRIP - TEXT) * 0.5),
        localizer.tr(frame.status.unwrap_or("help-clip-ribbon")),
        TEXT,
        theme.text_secondary(),
    );
    note(
        painter,
        bar,
        localizer.tr("prefs-ribbon-order-hint"),
        theme,
        false,
    );
}

/// Stencil aperture: the arm, the collected pads and the window that opens.
pub(super) fn stencil_aperture(
    painter: &egui::Painter,
    rect: egui::Rect,
    frame: &ClipFrame,
    theme: Theme,
    localizer: &Localizer,
) {
    let usable = rect.height() - STRIP - 2.0;
    let board_rect = egui::Rect::from_min_max(
        rect.left_top() + egui::vec2(2.0, 2.0),
        egui::pos2(rect.left() + rect.width() * 0.56, rect.top() + usable),
    );
    board(painter, board_rect, theme);
    let pads = [
        egui::pos2(0.22, 0.40),
        egui::pos2(0.52, 0.40),
        egui::pos2(0.40, 0.66),
    ];
    for (index, point) in pads.iter().enumerate() {
        let centre = at(rect, point.x, point.y);
        pad(painter, centre, 4.0, theme);
        if index < frame.count as usize {
            ring(painter, centre, 9.0, theme);
        }
    }
    if frame.count > 1 {
        let box_rect = egui::Rect::from_min_max(at(rect, 0.16, 0.34), at(rect, 0.58, 0.72));
        dashed_rect(painter, box_rect, theme.accent());
    }
    if frame.flags & 0x02 != 0 {
        let window = egui::Rect::from_min_max(
            egui::pos2(rect.left() + rect.width() * 0.60, rect.top() + 2.0),
            egui::pos2(rect.right() - 2.0, rect.top() + usable),
        );
        card(painter, window, theme);
        let content = inside(window);
        text(
            painter,
            content.left_top(),
            localizer.tr("stencil-paste-design-title"),
            TEXT,
            theme.text_tertiary(),
        );
        text(
            painter,
            content.left_top() + egui::vec2(0.0, 16.0),
            localizer.tr_args(
                "stencil-aperture-count",
                &[("count", frame.count.to_string())],
            ),
            VALUE,
            theme.accent_strong(),
        );
        let apply = egui::Rect::from_min_size(
            egui::pos2(content.left(), content.bottom() - 26.0),
            egui::vec2(content.width(), 24.0),
        );
        button(
            painter,
            apply,
            &localizer.tr("stencil-paste-design-apply"),
            theme,
        );
    }
    let bar = strip(painter, rect, theme);
    text(
        painter,
        bar.left_top() + egui::vec2(8.0, (STRIP - TEXT) * 0.5),
        format!(
            "{}: {} · {}",
            localizer.tr("action-stencil-aperture"),
            frame.count,
            localizer.tr("stencil-aperture-confirm")
        ),
        TEXT,
        theme.text_secondary(),
    );
}

/// Preferences: the cards and the one footer row with two Apply buttons.
pub(super) fn preferences_apply(
    painter: &egui::Painter,
    rect: egui::Rect,
    frame: &ClipFrame,
    theme: Theme,
    localizer: &Localizer,
) {
    let usable = rect.height() - STRIP - 2.0;
    let body = egui::Rect::from_min_max(
        rect.left_top() + egui::vec2(2.0, 2.0),
        egui::pos2(rect.right() - 2.0, rect.top() + usable),
    );
    card(painter, body, theme);
    let content = inside(body);
    for index in 0..6 {
        let cell = egui::Rect::from_min_size(
            egui::pos2(
                content.left() + (index % 3) as f32 * (content.width() / 3.0),
                content.top() + (index / 3) as f32 * 34.0,
            ),
            egui::vec2(content.width() / 3.0 - 4.0, 30.0),
        );
        field(painter, cell, theme);
    }
    // The footer: reset on the left, Apply & close and Apply on the right.
    let footer = egui::Rect::from_min_size(
        egui::pos2(content.left(), content.bottom() - 26.0),
        egui::vec2(content.width(), 26.0),
    );
    painter.line_segment(
        [footer.left_top(), footer.right_top()],
        egui::Stroke::new(1.0, theme.panel_stroke()),
    );
    text(
        painter,
        footer.left_top() + egui::vec2(0.0, 7.0),
        localizer.tr(frame.labels[2]),
        TEXT,
        theme.text_secondary(),
    );
    let close = egui::Rect::from_min_size(
        egui::pos2(footer.right() - 184.0, footer.top() + 2.0),
        egui::vec2(104.0, 22.0),
    );
    let apply = egui::Rect::from_min_size(
        egui::pos2(footer.right() - 76.0, footer.top() + 2.0),
        egui::vec2(76.0, 22.0),
    );
    button(painter, close, &localizer.tr("prefs-apply-close"), theme);
    button(painter, apply, &localizer.tr("action-apply"), theme);
    if frame.flags & 0x02 != 0 {
        text(
            painter,
            egui::pos2(footer.left() + 120.0, footer.top() + 7.0),
            format!("{} · 14:32", localizer.tr("prefs-apply-saved")),
            TEXT,
            theme.ok(),
        );
    }
    let bar = strip(painter, rect, theme);
    if frame.flags & 0x02 != 0 {
        text(
            painter,
            bar.left_top() + egui::vec2(8.0, (STRIP - TEXT) * 0.5),
            localizer.tr("prefs-apply-saved"),
            TEXT,
            theme.ok(),
        );
    } else {
        hint(painter, bar, frame, theme, localizer);
    }
}

/// Datum: the window names the Stencil origin, then `Apply` sets it.
pub(super) fn datum_stencil(
    painter: &egui::Painter,
    rect: egui::Rect,
    frame: &ClipFrame,
    theme: Theme,
    localizer: &Localizer,
) {
    let usable = rect.height() - STRIP - 2.0;
    let window = egui::Rect::from_min_max(
        rect.left_top() + egui::vec2(2.0, 2.0),
        egui::pos2(rect.left() + rect.width() * 0.72, rect.top() + usable),
    );
    card(painter, window, theme);
    let content = inside(window);
    text(
        painter,
        content.left_top(),
        localizer.tr(frame.labels[0]),
        TEXT,
        theme.text_tertiary(),
    );
    let pick = egui::Rect::from_min_size(
        content.left_top() + egui::vec2(0.0, 16.0),
        egui::vec2(content.width() * 0.46, 20.0),
    );
    field(painter, pick, theme);
    text(
        painter,
        pick.left_top() + egui::vec2(6.0, 5.0),
        localizer.tr("datum-pick"),
        TEXT,
        theme.text_secondary(),
    );
    text(
        painter,
        egui::pos2(content.left(), pick.bottom() + 8.0),
        localizer.tr_args("datum-target", &[("origin", localizer.tr(frame.labels[1]))]),
        TEXT,
        theme.accent_strong(),
    );
    for (index, key) in ["X", "Y"].iter().enumerate() {
        let y = pick.bottom() + 26.0 + index as f32 * 22.0;
        text(
            painter,
            egui::pos2(content.left(), y),
            key,
            TEXT,
            theme.text_tertiary(),
        );
        let cell = egui::Rect::from_min_size(
            egui::pos2(content.left() + 14.0, y - 2.0),
            egui::vec2(content.width() * 0.38, 18.0),
        );
        field(painter, cell, theme);
        mono(
            painter,
            cell.left_top() + egui::vec2(5.0, 4.0),
            format!("{:.3}", frame.values[index]),
            TEXT,
            theme.text(),
        );
    }
    let apply = egui::Rect::from_min_size(
        egui::pos2(content.right() - 72.0, content.bottom() - 24.0),
        egui::vec2(72.0, 22.0),
    );
    button(painter, apply, &localizer.tr("datum-apply"), theme);
    // The board corner the picked point sits on.
    let board_rect = egui::Rect::from_min_max(
        egui::pos2(rect.left() + rect.width() * 0.76, rect.top() + 2.0),
        egui::pos2(rect.right() - 2.0, rect.top() + usable),
    );
    board(painter, board_rect, theme);
    if frame.flags & 0x01 != 0 {
        ring(painter, board_rect.left_bottom(), 6.0, theme);
    }
    let bar = strip(painter, rect, theme);
    if frame.flags & 0x02 != 0 {
        text(
            painter,
            bar.left_top() + egui::vec2(8.0, (STRIP - TEXT) * 0.5),
            localizer.tr_args("export-datum", &[("origin", localizer.tr(frame.labels[1]))]),
            TEXT,
            theme.ok(),
        );
    } else {
        hint(painter, bar, frame, theme, localizer);
    }
}

/// DFM filter: a rule chip beside `Issues`, its ✕ and the narrowed groups.
pub(super) fn dfm_filter(
    painter: &egui::Painter,
    rect: egui::Rect,
    frame: &ClipFrame,
    theme: Theme,
    localizer: &Localizer,
) {
    let usable = rect.height() - STRIP - 2.0;
    let pane = egui::Rect::from_min_max(
        rect.left_top() + egui::vec2(2.0, 2.0),
        egui::pos2(rect.right() - 2.0, rect.top() + usable),
    );
    card(painter, pane, theme);
    let content = inside(pane);
    text(
        painter,
        content.left_top(),
        localizer.tr(frame.labels[0]).to_uppercase(),
        TEXT,
        theme.text_tertiary(),
    );
    if frame.flags & 0x01 != 0 && frame.flags & 0x04 == 0 {
        let chip = egui::Rect::from_min_size(
            egui::pos2(content.left() + 44.0, content.top() - 2.0),
            egui::vec2(96.0, 15.0),
        );
        painter.rect_filled(chip, 8.0, theme.accent_soft());
        painter.rect_stroke(
            chip,
            egui::CornerRadius::same(8),
            egui::Stroke::new(1.0, theme.accent_line()),
            egui::StrokeKind::Inside,
        );
        mono(
            painter,
            chip.left_top() + egui::vec2(6.0, 3.0),
            "copper.spacing ×",
            TEXT,
            theme.accent_strong(),
        );
    }
    for (index, value) in ["All 12", "Errors 0", "Warnings 9", "Info 3"]
        .iter()
        .enumerate()
    {
        let x = content.left() + index as f32 * (content.width() / 4.0);
        text(
            painter,
            egui::pos2(x, content.top() + 20.0),
            value,
            TEXT,
            theme.text_secondary(),
        );
    }
    let shown = if frame.flags & 0x02 != 0 && frame.flags & 0x04 == 0 {
        1
    } else {
        3
    };
    for index in 0..shown {
        let y = content.top() + 44.0 + index as f32 * 18.0;
        text(
            painter,
            egui::pos2(content.left(), y),
            localizer.tr("dfm-spacing"),
            TEXT,
            theme.text(),
        );
        right(
            painter,
            egui::pos2(content.right(), y),
            if shown == 1 { "×5" } else { "×3" },
            TEXT,
            theme.text_secondary(),
        );
    }
    let card_rect = egui::Rect::from_min_max(
        egui::pos2(content.left(), content.top() + 100.0),
        egui::pos2(content.right(), content.bottom()),
    );
    field(painter, card_rect, theme);
    text(
        painter,
        card_rect.left_top() + egui::vec2(8.0, 6.0),
        "copper.spacing",
        TEXT,
        theme.danger(),
    );
    text(
        painter,
        card_rect.left_top() + egui::vec2(8.0, 22.0),
        "0.150 / 0.200 mm",
        VALUE,
        theme.text(),
    );
    let bar = strip(painter, rect, theme);
    hint(painter, bar, frame, theme, localizer);
}
