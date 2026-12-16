//! Chrome widgets that do not know about the shell.
//!
//! Every function here draws a small piece of the interface and returns what
//! the user picked; the shell decides what that means. The split is what makes
//! the widgets testable with `egui_kittest`: no GPU, no board, no window.

use super::*;

/// A floating window, above the chrome and the dividers.
///
/// egui's `Window` sits on the middle order by default, which is the order the
/// panels and the top bar use: a window could then be covered by the divider
/// strips, and a drag that crossed one would resize the panel behind it. The
/// foreground order keeps every window above the chrome, which is also what the
/// splitter's layer check relies on. Menus, popups and tooltips are raised
/// above a window when they open.
pub(crate) fn window_above_chrome(title: impl Into<egui::WidgetText>) -> egui::Window<'static> {
    egui::Window::new(title).order(egui::Order::Foreground)
}

/// A floating window that reopens where it was last left.
///
/// egui remembers a window's place for the session; the layout keeps it across
/// runs, because a technician who parks the reports window on the second screen
/// expects to find it there tomorrow. A window that has never been moved keeps
/// the anchored place it was designed with, and egui still constrains a
/// remembered rectangle onto the visible screen when the monitor has changed.
///
/// The caller keeps the result of [`window_rect`] in the layout. A body that
/// fills the frame — a table or a scroll area, as the editors have — keeps the
/// height it was given; a body that is only a row of fields still shrink-wraps,
/// which is what egui does for every window.
pub(crate) fn floating_window(
    remembered: Option<[f32; 4]>,
    id: &'static str,
    title: impl Into<egui::WidgetText>,
    size: [f32; 2],
) -> egui::Window<'static> {
    let window = window_above_chrome(title)
        .id(egui::Id::new(("floating-window", id)))
        .resizable(true);
    match remembered {
        // `default_rect` sets the outer rect, the same rectangle `window_rect`
        // reads back, so a window reopens at exactly the size it closed at.
        Some([x, y, width, height]) => window.default_rect(egui::Rect::from_min_size(
            egui::pos2(x, y),
            egui::vec2(width, height),
        )),
        None => window
            .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
            .default_size(size),
    }
}

/// The rectangle a shown window ended on, in the layout's order.
pub(crate) fn window_rect<R>(shown: &Option<egui::InnerResponse<R>>) -> Option<[f32; 4]> {
    let rect = shown.as_ref()?.response.rect;
    Some([rect.min.x, rect.min.y, rect.width(), rect.height()])
}

/// The width a scroll area keeps for its bar.
///
/// A floating bar is painted over the content, so its width and inner margin
/// have to come out of the content; a solid bar already allocates its own
/// width, which `ScrollStyle::allocated_width` reports.
pub(crate) fn scroll_bar_width(scroll: &egui::style::ScrollStyle) -> f32 {
    if scroll.floating {
        scroll.bar_width + scroll.bar_inner_margin
    } else {
        scroll.allocated_width()
    }
}

/// The width a scroll area's content may use once the bar is kept clear.
///
/// A width below the bar clamps to zero rather than going negative, which egui
/// would read as unbounded.
pub(crate) fn scroll_content_width(available: f32, scroll: &egui::style::ScrollStyle) -> f32 {
    (available - scroll_bar_width(scroll)).max(0.0)
}

/// The gap between a button and the side list it opens, in points.
const SIDE_MENU_GAP: f32 = 5.0;

/// How far outside a rectangle the pointer still counts as inside it.
///
/// The pointer crosses the gap between the button and the list over a frame or
/// two. Without the slack a slow or diagonal move spends a frame between the
/// two rectangles, and the list closes under the hand that was reaching for it.
const SIDE_MENU_SLACK: f32 = 4.0;

/// A button whose list opens centred under it, outside a menu bar.
///
/// `SubMenuButton` only holds together inside a menu: it measures the pointer
/// against the enclosing menu's rectangle, and the ribbon is not a menu, so the
/// list closed the moment the pointer left the button. This is a `Popup` with
/// its own open state instead: it opens on hover or click and closes only once
/// the pointer is outside both the button and the list, with a few points of
/// slack for the gap. Clicks inside land on the rows, which close it themselves.
///
/// The caller draws the button and passes its response: a ribbon cell is
/// painted rather than built as an [`egui::Button`], and the list has to open
/// from the same response the click came from.
/// A list opened from the keyboard has no pointer to follow, so it waits for a
/// click outside or Escape instead of closing under a parked mouse.
pub(crate) fn side_menu(
    ui: &mut egui::Ui,
    response: egui::Response,
    content: impl FnOnce(&mut egui::Ui),
) -> egui::Response {
    let ctx = ui.ctx().clone();
    let id = response.id.with("side-menu");
    let was_open = egui::Popup::is_id_open(&ctx, id);
    let pointer = ctx.pointer_hover_pos();
    let list = ctx.read_response(id).map(|shown| shown.rect);
    let over_button =
        pointer.is_some_and(|pos| response.rect.expand(SIDE_MENU_SLACK).contains(pos));
    let over_list = pointer
        .is_some_and(|pos| list.is_some_and(|rect| rect.expand(SIDE_MENU_SLACK).contains(pos)));
    let over_either = over_button || over_list;

    // Follow the pointer only when it opened the list: a keyboard click leaves
    // the mouse parked, and following it would close the list before the first
    // Tab.
    let pointer_key = id.with("pointer");
    let follows_pointer = ctx.data_mut(|data| data.get_temp::<bool>(pointer_key).unwrap_or(false));
    if response.clicked() && !response.hovered() {
        ctx.data_mut(|data| data.insert_temp(pointer_key, false));
    } else if over_either {
        ctx.data_mut(|data| data.insert_temp(pointer_key, true));
    }

    let set_open = if !was_open {
        (!ui.is_sizing_pass() && (response.hovered() || response.clicked())).then_some(true)
    } else if follows_pointer && pointer.is_some() && !over_either {
        Some(false)
    } else {
        None
    };

    egui::Popup::from_response(&response)
        .id(id)
        .kind(egui::PopupKind::Menu)
        .align(egui::RectAlign::BOTTOM)
        .gap(SIDE_MENU_GAP)
        .layout(egui::Layout::top_down_justified(egui::Align::Min))
        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
        .style(egui::containers::menu::menu_style)
        .frame(egui::Frame::menu(ui.style()))
        .open_memory(set_open.map(egui::SetOpenCommand::Bool))
        .show(content);

    response
}

/// Builds one row per board layer, with visibility taken from `visible`.
pub(crate) fn layer_rows(board: &Board, visible: &[bool]) -> Vec<LayerRow> {
    board
        .layers
        .iter()
        .zip(visible.iter())
        .map(|(layer, visible)| LayerRow::for_layer(layer, *visible))
        .collect()
}

/// Colour a severity is drawn in.
pub(crate) fn severity_colour(theme: &Theme, severity: etcharion_dfm::Severity) -> egui::Color32 {
    match severity {
        etcharion_dfm::Severity::Error => theme.danger(),
        etcharion_dfm::Severity::Warning => theme.warn(),
        etcharion_dfm::Severity::Info => theme.text_secondary(),
    }
}

/// One rule with every finding filed under it.
///
/// A clearance rule already reports one finding per layer with a count, and a
/// board can still produce dozens of such findings for the same rule; the
/// checklist folds them into one row so the list stays a list of problems, not
/// a list of instances.
pub(crate) struct FindingGroup {
    /// Rule identifier, dotted.
    pub(crate) rule: String,
    /// Severity of the rule.
    pub(crate) severity: etcharion_dfm::Severity,
    /// Sum of the members' counts.
    pub(crate) count: usize,
    /// Instances the members stand for that a waiver accepted, summed.
    pub(crate) waived: usize,
    /// Worst measurement among the members, in nanometres.
    pub(crate) measured_nm: i64,
    /// Limit of the worst member.
    pub(crate) limit_nm: i64,
    /// Finding indexes, in report order.
    pub(crate) members: Vec<usize>,
    /// Layers the members sit on, in report order, for the per-layer waive.
    pub(crate) layers: Vec<String>,
}

/// Folds the included findings into one group per rule, keeping report order.
pub(crate) fn group_findings(
    report: &etcharion_dfm::Report,
    included: &[usize],
) -> Vec<FindingGroup> {
    let mut groups: Vec<FindingGroup> = Vec::new();
    for &index in included {
        let Some(finding) = report.findings.get(index) else {
            continue;
        };
        let waived = if report.is_waived(index) {
            finding.count
        } else {
            0
        };
        if let Some(group) = groups.iter_mut().find(|group| group.rule == finding.rule) {
            group.count += finding.count;
            group.waived += waived;
            group.members.push(index);
            if !finding.layer.is_empty() && !group.layers.contains(&finding.layer) {
                group.layers.push(finding.layer.clone());
            }
            if finding.measured_nm < group.measured_nm {
                group.measured_nm = finding.measured_nm;
                group.limit_nm = finding.limit_nm;
            }
        } else {
            groups.push(FindingGroup {
                rule: finding.rule.clone(),
                severity: finding.severity,
                count: finding.count,
                waived,
                measured_nm: finding.measured_nm,
                limit_nm: finding.limit_nm,
                members: vec![index],
                layers: if finding.layer.is_empty() {
                    Vec::new()
                } else {
                    vec![finding.layer.clone()]
                },
            });
        }
    }
    groups
}

/// The checklist header; see [`crate::finding_rows`].
pub(crate) use crate::finding_rows::finding_summary;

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

/// A button whose border is painted over it rather than given to the button.
///
/// `button_style` subtracts the *state's* stroke width from the inner margin,
/// so a widget that keeps the theme's own border is the same size in every
/// state. A constant border handed to the button breaks that sum: the button
/// becomes two pixels wider the moment the pointer touches it, every neighbour
/// in the row shifts, the pointer slides off it, it shrinks back - the row
/// oscillates between two layouts at frame rate.
pub(crate) fn bordered_button(
    ui: &mut egui::Ui,
    button: egui::Button<'static>,
    stroke: egui::Stroke,
    corner: u8,
) -> egui::Response {
    let response = ui.add(button.corner_radius(corner));
    ui.painter()
        .rect_stroke(response.rect, corner, stroke, egui::StrokeKind::Inside);
    response
}

/// A button of a fixed size whose border is painted over it.
///
/// The sized twin of [`bordered_button`]: `add_sized` sets the box, and the
/// border is drawn inside it instead of widening it.
pub(crate) fn bordered_button_sized(
    ui: &mut egui::Ui,
    size: egui::Vec2,
    button: egui::Button<'static>,
    stroke: egui::Stroke,
    corner: u8,
) -> egui::Response {
    let response = ui.add_sized(size, button.corner_radius(corner));
    ui.painter()
        .rect_stroke(response.rect, corner, stroke, egui::StrokeKind::Inside);
    response
}

/// [`bordered_button`] that can be disabled, for a dialog's primary action.
pub(crate) fn bordered_enabled(
    ui: &mut egui::Ui,
    enabled: bool,
    button: egui::Button<'static>,
    stroke: egui::Stroke,
    corner: u8,
) -> egui::Response {
    ui.add_enabled_ui(enabled, |ui| bordered_button(ui, button, stroke, corner))
        .inner
}

/// A dialog's primary and cancel buttons, right-aligned over a separator.
///
/// The primary action is the bordered button on the right and Cancel sits to its
/// left; the separator and the spacing around it are the same in every dialog.
/// The caller keeps the meaning of each click, so a dialog whose primary only
/// arms a tool still reads the same response.
pub(crate) fn dialog_footer(
    ui: &mut egui::Ui,
    theme: &Theme,
    localizer: &Localizer,
    primary: &str,
    primary_width: f32,
) -> (bool, bool) {
    let mut primary_clicked = false;
    let mut cancel_clicked = false;
    ui.add_space(12.0);
    ui.separator();
    ui.add_space(6.0);
    ui.horizontal(|ui| {
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if bordered_button(
                ui,
                egui::Button::new(egui::RichText::new(primary).size(12.0))
                    .min_size(egui::vec2(primary_width, 28.0))
                    .fill(theme.accent_soft()),
                egui::Stroke::new(1.0, theme.accent_line()),
                4,
            )
            .clicked()
            {
                primary_clicked = true;
            }
            if ui
                .add(
                    egui::Button::new(egui::RichText::new(localizer.tr("cancel")).size(12.0))
                        .min_size(egui::vec2(86.0, 28.0)),
                )
                .clicked()
            {
                cancel_clicked = true;
            }
        });
    });
    (primary_clicked, cancel_clicked)
}

/// A dialog's plain primary and cancel buttons over a separator.
///
/// The unframed twin of [`dialog_footer`], for the dialogs that ask rather than
/// confirm: Cancel on the left, Apply right-aligned, the same order and the same
/// two keys in every one of them. The caller keeps the meaning of each click.
pub(crate) fn plain_dialog_footer(ui: &mut egui::Ui, localizer: &Localizer) -> (bool, bool) {
    let mut apply = false;
    let mut cancel = false;
    ui.separator();
    ui.horizontal(|ui| {
        if ui.button(localizer.tr("cancel")).clicked() {
            cancel = true;
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui.button(localizer.tr("action-apply")).clicked() {
                apply = true;
            }
        });
    });
    (apply, cancel)
}

/// One millimetre drag value with the dock's three decimals and unit suffix.
///
/// The speed and the range are the only things that differ between the length
/// fields, so they stay arguments; the suffix and the decimals are the same
/// everywhere.
pub(crate) fn mm_drag<T: egui::emath::Numeric>(
    ui: &mut egui::Ui,
    value: &mut T,
    range: std::ops::RangeInclusive<T>,
    speed: f64,
) -> egui::Response {
    ui.add(
        egui::DragValue::new(value)
            .speed(speed)
            .range(range)
            .max_decimals(3)
            .suffix(" mm"),
    )
}

/// One frame of a numeric field's edit, for a single undo step per gesture.
///
/// A `DragValue` changes its value on every frame the pointer moves, so a field
/// that commits on `changed()` writes one step per frame. This keeps the value
/// live while the pointer owns it and lets the caller commit only when the
/// gesture settles: a typed value or an arrow key on the frame it changed, a
/// drag on its release. The same reading works for [`mm_drag`] and a plain
/// `DragValue`.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct DragField {
    began: bool,
    dragging: bool,
    settled: bool,
}

impl DragField {
    /// Reads one frame of the field's response.
    pub(crate) fn observe(&mut self, response: &egui::Response) {
        self.began |= response.drag_started();
        self.dragging = response.dragged();
        if response.drag_stopped() {
            self.dragging = false;
            self.settled = true;
        } else if response.changed() && !response.dragged() {
            self.settled = true;
        }
    }

    /// Whether a drag began on this frame.
    #[must_use]
    pub(crate) fn began(&self) -> bool {
        self.began
    }

    /// Whether the pointer still owns the field.
    #[must_use]
    pub(crate) fn dragging(&self) -> bool {
        self.dragging
    }

    /// Whether the edit settled on this frame: a release, a typed value or a
    /// key press.
    #[must_use]
    pub(crate) fn settled(&self) -> bool {
        self.settled
    }
}

/// One caption in a table header, with extra space placed before it.
pub(crate) struct HeaderCaption {
    key: &'static str,
    gap: f32,
}

impl HeaderCaption {
    pub(crate) const fn new(key: &'static str) -> Self {
        Self { key, gap: 0.0 }
    }

    /// The same caption with `gap` pixels of space before it.
    pub(crate) const fn with_gap(mut self, gap: f32) -> Self {
        self.gap = gap;
        self
    }
}

/// A table header: captions on the left, captions on the right, a separator.
///
/// The captions are uppercased at the tertiary size the dock uses everywhere.
/// In `right` the order is the one the right-to-left layout wants: the first
/// caption is the rightmost.
pub(crate) fn column_header(
    ui: &mut egui::Ui,
    theme: &Theme,
    localizer: &Localizer,
    left: &[HeaderCaption],
    right: &[HeaderCaption],
) {
    let caption = |ui: &mut egui::Ui, key: &str| {
        ui.label(
            egui::RichText::new(localizer.tr(key).to_uppercase())
                .size(9.0)
                .color(theme.text_tertiary()),
        );
    };
    ui.horizontal(|ui| {
        for item in left {
            if item.gap > 0.0 {
                ui.add_space(item.gap);
            }
            caption(ui, item.key);
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            for item in right {
                if item.gap > 0.0 {
                    ui.add_space(item.gap);
                }
                caption(ui, item.key);
            }
        });
    });
    ui.separator();
}

/// A chip that shows a choice: filled and bordered when on, plain otherwise.
///
/// The mode chips, the snap toggles and the unit picker share one look, so a
/// filled chip always means "this is the current state" and never just "this is
/// a button".
pub(crate) fn toggle_chip(
    ui: &mut egui::Ui,
    theme: Theme,
    on: bool,
    label: impl Into<String>,
) -> egui::Response {
    bordered_button(
        ui,
        egui::Button::new(egui::RichText::new(label.into()).size(10.5).color(if on {
            theme.accent_strong()
        } else {
            theme.text_secondary()
        }))
        .fill(if on {
            theme.accent_soft()
        } else {
            egui::Color32::TRANSPARENT
        })
        .min_size(egui::vec2(0.0, 19.0)),
        egui::Stroke::new(
            1.0,
            if on {
                theme.accent_line()
            } else {
                egui::Color32::TRANSPARENT
            },
        ),
        4,
    )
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
        let response = bordered_button(
            ui,
            egui::Button::new(text)
                .fill(if selected {
                    theme.accent_soft()
                } else {
                    egui::Color32::TRANSPARENT
                })
                .min_size(egui::vec2(44.0, 26.0)),
            egui::Stroke::new(
                1.0,
                if selected {
                    theme.accent_line()
                } else {
                    egui::Color32::TRANSPARENT
                },
            ),
            4,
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

#[cfg(test)]
mod tests {
    use super::*;
    #[cfg(feature = "snapshots")]
    use crate::finding_rows::finding_group_row;
    use egui_kittest::Harness;
    use egui_kittest::kittest::Queryable;

    fn localizer() -> Localizer {
        crate::test_support::english()
    }

    /// One frame of a floating window, recording where it ended.
    ///
    /// The body fills the frame the way the real dialogs do — their tables and
    /// scroll areas take the height they are given, which is what lets a window
    /// keep the height it was resized to. A label alone would shrink-wrap.
    fn probe(ui: &mut egui::Ui, place: &mut Option<[f32; 4]>) {
        let mut open = true;
        let window = floating_window(*place, "probe", "Probe", [300.0, 200.0]);
        let shown = window.open(&mut open).show(ui.ctx(), |ui| {
            let room = ui.available_size();
            ui.allocate_space(room);
        });
        if let Some(rect) = window_rect(&shown) {
            *place = Some(rect);
        }
    }

    #[test]
    fn a_floating_window_reopens_where_it_was_left() {
        // The first run has nothing to go on and anchors in the middle.
        let mut first = Harness::new_ui_state(probe, None);
        first.run();
        let kept = first.state().expect("the window was shown");
        drop(first);
        // A later run, given the rectangle the earlier one closed on, opens
        // there instead of in the middle: this is what survives a restart.
        let mut second = Harness::new_ui_state(probe, Some(kept));
        second.run();
        let back = second.state().expect("the window was shown");
        for (before, after) in kept.iter().zip(back.iter()) {
            assert!(
                (before - after).abs() < 1.0,
                "the window forgot its place: {kept:?} then {back:?}"
            );
        }
    }

    #[test]
    fn a_floating_window_takes_the_size_and_place_it_is_given() {
        let mut harness = Harness::new_ui_state(probe, Some([11.0, 22.0, 340.0, 210.0]));
        harness.run();
        let placed = harness.state().expect("the window was shown");
        assert!(
            (placed[0] - 11.0).abs() < 1.0 && (placed[1] - 22.0).abs() < 1.0,
            "the window ignored its place: {placed:?}"
        );
        assert!(
            (placed[2] - 340.0).abs() < 2.0 && (placed[3] - 210.0).abs() < 2.0,
            "the window ignored its size: {placed:?}"
        );
    }

    #[test]
    fn a_toggle_chip_flips_on_a_click_and_keeps_its_width() {
        // On and off are the same size: a filled chip that grew would shift the
        // row the moment it is switched, which is when the eye is on it.
        let mut harness = Harness::new_ui_state(
            |ui, on: &mut bool| {
                Theme::Dark.apply(ui.ctx());
                if toggle_chip(ui, Theme::Dark, *on, "Grid").clicked() {
                    *on = !*on;
                }
            },
            false,
        );
        harness.run();
        assert!(!*harness.state(), "the chip started on");
        let off = harness.get_by_label("Grid").rect();
        harness.get_by_label("Grid").click();
        harness.run();
        assert!(*harness.state(), "the click did not flip the chip");
        let on = harness.get_by_label("Grid").rect();
        assert!(
            (off.width() - on.width()).abs() < 0.5,
            "the filled chip is wider: {off:?} then {on:?}"
        );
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
        assert_eq!(*harness.state(), Mode::Dfm);

        harness.get_by_label("CAM").click();
        harness.run();
        assert_eq!(*harness.state(), Mode::Cam);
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
    fn the_dark_rule_group_snapshot_matches() {
        let group = FindingGroup {
            rule: "copper.spacing".to_owned(),
            severity: etcharion_dfm::Severity::Error,
            count: 12,
            waived: 0,
            measured_nm: 90_000,
            limit_nm: 100_000,
            members: vec![0],
            layers: vec!["F.Cu".to_owned()],
        };
        let localizer = localizer();
        let mut harness = Harness::builder()
            .with_size(egui::vec2(430.0, 32.0))
            .with_theme(egui::Theme::Dark)
            .wgpu()
            .build_ui(move |ui| {
                finding_group_row(ui, &group, true, &localizer, &Theme::Dark);
            });
        harness.run();
        harness.snapshot("finding_group_dark");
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

    /// A toolbar button and the list it opens beside it.
    fn side_menu_probe(ui: &mut egui::Ui, picked: &mut bool) {
        let origin = "Space origin";
        let reset = "Reset origins";
        let response = ui.add(egui::Button::new("Origins"));
        side_menu(ui, response, |ui| {
            if ui.button(origin).clicked() {
                *picked = true;
                ui.close();
            }
            let _ = ui.button(reset);
        });
    }

    #[test]
    fn the_side_menu_stays_open_while_the_pointer_crosses_into_it() {
        let mut harness = Harness::builder()
            .with_size(egui::vec2(500.0, 300.0))
            .build_ui_state(
                |ui, picked: &mut bool| {
                    ui.horizontal(|ui| {
                        ui.add_space(200.0);
                        side_menu_probe(ui, picked);
                    });
                },
                false,
            );
        harness.run();

        harness.get_by_label("Origins").hover();
        harness.run();
        assert!(
            harness.query_by_label("Space origin").is_some(),
            "hovering the button did not open the list"
        );
        let button = harness.get_by_label("Origins").rect();
        let item = harness.get_by_label("Space origin").rect();
        assert!(
            item.top() >= button.bottom(),
            "the list opened beside the button"
        );
        assert!(
            (item.center().x - button.center().x).abs() <= 1.0,
            "the list is not centred under the button: {button:?} / {item:?}"
        );

        // Walk the pointer into the list instead of jumping: a diagonal or slow
        // hand spends frames between the two rectangles, which is where the old
        // submenu closed.
        let from = harness.get_by_label("Origins").rect().center();
        let to = harness.get_by_label("Space origin").rect().center();
        for step in 1..=8 {
            harness.hover_at(from.lerp(to, step as f32 / 8.0));
            harness.run();
            assert!(
                harness.query_by_label("Space origin").is_some(),
                "the list closed at step {step}, before the pointer reached it"
            );
        }

        harness.get_by_label("Space origin").click();
        harness.run();
        assert!(*harness.state(), "a click inside the list did not land");
    }
}

#[cfg(test)]
mod grouping_tests {
    use super::*;
    use crate::finding_rows::finding_summary;

    fn finding(rule: &str, count: usize, measured_nm: i64) -> etcharion_dfm::Finding {
        etcharion_dfm::Finding {
            rule: rule.to_owned(),
            severity: etcharion_dfm::Severity::Error,
            layer: "F.Cu".to_owned(),
            layer_index: None,
            count,
            measured_nm,
            limit_nm: 90_000,
            position_nm: [0, 0],
            message: String::new(),
            sites: Vec::new(),
        }
    }

    #[test]
    fn findings_fold_into_one_group_per_rule() {
        let report = etcharion_dfm::Report {
            profile: String::new(),
            ipc_class: 2,
            template: None,
            level: None,
            foil_um: None,
            spacing: None,
            nets: 0,
            net_source: None,
            netlist: None,
            findings: vec![
                finding("copper.spacing", 3, 16_000),
                finding("copper.spacing", 29, 12_000),
                finding("via.aspect_ratio", 1, 9_000),
            ],
            waived: Vec::new(),
        };
        let groups = group_findings(&report, &[0, 1, 2]);
        assert_eq!(groups.len(), 2, "two rules, not three findings");
        assert_eq!(groups[0].rule, "copper.spacing");
        assert_eq!(groups[0].count, 32, "counts add up");
        assert_eq!(groups[0].waived, 0);
        assert_eq!(groups[0].measured_nm, 12_000, "the worst gap wins");
        assert_eq!(groups[0].members, vec![0, 1]);
        assert_eq!(groups[0].layers, vec!["F.Cu".to_owned()]);
        assert_eq!(groups[1].rule, "via.aspect_ratio");
    }

    #[test]
    fn the_header_shows_errors_warnings_and_waived_together() {
        let localizer = crate::test_support::english();
        assert_eq!(
            finding_summary(49, 429, 0, 216, &localizer),
            "49 Errors · 429 Warnings · 216 Waived",
            "a clean info count is left out, the waived count is not"
        );
        assert_eq!(
            finding_summary(1, 2, 3, 0, &localizer),
            "1 Errors · 2 Warnings · 3 Info",
            "info stays when there is any"
        );
    }

    #[test]
    fn a_fully_waived_rule_keeps_its_count_and_its_waived_instances() {
        let mut report = etcharion_dfm::Report {
            profile: "shop".to_owned(),
            ipc_class: 2,
            template: None,
            level: None,
            foil_um: None,
            spacing: None,
            nets: 0,
            net_source: None,
            netlist: None,
            findings: vec![
                finding("mask.expansion", 108, 50_000),
                finding("mask.expansion", 108, 40_000),
            ],
            waived: Vec::new(),
        };
        report.apply_waivers(&[etcharion_dfm::Waiver {
            rule: "mask.expansion".to_owned(),
            layer: None,
            position_mm: None,
            profile: Some("shop".to_owned()),
            reason: Some("agreed".to_owned()),
            created: Some(1_700_000_000),
            count_at_time: Some(216),
        }]);
        let groups = group_findings(&report, &[0, 1]);
        assert_eq!(
            groups[0].count, 216,
            "the rule is still listed with its count"
        );
        assert_eq!(groups[0].waived, 216, "every instance is marked waived");
    }
}
