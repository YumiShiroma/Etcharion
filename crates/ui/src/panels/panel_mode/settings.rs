//! The three steps, their rows and the build footer.

use super::*;

impl Shell {
    /// One step: a badge, a title, its summary and a body when it is open.
    pub(super) fn panel_step(
        &mut self,
        ui: &mut egui::Ui,
        index: usize,
        title: &str,
        summary: String,
        done: bool,
        body: impl FnOnce(&mut Self, &mut egui::Ui),
    ) {
        let collapsed = self.ui.panel_steps.0[index];
        let frame = egui::Frame::NONE
            .fill(self.theme.field())
            .stroke(egui::Stroke::new(1.0, self.theme.panel_stroke()))
            .corner_radius(egui::CornerRadius::same(6))
            .inner_margin(egui::Margin::symmetric(8, 5));
        frame.show(ui, |ui| {
            let response = ui
                .horizontal(|ui| {
                    let (rect, _) =
                        ui.allocate_exact_size(egui::vec2(18.0, 18.0), egui::Sense::hover());
                    let painter = ui.painter();
                    painter.circle_filled(rect.center(), 9.0, self.badge_fill(done));
                    painter.circle_stroke(rect.center(), 9.0, self.badge_line(done));
                    if done {
                        painter.text(
                            rect.center(),
                            egui::Align2::CENTER_CENTER,
                            "✓",
                            egui::FontId::proportional(10.0),
                            self.theme.ok(),
                        );
                    } else {
                        painter.text(
                            rect.center(),
                            egui::Align2::CENTER_CENTER,
                            format!("{}", index + 1),
                            egui::FontId::proportional(9.5),
                            self.theme.accent_strong(),
                        );
                    }
                    ui.label(
                        egui::RichText::new(title)
                            .size(11.0)
                            .color(self.theme.text()),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        step_caret(ui, !collapsed, self.theme.text_tertiary());
                        ui.label(
                            egui::RichText::new(summary)
                                .size(9.0)
                                .monospace()
                                .color(self.theme.text_tertiary()),
                        );
                    });
                })
                .response;
            if response.interact(egui::Sense::click()).clicked() {
                self.ui.panel_steps.0[index] = !collapsed;
            }
            if !collapsed {
                ui.add_space(4.0);
                body(self, ui);
            }
        });
        ui.add_space(6.0);
    }

    fn badge_fill(&self, done: bool) -> egui::Color32 {
        if done {
            egui::Color32::from_rgba_unmultiplied(0x48, 0xd5, 0x97, 36)
        } else {
            self.theme.accent_soft()
        }
    }

    fn badge_line(&self, done: bool) -> egui::Stroke {
        if done {
            egui::Stroke::new(1.0, self.theme.ok())
        } else {
            egui::Stroke::new(1.0, self.theme.accent_line())
        }
    }

    /// Step one: the array and the angle it is placed at.
    pub(super) fn panel_array_step(&mut self, ui: &mut egui::Ui, metrics: Option<PanelMetrics>) {
        let sides = match self.editors.panel_spec.rails {
            RailSides::All => String::new(),
            RailSides::LeftRight => format!(" · {}", self.localizer.tr("panel-rails-sides")),
            RailSides::TopBottom => format!(" · {}", self.localizer.tr("panel-rails-ends")),
            RailSides::None => format!(" · {}", self.localizer.tr("panel-rails-none")),
        };
        let summary = format!(
            "{}×{} · gap {} · rail {}{}",
            self.editors.panel_spec.columns,
            self.editors.panel_spec.rows,
            self.editors.panel_spec.gap_mm,
            self.editors.panel_spec.rail_mm,
            sides
        );
        self.panel_step(
            ui,
            0,
            &self.localizer.tr("panel-step-array"),
            summary,
            self.editors.panel_build.summary.is_some(),
            |shell, ui| {
                count_row(
                    ui,
                    &shell.localizer,
                    shell.theme,
                    "panel-columns",
                    &mut shell.editors.panel_spec.columns,
                    1,
                    64,
                );
                count_row(
                    ui,
                    &shell.localizer,
                    shell.theme,
                    "panel-rows",
                    &mut shell.editors.panel_spec.rows,
                    1,
                    64,
                );
                length_row(
                    ui,
                    &shell.localizer,
                    shell.theme,
                    "panel-gap",
                    &mut shell.editors.panel_spec.gap_mm,
                    0.0,
                    20.0,
                );
                length_row(
                    ui,
                    &shell.localizer,
                    shell.theme,
                    "panel-rail",
                    &mut shell.editors.panel_spec.rail_mm,
                    0.0,
                    30.0,
                );
                rails_row(
                    ui,
                    &shell.localizer,
                    shell.theme,
                    &mut shell.editors.panel_spec.rails,
                );
                // The tolerance the result step warns with; kept here where the
                // shape it describes is chosen, and above the fold of the
                // panel's scroll area.
                ui.horizontal(|ui| {
                    ui.add_sized(
                        [96.0, 20.0],
                        egui::Label::new(
                            egui::RichText::new(shell.localizer.tr("panel-ratio-tolerance"))
                                .size(10.5)
                                .color(shell.theme.text_secondary()),
                        ),
                    );
                    ui.add(
                        egui::DragValue::new(&mut shell.layout.panel_ratio_tolerance)
                            .range(0.0..=100.0)
                            .speed(1.0)
                            .suffix(" %"),
                    );
                });
                rotation_row(
                    ui,
                    &shell.localizer,
                    shell.theme,
                    &mut shell.editors.panel_spec.rotation_deg,
                );
                if let Some(metrics) = metrics {
                    ui.label(
                        egui::RichText::new(format!(
                            "{} {:.2} × {:.2} mm",
                            shell.localizer.tr("panel-cell-size"),
                            Nm::new(metrics.cell_w_nm).to_mm(),
                            Nm::new(metrics.cell_h_nm).to_mm()
                        ))
                        .size(9.0)
                        .color(shell.theme.text_tertiary()),
                    );
                }
            },
        );
    }

    /// Step two: how the array is held, and what is added around it.
    pub(super) fn panel_feature_step(&mut self, ui: &mut egui::Ui) {
        let summary = self.localizer.tr(match self.editors.panel_spec.attachment {
            FrameAttachment::VCut => "panel-attach-vcut",
            FrameAttachment::Tabs => "panel-attach-tabs",
            FrameAttachment::Mixed => "panel-attach-mixed",
        });
        self.panel_step(
            ui,
            1,
            &self.localizer.tr("panel-step-features"),
            summary,
            false,
            |shell, ui| {
                shell.panel_attachment(ui);
                shell.panel_tab_fields(ui);
                length_row(
                    ui,
                    &shell.localizer,
                    shell.theme,
                    "panel-fiducial",
                    &mut shell.editors.panel_spec.fiducial_mm,
                    0.0,
                    5.0,
                );
                length_row(
                    ui,
                    &shell.localizer,
                    shell.theme,
                    "panel-fiducial-mask",
                    &mut shell.editors.panel_spec.fiducial_mask_mm,
                    0.0,
                    10.0,
                );
                length_row(
                    ui,
                    &shell.localizer,
                    shell.theme,
                    "panel-fiducial-margin",
                    &mut shell.editors.panel_spec.fiducial_margin_mm,
                    0.0,
                    50.0,
                );
                fiducial_sides_row(
                    ui,
                    &shell.localizer,
                    shell.theme,
                    &mut shell.editors.panel_spec.fiducials,
                );
                if shell.editors.panel_spec.attachment == FrameAttachment::Tabs {
                    pair_row(
                        ui,
                        &shell.localizer,
                        shell.theme,
                        "panel-tab",
                        &mut shell.editors.panel_spec.tab_mm,
                        &mut shell.editors.panel_spec.tabs_per_edge,
                    );
                    holes_row(
                        ui,
                        &shell.localizer,
                        shell.theme,
                        &mut shell.editors.panel_spec.tab_holes,
                    );
                    computed_width_row(
                        ui,
                        &shell.localizer,
                        shell.theme,
                        &shell.editors.panel_spec,
                    );
                    length_row(
                        ui,
                        &shell.localizer,
                        shell.theme,
                        "panel-mouse-bite",
                        &mut shell.editors.panel_spec.mouse_bite_mm,
                        0.0,
                        2.0,
                    );
                }
                pair_row(
                    ui,
                    &shell.localizer,
                    shell.theme,
                    "panel-vent",
                    &mut shell.editors.panel_spec.vent_mm,
                    &mut shell.editors.panel_spec.vents_per_rail,
                );
            },
        );
    }

    /// The selected placed tab's fields, as label and control rows.
    ///
    /// The values write the panel specification directly; a changed row is one
    /// history step and one panel rebuild, the same as placing or dragging.
    fn panel_tab_fields(&mut self, ui: &mut egui::Ui) {
        let Some(super::TabSelection::Placed(index)) = self.ui.tab.selected else {
            return;
        };
        if index >= self.editors.panel_spec.placed_tabs.len() {
            self.ui.tab.selected = None;
            return;
        }
        let before = self.editors.panel_spec.clone();
        let mut edit = crate::widgets::DragField::default();
        ui.separator();
        ui.label(
            egui::RichText::new(self.localizer.tr("panel-tab-section"))
                .size(10.5)
                .color(self.theme.text_secondary()),
        );
        let tab = &mut self.editors.panel_spec.placed_tabs[index];
        edit.observe(&length_row(
            ui,
            &self.localizer,
            self.theme,
            "panel-tab-depth",
            &mut tab.depth_mm,
            0.5,
            10.0,
        ));
        edit.observe(&length_row(
            ui,
            &self.localizer,
            self.theme,
            "panel-tab-width",
            &mut tab.width_mm,
            0.5,
            10.0,
        ));
        edit.observe(&count_row(
            ui,
            &self.localizer,
            self.theme,
            "panel-tab-holes",
            &mut tab.holes,
            0,
            16,
        ));
        edit.observe(&length_row(
            ui,
            &self.localizer,
            self.theme,
            "panel-tab-pitch",
            &mut tab.pitch_mm,
            0.1,
            5.0,
        ));
        edit.observe(&length_row(
            ui,
            &self.localizer,
            self.theme,
            "panel-tab-hole",
            &mut tab.hole_mm,
            0.1,
            3.0,
        ));
        ui.horizontal(|ui| {
            ui.add_sized(
                [96.0, 20.0],
                egui::Label::new(
                    egui::RichText::new(self.localizer.tr("panel-copper-free"))
                        .size(10.5)
                        .color(self.theme.text_secondary()),
                ),
            );
            ui.checkbox(&mut tab.copper_free, "");
        });
        if let Some(before) = self.ui.tab.field_edit_commit(&before, &edit) {
            self.apply_tab_fields(before);
        }
    }

    /// The attachment choice: cut all round, or routed with tabs.
    fn panel_attachment(&mut self, ui: &mut egui::Ui) {
        let mut chosen = self.editors.panel_spec.attachment;
        ui.horizontal(|ui| {
            ui.add_sized(
                [96.0, 20.0],
                egui::Label::new(
                    egui::RichText::new(self.localizer.tr("panel-attach"))
                        .size(10.5)
                        .color(self.theme.text_secondary()),
                ),
            );
            // A dropdown, not three chips: the column is 300 points wide and a
            // third fixed chip leaves no room for the labels.
            egui::ComboBox::from_id_salt("panel-attach")
                .selected_text(self.localizer.tr(attachment_key(chosen)))
                .width(150.0)
                .show_ui(ui, |ui| {
                    for choice in [
                        FrameAttachment::VCut,
                        FrameAttachment::Tabs,
                        FrameAttachment::Mixed,
                    ] {
                        ui.selectable_value(
                            &mut chosen,
                            choice,
                            self.localizer.tr(attachment_key(choice)),
                        );
                    }
                });
        });
        if chosen == self.editors.panel_spec.attachment {
            return;
        }
        self.editors.panel_spec.attachment = chosen;
        if matches!(chosen, FrameAttachment::Tabs | FrameAttachment::Mixed) {
            // A routed border with no bridges would drop the boards out; a
            // first choice comes with a usable tab and its break line, and a
            // gap for the bridges between the boards.
            if self.editors.panel_spec.gap_mm <= 0.0 {
                self.editors.panel_spec.gap_mm = 3.0;
            }
            if self.editors.panel_spec.tab_mm <= 0.0 {
                self.editors.panel_spec.tab_mm = 4.0;
            }
            if self.editors.panel_spec.tab_holes == 0 {
                self.editors.panel_spec.tab_holes = 5;
            }
            if self.editors.panel_spec.tabs_per_edge == 0 {
                self.editors.panel_spec.tabs_per_edge = 2;
            }
            if self.editors.panel_spec.mouse_bite_mm <= 0.0 {
                self.editors.panel_spec.mouse_bite_mm = 0.5;
            }
        }
    }

    /// Build and reset, pinned under the steps.
    ///
    /// The Reset question replaces the two buttons instead of growing under
    /// them: the footer is pinned, and a row added below it was clipped by the
    /// dock, so the answer could never be clicked.
    pub(super) fn panel_build_footer(&mut self, ui: &mut egui::Ui) {
        ui.separator();
        if self.ui.panel_reset.pending() {
            self.panel_reset_row(ui);
            return;
        }
        ui.horizontal(|ui| {
            let build = crate::widgets::bordered_button(
                ui,
                egui::Button::new(
                    egui::RichText::new(self.localizer.tr("action-build-panel"))
                        .size(11.5)
                        .color(self.theme.accent_strong()),
                )
                .fill(self.theme.accent_soft())
                .min_size(egui::vec2(ui.available_width() - 70.0, 30.0)),
                egui::Stroke::new(1.0, self.theme.accent_line()),
                4,
            );
            if build.clicked() {
                self.build_panel();
            }
            if ui
                .add(
                    egui::Button::new(
                        egui::RichText::new(self.localizer.tr("panel-reset")).size(11.0),
                    )
                    .min_size(egui::vec2(0.0, 30.0)),
                )
                .clicked()
            {
                self.ui.panel_reset.ask();
            }
        });
        self.panel_reset_row(ui);
    }

    /// The Reset question: the layer delete's row idiom, for the panel.
    ///
    /// `Reset` discards the specification, the built panel and both views and
    /// says so afterwards; `Cancel` leaves all of them exactly as they were.
    fn panel_reset_row(&mut self, ui: &mut egui::Ui) {
        if !self.ui.panel_reset.pending() {
            return;
        }
        let mut confirmed = false;
        let mut cancelled = false;
        ui.horizontal(|ui| {
            ui.label(
                egui::RichText::new(self.localizer.tr("panel-reset-confirm"))
                    .size(10.0)
                    .color(self.theme.warn()),
            );
            if ui.small_button(self.localizer.tr("action-reset")).clicked() {
                confirmed = true;
            }
            if ui.small_button(self.localizer.tr("cancel")).clicked() {
                cancelled = true;
            }
        });
        if confirmed && self.ui.panel_reset.confirm() {
            self.reset_panel();
            self.saved = Some(self.localizer.tr("panel-reset-done"));
        } else if cancelled {
            self.ui.panel_reset.cancel();
        }
    }
}

/// The locale key naming an attachment.
fn attachment_key(choice: FrameAttachment) -> &'static str {
    match choice {
        FrameAttachment::VCut => "panel-attach-vcut",
        FrameAttachment::Tabs => "panel-attach-tabs",
        FrameAttachment::Mixed => "panel-attach-mixed",
    }
}

/// Which sides get a rail: all round, a pair, or none.
fn rails_row(ui: &mut egui::Ui, localizer: &Localizer, theme: Theme, rails: &mut RailSides) {
    ui.horizontal(|ui| {
        ui.add_sized(
            [96.0, 20.0],
            egui::Label::new(
                egui::RichText::new(localizer.tr("panel-rails"))
                    .size(10.5)
                    .color(theme.text_secondary()),
            ),
        );
        for (choice, key) in [
            (RailSides::All, "panel-rails-all"),
            (RailSides::LeftRight, "panel-rails-sides"),
            (RailSides::TopBottom, "panel-rails-ends"),
            (RailSides::None, "panel-rails-none"),
        ] {
            if ui
                .selectable_label(*rails == choice, localizer.tr(key))
                .clicked()
            {
                *rails = choice;
            }
        }
    });
}

/// Which outer copper sides carry the fiducial pad and its opening.
fn fiducial_sides_row(
    ui: &mut egui::Ui,
    localizer: &Localizer,
    theme: Theme,
    sides: &mut FiducialSides,
) {
    ui.horizontal(|ui| {
        ui.add_sized(
            [96.0, 20.0],
            egui::Label::new(
                egui::RichText::new(localizer.tr("panel-fiducial-sides"))
                    .size(10.5)
                    .color(theme.text_secondary()),
            ),
        );
        for (choice, key) in [
            (FiducialSides::Both, "panel-fiducial-both"),
            (FiducialSides::Top, "panel-fiducial-top"),
            (FiducialSides::Bottom, "panel-fiducial-bottom"),
        ] {
            if ui
                .selectable_label(*sides == choice, localizer.tr(key))
                .clicked()
            {
                *sides = choice;
            }
        }
    });
}

/// How many holes perforate a tab's break line.
fn holes_row(ui: &mut egui::Ui, localizer: &Localizer, theme: Theme, holes: &mut u32) {
    ui.horizontal(|ui| {
        ui.add_sized(
            [96.0, 20.0],
            egui::Label::new(
                egui::RichText::new(localizer.tr("panel-tab-holes"))
                    .size(10.5)
                    .color(theme.text_secondary()),
            ),
        );
        for (choice, key) in [
            (0, "panel-tab-holes-none"),
            (3, "panel-tab-holes-three"),
            (5, "panel-tab-holes-five"),
        ] {
            if ui
                .selectable_label(*holes == choice, localizer.tr(key))
                .clicked()
            {
                *holes = choice;
            }
        }
    });
}

/// The width the hole count computes, read-only beside the holes field.
///
/// With holes set, `tab_mm` is ignored and this is the width the build uses: it
/// is shown so the owner never edits a field the panel will not read. Without
/// holes a solid bridge falls back to `tab_mm`.
fn computed_width_row(
    ui: &mut egui::Ui,
    localizer: &Localizer,
    theme: Theme,
    spec: &etcharion_ops::PanelSpec,
) {
    let width = if spec.tab_holes > 0 {
        let drill = if spec.mouse_bite_mm > 0.0 {
            spec.mouse_bite_mm
        } else {
            etcharion_ops::TAB_HOLE_MM
        };
        etcharion_ops::bridge_layout(spec.tab_holes, drill, f64::INFINITY).width_mm
    } else {
        spec.tab_mm
    };
    ui.horizontal(|ui| {
        ui.add_sized(
            [96.0, 20.0],
            egui::Label::new(
                egui::RichText::new(localizer.tr("panel-tab-width-auto"))
                    .size(10.5)
                    .color(theme.text_secondary()),
            ),
        );
        ui.label(
            egui::RichText::new(format!("{width:.2} mm"))
                .size(10.5)
                .color(theme.text()),
        );
    });
}

/// A small triangle, because the font cannot be trusted to carry the caret
/// glyphs.
fn step_caret(ui: &mut egui::Ui, open: bool, colour: egui::Color32) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(10.0, 12.0), egui::Sense::hover());
    let centre = rect.center();
    let points = if open {
        vec![
            egui::pos2(centre.x - 3.5, centre.y - 1.5),
            egui::pos2(centre.x + 3.5, centre.y - 1.5),
            egui::pos2(centre.x, centre.y + 2.5),
        ]
    } else {
        vec![
            egui::pos2(centre.x - 1.5, centre.y - 3.5),
            egui::pos2(centre.x + 2.5, centre.y),
            egui::pos2(centre.x - 1.5, centre.y + 3.5),
        ]
    };
    ui.painter().add(egui::Shape::convex_polygon(
        points,
        colour,
        egui::Stroke::NONE,
    ));
}

/// A count row: label and a whole number.
fn count_row(
    ui: &mut egui::Ui,
    localizer: &Localizer,
    theme: Theme,
    key: &str,
    value: &mut u32,
    min: u32,
    max: u32,
) -> egui::Response {
    ui.horizontal(|ui| {
        ui.add_sized(
            [96.0, 20.0],
            egui::Label::new(
                egui::RichText::new(localizer.tr(key))
                    .size(10.5)
                    .color(theme.text_secondary()),
            ),
        );
        ui.add(
            egui::DragValue::new(value)
                .speed(0.1)
                .range(min..=max)
                .max_decimals(0),
        )
    })
    .inner
}

/// A millimetre row: label and a length.
///
/// A length is a fraction of a millimetre by nature, so it carries the dock's
/// three decimals and a 0.05 mm step; `Tab` at 2.5 mm must stay 2.5 and not
/// round to 2.
fn length_row(
    ui: &mut egui::Ui,
    localizer: &Localizer,
    theme: Theme,
    key: &str,
    value: &mut f64,
    min: f64,
    max: f64,
) -> egui::Response {
    ui.horizontal(|ui| {
        ui.add_sized(
            [96.0, 20.0],
            egui::Label::new(
                egui::RichText::new(localizer.tr(key))
                    .size(10.5)
                    .color(theme.text_secondary()),
            ),
        );
        crate::widgets::mm_drag(ui, value, min..=max, 0.05)
    })
    .inner
}

/// A length with its count: tabs per edge, vents per rail.
///
/// The first field is a length and takes fractions; the second is a whole
/// number of tabs or vents, so only the count truncates.
fn pair_row(
    ui: &mut egui::Ui,
    localizer: &Localizer,
    theme: Theme,
    key: &str,
    value: &mut f64,
    count: &mut u32,
) {
    ui.horizontal(|ui| {
        ui.add_sized(
            [96.0, 20.0],
            egui::Label::new(
                egui::RichText::new(localizer.tr(key))
                    .size(10.5)
                    .color(theme.text_secondary()),
            ),
        );
        crate::widgets::mm_drag(ui, value, 0.0..=10.0, 0.05);
        ui.label(
            egui::RichText::new("×")
                .size(10.0)
                .color(theme.text_tertiary()),
        );
        ui.add(
            egui::DragValue::new(count)
                .speed(0.1)
                .range(0..=20)
                .max_decimals(0),
        );
    });
}

/// The array's angle, in quarter turns: anything else would rotate the pads off
/// the axis.
fn rotation_row(ui: &mut egui::Ui, localizer: &Localizer, theme: Theme, degrees: &mut f64) {
    ui.horizontal(|ui| {
        ui.add_sized(
            [96.0, 20.0],
            egui::Label::new(
                egui::RichText::new(localizer.tr("panel-rotation"))
                    .size(10.5)
                    .color(theme.text_secondary()),
            ),
        );
        for choice in [0.0, 90.0, 180.0, 270.0] {
            let selected = (*degrees - choice).abs() < 0.5;
            if ui
                .selectable_label(selected, format!("{}°", choice as i64))
                .clicked()
            {
                *degrees = choice;
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui_kittest::Harness;
    use egui_kittest::kittest::Queryable;

    /// A harness holding the tab row state: one typed value and the count.
    fn tab_row(state: (f64, u32)) -> Harness<'static, (f64, u32)> {
        Harness::new_ui_state(
            |ui, state: &mut (f64, u32)| {
                crate::Theme::Dark.apply(ui.ctx());
                let localizer = crate::test_support::english();
                let (value, count) = state;
                pair_row(ui, &localizer, Theme::Dark, "panel-tab", value, count);
            },
            state,
        )
    }

    /// Focus the n-th spin button and type into it, then settle the frames.
    fn type_into(harness: &mut Harness<'_, (f64, u32)>, index: usize, text: &str) {
        {
            let node = harness
                .get_all_by_role(egui::accesskit::Role::SpinButton)
                .nth(index)
                .expect("the tab field is a spin button");
            node.focus();
        }
        harness.run();
        {
            let node = harness
                .get_all_by_role(egui::accesskit::Role::SpinButton)
                .nth(index)
                .expect("the tab field is a spin button");
            node.type_text(text);
        }
        harness.run();
    }

    #[test]
    fn a_typed_tab_length_keeps_its_fraction() {
        let mut harness = tab_row((0.0, 2));
        harness.run();
        type_into(&mut harness, 0, "2.5");
        assert_eq!(harness.state().0, 2.5, "the tab length lost its fraction");
    }

    #[test]
    fn a_typed_count_stays_a_whole_number() {
        let mut harness = tab_row((2.5, 0));
        harness.run();
        type_into(&mut harness, 1, "2.5");
        assert_eq!(harness.state().1, 2, "the count field is not an integer");
        assert_eq!(harness.state().0, 2.5, "the length beside it moved");
    }

    /// The state of one placed tab's field row and its history.
    struct FieldProbe {
        spec: etcharion_ops::PanelSpec,
        tool: TabTool,
        history: etcharion_ops::History,
    }

    fn field_probe() -> FieldProbe {
        let mut spec = etcharion_ops::PanelSpec::default();
        spec.placed_tabs
            .push(etcharion_ops::Tab::default_at([10.0, 10.0]));
        FieldProbe {
            spec,
            tool: TabTool::default(),
            history: etcharion_ops::History::new(8),
        }
    }

    /// One tab length row with the commit gate the real fields use.
    fn field_row(ui: &mut egui::Ui, state: &mut FieldProbe) {
        let localizer = crate::test_support::english();
        let before = state.spec.clone();
        let mut edit = crate::widgets::DragField::default();
        let response = length_row(
            ui,
            &localizer,
            Theme::Dark,
            "panel-tab-depth",
            &mut state.spec.placed_tabs[0].depth_mm,
            0.5,
            10.0,
        );
        edit.observe(&response);
        if let Some(before) = state.tool.field_edit_commit(&before, &edit)
            && before != state.spec
        {
            state.history.push(etcharion_ops::Commit::tabs(
                "edit tab",
                before,
                state.spec.clone(),
            ));
        }
    }

    fn field_harness() -> Harness<'static, FieldProbe> {
        Harness::new_ui_state(field_row, field_probe())
    }

    fn field_rect(harness: &Harness<'_, FieldProbe>) -> egui::Rect {
        harness
            .get_all_by_role(egui::accesskit::Role::SpinButton)
            .next()
            .expect("the tab length is a spin button")
            .rect()
    }

    fn focus_field(harness: &mut Harness<'_, FieldProbe>) {
        harness
            .get_all_by_role(egui::accesskit::Role::SpinButton)
            .next()
            .expect("the tab length is a spin button")
            .focus();
        harness.run();
    }

    #[test]
    fn a_drag_across_frames_is_one_undo_step_and_lands_the_final_value() {
        let mut harness = field_harness();
        harness.run();
        let start = field_rect(&harness).center();
        harness.hover_at(start);
        harness.run();
        harness.drag_at(start);
        harness.run();
        for step in 1..=8 {
            harness.hover_at(start + egui::vec2(3.0 * step as f32, 0.0));
            harness.run();
        }
        harness.drop_at(start + egui::vec2(24.0, 0.0));
        harness.run();

        assert_eq!(
            harness.state().history.depth(),
            1,
            "the whole drag is one undo step"
        );
        assert!(
            harness.state().spec.placed_tabs[0].depth_mm > 2.0,
            "the release kept the live value: {}",
            harness.state().spec.placed_tabs[0].depth_mm
        );
        let state = harness.state_mut();
        assert_eq!(
            state
                .history
                .undo_tabs(&mut etcharion_model::Board::new(), &mut state.spec)
                .as_deref(),
            Some("edit tab")
        );
        assert_eq!(
            state.spec.placed_tabs[0].depth_mm, 2.0,
            "one undo returns the value the drag started from"
        );
    }

    #[test]
    fn a_typed_value_is_one_step_and_an_arrow_key_is_another() {
        let mut harness = field_harness();
        harness.run();
        focus_field(&mut harness);
        harness
            .get_all_by_role(egui::accesskit::Role::SpinButton)
            .next()
            .expect("the tab length is a spin button")
            .type_text("2.5");
        harness.run();
        assert_eq!(harness.state().spec.placed_tabs[0].depth_mm, 2.5);
        assert_eq!(harness.state().history.depth(), 1, "one typed step");

        harness.key_press(egui::Key::ArrowUp);
        harness.run();
        assert!(
            harness.state().spec.placed_tabs[0].depth_mm > 2.5,
            "the arrow key moved the value"
        );
        assert_eq!(
            harness.state().history.depth(),
            2,
            "the key press is its own step"
        );
    }

    #[test]
    fn the_panel_reset_question_and_report_name_what_is_discarded() {
        let en = crate::test_support::english();
        assert_eq!(
            en.tr("panel-reset-confirm"),
            "Reset the panel? The specification, the built panel and both views are discarded."
        );
        let done = en.tr("panel-reset-done");
        for word in ["specification", "built panel", "both views"] {
            assert!(done.contains(word), "{done}");
        }
        let ru = Localizer::new("ru").expect("the test locale loads");
        assert!(ru.tr("panel-reset-confirm").contains("панель"));
        assert!(ru.tr("panel-reset-done").contains("панель"));
    }
}
