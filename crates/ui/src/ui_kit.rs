//! Shared interface pieces that several windows draw the same way.
//!
//! The empty state is one measured block: a muted title, one explanatory line
//! under it and, when the surface has one, a primary action. Every empty list
//! draws it instead of leaving a small corner line in a large blank field.

use super::*;

/// Draws a centred empty state into `height` points and returns whether its
/// optional primary action was clicked.
///
/// The title uses the window's normal body weight and colour, the explanation
/// stays secondary through colour rather than a smaller size, and both wrap
/// inside a readable column instead of running the full width of the window.
pub(crate) fn empty_state(
    ui: &mut egui::Ui,
    theme: Theme,
    title: &str,
    body: &str,
    height: f32,
    action: Option<&str>,
) -> bool {
    let width = ui.available_width().max(120.0);
    let height = height.max(84.0);
    let (rect, _) = ui.allocate_exact_size(egui::vec2(width, height), egui::Sense::hover());
    let column = (rect.width() - 32.0).clamp(96.0, 420.0);
    let area = egui::Rect::from_center_size(rect.center(), egui::vec2(column, height - 16.0));
    let (title_height, body_height) = {
        let painter = ui.painter();
        let title = painter.layout(
            title.to_owned(),
            egui::FontId::proportional(12.5),
            theme.text(),
            column,
        );
        let body = painter.layout(
            body.to_owned(),
            egui::FontId::proportional(11.0),
            theme.text_secondary(),
            column,
        );
        (title.size().y, body.size().y)
    };
    let action_height = if action.is_some() { 12.0 + 28.0 } else { 0.0 };
    let total = title_height + 6.0 + body_height + action_height;
    let top = ((area.height() - total) * 0.5).max(0.0);
    let mut block = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(area)
            .layout(egui::Layout::top_down(egui::Align::Center)),
    );
    block.add_space(top);
    block.add(
        egui::Label::new(
            egui::RichText::new(title)
                .size(12.5)
                .strong()
                .color(theme.text()),
        )
        .wrap(),
    );
    block.add_space(6.0);
    block.add(
        egui::Label::new(
            egui::RichText::new(body)
                .size(11.0)
                .color(theme.text_secondary()),
        )
        .wrap(),
    );
    let Some(label) = action else {
        return false;
    };
    block.add_space(12.0);
    block
        .add(
            egui::Button::new(
                egui::RichText::new(label)
                    .size(11.5)
                    .color(theme.accent_strong()),
            )
            .fill(theme.accent_soft())
            .min_size(egui::vec2(0.0, 28.0)),
        )
        .clicked()
}

/// Draws a row of tabs and returns the index that was clicked.
///
/// Tabs are plain labels with the chosen one in the accent and underlined, so
/// they read differently from the filled toggle chips above them: a chip turns
/// a filter on or off, a tab switches the table shown below.
pub(crate) fn tab_bar(ui: &mut egui::Ui, theme: Theme, items: &[(String, bool)]) -> Option<usize> {
    tab_bar_with_focus(ui, theme, items).0
}

/// [`tab_bar`] that also reports whether any tab holds keyboard focus.
pub(crate) fn tab_bar_with_focus(
    ui: &mut egui::Ui,
    theme: Theme,
    items: &[(String, bool)],
) -> (Option<usize>, bool) {
    let mut picked = None;
    let mut focused = false;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing = egui::vec2(16.0, 0.0);
        for (index, (label, on)) in items.iter().enumerate() {
            let text = if *on {
                egui::RichText::new(label)
                    .size(11.0)
                    .strong()
                    .color(theme.accent_strong())
            } else {
                egui::RichText::new(label)
                    .size(11.0)
                    .color(theme.text_secondary())
            };
            let response = ui.add(
                egui::Button::new(text)
                    .frame(false)
                    .min_size(egui::vec2(0.0, 24.0)),
            );
            focused |= response.has_focus();
            if *on {
                let rect = response.rect;
                ui.painter().rect_filled(
                    egui::Rect::from_min_max(
                        egui::pos2(rect.left(), rect.bottom() - 2.0),
                        rect.right_bottom(),
                    ),
                    1.0,
                    theme.accent(),
                );
            }
            if response.clicked() {
                picked = Some(index);
            }
        }
    });
    (picked, focused)
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui_kittest::Harness;
    use egui_kittest::kittest::Queryable;

    #[test]
    fn clicking_a_tab_reports_its_index() {
        let items = vec![("Layers".to_owned(), true), ("Apertures".to_owned(), false)];
        let mut harness = Harness::new_ui_state(
            move |ui, picked: &mut Option<usize>| {
                Theme::Dark.apply(ui.ctx());
                if let Some(index) = tab_bar(ui, Theme::Dark, &items) {
                    *picked = Some(index);
                }
            },
            None,
        );
        harness.run();
        harness.get_by_label("Apertures").click();
        harness.run();
        assert_eq!(*harness.state(), Some(1));
    }

    #[test]
    fn the_empty_state_shows_its_title_body_and_action() {
        let mut harness = Harness::new_ui_state(
            |ui, clicked: &mut bool| {
                Theme::Dark.apply(ui.ctx());
                if empty_state(
                    ui,
                    Theme::Dark,
                    "No saved workspaces",
                    "Name the layout and save it.",
                    180.0,
                    Some("Save current"),
                ) {
                    *clicked = true;
                }
            },
            false,
        );
        harness.run();
        assert_eq!(harness.get_all_by_label("No saved workspaces").count(), 1);
        assert_eq!(
            harness
                .get_all_by_label("Name the layout and save it.")
                .count(),
            1
        );
        harness.get_by_label("Save current").click();
        harness.run();
        assert!(*harness.state(), "the action button did not report a click");
    }
}
