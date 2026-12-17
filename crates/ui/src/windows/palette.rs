//! The command palette.

use crate::*;

/// Width of the command bar: narrower than a dialog and wide enough for a
/// command name beside its binding.
const PALETTE_WIDTH: f32 = 380.0;
/// Distance between the ribbon and the bar.
const PALETTE_GAP: f32 = 6.0;

impl Shell {
    /// Where the bar sits: under the ribbon, centred on the stage.
    ///
    /// The stage, not the window: with a side stack collapsed the board moves,
    /// and a bar pinned to the window would drift off the work area.
    fn palette_anchor(&self, ctx: &egui::Context) -> egui::Vec2 {
        let screen = ctx.content_rect();
        let stage = self
            .layout
            .visible_rect_with(screen, true, self.strip_visible());
        egui::vec2(
            stage.center().x - screen.center().x,
            stage.min.y - screen.min.y + PALETTE_GAP,
        )
    }

    /// The command palette: type, filter, run.
    pub(crate) fn command_palette(&mut self, ctx: &egui::Context) {
        if !self.menus.palette_open {
            return;
        }

        let query = self.menus.palette_query.trim().to_lowercase();
        let entries = self.palette_entries(&query);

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

        let width = PALETTE_WIDTH;
        let anchor = self.palette_anchor(ctx);
        egui::Area::new(egui::Id::new("palette"))
            .order(egui::Order::Foreground)
            .anchor(egui::Align2::CENTER_TOP, anchor)
            .show(ctx, |ui| {
                egui::Frame::popup(ui.style())
                    .fill(self.theme.panel())
                    .stroke(egui::Stroke::new(1.0, self.theme.panel_stroke()))
                    .corner_radius(egui::CornerRadius::same(8))
                    .inner_margin(egui::Margin::same(10))
                    .show(ui, |ui| {
                        ui.set_width(width);

                        let response = ui.add_sized(
                            [width, 26.0],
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
                            .max_height(320.0)
                            .show(ui, |ui| {
                                if entries.is_empty() {
                                    let title = self.localizer.tr("palette-empty");
                                    let body = self.localizer.tr("palette-empty-body");
                                    crate::ui_kit::empty_state(
                                        ui, self.theme, &title, &body, 140.0, None,
                                    );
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
                                        egui::vec2(width, 22.0),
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
                                .size(10.5)
                                .color(self.theme.text_tertiary()),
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

    /// The rows matching `query`, with the cancel row first while armed.
    fn palette_entries(&self, query: &str) -> Vec<(String, String, crate::palette::PaletteAction)> {
        let mut entries = crate::palette::catalogue_for(self.mode)
            .into_iter()
            .filter_map(|row| {
                let (label, hint) = self.palette_label(row);
                crate::palette::matches(&row, &label, &hint, query)
                    .then_some((label, hint, row.action))
            })
            .collect::<Vec<_>>();
        // One row drops whatever owns the next click. It sits at the top so an
        // armed command's escape does not need a scroll through the catalogue.
        if self.armed().is_some() {
            entries.insert(
                0,
                (
                    self.localizer.tr("palette-cancel-armed"),
                    String::new(),
                    crate::palette::PaletteAction::Cancel,
                ),
            );
        }
        entries
    }
}
