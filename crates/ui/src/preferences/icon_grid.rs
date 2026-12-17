//! The icon thumbnails on the Appearance page.
//!
//! The grid answers one question about a pack: for every key, where does the
//! drawing come from? A key the pack's manifest names and a file was read for
//! is `pack`; a key no pack touches is `built-in`; a key the manifest names but
//! no file could be read for is `missing`. A missing key still draws the
//! built-in picture, because a pack is never allowed to blank a toolbar.
//!
//! The list is a pure function of the built-in keys, the manifest and the
//! drawings that loaded ([`cells`]), so what a pack will show can be tested
//! without an archive or a window. The cells are thumbnails rather than names:
//! the same raster the toolbar uses, its key and its state, which is how a pack
//! is judged before it is kept.

use crate::icons::{Icon, IconPack, Source};
use crate::*;

/// Side of one thumbnail, in points: large enough to judge a drawing.
const THUMB: f32 = 26.0;
/// Width of one cell, wide enough for a long key at 9 points.
const CELL_W: f32 = 72.0;
/// Height of one cell: the picture, the key and its state.
const CELL_H: f32 = 62.0;

/// Where a key's picture comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum IconState {
    /// A drawing the active pack carries.
    Pack,
    /// The drawing compiled into the binary.
    BuiltIn,
    /// Named by the manifest, but no drawing could be read for it.
    Missing,
}

impl IconState {
    /// The locale key that names the state under a thumbnail.
    pub(crate) fn key(self) -> &'static str {
        match self {
            Self::Pack => "prefs-icons-state-pack",
            Self::BuiltIn => "prefs-icons-state-built-in",
            Self::Missing => "prefs-icons-state-missing",
        }
    }
}

/// One thumbnail and what the grid knows about it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct IconCell {
    /// The drawing's stable key.
    pub(crate) icon: Icon,
    /// Where that key's picture comes from.
    pub(crate) state: IconState,
}

/// The grid's cells: every built-in key, once, with its state.
///
/// `manifest` reports whether the pack's manifest names a key and `loaded`
/// whether a drawing was read for it. A key that is loaded wins over a manifest
/// entry, so a `missing` cell is exactly a named key without a drawing.
pub(crate) fn cells(
    builtin: &[Icon],
    manifest: impl Fn(&str) -> bool,
    loaded: impl Fn(Icon) -> bool,
) -> Vec<IconCell> {
    builtin
        .iter()
        .copied()
        .map(|icon| IconCell {
            icon,
            state: if loaded(icon) {
                IconState::Pack
            } else if manifest(icon.name()) {
                IconState::Missing
            } else {
                IconState::BuiltIn
            },
        })
        .collect()
}

/// The cells whose key contains `query`, in grid order.
pub(crate) fn visible(cells: &[IconCell], query: &str) -> Vec<IconCell> {
    let query = query.trim().to_lowercase();
    cells
        .iter()
        .copied()
        .filter(|cell| query.is_empty() || cell.icon.name().contains(&query))
        .collect()
}

/// How many cells draw from the pack.
pub(crate) fn pack_count(cells: &[IconCell]) -> usize {
    cells
        .iter()
        .filter(|cell| cell.state == IconState::Pack)
        .count()
}

impl IconPack {
    /// The grid for the pack in force, with the manifest's named keys included.
    pub(crate) fn grid_cells(&self) -> Vec<IconCell> {
        cells(
            Icon::ALL,
            |key| self.manifest_has(key),
            |icon| self.source(icon) == Source::Pack,
        )
    }
}

impl Shell {
    /// The key search, the counts and the thumbnails under the pack's rows.
    pub(super) fn icon_grid(&mut self, ui: &mut egui::Ui) {
        let hint = self.localizer.tr("prefs-icons-filter");
        ui.add(
            egui::TextEdit::singleline(&mut self.preferences.icons_query)
                .hint_text(hint)
                .desired_width(200.0),
        );
        let cells = self.icons.grid_cells();
        let counts = self.localizer.tr_args(
            "prefs-icons-replaced",
            &[
                ("count", pack_count(&cells).to_string()),
                ("total", cells.len().to_string()),
            ],
        );
        ui.label(
            egui::RichText::new(counts)
                .size(10.5)
                .color(self.theme.text_tertiary()),
        );
        ui.add_space(2.0);
        let shown = visible(&cells, &self.preferences.icons_query);
        if shown.is_empty() {
            let title = self.localizer.tr("help-no-match");
            let body = self.localizer.tr("prefs-icons-empty-body");
            crate::ui_kit::empty_state(ui, self.theme, &title, &body, 150.0, None);
            return;
        }
        ui.horizontal_wrapped(|ui| {
            for cell in shown {
                self.icon_cell(ui, cell);
            }
        });
    }

    /// One thumbnail, on the current background, with its key and state.
    fn icon_cell(&self, ui: &mut egui::Ui, cell: IconCell) {
        let theme = self.theme;
        let (rect, response) =
            ui.allocate_exact_size(egui::vec2(CELL_W, CELL_H), egui::Sense::hover());
        let fill = if response.hovered() {
            theme.hover()
        } else {
            theme.background()
        };
        ui.painter().rect(
            rect,
            egui::CornerRadius::same(4),
            fill,
            egui::Stroke::new(1.0, theme.panel_stroke()),
            egui::StrokeKind::Inside,
        );
        let mut cell_ui = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(rect.shrink(4.0))
                .layout(egui::Layout::top_down(egui::Align::Center)),
        );
        cell_ui.spacing_mut().item_spacing.y = 2.0;
        let (state_colour, ink) = match cell.state {
            IconState::Pack => (theme.accent(), theme.accent_strong()),
            IconState::BuiltIn => (theme.text_tertiary(), theme.text_secondary()),
            IconState::Missing => (theme.warn(), theme.text_tertiary()),
        };
        cell_ui.add(
            self.icons
                .image(cell_ui.ctx(), cell.icon)
                .fit_to_exact_size(egui::vec2(THUMB, THUMB))
                .tint(ink),
        );
        cell_ui.add(
            egui::Label::new(
                egui::RichText::new(cell.icon.name())
                    .size(10.5)
                    .color(theme.text_tertiary()),
            )
            .truncate()
            .selectable(false),
        );
        cell_ui.label(
            egui::RichText::new(self.localizer.tr(cell.state.key()))
                .size(10.5)
                .color(state_colour),
        );
        response.on_hover_text(self.icon_tooltip(cell));
    }

    /// The key, the file the drawing came from, and a refusal when there is one.
    fn icon_tooltip(&self, cell: IconCell) -> String {
        let key = cell.icon.name();
        let source = match cell.state {
            IconState::BuiltIn => format!("crates/ui/assets/icons/{key}.svg"),
            IconState::Pack | IconState::Missing => self
                .icons
                .archive()
                .map(|path| format!("{}!icons/{key}.svg", path.display()))
                .unwrap_or_else(|| format!("icons/{key}.svg")),
        };
        let mut text = format!("{key}\n{source}");
        if let Some(reason) = self.icons.broken(cell.icon) {
            text.push('\n');
            text.push_str(reason);
        }
        text
    }
}
