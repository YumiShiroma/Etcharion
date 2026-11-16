//! Oversize and undersize, as a modal with two numbers and a destination.
//!
//! Growing and shrinking are the same command with a signed millimetre value; the
//! percentage covers the "make it 110 % of what it is" case. The destination is
//! the reference's choice: the selection is resized in place, or the resized
//! copies are added to a layer of their own at the same coordinates while the
//! source keeps its size.

use crate::*;

/// Where the resized result goes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum OversizeTarget {
    /// The selected objects change size where they are.
    #[default]
    ThisLayer,
    /// The resized copies land on a new layer at the same coordinates.
    NewLayer,
}

impl OversizeTarget {
    /// Translation key for the label.
    fn key(self) -> &'static str {
        match self {
            Self::ThisLayer => "oversize-this-layer",
            Self::NewLayer => "oversize-new-layer",
        }
    }
}

/// The numbers, the destination and the window state.
pub(crate) struct OversizeUi {
    /// Millimetres added to the dimension; negative shrinks.
    grow_mm: f32,
    /// Percentage of the current size, 100 leaving it alone.
    percent: f32,
    /// Where the result goes.
    target: OversizeTarget,
    /// Name of the layer the copies land on.
    layer_name: String,
    /// Whether the window is open.
    pub(crate) open: bool,
}

impl Default for OversizeUi {
    fn default() -> Self {
        Self {
            grow_mm: 0.0,
            percent: 100.0,
            target: OversizeTarget::default(),
            layer_name: String::new(),
            open: false,
        }
    }
}

impl Shell {
    pub(crate) fn oversize_window(&mut self, ctx: &egui::Context) {
        let mut open = self.ui.oversize.open;
        let mut apply = false;
        let mut cancel = false;
        egui::Window::new(self.localizer.tr("oversize-title"))
            .open(&mut open)
            .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
            .default_width(392.0)
            .resizable(false)
            .show(ctx, |ui| {
                ui.set_min_width(376.0);
                self.oversize_numbers(ui);
                ui.add_space(14.0);
                self.oversize_destination(ui);
                ui.add_space(12.0);
                if self.selection_count() == 0 {
                    ui.label(
                        egui::RichText::new(self.localizer.tr("hint-tool-pick"))
                            .size(11.0)
                            .color(self.theme.warn()),
                    );
                    ui.add_space(6.0);
                }
                let hint = if self.ui.oversize.target == OversizeTarget::NewLayer {
                    self.localizer.tr("oversize-new-layer-hint")
                } else {
                    self.localizer.tr("oversize-hint")
                };
                ui.label(
                    egui::RichText::new(hint)
                        .size(11.0)
                        .color(self.theme.text_tertiary()),
                );
                ui.add_space(12.0);
                ui.separator();
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        // With nothing picked the button arms the tool instead
                        // of applying: the numbers stay, the picks come next,
                        // the right button confirms.
                        let picking = self.selection_count() == 0;
                        let label = if picking {
                            self.localizer.tr("action-pick-objects")
                        } else {
                            self.localizer.tr("action-apply")
                        };
                        if crate::widgets::bordered_button(
                            ui,
                            egui::Button::new(egui::RichText::new(label).size(12.0))
                                .min_size(egui::vec2(112.0, 28.0))
                                .fill(self.theme.accent_soft()),
                            egui::Stroke::new(1.0, self.theme.accent_line()),
                            4,
                        )
                        .clicked()
                        {
                            if picking {
                                self.arm_pending(Pending::Oversize);
                                cancel = true;
                            } else {
                                apply = true;
                            }
                        }
                        if ui
                            .add(
                                egui::Button::new(
                                    egui::RichText::new(self.localizer.tr("cancel")).size(12.0),
                                )
                                .min_size(egui::vec2(86.0, 28.0)),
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
        self.ui.oversize.open = open && !cancel;
    }

    /// The two numbers, one label column wide.
    fn oversize_numbers(&mut self, ui: &mut egui::Ui) {
        let quiet = self.theme.text_tertiary();
        egui::Grid::new("oversize-grid")
            .num_columns(2)
            .spacing([16.0, 8.0])
            .show(ui, |ui| {
                let label = |ui: &mut egui::Ui, text: String| {
                    ui.add_sized(
                        [116.0, 24.0],
                        egui::Label::new(egui::RichText::new(text).size(12.0).color(quiet)),
                    );
                };
                label(ui, self.localizer.tr("oversize-grow"));
                ui.add_sized(
                    [128.0, 24.0],
                    egui::DragValue::new(&mut self.ui.oversize.grow_mm)
                        .speed(0.005)
                        .range(-5.0..=5.0)
                        .min_decimals(3)
                        .max_decimals(4)
                        .suffix(" mm"),
                );
                ui.end_row();
                label(ui, self.localizer.tr("oversize-percent"));
                ui.add_sized(
                    [128.0, 24.0],
                    egui::DragValue::new(&mut self.ui.oversize.percent)
                        .speed(0.5)
                        .range(10.0..=300.0)
                        .min_decimals(1)
                        .suffix(" %"),
                );
                ui.end_row();
            });
    }

    /// Where the change lands: here, or on a layer of its own.
    fn oversize_destination(&mut self, ui: &mut egui::Ui) {
        let quiet = self.theme.text_tertiary();
        ui.horizontal(|ui| {
            ui.add_sized(
                [116.0, 26.0],
                egui::Label::new(
                    egui::RichText::new(self.localizer.tr("oversize-destination"))
                        .size(12.0)
                        .color(quiet),
                ),
            );
            for target in [OversizeTarget::ThisLayer, OversizeTarget::NewLayer] {
                let selected = self.ui.oversize.target == target;
                let text = egui::RichText::new(self.localizer.tr(target.key()))
                    .size(12.0)
                    .color(if selected {
                        self.theme.accent_strong()
                    } else {
                        self.theme.text_secondary()
                    });
                if crate::widgets::bordered_button(
                    ui,
                    egui::Button::new(text)
                        .min_size(egui::vec2(108.0, 26.0))
                        .fill(if selected {
                            self.theme.accent_soft()
                        } else {
                            self.theme.field()
                        }),
                    egui::Stroke::new(
                        1.0,
                        if selected {
                            self.theme.accent_line()
                        } else {
                            self.theme.panel_stroke()
                        },
                    ),
                    5,
                )
                .clicked()
                {
                    self.ui.oversize.target = target;
                }
            }
        });
        if self.ui.oversize.target == OversizeTarget::NewLayer {
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                ui.add_sized(
                    [116.0, 24.0],
                    egui::Label::new(
                        egui::RichText::new(self.localizer.tr("oversize-layer-name"))
                            .size(12.0)
                            .color(quiet),
                    ),
                );
                ui.add(
                    egui::TextEdit::singleline(&mut self.ui.oversize.layer_name)
                        .hint_text(self.localizer.tr("oversize-default-layer"))
                        .desired_width(200.0),
                );
            });
        }
    }

    /// Applies the window's numbers to the selection, one commit per layer.
    pub(crate) fn apply_oversize(&mut self) {
        if self.panel_read_only() {
            return;
        }
        let grow = Nm::new((f64::from(self.ui.oversize.grow_mm) * 1e6).round() as i64);
        let percent = f64::from(self.ui.oversize.percent);
        let name = match self.ui.oversize.layer_name.trim() {
            "" => self.localizer.tr("oversize-default-layer"),
            typed => typed.to_owned(),
        };
        let mut by_layer: std::collections::BTreeMap<usize, Vec<usize>> =
            std::collections::BTreeMap::new();
        for (layer, object) in self.selection_list() {
            by_layer.entry(layer).or_default().push(object);
        }
        let mut changed = 0;
        let mut created = Vec::new();
        for (layer, objects) in by_layer {
            match self.ui.oversize.target {
                OversizeTarget::ThisLayer => {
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
                OversizeTarget::NewLayer => {
                    if let Ok(Some(index)) = etcharion_ops::oversize_to_new_layer(
                        &mut self.board,
                        &mut self.history,
                        layer,
                        &objects,
                        grow,
                        percent,
                        &name,
                    ) {
                        changed += self.board.layers[index].objects.len();
                        created.push(index);
                    }
                }
            }
        }
        if changed > 0 {
            self.rebuild();
            if let Some(&index) = created.last() {
                self.active_layer = Some(index);
            }
            self.saved = Some(if created.is_empty() {
                format!("{changed} · {}", self.localizer.tr("status-oversized"))
            } else {
                let names = created
                    .iter()
                    .filter_map(|index| self.board.layers.get(*index))
                    .map(|layer| layer.name.clone())
                    .collect::<Vec<_>>()
                    .join(", ");
                format!("{changed} → {names}")
            });
        } else {
            self.saved = Some(self.localizer.tr("status-oversize-none"));
        }
    }
}
