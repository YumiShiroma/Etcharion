//! The command palette.

use crate::*;

impl Shell {
    /// The command palette: type, filter, run.
    pub(crate) fn command_palette(&mut self, ctx: &egui::Context) {
        if !self.menus.palette_open {
            return;
        }

        let query = self.menus.palette_query.trim().to_lowercase();
        let entries = crate::palette::catalogue_for(self.mode)
            .into_iter()
            .filter_map(|row| {
                let (label, hint) = self.palette_label(row);
                crate::palette::matches(&row, &label, &hint, &query)
                    .then_some((label, hint, row.action))
            })
            .collect::<Vec<_>>();

        if ctx.input(|input| input.key_pressed(egui::Key::ArrowDown)) {
            self.menus.palette_selection =
                (self.menus.palette_selection + 1).min(entries.len().saturating_sub(1));
        }
        if ctx.input(|input| input.key_pressed(egui::Key::ArrowUp)) {
            self.menus.palette_selection = self.menus.palette_selection.saturating_sub(1);
        }
        self.menus.palette_selection = self
            .menus
            .palette_selection
            .min(entries.len().saturating_sub(1));

        let mut chosen = None;
        let mut close = false;

        egui::Area::new(egui::Id::new("palette"))
            .order(egui::Order::Foreground)
            .anchor(egui::Align2::CENTER_TOP, egui::vec2(0.0, 96.0))
            .show(ctx, |ui| {
                egui::Frame::popup(ui.style())
                    .fill(egui::Color32::from_rgb(17, 23, 31))
                    .stroke(egui::Stroke::new(1.0, egui::Color32::from_rgb(45, 53, 65)))
                    .corner_radius(egui::CornerRadius::same(8))
                    .inner_margin(egui::Margin::same(10))
                    .show(ui, |ui| {
                        ui.set_width(520.0);

                        let response = ui.add_sized(
                            [520.0, 26.0],
                            egui::TextEdit::singleline(&mut self.menus.palette_query)
                                .hint_text(self.localizer.tr("palette-hint")),
                        );
                        if self.menus.palette_focus {
                            response.request_focus();
                            self.menus.palette_focus = false;
                        }
                        if response.changed() {
                            self.menus.palette_selection = 0;
                        }

                        ui.add_space(6.0);
                        egui::ScrollArea::vertical()
                            .max_height(300.0)
                            .show(ui, |ui| {
                                if entries.is_empty() {
                                    ui.weak(self.localizer.tr("palette-empty"));
                                    return;
                                }
                                for (index, (label, hint, action)) in entries.iter().enumerate() {
                                    let selected = index == self.menus.palette_selection;
                                    let text = if hint.is_empty() {
                                        egui::RichText::new(label).size(13.0)
                                    } else {
                                        egui::RichText::new(format!("{label}    {hint}")).size(13.0)
                                    };
                                    if crate::widgets::bordered_button_sized(
                                        ui,
                                        egui::vec2(520.0, 22.0),
                                        egui::Button::new(text).selected(selected),
                                        egui::Stroke::NONE,
                                        4,
                                    )
                                    .clicked()
                                    {
                                        chosen = Some(*action);
                                    }
                                }
                            });

                        ui.add_space(4.0);
                        ui.label(
                            egui::RichText::new(self.localizer.tr("palette-footer"))
                                .size(9.5)
                                .color(egui::Color32::from_rgb(117, 130, 148)),
                        );

                        if ui.input(|input| input.key_pressed(egui::Key::Enter))
                            && let Some((_, _, action)) = entries.get(self.menus.palette_selection)
                        {
                            chosen = Some(*action);
                        }
                        if ui.input(|input| input.key_pressed(egui::Key::Escape)) {
                            close = true;
                        }
                    });
            });

        if let Some(action) = chosen {
            close = true;
            self.run_palette_action(action);
        }
        if close {
            self.menus.palette_open = false;
            self.menus.palette_query.clear();
            self.menus.palette_selection = 0;
            ctx.memory_mut(|memory| memory.surrender_focus(egui::Id::NULL));
        }
    }
}
