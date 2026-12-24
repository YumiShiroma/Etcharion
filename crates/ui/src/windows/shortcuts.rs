//! The shortcut reference window.
//!
//! The table is `shortcuts::BINDINGS`, the same table the resolver is tested
//! against, so the reference cannot drift from the keys that actually work.
//! Rows are laid out on [`shortcuts::RowColumns`]: the action starts at one x
//! and the keys end at one x, whatever the action's text or the window's width.

use super::stable_window::{WindowSize, bound_content, keep_window_rect, sized_window};
use crate::*;

/// The stable size of the Shortcuts window: the search row, the table and the
/// reset row open at 470 by 540; a drag may reach 760 by 820 and never below
/// 380 by 340, where the action and key columns still read as two columns.
pub(crate) const SHORTCUTS_WINDOW: WindowSize =
    WindowSize::new([470.0, 540.0], [380.0, 340.0], [760.0, 820.0]);
/// Height the search row and the reset row need above the table's viewport.
const SHORTCUTS_PANE_RESERVE: f32 = 76.0;

/// The slot a rebound row's reset takes at the right end of the action column.
const RESET_WIDTH: f32 = 20.0;

impl Shell {
    /// `Shift+F1`: every binding, grouped, searchable and generated from the table.
    pub(crate) fn shortcuts_window(&mut self, ctx: &egui::Context) {
        let mut open = self.menus.show_shortcuts;
        // The first drawn frame opens the list at the top: a remembered offset
        // from an earlier look would hide the first group's header under the
        // search row.
        let first_frame = !self.menus.shortcuts_shown;
        self.menus.shortcuts_shown = true;
        let screen = crate::window_area(&self.layout, ctx);
        let target =
            SHORTCUTS_WINDOW.open_rect(self.layout.windows.get("shortcuts").copied(), screen);
        let forcing = self.menus.shortcuts_rect_force.step(open, target);
        let window = sized_window(
            self.localizer.tr("help-shortcuts"),
            "shortcuts",
            SHORTCUTS_WINDOW,
            target,
            forcing,
        )
        .open(&mut open);
        let shown = window.show(ctx, |ui| {
            let content = bound_content(ui, target);
            let hint = self.localizer.tr("shortcut-search");
            crate::panels::search_row(ui, &mut self.filters.shortcuts, &hint);
            let mut reset_all = false;
            if !self.layout.shortcut_overrides.is_empty() {
                reset_all = ui.button(self.localizer.tr("shortcut-reset-all")).clicked();
            }
            ui.add_space(4.0);
            let groups = shortcuts::reference(
                &self.filters.shortcuts,
                &self.layout.shortcut_overrides,
                |help| self.localizer.tr(help),
            );
            let pane = (content - SHORTCUTS_PANE_RESERVE).max(120.0);
            let reset = self.shortcut_groups(ui, &groups, first_frame, pane);
            if reset_all {
                self.layout.shortcut_overrides.clear();
            } else if let Some(index) = reset
                && let Some(binding) = shortcuts::BINDINGS.get(index)
            {
                self.layout
                    .shortcut_overrides
                    .remove(binding.shortcut.key());
            }
        });
        let keep = keep_window_rect(
            &mut self.menus.shortcuts_rect_force,
            SHORTCUTS_WINDOW,
            window_rect(&shown),
            target,
            forcing,
            screen,
        );
        if self.layout.windows.get("shortcuts") != Some(&keep) {
            self.layout.windows.insert("shortcuts".to_owned(), keep);
        }
        if !open {
            self.menus.shortcuts_shown = false;
        }
        self.menus.show_shortcuts = open;
    }

    /// Draws the filtered table and reports the row whose reset was clicked.
    fn shortcut_groups(
        &self,
        ui: &mut egui::Ui,
        groups: &[shortcuts::ReferenceGroup],
        top: bool,
        height: f32,
    ) -> Option<usize> {
        let mut reset = None;
        let mut area = egui::ScrollArea::vertical()
            .id_salt("shortcut-scroll")
            .max_height(height)
            .auto_shrink([false, false]);
        if top {
            area = area.vertical_scroll_offset(0.0);
        }
        area.show(ui, |ui| {
            if groups.is_empty() {
                let title = self.localizer.tr("shortcut-no-match");
                let body = self.localizer.tr("shortcut-no-match-body");
                crate::ui_kit::empty_state(ui, self.theme, &title, &body, height.max(120.0), None);
                return;
            }
            for line in shortcuts::table_lines(groups) {
                match line {
                    shortcuts::TableLine::Header(group) => {
                        shortcut_group_header(ui, self.theme, &self.localizer, group);
                    }
                    shortcuts::TableLine::Row(row) => {
                        if shortcut_row(ui, self.theme, &self.localizer, row) {
                            reset = Some(row.index);
                        }
                    }
                }
            }
        });
        reset
    }
}

/// A child UI over an absolute rectangle, in the layout the column needs.
fn cell(ui: &mut egui::Ui, rect: egui::Rect, layout: egui::Layout) -> egui::Ui {
    ui.new_child(egui::UiBuilder::new().max_rect(rect).layout(layout))
}

/// The heading of one group: its name, then a rule under the whole row.
fn shortcut_group_header(
    ui: &mut egui::Ui,
    theme: Theme,
    localizer: &Localizer,
    group: &'static str,
) {
    let width = ui.available_width();
    let columns = shortcuts::RowColumns::for_width(width);
    let (rect, _) = ui.allocate_exact_size(
        egui::vec2(width, shortcuts::HEADER_HEIGHT),
        egui::Sense::hover(),
    );
    let heading = egui::Rect::from_min_max(
        egui::pos2(rect.left() + columns.action_x, rect.top()),
        egui::pos2(rect.left() + columns.action_right, rect.bottom()),
    );
    let mut name = cell(
        ui,
        heading,
        egui::Layout::left_to_right(egui::Align::Center),
    );
    name.add(egui::Label::new(
        egui::RichText::new(localizer.tr(group).to_uppercase())
            .size(10.5)
            .strong()
            .color(theme.text_tertiary()),
    ));
    ui.painter().hline(
        rect.x_range(),
        rect.bottom() - 0.5,
        egui::Stroke::new(1.0, theme.panel_stroke()),
    );
}

/// One action and the keys that run it.
///
/// The action and the conflict note share the left column, so a two-line row
/// does not move its neighbour. The keys sit in their fixed column with the
/// current plates on its right edge; a rebound row puts its table keys muted
/// beside them, to the left, so the plate edges still line up. The reset keeps
/// its own slot at the end of the action column.
fn shortcut_row(
    ui: &mut egui::Ui,
    theme: Theme,
    localizer: &Localizer,
    row: &shortcuts::ReferenceRow,
) -> bool {
    let Some(binding) = shortcuts::BINDINGS.get(row.index) else {
        return false;
    };
    let width = ui.available_width();
    let columns = shortcuts::RowColumns::for_width(width);
    let (rect, _) = ui.allocate_exact_size(
        egui::vec2(width, shortcuts::ROW_HEIGHT),
        egui::Sense::hover(),
    );
    let left = rect.left();
    let colour = if row.conflict.is_some() {
        theme.warn()
    } else {
        theme.text()
    };
    let name_colour = if row.conflict.is_some() {
        theme.warn()
    } else if row.rebound {
        theme.accent()
    } else {
        theme.text()
    };

    let reset_left = left + columns.action_right - RESET_WIDTH;
    let text_rect = egui::Rect::from_min_max(
        egui::pos2(left + columns.action_x, rect.top()),
        egui::pos2(reset_left - 2.0, rect.bottom()),
    );
    let mut text = cell(ui, text_rect, egui::Layout::top_down(egui::Align::Min));
    text.add_space(2.0);
    text.add(
        egui::Label::new(
            egui::RichText::new(localizer.tr(binding.help))
                .size(10.5)
                .color(name_colour),
        )
        .truncate(),
    )
    .on_hover_text(localizer.tr(binding.help));
    if let Some(partner) = row.conflict {
        text.add(
            egui::Label::new(
                egui::RichText::new(format!(
                    "{}: {}",
                    localizer.tr("shortcut-conflict"),
                    localizer.tr(shortcuts::help_key(partner))
                ))
                .size(10.5)
                .color(theme.warn()),
            )
            .truncate(),
        );
    }

    let mut reset = false;
    if row.rebound {
        let slot = egui::Rect::from_min_size(
            egui::pos2(reset_left, rect.top()),
            egui::vec2(RESET_WIDTH, shortcuts::ROW_HEIGHT),
        );
        let mut button = cell(
            ui,
            slot,
            egui::Layout::centered_and_justified(egui::Direction::LeftToRight),
        );
        reset = button
            .small_button("↺")
            .on_hover_text(localizer.tr("shortcut-reset-one"))
            .clicked();
    }

    shortcut_keys(ui, theme, localizer, row, &columns, rect, colour);
    reset
}

/// The key column: current plates on its right edge, defaults muted to their left.
fn shortcut_keys(
    ui: &mut egui::Ui,
    theme: Theme,
    localizer: &Localizer,
    row: &shortcuts::ReferenceRow,
    columns: &shortcuts::RowColumns,
    row_rect: egui::Rect,
    colour: egui::Color32,
) {
    let keys_rect = egui::Rect::from_min_max(
        egui::pos2(row_rect.left() + columns.keys_left, row_rect.top() + 2.0),
        egui::pos2(
            row_rect.left() + columns.keys_right,
            row_rect.bottom() - 2.0,
        ),
    );
    let mut keys = cell(
        ui,
        keys_rect,
        egui::Layout::right_to_left(egui::Align::Center),
    );
    keys.set_clip_rect(keys_rect.intersect(ui.clip_rect()));
    keys.spacing_mut().item_spacing.x = 3.0;
    for key in row.current.iter().rev() {
        key_plate(&mut keys, theme, key, colour);
    }
    if row.rebound {
        keys.add_space(2.0);
        keys.add(
            egui::Label::new(
                egui::RichText::new(row.default.join(" / "))
                    .monospace()
                    .size(10.5)
                    .color(theme.text_tertiary()),
            )
            .truncate(),
        )
        .on_hover_text(localizer.tr("shortcut-default"));
    }
}

/// A key in its own plate, the small chip the rest of the chrome uses.
fn key_plate(ui: &mut egui::Ui, theme: Theme, text: &str, colour: egui::Color32) {
    let galley =
        ui.painter()
            .layout_no_wrap(text.to_owned(), egui::FontId::monospace(10.5), colour);
    let size = galley.size() + egui::vec2(9.0, 4.0);
    let (rect, _) = ui.allocate_exact_size(size, egui::Sense::hover());
    ui.painter().rect(
        rect,
        egui::CornerRadius::same(3),
        theme.field(),
        egui::Stroke::new(1.0, theme.panel_stroke()),
        egui::StrokeKind::Inside,
    );
    ui.painter()
        .galley(rect.min + egui::vec2(4.5, 2.0), galley, colour);
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui_kittest::Harness;
    use egui_kittest::kittest::Queryable;

    #[test]
    fn the_drawn_table_keeps_one_action_edge_and_shows_the_first_header() {
        let localizer = crate::test_support::english();
        let mut harness = Harness::builder().with_size([470.0, 700.0]).build_ui_state(
            |ui, _: &mut ()| {
                let theme = Theme::Dark;
                theme.apply(ui.ctx());
                let groups = shortcuts::reference("", &std::collections::BTreeMap::new(), |help| {
                    localizer.tr(help)
                });
                for line in shortcuts::table_lines(&groups) {
                    match line {
                        shortcuts::TableLine::Header(group) => {
                            shortcut_group_header(ui, theme, &localizer, group);
                        }
                        shortcuts::TableLine::Row(row) => {
                            shortcut_row(ui, theme, &localizer, row);
                        }
                    }
                }
            },
            (),
        );
        harness.run();
        let file = harness.get_by_label("FILE").rect();
        let new = harness.get_by_label("New project").rect();
        let pan = harness.get_by_label("Pan tool").rect();
        assert!(
            file.max.y <= new.min.y,
            "the first group's header is not above its first row"
        );
        assert!(
            (new.min.x - pan.min.x).abs() < 0.5,
            "action text moved: {} vs {}",
            new.min.x,
            pan.min.x
        );
    }
}
