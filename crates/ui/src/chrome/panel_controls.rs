//! Panel-header hide buttons and the vertical tabs left by hidden sides.

use crate::layout::hidden_panel_key;
use crate::*;

/// The small chevron button in a panel header that hides its side stack.
pub(crate) fn side_collapse_button(ui: &mut egui::Ui, theme: Theme, left: bool) -> egui::Response {
    let icon = if left {
        fonts::ICON_CHEVRON_LEFT
    } else {
        fonts::ICON_CHEVRON_RIGHT
    };
    let response = crate::widgets::bordered_button_sized(
        ui,
        egui::vec2(20.0, 18.0),
        egui::Button::new(
            egui::RichText::new(icon)
                .size(10.5)
                .color(theme.accent_strong()),
        )
        .fill(theme.accent_soft())
        .min_size(egui::vec2(20.0, 18.0)),
        egui::Stroke::new(1.0, theme.accent_line()),
        4,
    );
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// [`side_collapse_button`] with its tooltip, returning whether it was clicked.
pub(crate) fn side_collapse_button_hinted(
    ui: &mut egui::Ui,
    theme: Theme,
    left: bool,
    hint: &str,
) -> bool {
    side_collapse_button(ui, theme, left)
        .on_hover_text(hint)
        .clicked()
}

impl Shell {
    /// Tooltip for a panel header's hide button.
    pub(crate) fn panel_hide_hint(&self, left: bool) -> String {
        let key = if left {
            "panel-hide-left"
        } else {
            "panel-hide-right"
        };
        let keys = self
            .shortcut_hint(if left {
                crate::shortcuts::Shortcut::LeftStack
            } else {
                crate::shortcuts::Shortcut::RightStack
            })
            .unwrap_or_default();
        self.localizer.tr_args(key, &[("keys", keys)])
    }

    /// Tooltip for a collapsed side tab.
    pub(crate) fn panel_show_hint(&self, left: bool) -> String {
        let panels = self.localizer.tr(hidden_panel_key(self.mode, left));
        let keys = self
            .shortcut_hint(if left {
                crate::shortcuts::Shortcut::LeftStack
            } else {
                crate::shortcuts::Shortcut::RightStack
            })
            .unwrap_or_default();
        let key = if left {
            "panel-show-left"
        } else {
            "panel-show-right"
        };
        self.localizer
            .tr_args(key, &[("panels", panels.to_owned()), ("keys", keys)])
    }

    /// Draws the hide button on the side the panel belongs to.
    pub(crate) fn panel_hide_button(&mut self, ui: &mut egui::Ui, left: bool) {
        let hint = self.panel_hide_hint(left);
        if side_collapse_button(ui, self.theme, left)
            .on_hover_text(hint)
            .clicked()
        {
            if left {
                self.layout.left.collapsed = true;
            } else {
                self.layout.right.collapsed = true;
            }
        }
    }

    /// The vertical tab at a collapsed side: arrow on top, the hidden panel
    /// names below it turned 90° clockwise so they read top to bottom in the
    /// same order as the panels.
    pub(crate) fn edge_stub(
        &mut self,
        ctx: &egui::Context,
        screen: egui::Rect,
        top: f32,
        left: bool,
    ) {
        let collapsed = if left {
            self.layout.left.collapsed
        } else {
            self.layout.right.collapsed
        };
        if !collapsed {
            return;
        }
        let label = self
            .localizer
            .tr(hidden_panel_key(self.mode, left))
            .to_owned();
        let hint = self.panel_show_hint(left);
        let font = egui::FontId::proportional(10.5);
        let color = self.theme.text();
        let galley = ctx.fonts_mut(|fonts| fonts.layout_no_wrap(label.clone(), font, color));
        let width = 28.0;
        let arrow_height = 26.0;
        let max_height = (screen.max.y - top - 32.0).max(80.0);
        let height = (arrow_height + galley.size().x + 12.0).min(max_height);
        let x = if left {
            screen.min.x + 2.0
        } else {
            screen.max.x - width - 2.0
        };
        let y = top + 10.0;
        let id = if left { "stub-left" } else { "stub-right" };
        let theme = self.theme;
        let mut clicked = false;
        egui::Area::new(egui::Id::new(id))
            .fixed_pos(egui::pos2(x, y))
            .order(egui::Order::Middle)
            .show(ctx, |ui| {
                let (rect, response) =
                    ui.allocate_exact_size(egui::vec2(width, height), egui::Sense::click());
                let painter = ui.painter_at(rect);
                painter.rect_filled(rect, 4.0, theme.panel());
                painter.rect_stroke(
                    rect,
                    4.0,
                    egui::Stroke::new(1.0, theme.panel_stroke()),
                    egui::StrokeKind::Inside,
                );
                let arrow = egui::pos2(rect.center().x, rect.top() + 13.0);
                let points = if left {
                    vec![
                        arrow + egui::vec2(-2.0, -4.0),
                        arrow + egui::vec2(2.5, 0.0),
                        arrow + egui::vec2(-2.0, 4.0),
                    ]
                } else {
                    vec![
                        arrow + egui::vec2(2.0, -4.0),
                        arrow + egui::vec2(-2.5, 0.0),
                        arrow + egui::vec2(2.0, 4.0),
                    ]
                };
                painter.add(egui::Shape::convex_polygon(
                    points,
                    theme.accent_strong(),
                    egui::Stroke::NONE,
                ));
                let text_center = egui::pos2(
                    rect.center().x,
                    rect.top() + arrow_height + (rect.height() - arrow_height) * 0.5,
                );
                let anchor = egui::Align2::CENTER_CENTER
                    .pos_in_rect(&galley.rect)
                    .to_vec2();
                let text = egui::epaint::TextShape::new(text_center - anchor, galley, color)
                    .with_angle_and_anchor(
                        std::f32::consts::FRAC_PI_2,
                        egui::Align2::CENTER_CENTER,
                    );
                painter.add(egui::Shape::Text(text));
                clicked = response.on_hover_text(hint).clicked();
            });
        if clicked {
            if left {
                self.layout.left.collapsed = false;
            } else {
                self.layout.right.collapsed = false;
            }
        }
    }
}
