//! The draw tools' shared state: which layer, what width, which aperture.
//!
//! A draw tool is armed on a layer, the strip shows the width it will use, the
//! clicks collect points and the right button makes one ops call. That path is
//! the same for a trace, a polygon, an arc and Draw to flash, so the decisions
//! that used to be copied into each tool — the layer to write, the width to
//! trust, the D-code that exists on that layer — live here and are tested
//! without a window.

use crate::polygon::PolygonMode;
use crate::round::RoundKind;
use crate::*;
use etcharion_model::{Board, Layer, LayerKind, Nm, Point};
use etcharion_ops::{EditError, History};

/// Narrowest line a draw tool will place, in millimetres.
pub(crate) const MIN_WIDTH_MM: f32 = 0.05;
/// Widest line a draw tool will place, in millimetres.
pub(crate) const MAX_WIDTH_MM: f32 = 5.0;

/// What a draw tool needs to know once it is armed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Armed {
    /// Layer index the gesture writes to.
    pub(crate) layer: usize,
    /// Stroke width in millimetres, always positive and finite.
    pub(crate) width_mm: f32,
    /// A D-code that exists on the armed layer, when the strip chose one.
    pub(crate) aperture: Option<u32>,
}

/// Clamps a remembered width to something a stroke can use.
///
/// The strip and `layout.json` are two places a width can come from, and a
/// missing or zero entry must not turn a round trace invisible.
pub(crate) fn width_mm(stored: Option<f32>, fallback: f32) -> f32 {
    let value = stored.unwrap_or(fallback);
    let value = if value.is_finite() { value } else { fallback };
    value.clamp(MIN_WIDTH_MM, MAX_WIDTH_MM)
}

/// Keeps a D-code only when it is nonzero and the layer owns it.
///
/// An aperture remembered on another layer is not a drawing aperture here: the
/// ops code would fall back to an unnumbered object, so the strip clears it
/// instead of pretending the code still applies.
pub(crate) fn aperture_on(layer: &Layer, code: Option<u32>) -> Option<u32> {
    code.filter(|code| *code != 0 && layer.apertures.contains_key(code))
}

/// The layer a draw tool writes: the picked or active one, else the first.
///
/// A trace needs copper, so it never lands on a silkscreen row; a polygon or a
/// circle may be drawn on whatever layer is in front.
pub(crate) fn layer_index(
    board: &Board,
    selection: Option<usize>,
    active: Option<usize>,
    copper_only: bool,
) -> Option<usize> {
    let allowed = |index: usize| {
        board
            .layers
            .get(index)
            .is_some_and(|layer| !copper_only || layer.kind() == LayerKind::Copper)
    };
    selection
        .filter(|index| allowed(*index))
        .or(active.filter(|index| allowed(*index)))
        .or_else(|| (0..board.layers.len()).find(|index| allowed(*index)))
}

/// Resolves the layer, width and aperture a draw tool arms with.
pub(crate) fn arm(
    board: &Board,
    selection: Option<usize>,
    active: Option<usize>,
    copper_only: bool,
    key: &str,
    layout: &Layout,
    fallback_width_mm: f32,
) -> Option<Armed> {
    let layer = layer_index(board, selection, active, copper_only)?;
    let width_mm = width_mm(layout.tool_widths.get(key).copied(), fallback_width_mm);
    let aperture = aperture_on(
        board.layers.get(layer)?,
        layout.tool_apertures.get(key).copied(),
    );
    Some(Armed {
        layer,
        width_mm,
        aperture,
    })
}

/// Places a trace as one ops commit.
///
/// # Errors
///
/// Returns [`EditError::NoLayer`] when the armed layer disappeared.
pub(crate) fn commit_trace(
    board: &mut Board,
    history: &mut History,
    layer: usize,
    points_mm: &[[f32; 2]],
    width_mm: f32,
    aperture: Option<u32>,
) -> Result<usize, EditError> {
    let points = points_mm
        .iter()
        .map(|point| point_nm(*point))
        .collect::<Vec<_>>();
    let width = Nm::from_mm(f64::from(width_mm));
    etcharion_ops::add_trace(board, history, layer, &points, width, aperture)
}

/// Places a polygon: a filled region or a stroked contour.
///
/// # Errors
///
/// Returns [`EditError::NoLayer`] when the armed layer disappeared.
pub(crate) fn commit_polygon(
    board: &mut Board,
    history: &mut History,
    layer: usize,
    mode: PolygonMode,
    ring_mm: &[[f32; 2]],
    width_mm: f32,
    aperture: Option<u32>,
) -> Result<usize, EditError> {
    let ring = ring_mm
        .iter()
        .map(|point| point_nm(*point))
        .collect::<Vec<_>>();
    match mode {
        PolygonMode::Basic => {
            etcharion_ops::add_regions(board, history, layer, &[(ring, Vec::new())], "add polygon")
        }
        PolygonMode::Contour => etcharion_ops::add_polygon(
            board,
            history,
            layer,
            &ring,
            Nm::from_mm(f64::from(width_mm)),
            aperture,
        ),
    }
}

/// Places a circle, an ellipse or an arc as one ops commit.
///
/// # Errors
///
/// Returns [`EditError::NoLayer`] when the armed layer disappeared and
/// [`EditError::InvalidShape`] when the picked points are degenerate.
pub(crate) fn commit_round(
    board: &mut Board,
    history: &mut History,
    kind: RoundKind,
    layer: usize,
    points_mm: &[[f32; 2]],
    width_mm: f32,
    aperture: Option<u32>,
) -> Result<usize, EditError> {
    if points_mm.len() < kind.needed() {
        return Err(EditError::InvalidShape);
    }
    let width = Nm::from_mm(f64::from(width_mm));
    let centre = point_nm(points_mm[0]);
    match kind {
        RoundKind::Circle => {
            let radius = distance_mm(points_mm[0], points_mm[1]);
            if radius <= 0.0 {
                return Err(EditError::InvalidShape);
            }
            etcharion_ops::add_circle(
                board,
                history,
                layer,
                centre,
                Nm::from_mm(radius),
                width,
                aperture,
            )
        }
        RoundKind::Ellipse => {
            let radius_x = f64::from((points_mm[1][0] - points_mm[0][0]).abs());
            let radius_y = f64::from((points_mm[2][1] - points_mm[0][1]).abs());
            if radius_x <= 0.0 || radius_y <= 0.0 {
                return Err(EditError::InvalidShape);
            }
            etcharion_ops::add_ellipse(
                board,
                history,
                layer,
                centre,
                Nm::from_mm(radius_x),
                Nm::from_mm(radius_y),
                width,
                aperture,
            )
        }
        RoundKind::Arc => etcharion_ops::add_arc(
            board,
            history,
            layer,
            point_nm(points_mm[0]),
            point_nm(points_mm[1]),
            point_nm(points_mm[2]),
            width,
            aperture,
        ),
    }
}

/// Turns the collected objects into flashes, grouped by layer.
///
/// # Errors
///
/// Returns the first [`EditError`] an ops call reports.
pub(crate) fn commit_flash(
    board: &mut Board,
    history: &mut History,
    targets: &[(usize, usize)],
) -> Result<usize, EditError> {
    let mut by_layer: std::collections::BTreeMap<usize, Vec<usize>> =
        std::collections::BTreeMap::new();
    for &(layer, object) in targets {
        by_layer.entry(layer).or_default().push(object);
    }
    let mut changed = 0;
    for (layer, objects) in by_layer {
        changed += etcharion_ops::draw_to_flash(board, history, layer, &objects)?;
    }
    Ok(changed)
}

impl Shell {
    /// Whether one of the click-by-click draw tools owns the canvas.
    pub(crate) fn draw_armed(&self) -> bool {
        self.trace_armed() || self.polygon_armed() || self.round_armed()
    }

    /// Confirms whichever draw tool is armed.
    ///
    /// The confirmation is read before any waiting command: a draw tool clears
    /// `pending` when it arms, and this order keeps that true if a command is
    /// armed in the same frame.
    pub(crate) fn confirm_draw(&mut self) {
        if self.trace_armed() {
            self.finish_trace();
        } else if self.round_armed() {
            self.finish_round();
        } else if self.polygon_armed() {
            self.finish_polygon();
        }
    }
}

/// A world point in millimetres as model nanometres.
fn point_nm(point: [f32; 2]) -> Point {
    Point::new(
        Nm::from_mm(f64::from(point[0])),
        Nm::from_mm(f64::from(point[1])),
    )
}

/// The distance between two world points, in millimetres.
fn distance_mm(a: [f32; 2], b: [f32; 2]) -> f64 {
    let dx = f64::from(b[0] - a[0]);
    let dy = f64::from(b[1] - a[1]);
    dx.hypot(dy)
}

#[cfg(test)]
mod tests {
    use super::*;
    use etcharion_model::{Aperture, ApertureShape, LayerSide, ObjectKind};

    fn board() -> Board {
        let mut layer = Layer::new("top", LayerKind::Copper, LayerSide::Top);
        layer.apertures.insert(
            10,
            Aperture {
                code: 10,
                shape: ApertureShape::Circle {
                    diameter: Nm::new(120_000),
                },
            },
        );
        layer.add_object(
            ObjectKind::Trace,
            10,
            Nm::new(120_000),
            &[
                Point::new(Nm::new(0), Nm::new(0)),
                Point::new(Nm::new(1_000_000), Nm::new(0)),
            ],
            &[],
        );
        let mut board = Board::new();
        board.push(layer);
        board
    }

    #[test]
    fn a_trace_uses_the_strips_width_and_makes_one_object() {
        let mut board = board();
        let mut history = History::new(10);
        let mut layout = Layout::default();
        layout.tool_widths.insert("trace".to_owned(), 0.35);
        layout.tool_apertures.insert("trace".to_owned(), 10);
        let armed = arm(&board, None, Some(0), true, "trace", &layout, 0.25).unwrap();
        assert_eq!(armed.layer, 0);
        assert!((armed.width_mm - 0.35).abs() < f32::EPSILON);
        assert_eq!(armed.aperture, Some(10));

        let mut trace = crate::draw_trace::TraceUi {
            layer: Some(armed.layer),
            width_mm: armed.width_mm,
            aperture: armed.aperture,
            ..crate::draw_trace::TraceUi::default()
        };
        trace.click([0.0, 0.0]);
        trace.click([2.0, 1.0]);
        let count = commit_trace(
            &mut board,
            &mut history,
            armed.layer,
            &trace.points,
            trace.width_mm,
            trace.aperture,
        )
        .unwrap();
        assert_eq!(count, 1);
        let object = *board.layers[0].objects.last().unwrap();
        assert_eq!(object.kind, ObjectKind::Trace);
        assert_eq!(object.width, Nm::new(350_000));
        assert_eq!(object.aperture, 10);
    }

    #[test]
    fn a_polygon_uses_the_strips_width_and_makes_one_object() {
        let mut board = board();
        let mut history = History::new(10);
        let mut layout = Layout::default();
        layout.tool_widths.insert("polygon".to_owned(), 0.15);
        let armed = arm(&board, Some(0), None, false, "polygon", &layout, 0.2).unwrap();
        assert!((armed.width_mm - 0.15).abs() < f32::EPSILON);

        let mut polygon = crate::polygon::PolygonUi {
            layer: Some(armed.layer),
            width_mm: armed.width_mm,
            aperture: armed.aperture,
            ..crate::polygon::PolygonUi::default()
        };
        for point in [[0.0, 0.0], [2.0, 0.0], [2.0, 1.5]] {
            assert!(!polygon.click(point, 0.1));
        }
        let count = commit_polygon(
            &mut board,
            &mut history,
            armed.layer,
            PolygonMode::Contour,
            &polygon.points,
            polygon.width_mm,
            polygon.aperture,
        )
        .unwrap();
        assert_eq!(count, 1);
        let object = *board.layers[0].objects.last().unwrap();
        assert_eq!(object.kind, ObjectKind::Polygon);
        assert_eq!(object.width, Nm::new(150_000));

        let before = board.layers[0].objects.len();
        let filled = commit_polygon(
            &mut board,
            &mut history,
            armed.layer,
            PolygonMode::Basic,
            &polygon.points,
            polygon.width_mm,
            polygon.aperture,
        )
        .unwrap();
        assert_eq!(filled, 1);
        assert_eq!(board.layers[0].objects.len(), before + 1);
        assert_eq!(
            board.layers[0].objects.last().unwrap().kind,
            ObjectKind::Region
        );
    }

    #[test]
    fn an_arc_uses_the_strips_width_and_keeps_its_hint() {
        let mut board = board();
        let mut history = History::new(10);
        let mut layout = Layout::default();
        layout.tool_widths.insert("arc".to_owned(), 0.12);
        layout.tool_apertures.insert("arc".to_owned(), 10);
        let armed = arm(&board, None, Some(0), false, "arc", &layout, 0.2).unwrap();
        assert!((armed.width_mm - 0.12).abs() < f32::EPSILON);

        let mut arc = crate::round::RoundUi {
            kind: RoundKind::Arc,
            layer: Some(armed.layer),
            width_mm: armed.width_mm,
            aperture: armed.aperture,
            ..crate::round::RoundUi::default()
        };
        for point in [[0.0, 0.0], [2.0, 0.0], [1.0, 1.0]] {
            arc.click(point);
        }
        let count = commit_round(
            &mut board,
            &mut history,
            RoundKind::Arc,
            armed.layer,
            &arc.points,
            arc.width_mm,
            arc.aperture,
        )
        .unwrap();
        assert_eq!(count, 1);
        let object = *board.layers[0].objects.last().unwrap();
        assert_eq!(object.kind, ObjectKind::Arc);
        assert_eq!(object.width, Nm::new(120_000));
        assert!(object.arc.is_some());
    }

    #[test]
    fn a_zero_width_and_a_missing_aperture_are_replaced_before_the_ops_call() {
        let mut board = board();
        let mut history = History::new(10);
        let mut layout = Layout::default();
        layout.tool_widths.insert("trace".to_owned(), 0.0);
        layout.tool_apertures.insert("trace".to_owned(), 99);
        let armed = arm(&board, None, None, true, "trace", &layout, 0.25).unwrap();
        assert!(armed.width_mm >= MIN_WIDTH_MM);
        assert_eq!(armed.aperture, None);

        let count = commit_trace(
            &mut board,
            &mut history,
            armed.layer,
            &[[0.0, 0.0], [1.0, 0.0]],
            armed.width_mm,
            armed.aperture,
        )
        .unwrap();
        assert_eq!(count, 1);
        let object = *board.layers[0].objects.last().unwrap();
        assert!(object.width > Nm::ZERO);
        assert_ne!(object.aperture, 0, "the trace allocated a real D-code");
    }

    #[test]
    fn draw_to_flash_turns_a_picked_region_into_a_flash() {
        let mut board = board();
        let mut history = History::new(10);
        let ring = [
            Point::new(Nm::new(0), Nm::new(0)),
            Point::new(Nm::new(2_000_000), Nm::new(0)),
            Point::new(Nm::new(2_000_000), Nm::new(1_000_000)),
        ];
        etcharion_ops::add_regions(
            &mut board,
            &mut history,
            0,
            &[(ring.to_vec(), Vec::new())],
            "test region",
        )
        .unwrap();
        let index = board.layers[0].objects.len() - 1;
        let count = commit_flash(&mut board, &mut history, &[(0, index)]).unwrap();
        assert_eq!(count, 1);
        let object = *board.layers[0].objects.last().unwrap();
        assert_eq!(object.kind, ObjectKind::Flash);
    }
}
