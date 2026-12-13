//! The panel map: the strips the ring topology keeps and the shapes it paints.

use super::*;
use egui_kittest::Harness;
use etcharion_model::{Board, Layer, LayerKind, LayerSide, Nm, ObjectKind};
use etcharion_ops::{InnerRails, PanelSpec};

/// The 10 × 10 board the live numbers are measured from.
fn source() -> Board {
    let side = Nm::from_mm(10.0);
    let mut border = Layer::new("Edge", LayerKind::Outline, LayerSide::None);
    border.add_object(
        ObjectKind::Trace,
        0,
        Nm::new(100_000),
        &[
            Point::new(Nm::ZERO, Nm::ZERO),
            Point::new(side, Nm::ZERO),
            Point::new(side, side),
            Point::new(Nm::ZERO, side),
            Point::new(Nm::ZERO, Nm::ZERO),
        ],
        &[],
    );
    let mut board = Board::new();
    board.push(border);
    board
}

/// A 2 × 2 array with a 5 mm gap, a 5 mm rail and a 5 mm inner rail.
fn spec(inner: InnerRails) -> PanelSpec {
    PanelSpec {
        columns: 2,
        rows: 2,
        gap_mm: 5.0,
        rail_mm: 5.0,
        inner_rails: inner,
        inner_rail_mm: 5.0,
        attachment: FrameAttachment::Tabs,
        tabs_per_edge: 0,
        fiducial_mm: 0.0,
        ..PanelSpec::default()
    }
}

fn metrics(spec: &PanelSpec) -> PanelMetrics {
    etcharion_ops::measure_panel(&source(), spec).expect("the live numbers")
}

/// A millimetre value as the map's nanometres.
fn nm(value: f64) -> f32 {
    Nm::from_mm(value).get() as f32
}

#[test]
fn a_cross_puts_a_strip_between_the_columns_and_one_between_the_rows() {
    let spec = spec(InnerRails::Cross);
    let grid = MapGrid::new(&spec, metrics(&spec));
    // 2 × 10 + gap 5 + inner 5 = 30 across, from rail 5 + channel 2.5.
    assert_eq!(grid.field_x, nm(7.5));
    assert_eq!(grid.panel_w, nm(45.0));
    let bands = grid.inner_bands();
    assert_eq!(bands.len(), 2, "one strip per direction, not per gap");
    assert_eq!(
        bands[0],
        egui::Rect::from_min_max(
            egui::pos2(nm(20.0), nm(7.5)),
            egui::pos2(nm(25.0), nm(37.5))
        ),
        "the strip between the columns is the material the rings leave"
    );
    assert_eq!(
        bands[1],
        egui::Rect::from_min_max(
            egui::pos2(nm(7.5), nm(20.0)),
            egui::pos2(nm(37.5), nm(25.0))
        ),
        "the strip between the rows"
    );
}

#[test]
fn one_direction_draws_one_strip_and_none_draws_nothing() {
    let columns = spec(InnerRails::Columns);
    assert_eq!(
        MapGrid::new(&columns, metrics(&columns))
            .inner_bands()
            .len(),
        1
    );
    let rows = spec(InnerRails::Rows);
    assert_eq!(MapGrid::new(&rows, metrics(&rows)).inner_bands().len(), 1);
    let none = spec(InnerRails::None);
    assert!(
        MapGrid::new(&none, metrics(&none)).inner_bands().is_empty(),
        "the old geometry has no inner strip"
    );
}

#[test]
fn a_tab_frame_without_the_ring_keeps_its_rail_gap() {
    // The map drew `rail_gap_mm` between the rail and the field before the
    // ring existed, and still must: the ring's channel is not the setting that
    // mode reads.
    let spec = spec(InnerRails::None);
    let grid = MapGrid::new(&spec, metrics(&spec));
    assert_eq!(grid.field_x, nm(7.0), "rail 5 + rail gap 2");
    assert_eq!(grid.cell_origin(1, 0), (nm(22.0), nm(7.0)));
}

/// The state of the map's smoke harness.
struct MapProbe {
    spec: PanelSpec,
    metrics: PanelMetrics,
}

/// Draws the map into a fixed rectangle, as the result step does.
fn draw_map(ui: &mut egui::Ui, state: &mut MapProbe) {
    crate::Theme::Dark.apply(ui.ctx());
    let (rect, _) = ui.allocate_exact_size(egui::vec2(140.0, 140.0), egui::Sense::hover());
    paint_panel_map(
        &ui.painter_at(rect),
        rect,
        Theme::Dark,
        &state.spec,
        state.metrics,
        &[],
    );
}

fn map_harness(spec: PanelSpec) -> Harness<'static, MapProbe> {
    Harness::builder()
        .with_size(egui::vec2(160.0, 160.0))
        .build_ui_state(
            draw_map,
            MapProbe {
                metrics: metrics(&spec),
                spec,
            },
        )
}

/// Rects painted with `colour`, nested shape groups included.
fn filled(shapes: &[egui::epaint::ClippedShape], colour: egui::Color32) -> usize {
    fn walk(shape: &egui::Shape, colour: egui::Color32, count: &mut usize) {
        match shape {
            egui::Shape::Rect(rect) if rect.fill == colour => *count += 1,
            egui::Shape::Vec(shapes) => {
                for shape in shapes {
                    walk(shape, colour, count);
                }
            }
            _ => {}
        }
    }
    let mut count = 0;
    for clipped in shapes {
        walk(&clipped.shape, colour, &mut count);
    }
    count
}

#[test]
fn the_map_paints_a_band_for_every_inner_rail_and_the_channel_edge() {
    let mut harness = map_harness(spec(InnerRails::Cross));
    harness.run();
    let rail = crate::theme::with_alpha(Theme::Dark.text_tertiary(), 90);
    assert_eq!(
        filled(&harness.output().shapes, rail),
        2,
        "the cross does not paint two strips"
    );
}

#[test]
fn a_map_without_inner_rails_paints_no_band() {
    let mut harness = map_harness(spec(InnerRails::None));
    harness.run();
    let rail = crate::theme::with_alpha(Theme::Dark.text_tertiary(), 90);
    assert_eq!(filled(&harness.output().shapes, rail), 0);
}
