//! The inspector and its per-mode bodies.

use crate::*;

/// Issues one Stencil Info panel lists before the "+N more" line.
///
/// The panel has one scroll surface: a nested scroll list inside the outer
/// inspector scroll captured the wheel and hid the selected object's fields
/// below it. A short bounded list keeps the summary, issues and selection in
/// one vertical flow.
pub(crate) const STENCIL_ISSUE_ROWS: usize = 8;

/// The issues shown and the count left off the list.
fn visible_stencil_issues(
    issues: &[etcharion_ops::StencilIssue],
) -> (&[etcharion_ops::StencilIssue], usize) {
    let shown = issues.len().min(STENCIL_ISSUE_ROWS);
    (&issues[..shown], issues.len() - shown)
}

/// The Stencil paste summary, its issues and the clicked issue, if any.
///
/// Kept free of `Shell` so a Kittest probe can lay the real body out inside
/// the inspector while no shell or GPU exists.
pub(crate) fn stencil_summary_body(
    ui: &mut egui::Ui,
    theme: &Theme,
    localizer: &Localizer,
    summary: &etcharion_ops::StencilSummary,
) -> Option<Point> {
    let ratio = summary.min_area_ratio;
    let colour = if ratio < etcharion_ops::MIN_AREA_RATIO {
        theme.warn()
    } else {
        theme.ok()
    };
    inspector_hero_card(
        ui,
        theme,
        &format!(
            "{} {}",
            summary.pads,
            localizer.tr_count("unit-pad", summary.pads as i64)
        ),
        &format!(
            "{} {} · {:.2}",
            summary.layers,
            localizer.tr_count("unit-layer", summary.layers as i64),
            ratio
        ),
        &[(
            if summary.below_area > 0 || summary.below_aspect > 0 {
                format!(
                    "{}: {}",
                    localizer.tr("panel-below-count"),
                    summary.issues.len()
                )
            } else {
                "OK".to_owned()
            },
            colour,
        )],
    );
    egui::Grid::new("stencil-summary")
        .num_columns(2)
        .spacing([8.0, 3.0])
        .show(ui, |ui| {
            ui.label(localizer.tr("panel-min-area"));
            ui.label(format!("{:.2}", summary.min_area_ratio));
            ui.end_row();
            ui.label(localizer.tr("panel-below-area"));
            ui.label(format!("{}", summary.below_area));
            ui.end_row();
            ui.label(localizer.tr("panel-below-aspect"));
            ui.label(format!("{}", summary.below_aspect));
            ui.end_row();
        });
    let mut clicked = None;
    if !summary.issues.is_empty() {
        ui.add_space(4.0);
        ui.separator();
        let title = format!(
            "{} ({})",
            localizer.tr("stencil-paste-below"),
            summary.issues.len()
        );
        egui::CollapsingHeader::new(egui::RichText::new(title).size(10.5).color(theme.warn()))
            .id_salt("stencil-issues")
            .default_open(false)
            .show(ui, |ui| {
                let (visible, more) = visible_stencil_issues(&summary.issues);
                for issue in visible {
                    let text = format!(
                        "{:.2} area · {:.2} aspect · {:.1}, {:.1}",
                        issue.area_ratio,
                        issue.aspect_ratio,
                        issue.point.x.to_mm(),
                        issue.point.y.to_mm()
                    );
                    if ui.selectable_label(false, text).clicked() {
                        clicked = Some(issue.point);
                    }
                }
                if more > 0 {
                    ui.label(
                        egui::RichText::new(
                            localizer.tr_args("stencil-paste-more", &[("count", more.to_string())]),
                        )
                        .size(10.5)
                        .color(theme.text_tertiary()),
                    );
                }
            });
    }
    clicked
}

/// The top card of the inspector: identity, context and state badges.
pub(crate) fn inspector_hero_card(
    ui: &mut egui::Ui,
    theme: &Theme,
    title: &str,
    subtitle: &str,
    badges: &[(String, egui::Color32)],
) {
    egui::Frame::NONE
        .fill(theme.field())
        .stroke(egui::Stroke::new(1.0, theme.panel_stroke()))
        .corner_radius(egui::CornerRadius::same(6))
        .inner_margin(egui::Margin::same(10))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                let (rect, _) =
                    ui.allocate_exact_size(egui::vec2(34.0, 34.0), egui::Sense::hover());
                ui.painter()
                    .rect_filled(rect, egui::CornerRadius::same(6), theme.accent_soft());
                ui.painter().rect_stroke(
                    rect,
                    egui::CornerRadius::same(6),
                    egui::Stroke::new(1.0, theme.accent_line()),
                    egui::StrokeKind::Inside,
                );
                ui.painter().circle_stroke(
                    rect.center(),
                    9.0,
                    egui::Stroke::new(1.2, theme.accent()),
                );
                ui.painter()
                    .circle_filled(rect.center(), 2.5, theme.accent());
                ui.add_space(4.0);
                ui.vertical(|ui| {
                    ui.add(
                        egui::Label::new(
                            egui::RichText::new(title)
                                .size(16.0)
                                .strong()
                                .color(theme.text()),
                        )
                        .truncate(),
                    );
                    ui.add(
                        egui::Label::new(
                            egui::RichText::new(subtitle)
                                .size(11.0)
                                .color(theme.text_tertiary()),
                        )
                        .truncate(),
                    );
                    inspector_badges(ui, badges);
                });
            });
        });
    ui.add_space(6.0);
}

/// State badges under the hero title.
fn inspector_badges(ui: &mut egui::Ui, badges: &[(String, egui::Color32)]) {
    if badges.is_empty() {
        return;
    }
    ui.horizontal(|ui| {
        for (text, colour) in badges {
            egui::Frame::NONE
                .fill(colour.gamma_multiply(0.16))
                .corner_radius(egui::CornerRadius::same(3))
                .inner_margin(egui::Margin::symmetric(5, 1))
                .show(ui, |ui| {
                    ui.label(egui::RichText::new(text).size(10.5).color(*colour));
                });
        }
    });
}

/// Draws one striped field row; shared with the inspector layout probe.
pub(crate) fn inspector_field_row(
    ui: &mut egui::Ui,
    theme: &Theme,
    index: usize,
    label: &str,
    value: &str,
    selected: bool,
) -> egui::Response {
    let height = 19.0;
    let (rect, response) = ui.allocate_exact_size(
        egui::vec2(ui.available_width(), height),
        egui::Sense::click(),
    );
    if selected {
        ui.painter().rect_filled(rect, 0.0, theme.accent_soft());
    } else if index % 2 == 1 || response.hovered() {
        ui.painter().rect_filled(rect, 0.0, theme.field());
    }
    let padding = 6.0;
    ui.painter().text(
        egui::pos2(rect.left() + padding, rect.center().y),
        egui::Align2::LEFT_CENTER,
        label,
        egui::FontId::proportional(10.5),
        theme.text_tertiary(),
    );
    ui.painter().text(
        egui::pos2(rect.right() - padding, rect.center().y),
        egui::Align2::RIGHT_CENTER,
        value,
        egui::FontId::monospace(11.5),
        theme.text(),
    );
    response
}

impl Shell {
    /// Right-hand top: what is selected, or what the mode is about.
    pub(crate) fn inspector_panel(&mut self, ui: &mut egui::Ui) {
        self.panel_header(
            ui,
            match self.mode {
                Mode::Cam => "panel-info-selected",
                Mode::Dfm => "dfm-checklist",
                _ => "panel-inspector",
            },
            &self.localizer.tr(self.mode.key()).to_uppercase(),
        );
        // The third panel carries the measurement in every mode that has the
        // tool: a distance is read next to the object, not in a status strip.
        self.measure_readout(ui);

        // The mode's own panel comes first. A library row picked in the Parts
        // window or kept by the aperture editor used to be checked before the
        // DFM checklist and the Stencil and Panel summaries, so it replaced
        // them in every mode and never went away; a row of the library is a
        // CAM affordance, and only CAM and the two manufacturing summaries
        // show it at all.
        if matches!(self.mode, Mode::Dfm) {
            // The checklist pins its card to the bottom of the panel, so it
            // draws the card itself instead of stacking it in the scroll.
            self.dfm_checklist(ui);
            return;
        }
        // Stencil puts what the paste build produced above the object the
        // pointer picked: the sheet is what the technician asked about, and
        // the pad under it is the follow-up question. Panel has no such card:
        // its build numbers live in the Panelize panel, and Info reads like
        // CAM and Stencil there.
        if self.mode == Mode::Stencil {
            self.stencil_inspector(ui);
        }
        if self.editors.component_selection.is_some() {
            self.component_inspector(ui);
            return;
        }
        if self.editors.library_selection.is_some() {
            self.library_inspector(ui);
            return;
        }
        self.cam_inspector(ui);
    }

    /// Component details and pins.
    ///
    /// The part reads as an object: the same rows as a region, no hero card and
    /// no side chip. The pin list is a disclosure under the `Pins` row.
    fn component_inspector(&mut self, ui: &mut egui::Ui) {
        let Some(index) = self.editors.component_selection else {
            return;
        };
        let Some(component) = self.board.components.get(index) else {
            return;
        };
        let origin = crate::origins_ui::datum(self.mode, self.board.origins);
        let origin = [origin.x.to_mm() as f32, origin.y.to_mm() as f32];
        // The same centroid the table and the report read.
        let centroid = component.centroid();
        let [x, y] = crate::oriented::relative(
            [centroid.x.to_mm() as f32, centroid.y.to_mm() as f32],
            origin,
        );
        let rows = crate::info_rows::part_rows(
            &self.localizer,
            &crate::info_rows::PartFacts {
                reference: &component.reference,
                value: &component.value,
                footprint: &component.footprint,
                side: component.side,
                at: Some((x, y)),
                rotation: component.rotation.get(),
                pins: component.pins.len(),
            },
        );
        // `Pins` closes the list: the rows above it are the summary, and the
        // row itself opens the pins instead of being copied.
        let Some((pins_row, summary)) = rows.split_last() else {
            return;
        };
        let pairs = summary
            .iter()
            .map(|row| (row.label(&self.localizer), row.value.as_str()));
        self.field_grid(ui, pairs);

        let open = self.editors.pins_open == Some(index);
        let marker = if open {
            crate::fonts::ICON_CHEVRON_DOWN
        } else {
            crate::fonts::ICON_CHEVRON_RIGHT
        };
        let label = pins_row.label(&self.localizer);
        let value = format!("{} {marker}", pins_row.value);
        if self
            .field_row(ui, summary.len(), &label, &value, false)
            .clicked()
        {
            self.editors.pins_open = if open { None } else { Some(index) };
        }
        let open = self.editors.pins_open == Some(index);
        if !open {
            return;
        }

        let mut clicked_pin = None;
        if let Some(component) = self.board.components.get(index) {
            for (pin_index, pin) in component.pins.iter().enumerate() {
                let selected = self.editors.selected_pin == Some(pin_index);
                let net = pin.net.as_deref().unwrap_or("—");
                let response = self.field_row(
                    ui,
                    summary.len() + 1 + pin_index,
                    &pin.number,
                    net,
                    selected,
                );
                if response.clicked() {
                    clicked_pin = Some(pin_index);
                }
            }
        }
        if let Some(pin_index) = clicked_pin {
            self.editors.selected_pin = Some(pin_index);
        }
        if let Some(pin_index) = self.editors.selected_pin {
            pin_net_field(
                ui,
                self.theme,
                &self.localizer,
                &mut self.board,
                index,
                pin_index,
            );
        }
    }

    /// A library item carried by the project.
    fn library_inspector(&mut self, ui: &mut egui::Ui) {
        if let Some(id) = self.editors.library_selection.clone()
            && let Some(item) = self.board.library.get(&id)
        {
            self.inspector_hero(
                ui,
                &item.name,
                &format!("{:?} · {}", item.kind, item.id),
                &[],
            );
            let pads = item
                .payload
                .get("pads")
                .and_then(serde_json::Value::as_array)
                .map_or(0, Vec::len);
            let shape = item
                .payload
                .get("shape")
                .and_then(serde_json::Value::as_str)
                .unwrap_or("—")
                .to_owned();
            egui::Grid::new("library-props")
                .num_columns(2)
                .spacing([8.0, 3.0])
                .show(ui, |ui| {
                    ui.label(self.localizer.tr("panel-kind"));
                    ui.label(format!("{:?}", item.kind));
                    ui.end_row();
                    if pads > 0 {
                        ui.label(self.localizer.tr("panel-pads"));
                        ui.label(format!("{pads}"));
                        ui.end_row();
                    } else {
                        ui.label(self.localizer.tr("aperture-shape"));
                        ui.label(shape);
                        ui.end_row();
                    }
                });
            ui.add_space(4.0);
            let label = self.localizer.tr("action-place");
            if ui.button(label).clicked() {
                let choice = self.editors.library_selection.clone();
                self.arm_library_place(choice, "library-place-needs-item");
            }
        }
    }

    /// Stencil generation summary, above the object the pointer picked.
    fn stencil_inspector(&mut self, ui: &mut egui::Ui) {
        if self.mode != Mode::Stencil {
            return;
        }
        let clicked =
            self.editors.stencil.as_ref().and_then(|summary| {
                stencil_summary_body(ui, &self.theme, &self.localizer, summary)
            });
        if let Some(point) = clicked {
            self.focus_point(point);
        }
    }

    /// One DFM finding.
    pub(crate) fn finding_inspector(&mut self, ui: &mut egui::Ui) {
        if matches!(self.mode, Mode::Dfm)
            && let Some(finding) = self
                .dfm
                .as_ref()
                .and_then(|report| report.findings.get(self.ui.dfm.selected.unwrap_or(0)))
        {
            let colour = match finding.severity {
                etcharion_dfm::Severity::Error => self.theme.danger(),
                etcharion_dfm::Severity::Warning => self.theme.warn(),
                etcharion_dfm::Severity::Info => self.theme.text_secondary(),
            };
            self.inspector_hero(
                ui,
                &finding.rule,
                &format!(
                    "{} · {:.4} / {:.4} mm",
                    if finding.layer.is_empty() {
                        "—"
                    } else {
                        &finding.layer
                    },
                    Nm::new(finding.measured_nm).to_mm(),
                    Nm::new(finding.limit_nm).to_mm()
                ),
                &[(format!("{:?}", finding.severity), colour)],
            );
            egui::Grid::new("finding-grid")
                .num_columns(2)
                .spacing([8.0, 2.0])
                .show(ui, |ui| {
                    ui.label(self.localizer.tr("panel-rule"));
                    ui.label(&finding.rule);
                    ui.end_row();
                    ui.label(self.localizer.tr("panel-layer"));
                    ui.label(if finding.layer.is_empty() {
                        "—"
                    } else {
                        &finding.layer
                    });
                    ui.end_row();
                    ui.label(self.localizer.tr("panel-measured"));
                    ui.label(format!("{:.4} mm", Nm::new(finding.measured_nm).to_mm()));
                    ui.end_row();
                    ui.label(self.localizer.tr("panel-limit"));
                    ui.label(format!("{:.4} mm", Nm::new(finding.limit_nm).to_mm()));
                    ui.end_row();
                });
            let site = crate::object_marks::focus_site(finding, self.ui.dfm.site);
            self.finding_card_body(ui, finding, &site);
            ui.separator();
            ui.label(&finding.message);
            ui.add_space(4.0);
            let limit = finding.limit_nm.max(1) as f32;
            let measured = finding.measured_nm as f32;
            ui.add(
                egui::ProgressBar::new((measured / limit).clamp(0.0, 2.0))
                    .text(format!(
                        "{:.3} / {:.3} mm",
                        Nm::new(finding.measured_nm).to_mm(),
                        Nm::new(finding.limit_nm).to_mm()
                    ))
                    .fill(colour)
                    .desired_width(ui.available_width()),
            );
        }
    }

    /// What the inspector says when nothing is selected, in the same table the
    /// selected object uses.
    fn empty_inspector(&mut self, ui: &mut egui::Ui) {
        // The same field table the selected object uses, so the panel reads
        // the same whether something is selected or not.
        let mut rows = vec![
            (
                self.localizer.tr("panel-layers"),
                format!("{}", self.layers.len()),
            ),
            (
                self.localizer.tr("tab-findings"),
                match &self.dfm {
                    Some(report) => format!("{}", report.findings.len()),
                    None => "—".to_owned(),
                },
            ),
            (
                self.localizer.tr("panel-netlist"),
                match self.nets {
                    Some(nets) => format!("{nets}"),
                    None => "—".to_owned(),
                },
            ),
            (
                self.localizer.tr("parts-title"),
                format!("{}", self.board.components.len()),
            ),
        ];
        self.board_sizes.refresh(&self.board);
        rows.extend(self.board_sizes.rows(
            self.units_mil,
            &self.localizer.tr("panel-board"),
            &self.localizer.tr("panel-drawing"),
        ));
        self.field_grid(
            ui,
            rows.iter()
                .map(|(label, value)| (label.as_str(), value.as_str())),
        );
    }

    /// CAM selection, the empty summary and film compensation.
    fn cam_inspector(&mut self, ui: &mut egui::Ui) {
        let selected = self.selection.is_some_and(|hit| {
            self.board
                .layers
                .get(hit.layer)
                .is_some_and(|layer| layer.objects.get(hit.object).is_some())
        });
        if selected {
            self.selected_object_panel(ui);
        } else {
            self.empty_inspector(ui);
        }
    }

    /// The top card of the inspector: identity, context and state badges.
    pub(crate) fn inspector_hero(
        &self,
        ui: &mut egui::Ui,
        title: &str,
        subtitle: &str,
        badges: &[(String, egui::Color32)],
    ) {
        inspector_hero_card(ui, &self.theme, title, subtitle, badges);
    }
}

/// Draws the selected pin's net field without holding a mutable board.
///
/// The field reads a cloned pin, so an idle frame only takes `Deref`; a typed
/// net goes back through [`SharedBoard::edit_component`], which leaves the
/// revision alone, because a net name is a component field and not geometry.
fn pin_net_field(
    ui: &mut egui::Ui,
    theme: Theme,
    localizer: &Localizer,
    board: &mut crate::shared::SharedBoard,
    index: usize,
    pin_index: usize,
) {
    let Some(pin) = board
        .components
        .get(index)
        .and_then(|component| component.pins.get(pin_index))
        .cloned()
    else {
        return;
    };
    let before = pin.net.clone();
    let mut draft = pin;
    crate::properties::pin_net_editor(ui, theme, localizer, &mut draft);
    if draft.net != before {
        board.edit_component(index, |component| {
            if let Some(pin) = component.pins.get_mut(pin_index) {
                pin.net.clone_from(&draft.net);
            }
        });
    }
}

/// The Board and Drawing sizes of the empty inspector, measured once per board.
///
/// The panel is drawn on every frame, and the two answers are the whole board:
/// `Board::drawing_bounds` asks every object of every layer for its box, which
/// is 38 063 objects and 4.6 ms of a 33 ms frame on board-A. The sizes
/// describe the board, not the camera or the selection, so they are kept by
/// identity and revision exactly as the dock rows are; a pan or a zoom measures
/// nothing and an edit measures the new board once.
#[derive(Default)]
pub(crate) struct BoardSizes {
    /// Identity and revision the sizes were measured on.
    key: Option<(usize, u64)>,
    /// The outline's box, the job's cut size.
    border: Option<etcharion_model::BBox>,
    /// The box of everything drawn.
    drawing: Option<etcharion_model::BBox>,
    /// Measurements made by the last [`refresh`](Self::refresh), for the test.
    pub(crate) measured: usize,
}

impl BoardSizes {
    /// Measures the board when its key moved, and does nothing when it did not.
    pub(crate) fn refresh(&mut self, board: &crate::shared::SharedBoard) {
        let key = (board.identity(), board.revision());
        self.measured = 0;
        if self.key == Some(key) {
            return;
        }
        self.measured = 1;
        self.border = board.outline_bounds();
        self.drawing = board.drawing_bounds();
        self.key = Some(key);
    }

    /// The rows for the measured board, formatted in the unit in force.
    pub(crate) fn rows(
        &self,
        units_mil: bool,
        board_label: &str,
        drawing_label: &str,
    ) -> Vec<(String, String)> {
        size_rows(
            self.border,
            self.drawing,
            units_mil,
            board_label,
            drawing_label,
        )
    }
}

/// The Board and Drawing rows for the empty inspector.
///
/// The board is the outline's size, the drawing is everything drawn. A board
/// without an outline reads as its drawing, an empty board has neither, and a
/// drawing that prints the same as its outline is one row rather than two
/// identical ones.
fn size_rows(
    border: Option<etcharion_model::BBox>,
    drawing: Option<etcharion_model::BBox>,
    units_mil: bool,
    board_label: &str,
    drawing_label: &str,
) -> Vec<(String, String)> {
    let border = border.map(|bounds| size_text(bounds, units_mil));
    let drawing = drawing.map(|bounds| size_text(bounds, units_mil));
    let mut rows = Vec::new();
    if let Some(text) = &border {
        rows.push((board_label.to_owned(), text.clone()));
    }
    if let Some(text) = drawing
        && border.as_deref() != Some(text.as_str())
    {
        rows.push((drawing_label.to_owned(), text));
    }
    rows
}

/// A width by height pair in the unit the interface reads.
fn size_text(bounds: etcharion_model::BBox, units_mil: bool) -> String {
    let scale = crate::unit_scale(units_mil);
    let unit = if units_mil { "mil" } else { "mm" };
    format!(
        "{:.3} × {:.3} {unit}",
        bounds.width().to_mm() * scale,
        bounds.height().to_mm() * scale
    )
}

#[cfg(test)]
#[path = "inspector_tests.rs"]
mod tests;
