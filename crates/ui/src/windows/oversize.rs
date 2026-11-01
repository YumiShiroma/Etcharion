//! Oversize and undersize, as a modal with two numbers.
//!
//! Growing and shrinking are the same command with a signed millimetre value; the
//! percentage covers the "make it 110 % of what it is" case the reference offers
//! as a third option. Applying the two together lets a dialog keep one neutral
//! while the user edits the other.

use crate::*;

/// The two numbers the window edits.
#[derive(Clone, Copy, Debug)]
pub(crate) struct OversizeUi {
    /// Millimetres added to each side; negative shrinks.
    pub(crate) grow_mm: f32,
    /// Percentage of the current size, 100 leaving it alone.
    pub(crate) percent: f32,
    /// Whether the window is open.
    pub(crate) open: bool,
}

impl Default for OversizeUi {
    fn default() -> Self {
        Self {
            grow_mm: 0.0,
            percent: 100.0,
            open: false,
        }
    }
}

impl Shell {
    pub(crate) fn oversize_window(&mut self, ctx: &egui::Context) {
        let mut open = self.oversize.open;
        let mut apply = false;
        let mut cancel = false;
        egui::Window::new(self.localizer.tr("action-oversize"))
            .open(&mut open)
            .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
            .default_width(320.0)
            .resizable(false)
            .show(ctx, |ui| {
                egui::Grid::new("oversize-grid")
                    .num_columns(2)
                    .spacing([12.0, 6.0])
                    .show(ui, |ui| {
                        ui.label(
                            egui::RichText::new(self.localizer.tr("oversize-grow")).size(11.0),
                        );
                        ui.add(
                            egui::DragValue::new(&mut self.oversize.grow_mm)
                                .speed(0.005)
                                .range(-5.0..=5.0)
                                .max_decimals(4)
                                .suffix(" mm"),
                        );
                        ui.end_row();

                        ui.label(
                            egui::RichText::new(self.localizer.tr("oversize-percent")).size(11.0),
                        );
                        ui.add(
                            egui::DragValue::new(&mut self.oversize.percent)
                                .speed(0.5)
                                .range(10.0..=300.0)
                                .suffix(" %"),
                        );
                        ui.end_row();
                    });
                ui.add_space(4.0);
                ui.label(
                    egui::RichText::new(self.localizer.tr("oversize-hint"))
                        .size(9.5)
                        .color(self.theme.text_tertiary()),
                );
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui
                            .add(
                                egui::Button::new(
                                    egui::RichText::new(self.localizer.tr("action-apply"))
                                        .size(11.5),
                                )
                                .min_size(egui::vec2(96.0, 26.0))
                                .fill(self.theme.accent_soft())
                                .stroke(egui::Stroke::new(1.0, self.theme.accent_line())),
                            )
                            .clicked()
                        {
                            apply = true;
                        }
                        if ui
                            .add(
                                egui::Button::new(
                                    egui::RichText::new(self.localizer.tr("cancel")).size(11.5),
                                )
                                .min_size(egui::vec2(86.0, 26.0)),
                            )
                            .clicked()
                        {
                            cancel = true;
                        }
                    });
                });
            });
        if apply {
            self.apply_oversize();
            cancel = true;
        }
        self.oversize.open = open && !cancel;
    }

    /// Applies the window's numbers to the selection, one commit per layer.
    pub(crate) fn apply_oversize(&mut self) {
        let grow = Nm::new((f64::from(self.oversize.grow_mm) * 1e6).round() as i64);
        let percent = f64::from(self.oversize.percent);
        let mut by_layer: std::collections::BTreeMap<usize, Vec<usize>> =
            std::collections::BTreeMap::new();
        for (layer, object) in self.selection_list() {
            by_layer.entry(layer).or_default().push(object);
        }
        let mut changed = 0;
        for (layer, objects) in by_layer {
            if let Ok(count) = etcharion_ops::oversize(
                &mut self.board,
                &mut self.history,
                layer,
                &objects,
                grow,
                percent,
            ) {
                changed += count;
            }
        }
        if changed > 0 {
            self.rebuild();
            self.saved = Some(format!("{changed} oversized"));
        } else {
            self.saved = Some(self.localizer.tr("status-oversize-none"));
        }
    }
}
