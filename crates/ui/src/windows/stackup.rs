//! The stackup window and its rebuild action.
//!
//! The window is drawn on every frame, but a stackup changes only when a row is
//! edited, so the preview slabs, the labels, the copper list and the validation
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

use super::stackup_preview::{self, Band, Slab, StackView};
use crate::shared::SharedBoard;
use crate::*;

#[path = "stackup_render.rs"]
mod render;
#[path = "stackup_section.rs"]
mod section;
#[path = "stackup_zoom.rs"]
mod zoom;

use render::preview;

/// Height of the edit list, in points.
const ROWS_HEIGHT: f32 = 220.0;

/// Column widths, shared by the caption and every row so the grid's x
/// positions do not move with the text inside a cell.
const KIND_WIDTH: f32 = 42.0;
const NAME_WIDTH: f32 = 138.0;
const THICKNESS_WIDTH: f32 = 94.0;
const MATERIAL_WIDTH: f32 = 100.0;
const ACTION_WIDTH: f32 = 22.0;
const COLUMN_GAP: f32 = 8.0;
const ROW_HEIGHT: f32 = 20.0;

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

/// How the window draws the stack, apart from its data.
///
/// The toggles are window state, not stackup state: they never reach the board
/// and never move the cache key, because the cached copy holds the material and
/// the arrangement is decided while painting.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct ViewOptions {
    /// Which projection the preview draws.
    pub(crate) mode: StackView,
    /// Whether a band keeps its own thickness instead of one equal height.
    pub(crate) real_heights: bool,
    /// Whether the rows are drawn apart.
    pub(crate) gaps: bool,
    /// Whether the rows carry their names.
    pub(crate) names: bool,
}

impl Default for ViewOptions {
    fn default() -> Self {
        Self {
            mode: StackView::Section,
            real_heights: true,
            gaps: false,
            names: true,
        }
    }
}

/// What the window shows, built once per stackup edit.
#[derive(Default)]
pub(crate) struct StackupView {
    key: Option<StackupKey>,
    language: String,
    /// The four column captions.
    headers: [String; 4],
    /// Total thickness, as it is printed.
    total_label: String,
    /// The outline's size, as the caption prints it.
    outline_label: String,
    /// Copper rows and the word for them.
    copper_label: String,
    /// The line the header shows when a plate's artwork was cut to its cap.
    artwork_label: String,
    /// Whether a copper plate carried more artwork outlines than the cap.
    artwork_thinned: bool,
    /// The line a consistent stackup shows.
    clean_label: String,
    /// The chip's words and its hover reason.
    consistent_label: String,
    inconsistent_label: String,
    /// Whether the arranged stack validates, and the first reason when not.
    consistent: bool,
    reason: Option<String>,
    /// The diagram's caption.
    preview_label: String,
    /// The switch and toggle captions.
    view_labels: ViewLabels,
    /// The stack's row count, for the height bar.
    rows_label: String,
    /// Copper layers and their names, for the link lists.
    copper: Vec<(usize, String)>,
    /// One validation line per problem.
    issues: Vec<String>,
    /// The editable rows, arranged against the board, so a field's text lives
    /// across frames and its stored source stays known.
    rows: Vec<etcharion_model::StackupRow>,
    /// The diagram's slabs, top to bottom.
    slabs: Vec<Slab>,
    /// The rows as section bands, in the same order as the slabs.
    bands: Vec<Band>,
    /// Small-via ellipses on the top slab's face.
    holes: Vec<Vec<[f32; 2]>>,
    /// Projected plan extent and the stack's screen height.
    plan: [f32; 2],
    /// Screen height of the material, without the seams.
    lift: f32,
    /// Screen height of the exploded stack, gaps included.
    stack: f32,
    /// The plate's x span, in board millimetres.
    span: [f32; 2],
    /// The two planes the 2.5D view cuts on.
    cut: stackup_preview::Cut,
    /// The section line and the hits it crosses.
    section: stackup_preview::SectionModel,
    /// How the diagram is drawn: view, heights, gaps and names.
    options: ViewOptions,
    /// Where the 2.5D pane is zoomed and panned to; the 2D section ignores it.
    ///
    /// It is deliberately not part of the cache key: the slabs are in board
    /// millimetres, so the transform is applied while painting and a wheel
    /// notch rebuilds no plate.
    transform: zoom::ViewTransform,
    /// Slabs and holes the last refresh built; zero on a cache hit.
    built: usize,
    built_holes: usize,
}

/// The switch and toggle captions, one set per language build.
#[derive(Default)]
struct ViewLabels {
    section: String,
    projected: String,
    cutaway: String,
    exploded: String,
    real_heights: String,
    gaps: String,
    names: String,
    fit: String,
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
    ) {
        let key = StackupKey {
            identity: board.identity(),
            revision: board.revision(),
            rows: stackup_signature(board),
            bounds: bounds.map(f32::to_bits),
        };
        if self.key == Some(key) && self.language == language {
            self.built = 0;
            self.built_holes = 0;
            return;
        }
        self.build(board, bounds, localizer, language);
        self.key = Some(key);
        self.built = self.slabs.len();
        self.built_holes = self.holes.len()
            + self
                .slabs
                .iter()
                .map(|slab| slab.holes.len())
                .sum::<usize>();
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
    ) {
        let stackup = &board.stackup;
        self.headers = [
            localizer.tr("stackup-kind"),
            localizer.tr("stackup-name"),
            localizer.tr("stackup-thickness"),
            localizer.tr("stackup-material"),
        ];
        self.clean_label = localizer.tr("stackup-clean");
        self.consistent_label = localizer.tr("stackup-consistent");
        self.inconsistent_label = localizer.tr("stackup-inconsistent");
        self.preview_label = localizer.tr("stackup-preview");
        self.view_labels = ViewLabels {
            section: localizer.tr("stackup-view-2d"),
            projected: localizer.tr("stackup-view-25d"),
            cutaway: localizer.tr("stackup-view-cutaway"),
            exploded: localizer.tr("stackup-view-exploded"),
            real_heights: localizer.tr("stackup-real-heights"),
            gaps: localizer.tr("stackup-gaps"),
            names: localizer.tr("stackup-names"),
            fit: localizer.tr("stackup-fit"),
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
        self.rows_label = format!("{} {}", rows.len(), localizer.tr("panel-rows"));
        let arranged = etcharion_model::Stackup {
            layers: rows.iter().map(|row| row.row.clone()).collect(),
        };
        self.total_label = format!("{:.3} mm", arranged.total_thickness().to_mm());
        self.copper_label = format!(
            "{} {}",
            arranged.copper_count(),
            localizer.tr("stackup-copper")
        );
        self.issues = arranged
            .validate(board)
            .iter()
            .map(|issue| issue_line(issue, localizer))
            .collect();
        self.consistent = self.issues.is_empty();
        self.reason = self.issues.first().cloned();

        let size = stackup_preview::size(board, bounds);
        self.outline_label = format!(
            "{} {:.1} × {:.1} mm",
            localizer.tr("stackup-outline"),
            size[0],
            size[1]
        );
        self.artwork_label = localizer.tr("stackup-artwork-thinned");
        let preview = stackup_preview::build(&rows, board, bounds, localizer);
        self.artwork_thinned = preview.thinned;
        self.slabs = preview.slabs;
        self.bands = preview.bands;
        self.holes = preview.holes;
        self.plan = preview.plan;
        self.lift = preview.lift;
        self.stack = preview.stack;
        self.span = preview.span;
        self.cut = preview.cut;
        self.section = preview.section;
        self.rows = rows;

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

/// Total thickness, copper count, the consistency chip and the rebuild button.
fn header(ui: &mut egui::Ui, board: &mut SharedBoard, view: &StackupView, localizer: &Localizer) {
    ui.horizontal(|ui| {
        ui.strong(view.total_label.as_str());
        ui.weak(view.copper_label.as_str());
        if view.artwork_thinned {
            ui.weak(view.artwork_label.as_str());
        }
        let (text, colour) = if view.consistent {
            (
                view.consistent_label.as_str(),
                egui::Color32::from_rgb(0x48, 0xd5, 0x97),
            )
        } else {
            (
                view.inconsistent_label.as_str(),
                egui::Color32::from_rgb(0xf6, 0xc4, 0x53),
            )
        };
        let chip = egui::Frame::NONE
            .fill(colour.gamma_multiply(0.16))
            .corner_radius(4.0)
            .inner_margin(egui::Margin::symmetric(6, 2));
        let response = chip.show(ui, |ui| {
            ui.label(egui::RichText::new(text).size(9.5).color(colour));
        });
        if let Some(reason) = &view.reason {
            response.response.on_hover_text(reason);
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui.button(localizer.tr("action-rebuild")).clicked() {
                let rebuilt = etcharion_model::Stackup::auto_build(board);
                board.edit_stackup(|stackup| *stackup = rebuilt);
            }
        });
    });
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
                column(ui, MATERIAL_WIDTH, |ui| {
                    ui.label(egui::RichText::new(&view.headers[3]).size(9.5));
                });
            });
            for (index, row) in view.rows.iter_mut().enumerate() {
                ui.horizontal(|ui| {
                    if row_edit(ui, index, row, &view.copper, &mut remove, localizer) {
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

/// One row's five cells; a change is collected rather than written here.
fn row_edit(
    ui: &mut egui::Ui,
    index: usize,
    view_row: &mut etcharion_model::StackupRow,
    copper: &[(usize, String)],
    remove: &mut Option<usize>,
    localizer: &Localizer,
) -> bool {
    let mut changed = false;
    let row = &mut view_row.row;
    let copper_row = row.kind == etcharion_model::StackupKind::Copper;
    column(ui, KIND_WIDTH, |ui| {
        let text = if copper_row { "Cu" } else { "FR-4" };
        let label = if view_row.added {
            ui.label(egui::RichText::new(format!("{text} *")).size(10.5))
        } else {
            ui.label(egui::RichText::new(text).size(10.5))
        };
        if view_row.added {
            label.on_hover_text(localizer.tr("stackup-added"));
        }
    });

    column(ui, NAME_WIDTH, |ui| {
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
            changed |= row.layer_index != before;
        } else {
            changed |= ui
                .add(egui::TextEdit::singleline(&mut row.name).desired_width(NAME_WIDTH - 4.0))
                .changed();
        }
    });

    column(ui, THICKNESS_WIDTH, |ui| {
        let mut mm = Nm::new(row.thickness_nm).to_mm();
        if ui
            .add(
                egui::DragValue::new(&mut mm)
                    .speed(0.005)
                    .range(0.01..=10.0)
                    .suffix(" mm"),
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

    column(ui, MATERIAL_WIDTH, |ui| {
        changed |= ui
            .add(egui::TextEdit::singleline(&mut row.material).desired_width(MATERIAL_WIDTH - 4.0))
            .changed();
    });

    column(ui, ACTION_WIDTH, |ui| {
        let action = ui
            .small_button(fonts::ICON_MINUS)
            .on_hover_text(localizer.tr("action-delete"));
        if action.clicked() {
            *remove = view_row.source;
        }
    });
    changed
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
    /// Draws and edits the physical stackup, with a 2D section and a 2.5D view.
    ///
    /// The preview is a diagram, not a render: the 2D pane stacks the rows as
    /// bands cut on the section line, and the 2.5D pair projects every board
    /// body once and lifts each row's plate to its own height. Both read the
    /// cached copy, so editing above still shows a thickness change in the same
    /// window.
    pub(crate) fn stackup_window(&mut self, ctx: &egui::Context) {
        self.stackup_view.refresh(
            &self.board,
            self.frame.bounds,
            &self.localizer,
            &self.layout.language,
        );
        let mut open = self.menus.show_stackup;
        let window = floating_window(
            self.layout.windows.get("stackup").copied(),
            "stackup",
            self.localizer.tr("action-stackup"),
            [600.0, 640.0],
        );
        let (board, view, localizer) = (&mut self.board, &mut self.stackup_view, &self.localizer);
        let theme = self.theme;
        let shown = window.open(&mut open).show(ctx, |ui| {
            header(ui, board, view, localizer);
            ui.separator();
            rows(ui, view, board, localizer);
            actions(ui, view, board, localizer);
            issues(ui, view);
            ui.separator();
            preview(ui, view, theme, localizer);
        });
        if let Some(rect) = window_rect(&shown)
            && self.layout.windows.get("stackup") != Some(&rect)
        {
            self.layout.windows.insert("stackup".to_owned(), rect);
        }
        self.menus.show_stackup = open;
    }
}

#[cfg(test)]
#[path = "stackup_tests.rs"]
mod tests;
