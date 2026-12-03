//! The CAM inspector for one selected object.
//!
//! Kept out of `panels.rs`: the panel already decides which of six modes to
//! draw, and the field list for one object is a separate concern with its own
//! rules (a region has no D-code, a flash has no stroke width).

use super::*;
use etcharion_model::{DrillKind, HoleKind, Plating};

impl Shell {
    /// The Info panel's layer-type row.
    fn layer_type_row(&self, layer: &etcharion_model::Layer) -> (String, String) {
        (
            self.localizer.tr("panel-layer-type"),
            layer_type_name(&self.localizer, layer.ty),
        )
    }

    /// Draws the multi-selection summary, the hero and the field grid.
    ///
    /// The caller has already checked that the hit resolves; this re-reads it
    /// because a `&mut self` method cannot hold a borrow of `self.board`.
    pub(crate) fn selected_object_panel(&mut self, ui: &mut egui::Ui) {
        if self.multi_selection.len() > 1 {
            self.selection_summary(ui);
        }
        let Some(hit) = self.selection else {
            return;
        };
        let Some(layer) = self.board.layers.get(hit.layer) else {
            return;
        };
        let Some(object) = layer.objects.get(hit.object) else {
            return;
        };

        // A region is not drawn by an aperture, so it has no D-code to show;
        // zero would read as a real tool.
        let dcode = if object.aperture == 0 {
            "—".to_owned()
        } else {
            format!("D{}", object.aperture)
        };
        let kind = object_kind_name(&self.localizer, object.kind);
        let layer_name = layer.name.clone();
        let bounds = layer.object_bounds_geometry(object);

        // A region reads as the same table as a part: the row kinds are shared,
        // so changing the selection changes only the values.
        if object.kind == ObjectKind::Region {
            let centre = bounds
                .map(|bounds| bounds.centre())
                .or_else(|| layer.object_points(object).first().copied());
            let at = centre.map(|centre| {
                let origin = crate::origins_ui::datum(self.mode, self.board.origins);
                let origin = [origin.x.to_mm() as f32, origin.y.to_mm() as f32];
                let [x, y] = crate::oriented::relative(
                    [centre.x.to_mm() as f32, centre.y.to_mm() as f32],
                    origin,
                );
                (x, y)
            });
            let net = layer
                .object_attributes(object)
                .and_then(|attributes| attributes.get(".N").cloned())
                .unwrap_or_default();
            let rows = crate::info_rows::region_rows(
                &self.localizer,
                &crate::info_rows::RegionFacts {
                    net: &net,
                    layer: &layer.name,
                    side: layer.side,
                    at,
                },
            );
            let pairs = rows
                .iter()
                .map(|row| (row.label(&self.localizer), row.value.as_str()));
            self.field_grid(ui, pairs);
            self.net_voltage_field(ui, &net);
            return;
        }

        let centre = bounds
            .map(|bounds| bounds.centre())
            .or_else(|| layer.object_points(object).first().copied());

        // The order is the reference program's Info panel: what it is, where,
        // what kind of pad, its net, then the layer and the tool, then size.
        // Everything else follows below the block the eye reads first.
        let mut rows = vec![(self.localizer.tr("panel-kind"), kind)];
        if let Some(centre) = centre {
            let origin = crate::origins_ui::datum(self.mode, self.board.origins);
            let origin = [origin.x.to_mm() as f32, origin.y.to_mm() as f32];
            let [x, y] = crate::oriented::relative(
                [centre.x.to_mm() as f32, centre.y.to_mm() as f32],
                origin,
            );
            rows.push((self.localizer.tr("panel-at"), format!("{x:.4} · {y:.4} mm")));
        }
        if object.kind == ObjectKind::Flash && layer.kind() != LayerKind::Drill {
            let pad = if centre.is_some_and(|centre| self.hole_under(centre)) {
                "pad-tht"
            } else {
                "pad-smt"
            };
            rows.push((self.localizer.tr("panel-kind"), self.localizer.tr(pad)));
        }
        let net = layer
            .object_attributes(object)
            .and_then(|attributes| attributes.get(".N").cloned())
            .unwrap_or_else(|| "—".to_owned());
        let voltage_net = net.clone();
        rows.push((self.localizer.tr("panel-net"), net));
        rows.push((self.localizer.tr("panel-layer"), layer_name));
        rows.push(self.layer_type_row(layer));
        rows.push((self.localizer.tr("panel-dcode"), dcode));
        let shape = layer.apertures.get(&object.aperture).map_or_else(
            || "—".to_owned(),
            |aperture| shape_name(&self.localizer, &aperture.shape),
        );
        rows.push((self.localizer.tr("panel-shape"), shape));
        if let Some(bounds) = bounds {
            rows.push((
                self.localizer.tr("panel-size"),
                format!(
                    "{:.3} × {:.3} mm",
                    bounds.width().to_mm(),
                    bounds.height().to_mm()
                ),
            ));
        }

        // Details below the reference block.
        rows.extend(self.object_detail_rows(layer, object, hit.object));
        self.field_grid(
            ui,
            rows.iter()
                .map(|(label, value)| (label.as_str(), value.as_str())),
        );
        self.net_voltage_field(ui, &voltage_net);
    }

    /// The rows under the reference block: side, tool, stroke and the rest.
    fn object_detail_rows(
        &self,
        layer: &etcharion_model::Layer,
        object: &etcharion_model::GraphicObject,
        index: usize,
    ) -> Vec<(String, String)> {
        let mut rows = vec![(
            self.localizer.tr("panel-side"),
            side_name(&self.localizer, layer.side),
        )];
        if layer.kind() == LayerKind::Drill {
            if let Some(aperture) = layer.apertures.get(&object.aperture) {
                rows.push((
                    self.localizer.tr("panel-tool"),
                    aperture_name(&self.localizer, &aperture.shape),
                ));
            }
            rows.extend(drill_object_rows(&self.localizer, layer, object));
        }
        if matches!(object.kind, ObjectKind::Trace | ObjectKind::Arc) {
            rows.push((
                self.localizer.tr("panel-stroke"),
                format!("{:.3} mm", mm(object.width)),
            ));
        }
        let polarity = if object.clear {
            "polarity-clear"
        } else {
            "polarity-dark"
        };
        rows.push((
            self.localizer.tr("panel-polarity"),
            self.localizer.tr(polarity),
        ));
        if object.kind == ObjectKind::Region {
            rows.push((
                self.localizer.tr("panel-points"),
                format!("{}", layer.object_points(object).len()),
            ));
            if object.hole_count > 0 {
                rows.push((
                    self.localizer.tr("panel-holes"),
                    format!("{}", object.hole_count),
                ));
            }
        }
        rows.push((
            self.localizer.tr("panel-index"),
            format!("#{index} / {}", layer.objects.len()),
        ));
        rows
    }

    /// Whether a drill hit sits under a point: a pad with a hole is through-hole.
    fn hole_under(&self, point: Point) -> bool {
        const EPSILON: i64 = 1_000;
        self.board
            .layers
            .iter()
            .filter(|layer| layer.kind() == LayerKind::Drill)
            .any(|layer| {
                layer.objects.iter().any(|object| {
                    layer.object_points(object).first().is_some_and(|first| {
                        (first.x.get() - point.x.get()).abs() <= EPSILON
                            && (first.y.get() - point.y.get()).abs() <= EPSILON
                    })
                })
            })
    }

    /// The field table: a quiet label column, right-aligned monospaced values.
    ///
    /// The eye runs down the numbers, which is what the panel is read for, and
    /// two pads' widths compare without counting digits. The rows arrive as an
    /// iterator of borrowed pairs, so a caller's own row list is drawn where it
    /// stands instead of being copied into a second vector.
    pub(crate) fn field_grid<L, V>(&self, ui: &mut egui::Ui, rows: impl IntoIterator<Item = (L, V)>)
    where
        L: AsRef<str>,
        V: AsRef<str>,
    {
        // One hint for the whole grid: the tooltip is the same on every row, so
        // formatting it inside the loop rebuilt the identical sentence per
        // field per frame.
        let hint = self.localizer.tr("panel-copy-hint");
        for (index, (label, value)) in rows.into_iter().enumerate() {
            let (label, value) = (label.as_ref(), value.as_ref());
            let response = self.field_row(ui, index, label, value, false);
            if response.clicked() {
                ui.ctx().copy_text(value.to_owned());
            }
            response.on_hover_text(hint.as_str());
        }
    }

    /// One row of the field table, painted edge to edge.
    ///
    /// Rows are painted rather than laid out in a grid: a grid sizes its
    /// columns to the longest cell, so the stripe stopped mid-panel and the
    /// values did not line up with the panel edge.
    pub(crate) fn field_row(
        &self,
        ui: &mut egui::Ui,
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
            ui.painter()
                .rect_filled(rect, 0.0, self.theme.accent_soft());
        } else if index % 2 == 1 || response.hovered() {
            ui.painter().rect_filled(rect, 0.0, self.theme.field());
        }
        let padding = 6.0;
        ui.painter().text(
            egui::pos2(rect.left() + padding, rect.center().y),
            egui::Align2::LEFT_CENTER,
            label,
            egui::FontId::proportional(10.5),
            self.theme.text_tertiary(),
        );
        ui.painter().text(
            egui::pos2(rect.right() - padding, rect.center().y),
            egui::Align2::RIGHT_CENTER,
            value,
            egui::FontId::monospace(11.5),
            self.theme.text(),
        );
        response
    }

    /// Count, a compact list and a clear button for a rubber-band selection.
    ///
    /// The primary object still owns the editor below; this block only reports
    /// what else is selected and lets the user promote one of them.
    fn selection_summary(&mut self, ui: &mut egui::Ui) {
        // A rubber band over a dense board can hold tens of thousands of hits.
        // The list is virtualised and capped: laying out every row froze the
        // frame for seconds, which is what a debug-build lock timeout reports as
        // a deadlock.
        const MAX_ROWS: usize = 500;
        let total = self.multi_selection.len();
        let mut entries = Vec::with_capacity(total.min(MAX_ROWS));
        for hit in self.multi_selection.iter().take(MAX_ROWS) {
            let Some(layer) = self.board.layers.get(hit.layer) else {
                continue;
            };
            let Some(object) = layer.objects.get(hit.object) else {
                continue;
            };
            let dcode = if object.aperture == 0 {
                String::new()
            } else {
                format!(" · D{}", object.aperture)
            };
            entries.push((*hit, format!("{:?}{dcode} · {}", object.kind, layer.name)));
        }

        let mut promote = None;
        let mut clear = false;
        egui::Frame::NONE
            .fill(self.theme.field())
            .stroke(egui::Stroke::new(1.0, self.theme.panel_stroke()))
            .corner_radius(egui::CornerRadius::same(6))
            .inner_margin(egui::Margin::same(8))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        egui::RichText::new(format!(
                            "{}: {}",
                            self.localizer.tr("panel-selected"),
                            total
                        ))
                        .size(11.0)
                        .strong()
                        .color(self.theme.text()),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui
                            .small_button(self.localizer.tr("action-clear-selection"))
                            .clicked()
                        {
                            clear = true;
                        }
                    });
                });
                egui::CollapsingHeader::new(self.localizer.tr("panel-selected-list"))
                    .id_salt("selection-list")
                    .show(ui, |ui| {
                        let row = ui.text_style_height(&egui::TextStyle::Body).max(18.0);
                        egui::ScrollArea::vertical().max_height(120.0).show_rows(
                            ui,
                            row,
                            entries.len(),
                            |ui, range| {
                                for (hit, label) in &entries[range] {
                                    let selected = self.selection == Some(*hit);
                                    if ui.selectable_label(selected, label).clicked() && !selected {
                                        promote = Some(*hit);
                                    }
                                }
                            },
                        );
                        if total > entries.len() {
                            ui.label(
                                egui::RichText::new(format!("+{}", total - entries.len()))
                                    .size(9.0)
                                    .color(self.theme.text_tertiary()),
                            );
                        }
                    });
            });
        if clear {
            self.selection = None;
            self.multi_selection.clear();
            self.refresh_overlay();
        }
        if let Some(hit) = promote {
            self.selection = Some(hit);
            self.refresh_overlay();
        }
        ui.add_space(6.0);
    }
}

fn mm(value: Nm) -> f64 {
    value.to_mm()
}

/// The Fluent key naming a layer side.
pub(crate) fn side_key(side: etcharion_model::LayerSide) -> &'static str {
    match side {
        etcharion_model::LayerSide::Top => "layer-side-top",
        etcharion_model::LayerSide::Bottom => "layer-side-bottom",
        etcharion_model::LayerSide::Inner => "layer-side-inner",
        etcharion_model::LayerSide::None => "layer-side-none",
    }
}

pub(crate) fn side_name(
    localizer: &etcharion_i18n::Localizer,
    side: etcharion_model::LayerSide,
) -> String {
    localizer.tr(side_key(side))
}

pub(crate) fn object_kind_name(localizer: &etcharion_i18n::Localizer, kind: ObjectKind) -> String {
    localizer.tr(match kind {
        ObjectKind::Flash => "object-flash",
        ObjectKind::Trace => "object-trace",
        ObjectKind::Region => "object-region",
        ObjectKind::Polygon => "object-polygon",
        ObjectKind::Arc => "object-arc",
    })
}

/// Plating, hole class, tool type and slot length for one drill object.
fn drill_object_rows(
    localizer: &etcharion_i18n::Localizer,
    layer: &etcharion_model::Layer,
    object: &etcharion_model::GraphicObject,
) -> Vec<(String, String)> {
    let tool = layer
        .drill_tools
        .get(&object.aperture)
        .copied()
        .unwrap_or_default();
    let mut rows = vec![
        (
            localizer.tr("panel-tool-type"),
            drill_kind_name(localizer, tool.kind),
        ),
        (
            localizer.tr("panel-plating"),
            plating_name(localizer, tool.plating),
        ),
        (
            localizer.tr("panel-hole-type"),
            hole_kind_name(localizer, tool.hole),
        ),
    ];
    if matches!(object.kind, ObjectKind::Trace | ObjectKind::Arc) {
        let points = layer.object_points(object);
        let length = points
            .windows(2)
            .map(|pair| {
                let dx = (pair[0].x.get() - pair[1].x.get()) as f64;
                let dy = (pair[0].y.get() - pair[1].y.get()) as f64;
                (dx * dx + dy * dy).sqrt() / 1e6
            })
            .sum::<f64>();
        rows.push((localizer.tr("panel-length"), format!("{length:.3} mm")));
    }
    rows
}

pub(crate) fn plating_name(localizer: &etcharion_i18n::Localizer, plating: Plating) -> String {
    localizer.tr(match plating {
        Plating::Plated => "plating-plated",
        Plating::NonPlated => "plating-non-plated",
        Plating::Unknown => "plating-unknown",
    })
}

pub(crate) fn hole_kind_name(localizer: &etcharion_i18n::Localizer, hole: HoleKind) -> String {
    localizer.tr(match hole {
        HoleKind::Via => "hole-via",
        HoleKind::Component => "hole-component",
        HoleKind::Through => "hole-through",
        HoleKind::Unknown => "hole-unknown",
    })
}

pub(crate) fn drill_kind_name(localizer: &etcharion_i18n::Localizer, kind: DrillKind) -> String {
    localizer.tr(match kind {
        DrillKind::Drill => "tool-drill",
        DrillKind::Mill => "tool-mill",
    })
}

/// The Fluent key naming a layer kind.
pub(crate) fn kind_key(kind: etcharion_model::LayerKind) -> &'static str {
    match kind {
        etcharion_model::LayerKind::Copper => "layer-kind-copper",
        etcharion_model::LayerKind::SolderMask => "layer-kind-mask",
        etcharion_model::LayerKind::Silkscreen => "layer-kind-silk",
        etcharion_model::LayerKind::Paste => "layer-kind-paste",
        etcharion_model::LayerKind::Drill => "layer-kind-drill",
        etcharion_model::LayerKind::Outline => "layer-kind-outline",
        etcharion_model::LayerKind::Mechanical => "layer-kind-mechanical",
        etcharion_model::LayerKind::Other => "layer-kind-other",
    }
}

pub(crate) fn layer_kind_name(
    localizer: &etcharion_i18n::Localizer,
    kind: etcharion_model::LayerKind,
) -> String {
    localizer.tr(kind_key(kind))
}

/// The words a type picker shows for one layer type.
///
/// The reference vocabulary is the stored truth and is printed as stored; the
/// project's own fiducial type has a locale name in both languages so the
/// Stencil layer does not read as English on a Russian screen.
pub(crate) fn layer_type_name(
    localizer: &etcharion_i18n::Localizer,
    ty: etcharion_model::LayerType,
) -> String {
    if ty == etcharion_model::LayerType::Fiducial {
        localizer.tr("layer-type-fiducial")
    } else {
        ty.to_string()
    }
}

/// Which words a caller uses for the four compound aperture families.
///
/// The plain shapes read the same everywhere; these differ today by design, so
/// the caller names the vocabulary instead of the helper averaging it away.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ShapeKeys {
    /// The Info panel, which has no row for the compound families.
    Info,
    /// The recognition report, which names every family.
    Named,
    /// The aperture library, which calls them ordinary nouns.
    Library,
}

/// The Fluent key naming an aperture shape.
pub(crate) fn shape_key(shape: &etcharion_model::ApertureShape, words: ShapeKeys) -> &'static str {
    use etcharion_model::ApertureShape;
    let unsupported = || match words {
        ShapeKeys::Library => "aperture-unsupported",
        ShapeKeys::Info | ShapeKeys::Named => "shape-unsupported",
    };
    match shape {
        ApertureShape::Circle { .. } => "shape-circle",
        ApertureShape::Rectangle { .. } => "shape-rectangle",
        ApertureShape::RoundedRectangle { .. } => "shape-rounded",
        ApertureShape::Obround { .. } => "shape-obround",
        ApertureShape::Polygon { .. } => "shape-polygon",
        ApertureShape::Outline { .. } => "shape-outline",
        ApertureShape::Macro { .. } => "shape-macro",
        ApertureShape::Donut { .. } => match words {
            ShapeKeys::Info => unsupported(),
            ShapeKeys::Named => "shape-donut",
            ShapeKeys::Library => "aperture-donut",
        },
        ApertureShape::Thermal { .. } => match words {
            ShapeKeys::Info => unsupported(),
            ShapeKeys::Named => "shape-thermal",
            ShapeKeys::Library => "aperture-thermal",
        },
        ApertureShape::DPack { .. } => match words {
            ShapeKeys::Info => unsupported(),
            ShapeKeys::Named => "shape-dpack",
            ShapeKeys::Library => "aperture-dpack",
        },
        ApertureShape::HomePlate { .. } => match words {
            ShapeKeys::Info => unsupported(),
            ShapeKeys::Named => "shape-home-plate",
            ShapeKeys::Library => "aperture-homeplate",
        },
        ApertureShape::Unsupported => unsupported(),
    }
}

/// One line that names an aperture shape and its dimensions.
/// The shape word alone, as the Info panel's Shape row shows it.
pub(crate) fn shape_name(
    localizer: &etcharion_i18n::Localizer,
    shape: &etcharion_model::ApertureShape,
) -> String {
    localizer.tr(shape_key(shape, ShapeKeys::Info))
}

pub(crate) fn aperture_name(
    localizer: &etcharion_i18n::Localizer,
    shape: &etcharion_model::ApertureShape,
) -> String {
    use etcharion_model::ApertureShape;
    let word = localizer.tr(shape_key(shape, ShapeKeys::Info));
    match shape {
        ApertureShape::Circle { diameter } => {
            format!("{word} Ø{:.3} mm", mm(*diameter))
        }
        ApertureShape::Rectangle { width, height, .. } => {
            format!("{word} {:.3} × {:.3} mm", mm(*width), mm(*height))
        }
        ApertureShape::RoundedRectangle {
            width,
            height,
            radius,
            ..
        } => format!(
            "{word} {:.3} × {:.3} mm · r{:.3}",
            mm(*width),
            mm(*height),
            mm(*radius)
        ),
        ApertureShape::Obround { width, height, .. } => {
            format!("{word} {:.3} × {:.3} mm", mm(*width), mm(*height))
        }
        ApertureShape::Polygon {
            diameter, vertices, ..
        } => format!("{word} Ø{:.3} mm · {vertices}", mm(*diameter)),
        ApertureShape::Outline { points } => {
            format!("{word} · {} pt", points.len())
        }
        ApertureShape::Macro { shapes } => {
            format!("{word} · {}", shapes.len())
        }
        ApertureShape::Donut { .. }
        | ApertureShape::Thermal { .. }
        | ApertureShape::DPack { .. }
        | ApertureShape::HomePlate { .. }
        | ApertureShape::Unsupported => word,
    }
}
