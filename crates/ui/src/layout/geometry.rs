//! Rectangle and strip geometry: where the left stack, cards, the HUD and the
//! tool-options strip are placed.

use eframe::egui;

use super::Density;

/// Smallest height the layer list keeps in a short window.
pub(crate) const MIN_LAYER_LIST: f32 = 140.0;

/// The icon, cell and band a ribbon density draws.
///
/// The values are the band's own geometry, not a hint: the drawn cell uses
/// `cell` and `icon`, [`crate::layout::Layout::toolbar_band_h`] uses `band`, and
/// the stage starts under that band. Keeping the three in one place is what
/// stops a density from drawing a cell taller than the band it reserved.
#[derive(Copy, Clone, Debug, PartialEq)]
pub(crate) struct RibbonMetrics {
    /// Side of the square the icon is fitted to.
    pub(crate) icon: f32,
    /// Width and height of one click target.
    pub(crate) cell: egui::Vec2,
    /// Point size of the visible label; `None` keeps the label in the tooltip.
    pub(crate) label: Option<f32>,
    /// Height of the band that holds the row, frame padding included.
    pub(crate) band: f32,
}

/// The three icon steps the interface offers, as a multiplier of the drawn icon
/// and its cell: Small, Normal and Large.
pub(crate) const ICON_SCALES: [f32; 3] = [0.8, 1.0, 1.25];

/// The step a layout and a fresh install start on.
pub(crate) const NORMAL_ICON_SCALE: f32 = ICON_SCALES[1];

/// The frame's padding above and below a ribbon row.
const RIBBON_FRAME_PAD: f32 = 16.0;

/// Space either side of a caption inside its Labels cell.
///
/// The cell is the widest caption of the visible mode plus this pad twice: four
/// points each side. A wider value reads as pale air around short captions, a
/// narrower one lets the letters touch the neighbour's hover box.
pub(crate) const RIBBON_LABEL_PAD: f32 = 4.0;

impl RibbonMetrics {
    /// The same geometry with every cell at the width the row measured.
    ///
    /// Only a density that paints a caption takes a measured width; `Icons` and
    /// `Compact` keep their fixed hit boxes and hand the same metrics back.
    pub(crate) fn with_cell_width(self, width: f32) -> Self {
        if self.label.is_none() {
            return self;
        }
        Self {
            cell: egui::vec2(width.max(1.0), self.cell.y),
            ..self
        }
    }
}

/// The geometry one density gives the ribbon.
///
/// `toolbar_h` is the stored base height: `Icons` draws it as it is, `Labels`
/// adds the two-line label row under the icon (six points over the base band),
/// and `Compact` trims the band to its smaller hit boxes. The band never drops
/// below its own cell plus the frame, so no density can reserve less room than
/// it draws into. `Labels` gives only the floor of its cell width here: the
/// drawn width is the mode's widest caption plus [`RIBBON_LABEL_PAD`] twice,
/// measured by the toolbar and applied with [`RibbonMetrics::with_cell_width`].
pub(crate) fn ribbon_metrics(density: Density, toolbar_h: f32) -> RibbonMetrics {
    let metrics = match density {
        Density::Labels => RibbonMetrics {
            icon: 16.0,
            // The floor the measured width never goes below: the icon and the
            // caption pad. `ribbon_cell_width` widens it to the mode's widest
            // caption, capped by the room the row actually has.
            cell: egui::vec2(16.0 + 2.0 * RIBBON_LABEL_PAD, 40.0),
            label: Some(10.0),
            band: toolbar_h + 6.0,
        },
        Density::Icons => RibbonMetrics {
            icon: 17.0,
            cell: egui::vec2(30.0, 28.0),
            label: None,
            band: toolbar_h,
        },
        Density::Compact => RibbonMetrics {
            icon: 13.0,
            cell: egui::vec2(24.0, 22.0),
            label: None,
            band: (toolbar_h - 10.0).max(1.0),
        },
    };
    RibbonMetrics {
        band: metrics.band.max(metrics.cell.y + RIBBON_FRAME_PAD),
        ..metrics
    }
}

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
    fn the_three_densities_draw_three_bands_and_three_cells() {
        let labels = ribbon_metrics(Density::Labels, 50.0);
        let icons = ribbon_metrics(Density::Icons, 50.0);
        let compact = ribbon_metrics(Density::Compact, 50.0);
        assert_eq!(
            (labels.band, icons.band, compact.band),
            (56.0, 50.0, 40.0),
            "the band does not follow the density"
        );
        assert!(
            icons.cell.x > compact.cell.x,
            "the hit boxes do not shrink with the density"
        );
        assert!(
            labels.cell.y > icons.cell.y && icons.cell.y > compact.cell.y,
            "the row height does not shrink with the density"
        );
        assert_eq!(
            labels.cell.x,
            labels.icon + 2.0 * RIBBON_LABEL_PAD,
            "the Labels cell no longer starts at the icon plus its caption pad"
        );
        assert_eq!(icons.cell, egui::vec2(30.0, 28.0), "Icons moved its cell");
        assert_eq!(icons.icon, 17.0, "Icons moved its icon");
        assert_eq!(RIBBON_LABEL_PAD, 4.0, "the caption pad moved");
        assert!(
            labels.label.is_some(),
            "Labels keeps its label in a tooltip"
        );
        assert!(icons.label.is_none() && compact.label.is_none());
    }

    #[test]
    fn only_the_labels_cell_takes_the_measured_caption_width() {
        let labels = ribbon_metrics(Density::Labels, 50.0).with_cell_width(88.0);
        assert_eq!(labels.cell, egui::vec2(88.0, 40.0));
        assert_eq!(labels.band, 56.0, "the width moved the band");
        assert_eq!(
            ribbon_metrics(Density::Icons, 50.0)
                .with_cell_width(88.0)
                .cell,
            egui::vec2(30.0, 28.0),
            "Icons took a caption width it never draws"
        );
        assert_eq!(
            ribbon_metrics(Density::Compact, 50.0)
                .with_cell_width(88.0)
                .cell,
            egui::vec2(24.0, 22.0),
            "Compact took a caption width it never draws"
        );
    }

    #[test]
    fn no_density_reserves_a_band_shorter_than_its_cell() {
        for base in [40.0, 50.0, 80.0] {
            for density in [Density::Labels, Density::Icons, Density::Compact] {
                let metrics = ribbon_metrics(density, base);
                assert!(
                    metrics.band >= metrics.cell.y + RIBBON_FRAME_PAD,
                    "{density:?} at {base} draws a {} cell into a {} band",
                    metrics.cell.y,
                    metrics.band
                );
            }
        }
    }

    #[test]
    fn the_stage_starts_below_whichever_band_the_density_draws() {
        let screen = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1920.0, 1080.0));
        let mut layout = super::super::Layout::default();
        let mut tops = Vec::new();
        for density in [Density::Labels, Density::Icons, Density::Compact] {
            layout.density = density;
            tops.push(layout.visible_rect(screen).min.y);
        }
        assert!(
            tops[0] > tops[1] && tops[1] > tops[2],
            "the canvas did not move with the band: {tops:?}"
        );
        assert_eq!(tops[0] - tops[1], 6.0, "Labels did not add its label row");
        assert_eq!(tops[1] - tops[2], 10.0, "Compact did not trim its band");
    }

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
