//! The aperture recognition window: what an imported outline really is.
//!
//! The scan is read-only until Apply: the list says which D-codes would become
//! standard shapes and how well each one fits, and the replacement is one undo
//! step so a wrong guess costs one Ctrl+Z.

use crate::*;
use etcharion_model::ApertureShape;

/// Which layers a scan looks at.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum RecognitionScope {
    /// The layer the user is working on.
    #[default]
    ActiveLayer,
    /// Every layer the layer panel shows.
    VisibleLayers,
    /// The whole board, hidden layers included.
    AllLayers,
}

impl RecognitionScope {
    fn key(self) -> &'static str {
        match self {
            Self::ActiveLayer => "recognise-scope-active",
            Self::VisibleLayers => "recognise-scope-visible",
            Self::AllLayers => "recognise-scope-all",
        }
    }
}

/// The scan state and its window.
pub(crate) struct RecognitionUi {
    /// Whether the window is drawn.
    pub(crate) open: bool,
    /// Which layers the next scan looks at.
    scope: RecognitionScope,
    /// How far an outline may sit from the fitted shape, in micrometres.
    tolerance_um: f32,
    /// Findings of the last scan.
    findings: Vec<etcharion_ops::RecognisedAperture>,
    /// Whether a scan has run since the window opened.
    scanned: bool,
    /// The line under the list.
    note: Option<String>,
}

impl Default for RecognitionUi {
    fn default() -> Self {
        Self {
            open: false,
            scope: RecognitionScope::default(),
            tolerance_um: etcharion_ops::TOLERANCE_NM as f32 / 1_000.0,
            findings: Vec::new(),
            scanned: false,
            note: None,
        }
    }
}

impl Shell {
    pub(crate) fn recognition_window(&mut self, ctx: &egui::Context) {
        let mut open = self.ui.recognition.open;
        let mut scan = false;
        let mut apply = false;
        egui::Window::new(self.localizer.tr("action-recognise"))
            .open(&mut open)
            .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
            .default_width(470.0)
            .resizable(true)
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label(self.localizer.tr("recognise-scope"));
                    egui::ComboBox::from_id_salt("recognise-scope")
                        .selected_text(self.localizer.tr(self.ui.recognition.scope.key()))
                        .width(170.0)
                        .show_ui(ui, |ui| {
                            for scope in [
                                RecognitionScope::ActiveLayer,
                                RecognitionScope::VisibleLayers,
                                RecognitionScope::AllLayers,
                            ] {
                                ui.selectable_value(
                                    &mut self.ui.recognition.scope,
                                    scope,
                                    self.localizer.tr(scope.key()),
                                );
                            }
                        });
                    ui.label(self.localizer.tr("recognise-tolerance"));
                    ui.add(
                        egui::DragValue::new(&mut self.ui.recognition.tolerance_um)
                            .range(0.1..=20.0)
                            .speed(0.1)
                            .suffix(" µm"),
                    );
                });
                ui.label(
                    egui::RichText::new(self.localizer.tr("recognise-hint"))
                        .size(9.0)
                        .color(self.theme.text_tertiary()),
                );
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    if ui
                        .add(
                            egui::Button::new(
                                egui::RichText::new(self.localizer.tr("recognise-scan")).size(11.5),
                            )
                            .min_size(egui::vec2(96.0, 26.0)),
                        )
                        .clicked()
                    {
                        scan = true;
                    }
                    let ready = !self.ui.recognition.findings.is_empty();
                    if ui
                        .add_enabled(
                            ready,
                            egui::Button::new(
                                egui::RichText::new(self.localizer.tr("recognise-apply"))
                                    .size(11.5)
                                    .color(self.theme.accent_strong()),
                            )
                            .fill(self.theme.accent_soft())
                            .stroke(egui::Stroke::new(1.0, self.theme.accent_line()))
                            .min_size(egui::vec2(120.0, 26.0)),
                        )
                        .clicked()
                    {
                        apply = true;
                    }
                });
                ui.add_space(8.0);
                self.recognition_list(ui);
            });
        if scan {
            self.scan_apertures();
        }
        if apply {
            self.apply_recognition();
        }
        self.ui.recognition.open = open;
    }

    /// The findings, one row per D-code.
    fn recognition_list(&mut self, ui: &mut egui::Ui) {
        let ui_state = &self.ui.recognition;
        if !ui_state.scanned {
            ui.weak(self.localizer.tr("recognise-nothing-yet"));
            return;
        }
        if ui_state.findings.is_empty() {
            ui.weak(self.localizer.tr("recognise-nothing"));
            return;
        }
        egui::ScrollArea::vertical()
            .id_salt("recognise-list")
            .max_height(260.0)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                egui::Grid::new("recognise-grid")
                    .num_columns(4)
                    .spacing([10.0, 2.0])
                    .striped(true)
                    .show(ui, |ui| {
                        for finding in &self.ui.recognition.findings {
                            let layer = self
                                .board
                                .layers
                                .get(finding.layer)
                                .map_or_else(String::new, |layer| layer.name.clone());
                            ui.label(
                                egui::RichText::new(format!("{layer} · D{}", finding.code))
                                    .size(10.0)
                                    .color(self.theme.text_secondary()),
                            );
                            ui.label(
                                egui::RichText::new(format!(
                                    "{} → {}",
                                    self.localizer.tr(shape_key(&finding.before)),
                                    self.localizer.tr(shape_key(&finding.after))
                                ))
                                .size(10.0)
                                .color(self.theme.text()),
                            );
                            ui.label(
                                egui::RichText::new(format!("{:.0}%", finding.confidence * 100.0))
                                    .size(9.5)
                                    .monospace()
                                    .color(self.theme.text_tertiary()),
                            );
                            ui.label(
                                egui::RichText::new(format!("{}", finding.flashes))
                                    .size(9.5)
                                    .monospace()
                                    .color(self.theme.text_tertiary()),
                            );
                            ui.end_row();
                        }
                    });
            });
        let tallest = self
            .ui
            .recognition
            .findings
            .iter()
            .map(|finding| finding.confidence)
            .fold(1.0_f32, f32::min);
        ui.add_space(4.0);
        ui.label(
            egui::RichText::new(format!(
                "{} · {} · {:.0}%",
                self.ui.recognition.findings.len(),
                self.localizer.tr("recognise-found"),
                tallest * 100.0
            ))
            .size(9.0)
            .color(self.theme.text_tertiary()),
        );
        if let Some(note) = &self.ui.recognition.note {
            ui.label(
                egui::RichText::new(note)
                    .size(9.0)
                    .color(self.theme.text_secondary()),
            );
        }
    }

    /// Runs the scan over the chosen layers.
    fn scan_apertures(&mut self) {
        let layers = match self.ui.recognition.scope {
            RecognitionScope::ActiveLayer => self.active_layer.into_iter().collect::<Vec<_>>(),
            RecognitionScope::VisibleLayers => self
                .layers
                .iter()
                .enumerate()
                .filter(|(_, row)| row.visible)
                .map(|(index, _)| index)
                .collect(),
            RecognitionScope::AllLayers => etcharion_ops::all_layers(&self.board),
        };
        let tolerance = (self.ui.recognition.tolerance_um * 1_000.0).round() as i64;
        let found = etcharion_ops::scan_recognition(&self.board, &layers, tolerance);
        self.ui.recognition.findings = found;
        self.ui.recognition.scanned = true;
        self.ui.recognition.note = Some(if layers.is_empty() {
            self.localizer.tr("recognise-no-layer")
        } else {
            format!(
                "{} · {}",
                self.localizer.tr("recognise-scanned"),
                layers.len()
            )
        });
    }

    /// Replaces the scanned apertures as one undoable step.
    fn apply_recognition(&mut self) {
        if self.panel_read_only() {
            return;
        }
        let findings = self.ui.recognition.findings.clone();
        match etcharion_ops::apply_recognition(&mut self.board, &mut self.history, &findings) {
            Ok(count) => {
                self.rebuild();
                self.saved = Some(format!(
                    "{count} {}",
                    self.localizer.tr("recognise-replaced")
                ));
                self.ui.recognition.findings.clear();
                self.ui.recognition.scanned = false;
                self.ui.recognition.note = None;
            }
            Err(error) => self.saved = Some(format!("recognise: {error}")),
        }
    }
}

/// The locale key naming a shape family.
pub(crate) fn shape_key(shape: &ApertureShape) -> &'static str {
    match shape {
        ApertureShape::Circle { .. } => "shape-circle",
        ApertureShape::Rectangle { .. } => "shape-rectangle",
        ApertureShape::RoundedRectangle { .. } => "shape-rounded",
        ApertureShape::Obround { .. } => "shape-obround",
        ApertureShape::Polygon { .. } => "shape-polygon",
        ApertureShape::Outline { .. } => "shape-outline",
        ApertureShape::Macro { .. } => "shape-macro",
        ApertureShape::Donut { .. } => "shape-donut",
        ApertureShape::Thermal { .. } => "shape-thermal",
        ApertureShape::DPack { .. } => "shape-dpack",
        ApertureShape::HomePlate { .. } => "shape-home-plate",
        ApertureShape::Unsupported => "shape-unsupported",
    }
}
