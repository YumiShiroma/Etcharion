//! Which copper layers a drill reaches, and how the holes are classified.
//!
//! The connectivity pass joins copper across a plated drill by asking the same
//! question this report answers: which copper objects does this hit land in?
//! The answer is kept here as a small pure report, so the stackup window can
//! show a transition without running a second join or guessing from the
//! bounding boxes.
//!
//! A hit is one drill object; a slot is a routed path. Copper layers are
//! numbered in stack order, `L1` at the top, so a span reads `L1–L4`. A
//! non-plated hole joins nothing even where its flash overlaps copper, because
//! bare laminate is not a barrel.

use std::collections::BTreeMap;
use std::fmt;

use etcharion_model::{Board, LayerKind, ObjectKind, Plating};

use super::Landings;

/// The class of a drill transition.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum SpanClass {
    /// Top copper and bottom copper are joined.
    Through,
    /// One outer copper and an inner copper are joined.
    Blind,
    /// Two inner copper layers are joined.
    Buried,
    /// A non-plated hole: no copper is joined.
    Npth,
    /// A plated hole that joins no copper at all.
    Open,
}

impl fmt::Display for SpanClass {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::Through => "through",
            Self::Blind => "blind",
            Self::Buried => "buried",
            Self::Npth => "npth",
            Self::Open => "open",
        })
    }
}

/// One copper layer a drill lands in.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CopperLanding {
    /// Index of the layer in the board's layer list.
    pub index: usize,
    /// The layer's name.
    pub name: String,
    /// One-based position among the copper layers, in stack order.
    pub stack: usize,
}

/// The first and last copper ordinal a hole joins.
#[derive(Copy, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct SpanRange {
    /// Top-most copper ordinal, one-based.
    pub first: usize,
    /// Bottom-most copper ordinal, one-based.
    pub last: usize,
}

impl fmt::Display for SpanRange {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.first == self.last {
            write!(formatter, "L{}", self.first)
        } else {
            write!(formatter, "L{}\u{2013}L{}", self.first, self.last)
        }
    }
}

/// One drill object and the copper it reaches.
#[derive(Clone, Debug, PartialEq)]
pub struct HoleSpan {
    /// Aperture code of the tool that made the hole.
    pub aperture: u32,
    /// Tool diameter in nanometres, or zero when the tool is not a circle.
    pub diameter_nm: i64,
    /// Whether the object is a routed path rather than a stab.
    pub slot: bool,
    /// Whether the tool is plated. Unknown plating counts as plated, as the
    /// connectivity pass does.
    pub plated: bool,
    /// The copper layers the hole lands in, in stack order.
    pub layers: Vec<CopperLanding>,
    /// The class of the transition.
    pub class: SpanClass,
    /// The first and last copper ordinal, or `None` when no copper is joined.
    pub span: Option<SpanRange>,
}

/// How many holes fall in each class.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ClassCounts {
    /// Through holes.
    pub through: usize,
    /// Blind holes.
    pub blind: usize,
    /// Buried holes.
    pub buried: usize,
    /// Non-plated holes.
    pub npth: usize,
    /// Plated holes that join no copper.
    pub open: usize,
}

impl ClassCounts {
    /// Adds one hole of a class.
    fn count(&mut self, class: SpanClass) {
        match class {
            SpanClass::Through => self.through += 1,
            SpanClass::Blind => self.blind += 1,
            SpanClass::Buried => self.buried += 1,
            SpanClass::Npth => self.npth += 1,
            SpanClass::Open => self.open += 1,
        }
    }
}

/// One span and how many holes use it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SpanCount {
    /// The copper range.
    pub span: SpanRange,
    /// Holes with this range.
    pub count: usize,
}

/// The drill transitions of one board.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SpanSummary {
    /// Every drill object, in board order.
    pub holes: Vec<HoleSpan>,
    /// Stabbed holes.
    pub hits: usize,
    /// Routed slots and arcs.
    pub slots: usize,
    /// Smallest tool diameter, in nanometres.
    pub diameter_min_nm: Option<i64>,
    /// Largest tool diameter, in nanometres.
    pub diameter_max_nm: Option<i64>,
    /// Holes per class.
    pub classes: ClassCounts,
    /// Spans, most common first.
    pub spans: Vec<SpanCount>,
}

impl SpanSummary {
    /// The total number of drill objects, hits and slots together.
    #[must_use]
    pub fn total(&self) -> usize {
        self.hits + self.slots
    }

    /// The most common spans, at most `count` of them.
    #[must_use]
    pub fn common_spans(&self, count: usize) -> &[SpanCount] {
        &self.spans[..self.spans.len().min(count)]
    }
}

/// Reports the transitions of every drill object on a board.
///
/// The copper index is the connectivity pass's own index: the same objects,
/// the same bounding-box reject and the same shape test decide whether a hit
/// lands in copper. The report is pure, so a caller that keeps it per board
/// revision never repeats the walk.
#[must_use]
pub fn report(board: &Board) -> SpanSummary {
    let copper: Vec<(usize, &str)> = board
        .layers
        .iter()
        .enumerate()
        .filter(|(_, layer)| layer.kind() == LayerKind::Copper)
        .map(|(index, layer)| (index, layer.name.as_str()))
        .collect();
    let stack_of: BTreeMap<usize, usize> = copper
        .iter()
        .enumerate()
        .map(|(position, (index, _))| (*index, position + 1))
        .collect();
    let landings = Landings::new(board);

    let mut summary = SpanSummary::default();
    let mut ranges: BTreeMap<SpanRange, usize> = BTreeMap::new();
    for layer in board
        .layers
        .iter()
        .filter(|layer| layer.kind() == LayerKind::Drill)
    {
        for object in &layer.objects {
            let Some(hole) = hole_span(layer, object, &landings, &stack_of, &copper) else {
                continue;
            };
            match object.kind {
                ObjectKind::Flash => summary.hits += 1,
                ObjectKind::Trace | ObjectKind::Arc => summary.slots += 1,
                _ => continue,
            }
            if hole.diameter_nm > 0 {
                summary.diameter_min_nm = Some(
                    summary
                        .diameter_min_nm
                        .map_or(hole.diameter_nm, |min| min.min(hole.diameter_nm)),
                );
                summary.diameter_max_nm = Some(
                    summary
                        .diameter_max_nm
                        .map_or(hole.diameter_nm, |max| max.max(hole.diameter_nm)),
                );
            }
            summary.classes.count(hole.class);
            if let Some(range) = hole.span {
                *ranges.entry(range).or_default() += 1;
            }
            summary.holes.push(hole);
        }
    }
    summary.spans = ranges
        .into_iter()
        .map(|(span, count)| SpanCount { span, count })
        .collect();
    summary.spans.sort_by(|left, right| {
        right
            .count
            .cmp(&left.count)
            .then(left.span.cmp(&right.span))
    });
    summary
}

/// One drill object as a [`HoleSpan`], or `None` for a non-drill object.
fn hole_span(
    layer: &etcharion_model::Layer,
    object: &etcharion_model::GraphicObject,
    landings: &Landings<'_>,
    stack_of: &BTreeMap<usize, usize>,
    copper: &[(usize, &str)],
) -> Option<HoleSpan> {
    let diameter_nm = match layer.apertures.get(&object.aperture).map(|a| &a.shape) {
        Some(etcharion_model::ApertureShape::Circle { diameter }) => diameter.get(),
        _ => 0,
    };
    let tool = layer
        .drill_tools
        .get(&object.aperture)
        .copied()
        .unwrap_or_default();
    let plated = tool.plating != Plating::NonPlated;
    let slot = matches!(object.kind, ObjectKind::Trace | ObjectKind::Arc);
    let layer_indices = if plated {
        landings.layers_for(layer, object)
    } else {
        Vec::new()
    };
    let layers: Vec<CopperLanding> = layer_indices
        .iter()
        .filter_map(|index| {
            let stack = stack_of.get(index)?;
            Some(CopperLanding {
                index: *index,
                name: copper
                    .iter()
                    .find(|(layer, _)| layer == index)
                    .map_or_else(String::new, |(_, name)| (*name).to_owned()),
                stack: *stack,
            })
        })
        .collect();
    let span = layers
        .iter()
        .map(|layer| layer.stack)
        .min()
        .zip(layers.iter().map(|layer| layer.stack).max())
        .map(|(first, last)| SpanRange { first, last });
    let class = classify(plated, &layers, copper.len());
    Some(HoleSpan {
        aperture: object.aperture,
        diameter_nm,
        slot,
        plated,
        layers,
        class,
        span,
    })
}

/// A hole's class from its plating and the copper it joins.
fn classify(plated: bool, layers: &[CopperLanding], copper_count: usize) -> SpanClass {
    if !plated {
        return SpanClass::Npth;
    }
    if layers.is_empty() {
        return SpanClass::Open;
    }
    let top = layers.iter().any(|layer| layer.stack == 1);
    let bottom = layers
        .iter()
        .any(|layer| layer.stack == copper_count.max(1));
    if top && bottom {
        SpanClass::Through
    } else if top || bottom {
        SpanClass::Blind
    } else {
        SpanClass::Buried
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use etcharion_model::{
        Aperture, ApertureShape, DrillKind, DrillTool, HoleKind, Layer, LayerSide, Nm, Point,
    };

    fn copper(name: &str, side: LayerSide) -> Layer {
        Layer::new(name, LayerKind::Copper, side)
    }

    fn pad(layer: &mut Layer, x: i64, y: i64) {
        let code = layer.alloc_aperture(ApertureShape::Circle {
            diameter: Nm::new(1_500_000),
        });
        layer.add_object(
            ObjectKind::Flash,
            code,
            Nm::ZERO,
            &[Point::new(Nm::new(x), Nm::new(y))],
            &[],
        );
    }

    fn drill(plating: Plating, diameter: i64) -> Layer {
        let mut layer = Layer::new("drill", LayerKind::Drill, LayerSide::None);
        layer.apertures.insert(
            1,
            Aperture {
                code: 1,
                shape: ApertureShape::Circle {
                    diameter: Nm::new(diameter),
                },
            },
        );
        layer.drill_tools.insert(
            1,
            DrillTool {
                plating,
                kind: DrillKind::Drill,
                hole: HoleKind::Via,
            },
        );
        layer
    }

    fn hit(layer: &mut Layer, x: i64, y: i64) {
        layer.add_object(
            ObjectKind::Flash,
            1,
            Nm::ZERO,
            &[Point::new(Nm::new(x), Nm::new(y))],
            &[],
        );
    }

    #[test]
    fn four_copper_layers_give_one_hole_of_each_class() {
        let mut top = copper("F.Cu", LayerSide::Top);
        let mut inner_one = copper("In1.Cu", LayerSide::Inner);
        let mut inner_two = copper("In2.Cu", LayerSide::Inner);
        let mut bottom = copper("B.Cu", LayerSide::Bottom);
        for layer in [&mut top, &mut inner_one, &mut inner_two, &mut bottom] {
            pad(layer, 10_000_000, 0);
        }
        pad(&mut top, 20_000_000, 0);
        pad(&mut inner_one, 20_000_000, 0);
        pad(&mut inner_one, 30_000_000, 0);
        pad(&mut inner_two, 30_000_000, 0);
        pad(&mut top, 40_000_000, 0);
        pad(&mut bottom, 40_000_000, 0);

        let mut holes = drill(Plating::Plated, 300_000);
        hit(&mut holes, 10_000_000, 0);
        hit(&mut holes, 20_000_000, 0);
        hit(&mut holes, 30_000_000, 0);
        let mut bare = drill(Plating::NonPlated, 500_000);
        hit(&mut bare, 40_000_000, 0);

        let mut board = Board::new();
        board.push(top);
        board.push(inner_one);
        board.push(inner_two);
        board.push(bottom);
        board.push(holes);
        board.push(bare);

        let report = report(&board);
        assert_eq!(report.hits, 4);
        assert_eq!(report.classes.through, 1);
        assert_eq!(report.classes.blind, 1);
        assert_eq!(report.classes.buried, 1);
        assert_eq!(report.classes.npth, 1);
        assert_eq!(report.classes.open, 0);
        assert_eq!(report.diameter_min_nm, Some(300_000));
        assert_eq!(report.diameter_max_nm, Some(500_000));

        let range = |class| {
            report
                .holes
                .iter()
                .find(|hole| hole.class == class)
                .and_then(|hole| hole.span)
                .map(|span| span.to_string())
        };
        assert_eq!(range(SpanClass::Through), Some("L1\u{2013}L4".to_owned()));
        assert_eq!(range(SpanClass::Blind), Some("L1\u{2013}L2".to_owned()));
        assert_eq!(range(SpanClass::Buried), Some("L2\u{2013}L3".to_owned()));
        assert_eq!(range(SpanClass::Npth), None);

        let through = report
            .holes
            .iter()
            .find(|hole| hole.class == SpanClass::Through)
            .expect("a through hole");
        assert_eq!(
            through
                .layers
                .iter()
                .map(|layer| (layer.stack, layer.name.as_str()))
                .collect::<Vec<_>>(),
            [(1, "F.Cu"), (2, "In1.Cu"), (3, "In2.Cu"), (4, "B.Cu")]
        );
    }

    #[test]
    fn a_slot_lands_where_only_its_far_end_reaches_copper() {
        let mut top = copper("F.Cu", LayerSide::Top);
        pad(&mut top, 5_000_000, 0);
        let mut holes = drill(Plating::Plated, 300_000);
        holes.add_object(
            ObjectKind::Trace,
            1,
            Nm::ZERO,
            &[
                Point::new(Nm::new(0), Nm::new(0)),
                Point::new(Nm::new(5_000_000), Nm::new(0)),
            ],
            &[],
        );
        let mut board = Board::new();
        board.push(top);
        board.push(holes);

        let report = report(&board);
        assert_eq!(report.slots, 1);
        assert_eq!(report.holes[0].layers.len(), 1, "the far end is copper");
        assert_eq!(
            report.holes[0].span.map(|span| span.to_string()),
            Some("L1".to_owned())
        );
    }

    #[test]
    fn a_plated_hole_with_no_copper_is_open() {
        let mut top = copper("F.Cu", LayerSide::Top);
        pad(&mut top, 10_000_000, 0);
        let mut holes = drill(Plating::Plated, 300_000);
        hit(&mut holes, 20_000_000, 0);
        let mut board = Board::new();
        board.push(top);
        board.push(holes);

        let report = report(&board);
        assert_eq!(report.classes.open, 1);
        assert_eq!(report.classes.through, 0);
        assert!(report.spans.is_empty());
    }
}
