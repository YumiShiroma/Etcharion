//! One row in the layer list.

use crate::*;

/// The visibility dot's box, in points.
pub(crate) const DOT_WIDTH: f32 = 9.0;

/// The grip icon's box: the part rows give it the same nine points, so the
/// layer rows and the part rows start their names at the same x.
pub(crate) const GRIP_WIDTH: f32 = 9.0;

/// The type picker's width when the panel has room for it.
pub(crate) const TYPE_WIDTH: f32 = 112.0;

/// The narrowest the type picker may draw: below this the name has no room
/// left anyway, and a shrunken picker is still the same click target.
pub(crate) const TYPE_MIN_WIDTH: f32 = 36.0;

/// The room a name keeps before the type picker grows past its minimum.
pub(crate) const NAME_MIN_WIDTH: f32 = 40.0;

/// The object count's column. One width for every row keeps the column from
/// shifting as the numbers grow.
pub(crate) const OBJECTS_WIDTH: f32 = 34.0;

/// The narrowest a row may draw, and the room it leaves for the scrollbar.
pub(crate) const ROW_MIN_WIDTH: f32 = 140.0;
/// Space kept at the row's right edge for the list's scrollbar.
pub(crate) const SCROLLBAR_ALLOWANCE: f32 = 14.0;

/// The width one layer row draws at in a panel `available` points wide.
pub(crate) fn row_width(available: f32) -> f32 {
    (available - SCROLLBAR_ALLOWANCE).max(ROW_MIN_WIDTH)
}

/// The width of the fixed group at a row's right edge: every optional column
/// the row's own control list carries, with the gaps between them.
///
/// The list is the one the row draws from, so the measurement and the drawing
/// cannot disagree about which columns exist. `swatch` is one colour button's
/// width (egui's control height), `spacing` the gap between two widgets.
pub(crate) fn trailing_width(controls: &[RowControl], swatch: f32, spacing: f32) -> f32 {
    let mut width = 0.0;
    let mut gap = 0.0;
    for control in controls {
        let column = match control {
            RowControl::Objects => OBJECTS_WIDTH,
            RowControl::FlashColour | RowControl::DrawColour => swatch,
            RowControl::Visibility | RowControl::Grip | RowControl::Type | RowControl::Name => {
                continue;
            }
        };
        width += column + gap;
        gap = spacing;
    }
    width
}

/// The type picker and name widths a row of `room` points leaves.
pub(crate) struct RowColumns {
    pub(crate) ty: f32,
    pub(crate) name: f32,
}

/// Splits a row between its type picker and its name.
///
/// The dot, the grip and the trailing group are fixed; the picker keeps its
/// [`TYPE_WIDTH`] while there is room, shrinks to [`TYPE_MIN_WIDTH`] to keep the
/// swatches inside a narrow panel, and the name takes what is left, never less
/// than nothing. The four gaps are dot-grip, grip-type, type-name and
/// name-group.
pub(crate) fn row_columns(room: f32, trailing: f32, spacing: f32) -> RowColumns {
    let fixed = DOT_WIDTH + GRIP_WIDTH + trailing + 4.0 * spacing;
    let ty = (room - fixed - NAME_MIN_WIDTH).clamp(TYPE_MIN_WIDTH, TYPE_WIDTH);
    RowColumns {
        ty,
        name: (room - fixed - ty).max(0.0),
    }
}

/// One control a stack row draws, in the row's left-to-right column order.
///
/// A layer row and a part row get the same list from [`row_controls`]: the
/// overlay is a row of the stack, not a footnote with a shorter set of columns.
/// The optional columns are the object count and the two swatches.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum RowControl {
    /// The visibility dot.
    Visibility,
    /// The drag grip.
    Grip,
    /// The type, or the part kind and its side.
    Type,
    /// The layer or overlay name.
    Name,
    /// The object or part count.
    Objects,
    /// The flash colour swatch.
    FlashColour,
    /// The draw colour swatch.
    DrawColour,
}

/// Every row's four fixed columns, without either optional group.
const PLAIN_CONTROLS: [RowControl; 4] = [
    RowControl::Visibility,
    RowControl::Grip,
    RowControl::Type,
    RowControl::Name,
];

/// The fixed columns plus the object count.
const OBJECT_CONTROLS: [RowControl; 5] = [
    RowControl::Visibility,
    RowControl::Grip,
    RowControl::Type,
    RowControl::Name,
    RowControl::Objects,
];

/// The fixed columns plus the two colour swatches.
const COLOUR_CONTROLS: [RowControl; 6] = [
    RowControl::Visibility,
    RowControl::Grip,
    RowControl::Type,
    RowControl::Name,
    RowControl::FlashColour,
    RowControl::DrawColour,
];

/// The fixed columns plus the object count and the two swatches.
const FULL_CONTROLS: [RowControl; 7] = [
    RowControl::Visibility,
    RowControl::Grip,
    RowControl::Type,
    RowControl::Name,
    RowControl::Objects,
    RowControl::FlashColour,
    RowControl::DrawColour,
];

/// The controls a row draws, with the columns the user turned on.
///
/// The trailing group is built right to left, so the list is written left to
/// right: the object count, then the flash swatch, then the draw swatch at the
/// outer edge. Both row builders ask this one function, which is what makes
/// their control sets equal rather than coincidentally similar. The four
/// answers are written out once, so a row takes a slice of one instead of
/// building a vector every frame.
pub(crate) fn row_controls(colours: bool, objects: bool) -> &'static [RowControl] {
    match (colours, objects) {
        (false, false) => &PLAIN_CONTROLS,
        (false, true) => &OBJECT_CONTROLS,
        (true, false) => &COLOUR_CONTROLS,
        (true, true) => &FULL_CONTROLS,
    }
}

/// Everything the shell needs to describe one layer.
pub(crate) struct LayerRow {
    pub(crate) name: String,
    /// The name lowercased, so a search does not lowercase every row every
    /// frame.
    pub(crate) name_lower: String,
    pub(crate) ty: etcharion_model::LayerType,
    /// The type spelled the way the table shows it, lowercased, for the same
    /// reason.
    pub(crate) ty_lower: String,
    pub(crate) visible: bool,
    pub(crate) objects: usize,
    /// Objects per D-code, so a lookup is a map query rather than a scan of
    /// the row's whole aperture list.
    pub(crate) apertures: std::collections::BTreeMap<u32, usize>,
}

impl LayerRow {
    /// Builds a row from a board layer, counting its objects per aperture.
    ///
    /// The only way a row is built: the layer table and the load path both come
    /// through here, so the lowercased search fields and the aperture counts
    /// cannot drift apart.
    pub(crate) fn for_layer(layer: &etcharion_model::Layer, visible: bool) -> Self {
        let mut counts: std::collections::BTreeMap<u32, usize> = std::collections::BTreeMap::new();
        for object in &layer.objects {
            *counts.entry(object.aperture).or_default() += 1;
        }
        Self {
            name_lower: layer.name.to_lowercase(),
            ty_lower: layer.ty.to_string().to_lowercase(),
            name: layer.name.clone(),
            ty: layer.ty,
            visible,
            objects: layer.len(),
            apertures: counts,
        }
    }
}

/// Whether a layer belongs to the stencil scope.
///
/// Copper and paste on the two outer sides, plus the board outline, plus the
/// fiducial layer the stencil is registered with. The set the Stencil layer
/// table and the stencil export share, so a drill layer can never be ticked into
/// a stencil order.
pub(crate) fn in_stencil_scope(ty: etcharion_model::LayerType) -> bool {
    if ty == etcharion_model::LayerType::Fiducial {
        return true;
    }
    match ty.kind() {
        LayerKind::Outline => true,
        LayerKind::Copper | LayerKind::Paste => matches!(
            ty.side(),
            Some(etcharion_model::LayerSide::Top | etcharion_model::LayerSide::Bottom)
        ),
        _ => false,
    }
}

impl LayerRow {
    /// The coarse bucket, derived from the type.
    pub(crate) fn kind(&self) -> LayerKind {
        self.ty.kind()
    }

    /// Whether Stencil shows this layer: copper and paste on the two outer
    /// sides, plus the board outline, and nothing else.
    ///
    /// The coarse bucket and the side decide, not the spelling of the type: a
    /// paste layer a fabricator named `PASTE_TOP` or `Stencil_1` is still the
    /// content the stencil is cut from, and it belongs beside its copper. The
    /// outline is not paste, but the stencil is aligned to the board it is cut
    /// for, so its cut edge stays visible.
    pub(crate) fn on_stencil(&self) -> bool {
        in_stencil_scope(self.ty)
    }

    /// Whether this is the board outline, the cut edge of the job.
    pub(crate) fn is_outline(&self) -> bool {
        self.kind() == LayerKind::Outline
    }
}

/// Registers one interactive area of a stack row.
///
/// The body, the grip and the name answer the same gesture: a click selects the
/// row, a double click isolates it and a drag lifts it. The areas are separate
/// widgets because a selectable label on top of the row would otherwise keep
/// the drag for its text selection; the panel registers the grip and the name
/// after the row's content, so they sit above those labels and start the drag.
pub(crate) fn row_area(ui: &mut egui::Ui, id: egui::Id, rect: egui::Rect) -> egui::Response {
    ui.interact(rect, id, egui::Sense::click_and_drag())
}

/// The gestures the areas of one row reported this frame.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct RowGestures {
    /// A click landed on the row, the grip or the name.
    pub(crate) clicked: bool,
    /// A double click landed on any of them.
    pub(crate) double_clicked: bool,
    /// A drag started on any of them.
    pub(crate) drag_started: bool,
}

impl RowGestures {
    /// Folds the row's areas into one answer, so one gesture has one handler.
    pub(crate) fn of(areas: impl IntoIterator<Item = egui::Response>) -> Self {
        let mut gestures = Self::default();
        for area in areas {
            gestures.clicked |= area.clicked();
            gestures.double_clicked |= area.double_clicked();
            gestures.drag_started |= area.drag_started();
        }
        gestures
    }
}

/// Which optional columns a stack row draws at its right edge.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct RowTrailing {
    /// The object or part count.
    pub(crate) objects: bool,
    /// The flash and draw swatches.
    pub(crate) colours: bool,
}

/// What every stack row shares before its content differs.
pub(crate) struct RowSpec<'a> {
    /// The row's identity; the grip and the name derive their ids from it.
    pub(crate) id: egui::Id,
    /// The theme the grip and a hidden name draw with.
    pub(crate) theme: Theme,
    /// The visibility dot's colour.
    pub(crate) dot: egui::Color32,
    /// Whether the row is shown.
    pub(crate) visible: bool,
    /// The name the name cell's hover shows.
    pub(crate) name: &'a str,
    /// Whether the row is in the picked set: drawn as a tinted band under the
    /// row, so the visibility dot and the swatches stay untouched.
    pub(crate) picked: bool,
    /// Which optional columns the panel has on.
    pub(crate) trailing: RowTrailing,
}

/// What the scaffold drew: the full row and the gestures of its three areas.
pub(crate) struct RowScaffold {
    /// The full row, the drag target and the drop's landing place.
    pub(crate) rect: egui::Rect,
    /// The click, double click and drag folded from the body, grip and name.
    pub(crate) gestures: RowGestures,
}

/// Draws the part of a stack row that a layer row and a part overlay row share.
///
/// The dot, the grip, the column widths and the three areas that answer a row's
/// gestures are the same in both; only what sits between the grip and the right
/// edge differs, so that arrives as `content`. It is handed the row's columns,
/// the optional columns and whether the dot was clicked this frame, and returns
/// the name cell's rect — or [`egui::Rect::NOTHING`] when it drew something else
/// there. A click selects the row, a double click isolates it and a drag lifts
/// it, from the body, the grip or the name alike; the drop still lands on the
/// whole row [`RowScaffold::rect`].
pub(crate) fn row_scaffold(
    ui: &mut egui::Ui,
    spec: RowSpec<'_>,
    content: impl FnOnce(&mut egui::Ui, RowColumns, RowTrailing, bool) -> egui::Rect,
) -> RowScaffold {
    let width = row_width(ui.available_width());
    let rect = egui::Rect::from_min_size(ui.cursor().min, egui::vec2(width, 20.0));
    // A picked row is a tinted band behind its content: a bar at the edge used
    // to cover the visibility dot it sat on. The accent is already translucent.
    if spec.picked {
        ui.painter().rect_filled(rect, 4, spec.theme.accent_soft());
    }
    let body = row_area(ui, spec.id, rect);
    let controls = row_controls(spec.trailing.colours, spec.trailing.objects);
    let gestures = ui
        .allocate_ui_with_layout(
            egui::vec2(width, 20.0),
            egui::Layout::left_to_right(egui::Align::Center),
            |ui| {
                let spacing = ui.spacing().item_spacing.x;
                let room = trailing_width(controls, ui.spacing().interact_size.x, spacing);
                let columns = row_columns(width, room, spacing);
                let clicked = crate::properties::visibility_toggle(ui, spec.dot, spec.visible);
                let grip_rect = ui
                    .add_sized(
                        [GRIP_WIDTH, 18.0],
                        egui::Label::new(
                            egui::RichText::new(fonts::ICON_GRIP)
                                .size(10.5)
                                .color(spec.theme.text_tertiary()),
                        ),
                    )
                    .rect;
                let name_rect = content(ui, columns, spec.trailing, clicked);
                // The grip and the name sit above the row's content and answer
                // the same gestures, so the small grip is not the only handle.
                let grip = row_area(ui, spec.id.with("grip"), grip_rect);
                let name = row_area(ui, spec.id.with("name"), name_rect).on_hover_text(spec.name);
                RowGestures::of([body, grip, name])
            },
        )
        .inner;
    RowScaffold { rect, gestures }
}

/// Sizes a row's colour swatches to the row height, so the swatch sits centred
/// inside the 20-point outline instead of overhanging its bottom edge.
pub(crate) fn fit_row_swatch(ui: &mut egui::Ui) {
    ui.spacing_mut().interact_size.y = 18.0;
}

/// One part overlay: the row the stack draws for one side of the board.
///
/// The two overlays are the same row twice, so everything that differs between
/// them is a row of [`PART_SIDES`]: a third side would add one row here, not
/// another branch in each of the five places the panel used to spell the side
/// out.
pub(crate) struct PartSide {
    /// The overlay's name key.
    pub(crate) name_key: &'static str,
    /// The side word the type cell shows, as a key.
    pub(crate) side_key: &'static str,
    /// The stack row this side draws as.
    pub(crate) row: StackRow,
    /// Whether the overlay is shown.
    pub(crate) shown: fn(&Layout) -> bool,
    /// Writes the overlay's visibility.
    pub(crate) set_shown: fn(&mut Layout, bool),
}

fn top_parts_shown(layout: &Layout) -> bool {
    layout.show_top_parts
}

fn set_top_parts_shown(layout: &mut Layout, shown: bool) {
    layout.show_top_parts = shown;
}

fn bottom_parts_shown(layout: &Layout) -> bool {
    layout.show_bottom_parts
}

fn set_bottom_parts_shown(layout: &mut Layout, shown: bool) {
    layout.show_bottom_parts = shown;
}

/// The overlays in stack order, top first.
pub(crate) const PART_SIDES: [PartSide; 2] = [
    PartSide {
        name_key: "view-top-parts",
        side_key: "layer-side-top",
        row: StackRow::TopParts,
        shown: top_parts_shown,
        set_shown: set_top_parts_shown,
    },
    PartSide {
        name_key: "view-bottom-parts",
        side_key: "layer-side-bottom",
        row: StackRow::BottomParts,
        shown: bottom_parts_shown,
        set_shown: set_bottom_parts_shown,
    },
];

/// The overlay row for `top`, read from the one table both sides live in.
pub(crate) fn part_side(top: bool) -> &'static PartSide {
    if top { &PART_SIDES[0] } else { &PART_SIDES[1] }
}

/// The rows Stencil lists, in board order.
///
/// The mask is one predicate so the panel, the visibility flags, the picking
/// and the DFM filter can never disagree about which layers the mode shows.
pub(crate) fn stencil_indices(layers: &[LayerRow]) -> Vec<usize> {
    layers
        .iter()
        .enumerate()
        .filter(|(_, layer)| layer.on_stencil())
        .map(|(index, _)| index)
        .collect()
}

/// Whether a layer the shell has not seen before starts visible.
///
/// An imported mechanical layer is a drawing or a route, and a job opens on its
/// artwork; every other kind starts on. That includes the panelizer's `Other`
/// drawings, so a built panel shows its break lines without a click. A toggle
/// the user made is remembered by name in `rebuild_layers` and wins over this.
pub(crate) fn default_visibility(kind: LayerKind) -> bool {
    kind != LayerKind::Mechanical
}

/// What a double click on a layer does to the stack.
///
/// Three states, because the row has three jobs: a hidden layer joins the
/// visible ones, a visible layer becomes the only one (remembering the rest),
/// and the layer that is already alone brings the rest back. A plain toggle —
/// what this used to do — made "show me only this one" a two-step chore on a
/// stack of nine layers, and left no way back.
///
/// Returns the new flags and what to remember for the restore, or `None` when
/// nothing is worth remembering.
pub(crate) fn double_click_visibility(
    visible: &[bool],
    picked: usize,
    restore: Option<&[bool]>,
) -> (Vec<bool>, Option<Vec<bool>>) {
    let mut next = visible.to_vec();
    if picked >= next.len() {
        return (next, restore.map(<[bool]>::to_vec));
    }
    let shown = visible.iter().filter(|on| **on).count();
    match (visible[picked], shown) {
        // A hidden layer is added to what is already there.
        (false, _) => {
            next[picked] = true;
            (next, None)
        }
        // The only visible layer steps back to the stack before the solo.
        (true, 1) => match restore {
            Some(previous) if previous.len() == next.len() => (previous.to_vec(), None),
            _ => (next, None),
        },
        // Everything else goes away and this layer keeps its row.
        (true, _) => {
            for (index, on) in next.iter_mut().enumerate() {
                *on = index == picked;
            }
            (next, Some(visible.to_vec()))
        }
    }
}

/// Applies the layer switches a saved layout remembers, by name.
///
/// A row the file does not name keeps the switch its kind and the session
/// gave it, so a board with new layers opens on their defaults.
pub(crate) fn apply_visibility(
    layers: &mut [LayerRow],
    saved: &std::collections::BTreeMap<String, bool>,
) {
    for row in layers {
        if let Some(visible) = saved.get(&row.name) {
            row.visible = *visible;
        }
    }
}

/// Records every row's switch by name, for the layout to keep.
pub(crate) fn remember_visibility(layers: &[LayerRow]) -> std::collections::BTreeMap<String, bool> {
    layers
        .iter()
        .map(|row| (row.name.clone(), row.visible))
        .collect()
}

/// The visibility flags the board pass, picking and snapping share.
/// Stencil draws only its four layers, so the mask belongs here rather than in
/// each caller.
pub(crate) fn visible_flags(layers: &[LayerRow], mode: Mode) -> Vec<bool> {
    let stencil = mode == Mode::Stencil;
    layers
        .iter()
        .map(|layer| layer.visible && (!stencil || layer.on_stencil()))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_saved_switch_applies_by_name_and_leaves_new_layers_alone() {
        let top =
            etcharion_model::Layer::new("Top", LayerKind::Copper, etcharion_model::LayerSide::Top);
        let bottom = etcharion_model::Layer::new(
            "Bottom",
            LayerKind::Copper,
            etcharion_model::LayerSide::Bottom,
        );
        let mut layers = vec![
            LayerRow::for_layer(&top, true),
            LayerRow::for_layer(&bottom, true),
        ];
        let saved = std::collections::BTreeMap::from([
            ("Top".to_owned(), false),
            ("a layer this board does not have".to_owned(), false),
        ]);
        apply_visibility(&mut layers, &saved);
        assert!(!layers[0].visible);
        assert!(layers[1].visible, "an unnamed row keeps its switch");

        let recorded = remember_visibility(&layers);
        assert_eq!(recorded.get("Top"), Some(&false));
        assert_eq!(recorded.get("Bottom"), Some(&true));
    }

    /// The measurement behind `docs/metrics-log.md` 0.0.769.
    ///
    /// The three paint paths ask `visible_flags` once each per frame; on the
    /// working project that is three vectors of eleven flags. Debug figures are
    /// an upper bound; the test is ignored because the timing is a benchmark,
    /// not an invariant.
    #[test]
    #[ignore]
    fn eleven_visible_flags_measure_their_three_calls() {
        let layers = (0..11)
            .map(|index| {
                LayerRow::for_layer(
                    &etcharion_model::Layer::new(
                        format!("L{index}"),
                        etcharion_model::LayerKind::Copper,
                        etcharion_model::LayerSide::Top,
                    ),
                    true,
                )
            })
            .collect::<Vec<_>>();
        let mut samples = Vec::new();
        for _ in 0..10 {
            let start = std::time::Instant::now();
            let mut bits = 0;
            for _ in 0..3 {
                let flags = visible_flags(&layers, Mode::Cam);
                bits += flags.len();
                std::hint::black_box(flags);
            }
            samples.push(start.elapsed().as_secs_f64() * 1e3);
            std::hint::black_box(bits);
        }
        samples.sort_by(f64::total_cmp);
        println!(
            "visible flags, 3 calls x 11 layers: median {:.5} ms",
            samples[5]
        );
    }

    #[test]
    fn a_double_click_isolates_a_visible_layer_and_adds_a_hidden_one() {
        let all = [true, true, true];
        // A visible layer among others becomes the only one, and the stack is
        // remembered so a second double click can bring it back.
        let (next, restore) = double_click_visibility(&all, 1, None);
        assert_eq!(next, [false, true, false]);
        assert_eq!(restore.as_deref(), Some(&all[..]));

        // A hidden layer joins instead of replacing: clicking hidden rows adds
        // them one by one.
        let (next, restore) = double_click_visibility(&[false, true, false], 2, None);
        assert_eq!(next, [false, true, true]);
        assert_eq!(restore, None, "adding does not start a solo");

        // The layer that is alone steps back to what was there before it.
        let (next, restore) = double_click_visibility(&[false, true, false], 1, Some(&all));
        assert_eq!(next, all);
        assert_eq!(restore, None);

        // Alone with nothing remembered changes nothing.
        let (next, restore) = double_click_visibility(&[false, true, false], 1, None);
        assert_eq!(next, [false, true, false]);
        assert_eq!(restore, None);

        // An index past the end is ignored rather than panicking.
        let (next, _) = double_click_visibility(&all, 7, None);
        assert_eq!(next, all);
    }

    #[test]
    fn a_panel_drawing_is_an_other_row_that_starts_visible() {
        let layer = etcharion_model::Layer::new(
            "Mouse-bite",
            LayerKind::Other,
            etcharion_model::LayerSide::None,
        );
        let row = LayerRow::for_layer(&layer, default_visibility(layer.kind()));
        assert_eq!(row.kind(), LayerKind::Other);
        assert!(row.visible, "the panel's break line opened hidden");
        // A mechanical document still starts off, as it did before.
        assert!(!default_visibility(LayerKind::Mechanical));
        assert!(default_visibility(LayerKind::Copper));
    }

    #[test]
    fn a_part_row_offers_every_control_a_layer_row_does() {
        // Both builders ask row_controls, so this pins the set they share: a
        // future split of the part row cannot quietly drop the type cell or a
        // swatch and still pass.
        let full = row_controls(true, true);
        assert_eq!(
            full,
            [
                RowControl::Visibility,
                RowControl::Grip,
                RowControl::Type,
                RowControl::Name,
                RowControl::Objects,
                RowControl::FlashColour,
                RowControl::DrawColour,
            ]
        );
        for colours in [false, true] {
            for objects in [false, true] {
                let controls = row_controls(colours, objects);
                assert_eq!(
                    controls.contains(&RowControl::Objects),
                    objects,
                    "the object column follows its switch"
                );
                assert_eq!(
                    controls.contains(&RowControl::DrawColour),
                    colours,
                    "the swatches follow their column switch"
                );
            }
        }
    }

    /// The measurement behind `docs/metrics-log.md` 0.0.947.
    ///
    /// Every stack row asked for its control list once per frame, and the
    /// scaffold then searched that list twice for the trailing columns. The old
    /// builder is reproduced here so the saving can be re-timed: a stack of
    /// eleven layers and two overlays, ten runs, median.
    #[test]
    #[ignore]
    fn thirteen_rows_measure_their_control_lists() {
        fn built(colours: bool, objects: bool) -> Vec<RowControl> {
            let mut controls = vec![
                RowControl::Visibility,
                RowControl::Grip,
                RowControl::Type,
                RowControl::Name,
            ];
            if objects {
                controls.push(RowControl::Objects);
            }
            if colours {
                controls.push(RowControl::FlashColour);
                controls.push(RowControl::DrawColour);
            }
            controls
        }
        const ROWS: usize = 13;
        const FRAMES: usize = 10_000;
        let mut before = Vec::new();
        let mut after = Vec::new();
        // Interleaved, so a slow patch of the machine hits both halves alike.
        for _ in 0..10 {
            let start = std::time::Instant::now();
            let mut seen = 0;
            for _ in 0..FRAMES {
                for _ in 0..ROWS {
                    let controls = built(true, true);
                    seen += controls.len()
                        + usize::from(controls.contains(&RowControl::Objects))
                        + usize::from(controls.contains(&RowControl::DrawColour));
                }
            }
            before.push(start.elapsed().as_secs_f64() * 1e3);
            std::hint::black_box(seen);

            let start = std::time::Instant::now();
            let mut width = 0.0;
            for _ in 0..FRAMES {
                for _ in 0..ROWS {
                    let controls = std::hint::black_box(row_controls(true, true));
                    width += trailing_width(controls, 40.0, 6.0);
                }
            }
            after.push(start.elapsed().as_secs_f64() * 1e3);
            std::hint::black_box(width);
        }
        before.sort_by(f64::total_cmp);
        after.sort_by(f64::total_cmp);
        let frame = |samples: &[f64]| samples[5] / FRAMES as f64 * 1e3;
        println!(
            "row control lists, 13 rows: {:.3} µs per frame before, {:.3} µs after",
            frame(&before),
            frame(&after)
        );
    }

    #[test]
    fn both_part_sides_name_their_own_overlay_and_move_their_own_switch() {
        // The five side-dependent values are one row of PART_SIDES each, so the
        // table, not the panel, decides what a side is called and which switch
        // it reads.
        let top = part_side(true);
        let bottom = part_side(false);
        assert_eq!(
            (top.name_key, top.side_key, top.row),
            ("view-top-parts", "layer-side-top", StackRow::TopParts)
        );
        assert_eq!(
            (bottom.name_key, bottom.side_key, bottom.row),
            (
                "view-bottom-parts",
                "layer-side-bottom",
                StackRow::BottomParts
            )
        );
        let mut layout = Layout::default();
        (top.set_shown)(&mut layout, false);
        assert!(!(top.shown)(&layout));
        assert!(
            (bottom.shown)(&layout),
            "the top switch moved the bottom overlay"
        );
        (bottom.set_shown)(&mut layout, false);
        assert!(!(bottom.shown)(&layout));
    }

    #[test]
    fn a_wide_row_leaves_the_name_everything_the_fixed_group_does_not() {
        // The widest side panel, with every column on: the picker keeps its
        // full width, and the name takes the rest instead of a fixed column.
        let trailing = trailing_width(row_controls(true, true), 40.0, 6.0);
        assert_eq!(trailing, 2.0 * 40.0 + OBJECTS_WIDTH + 2.0 * 6.0);
        let columns = row_columns(530.0, trailing, 6.0);
        assert_eq!(columns.ty, TYPE_WIDTH);
        assert_eq!(columns.name, 530.0 - 168.0 - TYPE_WIDTH);
    }

    #[test]
    fn the_narrowest_panel_keeps_the_swatches_inside_the_row() {
        // 240 is the side stack's floor and the frame keeps sixteen points: a
        // row has 210. With the object count and both colours the picker
        // shrinks to its minimum, the name keeps only the remainder, and the
        // fixed group still ends inside the row instead of pushing the
        // swatches out.
        let row = row_width(224.0);
        assert_eq!(row, 210.0);
        let trailing = trailing_width(row_controls(true, true), 40.0, 6.0);
        let columns = row_columns(row, trailing, 6.0);
        assert_eq!(columns.ty, TYPE_MIN_WIDTH);
        assert_eq!(columns.name, 6.0);
        assert!(
            DOT_WIDTH + GRIP_WIDTH + 4.0 * 6.0 + columns.ty + columns.name + trailing <= row + 0.5,
            "the fixed columns left the row"
        );

        // Without the object count the name keeps its minimum and the picker
        // takes what remains.
        let trailing = trailing_width(row_controls(true, false), 40.0, 6.0);
        let columns = row_columns(row, trailing, 6.0);
        assert_eq!(columns.name, NAME_MIN_WIDTH);
        assert_eq!(columns.ty, 42.0);
    }

    #[test]
    fn a_row_without_the_object_count_gives_its_width_to_the_name() {
        let spacing = 6.0;
        let with = trailing_width(row_controls(true, true), 40.0, spacing);
        let without = trailing_width(row_controls(true, false), 40.0, spacing);
        assert_eq!(with - without, OBJECTS_WIDTH + spacing);
        let with = row_columns(400.0, with, spacing).name;
        let without = row_columns(400.0, without, spacing).name;
        assert_eq!(without - with, OBJECTS_WIDTH + spacing);
    }

    #[test]
    fn a_row_never_draws_narrower_than_its_floor() {
        assert_eq!(row_width(80.0), ROW_MIN_WIDTH);
        assert_eq!(row_width(300.0), 300.0 - SCROLLBAR_ALLOWANCE);
    }

    fn board_rows(names: &[(&str, LayerKind, etcharion_model::LayerSide)]) -> Vec<LayerRow> {
        names
            .iter()
            .map(|(name, kind, side)| {
                LayerRow::for_layer(&etcharion_model::Layer::new(*name, *kind, *side), true)
            })
            .collect()
    }

    #[test]
    fn a_board_with_paste_lists_five_stencil_rows_and_one_without_lists_three() {
        let with_paste = board_rows(&[
            ("top", LayerKind::Copper, etcharion_model::LayerSide::Top),
            ("bot", LayerKind::Copper, etcharion_model::LayerSide::Bottom),
            ("F.Paste", LayerKind::Paste, etcharion_model::LayerSide::Top),
            (
                "B.Paste",
                LayerKind::Paste,
                etcharion_model::LayerSide::Bottom,
            ),
            (
                "border",
                LayerKind::Outline,
                etcharion_model::LayerSide::Top,
            ),
            (
                "F.SilkS",
                LayerKind::Silkscreen,
                etcharion_model::LayerSide::Top,
            ),
        ]);
        // The copper, both paste sides and the cut edge; the silkscreen stays
        // out of the stencil.
        assert_eq!(stencil_indices(&with_paste), vec![0, 1, 2, 3, 4]);

        let without_paste = board_rows(&[
            ("top", LayerKind::Copper, etcharion_model::LayerSide::Top),
            ("bot", LayerKind::Copper, etcharion_model::LayerSide::Bottom),
            (
                "border",
                LayerKind::Outline,
                etcharion_model::LayerSide::Top,
            ),
            (
                "F.SilkS",
                LayerKind::Silkscreen,
                etcharion_model::LayerSide::Top,
            ),
        ]);
        assert_eq!(stencil_indices(&without_paste), vec![0, 1, 2]);

        let flags = visible_flags(&with_paste, Mode::Stencil);
        assert_eq!(flags, vec![true, true, true, true, true, false]);

        // Hiding the top paste row takes its objects off the canvas and leaves
        // the copper and the other side alone.
        let mut hidden = with_paste;
        hidden[2].visible = false;
        assert_eq!(
            visible_flags(&hidden, Mode::Stencil),
            vec![true, true, false, true, true, false],
            "the copper, the other paste side and the cut edge stay"
        );
        assert_eq!(
            visible_flags(&hidden, Mode::Cam),
            vec![true, true, false, true, true, true],
            "CAM keeps every layer but the hidden one"
        );
    }

    struct Probe {
        row: egui::Rect,
        grip: egui::Rect,
        name: egui::Rect,
        clicked: bool,
        drag: bool,
    }

    impl Default for Probe {
        fn default() -> Self {
            Self {
                row: egui::Rect::ZERO,
                grip: egui::Rect::ZERO,
                name: egui::Rect::ZERO,
                clicked: false,
                drag: false,
            }
        }
    }

    /// Draws the three areas a real row registers and reports their gestures.
    fn probe(ui: &mut egui::Ui, probe: &mut Probe) {
        let row = egui::Rect::from_min_size(ui.cursor().min, egui::vec2(300.0, 20.0));
        let body = row_area(ui, egui::Id::new("row"), row);
        ui.allocate_space(egui::vec2(300.0, 20.0));
        let grip_rect =
            egui::Rect::from_min_size(row.min + egui::vec2(10.0, 1.0), egui::vec2(9.0, 18.0));
        let name_rect =
            egui::Rect::from_min_size(row.min + egui::vec2(60.0, 1.0), egui::vec2(150.0, 18.0));
        let grip = row_area(ui, egui::Id::new("grip"), grip_rect);
        let name = row_area(ui, egui::Id::new("name"), name_rect);
        let gestures = RowGestures::of([body, grip, name]);
        probe.row = row;
        probe.grip = grip_rect;
        probe.name = name_rect;
        probe.clicked = gestures.clicked;
        probe.drag = gestures.drag_started;
    }

    /// Presses `at`, moves 40 points down and leaves the button down.
    fn drag(harness: &mut egui_kittest::Harness<'_, Probe>, at: egui::Pos2) {
        harness.hover_at(at);
        harness.step();
        harness.drag_at(at);
        harness.step();
        harness.hover_at(at + egui::vec2(0.0, 40.0));
        harness.step();
    }

    #[test]
    fn the_grip_and_the_name_start_a_drag_and_a_click_on_the_name_selects() {
        let mut harness = egui_kittest::Harness::new_ui_state(probe, Probe::default());
        harness.step();
        let (grip, name) = (harness.state().grip, harness.state().name);

        drag(&mut harness, grip.center());
        assert!(harness.state().drag, "the grip did not start a drag");
        assert!(!harness.state().clicked, "a drag is not a click");
        harness.drop_at(grip.center() + egui::vec2(0.0, 40.0));
        harness.step();

        drag(&mut harness, name.center());
        assert!(harness.state().drag, "the name did not start a drag");
        assert!(!harness.state().clicked, "a drag is not a click");
        harness.drop_at(name.center() + egui::vec2(0.0, 40.0));
        harness.step();

        // The body still works where neither handle is: the row keeps its own
        // drag, so a press on the empty end lifts it too.
        let body = harness.state().row.max - egui::vec2(10.0, 10.0);
        drag(&mut harness, body);
        assert!(harness.state().drag, "the body did not start a drag");
        harness.drop_at(body);
        harness.step();

        // A press and release on the same name is a click: it selects and moves
        // nothing. The release keeps the cursor, so the click is not turned into
        // a pointer-gone frame.
        let mut click = egui_kittest::Harness::new_ui_state(probe, Probe::default());
        click.step();
        let name = click.state().name;
        click.hover_at(name.center());
        click.step();
        click.drag_at(name.center());
        click.step();
        click.event(egui::Event::PointerButton {
            pos: name.center(),
            button: egui::PointerButton::Primary,
            pressed: false,
            modifiers: egui::Modifiers::NONE,
        });
        click.step();
        assert!(click.state().clicked, "a click on the name did not select");
        assert!(!click.state().drag, "a click without a move started a drag");
    }
}
