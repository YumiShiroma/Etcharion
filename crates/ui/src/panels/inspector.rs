//! The inspector and its per-mode bodies.

use crate::object_marks::nearby_line;
use crate::*;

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

        if self.editors.component_selection.is_some() {
            self.component_inspector(ui);
            return;
        }
        if self.editors.library_selection.is_some() {
            self.library_inspector(ui);
            return;
        }
        if matches!(self.mode, Mode::Dfm) {
            // The checklist pins its card to the bottom of the panel, so it
            // draws the card itself instead of stacking it in the scroll.
            self.dfm_checklist(ui);
            return;
        }
        // Panel and Stencil put what the mode produced above the object the
        // pointer picked: the sheet is what the technician asked about, and the
        // pad under it is the follow-up question.
        if self.mode == Mode::Stencil {
            self.stencil_inspector(ui);
        }
        if self.mode == Mode::Panelize {
            self.panel_inspector(ui);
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
        let origin = self.board.origins.space();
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
            .map(|row| (row.label(&self.localizer), row.value.clone()))
            .collect::<Vec<_>>();
        self.field_grid(ui, &pairs);

        let open = self.editors.pins_open == Some(index);
        let marker = if open { "▾" } else { "▸" };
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
            if ui.button(self.localizer.tr("action-apply")).clicked() {
                self.apply_library_item();
            }
        }
    }

    /// Stencil generation summary, above the object the pointer picked.
    fn stencil_inspector(&mut self, ui: &mut egui::Ui) {
        if self.mode == Mode::Stencil
            && let Some(summary) = &self.editors.stencil
        {
            let ratio = summary.min_area_ratio;
            let colour = if ratio < etcharion_ops::MIN_AREA_RATIO {
                self.theme.warn()
            } else {
                self.theme.ok()
            };
            self.inspector_hero(
                ui,
                &format!(
                    "{} {}",
                    summary.pads,
                    self.localizer.tr_count("unit-pad", summary.pads as i64)
                ),
                &format!(
                    "{} {} · {:.2}",
                    summary.layers,
                    self.localizer.tr_count("unit-layer", summary.layers as i64),
                    ratio
                ),
                &[(
                    if summary.below_area > 0 || summary.below_aspect > 0 {
                        format!(
                            "{}: {}",
                            self.localizer.tr("panel-below-count"),
                            summary.below_area + summary.below_aspect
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
                    ui.label(self.localizer.tr("panel-min-area"));
                    ui.label(format!("{:.2}", summary.min_area_ratio));
                    ui.end_row();
                    ui.label(self.localizer.tr("panel-below-area"));
                    ui.label(format!("{}", summary.below_area));
                    ui.end_row();
                    ui.label(self.localizer.tr("panel-below-aspect"));
                    ui.label(format!("{}", summary.below_aspect));
                    ui.end_row();
                });
            ui.add_space(4.0);
            ui.separator();
        }
        let issues = self
            .editors
            .stencil
            .as_ref()
            .map(|summary| summary.issues.clone())
            .unwrap_or_default();
        if issues.is_empty() {
            return;
        }
        ui.label(
            egui::RichText::new(self.localizer.tr("stencil-paste-below"))
                .size(9.5)
                .color(self.theme.warn()),
        );
        egui::ScrollArea::vertical()
            .id_salt("stencil-issues")
            .max_height(180.0)
            .show(ui, |ui| {
                for issue in &issues {
                    let text = format!(
                        "{:.2} area · {:.2} aspect · {:.1}, {:.1}",
                        issue.area_ratio,
                        issue.aspect_ratio,
                        issue.point.x.to_mm(),
                        issue.point.y.to_mm()
                    );
                    if ui.selectable_label(false, text).clicked() {
                        self.focus_point(issue.point);
                    }
                }
            });
    }

    /// Panelization summary.
    fn panel_inspector(&mut self, ui: &mut egui::Ui) {
        if matches!(self.mode, Mode::Panelize)
            && let Some(summary) = self.editors.panel_build.summary
        {
            self.inspector_hero(
                ui,
                &self.localizer.tr("stage-panel"),
                &format!(
                    "{} × {} · {:.1} × {:.1} mm",
                    self.editors.panel_spec.columns,
                    self.editors.panel_spec.rows,
                    Nm::new(summary.width_nm).to_mm(),
                    Nm::new(summary.height_nm).to_mm()
                ),
                &[(
                    format!(
                        "{} {}",
                        summary.instances,
                        self.localizer.tr("panel-instances")
                    ),
                    self.theme.ok(),
                )],
            );
            egui::Grid::new("panel-summary")
                .num_columns(2)
                .spacing([8.0, 2.0])
                .show(ui, |ui| {
                    ui.label(self.localizer.tr("panel-instances"));
                    ui.label(format!("{}", summary.instances));
                    ui.end_row();
                    ui.label(self.localizer.tr("panel-fiducial"));
                    ui.label(format!("{}", summary.fiducials));
                    ui.end_row();
                    ui.label(self.localizer.tr("panel-fiducial-pads"));
                    ui.label(format!("{}", summary.fiducial_pads));
                    ui.end_row();
                    match self.editors.panel_spec.attachment {
                        etcharion_ops::FrameAttachment::VCut => {
                            ui.label(self.localizer.tr("panel-vcut"));
                            ui.label(format!("{}", summary.seams));
                        }
                        etcharion_ops::FrameAttachment::Tabs => {
                            ui.label(self.localizer.tr("panel-tabs"));
                            ui.label(format!("{}", summary.tabs));
                        }
                        etcharion_ops::FrameAttachment::Mixed => {
                            ui.label(self.localizer.tr("panel-vcut-tabs"));
                            ui.label(format!("{} · {}", summary.seams, summary.tabs));
                        }
                    }
                    ui.end_row();
                    ui.label(self.localizer.tr("panel-size"));
                    ui.label(format!(
                        "{:.2} × {:.2} mm",
                        Nm::new(summary.width_nm).to_mm(),
                        Nm::new(summary.height_nm).to_mm()
                    ));
                    ui.end_row();
                    if summary.boxed > 0 {
                        ui.label(self.localizer.tr("panel-boxed"));
                        ui.label(format!(
                            "{} · {}",
                            summary.boxed,
                            self.localizer.tr("panel-boxed-hint")
                        ));
                        ui.end_row();
                    }
                });
        }
    }

    /// One DFM finding.
    pub(crate) fn finding_inspector(&mut self, ui: &mut egui::Ui) {
        if matches!(self.mode, Mode::Dfm)
            && let Some(finding) = self
                .dfm
                .as_ref()
                .and_then(|report| report.findings.get(self.selected_finding.unwrap_or(0)))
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
            let visible = self.visible_flags();
            if !crate::object_marks::layer_shown(&self.board, &visible, &finding.layer) {
                ui.label(
                    egui::RichText::new(
                        self.localizer
                            .tr_args("dfm-layer-hidden", &[("layer", finding.layer.clone())]),
                    )
                    .size(10.0)
                    .color(self.theme.warn()),
                );
            } else {
                let site = crate::object_marks::focus_site(finding, self.ui.dfm.site);
                let near = crate::object_marks::nearby_objects(
                    &self.index,
                    &self.board,
                    finding,
                    &site,
                    &visible,
                    crate::object_marks::CARD_OBJECTS,
                );
                if !near.objects.is_empty() {
                    ui.label(
                        egui::RichText::new(self.localizer.tr("dfm-nearby"))
                            .size(10.0)
                            .color(self.theme.text_tertiary()),
                    );
                    for object in &near.objects {
                        let line = nearby_line(&self.localizer, object);
                        ui.label(egui::RichText::new(line).size(9.5).monospace());
                    }
                    if near.total > near.objects.len() {
                        let count = (near.total - near.objects.len()).to_string();
                        ui.label(
                            egui::RichText::new(
                                self.localizer
                                    .tr_args("dfm-nearby-more", &[("count", count)]),
                            )
                            .size(9.5)
                            .color(self.theme.text_tertiary()),
                        );
                    }
                }
            }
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
        self.field_grid(ui, &rows);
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
        egui::Frame::NONE
            .fill(self.theme.field())
            .stroke(egui::Stroke::new(1.0, self.theme.panel_stroke()))
            .corner_radius(egui::CornerRadius::same(6))
            .inner_margin(egui::Margin::same(10))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    let (rect, _) =
                        ui.allocate_exact_size(egui::vec2(34.0, 34.0), egui::Sense::hover());
                    ui.painter().rect_filled(
                        rect,
                        egui::CornerRadius::same(6),
                        self.theme.accent_soft(),
                    );
                    ui.painter().rect_stroke(
                        rect,
                        egui::CornerRadius::same(6),
                        egui::Stroke::new(1.0, self.theme.accent_line()),
                        egui::StrokeKind::Inside,
                    );
                    ui.painter().circle_stroke(
                        rect.center(),
                        9.0,
                        egui::Stroke::new(1.2, self.theme.accent()),
                    );
                    ui.painter()
                        .circle_filled(rect.center(), 2.5, self.theme.accent());
                    ui.add_space(4.0);
                    ui.vertical(|ui| {
                        ui.add(
                            egui::Label::new(
                                egui::RichText::new(title)
                                    .size(16.0)
                                    .strong()
                                    .color(self.theme.text()),
                            )
                            .truncate(),
                        );
                        ui.add(
                            egui::Label::new(
                                egui::RichText::new(subtitle)
                                    .size(11.0)
                                    .color(self.theme.text_tertiary()),
                            )
                            .truncate(),
                        );
                        if !badges.is_empty() {
                            self.inspector_badges(ui, badges);
                        }
                    });
                });
            });
        ui.add_space(6.0);
    }

    /// State badges under the hero title.
    fn inspector_badges(&self, ui: &mut egui::Ui, badges: &[(String, egui::Color32)]) {
        ui.horizontal(|ui| {
            for (text, colour) in badges {
                egui::Frame::NONE
                    .fill(colour.gamma_multiply(0.16))
                    .corner_radius(egui::CornerRadius::same(3))
                    .inner_margin(egui::Margin::symmetric(5, 1))
                    .show(ui, |ui| {
                        ui.label(egui::RichText::new(text).size(8.5).color(*colour));
                    });
            }
        });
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
mod tests {
    use super::*;
    use etcharion_model::{Layer, LayerSide, ObjectKind, Point};

    fn trace(layer: &mut Layer, points: &[(i64, i64)]) {
        let points: Vec<Point> = points
            .iter()
            .map(|&(x, y)| Point::new(Nm::new(x), Nm::new(y)))
            .collect();
        layer.add_object(ObjectKind::Trace, 0, Nm::ZERO, &points, &[]);
    }

    fn outlined_board() -> Board {
        let mut board = Board::new();
        let mut outline = Layer::new("Edge", LayerKind::Outline, LayerSide::None);
        trace(
            &mut outline,
            &[(0, 0), (10_000_000, 0), (10_000_000, 5_000_000)],
        );
        let mut copper = Layer::new("F.CU", LayerKind::Copper, LayerSide::Top);
        trace(
            &mut copper,
            &[(0, 0), (12_000_000, 0), (12_000_000, 5_000_000)],
        );
        board.push(outline);
        board.push(copper);
        board
    }

    /// The rows the empty inspector would print for a board.
    fn sizes(board: Board, units_mil: bool) -> Vec<(String, String)> {
        let shared = crate::shared::SharedBoard::new(board);
        let mut cache = BoardSizes::default();
        cache.refresh(&shared);
        cache.rows(units_mil, "Board", "Drawing")
    }

    /// A board with one placed part that has a single pin.
    struct PinProbe {
        board: crate::shared::SharedBoard,
        localizer: Localizer,
    }

    fn pin_probe() -> PinProbe {
        let mut component = etcharion_model::Component::new(
            "R1",
            "10k",
            "0603",
            LayerSide::Top,
            Point::ORIGIN,
            etcharion_model::Deg::ZERO,
        );
        component
            .pins
            .push(etcharion_model::ComponentPin::new("1", Point::ORIGIN));
        let mut board = crate::shared::SharedBoard::new(outlined_board());
        board.edit_components(|board| board.components.push(component));
        PinProbe {
            board,
            localizer: Localizer::new("en").expect("the test locale loads"),
        }
    }

    #[test]
    fn drawing_the_pin_net_field_does_not_move_the_revision() {
        let mut harness = egui_kittest::Harness::new_ui_state(
            |ui, probe: &mut PinProbe| {
                crate::Theme::Dark.apply(ui.ctx());
                pin_net_field(
                    ui,
                    crate::Theme::Dark,
                    &probe.localizer,
                    &mut probe.board,
                    0,
                    0,
                );
            },
            pin_probe(),
        );
        for _ in 0..3 {
            harness.run();
        }
        assert_eq!(
            harness.state().board.revision(),
            0,
            "a drawn pin editor is read-only"
        );
        #[cfg(debug_assertions)]
        assert!(
            harness.state().board.last_bump_site().is_none(),
            "no frame took a mutable borrow of the board"
        );
    }

    #[test]
    fn a_pin_net_edit_is_one_component_epoch_and_no_revision() {
        let mut probe = pin_probe();
        let revision = probe.board.revision();
        let epoch = probe.board.components_epoch();
        probe.board.edit_component(0, |component| {
            component.pins[0].net = Some("GND".to_owned());
        });
        assert_eq!(
            probe.board.revision(),
            revision,
            "a net name is not geometry"
        );
        assert_eq!(
            probe.board.components_epoch(),
            epoch + 1,
            "one pin edit is one epoch, not two"
        );
        assert_eq!(
            probe.board.components[0].pins[0].net.as_deref(),
            Some("GND")
        );
    }

    #[test]
    fn the_summary_reads_the_board_and_its_drawing_apart() {
        let rows = sizes(outlined_board(), false);
        assert_eq!(rows.len(), 2, "a drawing past the edge is a second row");
        assert_eq!(
            rows[0],
            ("Board".to_owned(), "10.000 × 5.000 mm".to_owned())
        );
        assert_eq!(
            rows[1],
            ("Drawing".to_owned(), "12.000 × 5.000 mm".to_owned())
        );
    }

    #[test]
    fn a_board_without_an_outline_reads_as_its_drawing() {
        let mut board = Board::new();
        let mut copper = Layer::new("F.CU", LayerKind::Copper, LayerSide::Top);
        trace(
            &mut copper,
            &[(1_000_000, 2_000_000), (4_000_000, 6_000_000)],
        );
        board.push(copper);
        let rows = sizes(board, false);
        assert_eq!(
            rows,
            vec![("Drawing".to_owned(), "3.000 × 4.000 mm".to_owned())]
        );
    }

    #[test]
    fn an_empty_board_shows_neither_size() {
        let rows = sizes(Board::new(), false);
        assert!(rows.is_empty());
    }

    #[test]
    fn the_size_follows_the_unit_switch() {
        let mut board = Board::new();
        let mut outline = Layer::new("Edge", LayerKind::Outline, LayerSide::None);
        trace(
            &mut outline,
            &[(0, 0), (10_000_000, 0), (10_000_000, 5_000_000)],
        );
        board.push(outline);
        let rows = sizes(board, true);
        assert_eq!(rows.len(), 1, "an outline is its own drawing");
        assert_eq!(rows[0].1, "393.701 × 196.850 mil");
    }

    #[test]
    fn the_sizes_are_measured_once_per_board() {
        let mut shared = crate::shared::SharedBoard::new(outlined_board());
        let mut cache = BoardSizes::default();

        cache.refresh(&shared);
        assert_eq!(cache.measured, 1, "the first frame measures the board");
        let rows = cache.rows(false, "Board", "Drawing");
        // A pan or a zoom asks again with the board unchanged: no walk, and the
        // same answer.
        cache.refresh(&shared);
        cache.refresh(&shared);
        assert_eq!(cache.measured, 0, "an unchanged board measures nothing");
        assert_eq!(cache.rows(false, "Board", "Drawing"), rows);

        // An edit that moves the drawing is a different board.
        let mut copper = Layer::new("F.CU2", LayerKind::Copper, LayerSide::Top);
        trace(
            &mut copper,
            &[(0, 0), (20_000_000, 0), (20_000_000, 5_000_000)],
        );
        shared.push(copper);
        cache.refresh(&shared);
        assert_eq!(cache.measured, 1, "a new revision is measured once");
        assert_eq!(
            cache.rows(false, "Board", "Drawing")[1],
            ("Drawing".to_owned(), "20.000 × 5.000 mm".to_owned())
        );
    }

    #[test]
    fn a_component_edit_keeps_the_measured_sizes() {
        // A part is not drawn geometry: it adds no object, so the drawing is the
        // same box and the revision deliberately stays put.
        let mut shared = crate::shared::SharedBoard::new(outlined_board());
        let mut cache = BoardSizes::default();
        cache.refresh(&shared);
        shared.edit_components(|board| {
            board.components.push(etcharion_model::Component::new(
                "R1",
                "10k",
                "0603",
                LayerSide::Top,
                Point::ORIGIN,
                etcharion_model::Deg::ZERO,
            ));
        });
        cache.refresh(&shared);
        assert_eq!(cache.measured, 0, "the outline did not move");
    }

    /// The measurement behind `docs/metrics-log.md` 0.0.711.
    ///
    /// The drawing's box is the whole board, so this is the cost of the empty
    /// Info panel per frame before the cache and per board after it. The board is
    /// synthetic and shaped like the working project: 11 layers, 38 060 objects.
    #[test]
    #[ignore]
    fn a_large_drawing_measures_its_bounds_once() {
        let mut board = Board::new();
        for layer in 0..11 {
            let mut copper = Layer::new("F.CU", LayerKind::Copper, LayerSide::Top);
            for object in 0..3_460_i64 {
                let x = (object * 50_000) % 190_000_000;
                trace(&mut copper, &[(x, layer * 1_000_000), (x + 100_000, 0)]);
            }
            board.push(copper);
        }
        let objects: usize = board.layers.iter().map(|layer| layer.objects.len()).sum();
        println!("objects: {objects}");

        let mut before = Vec::new();
        for _ in 0..10 {
            let start = std::time::Instant::now();
            for _ in 0..10 {
                let bounds = (board.outline_bounds(), board.drawing_bounds());
                std::hint::black_box(bounds);
            }
            before.push(start.elapsed().as_secs_f64() * 100.0);
        }
        before.sort_by(f64::total_cmp);
        println!("bounds, per frame: {:.3} ms", before[5]);

        let shared = crate::shared::SharedBoard::new(board);
        let mut cache = BoardSizes::default();
        cache.refresh(&shared);
        let mut after = Vec::new();
        for _ in 0..10 {
            let start = std::time::Instant::now();
            for _ in 0..10 {
                cache.refresh(&shared);
            }
            after.push(start.elapsed().as_secs_f64() * 100.0);
        }
        after.sort_by(f64::total_cmp);
        println!(
            "bounds, per frame, cached: {:.5} ms, {} measured",
            after[5], cache.measured
        );
    }
}
