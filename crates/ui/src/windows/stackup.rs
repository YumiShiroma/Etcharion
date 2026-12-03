//! The stackup window and its rebuild action.
//!
//! The window is drawn on every frame, but a stackup changes only when a row is
//! edited, so the section bands, the labels, the copper list and the validation
//! lines are built once per stackup edit and kept in [`StackupView`]: the key
//! is the board, its revision, a fingerprint of the rows, the board bounds and
//! the interface language.
//!
//! A stackup row is data, not artwork. Editing one moves no layer object, so
//! the writes go through [`SharedBoard::edit_stackup`] and the board revision
//! stays where it is. The row grid used to take `&mut` on the board, which moved
//! the revision on every frame the window was open, and every per-board cache in
//! the shell — the sizes, the drill rows, the aperture rows, the net answers —
//! rebuilt on every one of those frames.

use super::stackup_preview::{self, Band};
use crate::shared::SharedBoard;
use crate::*;
use etcharion_model::LayerSide;

#[path = "stackup_section.rs"]
mod section;
#[path = "stackup_summary.rs"]
mod summary;

use section::preview;

/// Height of the edit list, in points.
const ROWS_HEIGHT: f32 = 300.0;

/// Height of the window body, in points.
const BODY_HEIGHT: f32 = 520.0;

/// Column widths, shared by the caption and every row so the grid's x
/// positions do not move with the text inside a cell.
const KIND_WIDTH: f32 = 60.0;
const NAME_WIDTH: f32 = 168.0;
const THICKNESS_WIDTH: f32 = 92.0;
const ACTION_WIDTH: f32 = 22.0;
const COLUMN_GAP: f32 = 6.0;
const ROW_HEIGHT: f32 = 32.0;

/// 64-bit FNV-1a, the seed and the prime.
const FNV_OFFSET: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0000_0100_0000_01b3;

/// What the cached copy describes.
///
/// The stackup fingerprint is part of it beside the board revision because a
/// stackup edit deliberately does not move the revision: the rows are data, and
/// the per-board caches must survive one. The board bounds decide the diagram's
/// exaggeration, and the language decides every label in the window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct StackupKey {
    identity: usize,
    revision: u64,
    rows: u64,
    bounds: [u32; 4],
}

/// How the window draws the section, apart from its data.
///
/// The toggle is window state, not stackup state: it never reaches the board and
/// never moves the cache key, because the cached copy holds the material and the
/// heights are decided while painting.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct ViewOptions {
    /// Whether a band keeps its own thickness instead of one equal height.
    pub(crate) real_heights: bool,
}

impl Default for ViewOptions {
    fn default() -> Self {
        Self { real_heights: true }
    }
}

/// What the window shows, built once per stackup edit.
#[derive(Default)]
pub(crate) struct StackupView {
    key: Option<StackupKey>,
    language: String,
    /// The three column captions.
    headers: [String; 3],
    /// Total thickness, as it is printed.
    total_label: String,
    /// The outline's size, as the caption prints it.
    outline_label: String,
    /// The line a consistent stackup shows.
    clean_label: String,
    /// The top row's tab, chip and mode segment.
    tab_label: String,
    natural_label: String,
    mode_2d: String,
    mode_25d: String,
    mode_25d_hint: String,
    /// The explanatory line under the bodies.
    bottom_note: String,
    /// Whether the arranged stack validates, and the first reason when not.
    consistent: bool,
    reason: Option<String>,
    /// The section's own captions.
    view_labels: ViewLabels,
    /// Copper layers and their names, for the link lists.
    copper: Vec<(usize, String)>,
    /// One validation line per problem.
    issues: Vec<String>,
    /// The editable rows, arranged against the board, so a field's text lives
    /// across frames and its stored source stays known.
    rows: Vec<etcharion_model::StackupRow>,
    /// The role line under each row's name.
    roles: Vec<String>,
    /// The rows as section bands, in the stackup's own order.
    bands: Vec<Band>,
    /// The document's x span, in board millimetres.
    span: [f32; 2],
    /// The section line and the hits it crosses.
    section: stackup_preview::SectionModel,
    /// How the section is drawn: real heights or equal bands.
    options: ViewOptions,
    /// The left card's numbers, built with the rest of the copy.
    summary: summary::SummaryView,
    /// Bands the last refresh built; zero on a cache hit.
    built: usize,
}

/// The section's captions, one set per language build.
#[derive(Default)]
struct ViewLabels {
    real_heights: String,
    scale: String,
    position: String,
    empty: String,
    no_holes: String,
}

impl StackupView {
    /// Rebuilds the cached copy when the stackup, the board or the language moved.
    pub(crate) fn refresh(
        &mut self,
        board: &SharedBoard,
        bounds: [f32; 4],
        localizer: &Localizer,
        language: &str,
        transitions: &etcharion_netlist::spans::SpanSummary,
    ) {
        let key = StackupKey {
            identity: board.identity(),
            revision: board.revision(),
            rows: stackup_signature(board),
            bounds: bounds.map(f32::to_bits),
        };
        if self.key == Some(key) && self.language == language {
            self.built = 0;
            return;
        }
        self.build(board, bounds, localizer, language, transitions);
        self.key = Some(key);
        self.built = self.bands.len();
    }

    /// Moves the 2D section line and rebuilds its columns.
    pub(crate) fn set_section_y(&mut self, y: f32) {
        self.section.set_y(y);
    }

    /// Puts today's stackup into the cache.
    fn build(
        &mut self,
        board: &SharedBoard,
        bounds: [f32; 4],
        localizer: &Localizer,
        language: &str,
        transitions: &etcharion_netlist::spans::SpanSummary,
    ) {
        let stackup = &board.stackup;
        self.headers = [
            localizer.tr("stackup-kind"),
            localizer.tr("stackup-name"),
            localizer.tr("stackup-thickness"),
        ];
        self.clean_label = localizer.tr("stackup-clean");
        self.tab_label = localizer.tr("stackup-tab-2d");
        self.natural_label = localizer.tr("stackup-chip-natural");
        self.mode_2d = localizer.tr("stackup-mode-2d");
        self.mode_25d = localizer.tr("stackup-mode-25d");
        self.mode_25d_hint = localizer.tr("stackup-25d-off");
        self.bottom_note = localizer.tr("stackup-section-note");
        self.view_labels = ViewLabels {
            real_heights: localizer.tr("stackup-real-heights"),
            scale: localizer.tr("stackup-scale"),
            position: localizer.tr("stackup-section"),
            empty: localizer.tr("stackup-section-empty"),
            no_holes: localizer.tr("stackup-section-no-holes"),
        };
        self.copper = board
            .layers
            .iter()
            .enumerate()
            .filter(|(_, layer)| layer.kind() == LayerKind::Copper)
            .map(|(index, layer)| (index, layer.name.clone()))
            .collect();

        // The window shows the board's order, not the stored order. The
        // stored rows are the material and thickness source; every label,
        // total, issue and slab below reads the arranged stack.
        let rows = stackup.arranged(board);
        let arranged = etcharion_model::Stackup {
            layers: rows.iter().map(|row| row.row.clone()).collect(),
        };
        let unit = localizer.tr("stackup-unit-mm");
        self.total_label = format!("{:.3} {unit}", arranged.total_thickness().to_mm());
        self.issues = arranged
            .validate(board)
            .iter()
            .map(|issue| issue_line(issue, localizer))
            .collect();
        self.consistent = self.issues.is_empty();
        self.reason = self.issues.first().cloned();

        let size = stackup_preview::size(board, bounds);
        self.outline_label = format!(
            "{} {:.1} × {:.1} {unit}",
            localizer.tr("stackup-outline"),
            size[0],
            size[1]
        );
        let preview = stackup_preview::build(&rows, board, bounds, localizer);
        self.bands = preview.bands;
        self.span = preview.span;
        self.section = preview.section;
        self.roles = rows
            .iter()
            .map(|row| role_label(row, board, localizer))
            .collect();
        self.rows = rows;
        self.summary = summary::SummaryView::build(&self.rows, transitions, localizer);

        self.language.clear();
        self.language.push_str(language);
    }
}

/// A fingerprint of the stackup rows.
///
/// The board revision does not move for a stackup edit, so the cache needs a
/// key of its own. Every field a row shows is fed in, so renaming a row, moving
/// its link or changing a thickness all move the answer; reading the same rows
/// twice gives the same one.
fn stackup_signature(board: &Board) -> u64 {
    let mut hash = hashed(
        FNV_OFFSET,
        &(board.stackup.layers.len() as u64).to_le_bytes(),
    );
    for row in &board.stackup.layers {
        hash = hashed(hash, &[row.kind as u8]);
        match row.layer_index {
            Some(index) => {
                hash = hashed(hash, &[1]);
                hash = hashed(hash, &(index as u64).to_le_bytes());
            }
            None => hash = hashed(hash, &[0]),
        }
        hash = hashed(hash, &row.thickness_nm.to_le_bytes());
        hash = hashed(hash, row.name.as_bytes());
        hash = hashed(hash, row.material.as_bytes());
    }
    hash
}

/// One FNV-1a step over `bytes`.
fn hashed(mut hash: u64, bytes: &[u8]) -> u64 {
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    hash
}

/// One validation problem as the window words it.
fn issue_line(issue: &etcharion_model::StackupIssue, localizer: &Localizer) -> String {
    match issue {
        etcharion_model::StackupIssue::Thickness { name } => {
            format!("{}: {name}", localizer.tr("stackup-issue-thickness"))
        }
        etcharion_model::StackupIssue::Link { name } => {
            format!("{}: {name}", localizer.tr("stackup-issue-link"))
        }
        etcharion_model::StackupIssue::Duplicate { layer_index } => format!(
            "{}: {}",
            localizer.tr("stackup-issue-duplicate"),
            layer_index
        ),
        etcharion_model::StackupIssue::DielectricLink { name } => {
            format!("{}: {name}", localizer.tr("stackup-issue-dielectric"))
        }
    }
}

/// The role line under a row's name.
fn role_label(row: &etcharion_model::StackupRow, board: &Board, localizer: &Localizer) -> String {
    if row.row.kind == etcharion_model::StackupKind::Dielectric {
        return localizer.tr("stackup-role-dielectric");
    }
    match row
        .row
        .layer_index
        .and_then(|index| board.layers.get(index))
        .map(|layer| (layer.kind(), layer.side))
    {
        Some((LayerKind::SolderMask, _)) => localizer.tr("stackup-role-mask"),
        Some((LayerKind::Silkscreen, _)) => localizer.tr("stackup-role-silk"),
        Some((_, LayerSide::Top)) => localizer.tr("stackup-role-top"),
        Some((_, LayerSide::Bottom)) => localizer.tr("stackup-role-bottom"),
        _ => localizer.tr("stackup-role-inner"),
    }
}

/// One row's edited draft, applied after the grid has drawn.
///
/// The widget writes into the cached draft, so the field keeps its text between
/// frames; the same value goes to the board through `edit_stackup`, which is
/// what keeps the revision still. A row derived for a missing copper layer has
/// no stored source, so its first edit appends it to the stackup.
struct RowUpdate {
    source: Option<usize>,
    row: StackupLayer,
}

impl RowUpdate {
    /// Writes the change into the board's stackup.
    fn apply(self, stackup: &mut etcharion_model::Stackup) {
        match self.source {
            Some(index) if index < stackup.layers.len() => stackup.layers[index] = self.row,
            _ => stackup.layers.push(self.row),
        }
    }
}

/// The top row: the tab, the natural-thickness chip and the mode segment.
fn top_bar(
    ui: &mut egui::Ui,
    board: &mut SharedBoard,
    view: &StackupView,
    theme: Theme,
    localizer: &Localizer,
) {
    ui.horizontal(|ui| {
        pill(ui, theme, &view.tab_label);
        chip(ui, theme, &view.natural_label);
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let segment = crate::widgets::bordered_enabled(
                ui,
                false,
                egui::Button::new(
                    egui::RichText::new(&view.mode_25d)
                        .size(10.5)
                        .color(theme.text_tertiary()),
                )
                .min_size(egui::vec2(46.0, 22.0)),
                egui::Stroke::new(1.0, theme.panel_stroke()),
                4,
            );
            segment.on_disabled_hover_text(&view.mode_25d_hint);
            let _ = crate::widgets::toggle_chip(ui, theme, true, &view.mode_2d);
            if ui.button(localizer.tr("action-rebuild")).clicked() {
                let rebuilt = etcharion_model::Stackup::auto_build(board);
                board.edit_stackup(|stackup| *stackup = rebuilt);
            }
        });
    });
}

/// The accent pill that names the active tab.
fn pill(ui: &mut egui::Ui, theme: Theme, text: &str) {
    egui::Frame::NONE
        .fill(theme.accent_soft())
        .corner_radius(4)
        .inner_margin(egui::Margin::symmetric(8, 3))
        .show(ui, |ui| {
            ui.label(
                egui::RichText::new(text)
                    .size(10.5)
                    .strong()
                    .color(theme.accent_strong()),
            );
        });
}

/// A small muted chip beside the tab.
fn chip(ui: &mut egui::Ui, theme: Theme, text: &str) {
    egui::Frame::NONE
        .fill(theme.field())
        .stroke(egui::Stroke::new(1.0, theme.panel_stroke()))
        .corner_radius(4)
        .inner_margin(egui::Margin::symmetric(6, 2))
        .show(ui, |ui| {
            ui.label(
                egui::RichText::new(text)
                    .size(9.5)
                    .color(theme.text_secondary()),
            );
        });
}

/// The three bodies: the card, the editable table and the section.
fn body(
    ui: &mut egui::Ui,
    board: &mut SharedBoard,
    view: &mut StackupView,
    theme: Theme,
    localizer: &Localizer,
) {
    let width = ui.available_width();
    // The section is the part the operator reads: it takes the largest share
    // the mockup gives it, and the table keeps its editable column.
    let preview_width = (width * 0.46).clamp(340.0, 620.0);
    let table_width = (width - summary::CARD_WIDTH - preview_width - 24.0).max(280.0);
    ui.horizontal_top(|ui| {
        summary::card(ui, theme, view);
        ui.add_space(8.0);
        ui.allocate_ui_with_layout(
            egui::vec2(table_width, BODY_HEIGHT),
            egui::Layout::top_down(egui::Align::Min),
            |ui| {
                rows(ui, view, board, localizer);
                actions(ui, view, board, localizer);
                ui.add_space(4.0);
                issues(ui, view);
            },
        );
        ui.add_space(8.0);
        ui.allocate_ui_with_layout(
            egui::vec2(preview_width, BODY_HEIGHT),
            egui::Layout::top_down(egui::Align::Min),
            |ui| preview(ui, view, theme, localizer),
        );
    });
}

/// Everything a window frame draws, so a test can draw the same body.
fn window_body(
    ui: &mut egui::Ui,
    board: &mut SharedBoard,
    view: &mut StackupView,
    theme: Theme,
    localizer: &Localizer,
) {
    top_bar(ui, board, view, theme, localizer);
    ui.separator();
    body(ui, board, view, theme, localizer);
    ui.add_space(4.0);
    ui.label(
        egui::RichText::new(&view.bottom_note)
            .size(9.0)
            .color(theme.text_tertiary()),
    );
}

/// One column of the grid, at a fixed x and width.
fn column(ui: &mut egui::Ui, width: f32, add: impl FnOnce(&mut egui::Ui)) {
    ui.allocate_ui_with_layout(
        egui::vec2(width, ROW_HEIGHT),
        egui::Layout::left_to_right(egui::Align::Center),
        add,
    );
    ui.add_space(COLUMN_GAP);
}

/// One editable row per stackup layer.
fn rows(ui: &mut egui::Ui, view: &mut StackupView, board: &mut SharedBoard, localizer: &Localizer) {
    let mut edits = Vec::new();
    let mut remove = None;
    let bands = &view.bands;
    let roles = &view.roles;
    let copper = &view.copper;
    egui::ScrollArea::vertical()
        .id_salt("stackup-scroll")
        .max_height(ROWS_HEIGHT)
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                column(ui, KIND_WIDTH, |ui| {
                    ui.label(egui::RichText::new(&view.headers[0]).size(9.5));
                });
                column(ui, NAME_WIDTH, |ui| {
                    ui.label(egui::RichText::new(&view.headers[1]).size(9.5));
                });
                column(ui, THICKNESS_WIDTH, |ui| {
                    ui.label(egui::RichText::new(&view.headers[2]).size(9.5));
                });
            });
            for (index, row) in view.rows.iter_mut().enumerate() {
                let fill = bands
                    .get(index)
                    .map_or(egui::Color32::from_gray(90), |band| band.fill);
                let role = roles.get(index).map_or("", String::as_str);
                let style = RowStyle {
                    copper,
                    role,
                    fill,
                    localizer,
                };
                ui.horizontal(|ui| {
                    if row_edit(ui, index, row, &style, &mut remove) {
                        edits.push(RowUpdate {
                            source: row.source,
                            row: row.row.clone(),
                        });
                    }
                });
            }
        });
    if edits.is_empty() && remove.is_none() {
        return;
    }
    board.edit_stackup(|stackup| {
        for edit in edits {
            edit.apply(stackup);
        }
        if let Some(index) = remove
            && index < stackup.layers.len()
        {
            stackup.layers.remove(index);
        }
    });
}

/// What a row needs from its view, apart from its own data.
struct RowStyle<'a> {
    copper: &'a [(usize, String)],
    role: &'a str,
    fill: egui::Color32,
    localizer: &'a Localizer,
}

/// One row: its colour chip and kind, its name and role, its thickness, delete.
fn row_edit(
    ui: &mut egui::Ui,
    index: usize,
    view_row: &mut etcharion_model::StackupRow,
    style: &RowStyle<'_>,
    remove: &mut Option<usize>,
) -> bool {
    let mut changed = false;
    let row = &mut view_row.row;
    let copper_row = row.kind == etcharion_model::StackupKind::Copper;
    column(ui, KIND_WIDTH, |ui| {
        let (chip, _) = ui.allocate_exact_size(egui::vec2(8.0, 8.0), egui::Sense::hover());
        ui.painter().rect_filled(chip, 2.0, style.fill);
        let text = if copper_row { "Cu" } else { "FR-4" };
        let label = if view_row.added {
            ui.label(egui::RichText::new(format!("{text} *")).size(10.5))
        } else {
            ui.label(egui::RichText::new(text).size(10.5))
        };
        if view_row.added {
            label.on_hover_text(style.localizer.tr("stackup-added"));
        }
    });

    name_cell(ui, index, row, style, copper_row, &mut changed);

    column(ui, THICKNESS_WIDTH, |ui| {
        let mut mm = Nm::new(row.thickness_nm).to_mm();
        let suffix = format!(" {}", style.localizer.tr("stackup-unit-mm"));
        if ui
            .add(
                egui::DragValue::new(&mut mm)
                    .speed(0.005)
                    .range(0.01..=10.0)
                    .suffix(suffix),
            )
            .changed()
        {
            let nm = Nm::from_mm(mm).get();
            if nm != row.thickness_nm {
                row.thickness_nm = nm;
                changed = true;
            }
        }
    });

    column(ui, ACTION_WIDTH, |ui| {
        let action = ui
            .small_button(fonts::ICON_MINUS)
            .on_hover_text(style.localizer.tr("action-delete"));
        if action.clicked() {
            *remove = view_row.source;
        }
    });
    changed
}

/// The name field and the role line under it.
fn name_cell(
    ui: &mut egui::Ui,
    index: usize,
    row: &mut StackupLayer,
    style: &RowStyle<'_>,
    copper_row: bool,
    changed: &mut bool,
) {
    let copper = style.copper;
    ui.allocate_ui_with_layout(
        egui::vec2(NAME_WIDTH, ROW_HEIGHT),
        egui::Layout::top_down(egui::Align::Min),
        |ui| {
            ui.add_space(2.0);
            if copper_row {
                let selected = row
                    .layer_index
                    .and_then(|layer| copper.iter().find(|(i, _)| *i == layer))
                    .map_or("—", |(_, name)| name.as_str());
                let before = row.layer_index;
                egui::ComboBox::from_id_salt(("stackup-layer", index))
                    .selected_text(egui::RichText::new(selected).size(10.5))
                    .width(NAME_WIDTH - 4.0)
                    .show_ui(ui, |ui| {
                        for (layer_index, name) in copper {
                            ui.selectable_value(&mut row.layer_index, Some(*layer_index), name);
                        }
                    });
                *changed |= row.layer_index != before;
            } else {
                *changed |= ui
                    .add(egui::TextEdit::singleline(&mut row.name).desired_width(NAME_WIDTH - 4.0))
                    .changed();
            }
            ui.label(
                egui::RichText::new(style.role)
                    .size(8.0)
                    .color(ui.visuals().weak_text_color()),
            );
        },
    );
    ui.add_space(COLUMN_GAP);
}

/// Add copper or dielectric rows.
fn actions(ui: &mut egui::Ui, view: &StackupView, board: &mut SharedBoard, localizer: &Localizer) {
    let mut copper = false;
    let mut dielectric = false;
    ui.horizontal(|ui| {
        copper = ui.button(localizer.tr("action-add-copper")).clicked();
        dielectric = ui.button(localizer.tr("action-add-dielectric")).clicked();
    });
    if !copper && !dielectric {
        return;
    }
    board.edit_stackup(|stackup| {
        if copper {
            let used = stackup
                .layers
                .iter()
                .filter_map(|row| row.layer_index)
                .collect::<Vec<_>>();
            if let Some((index, name)) = view.copper.iter().find(|(index, _)| !used.contains(index))
            {
                stackup
                    .layers
                    .push(StackupLayer::copper(name.clone(), *index, 35_000));
            }
        }
        if dielectric {
            let count = stackup.layers.len() + 1;
            stackup.layers.push(StackupLayer::dielectric(
                format!("Prepreg {count}"),
                200_000,
                "FR-4",
            ));
        }
    });
}

/// Validation messages.
fn issues(ui: &mut egui::Ui, view: &StackupView) {
    if view.issues.is_empty() {
        ui.colored_label(
            egui::Color32::from_rgb(0x48, 0xd5, 0x97),
            view.clean_label.as_str(),
        );
    } else {
        for line in &view.issues {
            ui.colored_label(egui::Color32::from_rgb(0xf6, 0xc4, 0x53), line.as_str());
        }
    }
}

impl Shell {
    /// Draws and edits the physical stackup as a 2D section.
    ///
    /// The section is a diagram, not a render: it stacks the rows as bands cut
    /// on the section line and reads the cached copy, so editing above still
    /// shows a thickness change in the same window.
    pub(crate) fn stackup_window(&mut self, ctx: &egui::Context) {
        let transitions = self.transitions.summary(&self.board);
        self.stackup_view.refresh(
            &self.board,
            self.frame.bounds,
            &self.localizer,
            &self.layout.language,
            &transitions,
        );
        // A freshly rebuilt section opens on the cut the last session left.
        // One cut is stored for every board and clamped to this one's own
        // range, which is the simpler rule than a map keyed by board identity.
        if self.stackup_view.built > 0
            && let Some(y) = self.layout.section_y
        {
            self.stackup_view.set_section_y(y);
        }
        let mut open = self.menus.show_stackup;
        let window = floating_window(
            self.layout.windows.get("stackup").copied(),
            "stackup",
            self.localizer.tr("action-stackup"),
            [1040.0, 640.0],
        );
        let (board, view, localizer) = (&mut self.board, &mut self.stackup_view, &self.localizer);
        let theme = self.theme;
        let shown = window.open(&mut open).show(ctx, |ui| {
            window_body(ui, board, view, theme, localizer);
        });
        if let Some(rect) = window_rect(&shown)
            && self.layout.windows.get("stackup") != Some(&rect)
        {
            self.layout.windows.insert("stackup".to_owned(), rect);
        }
        self.menus.show_stackup = open;
        self.layout.section_y = Some(self.stackup_view.section.y);
    }
}

#[cfg(test)]
#[path = "stackup_tests.rs"]
mod tests;
