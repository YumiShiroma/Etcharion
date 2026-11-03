//! Chrome widgets that do not know about the shell.
//!
//! Every function here draws a small piece of the interface and returns what
//! the user picked; the shell decides what that means. The split is what makes
//! the widgets testable with `egui_kittest`: no GPU, no board, no window.

use super::*;

/// The five CAM preparation stages, in ribbon order.
const STAGES: [(&str, Mode); 5] = [
    ("stage-import", Mode::Cam),
    ("stage-dfm", Mode::Analysis),
    ("stage-etch", Mode::Cam),
    ("stage-panel", Mode::Panelize),
    ("stage-output", Mode::Cam),
];

/// Tools that survive the narrow toolbar.
///
/// A toolbar narrower than 1180 points keeps only the actions that have no
/// menu equivalent; everything else moves into the "More" menu.
#[must_use]
pub(crate) fn is_primary(tool: Tool) -> bool {
    matches!(
        tool,
        Tool::Fit
            | Tool::Dfm
            | Tool::Undo
            | Tool::Redo
            | Tool::BuildPanel
            | Tool::Move
            | Tool::Delete
    )
}

/// Builds one row per board layer, with visibility taken from `visible`.
pub(crate) fn layer_rows(board: &Board, visible: &[bool]) -> Vec<LayerRow> {
    board
        .layers
        .iter()
        .zip(visible.iter())
        .map(|(layer, visible)| {
            let mut counts: std::collections::BTreeMap<u32, usize> =
                std::collections::BTreeMap::new();
            for object in &layer.objects {
                *counts.entry(object.aperture).or_default() += 1;
            }
            LayerRow {
                name: layer.name.clone(),
                ty: layer.ty,
                side: layer.side,
                visible: *visible,
                objects: layer.len(),
                apertures: counts.into_iter().collect(),
            }
        })
        .collect()
}

/// Draws one DFM finding row: severity chip, rule, count and measurements.
///
/// Returns whether the row was clicked. The row is a pure function of the
/// finding and the theme, so the Error Explorer's numbers can be checked without
/// a GPU.
pub(crate) fn finding_row(
    ui: &mut egui::Ui,
    finding: &etcharion_dfm::Finding,
    selected: bool,
    waived: bool,
    theme: &Theme,
) -> bool {
    let colour = match finding.severity {
        etcharion_dfm::Severity::Error => theme.danger(),
        etcharion_dfm::Severity::Warning => theme.warn(),
        etcharion_dfm::Severity::Info => theme.text_secondary(),
    };
    let mut clicked = false;
    ui.horizontal(|ui| {
        let label = egui::RichText::new(format!("{:?}", finding.severity))
            .size(8.5)
            .color(if selected {
                theme.accent_strong()
            } else {
                colour
            });
        clicked = ui
            .add(
                egui::Button::new(label)
                    .fill(colour.gamma_multiply(0.14))
                    .stroke(egui::Stroke::NONE)
                    .corner_radius(egui::CornerRadius::same(3))
                    .min_size(egui::vec2(0.0, 16.0)),
            )
            .clicked();
        ui.label(egui::RichText::new(&finding.rule).size(10.0));
        if finding.count > 1 {
            ui.label(
                egui::RichText::new(format!("×{}", finding.count))
                    .size(9.5)
                    .color(theme.text_tertiary()),
            );
        }
        if waived {
            ui.label(egui::RichText::new("✓").size(10.0).color(theme.ok()));
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.label(
                egui::RichText::new(format!("{:.3}", finding.limit_nm as f64 / 1e6))
                    .size(9.5)
                    .monospace()
                    .color(theme.text_secondary()),
            );
            ui.label(
                egui::RichText::new(format!("{:.3}", finding.measured_nm as f64 / 1e6))
                    .size(9.5)
                    .monospace()
                    .color(colour),
            );
        });
    });
    clicked
}

/// Case-insensitive match of a library item against a needle.
///
/// An empty needle matches everything; the name and every tag are searched.
#[must_use]
pub(crate) fn item_matches(item: &etcharion_model::LibraryItem, needle: &str) -> bool {
    if needle.is_empty() {
        return true;
    }
    let needle = needle.to_ascii_lowercase();
    item.name.to_ascii_lowercase().contains(&needle)
        || item
            .tags
            .iter()
            .any(|tag| tag.to_ascii_lowercase().contains(&needle))
}

/// Draws a scrollable library list and reports the clicked item.
pub(crate) fn library_list(
    ui: &mut egui::Ui,
    items: &[(String, String)],
    selected: Option<&str>,
) -> Option<String> {
    let mut picked = None;
    egui::ScrollArea::vertical().show(ui, |ui| {
        for (id, name) in items {
            let is_selected = selected == Some(id.as_str());
            if ui.selectable_label(is_selected, name).clicked() {
                picked = Some(id.clone());
            }
        }
    });
    picked
}

/// Draws the library search field and returns the current needle.
pub(crate) fn library_search(ui: &mut egui::Ui, localizer: &Localizer) -> String {
    let id = egui::Id::new("library-search");
    let mut query = ui
        .data(|data| data.get_temp::<String>(id))
        .unwrap_or_default();
    ui.add(
        egui::TextEdit::singleline(&mut query)
            .hint_text(localizer.tr("panel-filter"))
            .desired_width(ui.available_width()),
    );
    ui.data_mut(|data| data.insert_temp(id, query.clone()));
    query
}

/// Draws the mode chips and reports the clicked mode.
pub(crate) fn mode_chips(
    ui: &mut egui::Ui,
    theme: Theme,
    localizer: &Localizer,
    current: Mode,
) -> Option<Mode> {
    let mut picked = None;
    for mode in Mode::ALL.iter().rev() {
        let selected = current == *mode;
        let text = egui::RichText::new(localizer.tr(mode.short_key()))
            .size(11.5)
            .strong()
            .color(if selected {
                theme.accent_strong()
            } else {
                theme.text_secondary()
            });
        let response = ui.add(
            egui::Button::new(text)
                .fill(if selected {
                    theme.accent_soft()
                } else {
                    egui::Color32::TRANSPARENT
                })
                .stroke(if selected {
                    egui::Stroke::new(1.0, theme.accent_line())
                } else {
                    egui::Stroke::NONE
                })
                .corner_radius(4)
                .min_size(egui::vec2(44.0, 26.0)),
        );
        if response.on_hover_text(localizer.tr(mode.key())).clicked() {
            picked = Some(*mode);
        }
    }
    picked
}

/// A small vector preview of an aperture shape, for a D-code tooltip.
///
/// The shape comes from the same `outline()` the board pass uses, so the
/// picture cannot disagree with what the code places.
pub(crate) fn aperture_thumb(
    ui: &mut egui::Ui,
    theme: Theme,
    shape: &etcharion_model::ApertureShape,
) {
    let side = 76.0;
    let (rect, _) = ui.allocate_exact_size(egui::vec2(side, side), egui::Sense::hover());
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, egui::CornerRadius::same(4), theme.field());
    let Some(rings) = shape.outline() else {
        return;
    };
    let mut half = 0i64;
    for ring in &rings {
        for point in ring {
            half = half.max(point.x.get().abs()).max(point.y.get().abs());
        }
    }
    let scale = (side * 0.5 - 8.0) / half.max(1) as f32;
    for ring in &rings {
        let points = ring
            .iter()
            .map(|point| {
                egui::pos2(
                    rect.center().x + point.x.get() as f32 * scale,
                    rect.center().y - point.y.get() as f32 * scale,
                )
            })
            .collect::<Vec<_>>();
        if points.len() >= 3 {
            painter.add(egui::Shape::closed_line(
                points,
                egui::Stroke::new(1.2, theme.accent()),
            ));
        }
    }
}

/// Draws the CAM ribbon and reports the clicked stage with its mode.
pub(crate) fn stage_buttons(
    ui: &mut egui::Ui,
    theme: Theme,
    localizer: &Localizer,
    current: usize,
    states: &[String; 5],
) -> Option<(usize, Mode)> {
    let mut picked = None;
    for (index, (key, mode)) in STAGES.iter().enumerate() {
        let active = current == index;
        let text = egui::RichText::new(format!(
            "{:02}  {}  {}",
            index + 1,
            localizer.tr(key),
            states[index]
        ))
        .size(11.0)
        .color(if active {
            theme.accent_strong()
        } else {
            theme.text_secondary()
        });
        if ui
            .add(
                egui::Button::new(text)
                    .fill(if active {
                        theme.accent_soft()
                    } else {
                        egui::Color32::TRANSPARENT
                    })
                    .stroke(if active {
                        egui::Stroke::new(1.0, theme.accent_line())
                    } else {
                        egui::Stroke::NONE
                    })
                    .corner_radius(4)
                    .min_size(egui::vec2(0.0, 30.0)),
            )
            .clicked()
        {
            picked = Some((index, *mode));
        }
    }
    picked
}

/// Draws one row of tool buttons and reports the clicked tool.
///
/// `enabled` and `active` are owned by the shell: a tool is enabled when the
/// state can run it and active when it already is running.
pub(crate) fn tool_buttons(
    ui: &mut egui::Ui,
    theme: Theme,
    localizer: &Localizer,
    tools: &[Tool],
    enabled: impl Fn(Tool) -> bool,
    active: impl Fn(Tool) -> bool,
) -> Option<Tool> {
    let mut picked = None;
    for tool in tools {
        let on = active(*tool);
        if ui
            .add_enabled(
                enabled(*tool),
                egui::Button::new(egui::RichText::new(localizer.tr(tool.key())).size(11.0))
                    .fill(if on {
                        theme.accent_soft()
                    } else {
                        egui::Color32::TRANSPARENT
                    })
                    .stroke(if on {
                        egui::Stroke::new(1.0, theme.accent_line())
                    } else {
                        egui::Stroke::NONE
                    })
                    .corner_radius(4)
                    .min_size(egui::vec2(0.0, 28.0)),
            )
            .clicked()
        {
            picked = Some(*tool);
        }
    }
    picked
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui_kittest::Harness;
    use egui_kittest::kittest::Queryable;

    fn localizer() -> Localizer {
        Localizer::new("en").unwrap()
    }

    #[test]
    fn a_mode_chip_click_switches_the_workspace() {
        let localizer = localizer();
        let mut harness = Harness::new_ui_state(
            |ui, mode: &mut Mode| {
                if let Some(picked) = mode_chips(ui, Theme::Dark, &localizer, *mode) {
                    *mode = picked;
                }
            },
            Mode::Cam,
        );
        harness.run();
        assert_eq!(*harness.state(), Mode::Cam);

        harness.get_by_label("DFM").click();
        harness.run();
        assert_eq!(*harness.state(), Mode::Analysis);

        harness.get_by_label("CAM").click();
        harness.run();
        assert_eq!(*harness.state(), Mode::Cam);
    }

    #[test]
    fn the_dfm_stage_opens_the_analysis_workspace() {
        let localizer = localizer();
        let mut harness = Harness::new_ui_state(
            |ui, picked: &mut Option<(usize, Mode)>| {
                let states = [
                    "3".to_owned(),
                    "OK".to_owned(),
                    "0".to_owned(),
                    "0".to_owned(),
                    "0".to_owned(),
                ];
                if let Some(stage) = stage_buttons(ui, Theme::Dark, &localizer, 0, &states) {
                    *picked = Some(stage);
                }
            },
            None,
        );
        harness.run();

        harness.get_by_label_contains("DFM").click();
        harness.run();
        assert_eq!(*harness.state(), Some((1, Mode::Analysis)));
    }

    #[test]
    fn a_tool_click_reports_the_tool() {
        let localizer = localizer();
        let mut harness = Harness::new_ui_state(
            |ui, picked: &mut Option<Tool>| {
                if let Some(tool) = tool_buttons(
                    ui,
                    Theme::Dark,
                    &localizer,
                    &[Tool::Fit],
                    |_| true,
                    |_| false,
                ) {
                    *picked = Some(tool);
                }
            },
            None,
        );
        harness.run();

        harness.get_by_label("Fit to board").click();
        harness.run();
        assert_eq!(*harness.state(), Some(Tool::Fit));
    }

    #[test]
    fn a_disabled_tool_ignores_the_click() {
        let localizer = localizer();
        let mut harness = Harness::new_ui_state(
            |ui, picked: &mut Option<Tool>| {
                if let Some(tool) = tool_buttons(
                    ui,
                    Theme::Dark,
                    &localizer,
                    &[Tool::Undo, Tool::Fit],
                    |tool| tool != Tool::Undo,
                    |_| false,
                ) {
                    *picked = Some(tool);
                }
            },
            None,
        );
        harness.run();

        // Nothing to undo, so the button is disabled and the click is dropped.
        harness.get_by_label("Undo").click();
        harness.run();
        assert_eq!(*harness.state(), None);

        harness.get_by_label("Fit to board").click();
        harness.run();
        assert_eq!(*harness.state(), Some(Tool::Fit));
    }

    #[test]
    fn the_narrow_toolbar_keeps_only_the_actions_without_a_menu_entry() {
        let kept = [
            Tool::Fit,
            Tool::Dfm,
            Tool::Undo,
            Tool::Redo,
            Tool::BuildPanel,
        ];
        let dropped = [
            Tool::FitWindow,
            Tool::Pour,
            Tool::Stackup,
            Tool::Tables,
            Tool::Labels,
            Tool::Collect,
            Tool::NewAperture,
            Tool::GeneratePaste,
        ];
        assert!(kept.iter().all(|tool| is_primary(*tool)));
        assert!(dropped.iter().all(|tool| !is_primary(*tool)));
    }

    #[cfg(feature = "snapshots")]
    #[test]
    fn the_dark_mode_chips_snapshot_matches() {
        let localizer = localizer();
        let mut harness = Harness::builder()
            .with_size(egui::vec2(200.0, 240.0))
            .with_theme(egui::Theme::Dark)
            .wgpu()
            .build_ui_state(
                |ui, mode: &mut Mode| {
                    if let Some(picked) = mode_chips(ui, Theme::Dark, &localizer, *mode) {
                        *mode = picked;
                    }
                },
                Mode::Cam,
            );
        harness.run();
        harness.fit_contents();
        harness.snapshot("mode_chips_dark");
    }

    #[cfg(feature = "snapshots")]
    #[test]
    fn the_dark_stage_buttons_snapshot_matches() {
        let localizer = localizer();
        let states = [
            "24".to_owned(),
            "3".to_owned(),
            "OK".to_owned(),
            "0".to_owned(),
            "2".to_owned(),
        ];
        let mut harness = Harness::builder()
            .with_size(egui::vec2(240.0, 200.0))
            .with_theme(egui::Theme::Dark)
            .wgpu()
            .build_ui(move |ui| {
                stage_buttons(ui, Theme::Dark, &localizer, 1, &states);
            });
        harness.run();
        harness.fit_contents();
        harness.snapshot("stage_buttons_dark");
    }

    #[cfg(feature = "snapshots")]
    #[test]
    fn the_dark_finding_row_snapshot_matches() {
        let finding = etcharion_dfm::Finding {
            rule: "copper.spacing".to_owned(),
            severity: etcharion_dfm::Severity::Error,
            layer: "F.Cu".to_owned(),
            count: 12,
            measured_nm: 90_000,
            limit_nm: 100_000,
            position_nm: [1_000_000, 2_000_000],
            message: "copper is closer than the profile allows".to_owned(),
        };
        let mut harness = Harness::builder()
            .with_size(egui::vec2(430.0, 32.0))
            .with_theme(egui::Theme::Dark)
            .wgpu()
            .build_ui(move |ui| {
                finding_row(ui, &finding, false, false, &Theme::Dark);
            });
        harness.run();
        harness.snapshot("finding_row_dark");
    }

    #[test]
    fn the_library_filter_matches_names_and_tags() {
        let mut item = etcharion_model::LibraryItem::new(
            "a",
            etcharion_model::LibraryKind::Aperture,
            "Round 0.3",
            serde_json::json!({}),
        );
        item.tags.push("SM".to_owned());
        assert!(item_matches(&item, ""));
        assert!(item_matches(&item, "round"));
        assert!(item_matches(&item, "sm"));
        assert!(!item_matches(&item, "bga"));
    }
}
