//! Rectangle and strip geometry: where the left stack, cards, the HUD and the
//! tool-options strip are placed.

use eframe::egui;

/// Smallest height the layer list keeps in a short window.
pub(crate) const MIN_LAYER_LIST: f32 = 140.0;

/// Where the left column puts its three panels.
#[derive(Copy, Clone, Debug, PartialEq)]
pub(crate) struct LeftStack {
    /// Height available to the layer list, from the top of the stage.
    pub(crate) layers: f32,
    /// Top of the Coords panel.
    pub(crate) coords_y: f32,
    /// Top of the hint line.
    pub(crate) status_y: f32,
}

/// Places the layer list, Coords and the hint in the left column.
///
/// The hint owns the bottom of the stage and Coords sits directly on it: a
/// short layer list must not lift Coords into the middle of the column and
/// leave a strip of bare board between the two. The list keeps its content
/// height above them, capped by what is left.
pub(crate) fn left_stack(
    stage: egui::Rect,
    gap: f32,
    status_height: f32,
    coords_height: f32,
) -> LeftStack {
    let status_y = stage.max.y - status_height;
    // In a stage too short for both, the list keeps its minimum and the two
    // bottom panels overlap rather than vanish.
    let coords_y = (status_y - gap - coords_height).max(stage.min.y + MIN_LAYER_LIST + gap);
    LeftStack {
        layers: (coords_y - gap - stage.min.y).max(0.0),
        coords_y,
        status_y,
    }
}

/// Height the hint band takes once its content is measured.
///
/// The band is the column's bottom: an armed command, a wrapped hint or the
/// fiducial source question can ask for more rows than the base band keeps, and
/// the band grows to them rather than scrolling. The space comes from the
/// panels above it - Coords moves up and the layer list keeps only what is
/// left - but the list never drops under [`MIN_LAYER_LIST`] and the band never
/// drops under `base`. Beyond that cap the band stays and its rows scroll.
pub(crate) fn status_band_height(
    stage_height: f32,
    gap: f32,
    coords_height: f32,
    base: f32,
    measured: f32,
) -> f32 {
    let cap = (stage_height - coords_height - gap * 2.0 - MIN_LAYER_LIST).max(base);
    measured.max(base).min(cap)
}

/// Space a floating card keeps from the edge of the stage, in points.
pub(crate) const CARD_MARGIN: f32 = 24.0;

/// Places a card of `size` at the bottom centre of the stage.
///
/// A card that reports a running job is an overlay, not a dialog: it hangs over
/// the board where no column or window is drawn, so a corner of the window is
/// the one place it cannot go. The bottom is fixed first — the hint line under
/// the left column must keep its rows even when the window is short — and the
/// side is centred, sliding to the left margin when the stage is narrower than
/// the card plus its margins. A card taller than the stage therefore grows
/// upward past the toolbar instead of down over the hint.
pub(crate) fn card_rect(stage: egui::Rect, size: egui::Vec2, margin: f32) -> egui::Rect {
    let inner = egui::Rect::from_min_max(
        egui::pos2(stage.min.x + margin, stage.min.y + margin),
        egui::pos2(
            (stage.max.x - margin).max(stage.min.x + margin),
            (stage.max.y - margin).max(stage.min.y + margin),
        ),
    );
    let x = (inner.center().x - size.x * 0.5)
        .clamp(inner.min.x, (inner.max.x - size.x).max(inner.min.x));
    egui::Rect::from_min_size(egui::pos2(x, inner.max.y - size.y), size)
}

/// One line of monospace text at the HUD's ten-point size.
pub(crate) const HUD_LINE: f32 = 12.0;

/// The camera HUD's box, wide enough for its four monospace lines.
pub(crate) const HUD_SIZE: egui::Vec2 = egui::Vec2::new(330.0, 76.0 + HUD_LINE);

/// Places a HUD of `size` at the top-left corner of the stage.
///
/// The stage already excludes the top bar, the ribbon and the tool-options
/// strip, so its top edge is where the chrome stops and an overlay can start:
/// anchoring to the window instead put the camera HUD under the strip when a
/// tool was armed. The HUD keeps `margin` from the corner and is shrunk to the
/// stage when the stage is smaller than it, so the whole box stays visible
/// instead of hanging off an edge.
pub(crate) fn hud_rect(stage: egui::Rect, size: egui::Vec2, margin: f32) -> egui::Rect {
    let width = size.x.min((stage.width() - margin * 2.0).max(1.0));
    let height = size.y.min((stage.height() - margin * 2.0).max(1.0));
    let x =
        (stage.min.x + margin).clamp(stage.min.x, (stage.max.x - margin - width).max(stage.min.x));
    let y = (stage.min.y + margin).clamp(
        stage.min.y,
        (stage.max.y - margin - height).max(stage.min.y),
    );
    egui::Rect::from_min_size(egui::pos2(x, y), egui::vec2(width, height))
}

/// The left edge and width of a strip `cap` wide, centred on the screen.
///
/// The strip is a fixed-size band, not a box around its row: a row that would
/// be wider than the ribbon must not push the band right, so the width is the
/// cap itself. A screen too narrow for the cap plus a margin on both sides
/// keeps the margin and gives the strip what is left.
pub(crate) fn strip_span(screen: egui::Rect, cap: f32, margin: f32) -> (f32, f32) {
    let width = cap.clamp(1.0, (screen.width() - margin * 2.0).max(1.0));
    (screen.center().x - width * 0.5, width)
}

/// Smallest measurement change that moves the strip, in points.
///
/// A row can measure a fraction of a point differently between frames when its
/// text is laid out again; below this delta the previous width stands so the
/// band cannot flicker. It is not a transition: a larger change applies whole.
pub(crate) const STRIP_HYSTERESIS: f32 = 2.0;

/// The width the strip's area takes next frame.
///
/// `previous` is the tool and the width drawn last frame, `measured` is the
/// row's own width this frame with the frame's padding included, and `floor`
/// is the smallest area the shell allows. The first frame of a tool - no
/// previous pair, or a pair belonging to another tool - starts at `floor`,
/// which the shell builds from the character estimate. Afterwards the
/// measurement rules in both directions as soon as it moves by more than
/// `STRIP_HYSTERESIS`; a smaller difference keeps the previous width. The
/// result stays between one point and the screen less both margins.
pub(crate) fn next_strip_width(
    previous: Option<(crate::tool_strip::StripTool, f32)>,
    tool: crate::tool_strip::StripTool,
    measured: f32,
    floor: f32,
    screen_w: f32,
    margin: f32,
) -> f32 {
    let cap = (screen_w - margin * 2.0).max(1.0);
    let width = match previous {
        Some((prev_tool, prev_w)) if prev_tool == tool && prev_w > 0.0 => {
            let target = measured.max(floor);
            if (target - prev_w).abs() > STRIP_HYSTERESIS {
                target
            } else {
                prev_w
            }
        }
        _ => floor,
    };
    width.clamp(1.0, cap)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layout::CHROME_GAP;

    #[test]
    fn the_hint_band_grows_to_its_rows_and_takes_the_room_from_above() {
        let base = 88.0;
        let (stage_h, coords_h) = (900.0, 168.0);
        // Nothing measured yet: the base band stands.
        assert_eq!(
            status_band_height(stage_h, CHROME_GAP, coords_h, base, 0.0),
            base
        );
        // A wrapped hint or an armed command gets its rows.
        assert_eq!(
            status_band_height(stage_h, CHROME_GAP, coords_h, base, 140.0),
            140.0
        );
        // The list above keeps its minimum: beyond that the band stops growing.
        let cap = stage_h - coords_h - CHROME_GAP * 2.0 - MIN_LAYER_LIST;
        assert_eq!(
            status_band_height(stage_h, CHROME_GAP, coords_h, base, 5_000.0),
            cap
        );
        // In a stage too short for the list, the base band still stands.
        assert_eq!(
            status_band_height(260.0, CHROME_GAP, coords_h, base, 140.0),
            base
        );
    }
}
