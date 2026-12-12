//! The Labels cell width: the mode's widest caption plus its pad, capped by the
//! room the row has.
//!
//! A fixed cell could not be right for both a language and a mode: 64 points
//! left a pale strip around `Undo` and still cut `Oversize / Undersize`. The
//! row is measured before it is drawn, one width for every cell, and a row that
//! cannot hold that width wraps its captions instead of asking for a scrollbar.

use eframe::egui;

use crate::layout;
use crate::ribbon::{RibbonAction, RibbonEntry};
use crate::*;

/// Breathing room between the first or last icon and the panel frame.
pub(crate) const DFM_EDGE_PAD: f32 = 6.0;
/// The panel frame's inner margin, mirrored here to size the panel.
pub(crate) const FRAME_PAD: f32 = 8.0;

/// The floor a `Left` or `Centred` cell never goes below, in points.
///
/// Two lines of the 10-point face and the icon fit in 44; a narrower cell
/// saved nothing and only cut words.
const WORD_CELL_FLOOR: f32 = 44.0;

/// The left edge and width of a ribbon band that hugs `content`.
///
/// `content` is the row the current mode measured, `pad` the frame's padding on
/// both sides together and `margin` the window's own edge. The band is never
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
        // Full is the whole run between the margins; the row starts at the
        // left edge instead of floating in the middle.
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

/// The width of the widest caption the mode draws, in points.
///
/// Measured with the same face and size the cell paints, so the cell chosen for
/// the whole row holds every caption of the mode. A density with no visible
/// label answers zero without laying out a single string.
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

/// The width of the widest whole word the mode draws, in points.
///
/// A caption is wrapped at its spaces, so a cell as wide as its widest word
/// never breaks inside one: `Oversize /` / `Undersize…` rather than `Oversi` /
/// `ze /…`. Measured with the same face and size the cell paints.
fn widest_word(
    ctx: &egui::Context,
    entries: &[RibbonEntry],
    localizer: &Localizer,
    font: egui::FontId,
) -> f32 {
    let mut widest = 0.0_f32;
    for action in entries.iter().filter_map(|entry| entry.action()) {
        let label = localizer.tr(action.label_key());
        for word in label.split_whitespace() {
            let width = ctx
                .fonts_mut(|fonts| {
                    fonts
                        .layout_no_wrap(word.to_owned(), font.clone(), egui::Color32::WHITE)
                        .size()
                        .x
                })
                .ceil();
            widest = widest.max(width);
        }
    }
    widest
}

/// The width one cell takes in the mode and density being drawn.
///
/// `Full` asks for the widest caption plus [`layout::RIBBON_LABEL_PAD`] on each
/// side. `Left` and `Centred` ask for the widest whole *word* instead, so their
/// cells wrap at spaces and never inside one, and never go below 44 points.
/// When `room` cannot hold that many cells, the width shrinks to what fits and
/// the captions wrap into their two rows; below the floor the row is left wider
/// than the window and the scroll area takes over. `Icons` and `Compact` keep
/// their fixed hit boxes.
pub(crate) fn ribbon_cell_width(
    ctx: &egui::Context,
    entries: &[RibbonEntry],
    localizer: &Localizer,
    base: layout::RibbonMetrics,
    room: f32,
    inset: f32,
    placement: ToolbarWidth,
) -> f32 {
    let Some(label_size) = base.label else {
        return base.cell.x;
    };
    let font = egui::FontId::proportional(label_size);
    // `Full` keeps the measured caption; the two hugging placements take the
    // widest word, which is what lets them wrap without cutting one.
    let (widest, floor) = match placement {
        ToolbarWidth::Left | ToolbarWidth::Centered => {
            (widest_word(ctx, entries, localizer, font), WORD_CELL_FLOOR)
        }
        _ => (widest_label(ctx, entries, localizer, font), base.cell.x),
    };
    let natural = (widest + 2.0 * layout::RIBBON_LABEL_PAD).max(floor);
    let actions = entries
        .iter()
        .filter(|entry| entry.action().is_some())
        .count()
        .max(1);
    // Everything that is not a cell: separators, the item spacing around them
    // and the mode's own edge padding. Measured with zero-width cells so no
    // caption can leak in. Whole points, so the row cannot overshoot `room` by
    // a fraction and take the scroll fallback.
    let fixed = measured_row(ctx, "ribbon-fixed", room.max(1.0), |ui| {
        ribbon_row(ui, entries, |ui, _| {
            ui.allocate_exact_size(egui::vec2(0.0, base.cell.y), egui::Sense::hover());
        });
    });
    let fit = ((room - inset - fixed) / actions as f32).floor().max(0.0);
    natural.min(fit).max(floor)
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ribbon::RibbonEntry;

    /// A stand-in action of the same size as a real ribbon button.
    fn stub(ui: &mut egui::Ui, _action: RibbonAction) {
        ui.add(
            egui::Button::new("x")
                .frame(false)
                .min_size(egui::vec2(30.0, 28.0)),
        );
    }

    fn row_width(ctx: &egui::Context, id: &str, entries: &[RibbonEntry]) -> f32 {
        measured_row(ctx, id, 1424.0, |ui| ribbon_row(ui, entries, stub))
    }

    /// The edge padding a mode's row adds on both sides together.
    fn inset_of(mode: Mode) -> f32 {
        if mode == Mode::Dfm {
            2.0 * DFM_EDGE_PAD
        } else {
            0.0
        }
    }

    /// The cell width the toolbar would fix for this mode and window.
    fn cell_of(
        ctx: &egui::Context,
        layout: &Layout,
        mode: Mode,
        density: Density,
        band_room: f32,
        placement: ToolbarWidth,
    ) -> f32 {
        let localizer = Localizer::new("en").expect("the test locale loads");
        let entries = ribbon::actions_for(layout, mode);
        ribbon_cell_width(
            ctx,
            &entries,
            &localizer,
            layout::ribbon_metrics(density, layout.toolbar_h, layout.icon_scale),
            band_room,
            inset_of(mode),
            placement,
        )
    }

    /// Runs `body` inside one real frame.
    ///
    /// The bare test context carries no font data, so a caption measured there
    /// is zero points wide; a frame installs the face the cell paints with.
    fn with_fonts(body: impl FnOnce(&egui::Context)) {
        let ctx = egui::Context::default();
        let mut body = Some(body);
        let output = ctx.run_ui(egui::RawInput::default(), |_ui| {
            if let Some(body) = body.take() {
                body(&ctx);
            }
        });
        output.drop_without_applying_deltas();
    }

    #[test]
    fn the_band_hugs_its_row_and_stays_centred() {
        // 1424 is the reported window; 860 is a narrow one that still holds a
        // short row without folding.
        for width in [1424.0, 860.0] {
            let screen = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(width, 900.0));
            let centre = screen.center().x;
            for content in [188.0, 284.0, 420.0] {
                let (x, band) = band_span(
                    screen,
                    content,
                    16.0,
                    layout::CHROME_MARGIN,
                    ToolbarWidth::Centered,
                );
                assert!(
                    (band - (content + 16.0)).abs() <= 0.5,
                    "a {content}-point row drew a {band}-point band at {width}"
                );
                assert!(
                    ((x + band * 0.5) - centre).abs() <= 1.0,
                    "the {width}-point band's centre missed the toolbar's"
                );
            }
            let (x, band) = band_span(
                screen,
                width + 400.0,
                16.0,
                layout::CHROME_MARGIN,
                ToolbarWidth::Centered,
            );
            assert!((band - (width - 2.0 * layout::CHROME_MARGIN)).abs() <= 0.5);
            assert!(((x + band * 0.5) - centre).abs() <= 1.0);
            assert_eq!(
                band_span(
                    screen,
                    0.0,
                    16.0,
                    layout::CHROME_MARGIN,
                    ToolbarWidth::Centered,
                )
                .1,
                0.0,
                "an empty mode draws no band"
            );
        }
    }

    #[test]
    fn a_hugging_band_is_as_wide_as_its_row_with_no_cap() {
        let screen = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(1920.0, 1080.0));
        // A row wider than the old 980-point cap keeps its own width: that cap
        // was what squeezed the Left cells to 38 points.
        let content = 1200.0;
        for placement in [
            ToolbarWidth::Left,
            ToolbarWidth::Centered,
            ToolbarWidth::Strip,
        ] {
            let (x, band) = band_span(
                screen,
                content,
                2.0 * FRAME_PAD,
                layout::CHROME_MARGIN,
                placement,
            );
            assert!(
                (band - (content + 2.0 * FRAME_PAD)).abs() <= 0.5,
                "{placement:?} capped its band"
            );
            if placement == ToolbarWidth::Left {
                assert!(
                    (x - layout::CHROME_MARGIN).abs() <= 0.5,
                    "Left left its margin"
                );
            } else {
                assert!(
                    ((x + band * 0.5) - screen.center().x).abs() <= 1.0,
                    "{placement:?} is not in the middle"
                );
            }
        }
    }

    #[test]
    fn a_centred_row_is_the_left_row_moved_to_the_middle() {
        with_fonts(|ctx| {
            let layout = Layout::default();
            let screen =
                egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(1920.0, 1080.0));
            let margin = layout::CHROME_MARGIN;
            let available = 1920.0 - 2.0 * margin;
            let room = available - 2.0 * FRAME_PAD;
            for mode in Mode::ALL {
                for density in [Density::Labels, Density::Icons, Density::Compact] {
                    let left = cell_of(ctx, &layout, mode, density, room, ToolbarWidth::Left);
                    let centred =
                        cell_of(ctx, &layout, mode, density, room, ToolbarWidth::Centered);
                    assert_eq!(
                        left, centred,
                        "{mode:?} at {density:?}: Centred {centred} is not the Left {left} cell"
                    );
                    assert!(
                        cell_of(ctx, &layout, mode, density, room, ToolbarWidth::Full) >= centred,
                        "{mode:?} at {density:?}: Full is narrower than Centred"
                    );
                }
            }
            // CAM in Labels is the crowded case: Full keeps the measured cell,
            // Left and Centred share the widest-word cell.
            let left = cell_of(
                ctx,
                &layout,
                Mode::Cam,
                Density::Labels,
                room,
                ToolbarWidth::Left,
            );
            let centred = cell_of(
                ctx,
                &layout,
                Mode::Cam,
                Density::Labels,
                room,
                ToolbarWidth::Centered,
            );
            let full = cell_of(
                ctx,
                &layout,
                Mode::Cam,
                Density::Labels,
                room,
                ToolbarWidth::Full,
            );
            assert!(
                full > centred,
                "Full lost its measured cell: {full} vs {centred}"
            );
            assert!(centred >= 44.0, "the word cell fell below its floor");
            assert_eq!(left, centred);

            // The two placements share the row, so they share the band width;
            // only the left edge moves to the middle.
            let entries = ribbon::actions_for(&layout, Mode::Cam);
            let metrics =
                layout::ribbon_metrics(Density::Labels, layout.toolbar_h, layout.icon_scale)
                    .with_cell_width(centred);
            let content = measured_row(ctx, "centred-left-band", 1920.0, |ui| {
                ribbon_row(ui, &entries, |ui, _| {
                    ui.add(egui::Button::new("x").frame(false).min_size(metrics.cell));
                })
            });
            let pad = 2.0 * FRAME_PAD;
            let (left_x, left_w) = band_span(screen, content, pad, margin, ToolbarWidth::Left);
            let (centred_x, centred_w) =
                band_span(screen, content, pad, margin, ToolbarWidth::Centered);
            assert!(
                (left_w - centred_w).abs() <= 0.5,
                "the bands differ in width"
            );
            assert!((left_x - margin).abs() <= 0.5, "Left left its margin");
            assert!(
                ((centred_x + centred_w * 0.5) - screen.center().x).abs() <= 1.0,
                "Centred is not in the middle"
            );
            assert!(
                content + pad <= left_w + 0.5,
                "the shared row scrolls: {} in {left_w}",
                content + pad
            );
        });
    }

    #[test]
    fn a_centred_band_is_the_row_it_draws_at_1920() {
        with_fonts(|ctx| {
            let layout = Layout::default();
            let screen =
                egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(1920.0, 1080.0));
            let available = 1920.0 - 2.0 * layout::CHROME_MARGIN;
            let band_room = available - 2.0 * FRAME_PAD;
            for mode in Mode::ALL {
                let entries = ribbon::actions_for(&layout, mode);
                let inset = inset_of(mode);
                for density in [Density::Labels, Density::Icons, Density::Compact] {
                    let cell = cell_of(
                        ctx,
                        &layout,
                        mode,
                        density,
                        band_room,
                        ToolbarWidth::Centered,
                    );
                    let metrics =
                        layout::ribbon_metrics(density, layout.toolbar_h, layout.icon_scale)
                            .with_cell_width(cell);
                    let content = measured_row(
                        ctx,
                        &format!("centred-{mode:?}-{density:?}"),
                        1920.0,
                        |ui| {
                            ribbon_row(ui, &entries, |ui, _| {
                                ui.add(egui::Button::new("x").frame(false).min_size(metrics.cell));
                            })
                        },
                    );
                    let pad = 2.0 * FRAME_PAD + inset;
                    let (_, band) = band_span(
                        screen,
                        content,
                        pad,
                        layout::CHROME_MARGIN,
                        ToolbarWidth::Centered,
                    );
                    assert!(
                        (band - (content + pad)).abs() <= 0.5,
                        "{mode:?} at {density:?} drew {band}, not its {} content",
                        content + pad
                    );
                    assert!(
                        band <= available + 0.5,
                        "{mode:?} at {density:?} does not fit 1920: {band} > {available}"
                    );
                    assert!(
                        content <= band - 2.0 * FRAME_PAD + 0.5,
                        "{mode:?} at {density:?} would scroll: {content} in {band}"
                    );
                }
            }
        });
    }

    #[test]
    fn a_full_band_keeps_its_row_at_one_pitch() {
        // The spare width belongs to the margins, not to the gaps.
        assert!((full_row_leading(1000.0, 600.0) - 200.0).abs() < 0.01);
        assert_eq!(full_row_leading(600.0, 600.0), 0.0);
        assert_eq!(full_row_leading(400.0, 600.0), 0.0);

        with_fonts(|ctx| {
            let layout = Layout::default();
            let entries = ribbon::actions_for(&layout, Mode::Cam);
            let spacing = ctx.style_of(egui::Theme::Dark).spacing.item_spacing.x;
            let separator = measured_row(ctx, "pitch-separator", 1920.0, |ui| {
                ui.separator();
            });
            let band_room = 1920.0 - 2.0 * layout::CHROME_MARGIN - 2.0 * FRAME_PAD;
            let metrics =
                layout::ribbon_metrics(layout.density, layout.toolbar_h, layout.icon_scale)
                    .with_cell_width(cell_of(
                        ctx,
                        &layout,
                        Mode::Cam,
                        layout.density,
                        band_room,
                        ToolbarWidth::Full,
                    ));
            let band = 1920.0 - 2.0 * layout::CHROME_MARGIN - 2.0 * FRAME_PAD;
            let content = measured_row(ctx, "pitch-content", 1920.0, |ui| {
                ribbon_row(ui, &entries, |ui, _| {
                    ui.add(egui::Button::new("x").frame(false).min_size(metrics.cell));
                })
            });
            let leading = full_row_leading(band, content);
            assert!(leading > 0.0, "the full band left no margin to spend");
            let mut rects = Vec::new();
            let mut ui = egui::Ui::new(
                ctx.clone(),
                egui::Id::new("pitch-row"),
                egui::UiBuilder::new().max_rect(egui::Rect::from_min_size(
                    egui::pos2(0.0, 0.0),
                    egui::vec2(band, metrics.band),
                )),
            );
            ui.horizontal(|ui| {
                ui.add_space(leading);
                ribbon_row(ui, &entries, |ui, _| {
                    let response =
                        ui.add(egui::Button::new("x").frame(false).min_size(metrics.cell));
                    rects.push(response.rect);
                });
            });
            let first = rects.first().map(|rect| rect.left()).unwrap_or(0.0);
            let last = rects.last().map(|rect| rect.right()).unwrap_or(0.0);
            let left_margin = first;
            let right_margin = band - last;
            assert!(
                (left_margin - right_margin).abs() <= 0.5,
                "the full band's row is not centred: {left_margin} vs {right_margin}"
            );
            let bound = 2.0 * spacing + separator + 0.5;
            for pair in rects.windows(2) {
                let gap = pair[1].left() - pair[0].right();
                assert!(gap <= bound, "a {gap}-point gap appeared between commands");
            }
            assert!(
                last <= band + 0.5,
                "the full band's row ran past its own {band}-point span"
            );
        });
    }

    #[test]
    fn the_band_follows_its_placement() {
        let screen = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(1424.0, 900.0));
        let margin = layout::CHROME_MARGIN;
        let available = screen.width() - margin * 2.0;

        let (x, width) = band_span(screen, 188.0, 16.0, margin, ToolbarWidth::Full);
        assert!((width - available).abs() <= 0.5, "Full spans the window");
        assert!((x - margin).abs() <= 0.5, "Full starts at the left margin");

        let (x, width) = band_span(screen, 188.0, 16.0, margin, ToolbarWidth::Left);
        assert!((width - 204.0).abs() <= 0.5, "Left hugs the row");
        assert!((x - margin).abs() <= 0.5, "Left sits at the left margin");

        let (x, width) = band_span(screen, 188.0, 16.0, margin, ToolbarWidth::Centered);
        assert!(
            ((x + width * 0.5) - screen.center().x).abs() <= 1.0,
            "Centered keeps the row in the middle"
        );
    }

    #[test]
    fn a_measured_row_hugs_its_widgets_not_the_window() {
        egui::__run_test_ctx(|ctx| {
            let spacing = ctx.style_of(egui::Theme::Dark).spacing.item_spacing.x;
            let entries = [
                RibbonEntry::Action(RibbonAction::New),
                RibbonEntry::Action(RibbonAction::Save),
                RibbonEntry::Action(RibbonAction::Open),
                RibbonEntry::Action(RibbonAction::Copy),
            ];
            let width = row_width(ctx, "four-actions", &entries);
            let expected = 4.0 * 30.0 + 3.0 * spacing;
            assert!(
                (width - expected).abs() <= 0.5,
                "four 30-point buttons measured {width}, not {expected}"
            );
            assert!(
                width < 1424.0,
                "the row measured the window instead of its buttons"
            );
        });
    }

    #[test]
    fn the_densest_ribbon_fits_a_1920_band_at_every_density() {
        egui::__run_test_ctx(|ctx| {
            let layout = Layout::default();
            let available = 1920.0 - 2.0 * layout::CHROME_MARGIN;
            let band_room = available - 2.0 * FRAME_PAD;
            for mode in Mode::ALL {
                let entries = ribbon::actions_for(&layout, mode);
                let inset = inset_of(mode);
                for density in [Density::Labels, Density::Icons, Density::Compact] {
                    let metrics =
                        layout::ribbon_metrics(density, layout.toolbar_h, layout.icon_scale)
                            .with_cell_width(cell_of(
                                ctx,
                                &layout,
                                mode,
                                density,
                                band_room,
                                ToolbarWidth::Full,
                            ));
                    let width =
                        measured_row(ctx, &format!("dense-{mode:?}-{density:?}"), 1920.0, |ui| {
                            ribbon_row(ui, &entries, |ui, _| {
                                ui.add(egui::Button::new("x").frame(false).min_size(metrics.cell));
                            })
                        });
                    assert!(
                        width + inset + 2.0 * FRAME_PAD <= available + 0.5,
                        "{mode:?} at {density:?} measured {width}, past {available}"
                    );
                }
            }
        });
    }

    #[test]
    fn every_density_and_icon_step_fits_1920_or_takes_the_scroll() {
        with_fonts(|ctx| {
            let layout = Layout::default();
            let available = 1920.0 - 2.0 * layout::CHROME_MARGIN;
            let inner = available - 2.0 * FRAME_PAD;
            for mode in Mode::ALL {
                let entries = ribbon::actions_for(&layout, mode);
                let inset = inset_of(mode);
                for density in [Density::Labels, Density::Icons, Density::Compact] {
                    for step in layout::ICON_SCALES {
                        let mut probe = layout.clone();
                        probe.icon_scale = step;
                        let metrics =
                            layout::ribbon_metrics(density, probe.toolbar_h, step).with_cell_width(
                                cell_of(ctx, &probe, mode, density, inner, ToolbarWidth::Full),
                            );
                        let content = measured_row(
                            ctx,
                            &format!("scaled-{mode:?}-{density:?}-{step}"),
                            1920.0,
                            |ui| {
                                ribbon_row(ui, &entries, |ui, _| {
                                    ui.add(
                                        egui::Button::new("x").frame(false).min_size(metrics.cell),
                                    );
                                })
                            },
                        );
                        let drawn = content + inset + 2.0 * FRAME_PAD;
                        // The row either fits the 1920 band or is wider than the
                        // band's inner width, which is the branch `toolbar_body`
                        // draws in a scroll area. Neither path clips a cell.
                        assert!(
                            drawn <= available + 0.5 || content + inset > inner + 0.5,
                            "{mode:?} at {density:?} x{step} needs {drawn} of \
                             {available} and is not wider than the scroll room"
                        );
                        assert!(
                            metrics.band >= metrics.cell.y,
                            "{mode:?} at {density:?} x{step} draws a {} cell into a {} band",
                            metrics.cell.y,
                            metrics.band
                        );
                        assert!(content > 0.0, "{mode:?} at {density:?} x{step} is empty");
                    }
                }
            }
        });
    }

    #[test]
    fn the_labels_cell_is_the_widest_caption_plus_its_pad() {
        with_fonts(|ctx| {
            let localizer = Localizer::new("en").expect("the test locale loads");
            let layout = Layout::default();
            for mode in Mode::ALL {
                let entries = ribbon::actions_for(&layout, mode);
                let widest = entries
                    .iter()
                    .filter_map(|entry| entry.action())
                    .map(|action| {
                        let label = localizer.tr(action.label_key());
                        ctx.fonts_mut(|fonts| {
                            fonts
                                .layout_no_wrap(
                                    label,
                                    egui::FontId::proportional(10.0),
                                    egui::Color32::WHITE,
                                )
                                .size()
                                .x
                        })
                        .ceil()
                    })
                    .fold(0.0_f32, f32::max);
                assert!(widest > 0.0, "{mode:?} measured no caption at all");
                let room = 4_000.0;
                let cell = cell_of(
                    ctx,
                    &layout,
                    mode,
                    Density::Labels,
                    room,
                    ToolbarWidth::Full,
                );
                assert_eq!(
                    cell,
                    widest + 2.0 * layout::RIBBON_LABEL_PAD,
                    "{mode:?} did not take its widest caption plus the pad"
                );
                assert_eq!(
                    cell_of(ctx, &layout, mode, Density::Icons, room, ToolbarWidth::Full),
                    30.0,
                    "{mode:?} moved the Icons cell"
                );
                assert_eq!(
                    cell_of(
                        ctx,
                        &layout,
                        mode,
                        Density::Compact,
                        room,
                        ToolbarWidth::Full
                    ),
                    24.0,
                    "{mode:?} moved the Compact cell"
                );
            }
        });
    }

    #[test]
    fn a_left_cell_is_the_widest_word_plus_its_pad() {
        with_fonts(|ctx| {
            let localizer = Localizer::new("en").expect("the test locale loads");
            let layout = Layout::default();
            for mode in Mode::ALL {
                let entries = ribbon::actions_for(&layout, mode);
                let widest = entries
                    .iter()
                    .filter_map(|entry| entry.action())
                    .flat_map(|action| {
                        let label = localizer.tr(action.label_key());
                        label
                            .split_whitespace()
                            .map(|word| word.to_owned())
                            .collect::<Vec<_>>()
                    })
                    .map(|word| {
                        ctx.fonts_mut(|fonts| {
                            fonts
                                .layout_no_wrap(
                                    word,
                                    egui::FontId::proportional(10.0),
                                    egui::Color32::WHITE,
                                )
                                .size()
                                .x
                        })
                        .ceil()
                    })
                    .fold(0.0_f32, f32::max);
                let expected = (widest + 2.0 * layout::RIBBON_LABEL_PAD).max(44.0);
                let cell = cell_of(
                    ctx,
                    &layout,
                    mode,
                    Density::Labels,
                    4_000.0,
                    ToolbarWidth::Left,
                );
                assert_eq!(cell, expected, "{mode:?} did not take its widest word");
                assert!(cell >= 44.0, "{mode:?} fell below the 44-point floor");
                assert_eq!(
                    cell_of(
                        ctx,
                        &layout,
                        mode,
                        Density::Labels,
                        4_000.0,
                        ToolbarWidth::Centered
                    ),
                    cell,
                    "{mode:?}: Centred and Left disagree"
                );
            }
        });
    }

    #[test]
    fn no_caption_breaks_inside_a_word_at_the_left_width() {
        with_fonts(|ctx| {
            let localizer = Localizer::new("en").expect("the test locale loads");
            let layout = Layout::default();
            let available = 1920.0 - 2.0 * layout::CHROME_MARGIN;
            let room = available - 2.0 * FRAME_PAD;
            for mode in Mode::ALL {
                let cell = cell_of(
                    ctx,
                    &layout,
                    mode,
                    Density::Labels,
                    room,
                    ToolbarWidth::Centered,
                );
                let entries = ribbon::actions_for(&layout, mode);
                for action in entries.iter().filter_map(|entry| entry.action()) {
                    let label = localizer.tr(action.label_key());
                    let job = crate::chrome::ribbon_cell::label_job(
                        &label,
                        10.0,
                        egui::Color32::WHITE,
                        cell - 2.0 * layout::RIBBON_LABEL_PAD,
                    );
                    let galley = ctx.fonts_mut(|fonts| fonts.layout_job(job));
                    let rows: Vec<String> = galley
                        .rows
                        .iter()
                        .map(|row| {
                            row.row
                                .glyphs
                                .iter()
                                .map(|glyph| glyph.chr)
                                .collect::<String>()
                                .trim()
                                .to_owned()
                        })
                        .collect();
                    assert!(
                        rows.len() <= 2,
                        "{mode:?}: {label:?} took {} rows",
                        rows.len()
                    );
                    // Every row must consume whole words of the caption and end
                    // where a space is: a row boundary inside a word is the
                    // `Oversi` / `ze /…` defect.
                    let mut rest = label.as_str();
                    for (index, row) in rows.iter().enumerate() {
                        let last = index + 1 == rows.len();
                        let body = if last && galley.elided {
                            row.trim_end_matches('…').trim()
                        } else {
                            row.as_str()
                        };
                        assert!(
                            rest.starts_with(body),
                            "{mode:?}: {label:?} row {body:?} is not the next words"
                        );
                        let after = &rest[body.len()..];
                        assert!(
                            after.is_empty() || after.starts_with(' '),
                            "{mode:?}: {label:?} broke inside {body:?}: {rows:?}"
                        );
                        rest = after.trim_start();
                    }
                    assert!(
                        galley.elided || rest.is_empty(),
                        "{mode:?}: {label:?} lost a word: {rows:?}"
                    );
                }
            }
        });
    }

    #[test]
    fn a_crowded_labels_row_narrows_its_cells_instead_of_scrolling() {
        with_fonts(|ctx| {
            let layout = Layout::default();
            let available = 1920.0 - 2.0 * layout::CHROME_MARGIN;
            for placement in [
                ToolbarWidth::Full,
                ToolbarWidth::Centered,
                ToolbarWidth::Left,
            ] {
                let band_room = available - 2.0 * FRAME_PAD;
                for mode in Mode::ALL {
                    let inset = inset_of(mode);
                    let entries = ribbon::actions_for(&layout, mode);
                    let cell = cell_of(ctx, &layout, mode, Density::Labels, band_room, placement);
                    assert!(
                        cell >= 24.0,
                        "{mode:?} at {placement:?} shrank below its icon"
                    );
                    let metrics = layout::ribbon_metrics(
                        Density::Labels,
                        layout.toolbar_h,
                        layout.icon_scale,
                    )
                    .with_cell_width(cell);
                    let content = measured_row(
                        ctx,
                        &format!("crowded-{mode:?}-{placement:?}"),
                        1920.0,
                        |ui| {
                            ribbon_row(ui, &entries, |ui, _| {
                                ui.add(egui::Button::new("x").frame(false).min_size(metrics.cell));
                            })
                        },
                    );
                    assert!(
                        content + inset <= band_room + 0.5,
                        "{mode:?} at {placement:?} still scrolls: {content} plus {inset} in {band_room}"
                    );
                }
            }
        });
    }

    #[test]
    fn the_band_is_as_wide_as_the_stored_lists_own_items() {
        egui::__run_test_ctx(|ctx| {
            let spacing = ctx.style_of(egui::Theme::Dark).spacing.item_spacing.x;
            let empty: Vec<RibbonEntry> = Vec::new();
            assert_eq!(
                measured_row(ctx, "empty-row", 1424.0, |ui| ribbon_row(ui, &empty, stub)),
                0.0,
                "an empty mode measured a row"
            );
            let separator = measured_row(ctx, "one-separator", 1424.0, |ui| {
                ui.separator();
            });
            assert!(separator > 0.0, "a divider takes space");

            let layout = Layout::default();
            for mode in Mode::ALL {
                let entries = ribbon::actions_for(&layout, mode);
                let actions = entries
                    .iter()
                    .filter(|entry| entry.action().is_some())
                    .count();
                let separators = entries.len() - actions;
                let width = row_width(ctx, &format!("row-{mode:?}"), &entries);
                let gaps = entries.len().saturating_sub(1) as f32 * spacing;
                let expected = actions as f32 * 30.0 + separators as f32 * separator + gaps;
                assert!(
                    (width - expected).abs() <= 0.5,
                    "{mode:?}'s stored list measured {width}, not {expected}"
                );
            }
        });
    }
}
