//! A drop-down selector whose list stays above every window.
//!
//! `egui::ComboBox` opens its popup on the foreground order, the same order a
//! floating window uses. When the combo sits inside such a window, the popup
//! opens *under* the window: it is there, but hidden by the window body except
//! for a row that sticks out below it. This is the same failure the layer theme
//! menu fixed locally; this selector is the shared replacement for every
//! `ComboBox` in the interface. It paints the same button and popup, but opens
//! the list in the tooltip order, above every foreground window.

use eframe::egui;
use egui::{
    Align2, Id, IdSalt, InnerResponse, Response, Sense, Shape, TextWrapMode, Ui, UiBuilder, Vec2,
    WidgetInfo, WidgetText, WidgetType, epaint, vec2,
};

/// Starts a dropdown selector identified by a persistent id salt.
pub(crate) fn dropdown(id_salt: impl egui::AsIdSalt) -> Dropdown {
    Dropdown {
        id_salt: IdSalt::new(id_salt),
        selected_text: WidgetText::default(),
        width: None,
        wrap_mode: None,
    }
}

/// Builder for [`dropdown`], mirroring the parts of `egui::ComboBox` the
/// interface uses.
#[must_use = "You should call `.show_ui(...)`"]
pub(crate) struct Dropdown {
    id_salt: IdSalt,
    selected_text: WidgetText,
    width: Option<f32>,
    wrap_mode: Option<TextWrapMode>,
}

impl Dropdown {
    /// What the closed button shows.
    pub(crate) fn selected_text(mut self, text: impl Into<WidgetText>) -> Self {
        self.selected_text = text.into();
        self
    }

    /// Outer width of the button, and the minimum width of the list.
    pub(crate) fn width(mut self, width: f32) -> Self {
        self.width = Some(width);
        self
    }

    /// How the selected text wraps (or truncates) in the button.
    pub(crate) fn wrap_mode(mut self, wrap_mode: TextWrapMode) -> Self {
        self.wrap_mode = Some(wrap_mode);
        self
    }

    /// Shows the selector; `menu_contents` draws the rows of the open list.
    pub(crate) fn show_ui<R>(
        self,
        ui: &mut Ui,
        menu_contents: impl FnOnce(&mut Ui) -> R,
    ) -> InnerResponse<Option<R>> {
        // `ComboBox` lays its button out in a horizontal child; keeping that
        // wrapper preserves the sizing in vertical layouts and grid cells.
        ui.horizontal(|ui| self.show_in_row(ui, menu_contents))
            .inner
    }

    fn show_in_row<R>(
        self,
        ui: &mut Ui,
        menu_contents: impl FnOnce(&mut Ui) -> R,
    ) -> InnerResponse<Option<R>> {
        let Self {
            id_salt,
            selected_text,
            width,
            wrap_mode,
        } = self;
        let button_id = ui.make_persistent_id(id_salt);
        let popup_id = button_id.with("popup");
        let is_popup_open = egui::Popup::is_id_open(ui.ctx(), popup_id);
        let wrap_mode = wrap_mode.unwrap_or_else(|| ui.wrap_mode());
        let margin = ui.spacing().button_padding;
        let button_response = button_frame(ui, button_id, is_popup_open, Sense::click(), |ui| {
            let icon_spacing = ui.spacing().icon_spacing;
            let icon_size = Vec2::splat(ui.spacing().icon_width);
            let minimum_width = width.unwrap_or_else(|| ui.spacing().combo_width) - 2.0 * margin.x;
            let wrap_width = if wrap_mode == TextWrapMode::Extend {
                f32::INFINITY
            } else {
                ui.available_width() - icon_spacing - icon_size.x
            };
            let galley = selected_text.clone().into_galley(
                ui,
                Some(wrap_mode),
                wrap_width,
                egui::TextStyle::Button,
            );
            let actual_width = (galley.size().x + icon_spacing + icon_size.x).max(minimum_width);
            let actual_height = galley.size().y.max(icon_size.y);
            let (_, rect) = ui.allocate_space(Vec2::new(actual_width, actual_height));
            let button_rect = ui.min_rect().expand2(ui.spacing().button_padding);
            let response = ui.interact(button_rect, button_id, Sense::click());
            if ui.is_rect_visible(rect) {
                let icon_rect = Align2::RIGHT_CENTER.align_size_within_rect(icon_size, rect);
                let visuals = if is_popup_open {
                    &ui.visuals().widgets.open
                } else {
                    ui.style().interact(&response)
                };
                paint_default_icon(ui, icon_rect.expand(visuals.expansion), visuals);
                let text_rect = Align2::LEFT_CENTER.align_size_within_rect(galley.size(), rect);
                ui.painter()
                    .galley(text_rect.min, galley, visuals.text_color());
            }
        });
        let height = ui.spacing().combo_height;
        let inner = egui::Popup::menu(&button_response)
            .id(popup_id)
            .kind(egui::PopupKind::Tooltip)
            .width(button_response.rect.width())
            .close_behavior(egui::PopupCloseBehavior::CloseOnClick)
            .show(|ui| {
                ui.set_min_width(ui.available_width());
                egui::ScrollArea::vertical()
                    .max_height(height)
                    .show(ui, |ui| {
                        ui.style_mut().wrap_mode = Some(TextWrapMode::Extend);
                        menu_contents(ui)
                    })
                    .inner
            })
            .map(|r| r.inner);
        button_response.widget_info(|| {
            let mut info = WidgetInfo::new(WidgetType::ComboBox);
            info.enabled = ui.is_enabled();
            info.current_text_value = Some(selected_text.text().to_owned());
            info
        });
        InnerResponse {
            inner,
            response: button_response,
        }
    }
}

/// The button frame: reserved background, padded content, click target.
fn button_frame(
    ui: &mut Ui,
    id: Id,
    is_popup_open: bool,
    sense: Sense,
    add_contents: impl FnOnce(&mut Ui),
) -> Response {
    let where_to_put_background = ui.painter().add(Shape::Noop);
    let margin = ui.spacing().button_padding;
    let interact_size = ui.spacing().interact_size;
    let mut outer_rect = ui.available_rect_before_wrap();
    outer_rect.set_height(outer_rect.height().max(interact_size.y));
    let inner_rect = outer_rect.shrink2(margin);
    let mut content_ui = ui.new_child(UiBuilder::new().max_rect(inner_rect));
    add_contents(&mut content_ui);
    let mut outer_rect = content_ui.min_rect().expand2(margin);
    outer_rect.set_height(outer_rect.height().max(interact_size.y));
    let response = ui.interact(outer_rect, id, sense);
    if ui.is_rect_visible(outer_rect) {
        let visuals = if is_popup_open {
            &ui.visuals().widgets.open
        } else {
            ui.style().interact(&response)
        };
        ui.painter().set(
            where_to_put_background,
            epaint::RectShape::new(
                outer_rect.expand(visuals.expansion),
                visuals.corner_radius,
                visuals.weak_bg_fill,
                visuals.bg_stroke,
                egui::StrokeKind::Inside,
            ),
        );
    }
    ui.advance_cursor_after_rect(outer_rect);
    response
}

/// Downward chevron, the same triangle `ComboBox` paints.
fn paint_default_icon(ui: &Ui, rect: egui::Rect, visuals: &egui::style::WidgetVisuals) {
    let rect = egui::Rect::from_center_size(
        rect.center(),
        vec2(rect.width() * 0.7, rect.height() * 0.45),
    );
    ui.painter().add(Shape::convex_polygon(
        vec![rect.left_top(), rect.right_top(), rect.center_bottom()],
        visuals.fg_stroke.color,
        egui::Stroke::NONE,
    ));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_dropdown_list_opens_above_a_foreground_window_and_selects() {
        use egui_kittest::Harness;
        use egui_kittest::kittest::Queryable;

        struct Probe {
            chosen: &'static str,
        }
        let mut harness = Harness::builder()
            .with_size(egui::vec2(700.0, 500.0))
            .build_ui_state(
                |ui, state: &mut Probe| {
                    let ctx = ui.ctx().clone();
                    egui::Window::new("Editor")
                        .order(egui::Order::Foreground)
                        .show(&ctx, |ui| {
                            let mut chosen = state.chosen;
                            dropdown("probe")
                                .selected_text(chosen)
                                .width(160.0)
                                .show_ui(ui, |ui| {
                                    for option in ["Plain", "Radius inverted"] {
                                        ui.selectable_value(&mut chosen, option, option);
                                    }
                                });
                            state.chosen = chosen;
                        });
                },
                Probe { chosen: "Plain" },
            );
        harness.run();
        harness.get_by_role(egui::accesskit::Role::ComboBox).click();
        harness.run();
        let option = harness.get_by_label("Radius inverted");
        let layer = harness
            .ctx
            .layer_id_at(option.rect().center())
            .expect("an option has a layer");
        assert_eq!(
            layer.order,
            egui::Order::Tooltip,
            "the list is above the foreground window"
        );
        option.click();
        harness.run();
        assert_eq!(harness.state().chosen, "Radius inverted");
    }
}
