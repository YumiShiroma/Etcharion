//! The left card of the Stackup window: what the stack holds and how the
//! drills cross it.
//!
//! The card reads the arranged rows and the cached span report, never the
//! board's drill layers. Every number is built once per stackup edit, so the
//! card paints strings; the report itself is kept by the shell for the board's
//! revision.

use etcharion_model::{Nm, StackupKind, StackupRow};
use etcharion_netlist::spans::{SpanClass, SpanSummary};

use super::StackupView;
use crate::*;

/// Width of the card, in points.
pub(super) const CARD_WIDTH: f32 = 250.0;

/// Room inside the card's border, in points.
const CARD_PAD: f32 = 10.0;

/// Summary strings, built with the rest of the cached view.
#[derive(Default)]
pub(super) struct SummaryView {
    /// `Copper` and its `4 × 0.035 мм` value.
    pub(super) copper: String,
    pub(super) copper_value: String,
    /// `Dielectric` and its value.
    pub(super) dielectric: String,
    pub(super) dielectric_value: String,
    /// `Layers` and its count.
    pub(super) layers: String,
    pub(super) layers_value: String,
    /// `Drills` and its hits, range and slots.
    pub(super) drills: String,
    pub(super) drills_value: String,
    /// `Transitions`, its class counts and its common spans.
    pub(super) transitions: String,
    pub(super) classes: Vec<(String, usize)>,
    pub(super) spans: Vec<String>,
    /// `total` and the big thickness.
    pub(super) total: String,
    pub(super) total_value: String,
}

impl SummaryView {
    /// Builds the card from the arranged rows and the cached report.
    pub(super) fn build(rows: &[StackupRow], summary: &SpanSummary, localizer: &Localizer) -> Self {
        let unit = localizer.tr("stackup-unit-mm");
        let copper = row_group(rows, StackupKind::Copper, &unit);
        let dielectric = row_group(rows, StackupKind::Dielectric, &unit);
        let total: i64 = rows.iter().map(|row| row.row.thickness_nm.max(0)).sum();
        let classes = [
            (SpanClass::Through, "stackup-class-through"),
            (SpanClass::Blind, "stackup-class-blind"),
            (SpanClass::Buried, "stackup-class-buried"),
            (SpanClass::Npth, "stackup-class-npth"),
            (SpanClass::Open, "stackup-class-open"),
        ]
        .into_iter()
        .map(|(class, key)| {
            let count = match class {
                SpanClass::Through => summary.classes.through,
                SpanClass::Blind => summary.classes.blind,
                SpanClass::Buried => summary.classes.buried,
                SpanClass::Npth => summary.classes.npth,
                SpanClass::Open => summary.classes.open,
            };
            (localizer.tr(key), count)
        })
        .collect();
        Self {
            copper: localizer.tr("stackup-summary-copper"),
            copper_value: copper,
            dielectric: localizer.tr("stackup-summary-dielectric"),
            dielectric_value: dielectric,
            layers: localizer.tr("stackup-summary-layers"),
            layers_value: rows.len().to_string(),
            drills: localizer.tr("stackup-summary-drills"),
            drills_value: drill_value(summary, &unit, localizer),
            transitions: localizer.tr("stackup-transitions"),
            classes,
            spans: summary
                .common_spans(3)
                .iter()
                .map(|span| format!("{}: {}", span.span, span.count))
                .collect(),
            total: localizer.tr("stackup-total"),
            total_value: format!("{:.3} {unit}", Nm::new(total).to_mm()),
        }
    }
}

/// The card: the one view toggle, the summary rows and the total.
pub(super) fn card(ui: &mut egui::Ui, theme: Theme, view: &mut StackupView) {
    egui::Frame::NONE
        .fill(theme.field())
        .stroke(egui::Stroke::new(1.0, theme.panel_stroke()))
        .corner_radius(8)
        .inner_margin(CARD_PAD)
        .show(ui, |ui| {
            ui.set_width(CARD_WIDTH - CARD_PAD * 2.0);
            // The window lays its three columns out horizontally; a frame
            // inherits that direction, so the card must state its own vertical
            // one or every row lands on the first line.
            ui.vertical(|ui| {
                super::section::controls(ui, theme, view);
                ui.add_space(10.0);
                let summary = &view.summary;
                row(ui, theme, &summary.copper, &summary.copper_value);
                row(ui, theme, &summary.dielectric, &summary.dielectric_value);
                row(ui, theme, &summary.layers, &summary.layers_value);
                row(ui, theme, &summary.drills, &summary.drills_value);
                ui.add_space(8.0);
                transitions(ui, theme, summary);
                ui.add_space(10.0);
                total(ui, theme, summary);
            });
        });
}

/// One muted label with its value on the right.
fn row(ui: &mut egui::Ui, theme: Theme, label: &str, value: &str) {
    ui.horizontal(|ui| {
        ui.label(
            egui::RichText::new(label)
                .size(10.5)
                .color(theme.text_tertiary()),
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.label(egui::RichText::new(value).size(10.5).color(theme.text()));
        });
    });
}

/// The transitions heading, its class counts and the most common spans.
fn transitions(ui: &mut egui::Ui, theme: Theme, summary: &SummaryView) {
    ui.label(
        egui::RichText::new(&summary.transitions)
            .size(10.5)
            .strong()
            .color(theme.text_secondary()),
    );
    for (label, count) in &summary.classes {
        row(ui, theme, label, &count.to_string());
    }
    for span in &summary.spans {
        ui.label(
            egui::RichText::new(span)
                .size(10.5)
                .monospace()
                .color(theme.text_secondary()),
        );
    }
}

/// The big total under the summary.
fn total(ui: &mut egui::Ui, theme: Theme, summary: &SummaryView) {
    ui.label(
        egui::RichText::new(&summary.total_value)
            .size(18.0)
            .strong()
            .color(theme.accent_strong()),
    );
    ui.label(
        egui::RichText::new(&summary.total)
            .size(10.5)
            .color(theme.text_tertiary()),
    );
}

/// Copper or dielectric count with the modal thickness.
fn row_group(rows: &[StackupRow], kind: StackupKind, unit: &str) -> String {
    let matching: Vec<i64> = rows
        .iter()
        .filter(|row| row.row.kind == kind)
        .map(|row| row.row.thickness_nm.max(0))
        .collect();
    if matching.is_empty() {
        return "—".to_owned();
    }
    let thickness = modal(&matching);
    format!(
        "{} × {:.3} {unit}",
        matching.len(),
        Nm::new(thickness).to_mm()
    )
}

/// The most frequent value, the first one on a tie.
fn modal(values: &[i64]) -> i64 {
    let mut best = values[0];
    let mut best_count = 0;
    for value in values {
        let count = values.iter().filter(|other| *other == value).count();
        if count > best_count {
            best = *value;
            best_count = count;
        }
    }
    best
}

/// The drill count and diameter range, with slots when there are any.
fn drill_value(summary: &SpanSummary, unit: &str, localizer: &Localizer) -> String {
    let range = match (summary.diameter_min_nm, summary.diameter_max_nm) {
        (Some(min), Some(max)) => format!("{}–{} {unit}", short_mm(min), short_mm(max)),
        _ => "—".to_owned(),
    };
    let mut value = format!("{} · {range}", summary.total());
    if summary.slots > 0 {
        value.push_str(&format!(
            " · {} {}",
            summary.slots,
            localizer.tr("stackup-slots")
        ));
    }
    value
}

/// Millimetres without trailing zeros: `0.300` becomes `0.3`.
fn short_mm(nm: i64) -> String {
    let text = format!("{:.3}", Nm::new(nm).to_mm());
    text.trim_end_matches('0').trim_end_matches('.').to_owned()
}
