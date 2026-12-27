//! Film compensation.
//!
//! Etching undercuts copper: the trace on the artwork is wider than the trace on
//! the board, so CAM grows copper by the undercut before the film is plotted.
//! The film itself is not the artwork either — it stretches with the weather and
//! with the plotter's optics — so the whole film is scaled about a datum, per
//! axis, by a few parts per million.
//!
//! The growth is derived from the stackup: copper thickness divided by the etch
//! factor, plus the plating the outer layers receive. That is the number the
//! published tables use, and it is a starting value, not the fabricator's own
//! calibration.
//!
//! Both corrections change real geometry. Etch growth widens traces, arcs and
//! stroked polygons, grows dark flashes through their aperture table, grows
//! dark regions and shrinks their holes, and does the reverse for clear
//! features. Film scale multiplies every point, hole, stroke width and aperture
//! size on every layer about the datum, so plots and drill data stay
//! registered. Compound shapes whose offset the kernel cannot express are left
//! as drawn and counted by name instead of being silently approximated.

use std::collections::BTreeMap;

mod aperture;
mod growth;
mod scale;

use etcharion_model::{Board, LayerKind};
#[cfg(test)]
use etcharion_model::{Layer, Nm, ObjectKind, Point};
use serde::{Deserialize, Serialize};
use thiserror::Error;

use growth::{board_thickness, grow_copper, per_side};

/// The widest scale the pass accepts, ten percent per axis.
const MAX_SCALE_PPM: i64 = 100_000;

/// Where the film scale pivots.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Datum {
    /// The artwork origin, which is the datum a photoplotter registers to.
    #[default]
    Origin,
    /// The centre of the board, which is where a laminate shrinks from.
    BoardCentre,
}

/// What a compensation pass should do.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FilmSpec {
    /// Copper thickness divided by the lateral undercut per side.
    pub etch_factor: f64,
    /// Plating added to the outer copper before the division.
    pub plating_nm: i64,
    /// Overrides the derived growth; `None` derives it from the stackup.
    pub per_side_nm: Option<i64>,
    /// Scale about the datum in parts per million, per axis.
    pub scale_x_ppm: i64,
    /// Scale about the datum in parts per million, per axis.
    pub scale_y_ppm: i64,
    /// Point the scale pivots around.
    pub datum: Datum,
}

impl Default for FilmSpec {
    /// The published starting values: etch factor 3, 8 µm of outer plating and
    /// no scale, because film shrink is measured per process, never guessed.
    fn default() -> Self {
        Self {
            etch_factor: 3.0,
            plating_nm: 8_000,
            per_side_nm: None,
            scale_x_ppm: 0,
            scale_y_ppm: 0,
            datum: Datum::Origin,
        }
    }
}

/// What a project remembers about its compensation.
///
/// The pass rewrites the geometry, so an archive cannot re-derive it: it records
/// the spec that was used and how much copper each layer already carries. A
/// second pass then shows the total instead of pretending the copper is
/// untouched.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct FilmNote {
    /// The spec of the last pass.
    pub spec: FilmSpec,
    /// Growth already applied, per copper layer name.
    pub applied: Vec<(String, i64)>,
    /// Cumulative film scale already applied on X, in ppm.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub scale_x_ppm: i64,
    /// Cumulative film scale already applied on Y, in ppm.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub scale_y_ppm: i64,
}

fn is_zero(value: &i64) -> bool {
    *value == 0
}

impl FilmNote {
    /// Records a pass on top of whatever the board already carries.
    pub fn record(&mut self, spec: &FilmSpec, summary: &FilmSummary) {
        self.spec = spec.clone();
        for (name, growth) in &summary.per_side {
            match self.applied.iter_mut().find(|(layer, _)| layer == name) {
                Some((_, total)) => *total += growth,
                None => self.applied.push((name.clone(), *growth)),
            }
        }
        self.scale_x_ppm = combine_ppm(self.scale_x_ppm, spec.scale_x_ppm);
        self.scale_y_ppm = combine_ppm(self.scale_y_ppm, spec.scale_y_ppm);
    }

    /// The most compensated layer, for a badge.
    #[must_use]
    pub fn total(&self) -> i64 {
        self.applied
            .iter()
            .map(|(_, growth)| *growth)
            .max()
            .unwrap_or(0)
    }

    /// Whether any growth or scale has already been written into the document.
    #[must_use]
    pub fn has_compensation(&self) -> bool {
        self.total() != 0 || self.scale_x_ppm != 0 || self.scale_y_ppm != 0
    }
}

/// Compose two ppm factors exactly enough for a saved note.
fn combine_ppm(first: i64, second: i64) -> i64 {
    if first == 0 {
        second
    } else if second == 0 {
        first
    } else {
        let a = 1.0 + first as f64 / 1_000_000.0;
        let b = 1.0 + second as f64 / 1_000_000.0;
        ((a * b - 1.0) * 1_000_000.0).round() as i64
    }
}

/// What a compensation pass touched and what it could not.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct FilmSummary {
    /// Copper layers compensated.
    pub layers: usize,
    /// Objects whose geometry moved.
    pub objects: usize,
    /// Apertures grown.
    pub apertures: usize,
    /// Regions whose outline grew with the copper.
    pub regions_grown: usize,
    /// Regions left as drawn because the kernel refused their offset.
    pub regions_not_grown: usize,
    /// Clear features shrunk, as the etchant widens what they cut.
    pub clear_shrunk: usize,
    /// Clear features that closed up and were emptied.
    pub clear_removed: usize,
    /// Clear features left alone: their shape is unsupported or the kernel refused it.
    pub clear_kept: usize,
    /// Growth used per copper layer: name and nanometres per side.
    pub per_side: Vec<(String, i64)>,
    /// Apertures the growth does not know, by shape name.
    pub skipped: BTreeMap<String, usize>,
    /// Board bounds before and after, as x0, y0, x1, y1.
    pub bounds_before: Option<[i64; 4]>,
    /// Board bounds after the pass.
    pub bounds_after: Option<[i64; 4]>,
}

/// One copper layer's etch-growth inputs and result, for a preview.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FilmLayerPlan {
    /// Index of the layer in the board.
    pub layer: usize,
    /// Layer name.
    pub name: String,
    /// Copper thickness used, in nanometres.
    pub thickness_nm: i64,
    /// Whether the thickness came from the stackup rather than the 35 µm fallback.
    pub from_stackup: bool,
    /// Whether the layer is an outer layer and receives plating.
    pub outer: bool,
    /// Plating added for outer layers, in nanometres.
    pub plating_nm: i64,
    /// The growth per side actually used, in nanometres.
    pub per_side_nm: i64,
    /// Whether the manual override supplied the number.
    pub manual: bool,
}

/// A compensation failure.
#[derive(Debug, Error, PartialEq, Eq)]
pub enum FilmError {
    /// Etch factor or scale outside what the pass accepts.
    #[error("etch factor must be positive and the scale within ten percent")]
    InvalidParameters,
}

/// Applies film compensation to the board.
///
/// The scale moves every layer, because every layer of a film stretches
/// together; the etch growth touches copper only, because that is the layer the
/// acid eats.
///
/// # Errors
///
/// Returns [`FilmError`] when the etch factor is not positive or the scale is
/// outside ten percent.
pub fn compensate(board: &mut Board, spec: &FilmSpec) -> Result<FilmSummary, FilmError> {
    if !(spec.etch_factor.is_finite() && spec.etch_factor > 0.0)
        || spec.scale_x_ppm.abs() > MAX_SCALE_PPM
        || spec.scale_y_ppm.abs() > MAX_SCALE_PPM
    {
        return Err(FilmError::InvalidParameters);
    }

    let mut summary = FilmSummary {
        bounds_before: bounds(board),
        ..FilmSummary::default()
    };

    // Growth is geometric artwork correction; the film scale then corrects the
    // plotter's copy of that artwork. Applying growth first makes the scale
    // cover the whole plotted feature, not only its uncompensated target.
    let pivot = scale::pivot(board, spec.datum);
    grow_copper(board, spec, &mut summary);
    scale::scale_layers(board, spec, pivot, &mut summary);

    summary.bounds_after = bounds(board);
    Ok(summary)
}

fn bounds(board: &Board) -> Option<[i64; 4]> {
    board.bounds().map(|bounds| {
        [
            bounds.min().x.get(),
            bounds.min().y.get(),
            bounds.max().x.get(),
            bounds.max().y.get(),
        ]
    })
}

/// The etch plan for every copper layer, without touching the board.
///
/// This is the same arithmetic [`compensate`] uses, with the thickness source
/// and whether the manual override was active, so the window can show the
/// formula and the real value before a pass.
#[must_use]
pub fn film_plan(board: &Board, spec: &FilmSpec) -> Vec<FilmLayerPlan> {
    board
        .layers
        .iter()
        .enumerate()
        .filter(|(_, layer)| layer.kind() == LayerKind::Copper)
        .map(|(index, layer)| {
            let (thickness_nm, from_stackup) = board_thickness(board, index);
            let outer = layer.side != etcharion_model::LayerSide::Inner;
            FilmLayerPlan {
                layer: index,
                name: layer.name.clone(),
                thickness_nm,
                from_stackup,
                outer,
                plating_nm: if outer { spec.plating_nm } else { 0 },
                per_side_nm: per_side(thickness_nm, layer, spec),
                manual: spec.per_side_nm.is_some(),
            }
        })
        .collect()
}

/// Growth per copper layer that [`compensate`] would apply.
///
/// This is what a preview needs: the same formula, without touching the board.
#[must_use]
pub fn film_growth(board: &Board, spec: &FilmSpec) -> Vec<(String, i64)> {
    film_plan(board, spec)
        .into_iter()
        .map(|plan| (plan.name, plan.per_side_nm))
        .collect()
}

#[cfg(test)]
mod tests;
