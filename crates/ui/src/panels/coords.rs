//! The Coords panel: where the pointer is and how the view behaves.
//!
//! One design in every mode: the units sit on the card's own header line, the
//! two coordinates share a row with the grid step that moves them, and zoom and
//! snapping follow. The label column is fixed so the rows line up.
//!
//! The card is content-sized in both directions: [`card_min_width`] is the
//! narrowest it draws its rows in, [`card_min_height`] the height they take at
//! a given width, so a stack dragged narrow squeezes the coordinate slots
//! instead of letting one row paint over the next.

use crate::*;

/// Width of the row label column, in points.
const LABEL_W: f32 = 44.0;

/// Size of the X, Y and Grid step captions beside their values.
pub(crate) const COORD_LABEL_SIZE: f32 = 13.0;

/// Width at which the height estimate treats the readout and step as one row.
const STEP_ROW_MIN: f32 = 400.0;

/// The card frame's inner margin on both sides, in points.
pub(crate) const CARD_PAD: f32 = 16.0;

/// One axis letter and the space it keeps before its field.
const AXIS_LETTER_W: f32 = 15.0;

/// The gap between the X and Y fields.
const AXIS_GAP: f32 = 10.0;

/// Room the captions and gaps take in the one-line readout row, in points.
///
/// Covers both axis letter gaps, the spacing around the X/Y pair, the gap
/// before the step and the step caption's gap to its field.
const ROW_GAPS: f32 = 44.0;

/// Horizontal padding on both sides of one coordinate field.
const FIELD_CHROME_X: f32 = 2.0 * crate::panels::INPUT_FIELD_PAD_X;

/// The fixed width the two coordinate fields take outside their value slots:
/// both axis letters, both sides of both field boxes, and the gap between them.
const READOUT_CHROME: f32 =
    2.0 * (AXIS_LETTER_W + 2.0 * crate::panels::INPUT_FIELD_PAD_X) + AXIS_GAP;

/// The widest a coordinate slot gets before the row's spare width is ignored.
pub(crate) const AXIS_SLOT_MAX: f32 = 96.0;

/// The narrowest a coordinate slot gets; below this the figure is clipped.
pub(crate) const AXIS_SLOT_MIN: f32 = 72.0;

/// Narrowest chip a snap or unit toggle is counted at.
const CHIP_MIN_W: f32 = 36.0;

/// Narrowest slider track the zoom row keeps.
const ZOOM_TRACK_MIN: f32 = 60.0;

/// Room the zoom percentage keeps at the end of its row.
const ZOOM_PERCENT_W: f32 = 38.0;

/// Room the grid-step caption keeps beside its field.
const STEP_LABEL_W: f32 = 64.0;

/// Narrowest grid-step field.
const STEP_FIELD_MIN: f32 = 48.0;

/// The vertical gap the card keeps between its rows.
const ROW_GAP: f32 = 4.0;

/// The header: its title row and the rule under it.
const HEADER_H: f32 = 26.0;

/// The readout row: two fields in their own areas.
const READOUT_H: f32 = 30.0;

/// The grid step on a line of its own.
const STEP_H: f32 = 26.0;

/// A row of chips or a slider.
const CONTROL_H: f32 = 22.0;

/// The width one coordinate slot gets in a card `available` points wide.
///
/// The two figures share what the letters, the gap and both field boxes leave.
/// A card with the room gives each its comfortable slot; a narrower one squeezes
/// them evenly, and the field clips its own figure at the slot edge instead of
/// painting over the other axis.
pub(crate) fn axis_slot(available: f32) -> f32 {
    let free = available - READOUT_CHROME;
    (free * 0.5).clamp(AXIS_SLOT_MIN, AXIS_SLOT_MAX)
}

/// The common field width that fits X, Y and Grid step on one line.
///
/// `label_widths` are the three caption widths in order. `None` means even
/// the minimum slots would not fit and the step has to take its own line.
fn uniform_slot(available: f32, label_widths: [f32; 3]) -> Option<f32> {
    let labels: f32 = label_widths.iter().sum();
    let raw = (available - labels - 3.0 * FIELD_CHROME_X - ROW_GAPS) / 3.0;
    (raw >= AXIS_SLOT_MIN).then(|| raw.floor().clamp(AXIS_SLOT_MIN, AXIS_SLOT_MAX))
}

/// The narrowest width each of the card's rows can take, in points.
///
/// One entry per row: the header with its unit chips, the readout, the snap
/// chips, the zoom slider and the grid step. A caption that outgrows its column
/// is clipped by its own label, so these are the widths the row keeps even at
/// the narrowest stack.
fn row_min_widths() -> [f32; 5] {
    [
        // The title may clip, but the two unit chips keep their boxes.
        2.0 * CHIP_MIN_W + ROW_GAP,
        READOUT_CHROME + 2.0 * AXIS_SLOT_MIN,
        LABEL_W + 2.0 * (CHIP_MIN_W + ROW_GAP),
        LABEL_W + ROW_GAP + ZOOM_TRACK_MIN + ZOOM_PERCENT_W,
        STEP_LABEL_W + ROW_GAP + 2.0 * crate::panels::INPUT_FIELD_PAD_X + STEP_FIELD_MIN,
    ]
}

/// The narrowest card that draws every row without overlap, frame included.
pub(crate) fn card_min_width() -> f32 {
    card_min_width_of(&row_min_widths())
}

/// [`card_min_width`] for a given set of row widths.
fn card_min_width_of(rows: &[f32; 5]) -> f32 {
    CARD_PAD + rows.iter().copied().fold(0.0, f32::max)
}

/// The height the card's rows take at `width`, frame included, in points.
///
/// A card narrower than [`STEP_ROW_MIN`] gives the grid step its own line, so
/// the band that holds the card has one more row to pay for; a band shorter
/// than this clipped the bottom of the card.
pub(crate) fn card_min_height(width: f32) -> f32 {
    if width >= STEP_ROW_MIN {
        CARD_PAD + HEADER_H + READOUT_H + 2.0 * CONTROL_H + 3.0 * ROW_GAP
    } else {
        CARD_PAD + HEADER_H + READOUT_H + STEP_H + 2.0 * CONTROL_H + 4.0 * ROW_GAP
    }
}

/// A typed grid step as the millimetres the snap code works in.
///
/// The field shows the unit the card's header chose; the grid is spaced in
/// millimetres, and it keeps its own floor so a typed zero cannot collapse the
/// grid to nothing.
fn step_in_mm(typed: f64, mils: bool) -> f32 {
    let mm = if mils {
        typed / crate::MIL_PER_MM
    } else {
        typed
    };
    (mm as f32).max(0.000_1)
}

/// The grid step as a field: the label, then the figure in the chosen unit.
///
/// The step is a property of the grid, not of the snap mode. Turning snapping
/// off changes what a click does, not the spacing the grid is drawn at, so the
/// field is always live and editing it re-spaces the grid at once. `None` means
/// nobody touched the figure this frame.
pub(crate) fn grid_step_field(
    ui: &mut egui::Ui,
    theme: Theme,
    label: &str,
    step_mm: f32,
    mils: bool,
    slot: f32,
) -> Option<f32> {
    let mut typed = if mils {
        f64::from(step_mm) * crate::MIL_PER_MM
    } else {
        f64::from(step_mm)
    };
    let mut chosen = None;
    let font = egui::FontId::proportional(COORD_LABEL_SIZE);
    let label_w = ui
        .painter()
        .layout_no_wrap(label.to_owned(), font, theme.text_secondary())
        .size()
        .x;
    ui.allocate_ui_with_layout(
        egui::vec2(label_w, crate::panels::FIELD_HEIGHT),
        egui::Layout::centered_and_justified(egui::Direction::LeftToRight),
        |ui| {
            ui.label(
                egui::RichText::new(label)
                    .size(COORD_LABEL_SIZE)
                    .strong()
                    .color(theme.text_secondary()),
            );
        },
    );
    crate::panels::field_area(ui, theme, |ui| {
        ui.style_mut().drag_value_text_style = egui::TextStyle::Monospace;
        ui.style_mut()
            .text_styles
            .insert(egui::TextStyle::Monospace, egui::FontId::monospace(16.0));
        // The field's range is in the unit shown; the millimetres are what
        // the snap code keeps.
        let response = ui.add_sized(
            [slot, crate::panels::FIELD_VALUE_H],
            egui::DragValue::new(&mut typed)
                .speed(if mils { 0.01 } else { 0.001 })
                .range(0.000_1..=99_999.999_9)
                .max_decimals(if mils { 2 } else { 4 }),
        );
        if response.changed() {
            chosen = Some(step_in_mm(typed, mils));
        }
        response
    });
    chosen
}

/// One row of the card: the quiet label, then the control.
fn coords_row(
    ui: &mut egui::Ui,
    label: String,
    colour: egui::Color32,
    content: impl FnOnce(&mut egui::Ui),
) {
    ui.horizontal(|ui| {
        // A caption that outgrows the column ellipsises instead of wrapping
        // into the next row.
        ui.add_sized(
            [LABEL_W, 18.0],
            egui::Label::new(egui::RichText::new(label).size(10.5).color(colour)).truncate(),
        );
        content(ui);
    });
}

impl Shell {
    pub(crate) fn coords_panel(&mut self, ui: &mut egui::Ui) {
        // The rows decide the floor: below this the fields would overlap, so the
        // card asks for its own width and the coordinate slots take the rest.
        ui.set_min_width(card_min_width() - CARD_PAD);
        self.coords_header(ui);
        // The step belongs to the figures: both are values the pointer is read
        // and moved in, so they share a line. On a card dragged narrow there is
        // no room for two fields, and the step takes the next line rather than
        // running past the edge.
        let step_label = self.localizer.tr("panel-grid-step");
        let theme = self.theme;
        let font = egui::FontId::proportional(COORD_LABEL_SIZE);
        let text_width = |text: &str| {
            ui.painter()
                .layout_no_wrap(text.to_owned(), font.clone(), theme.text_secondary())
                .size()
                .x
        };
        let labels = [text_width("X"), text_width("Y"), text_width(&step_label)];
        let available = ui.available_width();
        if let Some(slot) = uniform_slot(available, labels) {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                self.cursor_status(ui, slot);
                ui.add_space(2.0);
                self.coords_step(ui, slot);
            });
        } else {
            let slot = axis_slot(available);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                self.cursor_status(ui, slot);
            });
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                self.coords_step(ui, slot);
            });
        }
        ui.add_space(2.0);
        self.coords_zoom(ui);
        self.coords_snap(ui);
    }

    /// The card header: its title, and the units the whole card is read in.
    ///
    /// The unit belongs to every figure below, so it sits beside the title
    /// instead of taking a row of its own at the bottom.
    fn coords_header(&mut self, ui: &mut egui::Ui) {
        let theme = self.theme;
        ui.horizontal(|ui| {
            ui.add(
                egui::Label::new(
                    egui::RichText::new(self.localizer.tr("panel-coords").to_uppercase())
                        .size(10.5)
                        .color(theme.text_tertiary()),
                )
                .truncate(),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                self.panel_hide_button(ui, true);
                // Right to left: "mil" goes in first, so the pair reads mm | mil.
                if crate::widgets::toggle_chip(ui, theme, self.units_mil, "mil").clicked() {
                    self.units_mil = true;
                    self.layout.units_mil = true;
                    self.save_layout_now();
                }
                if crate::widgets::toggle_chip(ui, theme, !self.units_mil, "mm").clicked() {
                    self.units_mil = false;
                    self.layout.units_mil = false;
                    self.save_layout_now();
                }
            });
        });
        ui.separator();
    }

    /// The grid step, beside the coordinates it moves.
    ///
    /// The spacing belongs to the grid, so the field is editable with grid
    /// snapping off: the Snap chips below decide what a click does, not how far
    /// apart the grid's lines are drawn.
    fn coords_step(&mut self, ui: &mut egui::Ui, slot: f32) {
        let label = self.localizer.tr("panel-grid-step");
        if let Some(mm) = grid_step_field(
            ui,
            self.theme,
            &label,
            self.layout.snap_step_mm,
            self.units_mil,
            slot,
        ) {
            self.layout.snap_step_mm = mm;
        }
    }

    /// Grid and object snapping.
    fn coords_snap(&mut self, ui: &mut egui::Ui) {
        let theme = self.theme;
        let label = self.localizer.tr("panel-snap");
        let grid = self.localizer.tr("panel-grid");
        let object = self.localizer.tr("panel-snap-object-short");
        let grid_hint = self.localizer.tr("panel-snap-grid");
        let object_hint = self.localizer.tr("panel-snap-object");
        coords_row(ui, label, theme.text_tertiary(), |ui| {
            if crate::widgets::toggle_chip(ui, theme, self.layout.snap_grid, grid)
                .on_hover_text(grid_hint)
                .clicked()
            {
                self.layout.snap_grid = !self.layout.snap_grid;
            }
            if crate::widgets::toggle_chip(ui, theme, self.layout.snap_object, object)
                .on_hover_text(object_hint)
                .clicked()
            {
                self.layout.snap_object = !self.layout.snap_object;
            }
        });
    }

    /// Zoom slider and percentage.
    ///
    /// The slider takes the whole row: the zoom is dragged often, and a short
    /// track makes a small correction a matter of luck.
    fn coords_zoom(&mut self, ui: &mut egui::Ui) {
        let theme = self.theme;
        let label = self.localizer.tr("panel-zoom");
        let percent = if self.frame.fit_scale > 0.0 {
            self.camera.scale / self.frame.fit_scale * 100.0
        } else {
            100.0
        };
        coords_row(ui, label, theme.text_tertiary(), |ui| {
            let reserved = 38.0;
            ui.spacing_mut().slider_width = (ui.available_width() - reserved).max(60.0);
            let mut log = self.camera.scale.max(1e-5).log10();
            // The filled part is the primary control reading, so it takes the
            // accent itself, not the soft selection surface used behind text.
            let previous = ui.visuals().selection.bg_fill;
            ui.visuals_mut().selection.bg_fill = theme.accent();
            let changed = ui
                .add(
                    egui::Slider::new(&mut log, -3.0..=4.0)
                        .show_value(false)
                        .trailing_fill(true),
                )
                .changed();
            ui.visuals_mut().selection.bg_fill = previous;
            if changed {
                self.set_zoom(10.0_f32.powf(log));
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(
                    egui::RichText::new(format!("{percent:.0}%"))
                        .size(10.5)
                        .monospace()
                        .color(theme.text_secondary()),
                );
            });
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui_kittest::kittest::{NodeT, Queryable};

    /// The card's state for the step test: the two snap toggles and the step.
    #[derive(Default)]
    struct StepProbe {
        snap_grid: bool,
        snap_object: bool,
        step_mm: f32,
    }

    #[test]
    fn the_widest_row_sets_the_card_minimum() {
        let rows = row_min_widths();
        let widest = rows.iter().copied().fold(0.0, f32::max);
        assert_eq!(card_min_width(), CARD_PAD + widest);
        assert_eq!(
            widest, rows[1],
            "the readout is the row that decides the card's floor"
        );
        // The narrowest stack the splitter allows still holds every row.
        assert!(
            card_min_width() <= crate::layout::SIDE_MIN,
            "the card asks for {} but a stack cannot be narrower than {}",
            card_min_width(),
            crate::layout::SIDE_MIN
        );
    }

    #[test]
    fn a_narrow_card_squeezes_the_slots_instead_of_widening() {
        assert_eq!(axis_slot(400.0), AXIS_SLOT_MAX);
        assert_eq!(
            axis_slot(card_min_width() - CARD_PAD),
            AXIS_SLOT_MIN,
            "the slots reach their own floor exactly when the card reaches its"
        );
        assert_eq!(axis_slot(120.0), AXIS_SLOT_MIN);
        let middle = axis_slot(240.0);
        assert!(
            middle > AXIS_SLOT_MIN && middle < AXIS_SLOT_MAX,
            "a medium card keeps growing between the bounds: {middle}"
        );
    }

    #[test]
    fn the_three_fields_share_one_row_width_when_it_fits() {
        let labels = [9.0, 9.0, 55.0];
        // At the default pane width all three fit one line with equal slots.
        let default = uniform_slot(414.0, labels).expect("all three fit at the default width");
        assert_eq!(default, 87.0);
        // A wider pane grows them to the same cap as the old X/Y pair.
        assert_eq!(uniform_slot(467.0, labels), Some(AXIS_SLOT_MAX));
        // Too narrow to keep the minimum slot: the step takes its own line.
        assert_eq!(uniform_slot(300.0, labels), None);
        assert!((AXIS_SLOT_MIN..=AXIS_SLOT_MAX).contains(&default));
    }

    #[test]
    fn a_narrow_card_pays_for_the_step_row() {
        let narrow = card_min_height(crate::layout::SIDE_MIN);
        let wide = card_min_height(STEP_ROW_MIN);
        assert_eq!(narrow - wide, STEP_H + ROW_GAP);
        assert!(
            narrow <= 168.0,
            "the default band holds the narrow card: {narrow}"
        );
    }

    #[test]
    fn a_typed_step_is_millimetres_whatever_unit_is_shown() {
        assert!((step_in_mm(1000.0, true) - 25.4).abs() < 1e-6);
        assert!((step_in_mm(2.5, false) - 2.5).abs() < f32::EPSILON);
        assert_eq!(step_in_mm(0.0, false), 0.000_1);
    }

    #[test]
    fn the_grid_step_stays_editable_with_both_snap_toggles_off() {
        for (grid, object) in [(false, false), (true, false), (false, true), (true, true)] {
            let probe = StepProbe {
                snap_grid: grid,
                snap_object: object,
                step_mm: 1.0,
            };
            let mut harness = egui_kittest::Harness::new_ui_state(
                |ui, probe: &mut StepProbe| {
                    crate::Theme::Dark.apply(ui.ctx());
                    // The two chips the step used to hang on, drawn in the
                    // state each case names. Neither click may reach the field.
                    if crate::widgets::toggle_chip(ui, crate::Theme::Dark, probe.snap_grid, "Grid")
                        .clicked()
                    {
                        probe.snap_grid = !probe.snap_grid;
                    }
                    if crate::widgets::toggle_chip(
                        ui,
                        crate::Theme::Dark,
                        probe.snap_object,
                        "Object",
                    )
                    .clicked()
                    {
                        probe.snap_object = !probe.snap_object;
                    }
                    grid_step_field(
                        ui,
                        crate::Theme::Dark,
                        "Grid step",
                        probe.step_mm,
                        false,
                        AXIS_SLOT_MAX,
                    );
                },
                probe,
            );
            harness.run();
            let field = harness.get_by_role(egui::accesskit::Role::SpinButton);
            assert!(
                !field.accesskit_node().is_disabled(),
                "snap grid {grid}, object {object}: the step field was disabled"
            );
        }
    }
}
