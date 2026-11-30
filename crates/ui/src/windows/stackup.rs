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

use super::stackup_preview::{self, Slab};
use crate::shared::SharedBoard;
use crate::*;

/// Height of the edit list, in points.
const ROWS_HEIGHT: f32 = 220.0;

/// Height of the preview diagram, in points.
const PREVIEW_HEIGHT: f32 = 240.0;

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
    /// Small-via ellipses on the top slab's face.
    holes: Vec<Vec<[f32; 2]>>,
    /// Projected plan extent and the stack's screen height.
    plan: [f32; 2],
    /// Screen height of the material, without the explosion gaps.
    lift: f32,
    /// Screen height of the exploded stack, gaps included.
    stack: f32,
    /// Slabs and holes the last refresh built; zero on a cache hit.
    built: usize,
    built_holes: usize,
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
        let preview = stackup_preview::build(&rows, board, bounds);
        self.slabs = preview.slabs;
        self.holes = preview.holes;
        self.plan = preview.plan;
        self.lift = preview.lift;
        self.stack = preview.stack;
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

/// The isometric diagram, drawn from the cached slabs.
fn preview(ui: &mut egui::Ui, view: &StackupView) {
    ui.label(
        egui::RichText::new(view.preview_label.as_str())
            .size(9.0)
            .color(egui::Color32::from_gray(140)),
    );

    let available = ui.available_width();
    let horizontal = view.plan[0].max(1.0);
    let depth = view.plan[1].max(1.0);
    // The diagram takes the window's width; its height follows that scale so a
    // narrow window does not leave the preview swimming in empty space. The
    // left margin holds the height bar and its labels. The plan is scaled, the
    // stack's screen-point height is added as it stands.
    let paper = (available - 16.0 - BAR_SPACE).max(40.0);
    let by_width = paper / horizontal;
    let natural = depth * by_width + view.stack + BAR_MARGIN;
    let (rect, _) = ui.allocate_exact_size(
        egui::vec2(available, natural.clamp(150.0, PREVIEW_HEIGHT)),
        egui::Sense::hover(),
    );
    let painter = ui.painter_at(rect);
    let room = (rect.height() - BAR_MARGIN - view.stack).max(20.0);
    let scale = by_width.min(room / depth).max(0.001);
    let middle = rect.center().y;
    let centre_x = rect.center().x + BAR_SPACE * 0.5;
    let screen = |point: [f32; 2], down: f32| {
        egui::pos2(
            centre_x + point[0] * scale,
            middle + point[1] * scale + down - view.stack * 0.5,
        )
    };
    // Bottom row first: the nearest slab paints over the one behind it.
    for slab in view.slabs.iter().rev() {
        paint_slab(&painter, slab, &screen);
    }
    // Small vias stay marks on the top face, at the top of the exploded stack.
    for ring in &view.holes {
        painter.add(egui::Shape::convex_polygon(
            ring.iter().map(|point| screen(*point, 0.0)).collect(),
            HOLE_FILL,
            egui::Stroke::NONE,
        ));
    }
    // The bar measures the cut, not the material's projection: a true-scale
    // 0.74 mm rule is too short to read, so it is a separate rule in the left
    // margin, at least [`BAR_MIN`] points tall, with a tick per row boundary.
    let mut ticks: Vec<f32> = view
        .slabs
        .iter()
        .flat_map(|slab| [slab.elevation, slab.elevation + slab.drop])
        .collect();
    ticks.sort_by(f32::total_cmp);
    ticks.dedup_by(|a, b| (*a - *b).abs() < 0.5);
    let span = view.stack.max(1.0);
    let height = span.max(BAR_MIN);
    height_bar(
        &painter,
        rect.left() + BAR_SPACE - 12.0,
        middle - height * 0.5,
        height,
        span,
        &ticks,
        &format!("{}\n{}", view.total_label, view.rows_label),
    );

    ui.horizontal(|ui| {
        ui.label(
            egui::RichText::new(view.total_label.as_str())
                .size(9.0)
                .color(egui::Color32::from_gray(150)),
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.label(
                egui::RichText::new(view.outline_label.as_str())
                    .size(9.0)
                    .color(egui::Color32::from_gray(150)),
            );
        });
    });
}

/// Width reserved at the diagram's left for the height bar and its labels.
const BAR_SPACE: f32 = 92.0;

/// Shortest height bar that is still readable, in points.
const BAR_MIN: f32 = 44.0;

/// Breathing room above and below the diagram, in points.
const BAR_MARGIN: f32 = 24.0;

/// Draws the stack's height ruler in the left margin.
///
/// `span` is the diagram's own stack height and `height` is the rule's height:
/// the two differ when the projection is shorter than [`BAR_MIN`], and the tick
/// positions stay proportional in that shorter rule. The total millimetres and
/// the row count sit beside the top of the rule.
fn height_bar(
    painter: &egui::Painter,
    x: f32,
    top: f32,
    height: f32,
    span: f32,
    ticks: &[f32],
    label: &str,
) {
    let colour = egui::Color32::from_rgb(150, 158, 150);
    let rule = egui::Stroke::new(1.0, colour);
    let bottom = top + height;
    painter.line_segment([egui::pos2(x, top), egui::pos2(x, bottom)], rule);
    let mapped = |depth: f32| top + (depth / span).clamp(0.0, 1.0) * height;
    for depth in ticks {
        let y = mapped(*depth);
        painter.line_segment([egui::pos2(x - 5.0, y), egui::pos2(x + 3.0, y)], rule);
    }
    painter.text(
        egui::pos2(x - 10.0, top - 2.0),
        egui::Align2::RIGHT_TOP,
        label,
        egui::FontId::proportional(10.5),
        colour,
    );
}

/// The hole and cutout fill.
const HOLE_FILL: egui::Color32 = egui::Color32::from_rgb(16, 20, 16);

/// One point: wide enough that the cut line of every layer reads against the
/// window's dark background on its own.
const EDGE: f32 = 1.0;

/// Draws one solid plate: its side wall, its top face and its drill cuts.
fn paint_slab(
    painter: &egui::Painter,
    slab: &stackup_preview::Slab,
    screen: &impl Fn([f32; 2], f32) -> egui::Pos2,
) {
    paint_wall(
        painter,
        &slab.body,
        screen,
        slab.elevation,
        slab.drop,
        slab.side,
    );
    // The foot's edge draws the layer's cut line below the wall; the top's edge
    // closes the plate. Both share the material's darker shade.
    ring_edge(
        painter,
        &slab.body.outer,
        screen,
        slab.elevation + slab.drop,
        slab.edge,
    );
    paint_face(
        painter,
        &slab.body,
        screen,
        slab.elevation,
        slab.top,
        slab.edge,
    );
    for inlay in &slab.inlays {
        paint_face(
            painter,
            inlay,
            screen,
            slab.elevation,
            slab.inlay,
            slab.edge,
        );
    }
    // Drills are painted last so their dark rings cut the inlays too.
    for hole in &slab.holes {
        hole_wall(painter, &hole.ring, screen, slab.elevation, slab.drop);
        painter.add(egui::Shape::convex_polygon(
            hole.ring
                .iter()
                .map(|point| screen(*point, slab.elevation))
                .collect(),
            HOLE_FILL,
            egui::Stroke::NONE,
        ));
    }
}

/// Builds the wall of one drill cut as a ring of quads.
///
/// The wall is a mesh rather than one 24-point convex polygon: the band between
/// the top ring and the foot is not convex, and a convex fill fans across it,
/// leaving spikes outside the hole.
fn hole_wall(
    painter: &egui::Painter,
    ring: &[[f32; 2]],
    screen: &impl Fn([f32; 2], f32) -> egui::Pos2,
    depth: f32,
    drop: f32,
) {
    let mut mesh = egui::Mesh::default();
    for index in 0..ring.len() {
        let a = ring[index];
        let b = ring[(index + 1) % ring.len()];
        let base = mesh.vertices.len() as u32;
        mesh.colored_vertex(screen(a, depth), HOLE_FILL);
        mesh.colored_vertex(screen(b, depth), HOLE_FILL);
        mesh.colored_vertex(screen(b, depth + drop), HOLE_FILL);
        mesh.colored_vertex(screen(a, depth + drop), HOLE_FILL);
        mesh.add_triangle(base, base + 1, base + 2);
        mesh.add_triangle(base, base + 2, base + 3);
    }
    painter.add(egui::Shape::mesh(mesh));
}

/// Fills the wall quads between a plate's top edge and its foot.
fn paint_wall(
    painter: &egui::Painter,
    face: &stackup_preview::Face,
    screen: &impl Fn([f32; 2], f32) -> egui::Pos2,
    depth: f32,
    drop: f32,
    fill: egui::Color32,
) {
    for (a, b) in &face.walls {
        let a = face.outer[*a as usize];
        let b = face.outer[*b as usize];
        painter.add(egui::Shape::convex_polygon(
            vec![
                screen(a, depth),
                screen(b, depth),
                screen(b, depth + drop),
                screen(a, depth + drop),
            ],
            fill,
            egui::Stroke::NONE,
        ));
    }
}

/// Fills one silhouette and cuts its stored holes out of the fill.
fn paint_face(
    painter: &egui::Painter,
    face: &stackup_preview::Face,
    screen: &impl Fn([f32; 2], f32) -> egui::Pos2,
    depth: f32,
    fill: egui::Color32,
    edge: egui::Color32,
) {
    let point = |index: u32| {
        let point = face.outer[index as usize];
        screen(point, depth)
    };
    if face.triangles.is_empty() {
        painter.add(egui::Shape::convex_polygon(
            face.outer
                .iter()
                .map(|point| screen(*point, depth))
                .collect(),
            fill,
            egui::Stroke::new(EDGE, edge),
        ));
        return;
    }
    let mut mesh = egui::Mesh::default();
    for triangle in &face.triangles {
        let base = mesh.vertices.len() as u32;
        for index in triangle {
            mesh.colored_vertex(point(*index), fill);
        }
        mesh.add_triangle(base, base + 1, base + 2);
    }
    painter.add(egui::Shape::mesh(mesh));
    ring_edge(painter, &face.outer, screen, depth, edge);
    for hole in &face.holes {
        painter.add(egui::Shape::convex_polygon(
            hole.iter().map(|point| screen(*point, depth)).collect(),
            HOLE_FILL,
            egui::Stroke::NONE,
        ));
        ring_edge(painter, hole, screen, depth, edge);
    }
}

/// Draws a one-point closed line around a ring at `depth`.
fn ring_edge(
    painter: &egui::Painter,
    ring: &[[f32; 2]],
    screen: &impl Fn([f32; 2], f32) -> egui::Pos2,
    depth: f32,
    edge: egui::Color32,
) {
    if ring.len() < 2 {
        return;
    }
    painter.add(egui::Shape::closed_line(
        ring.iter().map(|point| screen(*point, depth)).collect(),
        egui::Stroke::new(EDGE, edge),
    ));
}

impl Shell {
    /// Draws and edits the physical stackup, with an isometric preview.
    ///
    /// The preview is a diagram, not a render: the board outline is projected
    /// once and each row is a parallelogram at its own height. Editing sits
    /// above it, so a thickness change is visible in the same window.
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
        let shown = window.open(&mut open).show(ctx, |ui| {
            header(ui, board, view, localizer);
            ui.separator();
            rows(ui, view, board, localizer);
            actions(ui, view, board, localizer);
            issues(ui, view);
            ui.separator();
            preview(ui, view);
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
