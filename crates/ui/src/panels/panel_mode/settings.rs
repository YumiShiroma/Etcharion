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
            let response =
                step_header(ui, self.theme, index + 1, title, &summary, done, !collapsed);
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

    /// Step one: the array and the angle it is placed at.
    pub(super) fn panel_array_step(&mut self, ui: &mut egui::Ui, metrics: Option<PanelMetrics>) {
        let sides = match self.editors.panel_spec.rails {
            RailSides::All => String::new(),
            RailSides::LeftRight => format!(" · {}", self.localizer.tr("panel-rails-sides")),
            RailSides::TopBottom => format!(" · {}", self.localizer.tr("panel-rails-ends")),
            RailSides::None => format!(" · {}", self.localizer.tr("panel-rails-none")),
        };
        let inner = if self.editors.panel_spec.inner_rails.enabled() {
            format!(
                " · {} {}",
                self.localizer.tr("panel-inner-rail-summary"),
                self.editors.panel_spec.inner_rail_mm
            )
        } else {
            String::new()
        };
        let summary = format!(
            "{}×{} · gap {} · rail {}{}{}",
            self.editors.panel_spec.columns,
            self.editors.panel_spec.rows,
            self.editors.panel_spec.gap_mm,
            self.editors.panel_spec.rail_mm,
            sides,
            inner
        );
        self.panel_step(
            ui,
            0,
            &self.localizer.tr("panel-step-array"),
            summary,
            self.editors.panel_build.summary.is_some(),
            |shell, ui| shell.panel_array_rows(ui, metrics),
        );
    }

    /// The array step's rows: the grid, the rails and the angle.
    fn panel_array_rows(&mut self, ui: &mut egui::Ui, metrics: Option<PanelMetrics>) {
        count_row(
            ui,
            &self.localizer,
            self.theme,
            "panel-columns",
            &mut self.editors.panel_spec.columns,
            1,
            64,
        );
        count_row(
            ui,
            &self.localizer,
            self.theme,
            "panel-rows",
            &mut self.editors.panel_spec.rows,
            1,
            64,
        );
        length_row(
            ui,
            &self.localizer,
            self.theme,
            "panel-gap",
            &mut self.editors.panel_spec.gap_mm,
            0.0,
            20.0,
        );
        length_row(
            ui,
            &self.localizer,
            self.theme,
            "panel-rail",
            &mut self.editors.panel_spec.rail_mm,
            0.0,
            30.0,
        );
        rails_row(
            ui,
            &self.localizer,
            self.theme,
            &mut self.editors.panel_spec.rails,
        );
        self.panel_inner_rails(ui);
        // The tolerance the result step warns with; kept here where the shape
        // it describes is chosen, and above the fold of the panel's scroll area.
        ui.horizontal(|ui| {
            ui.add_sized(
                [96.0, 20.0],
                egui::Label::new(
                    egui::RichText::new(self.localizer.tr("panel-ratio-tolerance"))
                        .size(10.5)
                        .color(self.theme.text_secondary()),
                ),
            );
            ui.add(
                egui::DragValue::new(&mut self.layout.panel_ratio_tolerance)
                    .range(0.0..=100.0)
                    .speed(1.0)
                    .suffix(" %"),
            );
        });
        rotation_row(
            ui,
            &self.localizer,
            self.theme,
            &mut self.editors.panel_spec.rotation_deg,
        );
        if let Some(metrics) = metrics {
            ui.label(
                egui::RichText::new(format!(
                    "{} {:.2} × {:.2} mm",
                    self.localizer.tr("panel-cell-size"),
                    Nm::new(metrics.cell_w_nm).to_mm(),
                    Nm::new(metrics.cell_h_nm).to_mm()
                ))
                .size(9.0)
                .color(self.theme.text_tertiary()),
            );
        }
    }

    /// The inner-rail topology and the width it keeps between the boards.
    ///
    /// A mode is a routed contour, so it needs the tabs frame: the pick makes
    /// that switch in the same edit and the status line says so, rather than
    /// leaving a specification the build would refuse.
    fn panel_inner_rails(&mut self, ui: &mut egui::Ui) {
        let mode = self.editors.panel_spec.inner_rails;
        if let Some(picked) = inner_rails_row(ui, &self.localizer, self.theme, mode)
            && let Some(notice) = pick_inner_rails(&mut self.editors.panel_spec, picked)
        {
            self.saved = Some(self.localizer.tr(notice));
        }
        if self.editors.panel_spec.inner_rails.enabled() {
            inner_rail_row(
                ui,
                &self.localizer,
                self.theme,
                &mut self.editors.panel_spec.inner_rail_mm,
            );
        }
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
        if let Some(notice) = pick_attachment(&mut self.editors.panel_spec, chosen) {
            self.saved = Some(self.localizer.tr(notice));
        }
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
        if self.ui.panel_reset.pending() {
            self.panel_reset_row(ui);
            return;
        }
        ui.horizontal(|ui| {
            let label = build_action_key(self.panel_spec_changed());
            let build = crate::widgets::bordered_button(
                ui,
                egui::Button::new(
                    egui::RichText::new(self.localizer.tr(label))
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
    }

    /// Whether the settings have moved since the build on screen.
    fn panel_spec_changed(&self) -> bool {
        spec_changed(
            self.editors.panel_build.spec.as_ref(),
            &self.editors.panel_spec,
        )
    }

    /// The Reset question: the layer delete's row idiom, for the panel.
    ///
    /// `Reset` discards the specification, the built panel and both views and
    /// says so afterwards; `Cancel` leaves all of them exactly as they were.
    fn panel_reset_row(&mut self, ui: &mut egui::Ui) {
        if !self.ui.panel_reset.pending() {
            return;
        }
        match reset_question(ui, &self.localizer, self.theme) {
            Some(ResetAnswer::Reset) if self.ui.panel_reset.confirm() => {
                self.reset_panel();
                self.saved = Some(self.localizer.tr("panel-reset-done"));
            }
            Some(ResetAnswer::Cancel) => self.ui.panel_reset.cancel(),
            _ => {}
        }
    }
}

/// Whether the specification has moved away from the one the build used.
///
/// Before the first build there is nothing to rebuild, so the answer is no.
fn spec_changed(
    built: Option<&etcharion_ops::PanelSpec>,
    current: &etcharion_ops::PanelSpec,
) -> bool {
    built.is_some_and(|built| built != current)
}

/// The primary button's label: a build over changed settings rebuilds.
fn build_action_key(changed: bool) -> &'static str {
    if changed {
        "action-rebuild-panel"
    } else {
        "action-build-panel"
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

/// The width a first pick brings: a zero-width strip would be no strip at all.
const DEFAULT_INNER_RAIL_MM: f64 = 5.0;

/// Which inner rails the routed topology keeps between the boards.
///
/// The choice is returned rather than written, because a mode also moves the
/// attachment: [`pick_inner_rails`] owns that half.
fn inner_rails_row(
    ui: &mut egui::Ui,
    localizer: &Localizer,
    theme: Theme,
    mode: InnerRails,
) -> Option<InnerRails> {
    let mut picked = None;
    ui.horizontal(|ui| {
        ui.add_sized(
            [96.0, 20.0],
            egui::Label::new(
                egui::RichText::new(localizer.tr("panel-inner-rails"))
                    .size(10.5)
                    .color(theme.text_secondary()),
            ),
        );
        for (choice, key) in [
            (InnerRails::None, "panel-inner-rails-none"),
            (InnerRails::Columns, "panel-inner-rails-columns"),
            (InnerRails::Rows, "panel-inner-rails-rows"),
            (InnerRails::Cross, "panel-inner-rails-cross"),
        ] {
            if ui
                .selectable_label(mode == choice, localizer.tr(key))
                .clicked()
            {
                picked = Some(choice);
            }
        }
    });
    picked
}

/// The inner rail's width, at the two decimals a routed strip is set in.
///
/// The field stops where the build stops: `MAX_INNER_RAIL_MM` is the clamp the
/// grid applies, and a field that accepted more would show a width the panel
/// does not have.
fn inner_rail_row(ui: &mut egui::Ui, localizer: &Localizer, theme: Theme, value: &mut f64) {
    ui.horizontal(|ui| {
        ui.add_sized(
            [96.0, 20.0],
            egui::Label::new(
                egui::RichText::new(localizer.tr("panel-inner-rail"))
                    .size(10.5)
                    .color(theme.text_secondary()),
            ),
        );
        ui.add(
            egui::DragValue::new(value)
                .speed(0.05)
                .range(0.0..=etcharion_ops::MAX_INNER_RAIL_MM)
                .max_decimals(2)
                .suffix(" mm"),
        );
    });
}

/// The tabs per edge a first ring mode brings: the ring needs bridges to hold
/// the boards, and an array with none would be held by hand-placed tabs only.
const DEFAULT_TABS_PER_EDGE: u32 = 2;

/// Applies a picked inner-rail mode and keeps the frame able to hold it.
///
/// The ring is a routed contour, so only the tabs frame can carry one: a mode
/// picked under a scored frame switches the attachment in the same edit and
/// returns the sentence the status line shows. A first mode with no width yet
/// brings the default with it, because a zero-width strip is no strip, and with
/// no tabs per edge it brings two, because the strip is what the bridges hold
/// the boards to.
fn pick_inner_rails(spec: &mut etcharion_ops::PanelSpec, mode: InnerRails) -> Option<&'static str> {
    spec.inner_rails = mode;
    if mode == InnerRails::None {
        return None;
    }
    if spec.inner_rail_mm <= 0.0 {
        spec.inner_rail_mm = DEFAULT_INNER_RAIL_MM;
    }
    let filled = if spec.tabs_per_edge == 0 {
        spec.tabs_per_edge = DEFAULT_TABS_PER_EDGE;
        true
    } else {
        false
    };
    if spec.attachment == FrameAttachment::Tabs {
        return None;
    }
    spec.attachment = FrameAttachment::Tabs;
    Some(if filled {
        "status-inner-rails-tabs-array"
    } else {
        "status-inner-rails-tabs"
    })
}

/// Applies a picked attachment: a scored frame has no channel for the ring.
///
/// The build refuses a specification that pairs the two, so the pick clears
/// the inner rails and returns the sentence the status line shows.
fn pick_attachment(
    spec: &mut etcharion_ops::PanelSpec,
    choice: FrameAttachment,
) -> Option<&'static str> {
    spec.attachment = choice;
    if !matches!(choice, FrameAttachment::VCut | FrameAttachment::Mixed)
        || !spec.inner_rails.enabled()
    {
        return None;
    }
    spec.inner_rails = InnerRails::None;
    Some("status-inner-rails-cleared")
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

/// One step's header: the number, the title, the done mark, the summary.
///
/// The number stays the number after a build. A tick used to replace it, and at
/// this size it read as a green square: the owner lost the only thing that said
/// which step the card was. "Done" is the badge's colour and the small tick
/// after the title, both of which sit beside the number.
fn step_header(
    ui: &mut egui::Ui,
    theme: Theme,
    number: usize,
    title: &str,
    summary: &str,
    done: bool,
    open: bool,
) -> egui::Response {
    ui.horizontal(|ui| {
        let (rect, _) = ui.allocate_exact_size(egui::vec2(18.0, 18.0), egui::Sense::hover());
        let painter = ui.painter();
        painter.circle_filled(rect.center(), 9.0, badge_fill(theme, done));
        painter.circle_stroke(rect.center(), 9.0, badge_line(theme, done));
        painter.text(
            rect.center(),
            egui::Align2::CENTER_CENTER,
            format!("{number}"),
            egui::FontId::proportional(9.5),
            if done {
                theme.ok()
            } else {
                theme.accent_strong()
            },
        );
        ui.label(egui::RichText::new(title).size(11.0).color(theme.text()));
        if done {
            ui.label(egui::RichText::new("✓").size(9.0).color(theme.ok()));
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            step_caret(ui, open, theme.text_tertiary());
            ui.label(
                egui::RichText::new(summary)
                    .size(9.0)
                    .monospace()
                    .color(theme.text_tertiary()),
            );
        });
    })
    .response
}

/// The badge of a step that has not been built: the accent, like its title.
fn badge_fill(theme: Theme, done: bool) -> egui::Color32 {
    if done {
        theme.ok_soft()
    } else {
        theme.accent_soft()
    }
}

/// The badge's ring; a built step's is green.
fn badge_line(theme: Theme, done: bool) -> egui::Stroke {
    if done {
        egui::Stroke::new(1.0, theme.ok())
    } else {
        egui::Stroke::new(1.0, theme.accent_line())
    }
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

/// Which answer the Reset question got.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
enum ResetAnswer {
    /// Throw the specification and the built panel away.
    Reset,
    /// Leave everything as it was.
    Cancel,
}

/// The Reset question: the sentence on its own line, the answers under it.
///
/// The sentence used to share one row with both buttons, so at the panel's
/// width the second button ran past its edge and could not be clicked. The
/// sentence wraps above them, and the answers sit on a row of their own,
/// right-aligned, which fits whatever width the panel has.
fn reset_question(ui: &mut egui::Ui, localizer: &Localizer, theme: Theme) -> Option<ResetAnswer> {
    ui.label(
        egui::RichText::new(localizer.tr("panel-reset-confirm"))
            .size(10.0)
            .color(theme.warn()),
    );
    ui.add_space(2.0);
    let mut answer = None;
    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
        // Right to left: the first added is the rightmost button.
        if ui.small_button(localizer.tr("cancel")).clicked() {
            answer = Some(ResetAnswer::Cancel);
        }
        if ui.small_button(localizer.tr("action-reset")).clicked() {
            answer = Some(ResetAnswer::Reset);
        }
    });
    answer
}

#[cfg(test)]
#[path = "settings_tests.rs"]
mod tests;
