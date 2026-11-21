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

use crate::shared::SharedBoard;
use crate::*;

/// Height of the edit list, in points.
const ROWS_HEIGHT: f32 = 220.0;

/// Height of the preview diagram, in points.
const PREVIEW_HEIGHT: f32 = 240.0;

/// Slabs the preview builds at most.
///
/// A stackup is two rows per copper layer at most, so a real board never comes
/// near this; a malformed import that carries thousands of rows is cut here so
/// one bad file cannot turn the diagram into thousands of polygons a frame.
const MAX_SLABS: usize = 256;

/// 64-bit FNV-1a, the seed and the prime.
const FNV_OFFSET: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0000_0100_0000_01b3;

/// One slab of the isometric diagram, in pre-scale units.
///
/// A point is `[x, y]` before the window's scale and centre are applied: the
/// screen point is `rect.center() + point * scale`. Building the corners once
/// per stackup rather than once per frame is what keeps the diagram off the
/// frame's cost.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Slab {
    /// The top face, in painting order.
    top: [[f32; 2]; 4],
    /// The front wall below the top face.
    front: [[f32; 2]; 4],
    /// Fill of the top face.
    colour: egui::Color32,
    /// Fill of the wall: the same colour, darkened.
    edge: egui::Color32,
}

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
    /// Copper rows and the word for them.
    copper_label: String,
    /// The line a consistent stackup shows.
    clean_label: String,
    /// The diagram's caption.
    preview_label: String,
    /// Copper layers and their names, for the link lists.
    copper: Vec<(usize, String)>,
    /// One validation line per problem.
    issues: Vec<String>,
    /// The editable rows, so a field's text lives across frames.
    rows: Vec<StackupLayer>,
    /// The diagram's slabs.
    slabs: Vec<Slab>,
    /// Board width, height and the exaggerated side wall, in millimetres.
    drawn: [f32; 3],
    /// Slabs the last refresh built; zero on a cache hit.
    built: usize,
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
            return;
        }
        self.build(board, bounds, localizer, language);
        self.key = Some(key);
        self.built = self.slabs.len();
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
        self.total_label = format!("{:.3} mm", stackup.total_thickness().to_mm());
        self.copper_label = format!(
            "{} {}",
            stackup.copper_count(),
            localizer.tr("stackup-copper")
        );
        self.clean_label = localizer.tr("stackup-clean");
        self.preview_label = localizer.tr("stackup-preview");
        self.copper = board
            .layers
            .iter()
            .enumerate()
            .filter(|(_, layer)| layer.kind() == LayerKind::Copper)
            .map(|(index, layer)| (index, layer.name.clone()))
            .collect();
        self.issues = stackup
            .validate(board)
            .iter()
            .map(|issue| issue_line(issue, localizer))
            .collect();
        self.rows = stackup.layers.clone();

        let width = (bounds[2] - bounds[0]).max(0.1) as f64;
        let height = (bounds[3] - bounds[1]).max(0.1) as f64;
        let total = Nm::new(stackup.total_thickness().get().max(1)).to_mm();
        // The side wall is exaggerated, otherwise a 1.6 mm board on a
        // 200 mm panel is a line.
        let vertical = (height * 0.6).max(total * 12.0);
        self.drawn = [width as f32, height as f32, vertical as f32];
        self.slabs = preview_slabs(stackup, board, width, height, vertical);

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

/// The diagram's slabs, top to bottom, in pre-scale units.
fn preview_slabs(
    stackup: &etcharion_model::Stackup,
    board: &Board,
    width: f64,
    height: f64,
    vertical: f64,
) -> Vec<Slab> {
    let total = Nm::new(stackup.total_thickness().get().max(1)).to_mm();
    let point = |x: f64, y: f64, z: f64| {
        [
            (x + y * 0.5 - width * 0.75) as f32,
            (y * 0.45 - z + vertical * 0.45) as f32,
        ]
    };
    let mut slabs = Vec::with_capacity(stackup.layers.len().min(MAX_SLABS));
    let mut elevation = 0.0;
    for row in stackup.layers.iter().take(MAX_SLABS) {
        let thickness = Nm::new(row.thickness_nm.max(0)).to_mm();
        let bottom = elevation;
        let top = elevation + thickness.max(total * 0.02) * 12.0;
        let colour = slab_colour(row, board);
        let corners = [
            point(0.0, 0.0, top),
            point(width, 0.0, top),
            point(width, height, top),
            point(0.0, height, top),
        ];
        let lower = [
            point(0.0, 0.0, bottom),
            point(width, 0.0, bottom),
            point(width, height, bottom),
            point(0.0, height, bottom),
        ];
        slabs.push(Slab {
            top: corners,
            front: [lower[1], corners[1], corners[2], lower[2]],
            colour,
            edge: colour.gamma_multiply(0.75),
        });
        elevation = top;
    }
    slabs
}

/// The fill of one slab: the copper layer's colour, or the dielectric's grey.
fn slab_colour(row: &StackupLayer, board: &Board) -> egui::Color32 {
    match row.kind {
        etcharion_model::StackupKind::Copper => row
            .layer_index
            .and_then(|index| board.layers.get(index))
            .map_or_else(
                || egui::Color32::from_rgb(200, 140, 40),
                |layer| {
                    let [r, g, b, _] = layer_colour(layer.kind(), layer.side);
                    egui::Color32::from_rgb((r * 255.0) as u8, (g * 255.0) as u8, (b * 255.0) as u8)
                },
            ),
        etcharion_model::StackupKind::Dielectric => egui::Color32::from_rgb(70, 74, 82),
    }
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

/// One change a row's widget reported, applied after the grid has drawn.
///
/// The widget writes into the cached draft, so the field keeps its text between
/// frames; the same value goes to the board through `edit_stackup`, which is
/// what keeps the revision still.
enum RowEdit {
    Name { index: usize, name: String },
    Material { index: usize, material: String },
    Thickness { index: usize, nm: i64 },
    Link { index: usize, layer: Option<usize> },
}

impl RowEdit {
    /// Writes the change into the board's stackup.
    fn apply(self, stackup: &mut etcharion_model::Stackup) {
        match self {
            Self::Name { index, name } => {
                if let Some(row) = stackup.layers.get_mut(index) {
                    row.name = name;
                }
            }
            Self::Material { index, material } => {
                if let Some(row) = stackup.layers.get_mut(index) {
                    row.material = material;
                }
            }
            Self::Thickness { index, nm } => {
                if let Some(row) = stackup.layers.get_mut(index) {
                    row.thickness_nm = nm;
                }
            }
            Self::Link { index, layer } => {
                if let Some(row) = stackup.layers.get_mut(index) {
                    row.layer_index = layer;
                }
            }
        }
    }
}

/// Total thickness, copper count and the rebuild button.
fn header(ui: &mut egui::Ui, board: &mut SharedBoard, view: &StackupView, localizer: &Localizer) {
    ui.horizontal(|ui| {
        ui.strong(view.total_label.as_str());
        ui.weak(view.copper_label.as_str());
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui.button(localizer.tr("action-rebuild")).clicked() {
                let rebuilt = etcharion_model::Stackup::auto_build(board);
                board.edit_stackup(|stackup| *stackup = rebuilt);
            }
        });
    });
}

/// One editable row per stackup layer.
fn rows(ui: &mut egui::Ui, view: &mut StackupView, board: &mut SharedBoard) {
    let mut edits = Vec::new();
    let mut remove = None;
    egui::ScrollArea::vertical()
        .id_salt("stackup-scroll")
        .max_height(ROWS_HEIGHT)
        .show(ui, |ui| {
            egui::Grid::new("stackup-edit")
                .num_columns(5)
                .striped(true)
                .spacing([8.0, 4.0])
                .show(ui, |ui| {
                    for caption in &view.headers {
                        ui.label(egui::RichText::new(caption).size(9.5));
                    }
                    ui.label("");
                    ui.end_row();
                    for (index, row) in view.rows.iter_mut().enumerate() {
                        row_edit(ui, index, row, &view.copper, &mut edits, &mut remove);
                    }
                });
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
    row: &mut StackupLayer,
    copper: &[(usize, String)],
    edits: &mut Vec<RowEdit>,
    remove: &mut Option<usize>,
) {
    let copper_row = row.kind == etcharion_model::StackupKind::Copper;
    ui.label(if copper_row { "Cu" } else { "FR-4" });

    if copper_row {
        let selected = row
            .layer_index
            .and_then(|layer| copper.iter().find(|(i, _)| *i == layer))
            .map_or("—", |(_, name)| name.as_str());
        let before = row.layer_index;
        egui::ComboBox::from_id_salt(("stackup-layer", index))
            .selected_text(egui::RichText::new(selected).size(10.5))
            .width(118.0)
            .show_ui(ui, |ui| {
                for (layer_index, name) in copper {
                    ui.selectable_value(&mut row.layer_index, Some(*layer_index), name);
                }
            });
        if row.layer_index != before {
            edits.push(RowEdit::Link {
                index,
                layer: row.layer_index,
            });
        }
    } else if ui
        .add(egui::TextEdit::singleline(&mut row.name).desired_width(118.0))
        .changed()
    {
        edits.push(RowEdit::Name {
            index,
            name: row.name.clone(),
        });
    }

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
            edits.push(RowEdit::Thickness { index, nm });
        }
    }

    if ui
        .add(egui::TextEdit::singleline(&mut row.material).desired_width(84.0))
        .changed()
    {
        edits.push(RowEdit::Material {
            index,
            material: row.material.clone(),
        });
    }
    if ui.small_button(fonts::ICON_MINUS).clicked() {
        *remove = Some(index);
    }
    ui.end_row();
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
            .size(9.5)
            .color(egui::Color32::from_gray(140)),
    );
    ui.separator();

    let (rect, _) = ui.allocate_exact_size(
        egui::vec2(ui.available_width(), PREVIEW_HEIGHT),
        egui::Sense::hover(),
    );
    let painter = ui.painter_at(rect);
    let [width, height, vertical] = view.drawn;
    let scale = (rect.width() * 0.55 / (width + height * 0.5))
        .min(rect.height() * 0.7 / (height * 0.9 + vertical));
    let centre = rect.center();
    let screen =
        |point: [f32; 2]| egui::pos2(centre.x + point[0] * scale, centre.y + point[1] * scale);
    for slab in &view.slabs {
        painter.add(egui::Shape::convex_polygon(
            slab.top.iter().map(|point| screen(*point)).collect(),
            slab.colour,
            egui::Stroke::new(0.6, egui::Color32::from_black_alpha(120)),
        ));
        // Front edge, so rows read as slabs.
        painter.add(egui::Shape::convex_polygon(
            slab.front.iter().map(|point| screen(*point)).collect(),
            slab.edge,
            egui::Stroke::NONE,
        ));
    }

    painter.text(
        rect.left_bottom() + egui::vec2(8.0, -8.0),
        egui::Align2::LEFT_BOTTOM,
        view.total_label.as_str(),
        egui::FontId::monospace(12.0),
        egui::Color32::LIGHT_GRAY,
    );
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
            rows(ui, view, board);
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
mod tests {
    use super::*;
    use egui_kittest::Harness;
    use egui_kittest::kittest::Queryable;

    /// A board with `copper` linked copper layers and the stackup they imply.
    fn board(copper: usize) -> Board {
        let mut board = Board::new();
        for index in 0..copper {
            board.push(etcharion_model::Layer::new(
                format!("l{index}-F_Cu"),
                LayerKind::Copper,
                etcharion_model::LayerSide::Top,
            ));
        }
        board.stackup = etcharion_model::Stackup::auto_build(&board);
        board
    }

    fn locale() -> Localizer {
        Localizer::new("en").expect("the test locale loads")
    }

    const BOUNDS: [f32; 4] = [0.0, 0.0, 200.0, 150.0];

    #[test]
    fn the_cached_copy_is_built_once_per_stackup() {
        let board = SharedBoard::new(board(10));
        let localizer = locale();
        let mut view = StackupView::default();
        view.refresh(&board, BOUNDS, &localizer, "en");
        let slabs = view.slabs.len();
        assert_eq!(slabs, 19, "ten copper layers make nineteen rows");
        assert_eq!(view.built, slabs, "the first frame built the diagram");

        view.refresh(&board, BOUNDS, &localizer, "en");
        assert_eq!(view.built, 0, "an idle frame rebuilds nothing");
        assert_eq!(view.slabs.len(), slabs);
        assert_eq!(view.rows.len(), 19);
    }

    #[test]
    fn a_row_edit_rebuilds_the_copy_and_keeps_the_revision() {
        let mut board = SharedBoard::new(board(10));
        let localizer = locale();
        let mut view = StackupView::default();
        view.refresh(&board, BOUNDS, &localizer, "en");
        assert_eq!(view.built, 19);
        let revision = board.revision();
        let before = view.total_label.clone();

        board.edit_stackup(|stackup| stackup.layers[0].thickness_nm *= 2);
        assert_eq!(
            board.revision(),
            revision,
            "a stackup row is data, not artwork"
        );
        view.refresh(&board, BOUNDS, &localizer, "en");
        assert_eq!(view.built, 19, "the thickness moved the cached copy");
        assert_ne!(view.total_label, before, "the total follows the row");
    }

    #[test]
    fn the_row_fingerprint_moves_with_every_field_a_row_shows() {
        let plain = board(10);
        let first = stackup_signature(&plain);
        assert_eq!(first, stackup_signature(&plain), "reading twice is stable");

        for change in [
            Box::new(|stackup: &mut etcharion_model::Stackup| {
                stackup.layers[1].thickness_nm += 1;
            }) as Box<dyn Fn(&mut etcharion_model::Stackup)>,
            Box::new(|stackup| stackup.layers[1].name.push('x')),
            Box::new(|stackup| stackup.layers[1].material.push('x')),
            Box::new(|stackup| stackup.layers[0].layer_index = Some(9)),
        ] {
            let mut plain = plain.clone();
            change(&mut plain.stackup);
            assert_ne!(
                first,
                stackup_signature(&plain),
                "a changed row is a new fingerprint"
            );
        }
    }

    #[test]
    fn a_malformed_stackup_stops_at_the_preview_cap() {
        let mut board = SharedBoard::new(board(2));
        board.edit_stackup(|stackup| {
            for index in 0..4_000 {
                stackup.layers.push(StackupLayer::dielectric(
                    format!("Prepreg {index}"),
                    200_000,
                    "FR-4",
                ));
            }
        });
        let mut view = StackupView::default();
        view.refresh(&board, BOUNDS, &locale(), "en");
        assert_eq!(view.slabs.len(), MAX_SLABS, "the diagram is bounded");
    }

    /// The window's body, drawn on a board a test can inspect.
    struct Probe {
        board: SharedBoard,
        view: StackupView,
        localizer: Localizer,
        open: bool,
        bounds: [f32; 4],
    }

    impl Probe {
        fn new(copper: usize) -> Self {
            Self {
                board: SharedBoard::new(board(copper)),
                view: StackupView::default(),
                localizer: locale(),
                open: true,
                bounds: BOUNDS,
            }
        }
    }

    #[test]
    fn drawing_the_window_leaves_the_board_revision_alone() {
        let mut harness = Harness::new_ui_state(
            |ui, probe: &mut Probe| {
                crate::Theme::Dark.apply(ui.ctx());
                probe
                    .view
                    .refresh(&probe.board, probe.bounds, &probe.localizer, "en");
                egui::ScrollArea::vertical().show(ui, |ui| {
                    header(ui, &mut probe.board, &probe.view, &probe.localizer);
                    rows(ui, &mut probe.view, &mut probe.board);
                    actions(ui, &probe.view, &mut probe.board, &probe.localizer);
                    issues(ui, &probe.view);
                    preview(ui, &probe.view);
                });
            },
            Probe::new(10),
        );
        for _ in 0..3 {
            harness.run();
        }
        assert_eq!(
            harness.state().board.revision(),
            0,
            "no frame takes a mutable borrow of the board"
        );
        assert_eq!(harness.state().view.built, 0, "the copy is not rebuilt");
    }

    #[test]
    fn the_title_bar_closes_the_window_on_the_first_frames() {
        let mut harness = Harness::new_ui_state(
            |ui, probe: &mut Probe| {
                crate::Theme::Dark.apply(ui.ctx());
                probe
                    .view
                    .refresh(&probe.board, probe.bounds, &probe.localizer, "en");
                floating_window(None, "stackup-probe", "Stackup", [600.0, 640.0])
                    .open(&mut probe.open)
                    .show(ui.ctx(), |ui| {
                        header(ui, &mut probe.board, &probe.view, &probe.localizer);
                        rows(ui, &mut probe.view, &mut probe.board);
                        preview(ui, &probe.view);
                    });
            },
            Probe::new(10),
        );
        harness.run();
        harness.get_by_label("Close window").click();
        harness.run();
        assert!(!harness.state().open, "the title cross closes the window");
    }

    /// The measurement behind `docs/metrics-log.md` 0.0.772.
    ///
    /// The window body on a synthetic ten-layer board: the first frame builds
    /// the cached copy, the frames after it read it. Run with
    /// `cargo test -p etcharion-ui the_stackup_window_measures -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn the_stackup_window_measures_its_frames() {
        let mut probe = Probe::new(10);
        let ctx = egui::Context::default();
        crate::Theme::Dark.apply(&ctx);
        let mut frames = Vec::new();
        for frame in 0..24 {
            let mut input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(1280.0, 720.0),
                )),
                ..egui::RawInput::default()
            };
            input.time = Some(frame as f64 / 60.0);
            let started = std::time::Instant::now();
            let mut output = ctx.run_ui(input, |ctx| {
                probe
                    .view
                    .refresh(&probe.board, probe.bounds, &probe.localizer, "en");
                floating_window(None, "stackup-measure", "Stackup", [600.0, 640.0]).show(
                    ctx,
                    |ui| {
                        header(ui, &mut probe.board, &probe.view, &probe.localizer);
                        rows(ui, &mut probe.view, &mut probe.board);
                        actions(ui, &probe.view, &mut probe.board, &probe.localizer);
                        issues(ui, &probe.view);
                        preview(ui, &probe.view);
                    },
                );
            });
            output.textures_delta.clear();
            frames.push(started.elapsed().as_secs_f64() * 1000.0);
        }
        let first = frames[0];
        let mut warm = frames[4..].to_vec();
        warm.sort_by(f64::total_cmp);
        println!(
            "19 rows: first frame {first:.3} ms, warm median {:.3} ms, revision {}",
            warm[warm.len() / 2],
            probe.board.revision()
        );
    }
}
