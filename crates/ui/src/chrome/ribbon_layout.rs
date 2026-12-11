//! Ribbon row geometry: the band span, the full-band lead and the cell width.
//!
//! The row is measured before it is drawn: one cell width per density and mode,
//! a band that hugs the content unless the window is narrower, and a full band
//! that spends its spare width on the two margins instead of on the gaps.

use eframe::egui;

use crate::layout;
use crate::ribbon::{RibbonAction, RibbonEntry};
use crate::*;

/// Breathing room between the first or last icon and the panel frame.
pub(crate) const DFM_EDGE_PAD: f32 = 6.0;
/// The panel frame's inner margin, mirrored here to size the panel.
pub(crate) const FRAME_PAD: f32 = 8.0;

/// The left edge and width of a ribbon band that hugs `content`.
///
/// `content` is the row the current mode measured, `pad` the frame's padding on
/// both sides together, and `margin` the window's own edge. The band is never
/// wider than the window; a row that does not fit is clamped here and scrolled
/// by the caller instead of growing past the screen. No content means no band:
/// the width is zero and the caller draws no frame.
pub(crate) fn band_span(
    screen: egui::Rect,
    content: f32,
    pad: f32,
    margin: f32,
    placement: ToolbarWidth,
) -> (f32, f32) {
    if content <= 0.0 {
        return (screen.min.x + margin, 0.0);
    }
    let available = (screen.width() - margin * 2.0).max(1.0);
    let width = match placement {
        // Full is the whole run between the margins; its row is centred inside
        // that run by `full_row_leading`.
        ToolbarWidth::Full => available,
        _ => (content + pad).clamp(1.0, available),
    };
    let x = match placement {
        ToolbarWidth::Full | ToolbarWidth::Left => screen.min.x + margin,
        ToolbarWidth::Centered | ToolbarWidth::Strip => screen.center().x - width * 0.5,
    };
    (x, width)
}

/// The space a full band puts before its packed row so both margins are equal.
///
/// A full band is not a reason to stretch the gaps between groups: the row
/// keeps the standard item spacing, and the spare width lands here and in the
/// matching tail.
pub(crate) fn full_row_leading(available: f32, content: f32) -> f32 {
    ((available - content) * 0.5).max(0.0)
}

/// The edge padding a mode's row adds on both sides together.
pub(crate) fn mode_inset(mode: Mode) -> f32 {
    if mode == Mode::Dfm {
        2.0 * DFM_EDGE_PAD
    } else {
        0.0
    }
}

/// The width of the widest caption the mode draws, in points.
///
/// Measured with the same face and size the cell paints, so the cell that is
/// chosen for the whole row holds every caption of the mode. A density with no
/// visible label answers zero without laying out a single string.
fn widest_label(
    ctx: &egui::Context,
    entries: &[RibbonEntry],
    localizer: &Localizer,
    font: egui::FontId,
) -> f32 {
    let mut widest = 0.0_f32;
    for action in entries.iter().filter_map(|entry| entry.action()) {
        let label = localizer.tr(action.label_key());
        let width = ctx
            .fonts_mut(|fonts| {
                fonts
                    .layout_no_wrap(label, font.clone(), egui::Color32::WHITE)
                    .size()
                    .x
            })
            .ceil();
        widest = widest.max(width);
    }
    widest
}

/// The width one cell takes in the mode and density being drawn.
///
/// `Labels` asks for the widest caption plus the cell's own padding. When the
/// window cannot hold that many cells, the width shrinks to what fits and the
/// captions wrap into their two rows; below the icon's own width the row is
/// left wider than the window and the scroll area takes over. `Icons` and
/// `Compact` keep their fixed hit boxes.
pub(crate) fn ribbon_cell_width(
    ctx: &egui::Context,
    entries: &[RibbonEntry],
    localizer: &Localizer,
    density: Density,
    toolbar_h: f32,
    available: f32,
    inset: f32,
) -> f32 {
    let base = layout::ribbon_metrics(density, toolbar_h, 0.0);
    let Some(label_size) = base.label else {
        return base.cell.x;
    };
    let widest = widest_label(
        ctx,
        entries,
        localizer,
        egui::FontId::proportional(label_size),
    );
    let natural = layout::ribbon_metrics(density, toolbar_h, widest).cell.x;
    let actions = entries
        .iter()
        .filter(|entry| entry.action().is_some())
        .count()
        .max(1);
    // Everything that is not a cell: separators, the item spacing around them
    // and the frame. Measured with zero-width cells so no caption can leak in.
    let fixed = measured_row(ctx, "ribbon-fixed", available.max(1.0), |ui| {
        ribbon_row(ui, entries, |ui, _| {
            ui.allocate_exact_size(egui::vec2(0.0, base.cell.y), egui::Sense::hover());
        });
    });
    let room = (available - 2.0 * FRAME_PAD - inset - fixed).max(0.0);
    let floor = base.icon + 2.0 * layout::RIBBON_LABEL_PAD;
    natural.min(room / actions as f32).max(floor)
}

/// Draws the stored entries in order, a separator for each one the list holds.
///
/// The ribbon is the list, not a grouping rule: moving a command across a
/// separator in Preferences is what changes the row, and a separator the owner
/// removed leaves no gap behind.
pub(crate) fn ribbon_row(
    ui: &mut egui::Ui,
    entries: &[RibbonEntry],
    mut action: impl FnMut(&mut egui::Ui, RibbonAction),
) {
    for entry in entries {
        match entry {
            RibbonEntry::Separator => {
                ui.separator();
            }
            RibbonEntry::Action(item) => action(ui, *item),
        }
    }
}

/// Measures `draw` in an invisible sizing pass at most `width` wide.
///
/// The child starts empty and grows by what it draws, so the result is the
/// row's own width and not the width it was offered.
pub(crate) fn measured_row(
    ctx: &egui::Context,
    id: &str,
    width: f32,
    draw: impl FnOnce(&mut egui::Ui),
) -> f32 {
    let max_rect =
        egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(width.max(1.0), 64.0));
    let mut ui = egui::Ui::new(
        ctx.clone(),
        egui::Id::new(id),
        egui::UiBuilder::new()
            .max_rect(max_rect)
            .sizing_pass()
            .invisible(),
    );
    let mut row = ui
        .new_child(egui::UiBuilder::new().layout(egui::Layout::left_to_right(egui::Align::Center)));
    draw(&mut row);
    row.min_rect().width()
}
