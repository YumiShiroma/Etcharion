//! Format cards, the layer groups and the tri-state checkbox they use.

use crate::*;

use crate::windows::export_paths::{default_file_name, file_extension};

/// One format as the cards show it.
pub(super) struct FormatInfo {
    /// Short name in the card.
    pub(super) title: &'static str,
    /// One-line description of the result.
    pub(super) desc: &'static str,
    /// The output name or extension.
    pub(super) out: &'static str,
    /// Whether the destination is a folder or a single file.
    pub(super) folder: bool,
}

/// The five writers, in card order.
pub(super) const FORMATS: [FormatInfo; 5] = [
    FormatInfo {
        title: "export-gerber",
        desc: "export-desc-gerber",
        out: "export-out-gerber",
        folder: true,
    },
    FormatInfo {
        title: "export-odb",
        desc: "export-desc-odb",
        out: "export-out-odb",
        folder: true,
    },
    FormatInfo {
        title: "export-ipc",
        desc: "export-desc-ipc",
        out: "export-out-ipc",
        folder: false,
    },
    FormatInfo {
        title: "export-ncdrill",
        desc: "export-desc-ncdrill",
        out: "export-out-ncdrill",
        folder: true,
    },
    FormatInfo {
        title: "export-dxf",
        desc: "export-desc-dxf",
        out: "export-out-dxf",
        folder: false,
    },
];

/// Layers grouped the way the panel groups them.
pub(super) const GROUPS: [LayerKind; 8] = [
    LayerKind::Copper,
    LayerKind::SolderMask,
    LayerKind::Silkscreen,
    LayerKind::Paste,
    LayerKind::Drill,
    LayerKind::Outline,
    LayerKind::Mechanical,
    LayerKind::Other,
];

/// The state of a group's selection.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Tri {
    /// Nothing in the group is on.
    None,
    /// Some layers are on.
    Partial,
    /// Every layer is on.
    All,
}

/// Reads the group's checkboxes into one tri-state.
pub(super) fn tri_state(selected: &[bool], indices: &[usize]) -> Tri {
    let on = indices
        .iter()
        .filter(|index| selected.get(**index).copied().unwrap_or(false))
        .count();
    if on == 0 {
        Tri::None
    } else if on == indices.len() {
        Tri::All
    } else {
        Tri::Partial
    }
}

/// Resizes a stale layer selection to the board on screen.
pub(super) fn fit_selection(selected: &mut Vec<bool>, layers: usize) {
    if selected.len() != layers {
        *selected = vec![true; layers];
    }
}

/// True when the format writes one file per layer.
pub(super) fn per_layer(format: usize) -> bool {
    matches!(format, 0 | 4)
}

/// Whether the run button may fire.
///
/// A per-layer format needs a layer, but the stencil frame is tooling that
/// needs no paste beside it: an operator sending only the frame ticks nothing
/// and still gets a file, so the frame counts as the selection.
pub(super) fn run_enabled(
    path: &str,
    format: usize,
    selected: usize,
    frame: bool,
    files: usize,
) -> bool {
    !path.trim().is_empty() && files > 0 && (!per_layer(format) || selected > 0 || frame)
}

/// True when the destination is a folder rather than a single file.
pub(super) fn folder_destination(format: usize) -> bool {
    FORMATS.get(format).is_some_and(|info| info.folder)
}

/// True when a layer name survives the search field.
pub(super) fn matches_query(name: &str, query: &str) -> bool {
    query.is_empty() || name.to_lowercase().contains(query)
}

/// The destination after a format switch, keeping what the user typed.
///
/// Formats disagree about whether the destination is a folder or a file, so the
/// move keeps the directory and changes only the part the new format owns.
/// `None` means there was nothing typed and the caller should use its default.
pub(super) fn switched_path(current: &str, previous: usize, chosen: usize) -> Option<String> {
    let typed = current.trim();
    if typed.is_empty() {
        return None;
    }
    let path = std::path::PathBuf::from(typed);
    let kept = if folder_destination(chosen) {
        if path.is_dir() {
            path
        } else {
            path.parent()
                .map_or(path.clone(), std::path::Path::to_path_buf)
        }
    } else if folder_destination(previous) || path.extension().is_none() {
        path.join(default_file_name(chosen))
    } else {
        path.with_extension(file_extension(chosen))
    };
    Some(kept.display().to_string())
}

/// What the dialog selects when it opens for a document.
///
/// A stencil order is the paste layers; everything else starts with the whole
/// board, and a stencil without paste has nothing to narrow to.
pub(super) fn export_selection(board: &Board, scope: &str) -> Vec<bool> {
    if scope != "stencil" {
        return vec![true; board.layers.len()];
    }
    let paste = board
        .layers
        .iter()
        .map(|layer| layer.kind() == etcharion_model::LayerKind::Paste)
        .collect::<Vec<_>>();
    if paste.iter().any(|on| *on) {
        return paste;
    }
    // No paste yet: start on the rest of the stencil set, never on a drill or
    // mask layer the stencil scope does not offer.
    board
        .layers
        .iter()
        .map(|layer| crate::layer_row::in_stencil_scope(layer.ty))
        .collect()
}

/// Files the writer creates for a format and a selection.
///
/// The stencil frame is tooling, not a board layer, so the count and the
/// progress must add it explicitly; the fiducial layer is board data but is
/// written beside the selected paste even when it is not ticked, so it is added
/// the same way. `scope` keeps a board Gerber from counting either.
pub(super) fn file_count(
    format: usize,
    scope: &str,
    selected: usize,
    drill_layers: usize,
    frame: bool,
    fiducials: bool,
) -> usize {
    match format {
        0 => {
            selected
                + usize::from(scope == "stencil" && frame)
                + usize::from(scope == "stencil" && fiducials)
        }
        1 | 2 | 4 => 1,
        3 => drill_layers,
        _ => 0,
    }
}

/// What the completion note says was written for a format.
///
/// The writer's return value counts different things: Gerber and NC Drill
/// return layer files, DXF returns the layers it drew in its one file, and
/// ODB++ returns the board's layer count in its one folder. The note reads the
/// format, not that number, so it cannot promise files the dialog did not ask
/// for.
pub(super) fn wrote_note(localizer: &Localizer, format: usize, count: usize) -> String {
    match format {
        1 => localizer.tr("export-wrote-folder"),
        2 | 4 => localizer.tr("export-wrote-file"),
        _ if count == 1 => localizer.tr("export-wrote-layer"),
        _ => localizer.tr_args("export-wrote-layers", &[("count", count.to_string())]),
    }
}

/// Steps the progress card expects: one per file the writer advances.
///
/// NC Drill writes only the drill layers even though the dialog hands it every
/// index, so its step count is the drill count rather than the selection. DXF
/// writes one file but advances once per layer, so it follows the selection.
pub(super) fn progress_units(
    format: usize,
    selected: usize,
    drill_layers: usize,
    frame: bool,
    fiducials: bool,
) -> usize {
    match format {
        0 => selected + usize::from(frame) + usize::from(fiducials),
        1 | 2 => 1,
        3 => drill_layers,
        4 => selected.max(1),
        _ => 1,
    }
}

/// Paints one format card and returns its click.
/// Only Gerber describes a stencil; the whole-board packages do not.
pub(super) fn format_enabled(scope: &str, index: usize) -> bool {
    scope != "stencil" || index == 0
}

pub(super) fn format_card(
    ui: &mut egui::Ui,
    theme: Theme,
    localizer: &etcharion_i18n::Localizer,
    info: &FormatInfo,
    width: f32,
    selected: bool,
    enabled: bool,
) -> egui::Response {
    let sense = if enabled {
        egui::Sense::click()
    } else {
        egui::Sense::hover()
    };
    let (rect, response) = ui.allocate_exact_size(egui::vec2(width, 76.0), sense);
    let title = localizer.tr(info.title);
    // The card is painted, not a `Button`, so its role and name are set by
    // hand: a screen reader and the Tab order use them, and the click sense
    // above already makes it focusable.
    response.widget_info(|| {
        egui::WidgetInfo::labeled(egui::WidgetType::RadioButton, enabled, title.as_str())
    });
    paint_card(
        ui,
        rect,
        theme,
        selected && enabled,
        response.hovered() && enabled,
    );
    let painter = ui.painter_at(rect);
    let pad = 9.0;
    painter.text(
        egui::pos2(rect.left() + pad, rect.top() + pad),
        egui::Align2::LEFT_TOP,
        &title,
        egui::FontId::proportional(11.5),
        if enabled {
            theme.text()
        } else {
            theme.text_tertiary()
        },
    );
    let inner = rect.shrink2(egui::vec2(pad, pad));
    painter.with_clip_rect(inner).text(
        egui::pos2(rect.left() + pad, rect.top() + pad + 16.0),
        egui::Align2::LEFT_TOP,
        localizer.tr(info.desc),
        egui::FontId::proportional(9.5),
        theme.text_tertiary(),
    );
    let (foreground, background) = if info.folder {
        (theme.accent(), theme.accent_soft())
    } else {
        (
            egui::Color32::from_rgb(0x7f, 0xb2, 0xff),
            egui::Color32::from_rgba_unmultiplied(0x7f, 0xb2, 0xff, 30),
        )
    };
    let badge = localizer.tr(if info.folder {
        "export-badge-folder"
    } else {
        "export-badge-file"
    });
    let badge = paint_badge(
        &painter,
        egui::pos2(rect.left() + pad, rect.bottom() - pad - 12.0),
        &badge,
        foreground,
        background,
    );
    painter.text(
        egui::pos2(badge.right() + 6.0, badge.center().y),
        egui::Align2::LEFT_CENTER,
        localizer.tr(info.out),
        egui::FontId::monospace(9.0),
        theme.text_tertiary(),
    );
    response
}

/// The sixth card: the writer that does not exist yet, without a dead button.
pub(super) fn later_card(
    ui: &mut egui::Ui,
    theme: Theme,
    localizer: &etcharion_i18n::Localizer,
    width: f32,
) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(width, 76.0), egui::Sense::hover());
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, egui::CornerRadius::same(6), theme.field());
    painter.rect_stroke(
        rect,
        egui::CornerRadius::same(6),
        egui::Stroke::new(1.0, theme.panel_stroke()),
        egui::StrokeKind::Inside,
    );
    let pad = 9.0;
    let title = localizer.tr("export-ncmill");
    painter.text(
        egui::pos2(rect.left() + pad, rect.top() + pad),
        egui::Align2::LEFT_TOP,
        title,
        egui::FontId::proportional(11.0),
        theme.text_tertiary(),
    );
    let inner = rect.shrink2(egui::vec2(pad, pad));
    painter.with_clip_rect(inner).text(
        egui::pos2(rect.left() + pad, rect.top() + pad + 16.0),
        egui::Align2::LEFT_TOP,
        localizer.tr("action-not-yet"),
        egui::FontId::proportional(9.5),
        theme.text_tertiary(),
    );
    let yes = theme.text_tertiary();
    let no = theme.row_alt();
    paint_badge(
        &painter,
        egui::pos2(rect.left() + pad, rect.bottom() - pad - 12.0),
        &localizer.tr("export-soon"),
        yes,
        no,
    );
}

/// Card background: accent when chosen, hover when pointed at.
fn paint_card(ui: &egui::Ui, rect: egui::Rect, theme: Theme, selected: bool, hovered: bool) {
    let fill = if selected {
        theme.accent_soft()
    } else if hovered {
        theme.hover()
    } else {
        theme.field()
    };
    let stroke = if selected {
        theme.accent_line()
    } else {
        theme.panel_stroke()
    };
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, egui::CornerRadius::same(6), fill);
    painter.rect_stroke(
        rect,
        egui::CornerRadius::same(6),
        egui::Stroke::new(1.0, stroke),
        egui::StrokeKind::Inside,
    );
}

/// A small label with a background, for "folder", "file" and "soon".
fn paint_badge(
    painter: &egui::Painter,
    pos: egui::Pos2,
    text: &str,
    foreground: egui::Color32,
    background: egui::Color32,
) -> egui::Rect {
    let galley =
        painter.layout_no_wrap(text.to_owned(), egui::FontId::proportional(8.5), foreground);
    let rect = egui::Rect::from_min_size(
        pos,
        egui::vec2(galley.size().x + 10.0, galley.size().y + 2.0),
    );
    painter.rect_filled(rect, egui::CornerRadius::same(3), background);
    painter.galley(rect.left_top() + egui::vec2(5.0, 1.0), galley, foreground);
    rect
}

/// A group checkbox that shows all, some or none.
pub(super) fn tri_box(ui: &mut egui::Ui, theme: Theme, state: Tri) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(egui::vec2(14.0, 14.0), egui::Sense::click());
    let painter = ui.painter_at(rect);
    let radius = egui::CornerRadius::same(3);
    painter.rect_filled(rect, radius, theme.field());
    match state {
        Tri::All => {
            painter.rect_filled(rect, radius, theme.accent());
            painter.add(egui::Shape::line(
                vec![
                    egui::pos2(rect.left() + 3.5, rect.center().y),
                    egui::pos2(rect.left() + 6.0, rect.bottom() - 3.5),
                    egui::pos2(rect.right() - 3.0, rect.top() + 3.5),
                ],
                egui::Stroke::new(1.4, theme.background()),
            ));
        }
        Tri::Partial => {
            painter.rect_stroke(
                rect,
                radius,
                egui::Stroke::new(1.0, theme.accent_line()),
                egui::StrokeKind::Inside,
            );
            painter.line_segment(
                [
                    egui::pos2(rect.left() + 3.5, rect.center().y),
                    egui::pos2(rect.right() - 3.5, rect.center().y),
                ],
                egui::Stroke::new(1.5, theme.accent()),
            );
        }
        Tri::None => {
            painter.rect_stroke(
                rect,
                radius,
                egui::Stroke::new(1.0, theme.panel_stroke()),
                egui::StrokeKind::Inside,
            );
        }
    }
    response
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui_kittest::Harness;
    use egui_kittest::kittest::{NodeT, Queryable};

    /// The audit found the cards were bare painted rectangles: no role, no name,
    /// so a keyboard or screen-reader user could not choose a format. This test
    /// asks the accessibility tree for the control the dialog offers.
    #[test]
    fn a_format_card_is_a_named_radio_button() {
        let localizer = crate::test_support::english();
        let mut harness = Harness::builder()
            .with_size(egui::vec2(640.0, 120.0))
            .build_ui(|ui| {
                ui.horizontal(|ui| {
                    for info in &FORMATS {
                        format_card(ui, Theme::Dark, &localizer, info, 190.0, false, true);
                    }
                });
            });
        harness.run();
        let card = harness.get_by_role_and_label(egui::accesskit::Role::RadioButton, "Gerber X2");
        assert!(
            !card.accesskit_node().is_disabled(),
            "the Gerber card is an enabled control"
        );
        assert!(
            harness
                .get_all_by_role(egui::accesskit::Role::RadioButton)
                .count()
                == FORMATS.len(),
            "every format is a radio button, not a painted rectangle"
        );
    }
}
