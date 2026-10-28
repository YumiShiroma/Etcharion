//! Panelization.
//!
//! A panel is an ordinary board: instances are translated copies of the source
//! layers, and fabrication features — rails, fiducials, V-score seams — are
//! added as normal geometry. Nothing downstream needs a panel-aware code path,
//! which is the same decision the reference implementation made.

use etcharion_model::{
    Aperture, ApertureShape, Board, Layer, LayerKind, LayerSide, Nm, ObjectKind, Point,
};
use serde::{Deserialize, Serialize};
use thiserror::Error;

/// How to array a board.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PanelSpec {
    /// Columns of instances.
    pub columns: u32,
    /// Rows of instances.
    pub rows: u32,
    /// Gap between instances, millimetres.
    pub gap_mm: f64,
    /// Rail width around the array, millimetres; zero disables rails.
    pub rail_mm: f64,
    /// Fiducial diameter, millimetres; zero disables fiducials.
    pub fiducial_mm: f64,
    /// Draw V-score seams on the gaps.
    pub v_score: bool,
}

impl Default for PanelSpec {
    fn default() -> Self {
        Self {
            columns: 2,
            rows: 2,
            gap_mm: 3.0,
            rail_mm: 5.0,
            fiducial_mm: 1.0,
            v_score: true,
        }
    }
}

/// What a panel produced.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PanelSummary {
    /// Instances placed.
    pub instances: usize,
    /// Fiducials added.
    pub fiducials: usize,
    /// V-score seams.
    pub seams: usize,
    /// Panel size, in nanometres.
    pub width_nm: i64,
    /// Panel height, in nanometres.
    pub height_nm: i64,
}

/// A failure while building a panel.
#[derive(Debug, Error, PartialEq, Eq)]
pub enum PanelError {
    /// The source board has no geometry to array.
    #[error("the source board is empty")]
    EmptySource,
    /// A count or size would produce a degenerate panel.
    #[error("panel dimensions must be positive")]
    InvalidSpec,
}

/// Builds a panel from a source board.
///
/// # Errors
///
/// Returns [`PanelError`] when the source is empty or the specification is
/// degenerate.
pub fn panelize(source: &Board, spec: &PanelSpec) -> Result<(Board, PanelSummary), PanelError> {
    if spec.columns == 0 || spec.rows == 0 || spec.gap_mm < 0.0 || spec.rail_mm < 0.0 {
        return Err(PanelError::InvalidSpec);
    }
    let source_bounds = source.bounds().ok_or(PanelError::EmptySource)?;

    let gap = mm(spec.gap_mm);
    let rail = mm(spec.rail_mm);
    let board_width = source_bounds.width();
    let board_height = source_bounds.height();

    let columns = i64::from(spec.columns);
    let rows = i64::from(spec.rows);

    let array_width = Nm::new(board_width.get() * columns + gap.get() * (columns - 1));
    let array_height = Nm::new(board_height.get() * rows + gap.get() * (rows - 1));
    let panel_width = Nm::new(array_width.get() + rail.get() * 2);
    let panel_height = Nm::new(array_height.get() + rail.get() * 2);

    let origin = Point::new(
        Nm::new(rail.get() - source_bounds.min().x.get()),
        Nm::new(rail.get() - source_bounds.min().y.get()),
    );

    let mut panel = Board::new();

    for column in 0..columns {
        for row in 0..rows {
            let dx = origin.x + Nm::new(column * (board_width.get() + gap.get()));
            let dy = origin.y + Nm::new(row * (board_height.get() + gap.get()));
            for layer in &source.layers {
                let mut copy = layer.clone();
                copy.name = format!("{}.c{column}r{row}", layer.name);
                translate_layer(&mut copy, dx, dy);
                panel.push(copy);
            }
        }
    }

    // The panel needs its own edge: the instance outlines describe where each
    // board is, not where the panel ends, and a rule that measures copper to the
    // edge has to see the outer rectangle.
    let mut outline = Layer::new("Panel_Outline", LayerKind::Outline, LayerSide::None);
    outline.add_object(
        ObjectKind::Trace,
        0,
        Nm::new(100_000),
        &[
            Point::new(Nm::ZERO, Nm::ZERO),
            Point::new(panel_width, Nm::ZERO),
            Point::new(panel_width, panel_height),
            Point::new(Nm::ZERO, panel_height),
            Point::new(Nm::ZERO, Nm::ZERO),
        ],
        &[],
    );
    panel.push(outline);

    let mut fiducials = 0;
    if spec.fiducial_mm > 0.0 {
        let diameter = mm(spec.fiducial_mm);
        let mut layer = Layer::new("Fiducials", LayerKind::Copper, LayerSide::Top);
        layer.apertures.insert(
            10,
            Aperture {
                code: 10,
                shape: ApertureShape::Circle { diameter },
            },
        );
        let inset = Nm::new(rail.get() + diameter.get() * 2);
        for point in [
            Point::new(inset, inset),
            Point::new(Nm::new(panel_width.get() - inset.get()), inset),
            Point::new(inset, Nm::new(panel_height.get() - inset.get())),
        ] {
            layer.add_object(ObjectKind::Flash, 10, Nm::ZERO, &[point], &[]);
            fiducials += 1;
        }
        panel.push(layer);
    }

    let mut seams = 0;
    if spec.v_score {
        let mut layer = Layer::new("V-Score", LayerKind::Mechanical, LayerSide::None);
        for column in 1..columns {
            let x = Nm::new(rail.get() + column * (board_width.get() + gap.get()) - gap.get() / 2);
            layer.add_object(
                ObjectKind::Trace,
                0,
                Nm::new(100_000),
                &[
                    Point::new(x, Nm::new(rail.get())),
                    Point::new(x, Nm::new(panel_height.get() - rail.get())),
                ],
                &[],
            );
            seams += 1;
        }
        for row in 1..rows {
            let y = Nm::new(rail.get() + row * (board_height.get() + gap.get()) - gap.get() / 2);
            layer.add_object(
                ObjectKind::Trace,
                0,
                Nm::new(100_000),
                &[
                    Point::new(Nm::new(rail.get()), y),
                    Point::new(Nm::new(panel_width.get() - rail.get()), y),
                ],
                &[],
            );
            seams += 1;
        }
        if seams > 0 {
            panel.push(layer);
        }
    }

    Ok((
        panel,
        PanelSummary {
            instances: (columns * rows) as usize,
            fiducials,
            seams,
            width_nm: panel_width.get(),
            height_nm: panel_height.get(),
        },
    ))
}

fn translate_layer(layer: &mut Layer, dx: Nm, dy: Nm) {
    let objects = layer.objects.len();
    for index in 0..objects {
        let object = layer.objects[index];
        let points = layer
            .object_points(&object)
            .iter()
            .map(|point| Point::new(point.x + dx, point.y + dy))
            .collect::<Vec<_>>();
        let holes = layer
            .object_holes(&object)
            .map(|ring| {
                ring.iter()
                    .map(|point| Point::new(point.x + dx, point.y + dy))
                    .collect::<Vec<_>>()
            })
            .collect::<Vec<_>>();
        let hole_slices = holes.iter().map(Vec::as_slice).collect::<Vec<_>>();
        layer.replace_object(
            index,
            etcharion_model::ObjectSpec {
                kind: object.kind,
                aperture: object.aperture,
                width: object.width,
                clear: object.clear,
            },
            &points,
            &hole_slices,
        );
    }
}

fn mm(value: f64) -> Nm {
    Nm::new((value * 1_000_000.0).round() as i64)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn board() -> Board {
        let mut layer = Layer::new("F.CU", LayerKind::Copper, LayerSide::Top);
        layer.add_object(
            ObjectKind::Trace,
            0,
            Nm::new(200_000),
            &[
                Point::new(Nm::new(0), Nm::new(0)),
                Point::new(mm(20.0), mm(10.0)),
            ],
            &[],
        );
        let mut board = Board::new();
        board.push(layer);
        board
    }

    #[test]
    fn a_two_by_two_array_quadruples_the_geometry() {
        let spec = PanelSpec::default();
        let (panel, summary) = panelize(&board(), &spec).unwrap();

        assert_eq!(summary.instances, 4);
        let copper: usize = panel
            .layers
            .iter()
            .filter(|layer| layer.kind == LayerKind::Copper && layer.name != "Fiducials")
            .map(|layer| layer.len())
            .sum();
        assert_eq!(copper, 4);
        assert!(summary.width_nm > 2 * 20_000_000);
    }

    #[test]
    fn fiducials_and_seams_are_added() {
        let (panel, summary) = panelize(&board(), &PanelSpec::default()).unwrap();
        assert_eq!(summary.fiducials, 3);
        assert_eq!(summary.seams, 2);
        assert!(panel.layers.iter().any(|layer| layer.name == "V-Score"));
    }

    #[test]
    fn features_can_be_switched_off() {
        let spec = PanelSpec {
            fiducial_mm: 0.0,
            v_score: false,
            ..PanelSpec::default()
        };
        let (panel, summary) = panelize(&board(), &spec).unwrap();
        assert_eq!(summary.fiducials, 0);
        assert_eq!(summary.seams, 0);
        assert!(panel.layers.iter().all(|layer| layer.name != "V-Score"));
    }

    #[test]
    fn an_empty_board_is_rejected() {
        assert!(matches!(
            panelize(&Board::new(), &PanelSpec::default()),
            Err(PanelError::EmptySource)
        ));
    }

    #[test]
    fn a_degenerate_spec_is_rejected() {
        let spec = PanelSpec {
            columns: 0,
            ..PanelSpec::default()
        };
        assert!(matches!(
            panelize(&board(), &spec),
            Err(PanelError::InvalidSpec)
        ));
    }
}
