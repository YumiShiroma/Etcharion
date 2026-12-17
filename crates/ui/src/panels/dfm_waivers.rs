//! DFM waiver chrome: the header counts, the rule prompt and the finding card.
//!
//! A waiver is a decision about one board, so every control here writes the
//! session's waiver list and the book beside the layout in the same action. The
//! panel stays in `modes`; this module is only what the waiver flow draws.

use crate::*;

impl Shell {
    /// The header line and the controls that act on every waiver.
    ///
    /// The counts are already error, warning and info without the waived rows;
    /// `waived` is the number of places those rows stood for, so the line reads
    /// `49 errors · 429 warnings · 216 waived` rather than hiding either side.
    pub(crate) fn dfm_waiver_header(&mut self, ui: &mut egui::Ui) {
        let waived = self
            .dfm
            .as_ref()
            .map_or(0, etcharion_dfm::Report::waived_instances);
        if waived == 0 {
            return;
        }
        let mut clear = false;
        ui.horizontal(|ui| {
            if self.ui.dfm.clear_confirm {
                ui.label(
                    egui::RichText::new(self.localizer.tr("dfm-clear-waivers-confirm")).size(10.5),
                );
                if ui
                    .add(
                        egui::Button::new(
                            egui::RichText::new(self.localizer.tr("dfm-clear-waivers")).size(10.5),
                        )
                        .frame(false),
                    )
                    .clicked()
                {
                    clear = true;
                }
                if ui
                    .add(
                        egui::Button::new(
                            egui::RichText::new(self.localizer.tr("cancel")).size(10.5),
                        )
                        .frame(false),
                    )
                    .clicked()
                {
                    self.ui.dfm.clear_confirm = false;
                }
            } else if ui
                .add(
                    egui::Button::new(
                        egui::RichText::new(self.localizer.tr("dfm-clear-waivers")).size(10.5),
                    )
                    .frame(false),
                )
                .clicked()
            {
                self.ui.dfm.clear_confirm = true;
            }
        });
        if clear {
            self.clear_waivers();
        }
    }

    /// Waive the selected finding, with a reason, and keep it out of the counts.
    /// The card footer: walk the rule's spots, then waive or show all layers.
    pub(crate) fn finding_walk_row(
        &mut self,
        ui: &mut egui::Ui,
        index: usize,
        waived: bool,
    ) -> bool {
        let mut open_reason = false;

        let located = self.ui.dfm.locate.is_some();
        let spots = self
            .dfm
            .as_ref()
            .and_then(|report| report.findings.get(index))
            .map_or(0, |finding| finding.sites.len());
        ui.horizontal(|ui| {
            if located {
                for (icon, delta, key) in [
                    (crate::fonts::ICON_CHEVRON_LEFT, -1, "dfm-prev"),
                    (crate::fonts::ICON_CHEVRON_RIGHT, 1, "dfm-next"),
                ] {
                    if ui
                        .add(egui::Button::new(egui::RichText::new(icon).size(10.5)).frame(false))
                        .on_hover_text(self.localizer.tr(key))
                        .clicked()
                        && !self.step_site(delta)
                    {
                        self.step_finding(delta);
                    }
                }
                // Inside a rule the counter is its spots; with one spot it is
                // the rule's place in the filtered list.
                let (at, total) = if spots > 1 {
                    (self.ui.dfm.site + 1, spots)
                } else {
                    let list = self.filtered_findings();
                    let at = list
                        .iter()
                        .position(|other| Some(*other) == self.ui.dfm.locate)
                        .map_or(0, |at| at + 1);
                    (at, list.len())
                };
                ui.label(
                    egui::RichText::new(format!("{at}/{total}"))
                        .size(10.5)
                        .monospace()
                        .color(self.theme.text_tertiary()),
                );
            } else if ui
                .add(egui::Button::new(
                    egui::RichText::new(self.localizer.tr("dfm-go-to")).size(11.0),
                ))
                .clicked()
            {
                self.locate_finding(index);
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if located && ui.button(self.localizer.tr("dfm-show-all")).clicked() {
                    self.leave_locate();
                }
                if waived {
                    ui.label(
                        egui::RichText::new(self.localizer.tr("dfm-waived"))
                            .size(10.5)
                            .color(self.theme.ok()),
                    );
                } else if !self.ui.dfm.waiver_open
                    && ui.button(self.localizer.tr("dfm-waive")).clicked()
                {
                    open_reason = true;
                }
            });
        });
        open_reason
    }

    /// The reason prompt for a rule-wide waiver.
    ///
    /// The same field as the per-finding waiver, because the question is the
    /// same: why is this accepted. Applying stores one entry, not one per
    /// finding.
    pub(crate) fn dfm_bulk_waiver_controls(&mut self, ui: &mut egui::Ui) {
        let Some((rule, layer)) = self.ui.dfm.bulk_target.clone() else {
            return;
        };
        let prompt = match &layer {
            Some(layer) => self.localizer.tr_args(
                "dfm-waive-rule-prompt-layer",
                &[("rule", rule.clone()), ("layer", layer.clone())],
            ),
            None => self
                .localizer
                .tr_args("dfm-waive-rule-prompt-all", &[("rule", rule.clone())]),
        };
        ui.label(
            egui::RichText::new(prompt)
                .size(10.5)
                .color(self.theme.text_secondary()),
        );
        ui.label(self.localizer.tr("dfm-waiver-reason"));
        ui.add(
            egui::TextEdit::singleline(&mut self.ui.dfm.waiver_reason).desired_width(f32::INFINITY),
        );
        let mut apply = false;
        let mut cancel = false;
        ui.horizontal(|ui| {
            apply = ui.button(self.localizer.tr("dfm-waive-apply")).clicked();
            cancel = ui.button(self.localizer.tr("cancel")).clicked();
        });
        if cancel {
            self.ui.dfm.bulk_target = None;
            self.ui.dfm.waiver_reason.clear();
            return;
        }
        if apply {
            let count = self.ui.dfm.bulk_count;
            let reason = self.ui.dfm.waiver_reason.clone();
            self.waive_rule(&rule, layer.as_deref(), count, reason);
        }
    }

    /// The selected finding's waiver footer.
    pub(crate) fn dfm_waiver_controls(&mut self, ui: &mut egui::Ui) {
        let Some(index) = self.ui.dfm.selected else {
            return;
        };
        let Some(finding) = self
            .dfm
            .as_ref()
            .and_then(|report| report.findings.get(index))
            .cloned()
        else {
            return;
        };
        let waived = self
            .dfm
            .as_ref()
            .is_some_and(|report| report.is_waived(index));
        let open_reason = self.finding_walk_row(ui, index, waived);
        if self.ui.dfm.locate.is_some() {
            ui.label(
                egui::RichText::new(self.localizer.tr("dfm-only-layer"))
                    .size(10.5)
                    .color(self.theme.text_tertiary()),
            );
        }
        if open_reason {
            self.ui.dfm.waiver_open = true;
            self.ui.dfm.waiver_reason.clear();
        }
        if waived || !self.ui.dfm.waiver_open {
            return;
        }
        ui.label(self.localizer.tr("dfm-waiver-reason"));
        ui.add(
            egui::TextEdit::singleline(&mut self.ui.dfm.waiver_reason).desired_width(f32::INFINITY),
        );
        let mut apply = false;
        let mut cancel = false;
        ui.horizontal(|ui| {
            apply = ui.button(self.localizer.tr("dfm-waive-apply")).clicked();
            cancel = ui.button(self.localizer.tr("cancel")).clicked();
        });
        if cancel {
            self.ui.dfm.waiver_open = false;
            return;
        }
        if apply {
            let profile = self
                .dfm
                .as_ref()
                .map_or_else(String::new, |report| report.profile.clone());
            let waiver = etcharion_dfm::Waiver {
                rule: finding.rule.clone(),
                layer: (!finding.layer.is_empty()).then(|| finding.layer.clone()),
                position_mm: Some([
                    Nm::new(finding.position_nm[0]).to_mm(),
                    Nm::new(finding.position_nm[1]).to_mm(),
                ]),
                profile: Some(profile),
                reason: Some(self.ui.dfm.waiver_reason.trim().to_owned()),
                created: Some(crate::now_secs()),
                count_at_time: Some(finding.count),
            };
            self.ui.dfm.waivers.push(waiver.clone());
            let signature = self.ui.dfm.signature.clone();
            let write = self.ui.waiver_book.record(&signature, waiver.clone());
            if let Some(report) = &mut self.dfm {
                report.apply_waivers(&[waiver]);
            }
            self.ui.dfm.waiver_open = false;
            self.ui.dfm.waiver_reason.clear();
            self.saved = Some(self.localizer.tr("dfm-waived"));
            self.report_write(write);
        }
    }
}
