//! The type chips of the selection filter.
//!
//! A board carries eight kinds of layer and a technician usually wants two of
//! them in reach: the copper, or the mask, or the silkscreen. The gate for that
//! lives in `SelectionFilter::kinds`; this is the row that drives it, drawn as
//! chips so the state is one click away rather than a tab of checkboxes.
//!
//! Like every widget in this module it takes data and returns a choice: the
//! shell applies it.

use super::*;

/// Which kinds may be picked, as a row of chips.
///
/// Each chip carries the kind's name and how many layers of that kind the board
/// has, so a chip for a kind the board does not have can be seen for what it is.
/// Returns the index of the chip that was clicked.
pub(crate) fn kind_chips(
    ui: &mut egui::Ui,
    theme: Theme,
    localizer: &Localizer,
    kinds: &[LayerKind],
    on: &[bool],
    counts: &[usize],
) -> Option<usize> {
    let mut picked = None;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = egui::vec2(4.0, 4.0);
        for (index, kind) in kinds.iter().enumerate() {
            let allowed = on.get(index).copied().unwrap_or(true);
            let count = counts.get(index).copied().unwrap_or(0);
            let label = format!("{} {count}", localizer.tr(kind_key(*kind)));
            let text = egui::RichText::new(label).size(10.0).color(if allowed {
                theme.text()
            } else {
                theme.text_tertiary()
            });
            let response = crate::widgets::bordered_button(
                ui,
                egui::Button::new(text)
                    .fill(if allowed {
                        theme.accent_soft()
                    } else {
                        egui::Color32::TRANSPARENT
                    })
                    .min_size(egui::vec2(0.0, 22.0)),
                egui::Stroke::new(
                    1.0,
                    if allowed {
                        theme.accent_line()
                    } else {
                        theme.panel_stroke()
                    },
                ),
                4,
            );
            if response
                .on_hover_text(localizer.tr(if allowed {
                    "filter-kind-on"
                } else {
                    "filter-kind-off"
                }))
                .clicked()
            {
                picked = Some(index);
            }
        }
    });
    picked
}

/// The Fluent key that names a layer kind.
#[must_use]
pub(crate) fn kind_key(kind: LayerKind) -> &'static str {
    match kind {
        LayerKind::Copper => "layer-kind-copper",
        LayerKind::SolderMask => "layer-kind-mask",
        LayerKind::Silkscreen => "layer-kind-silk",
        LayerKind::Paste => "layer-kind-paste",
        LayerKind::Drill => "layer-kind-drill",
        LayerKind::Outline => "layer-kind-outline",
        LayerKind::Mechanical => "layer-kind-mechanical",
        LayerKind::Other => "layer-kind-other",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui_kittest::kittest::Queryable;

    fn localizer() -> Localizer {
        Localizer::new("en").expect("the test locale loads")
    }

    fn frame(kinds: &[LayerKind], on: &[bool]) -> egui_kittest::Harness<'static, usize> {
        let kinds = kinds.to_vec();
        let on = on.to_vec();
        egui_kittest::Harness::new_ui_state(
            move |ui, clicked: &mut usize| {
                let counts = vec![1; kinds.len()];
                let localizer = localizer();
                if kind_chips(ui, Theme::Dark, &localizer, &kinds, &on, &counts).is_some() {
                    *clicked += 1;
                }
            },
            0,
        )
    }

    #[test]
    fn a_chip_carries_its_kind_and_how_many_layers_it_has() {
        let kinds = [LayerKind::Copper, LayerKind::Silkscreen];
        let mut harness = frame(&kinds, &[true, false]);
        harness.run();
        // The label names the kind and its count; the switched-off chip is
        // still drawn, because that is how it gets switched back on.
        assert_eq!(harness.get_all_by_label("Copper 1").count(), 1);
        assert_eq!(harness.get_all_by_label("Silkscreen 1").count(), 1);
    }

    #[test]
    fn clicking_a_chip_reports_which_one() {
        let kinds = [LayerKind::Copper, LayerKind::Silkscreen];
        let mut harness = frame(&kinds, &[true, true]);
        harness.run();
        harness.get_by_label("Silkscreen 1").click();
        harness.run();
        assert_eq!(*harness.state(), 1, "the clicked chip is reported");
    }
}
