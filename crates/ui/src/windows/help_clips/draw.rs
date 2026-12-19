//! Painting for the Help clips. Every label is looked up, every number is
//! formatted here; the frames themselves come from `HelpClip::state`.
//!
//! All of them share one grammar: a board canvas with a faint grid, a status
//! strip in the application's style, a pointer with a halo, a ring pulse for
//! every click and a two-finger mark for a right click. Nothing smaller than
//! [`TEXT`] is printed, and every card keeps its content eight points inside
//! its frame.

use super::{ClipFrame, HelpClip};
use crate::*;

/// The smallest type the clips print.
pub(super) const TEXT: f32 = 9.5;
/// A printed value.
pub(super) const VALUE: f32 = 10.5;
/// Height of the status strip.
pub(super) const STRIP: f32 = 22.0;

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
        HelpClip::Pan | HelpClip::ZoomAt | HelpClip::Fit => {
            zoom(painter, rect, frame, theme, localizer)
        }
        HelpClip::LayersHide | HelpClip::LayersReorder => {
            layers(painter, rect, frame, theme, localizer)
        }
        HelpClip::Pick | HelpClip::Box => select(painter, rect, frame, theme, localizer),
        HelpClip::Measure => measure(painter, rect, frame, theme, localizer),
        HelpClip::TraceDraw | HelpClip::TracePlace => {
            super::draw_wires::trace(painter, rect, frame, theme, localizer)
        }
        HelpClip::TrimLine | HelpClip::TrimCut => {
            super::draw_wires::trim(painter, rect, frame, theme, localizer)
        }
        HelpClip::Panel => super::draw_tools::panel(painter, rect, frame, theme, localizer),
        HelpClip::Dfm => super::draw_tools::dfm(painter, rect, frame, theme, localizer),
        HelpClip::Move => super::draw_tools::movement(painter, rect, frame, theme, localizer),
        HelpClip::QuickPartPick | HelpClip::QuickPartApply => {
            super::draw_tools::quick_part(painter, rect, frame, theme, localizer)
        }
        HelpClip::ApertureEdit | HelpClip::ApertureApply => {
            super::draw_tools::aperture(painter, rect, frame, theme, localizer)
        }
        HelpClip::Export => super::draw_tools::export(painter, rect, frame, theme, localizer),
        HelpClip::StencilPaste => {
            super::draw_extra::stencil_paste(painter, rect, frame, theme, localizer)
        }
        HelpClip::RibbonDrag => {
            super::draw_extra::ribbon_drag(painter, rect, frame, theme, localizer)
        }
        HelpClip::StencilAperture => {
            super::draw_extra::stencil_aperture(painter, rect, frame, theme, localizer)
        }
        HelpClip::PreferencesApply => {
            super::draw_extra::preferences_apply(painter, rect, frame, theme, localizer)
        }
        HelpClip::DatumStencil => {
            super::draw_extra::datum_stencil(painter, rect, frame, theme, localizer)
        }
        HelpClip::DfmFilter => {
            super::draw_extra::dfm_filter(painter, rect, frame, theme, localizer)
        }
        HelpClip::StartImport
        | HelpClip::ReportsTabs
        | HelpClip::ReportsSave
        | HelpClip::ShortcutsOpen
        | HelpClip::LimitNcMill
        | HelpClip::ReportProblem
        | HelpClip::SaveProject => {
            super::draw_tools::export(painter, rect, frame, theme, localizer)
        }
        HelpClip::WindowPanels | HelpClip::HiddenLayer => {
            layers(painter, rect, frame, theme, localizer)
        }
        HelpClip::SelectFilter => select(painter, rect, frame, theme, localizer),
        HelpClip::PanelSetup => super::draw_tools::panel(painter, rect, frame, theme, localizer),
        HelpClip::StencilFiducial => {
            super::draw_extra::stencil_aperture(painter, rect, frame, theme, localizer)
        }
    }
    overlay(painter, rect, frame, theme);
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

/// A card: the surface the clips print fields on.
pub(super) fn card(painter: &egui::Painter, rect: egui::Rect, theme: Theme) {
    painter.rect_filled(rect, 4.0, theme.panel());
    painter.rect_stroke(
        rect,
        egui::CornerRadius::same(4),
        egui::Stroke::new(1.0, theme.panel_stroke()),
        egui::StrokeKind::Inside,
    );
}

/// The content rectangle of a card, eight points inside its frame.
pub(super) fn inside(rect: egui::Rect) -> egui::Rect {
    rect.shrink(8.0)
}

/// A field: a recessed value the reader can act on.
pub(super) fn field(painter: &egui::Painter, rect: egui::Rect, theme: Theme) {
    painter.rect_filled(rect, 3.0, theme.field());
    painter.rect_stroke(
        rect,
        egui::CornerRadius::same(3),
        egui::Stroke::new(1.0, theme.panel_stroke()),
        egui::StrokeKind::Inside,
    );
}

/// A button. The label sits eight points inside its frame.
pub(super) fn button(painter: &egui::Painter, rect: egui::Rect, label: &str, theme: Theme) {
    painter.rect_filled(rect, 3.0, theme.press());
    painter.rect_stroke(
        rect,
        egui::CornerRadius::same(3),
        egui::Stroke::new(1.0, theme.accent_line()),
        egui::StrokeKind::Inside,
    );
    painter.text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        label,
        egui::FontId::proportional(TEXT),
        theme.accent_strong(),
    );
}

/// A status strip along the bottom of a clip, in the application's style.
pub(super) fn strip(painter: &egui::Painter, rect: egui::Rect, theme: Theme) -> egui::Rect {
    let bar = egui::Rect::from_min_size(
        egui::pos2(rect.left(), rect.bottom() - STRIP),
        egui::vec2(rect.width(), STRIP),
    );
    painter.rect_filled(bar, 0.0, theme.panel());
    painter.line_segment(
        [bar.left_top(), bar.right_top()],
        egui::Stroke::new(1.0, theme.panel_stroke()),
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
            bar.left_top() + egui::vec2(8.0, (STRIP - TEXT) * 0.5),
            localizer.tr(key),
            TEXT,
            theme.text_secondary(),
        );
    }
}

/// Plain right-aligned text in the strip, for a count or a shortcut.
pub(super) fn note(
    painter: &egui::Painter,
    bar: egui::Rect,
    value: impl ToString,
    theme: Theme,
    strong: bool,
) {
    right(
        painter,
        bar.right_top() + egui::vec2(-8.0, (STRIP - TEXT) * 0.5),
        value,
        TEXT,
        if strong {
            theme.accent_strong()
        } else {
            theme.text_tertiary()
        },
    );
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
    painter.circle_stroke(
        pos,
        7.0,
        egui::Stroke::new(0.8, theme.accent().gamma_multiply(0.7)),
    );
    painter.circle_filled(pos, 2.8, theme.accent());
}

/// The shared overlays: every click pulses, a right click is two fingers, and
/// the pointer is always the same small target with a soft halo.
fn overlay(painter: &egui::Painter, rect: egui::Rect, frame: &ClipFrame, theme: Theme) {
    for click in frame.clicks.iter().take(usize::from(frame.click_count)) {
        let pos = at(rect, click.x, click.y);
        painter.circle_stroke(pos, 9.0, egui::Stroke::new(1.0, theme.accent_line()));
    }
    if let Some(tap) = frame.tap {
        two_fingers(painter, at(rect, tap.x, tap.y), theme);
    }
    cursor(painter, at(rect, frame.cursor.x, frame.cursor.y), theme);
}

/// Two fingertips with a soft halo: the canvas way of saying right click.
fn two_fingers(painter: &egui::Painter, pos: egui::Pos2, theme: Theme) {
    painter.circle_filled(pos, 10.0, theme.accent_soft());
    painter.circle_stroke(pos, 10.0, egui::Stroke::new(1.0, theme.accent_line()));
    for dx in [-3.6, 3.6] {
        painter.circle_filled(pos + egui::vec2(dx, 0.0), 2.4, theme.accent());
    }
}

/// Zoom: wheel pan, `Ctrl` wheel zoom, `F` fit.
fn zoom(
    painter: &egui::Painter,
    rect: egui::Rect,
    frame: &ClipFrame,
    theme: Theme,
    localizer: &Localizer,
) {
    let base = unit(rect, 0.50, 0.50);
    let scale = (frame.values[0] / 100.0).clamp(0.65, 1.90);
    let pan = frame.values[1] * (1.0 - frame.values[2]);
    let offset = egui::vec2(-rect.width() * 0.09 * pan, -rect.height() * 0.05 * pan);
    let anchor = at(rect, 0.62, 0.46);
    let resting = rect.center() + offset - egui::vec2(0.0, STRIP * 0.5);
    let centre = anchor + (resting - anchor) * scale;
    let board_rect = egui::Rect::from_center_size(centre, base * scale);
    // The dashed frame is the rectangle the board lands on at 100 %; `fit`
    // ends there, not at a smaller thumbnail.
    let fit = egui::Rect::from_center_size(resting, base);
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
    // Crosshair on the anchor: the zoom turns about this point.
    painter.line_segment(
        [
            anchor - egui::vec2(12.0, 0.0),
            anchor + egui::vec2(12.0, 0.0),
        ],
        egui::Stroke::new(0.7, theme.accent_line()),
    );
    painter.line_segment(
        [
            anchor - egui::vec2(0.0, 12.0),
            anchor + egui::vec2(0.0, 12.0),
        ],
        egui::Stroke::new(0.7, theme.accent_line()),
    );
    let readout = egui::Rect::from_min_size(
        rect.left_top() + egui::vec2(4.0, 4.0),
        egui::vec2(72.0, 40.0),
    );
    card(painter, readout, theme);
    let content = inside(readout);
    text(
        painter,
        content.left_top(),
        localizer.tr("panel-zoom"),
        TEXT,
        theme.text_tertiary(),
    );
    mono(
        painter,
        content.left_top() + egui::vec2(0.0, 14.0),
        format!("{:.0}%", frame.values[0]),
        VALUE,
        theme.accent_strong(),
    );
    let bar = strip(painter, rect, theme);
    hint(painter, bar, frame, theme, localizer);
    note(
        painter,
        bar,
        match frame.flags {
            1 => localizer.tr("help-clip-zoom-wheel"),
            2 => "Ctrl".to_owned(),
            _ => "F".to_owned(),
        },
        theme,
        true,
    );
}

/// Layers: the dot hides silk, the grip lifts the drill row, the row becomes active.
fn layers(
    painter: &egui::Painter,
    rect: egui::Rect,
    frame: &ClipFrame,
    theme: Theme,
    localizer: &Localizer,
) {
    let usable = rect.height() - STRIP - 2.0;
    let list = egui::Rect::from_min_size(rect.left_top(), egui::vec2(rect.width() * 0.52, usable));
    let pane = egui::Rect::from_min_max(
        egui::pos2(rect.left() + rect.width() * 0.56, rect.top()),
        egui::pos2(rect.right(), rect.top() + usable),
    );
    text(
        painter,
        list.left_top() + egui::vec2(2.0, 2.0),
        localizer.tr("panel-layers").to_uppercase(),
        TEXT,
        theme.text_tertiary(),
    );
    let top = list.top() + 18.0;
    let gap = 4.0;
    let row_h = ((list.bottom() - top - gap * 3.0) / 4.0).clamp(16.0, 34.0);
    let slot = |index: f32| top + index * (row_h + gap);
    let colours = [theme.danger(), theme.text_secondary(), theme.ok()];
    let drill_slot = frame.values[0];
    let dragging = frame.flags & 0x08 != 0;
    let settled = drill_slot < 0.5;
    // The list is top-first; the canvas below is painted bottom-first.
    let order = if settled {
        [1usize, 2, 0]
    } else {
        [0usize, 1, 2]
    };
    if dragging && !settled {
        let destination = egui::Rect::from_min_size(
            egui::pos2(list.left() + 2.0, slot(2.0)),
            egui::vec2(list.width() - 8.0, row_h),
        );
        dashed_rect(painter, destination, theme.accent_line());
    }
    for (slot_index, row) in order.iter().enumerate() {
        let y = if *row == 0 && dragging && !settled {
            slot(0.0) + (slot(2.0) - slot(0.0)) * (1.0 - drill_slot)
        } else {
            slot(slot_index as f32)
        };
        let lifted = *row == 0 && dragging;
        let row_rect = egui::Rect::from_min_size(
            egui::pos2(list.left() + if lifted { 6.0 } else { 2.0 }, y),
            egui::vec2(list.width() - 8.0, row_h),
        );
        let active = *row == 0 && frame.flags & 0x10 != 0;
        let visible = frame.flags & (1 << row) != 0;
        layer_row(
            painter,
            row_rect,
            frame.labels[*row],
            colours[*row],
            visible,
            active,
            lifted,
            theme,
            localizer,
        );
    }
    // The board outline is pinned in the list; it is not draggable and never
    // leaves while a name filter narrows the stack.
    let outline = egui::Rect::from_min_size(
        egui::pos2(list.left() + 2.0, slot(3.0)),
        egui::vec2(list.width() - 8.0, row_h),
    );
    painter.rect_filled(outline, 4.0, theme.row_alt());
    painter.circle_filled(
        egui::pos2(outline.left() + 12.0, outline.center().y),
        3.2,
        theme.text_tertiary(),
    );
    text(
        painter,
        egui::pos2(outline.left() + 38.0, outline.center().y - TEXT * 0.5),
        localizer.tr("layer-kind-outline"),
        TEXT,
        theme.text_secondary(),
    );
    layer_pane(painter, pane, frame, theme, localizer);
    let bar = strip(painter, rect, theme);
    hint(painter, bar, frame, theme, localizer);
}

/// One layer row: fill, visibility dot, grip and name.
#[allow(clippy::too_many_arguments)]
fn layer_row(
    painter: &egui::Painter,
    row_rect: egui::Rect,
    label: &'static str,
    colour: egui::Color32,
    visible: bool,
    active: bool,
    lifted: bool,
    theme: Theme,
    localizer: &Localizer,
) {
    painter.rect_filled(
        row_rect,
        4.0,
        if active {
            theme.accent_soft()
        } else if lifted {
            theme.press()
        } else {
            theme.row_alt()
        },
    );
    if active || lifted {
        painter.rect_stroke(
            row_rect,
            egui::CornerRadius::same(4),
            egui::Stroke::new(1.0, theme.accent_line()),
            egui::StrokeKind::Inside,
        );
    }
    let dot = egui::pos2(row_rect.left() + 12.0, row_rect.center().y);
    if visible {
        painter.circle_filled(dot, 3.2, colour);
    } else {
        painter.circle_stroke(dot, 3.0, egui::Stroke::new(1.0, colour));
        painter.line_segment(
            [dot - egui::vec2(3.5, 3.5), dot + egui::vec2(3.5, 3.5)],
            egui::Stroke::new(1.0, colour),
        );
    }
    for column in 0..2 {
        for line in 0..3 {
            painter.circle_filled(
                egui::pos2(
                    row_rect.left() + 24.0 + column as f32 * 4.0,
                    row_rect.center().y - 4.0 + line as f32 * 4.0,
                ),
                0.9,
                theme.text_tertiary(),
            );
        }
    }
    text(
        painter,
        egui::pos2(row_rect.left() + 38.0, row_rect.center().y - TEXT * 0.5),
        localizer.tr(label),
        TEXT,
        if visible {
            theme.text()
        } else {
            theme.text_tertiary()
        },
    );
}

/// The right-hand pane: the board the list paints, then the stack in list order.
fn layer_pane(
    painter: &egui::Painter,
    pane: egui::Rect,
    frame: &ClipFrame,
    theme: Theme,
    localizer: &Localizer,
) {
    let board_h = pane.height() * 0.56;
    let board_rect = egui::Rect::from_min_size(pane.left_top(), egui::vec2(pane.width(), board_h));
    board(painter, board_rect, theme);
    let turn = |x: f32, y: f32| {
        egui::pos2(
            board_rect.left() + board_rect.width() * x,
            board_rect.top() + board_rect.height() * y,
        )
    };
    let drill_active = frame.flags & 0x08 != 0;
    let drill_slot = frame.values[0];
    let settled = drill_slot < 0.5;
    if settled {
        copper(painter, turn(0.10, 0.78), turn(0.36, 0.78), 2.2, theme);
        copper(painter, turn(0.36, 0.78), turn(0.36, 0.46), 2.2, theme);
        copper(painter, turn(0.36, 0.46), turn(0.72, 0.46), 2.2, theme);
    }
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
        let hole = turn(x, 0.62);
        painter.circle_filled(hole, 2.2, theme.background());
        painter.circle_stroke(
            hole,
            if drill_active { 4.5 } else { 2.2 },
            egui::Stroke::new(if drill_active { 1.2 } else { 1.0 }, theme.ok()),
        );
    }
    if !settled {
        copper(painter, turn(0.10, 0.78), turn(0.36, 0.78), 2.2, theme);
        copper(painter, turn(0.36, 0.78), turn(0.36, 0.46), 2.2, theme);
        copper(painter, turn(0.36, 0.46), turn(0.72, 0.46), 2.2, theme);
    }
    let colours = [theme.danger(), theme.text_secondary(), theme.ok()];
    let order = if settled {
        [1usize, 2, 0]
    } else {
        [0usize, 1, 2]
    };
    let start = board_rect.bottom() + 4.0;
    let bar_h = ((pane.bottom() - start - 8.0) / 3.0).max(14.0);
    for (index, row) in order.iter().enumerate() {
        let y = start + index as f32 * bar_h;
        let row_rect = egui::Rect::from_min_size(
            egui::pos2(pane.left(), y),
            egui::vec2(pane.width(), bar_h - 2.0),
        );
        painter.rect_filled(row_rect, 2.0, theme.row_alt());
        painter.circle_filled(
            egui::pos2(row_rect.left() + 6.0, row_rect.center().y),
            2.2,
            colours[*row],
        );
        text(
            painter,
            egui::pos2(row_rect.left() + 13.0, row_rect.center().y - TEXT * 0.5),
            localizer.tr(frame.labels[*row]),
            TEXT,
            if frame.flags & (1 << row) != 0 {
                theme.text_secondary()
            } else {
                theme.text_tertiary()
            },
        );
    }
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
        rect.left_top() + egui::vec2(2.0, 2.0),
        egui::pos2(rect.right() - 2.0, rect.bottom() - STRIP - 2.0),
    );
    board(painter, board_rect, theme);
    let pads = [
        egui::pos2(0.20, 0.40),
        egui::pos2(0.58, 0.34),
        egui::pos2(0.72, 0.62),
        egui::pos2(0.88, 0.46),
    ];
    let turn = |p: egui::Pos2| at(rect, p.x, p.y);
    copper(
        painter,
        turn(pads[0]),
        turn(egui::pos2(0.40, 0.40)),
        2.0,
        theme,
    );
    copper(
        painter,
        turn(egui::pos2(0.40, 0.40)),
        turn(egui::pos2(0.40, 0.62)),
        2.0,
        theme,
    );
    copper(
        painter,
        turn(egui::pos2(0.40, 0.62)),
        turn(pads[2]),
        2.0,
        theme,
    );
    copper(
        painter,
        turn(pads[1]),
        turn(egui::pos2(0.86, 0.34)),
        1.4,
        theme,
    );
    for (index, pad_pos) in pads.iter().enumerate() {
        let centre = turn(*pad_pos);
        pad(painter, centre, 3.0, theme);
        if (index as u32) < frame.count {
            ring(painter, centre, 7.0, theme);
        }
    }
    if frame.flags & 0x02 != 0 {
        let start = egui::pos2(0.46, 0.18);
        let end = egui::pos2(0.46 + 0.34 * frame.values[0], 0.18 + 0.50 * frame.values[0]);
        let band = egui::Rect::from_two_pos(at(rect, start.x, start.y), at(rect, end.x, end.y));
        painter.rect_filled(band, 1.0, theme.accent_soft());
        dashed_rect(painter, band, theme.accent());
    }
    let bar = strip(painter, rect, theme);
    text(
        painter,
        bar.left_top() + egui::vec2(8.0, (STRIP - TEXT) * 0.5),
        format!(
            "{}: {}",
            localizer.tr(frame.status.unwrap_or("panel-selected")),
            frame.count
        ),
        TEXT,
        theme.text_secondary(),
    );
    if frame.flags & 0x04 != 0 {
        note(
            painter,
            bar,
            localizer.tr("help-clip-select-shift"),
            theme,
            false,
        );
    } else if frame.count > 0 {
        note(painter, bar, localizer.tr("help-clip-rmb"), theme, false);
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
        rect.left_top() + egui::vec2(2.0, 2.0),
        egui::pos2(
            rect.left() + rect.width() * 0.54,
            rect.bottom() - STRIP - 2.0,
        ),
    );
    board(painter, board_rect, theme);
    let start = at(rect, 0.18, 0.72);
    let end = at(rect, 0.48, 0.30);
    let live = at(rect, frame.cursor.x, frame.cursor.y);
    if frame.flags & 0x01 != 0 {
        if frame.flags & 0x02 != 0 {
            copper(painter, start, end, 1.8, theme);
        } else {
            dashed(painter, start, live, theme.accent());
        }
        ring(painter, start, 6.0, theme);
    }
    pad(painter, start, 3.4, theme);
    pad(painter, end, 3.4, theme);
    if frame.flags & 0x02 != 0 {
        ring(painter, end, 6.0, theme);
    }
    let card_rect = egui::Rect::from_min_max(
        egui::pos2(rect.left() + rect.width() * 0.58, rect.top() + 2.0),
        egui::pos2(rect.right() - 2.0, rect.bottom() - STRIP - 2.0),
    );
    if frame.flags & 0x02 != 0 {
        card(painter, card_rect, theme);
        let content = inside(card_rect);
        text(
            painter,
            content.left_top(),
            localizer.tr("measure-title").to_uppercase(),
            TEXT,
            theme.text_tertiary(),
        );
        for (index, key) in ["measure-distance", "measure-dx", "measure-dy"]
            .iter()
            .enumerate()
        {
            let y = content.top() + 16.0 + index as f32 * 24.0;
            text(
                painter,
                egui::pos2(content.left(), y),
                localizer.tr(key),
                TEXT,
                theme.text_secondary(),
            );
            let value = if index == 0 {
                format!("{:.2} mm", frame.values[0])
            } else {
                format!("{:.2}", frame.values[index])
            };
            mono(
                painter,
                egui::pos2(content.left(), y + 11.0),
                value,
                VALUE,
                if index == 0 {
                    theme.accent_strong()
                } else {
                    theme.text()
                },
            );
        }
    }
    let bar = strip(painter, rect, theme);
    hint(painter, bar, frame, theme, localizer);
    if frame.flags & 0x02 != 0 {
        note(
            painter,
            bar,
            format!("{:.2} mm", frame.values[0]),
            theme,
            true,
        );
    }
}
