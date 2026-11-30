//! The library list's rows, its shape chips and the selected item's card.
//!
//! A row and the card both draw the aperture's own contour through the same
//! `outline`/`paint_shape` path the selection overlay uses, so a donut has a
//! hole and a home plate has its point instead of a hand-drawn glyph. The
//! counts and the first use come from one board read per frame, keyed by the
//! layer and D-code an item id already carries.

use super::shape_summary;
use crate::windows::aperture_preview::paint_shape;
use crate::*;
use etcharion_model::{ApertureShape, LibraryItem, Nm, ObjectKind, Point};
use std::collections::HashMap;

/// The shape families the chips filter by.
///
/// Every aperture belongs to exactly one family, so the four counts add up to
/// `All`. A macro or an unreadable definition is listed under polygons: it is
/// still a contour, and leaving it in no chip would hide it from every filter.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub(crate) enum ShapeFamily {
    /// Every row.
    #[default]
    All,
    /// Circles, donuts and thermals.
    Circles,
    /// Rectangles, rounded rectangles, D-packs and home plates.
    Rects,
    /// Stadiums.
    Obround,
    /// Polygons, outlines, macros and definitions this build cannot read.
    Polygons,
}

impl ShapeFamily {
    /// The chips, in the order they are drawn.
    pub(crate) const CHIPS: [Self; 5] = [
        Self::All,
        Self::Circles,
        Self::Rects,
        Self::Obround,
        Self::Polygons,
    ];

    /// The family a shape is listed under.
    pub(crate) fn of(shape: Option<&ApertureShape>) -> Self {
        match shape {
            Some(ApertureShape::Circle { .. })
            | Some(ApertureShape::Donut { .. })
            | Some(ApertureShape::Thermal { .. }) => Self::Circles,
            Some(ApertureShape::Rectangle { .. })
            | Some(ApertureShape::RoundedRectangle { .. })
            | Some(ApertureShape::DPack { .. })
            | Some(ApertureShape::HomePlate { .. }) => Self::Rects,
            Some(ApertureShape::Obround { .. }) => Self::Obround,
            Some(
                ApertureShape::Polygon { .. }
                | ApertureShape::Outline { .. }
                | ApertureShape::Macro { .. }
                | ApertureShape::Unsupported,
            )
            | None => Self::Polygons,
        }
    }

    /// The locale key of the chip's label.
    pub(crate) fn label_key(self) -> &'static str {
        match self {
            Self::All => "aperture-family-all",
            Self::Circles => "aperture-family-circles",
            Self::Rects => "aperture-family-rects",
            Self::Obround => "aperture-family-obround",
            Self::Polygons => "aperture-family-polygons",
        }
    }

    /// Position in [`Self::CHIPS`], which is how counts are indexed.
    fn slot(self) -> usize {
        match self {
            Self::All => 0,
            Self::Circles => 1,
            Self::Rects => 2,
            Self::Obround => 3,
            Self::Polygons => 4,
        }
    }
}

/// The layer and D-code an item id names, when it names one.
///
/// Collected items use `aperture/{layer}/{code}`; a custom item has no board
/// code and therefore no count or first use.
pub(crate) fn aperture_target(id: &str) -> Option<(&str, u32)> {
    let rest = id.strip_prefix("aperture/")?;
    let (layer, code) = rest.rsplit_once('/')?;
    if layer == "custom" {
        return None;
    }
    code.parse().ok().map(|code| (layer, code))
}

/// The first object on the board that uses an aperture.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct FirstUse {
    /// What kind of object it is.
    pub(crate) kind: ObjectKind,
    /// Stroke width, zero for a flash.
    pub(crate) width: Nm,
}

/// How many objects use one layer's D-code, and where the first one is.
#[derive(Clone, Debug, Default)]
pub(crate) struct UsageEntry {
    /// Objects with the code on the layer.
    pub(crate) count: usize,
    /// The first of them in file order.
    pub(crate) first: Option<FirstUse>,
}

/// The board's aperture usage, read once and looked up per library row.
#[derive(Default)]
pub(crate) struct LibraryUsage {
    layers: HashMap<String, HashMap<u32, UsageEntry>>,
}

impl LibraryUsage {
    /// Walks every layer's objects once.
    pub(crate) fn read(board: &etcharion_model::Board) -> Self {
        let mut usage = Self::default();
        for layer in &board.layers {
            let mut by_code: HashMap<u32, UsageEntry> = HashMap::new();
            for object in &layer.objects {
                if object.aperture == 0 {
                    continue;
                }
                let entry = by_code.entry(object.aperture).or_default();
                entry.count += 1;
                if entry.first.is_none() {
                    entry.first = Some(FirstUse {
                        kind: object.kind,
                        width: object.width,
                    });
                }
            }
            if !by_code.is_empty() {
                usage.layers.insert(layer.name.clone(), by_code);
            }
        }
        usage
    }

    /// The usage of the code an item id names.
    pub(crate) fn entry(&self, id: &str) -> Option<&UsageEntry> {
        let (layer, code) = aperture_target(id)?;
        self.layers.get(layer)?.get(&code)
    }
}

/// One aperture as the list and the card show it.
#[derive(Clone, Debug)]
pub(crate) struct LibraryRow {
    /// Item id, used for selection.
    pub(crate) id: String,
    /// The library's own name.
    pub(crate) name: String,
    /// Layer the item belongs to, when its id names one.
    pub(crate) layer: Option<String>,
    /// `D-code` for the card and the row's first line.
    pub(crate) dcode: Option<String>,
    /// The decoded shape.
    pub(crate) shape: Option<ApertureShape>,
    /// Which chip lists it.
    pub(crate) family: ShapeFamily,
    /// Objects on the layer that use the code.
    pub(crate) count: usize,
    /// The first object that uses the code.
    pub(crate) first: Option<FirstUse>,
}

impl LibraryRow {
    /// Reads one item and attaches its board usage.
    pub(crate) fn new(
        item: &LibraryItem,
        shape: Option<ApertureShape>,
        usage: &LibraryUsage,
    ) -> Self {
        let target = aperture_target(&item.id);
        let (layer, code) = match target {
            Some((layer, code)) => (Some(layer.to_owned()), Some(code)),
            None => (None, None),
        };
        let entry = usage.entry(&item.id);
        Self {
            id: item.id.clone(),
            name: item.name.clone(),
            layer,
            dcode: code.map(|code| format!("D{code}")),
            family: ShapeFamily::of(shape.as_ref()),
            shape,
            count: entry.map_or(0, |entry| entry.count),
            first: entry.and_then(|entry| entry.first.clone()),
        }
    }

    /// `D-code · name`, or the name alone when the item has no code.
    pub(crate) fn title(&self) -> String {
        match &self.dcode {
            Some(code) => format!("{code} · {}", self.name),
            None => self.name.clone(),
        }
    }

    /// Whether the search field's needle names this row.
    pub(crate) fn matches(&self, needle: &str) -> bool {
        needle.is_empty()
            || self.name.to_lowercase().contains(needle)
            || self.id.to_lowercase().contains(needle)
    }
}

/// The rings a preview draws: the aperture's real contour, never a glyph.
pub(crate) fn preview_rings(shape: &ApertureShape) -> Option<Vec<Vec<Point>>> {
    shape.outline()
}

/// Indices of the rows the search and the active chip both keep.
pub(crate) fn visible_rows(rows: &[LibraryRow], family: ShapeFamily, needle: &str) -> Vec<usize> {
    let needle = needle.to_lowercase();
    rows.iter()
        .enumerate()
        .filter(|(_, row)| {
            row.matches(&needle) && (family == ShapeFamily::All || row.family == family)
        })
        .map(|(index, _)| index)
        .collect()
}

/// Chip counts under the current search, indexed like [`ShapeFamily::CHIPS`].
pub(crate) fn family_counts(rows: &[LibraryRow], needle: &str) -> [usize; 5] {
    let needle = needle.to_lowercase();
    let mut counts = [0; 5];
    for row in rows.iter().filter(|row| row.matches(&needle)) {
        counts[0] += 1;
        counts[row.family.slot()] += 1;
    }
    counts
}

/// The card's key/value lines, or `None` when nothing is selected.
pub(crate) fn detail_content(
    localizer: &Localizer,
    row: Option<&LibraryRow>,
) -> Option<Vec<(String, String)>> {
    let row = row?;
    let shape = row.shape.as_ref().map_or_else(
        || localizer.tr("aperture-unreadable"),
        |shape| shape_summary(localizer, shape),
    );
    let mut lines = vec![
        (
            localizer.tr("panel-dcode"),
            row.dcode.clone().unwrap_or_else(|| "—".to_owned()),
        ),
        (localizer.tr("aperture-shape"), shape),
        (
            localizer.tr("aperture-library-layers"),
            layers_line(localizer, row),
        ),
    ];
    if let Some(first) = &row.first {
        lines.push((
            localizer.tr("aperture-library-first-used"),
            first_line(localizer, row, first),
        ));
    }
    Some(lines)
}

/// The empty state's one line.
pub(crate) fn empty_label(localizer: &Localizer) -> String {
    localizer.tr("aperture-library-no-selection")
}

/// `layer · N objects`, or just the count for an item with no board code.
fn layers_line(localizer: &Localizer, row: &LibraryRow) -> String {
    let objects = format!("{} {}", row.count, localizer.tr("aperture-objects"));
    match &row.layer {
        Some(layer) => format!("{layer} · {objects}"),
        None => objects,
    }
}

/// `layer · kind · width` for the first object that uses the code.
fn first_line(localizer: &Localizer, row: &LibraryRow, first: &FirstUse) -> String {
    let kind = crate::object_info::object_kind_name(localizer, first.kind);
    let layer = row.layer.as_deref().unwrap_or("—");
    let width = first.width.to_mm();
    if width > 0.0 {
        format!("{layer} · {kind} · {width:.3} mm")
    } else {
        format!("{layer} · {kind}")
    }
}

/// One chip: the active family carries the accent, the rest stay quiet.
pub(crate) fn chip(ui: &mut egui::Ui, label: &str, active: bool, theme: Theme) -> egui::Response {
    let button = egui::Button::new(egui::RichText::new(label).size(10.0).color(if active {
        theme.accent()
    } else {
        theme.text_secondary()
    }))
    .fill(if active {
        theme.accent_soft()
    } else {
        egui::Color32::TRANSPARENT
    })
    .stroke(egui::Stroke::new(
        1.0,
        if active {
            theme.accent_line()
        } else {
            theme.panel_stroke()
        },
    ))
    .corner_radius(255);
    ui.add(button)
}

/// Draws the aperture square: a field, an optional grid, then the contour.
pub(crate) fn paint_preview(
    painter: &egui::Painter,
    rect: egui::Rect,
    shape: Option<&ApertureShape>,
    colour: egui::Color32,
    theme: Theme,
    grid: bool,
) {
    painter.rect_filled(rect, egui::CornerRadius::same(5), theme.field());
    painter.rect_stroke(
        rect,
        egui::CornerRadius::same(5),
        egui::Stroke::new(1.0, theme.panel_stroke()),
        egui::StrokeKind::Inside,
    );
    if grid {
        let stroke = egui::Stroke::new(1.0, theme.panel_stroke().linear_multiply(0.6));
        let mut x = rect.left() + 6.0;
        while x < rect.right() {
            painter.line_segment(
                [egui::pos2(x, rect.top()), egui::pos2(x, rect.bottom())],
                stroke,
            );
            x += 14.0;
        }
        let mut y = rect.top() + 6.0;
        while y < rect.bottom() {
            painter.line_segment(
                [egui::pos2(rect.left(), y), egui::pos2(rect.right(), y)],
                stroke,
            );
            y += 14.0;
        }
    }
    let Some(shape) = shape else {
        return;
    };
    let Some(rings) = preview_rings(shape) else {
        return;
    };
    let inset = if grid { 6.0 } else { 3.0 };
    paint_shape(painter, rect.shrink(inset), &rings, colour);
}

/// One list row: the 34-point preview, `D-code · name`, the size and the count.
pub(crate) fn paint_row(
    ui: &egui::Ui,
    rect: egui::Rect,
    row: &LibraryRow,
    selected: bool,
    theme: Theme,
    localizer: &Localizer,
) {
    let painter = ui.painter().with_clip_rect(rect);
    if selected {
        painter.rect_filled(rect, egui::CornerRadius::same(4), theme.row_alt());
        painter.rect_filled(
            egui::Rect::from_min_size(rect.min, egui::vec2(2.0, rect.height())),
            egui::CornerRadius::same(1),
            theme.accent(),
        );
    }
    let preview = egui::Rect::from_min_size(
        egui::pos2(rect.left() + 7.0, rect.center().y - 17.0),
        egui::vec2(34.0, 34.0),
    );
    paint_preview(
        &painter,
        preview,
        row.shape.as_ref(),
        if selected {
            theme.accent()
        } else {
            theme.text_secondary()
        },
        theme,
        false,
    );
    let text_left = preview.right() + 8.0;
    let count = row.count.to_string();
    let count_width = 52.0;
    let text_clip = egui::Rect::from_min_max(
        egui::pos2(text_left, rect.top()),
        egui::pos2(rect.right() - count_width - 6.0, rect.bottom()),
    );
    let text = painter.with_clip_rect(text_clip);
    text.text(
        egui::pos2(text_left, rect.top() + 15.0),
        egui::Align2::LEFT_CENTER,
        row.title(),
        egui::FontId::proportional(11.5),
        if selected {
            theme.text()
        } else {
            theme.text_secondary()
        },
    );
    text.text(
        egui::pos2(text_left, rect.top() + 30.0),
        egui::Align2::LEFT_CENTER,
        row.shape.as_ref().map_or_else(
            || localizer.tr("aperture-unreadable"),
            |shape| shape_summary(localizer, shape),
        ),
        egui::FontId::monospace(9.5),
        theme.text_tertiary(),
    );
    painter.text(
        egui::pos2(rect.right() - 8.0, rect.center().y),
        egui::Align2::RIGHT_CENTER,
        count,
        egui::FontId::monospace(9.5),
        theme.text_secondary(),
    );
    painter.line_segment(
        [
            egui::pos2(rect.left(), rect.bottom()),
            egui::pos2(rect.right(), rect.bottom()),
        ],
        egui::Stroke::new(1.0, theme.panel_stroke().linear_multiply(0.5)),
    );
}

/// The right-hand card: a large preview on a grid, then the item's facts.
pub(crate) fn paint_card(
    ui: &mut egui::Ui,
    height: f32,
    row: Option<&LibraryRow>,
    theme: Theme,
    localizer: &Localizer,
) {
    let width = ui.available_width().max(120.0);
    let (rect, _) = ui.allocate_exact_size(egui::vec2(width, height), egui::Sense::hover());
    let painter = ui.painter().with_clip_rect(rect);
    painter.rect_filled(rect, egui::CornerRadius::same(8), theme.panel());
    painter.rect_stroke(
        rect,
        egui::CornerRadius::same(8),
        egui::Stroke::new(1.0, theme.panel_stroke()),
        egui::StrokeKind::Inside,
    );
    let Some(lines) = detail_content(localizer, row) else {
        painter.text(
            rect.center(),
            egui::Align2::CENTER_CENTER,
            empty_label(localizer),
            egui::FontId::proportional(11.0),
            theme.text_tertiary(),
        );
        return;
    };
    let preview = egui::Rect::from_min_size(
        egui::pos2(rect.left() + 12.0, rect.top() + 12.0),
        egui::vec2(rect.width() - 24.0, 158.0),
    );
    paint_preview(
        &painter,
        preview,
        row.and_then(|row| row.shape.as_ref()),
        theme.accent(),
        theme,
        true,
    );
    let mut y = preview.bottom() + 12.0;
    for (key, value) in lines {
        painter.text(
            egui::pos2(rect.left() + 16.0, y),
            egui::Align2::LEFT_CENTER,
            key,
            egui::FontId::proportional(11.0),
            theme.text_secondary(),
        );
        painter.text(
            egui::pos2(rect.left() + 112.0, y),
            egui::Align2::LEFT_CENTER,
            value,
            egui::FontId::monospace(10.5),
            theme.text(),
        );
        y += 20.0;
    }
}
